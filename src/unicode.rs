//! File charsets, as the pinned interpreter reads and writes files (D52).
//! Reference: `org.rascalmpl.unicode` (ByteOrderMarker, UnicodeDetector,
//! UnicodeInputStreamReader, UnicodeOutputStreamWriter) and the JDK charsets.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Charset {
    Utf8,
    Utf16,
    Utf16Be,
    Utf16Le,
    Utf32,
    Utf32Be,
    Utf32Le,
    Ascii,
    Latin1,
}

/// The ByteOrderMarker entries in their detection order: UTF-8, UTF-32BE, UTF-32LE,
/// then the two UTF-16 marks. Each entry has its header, charset, and group.
const BOMS: [(&[u8], Charset, Option<Charset>); 5] = [
    (&[0xef, 0xbb, 0xbf], Charset::Utf8, None),
    (&[0, 0, 0xfe, 0xff], Charset::Utf32Be, Some(Charset::Utf32)),
    (&[0xff, 0xfe, 0, 0], Charset::Utf32Le, Some(Charset::Utf32)),
    (&[0xff, 0xfe], Charset::Utf16Le, Some(Charset::Utf16)),
    (&[0xfe, 0xff], Charset::Utf16Be, Some(Charset::Utf16)),
];

/// `Charset.forName` failed. The JVM throws `Java("UnsupportedCharsetException", name)`.
pub(crate) struct UnknownCharset;

impl Charset {
    /// The JDK names and aliases of the supported charsets. Case is not significant.
    pub(crate) fn from_name(name: &str) -> Result<Self, UnknownCharset> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "utf-8" | "utf8" | "unicode-1-1-utf-8" => Self::Utf8,
            "utf-16" | "utf16" | "unicode" | "unicodebig" => Self::Utf16,
            "utf-16be" | "utf_16be" | "iso-10646-ucs-2" | "x-utf-16be" | "unicodebigunmarked" => {
                Self::Utf16Be
            }
            "utf-16le" | "utf_16le" | "x-utf-16le" | "unicodelittleunmarked" => Self::Utf16Le,
            "utf-32" | "utf_32" | "utf32" => Self::Utf32,
            "utf-32be" | "utf_32be" | "x-utf-32be" => Self::Utf32Be,
            "utf-32le" | "utf_32le" | "x-utf-32le" => Self::Utf32Le,
            "us-ascii" | "ascii" | "iso646-us" | "default" | "646" | "cp367" | "us"
            | "iso_646.irv:1991" | "ansi_x3.4-1968" | "ansi_x3.4-1986" | "ibm367" | "csascii"
            | "iso-ir-6" => Self::Ascii,
            "iso-8859-1" | "iso8859-1" | "iso8859_1" | "iso_8859_1" | "iso_8859-1" | "latin1"
            | "l1" | "819" | "cp819" | "ibm819" | "ibm-819" | "csisolatin1" | "iso-ir-100"
            | "iso_8859-1:1987" => Self::Latin1,
            _ => return Err(UnknownCharset),
        })
    }

    /// The JDK canonical name, used in error messages.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf16 => "UTF-16",
            Self::Utf16Be => "UTF-16BE",
            Self::Utf16Le => "UTF-16LE",
            Self::Utf32 => "UTF-32",
            Self::Utf32Be => "UTF-32BE",
            Self::Utf32Le => "UTF-32LE",
            Self::Ascii => "US-ASCII",
            Self::Latin1 => "ISO-8859-1",
        }
    }

    /// `ByteOrderMarker.fromString`. `UTF-16` maps to the little-endian mark and
    /// `UTF-32` to the big-endian mark.
    fn mark(self) -> Option<(&'static [u8], Charset, Option<Charset>)> {
        let target = match self {
            Self::Utf16 => Self::Utf16Le,
            Self::Utf32 => Self::Utf32Be,
            Self::Ascii | Self::Latin1 => return None,
            other => other,
        };
        BOMS.iter()
            .copied()
            .find(|(_, charset, _)| *charset == target)
    }

    /// The JDK encoder without a byte order mark. Unmappable characters become `?`.
    fn encode(self, text: &str, bytes: &mut Vec<u8>) {
        match self {
            Self::Utf8 => bytes.extend_from_slice(text.as_bytes()),
            Self::Ascii | Self::Latin1 => {
                let max = if self == Self::Ascii { 0x7f } else { 0xff };
                bytes.extend(
                    text.chars()
                        .map(|c| if c as u32 <= max { c as u8 } else { b'?' }),
                );
            }
            // The writer uses the charset of the mark: UTF-16 writes little-endian.
            Self::Utf16 | Self::Utf16Le => {
                bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes))
            }
            Self::Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
            Self::Utf32 | Self::Utf32Be => {
                bytes.extend(text.chars().flat_map(|c| (c as u32).to_be_bytes()))
            }
            Self::Utf32Le => bytes.extend(text.chars().flat_map(|c| (c as u32).to_le_bytes())),
        }
    }

    /// The JDK decoder. Malformed input becomes U+FFFD. Without a mark, `UTF-16` and
    /// `UTF-32` decode big-endian.
    fn decode(self, bytes: &[u8]) -> String {
        match self {
            // The JDK decoder; the call has no interruption.
            Self::Utf8 => crate::resources::decode_utf8(bytes, &|| false).unwrap_or_default(),
            Self::Ascii => bytes
                .iter()
                .map(|&b| {
                    if b.is_ascii() {
                        char::from(b)
                    } else {
                        char::REPLACEMENT_CHARACTER
                    }
                })
                .collect(),
            Self::Latin1 => bytes.iter().copied().map(char::from).collect(),
            Self::Utf16 | Self::Utf16Be | Self::Utf16Le => {
                let little = self == Self::Utf16Le;
                let units = bytes.chunks_exact(2).map(|pair| {
                    let pair = [pair[0], pair[1]];
                    if little {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    }
                });
                let mut text: String = char::decode_utf16(units)
                    .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                    .collect();
                if bytes.len() % 2 != 0 {
                    text.push(char::REPLACEMENT_CHARACTER);
                }
                text
            }
            Self::Utf32 | Self::Utf32Be | Self::Utf32Le => {
                let little = self == Self::Utf32Le;
                let mut text: String = bytes
                    .chunks_exact(4)
                    .map(|quad| {
                        let quad = [quad[0], quad[1], quad[2], quad[3]];
                        let n = if little {
                            u32::from_le_bytes(quad)
                        } else {
                            u32::from_be_bytes(quad)
                        };
                        char::from_u32(n).unwrap_or(char::REPLACEMENT_CHARACTER)
                    })
                    .collect();
                if bytes.len() % 4 != 0 {
                    text.push(char::REPLACEMENT_CHARACTER);
                }
                text
            }
        }
    }
}

/// UnicodeOutputStreamWriter: a new file starts with the mark of a Unicode charset other
/// than UTF-8. An append does not write the mark.
pub(crate) fn encode_file(charset: Charset, text: &str, append: bool, bytes: &mut Vec<u8>) {
    if !append {
        if let Some((
            header,
            Charset::Utf16Be | Charset::Utf16Le | Charset::Utf32Be | Charset::Utf32Le,
            _,
        )) = charset.mark()
        {
            bytes.extend_from_slice(header);
        }
    }
    charset.encode(text, bytes);
}

fn detect_mark(bytes: &[u8]) -> Option<(&'static [u8], Charset, Option<Charset>)> {
    BOMS.iter()
        .copied()
        .find(|(header, _, _)| bytes.starts_with(header))
}

pub(crate) enum DecodeError {
    /// The file has the mark of this charset. The JVM throws an
    /// `UnsupportedEncodingException`, which Rascal reports as `IO`.
    Mismatch(&'static str),
    /// The JVM fails with a NullPointerException: a UTF-8 mark has no group.
    Unsupported,
}

/// UnicodeInputStreamReader with a requested charset (`removeBOM`).
pub(crate) fn decode_with(charset: Charset, bytes: &[u8]) -> Result<String, DecodeError> {
    let Some(mut mark) = detect_mark(&bytes[..bytes.len().min(4)]) else {
        return Ok(charset.decode(bytes));
    };
    // isAmbigiousBOM: a UTF-32LE mark starts with the UTF-16LE mark.
    let utf32le = mark.1 == Charset::Utf32Le || charset == Charset::Utf32Le;
    let utf16 = |c| matches!(c, Charset::Utf16 | Charset::Utf16Le);
    if utf32le && (utf16(mark.1) || utf16(charset)) {
        // UTF-16, UTF-16LE, and UTF-32LE all have a mark.
        mark = charset.mark().expect("the requested charset has a mark");
    }
    if mark.1 == charset {
        return Ok(mark.1.decode(&bytes[mark.0.len()..]));
    }
    match mark.2 {
        Some(group) if group == charset => Ok(mark.1.decode(&bytes[mark.0.len()..])),
        Some(_) => Err(DecodeError::Mismatch(mark.1.name())),
        None => Err(DecodeError::Unsupported),
    }
}

/// UnicodeInputStreamReader without a charset (`detectCharset`): a mark in the first
/// 32 bytes, else `UnicodeDetector.detectByContent`, else the default charset UTF-8.
pub(crate) fn decode_inferred(bytes: &[u8]) -> String {
    let sample = &bytes[..bytes.len().min(32)];
    if let Some((header, charset, _)) = detect_mark(sample) {
        return charset.decode(&bytes[header.len()..]);
    }
    detect_by_content(sample)
        .unwrap_or(Charset::Utf8)
        .decode(bytes)
}

/// URIResolverRegistry.detectCharset, used by an append that infers the charset:
/// the charset of a mark, else `detectByContent`, else UTF-8.
pub(crate) fn detect_charset(bytes: &[u8]) -> Charset {
    let sample = &bytes[..bytes.len().min(32)];
    detect_mark(sample)
        .map(|(_, charset, _)| charset)
        .or_else(|| detect_by_content(sample))
        .unwrap_or(Charset::Utf8)
}

/// UnicodeDetector.detectByContent. The UTF-32 checks are copied as written.
fn detect_by_content(buffer: &[u8]) -> Option<Charset> {
    let size = buffer.len();
    let mut i = 0;
    let mut utf8 = true;
    while i + 3 < size {
        let c0 = buffer[i];
        if (0x01..=0x7f).contains(&c0) {
            i += 1;
            continue;
        }
        let c1 = buffer[i + 1];
        if (0xc0..0xe0).contains(&c0) && c1 & 0xc0 == 0x80 {
            i += 2;
            continue;
        }
        let c2 = buffer[i + 2];
        if (0xe0..0xf0).contains(&c0) && c1 & 0xc0 == 0x80 && c2 & 0xc0 == 0x80 {
            if c0 == 0xed && (0xa0..=0xbf).contains(&c1) {
                utf8 = false;
                break;
            }
            i += 3;
            continue;
        }
        let c3 = buffer[i + 3];
        if (0xf0..0xf8).contains(&c0) && c1 & 0xc0 == 0x80 && c2 & 0xc0 == 0x80 && c3 & 0xc0 == 0x80
        {
            i += 4;
            continue;
        }
        utf8 = false;
        break;
    }
    if utf8 {
        return Some(Charset::Utf8);
    }
    if (0..size.saturating_sub(1))
        .step_by(2)
        .all(|i| buffer[i] == 0 && buffer[i + 1] == 0x10)
    {
        return Some(Charset::Utf32Be);
    }
    if (2..size.saturating_sub(1))
        .step_by(2)
        .all(|i| buffer[i] == 0x10 && buffer[i + 1] == 0)
    {
        return Some(Charset::Utf32Le);
    }
    None
}
