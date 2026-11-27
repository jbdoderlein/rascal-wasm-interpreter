//! Read project text through the configured host provider.
use super::*;
use crate::{location::SourceLocationValue, ResourceError, ResourceRequest, MAX_RESOURCE_BYTES};

impl Evaluator<'_> {
    fn resource_failure(
        &self,
        location: &SourceLocationValue,
        error: ResourceError,
        span: Span,
        parsing: bool,
    ) -> ExecutionError {
        match error {
            ResourceError::NotFound if !parsing => self.runtime_error(
                span,
                "PathNotFound",
                "The resource file was not found.",
                vec![Value::Location(Box::new(location.clone()))],
            ),
            ResourceError::NotFound => self.runtime_error(
                span,
                "IO",
                "The resource file was not found.",
                vec![Value::String("The resource file was not found.".into())],
            ),
            ResourceError::Io(message) => {
                self.runtime_error(span, "IO", message.clone(), vec![Value::String(message)])
            }
            ResourceError::Unsupported(message) => {
                self.error(span, "UnsupportedOperation", message)
            }
            ResourceError::Interrupted => {
                self.error(span, "Interrupted", "The resource read was interrupted.")
            }
            ResourceError::Limit(message) => self.error(span, "ResourceLimit", message),
        }
    }

    pub(super) fn resource_bytes(
        &self,
        location: &SourceLocationValue,
        span: Span,
        parsing: bool,
    ) -> Result<Vec<u8>, ExecutionError> {
        self.check(span)?;
        let fail = |error| self.resource_failure(location, error, span, parsing);
        let request = ResourceRequest::from_location(location).map_err(fail)?;
        let reader = self.session.resource_reader.as_ref().ok_or_else(|| {
            fail(ResourceError::Unsupported(
                "No project resource reader is configured.".into(),
            ))
        })?;
        let bytes = reader.read(&request, self.interrupt).map_err(fail)?;
        self.check(span)?;
        if bytes.len() > MAX_RESOURCE_BYTES {
            return Err(fail(ResourceError::Limit(
                "The resource byte limit was reached.".into(),
            )));
        }
        Ok(bytes)
    }

    pub(super) fn resource_text(
        &self,
        location: &SourceLocationValue,
        span: Span,
        parsing: bool,
        infer_charset: bool,
    ) -> Result<String, ExecutionError> {
        let fail = |error| self.resource_failure(location, error, span, parsing);
        let bytes = self.resource_bytes(location, span, parsing)?;
        let non_utf8 = [
            (&[0, 0, 0xfe, 0xff][..], "UTF-32BE"),
            (&[0xff, 0xfe, 0, 0][..], "UTF-32LE"),
            (&[0xfe, 0xff][..], "UTF-16BE"),
            (&[0xff, 0xfe][..], "UTF-16LE"),
        ]
        .into_iter()
        .find(|(prefix, _)| bytes.starts_with(prefix));
        if let Some((_, encoding)) = non_utf8 {
            let message = format!(
                "The requested encoding was UTF-8 but the file contained a BOM for {encoding}."
            );
            return Err(fail(if infer_charset {
                ResourceError::Unsupported(
                    "Resource encoding inference supports UTF-8 only.".into(),
                )
            } else {
                ResourceError::Io(message)
            }));
        }
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
        let text = crate::resources::decode_utf8(bytes, self.interrupt).map_err(fail)?;
        let mut result = String::with_capacity(text.len());
        for _ in text.as_bytes().chunks(65536) {
            self.check(span)?;
        }
        if location.defined("offset").unwrap_or(false) {
            let number = |name| match location.read(name) {
                Ok((Value::Integer(n), _)) => n.to_usize().unwrap_or(usize::MAX),
                _ => 0,
            };
            let start = number("offset");
            let end = start.saturating_add(number("length"));
            for (index, ch) in text.chars().enumerate() {
                if index % 4096 == 0 {
                    self.check(span)?;
                }
                if index >= end {
                    break;
                }
                if index >= start {
                    result.push(ch);
                }
            }
        } else {
            result.push_str(&text);
        }
        Ok(result)
    }

    pub(super) fn resource_call(
        &self,
        name: &str,
        args: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let member = name.strip_prefix("IO::").unwrap_or(name);
        if member != "readFile" || !self.session.imports.contains("IO") {
            return None;
        }
        Some((|| {
            let [TypedValue {
                value: Value::Location(location),
                ..
            }] = args
            else {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "readFile requires one location argument.",
                ));
            };
            let mut charset = None;
            let mut infer = None;
            for (name, value) in keywords {
                match (name.as_str(), &value.value) {
                    ("charset", Value::String(encoding)) => {
                        charset = Some(encoding);
                    }
                    ("inferCharset", Value::Boolean(value)) => {
                        infer = Some(*value);
                    }
                    ("charset" | "inferCharset", _) => {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "readFile requires a string charset and a Boolean inferCharset option.",
                        ))
                    }
                    _ => {
                        return Err(self.error(
                            span,
                            "UndeclaredKeywordParameter",
                            format!("readFile does not declare keyword parameter {name:?}."),
                        ))
                    }
                }
            }
            let infer = infer.unwrap_or(charset.is_none());
            if !infer
                && charset.is_some_and(|encoding| {
                    !matches!(encoding.to_ascii_uppercase().as_str(), "UTF-8" | "UTF8")
                })
            {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Only UTF-8 resource decoding is supported.",
                ));
            }
            Ok(TypedValue::plain(Value::String(
                self.resource_text(location, span, false, infer)?,
            )))
        })())
    }
}
