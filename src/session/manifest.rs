//! Read a JAR manifest's main attributes through the project resource provider.
use super::*;
use crate::{location::SourceLocationValue, ResourceError};

impl Evaluator<'_> {
    pub(super) fn read_manifest(
        &self,
        location: &SourceLocationValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let bytes = self.resource_bytes(location, span, true)?;
        let io_error = |message: &str| {
            self.runtime_error(span, "IO", message, vec![Value::String(message.into())])
        };
        let mut input = bytes.as_slice();
        let mut main = true;
        let mut needs_entry_name = false;
        let mut name = String::new();
        let mut value = Vec::new();
        let mut attrs = BTreeMap::<String, (Value, Value)>::new();
        while !input.is_empty() {
            self.check(span)?;
            // JDK 11 Manifest.FastInputStream uses a 512-byte line buffer.
            let width = input.len().min(512);
            let Some(end) = input[..width]
                .iter()
                .position(|b| matches!(b, b'\r' | b'\n'))
            else {
                if width == 512 {
                    return Err(io_error(if needs_entry_name {
                        "manifest line too long"
                    } else {
                        "line too long"
                    }));
                }
                break;
            };
            let line = &input[..end];
            let crlf = input[end] == b'\r' && end + 1 < width && input[end + 1] == b'\n';
            input = &input[end + 1 + usize::from(crlf)..];

            if line.is_empty() {
                main = false;
                needs_entry_name = true;
                continue;
            }
            if let Some(continued) = line.strip_prefix(b" ") {
                if name.is_empty() {
                    return Err(io_error("misplaced continuation line"));
                }
                value.extend_from_slice(continued);
            } else {
                let malformed = || {
                    io_error(if needs_entry_name {
                        "invalid manifest format"
                    } else {
                        "invalid header field"
                    })
                };
                let colon = line.iter().position(|b| *b == b':').ok_or_else(malformed)?;
                let data = line[colon + 1..].strip_prefix(b" ").ok_or_else(malformed)?;
                let key = &line[..colon];
                if needs_entry_name && !key.eq_ignore_ascii_case(b"Name") {
                    return Err(malformed());
                }
                if key.is_empty()
                    || key.len() > 70
                    || !key
                        .iter()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                {
                    let key: String = key.iter().copied().map(char::from).collect();
                    return Err(io_error(&format!("invalid header field name: {key}")));
                }
                name = std::str::from_utf8(key)
                    .expect("Manifest keys are ASCII.")
                    .into();
                value.extend_from_slice(data);
            }
            if input.starts_with(b" ") {
                continue;
            }

            if main {
                let decoded =
                    crate::resources::decode_utf8(&value, self.interrupt).map_err(|error| {
                        match error {
                            ResourceError::Interrupted => {
                                self.error(span, "Interrupted", "Manifest reading was interrupted.")
                            }
                            _ => unreachable!("The UTF-8 decoder replaces malformed input."),
                        }
                    })?;
                // Java replaces the value of a duplicate key and keeps its first spelling.
                attrs
                    .entry(name.to_ascii_lowercase())
                    .and_modify(|entry| entry.1 = Value::String(decoded.clone()))
                    .or_insert_with(|| {
                        (
                            Value::String(std::mem::take(&mut name)),
                            Value::String(decoded),
                        )
                    });
            }
            name.clear();
            value.clear();
            needs_entry_name = false;
        }
        Ok(TypedValue::plain(Value::Map(attrs.into_values().collect())))
    }
}
