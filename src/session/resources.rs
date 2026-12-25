//! Read bundled sources, project resources, and session-local memory files.
use super::*;
use crate::{
    location::SourceLocationValue,
    unicode::{self, Charset},
    ResourceError, ResourceRequest, MAX_RESOURCE_BYTES,
};

impl Evaluator<'_> {
    pub(super) fn resource_failure(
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
                vec![Value::Location(location.clone().into())],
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
        let bytes = match location.scheme() {
            _ if self.session.files.supports_stream(location) => self
                .session
                .files
                .read(location, self.interrupt)
                .map_err(fail)?,
            "stdlib" => {
                let uri = location.uri();
                let source = uri
                    .strip_prefix("stdlib:///")
                    .and_then(|path| path.strip_suffix(".rsc"))
                    .filter(|path| !path.contains([':', '?', '#']))
                    .and_then(|path| crate::standard_library::source(&path.replace('/', "::")))
                    .ok_or_else(|| fail(ResourceError::NotFound))?;
                source.as_bytes().to_vec()
            }
            _ => {
                let request = ResourceRequest::from_location(location).map_err(fail)?;
                let reader = self.session.resource_reader.as_ref().ok_or_else(|| {
                    fail(ResourceError::Unsupported(
                        "No project resource reader is configured.".into(),
                    ))
                })?;
                reader.read(&request, self.interrupt).map_err(fail)?
            }
        };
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
        charset: Option<Charset>,
    ) -> Result<String, ExecutionError> {
        let text = self.resource_decoded(location, span, parsing, charset)?;
        self.check(span)?;
        let mut result = String::with_capacity(text.len());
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

    /// UnicodeInputStreamReader on the complete file, also for a location with a source range.
    pub(super) fn resource_decoded(
        &self,
        location: &SourceLocationValue,
        span: Span,
        parsing: bool,
        charset: Option<Charset>,
    ) -> Result<String, ExecutionError> {
        let fail = |error| self.resource_failure(location, error, span, parsing);
        let bytes = self.resource_bytes(location, span, parsing)?;
        Ok(match charset {
            None => unicode::decode_inferred(&bytes),
            Some(charset) => unicode::decode_with(charset, &bytes).map_err(|error| {
                fail(match error {
                    unicode::DecodeError::Mismatch(found) => ResourceError::Io(format!(
                        "The requested encoding was {} but the file contained a BOM for {found}.",
                        charset.name()
                    )),
                    unicode::DecodeError::Unsupported => ResourceError::Unsupported(format!(
                        "The file starts with a UTF-8 byte order mark, but the requested encoding is {}.",
                        charset.name()
                    )),
                })
            })?,
        })
    }
}
