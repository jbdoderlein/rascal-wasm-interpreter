//! Base32 and Base64 string functions from the pinned standard library.
use super::*;
use crate::standard_library::require;

const BASE32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

enum Charset {
    Utf8,
    Ascii,
    Latin1,
    Utf16,
    Utf16Be,
    Utf16Le,
}

impl Charset {
    fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "utf-8" | "utf8" | "unicode-1-1-utf-8" => Self::Utf8,
            "us-ascii" | "ascii" => Self::Ascii,
            "iso-8859-1" | "iso8859-1" | "latin1" | "l1" => Self::Latin1,
            "utf-16" | "utf16" | "unicode" => Self::Utf16,
            "utf-16be" | "utf16be" => Self::Utf16Be,
            "utf-16le" | "utf16le" => Self::Utf16Le,
            _ => return None,
        })
    }

    fn encode(&self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Ascii | Self::Latin1 => {
                let max = if matches!(self, Self::Ascii) {
                    0x7f
                } else {
                    0xff
                };
                text.chars()
                    .map(|c| if c as u32 <= max { c as u8 } else { b'?' })
                    .collect()
            }
            Self::Utf16 | Self::Utf16Be | Self::Utf16Le => {
                let mut bytes = Vec::new();
                if matches!(self, Self::Utf16) && !text.is_empty() {
                    bytes.extend([0xfe, 0xff]);
                }
                for unit in text.encode_utf16() {
                    let unit = if matches!(self, Self::Utf16Le) {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    };
                    bytes.extend(unit);
                }
                bytes
            }
        }
    }

    fn decode(&self, bytes: &[u8]) -> String {
        match self {
            Self::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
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
                let (bytes, little_endian) = match (self, bytes) {
                    (Self::Utf16, [0xff, 0xfe, rest @ ..]) => (rest, true),
                    (Self::Utf16, [0xfe, 0xff, rest @ ..]) => (rest, false),
                    (Self::Utf16Le, _) => (bytes, true),
                    _ => (bytes, false),
                };
                let units = bytes.chunks_exact(2).map(|pair| {
                    let pair = [pair[0], pair[1]];
                    if little_endian {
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
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn string_encoding_call(
        &self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, member) = crate::scopes::split_qualified(name)
            .map_or((None, name), |(module, member)| (Some(module), member));
        let (encoding, base32) = match member {
            "toBase32" => (true, true),
            "toBase64" => (true, false),
            "fromBase32" => (false, true),
            "fromBase64" => (false, false),
            _ => return None,
        };
        if !self.session.imports.contains("String") || qualification.is_some_and(|q| q != "String")
        {
            return None;
        }
        Some((|| {
            require!(self, "String", member, span);
            let [TypedValue {
                ty,
                value: Value::String(input),
            }] = args
            else {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "The encoding function requires one string.",
                ));
            };
            if ty.unlabel() != &Type::Str {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "The encoding function requires one string.",
                ));
            }
            let mut charset = Charset::Utf8;
            let mut padding = true;
            for (key, value) in keywords {
                match (key.as_str(), value.ty.unlabel(), &value.value) {
                    ("charset", Type::Str, Value::String(name)) => {
                        charset = Charset::parse(name).ok_or_else(|| {
                            self.error(
                                span,
                                "UnsupportedOperation",
                                format!("The charset {name:?} is not supported."),
                            )
                        })?;
                    }
                    ("includePadding", Type::Bool, Value::Boolean(flag)) if encoding => {
                        padding = *flag
                    }
                    ("charset", _, _) => {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The charset must be a string.",
                        ))
                    }
                    ("includePadding", _, _) if encoding => {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The includePadding option must be a Boolean.",
                        ));
                    }
                    _ => {
                        return Err(self.error(
                            span,
                            "UndeclaredKeywordParameter",
                            format!("{member} does not declare keyword parameter {key:?}."),
                        ))
                    }
                }
            }
            self.check(span)?;
            let result = if encoding {
                encode_base(&charset.encode(input), base32, padding, &mut || {
                    self.check(span)
                })?
            } else {
                let mut bytes = Vec::new();
                if base32 {
                    bytes = decode_base32(input, &mut || self.check(span))?;
                } else {
                    let encoded: Vec<_> = input.encode_utf16().map(|unit| unit as u8).collect();
                    // The pinned streaming decoder checks each 4096-byte block.
                    for block in encoded.chunks(4096) {
                        self.check(span)?;
                        decode_base64(block, &mut bytes).map_err(|message| {
                            self.runtime_error(
                                span,
                                "Java",
                                &message,
                                vec![
                                    Value::String("IllegalArgumentException".into()),
                                    Value::String(message.clone()),
                                ],
                            )
                        })?;
                    }
                }
                charset.decode(&bytes)
            };
            self.check(span)?;
            Ok(TypedValue::plain(Value::String(result)))
        })())
    }
}

/// Base32 (Apache Commons Codec) or Base64 (StreamingBase64) encoding.
/// `check` runs every 256 bytes.
pub(super) fn encode_base<E>(
    bytes: &[u8],
    base32: bool,
    padding: bool,
    check: &mut dyn FnMut() -> Result<(), E>,
) -> Result<String, E> {
    let (alphabet, width, block) = if base32 {
        (BASE32, 5, 8)
    } else {
        (BASE64, 6, 4)
    };
    let mut result = String::new();
    let mut bits = 0u16;
    let mut remaining = 0;
    for (i, byte) in bytes.iter().enumerate() {
        if i % 256 == 0 {
            check()?;
        }
        bits = (bits << 8) | u16::from(*byte);
        remaining += 8;
        while remaining >= width {
            remaining -= width;
            let index = usize::from(bits >> remaining) & (alphabet.len() - 1);
            result.push(char::from(alphabet[index]));
        }
    }
    if remaining > 0 {
        let index = usize::from(bits << (width - remaining)) & (alphabet.len() - 1);
        result.push(char::from(alphabet[index]));
    }
    if padding {
        result.extend(std::iter::repeat_n(
            '=',
            (block - result.len() % block) % block,
        ));
    }
    Ok(result)
}

/// Apache Commons Codec Base32 decoding in lenient mode: other characters are skipped,
/// and `=` ends the input. `check` runs every 256 bytes.
pub(super) fn decode_base32<E>(
    input: &str,
    check: &mut dyn FnMut() -> Result<(), E>,
) -> Result<Vec<u8>, E> {
    let mut bytes = Vec::new();
    let mut bits = 0u16;
    let mut remaining = 0;
    let mut digits = 0;
    for (i, byte) in input.bytes().enumerate() {
        if i % 256 == 0 {
            check()?;
        }
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a',
            b'2'..=b'7' => byte - b'2' + 26,
            b'=' => break,
            _ => continue,
        };
        digits += 1;
        bits = (bits << 5) | u16::from(digit);
        remaining += 5;
        if remaining >= 8 {
            remaining -= 8;
            bytes.push((bits >> remaining) as u8);
        }
    }
    // Apache Commons Codec's lenient mode emits a byte for a lone digit.
    if digits % 8 == 1 {
        bytes.push(((bits & 31) >> 2) as u8);
    }
    Ok(bytes)
}

pub(super) fn decode_base64(input: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
    if input.len() < 2 {
        return Err("Input byte[] should at least have 2 bytes for base64 bytes".into());
    }
    let mut bits = 0u16;
    let mut remaining = 0;
    let mut digits = 0;
    for (index, &byte) in input.iter().enumerate() {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                let end = match digits % 4 {
                    1 => break,
                    2 if input.get(index + 1) == Some(&b'=') => index + 2,
                    3 => index + 1,
                    _ => return Err("Input byte array has wrong 4-byte ending unit".into()),
                };
                if end < input.len() {
                    return Err(format!(
                        "Input byte array has incorrect ending byte at {end}"
                    ));
                }
                break;
            }
            _ => {
                let byte = i16::from(byte as i8);
                return Err(format!(
                    "Illegal base64 character {}{:x}",
                    if byte < 0 { "-" } else { "" },
                    byte.unsigned_abs()
                ));
            }
        };
        bits = (bits << 6) | u16::from(digit);
        digits += 1;
        remaining += 6;
        if remaining >= 8 {
            remaining -= 8;
            output.push((bits >> remaining) as u8);
        }
    }
    if digits % 4 == 1 {
        return Err("Last unit does not have enough valid bits".into());
    }
    Ok(())
}
