//! Compression streams over session files. Reference: CompressedStreamResolver.
use crate::standard_library::linked;
use crate::{location::SourceLocationValue, ResourceError, MAX_RESOURCE_BYTES};
use std::io::{self, Read, Write};

#[derive(Clone, Copy)]
enum Codec {
    Gzip,
    Bzip2,
    Xz,
    Zstandard,
}

pub(super) fn backing_location(location: &SourceLocationValue) -> Option<SourceLocationValue> {
    let scheme = location.scheme().strip_prefix("compressed+")?;
    if !matches!(scheme, "memory" | "tmp") {
        return None;
    }
    location
        .update("scheme", &crate::value::Value::String(scheme.into()))
        .ok()
}

fn extension(location: &SourceLocationValue) -> Result<Option<Codec>, ResourceError> {
    let (_, path) = location.authority_and_path();
    Ok(
        match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("gz") => Some(Codec::Gzip),
            Some("bz" | "bz2") => Some(Codec::Bzip2),
            Some("xz") => Some(Codec::Xz),
            Some("zst") => Some(Codec::Zstandard),
            Some(extension @ ("7z" | "zip" | "rar" | "tar" | "jar")) => {
                return Err(ResourceError::Io(format!(
                "We only support compression formats. The extension {extension} is an archive format, which could decompress to more than one file."
            )));
            }
            Some("lzma" | "Z") => {
                return Err(ResourceError::Unsupported(
                    "This compression format has no stream codec.".into(),
                ));
            }
            _ => None,
        },
    )
}

fn detect(bytes: &[u8]) -> Option<Codec> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        Some(Codec::Gzip)
    } else if bytes.starts_with(b"BZh") {
        Some(Codec::Bzip2)
    } else if bytes.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0]) {
        Some(Codec::Xz)
    } else if bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        Some(Codec::Zstandard)
    } else {
        None
    }
}

fn check(interrupt: &dyn Fn() -> bool) -> Result<(), ResourceError> {
    if interrupt() {
        Err(ResourceError::Interrupted)
    } else {
        Ok(())
    }
}

fn limit(bytes: usize) -> Result<(), ResourceError> {
    if bytes > MAX_RESOURCE_BYTES {
        Err(ResourceError::Limit(
            "The resource byte limit was reached.".into(),
        ))
    } else {
        Ok(())
    }
}

/// The build can omit the codecs (`RASCAL_LIBRARY`).
fn require_codecs() -> Result<(), ResourceError> {
    if const { linked("runtime", &["compression"]) } {
        Ok(())
    } else {
        Err(ResourceError::Unsupported(
            "This executable does not contain runtime::compression.".into(),
        ))
    }
}

pub(super) fn decode(
    location: &SourceLocationValue,
    bytes: &[u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<u8>, ResourceError> {
    require_codecs()?;
    check(interrupt)?;
    limit(bytes.len())?;
    let invalid = || ResourceError::Io("We cannot decompress this file.".into());
    let codec = extension(location)?
        .or_else(|| detect(bytes))
        .ok_or_else(invalid)?;
    let mut reader: Box<dyn Read> = match codec {
        Codec::Gzip => Box::new(flate2::bufread::GzDecoder::new(bytes)),
        Codec::Bzip2 => Box::new(bzip2::bufread::BzDecoder::new(bytes)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new_mem_limit(bytes, false, 64 * 1024)),
        Codec::Zstandard => Box::new(
            ruzstd::decoding::StreamingDecoder::new_with_max_window_size(
                bytes,
                MAX_RESOURCE_BYTES as u64,
            )
            .map_err(|_| invalid())?,
        ),
    };
    let mut output = Vec::new();
    let mut block = [0; 8192];
    loop {
        check(interrupt)?;
        let size = reader.read(&mut block).map_err(|_| invalid())?;
        if size == 0 {
            return Ok(output);
        }
        limit(output.len() + size)?;
        output.extend_from_slice(&block[..size]);
    }
}

pub(super) fn encode(
    location: &SourceLocationValue,
    bytes: &[u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<u8>, ResourceError> {
    require_codecs()?;
    check(interrupt)?;
    limit(bytes.len())?;
    let codec = extension(location)?.ok_or_else(|| {
        ResourceError::Io("We could not detect the compression based on the extension.".into())
    })?;
    let invalid = |e: io::Error| ResourceError::Io(e.to_string());
    let output = match codec {
        Codec::Gzip => {
            let mut writer =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            write_blocks(&mut writer, bytes, interrupt)?;
            writer.finish().map_err(invalid)?
        }
        Codec::Bzip2 => {
            let mut writer =
                bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::default());
            write_blocks(&mut writer, bytes, interrupt)?;
            writer.finish().map_err(invalid)?
        }
        Codec::Xz => {
            let mut writer =
                lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(3))
                    .map_err(invalid)?;
            write_blocks(&mut writer, bytes, interrupt)?;
            writer.finish().map_err(invalid)?
        }
        Codec::Zstandard => {
            let mut reader = InterruptibleInput {
                remaining: bytes,
                interrupt,
                stopped: false,
            };
            let output = ruzstd::encoding::compress_to_vec(
                &mut reader,
                ruzstd::encoding::CompressionLevel::Fastest,
            );
            if reader.stopped {
                return Err(ResourceError::Interrupted);
            }
            output
        }
    };
    check(interrupt)?;
    limit(output.len())?;
    Ok(output)
}

struct InterruptibleInput<'a> {
    remaining: &'a [u8],
    interrupt: &'a dyn Fn() -> bool,
    stopped: bool,
}

impl Read for InterruptibleInput<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stopped |= (self.interrupt)();
        if self.stopped {
            // The encoder expects infallible input. The caller discards the frame.
            return Ok(0);
        }
        let length = buffer.len().min(8192);
        self.remaining.read(&mut buffer[..length])
    }
}

fn write_blocks(
    writer: &mut impl Write,
    bytes: &[u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<(), ResourceError> {
    for block in bytes.chunks(8192) {
        check(interrupt)?;
        writer
            .write_all(block)
            .map_err(|e| ResourceError::Io(e.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod bounds_tests;
