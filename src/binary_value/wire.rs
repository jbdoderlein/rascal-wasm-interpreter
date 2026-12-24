//! Read the Vallang binary wire format used by the JVM ValueIO module.

use std::{borrow::Cow, collections::VecDeque, io::Read};

use crate::resources::MAX_RESOURCE_BYTES;

use super::Error;

pub(super) const FILE_HEADER: &[u8] = b"RV\x01\x00\x00";
pub(super) const WIRE_VERSION: &[u8] = &[1, 0, 0];
pub(super) const MAX_DEPTH: usize = 48;
const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
const MAX_WIRE_ITEMS: usize = 4_000_000;
const TAG_MASK: u32 = 7;
const MAX_TAGGED_LENGTH: u32 = u32::MAX >> 3;

#[derive(Debug)]
pub(super) struct Message<'a> {
    pub id: u32,
    pub fields: Vec<(u32, Field<'a>)>,
}

#[derive(Debug)]
pub(super) enum Field<'a> {
    Integer(i32),
    Text(&'a str),
    Bytes(&'a [u8]),
    Integers(Vec<u32>),
    Strings(Vec<&'a str>),
    Nested(Box<Message<'a>>),
    Messages(Vec<Message<'a>>),
}

pub(super) fn payload<'a>(
    bytes: &'a [u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<Cow<'a, [u8]>, Error> {
    let Some((&compression, body)) = bytes
        .strip_prefix(FILE_HEADER)
        .and_then(<[u8]>::split_first)
    else {
        return Err(Error::Format("Invalid Vallang binary file header."));
    };
    if body.len() > MAX_RESOURCE_BYTES {
        return Err(Error::Limit);
    }
    match compression {
        0 => Ok(Cow::Borrowed(body)),
        1 => {
            let mut decoder = flate2::bufread::GzDecoder::new(body);
            let output = read_compressed(&mut decoder, interrupt)?;
            if !decoder.get_ref().is_empty() {
                return Err(Error::Format("Unexpected bytes after the gzip member."));
            }
            Ok(Cow::Owned(output))
        }
        3 => {
            let mut decoder = ruzstd::decoding::StreamingDecoder::new_with_max_window_size(
                body,
                MAX_PAYLOAD_BYTES as u64,
            )
            .map_err(|_| Error::Format("Invalid Zstandard frame."))?;
            let output = read_compressed(&mut decoder, interrupt)?;
            if !decoder.get_ref().is_empty() {
                return Err(Error::Format("Unexpected bytes after the Zstandard frame."));
            }
            Ok(Cow::Owned(output))
        }
        _ => Err(Error::Unsupported(
            "Unsupported Vallang binary compression.",
        )),
    }
}

fn read_compressed(reader: &mut impl Read, interrupt: &dyn Fn() -> bool) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    let mut block = [0; 8192];
    loop {
        if interrupt() {
            return Err(Error::Interrupted);
        }
        let length = reader
            .read(&mut block)
            .map_err(|_| Error::Format("Invalid compressed Vallang data."))?;
        if length == 0 {
            return Ok(output);
        }
        if output.len() + length > MAX_PAYLOAD_BYTES {
            return Err(Error::Limit);
        }
        output.extend_from_slice(&block[..length]);
    }
}

pub(super) fn message<'a>(
    bytes: &'a [u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<Message<'a>, Error> {
    let remaining = bytes
        .strip_prefix(WIRE_VERSION)
        .ok_or(Error::Format("Unsupported Vallang wire version."))?;
    let mut reader = Reader {
        remaining,
        strings: VecDeque::new(),
        window: 0,
        interrupt,
        items: MAX_WIRE_ITEMS,
    };
    reader.window = reader.varint()? as usize;
    let message = reader.message(0)?;
    if !reader.remaining.is_empty() {
        return Err(Error::Format("Unexpected bytes after the Vallang message."));
    }
    Ok(message)
}

struct Reader<'a, 'f> {
    remaining: &'a [u8],
    strings: VecDeque<&'a str>,
    window: usize,
    interrupt: &'f dyn Fn() -> bool,
    items: usize,
}

impl<'a> Reader<'a, '_> {
    fn charge(&mut self, items: usize) -> Result<(), Error> {
        self.items = self.items.checked_sub(items).ok_or(Error::Limit)?;
        Ok(())
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let (bytes, rest) = self
            .remaining
            .split_at_checked(length)
            .ok_or(Error::Format("Truncated Vallang message."))?;
        self.remaining = rest;
        Ok(bytes)
    }

    fn varint(&mut self) -> Result<u32, Error> {
        let mut result = 0;
        for shift in (0..32).step_by(7) {
            let byte = self.take(1)?[0];
            if shift == 28 && byte > 15 {
                return Err(Error::Format("Invalid Vallang integer."));
            }
            result |= u32::from(byte & 127) << shift;
            if byte < 128 {
                return Ok(result);
            }
        }
        Err(Error::Format("Invalid Vallang integer."))
    }

    fn text(&mut self) -> Result<&'a str, Error> {
        let length = self.varint()? as usize;
        let text = std::str::from_utf8(self.take(length)?)
            .map_err(|_| Error::Format("Invalid UTF-8 in Vallang string."))?;
        if self.window > 0 {
            if self.strings.len() == self.window {
                self.strings.pop_front();
            }
            self.strings.push_back(text);
        }
        Ok(text)
    }

    fn previous_text(&self, distance: u32) -> Result<&'a str, Error> {
        self.strings
            .iter()
            .rev()
            .nth(distance as usize)
            .copied()
            .ok_or(Error::Format("Invalid Vallang string reference."))
    }

    fn message(&mut self, depth: usize) -> Result<Message<'a>, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        if (self.interrupt)() {
            return Err(Error::Interrupted);
        }
        self.charge(1)?;
        let start = self.varint()?;
        if start == 0 || start & TAG_MASK != 0 {
            return Err(Error::Format("Expected a Vallang message."));
        }
        let mut fields = Vec::new();
        loop {
            let tag = self.varint()?;
            if tag == 0 {
                break;
            }
            self.charge(1)?;
            let field = match tag & TAG_MASK {
                1 => {
                    let reference = self.varint()?;
                    if reference & TAG_MASK != 3 {
                        return Err(Error::Format("Invalid Vallang string reference."));
                    }
                    Field::Text(self.previous_text(reference >> 3)?)
                }
                2 => Field::Integer(self.varint()? as i32),
                3 => Field::Text(self.text()?),
                4 => Field::Nested(Box::new(self.message(depth + 1)?)),
                5 => self.repeated(depth)?,
                _ => return Err(Error::Format("Invalid Vallang field tag.")),
            };
            fields.push((tag >> 3, field));
        }
        Ok(Message {
            id: start >> 3,
            fields,
        })
    }

    fn repeated(&mut self, depth: usize) -> Result<Field<'a>, Error> {
        let tag = self.varint()?;
        let length = match tag >> 3 {
            MAX_TAGGED_LENGTH => self.varint()?,
            length => length,
        } as usize;
        if length > self.remaining.len() {
            return Err(Error::Format("Truncated Vallang sequence."));
        }
        if matches!(tag & TAG_MASK, 2 | 3) {
            self.charge(length)?;
        }
        match tag & TAG_MASK {
            0 => Ok(Field::Bytes(self.take(length)?)),
            2 => (0..length)
                .map(|_| self.varint())
                .collect::<Result<_, _>>()
                .map(Field::Integers),
            3 => (0..length)
                .map(|_| {
                    let tag = self.varint()?;
                    match tag & TAG_MASK {
                        1 => self.previous_text(tag >> 3),
                        3 => self.text(),
                        _ => Err(Error::Format("Invalid Vallang string sequence.")),
                    }
                })
                .collect::<Result<_, _>>()
                .map(Field::Strings),
            4 => (0..length)
                .map(|_| self.message(depth + 1))
                .collect::<Result<_, _>>()
                .map(Field::Messages),
            _ => Err(Error::Format("Invalid Vallang repeated field tag.")),
        }
    }
}
