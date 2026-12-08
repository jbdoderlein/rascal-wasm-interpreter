//! Read bundled sources, project resources, and session-local memory files.
use super::*;
use crate::{location::SourceLocationValue, ResourceError, ResourceRequest, MAX_RESOURCE_BYTES};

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
        let bytes = match location.scheme() {
            "memory" => self.session.memory_files.read(location).map_err(fail)?,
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
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, member) = name
            .rsplit_once("::")
            .map_or((None, name), |(module, member)| (Some(module), member));
        if !matches!(
            member,
            "readFile"
                | "writeFile"
                | "exists"
                | "isDirectory"
                | "isFile"
                | "mkDirectory"
                | "lastModified"
        ) || !super::library::module_available("IO", qualification, &self.session.imports)
        {
            return None;
        }
        if member != "readFile" {
            return Some(self.memory_call(member, args, keywords, span));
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

    fn memory_call(
        &mut self,
        member: &str,
        args: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let [TypedValue {
            value: Value::Location(location),
            ..
        }, remaining @ ..] = args
        else {
            return Err(self.error(span, "CallFailed", format!("{member} requires a location.")));
        };
        let predicate = matches!(member, "exists" | "isDirectory" | "isFile");
        if member != "writeFile" && !remaining.is_empty() {
            return Err(self.error(
                span,
                "CallFailed",
                format!("{member} requires one location."),
            ));
        }
        for (name, value) in keywords {
            if member != "writeFile" || name != "charset" {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    format!("{member} does not declare keyword parameter {name:?}."),
                ));
            }
            let Value::String(encoding) = &value.value else {
                return Err(self.error(span, "UnexpectedType", "The charset must be a string."));
            };
            if !matches!(encoding.to_ascii_uppercase().as_str(), "UTF-8" | "UTF8") {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Memory file writes support UTF-8.",
                ));
            }
        }
        if matches!(location.scheme(), "error" | "unknown") {
            if predicate {
                return Ok(TypedValue::plain(Value::Boolean(false)));
            }
            if member == "lastModified" {
                let message = if location.scheme() == "error" {
                    "Unsupported scheme 'error'"
                } else {
                    "The unknown scheme cannot be read/written to, it indicates someone didn't know the location"
                };
                return Err(self.resource_failure(
                    location,
                    ResourceError::Io(message.into()),
                    span,
                    false,
                ));
            }
        }
        if location.scheme() != "memory" {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                format!(
                    "{member} does not support the {:?} scheme.",
                    location.scheme()
                ),
            ));
        }
        self.check(span)?;
        let result = match member {
            "mkDirectory" => self
                .session
                .memory_files
                .store(location, None)
                .map(|()| Value::Void),
            "writeFile" => {
                if location.defined("offset").unwrap_or(false) {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Memory file writes require a location without a source range.",
                    ));
                }
                let mut bytes = Vec::new();
                for arg in remaining {
                    self.check(span)?;
                    if let Value::String(text) = &arg.value {
                        bytes.extend_from_slice(text.as_bytes());
                    } else if let Some(text) = arg.value.tree_yield() {
                        bytes.extend_from_slice(text.as_bytes());
                    } else {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "Memory file writes support strings and syntax trees.",
                        ));
                    }
                }
                self.session
                    .memory_files
                    .store(location, Some(bytes))
                    .map(|()| Value::Void)
            }
            _ => {
                let entry = self.session.memory_files.get(location);
                if predicate {
                    match entry {
                        Ok(entry) => Ok(Value::Boolean(match member {
                            "isFile" => entry.bytes.is_some(),
                            "isDirectory" => entry.bytes.is_none(),
                            _ => true,
                        })),
                        Err(ResourceError::NotFound | ResourceError::Io(_)) => {
                            Ok(Value::Boolean(false))
                        }
                        Err(error) => Err(error),
                    }
                } else {
                    entry.and_then(|entry| {
                        crate::datetime::DateTimeValue::from_epoch_millis(entry.modified)
                            .map(|date| Value::DateTime(Box::new(date)))
                            .map_err(|error| ResourceError::Io(error.message))
                    })
                }
            }
        };
        result
            .map(TypedValue::plain)
            .map_err(|error| self.resource_failure(location, error, span, false))
    }
}
