//! ValueIO bindings for text and binary values.
use super::*;
use crate::standard_library::require;

pub(super) fn exports(name: &str) -> bool {
    matches!(
        name,
        "readTextValueString"
            | "readValueFile"
            | "getFileLength"
            | "readBinaryValueFile"
            | "readTextValueFile"
            | "readTextValueFileWithEmbeddedTypes"
            | "writeBinaryValueFile"
            | "writeTextValueFile"
    )
}

impl Evaluator<'_> {
    pub(super) fn value_io_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, name) = name
            .rsplit_once("::")
            .map_or((None, name), |(q, n)| (Some(q), n));
        if !self.session.imports.contains("ValueIO")
            || qualification.is_some_and(|q| q != "ValueIO")
            || !exports(name)
        {
            return None;
        }
        Some((|| {
            require!(self, "ValueIO", name, span);
            self.check(span)?;
            if matches!(name, "readBinaryValueFile" | "readValueFile") {
                return self.read_binary_value(name, args, keywords, span);
            }
            if name == "writeBinaryValueFile" {
                return self.write_binary_value(args, keywords, span);
            }
            if name == "writeTextValueFile" {
                return self.write_text_value(args, keywords, span);
            }
            if !keywords.is_empty() {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    format!("{name} does not declare keyword parameters."),
                ));
            }
            if name == "getFileLength" {
                let [TypedValue {
                    value: Value::Location(location),
                    ..
                }] = args
                else {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "getFileLength requires a location.",
                    ));
                };
                let bytes = self.resource_bytes(location, span, true)?;
                return Ok(TypedValue::plain(Value::Integer(bytes.len().into())));
            }
            if !matches!(name, "readTextValueString" | "readTextValueFile") {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Reading text values with embedded types is not supported.",
                ));
            }
            let fail = || {
                self.error(
                    span,
                    "CallFailed",
                    if name == "readTextValueFile" {
                        "readTextValueFile requires a location and accepts a reified type before it."
                    } else {
                        "readTextValueString requires a string, or a reified type and a string."
                    },
                )
            };
            let empty = Value::Map(vec![].into());
            let (ty, definitions, input) = match args {
                [input] => (Type::Value, &empty, input),
                [TypedValue {
                    value:
                        Value::Data {
                            datatype,
                            constructor,
                            arguments,
                            fields,
                            ..
                        },
                    ..
                }, input]
                    if datatype == "type"
                        && constructor == "type"
                        && arguments.len() == 1
                        && fields.len() == 2 =>
                {
                    (arguments[0].clone(), &fields[1], input)
                }
                _ => return Err(fail()),
            };
            let file_text;
            let file_location;
            let (text, origin) = match (&input.value, name) {
                (Value::String(text), "readTextValueString") => {
                    file_location =
                        crate::location::SourceLocationValue::parse("unknown:///").unwrap();
                    (text, &file_location)
                }
                (Value::Location(location), "readTextValueFile") => {
                    file_text = self.resource_text(
                        location,
                        span,
                        true,
                        Some(crate::unicode::Charset::Utf8),
                    )?;
                    (&file_text, location.as_ref())
                }
                _ => return Err(fail()),
            };
            let constructor = |datatype: &str, name: &str| match self
                .qualified_constructor(datatype, name, span)
            {
                Ok(Some(TypedValue {
                    value: Value::Constructor(c),
                    ..
                })) => Some(c),
                _ => None,
            };
            let value =
                crate::text_value::read(text, &ty, definitions, self.interrupt, &constructor)
                    .map_err(|error| {
                        use crate::text_value::ReadError;
                        match error {
                            ReadError::Syntax(offset) => {
                                let location = origin
                                    .call(&[
                                        Value::Integer(offset.into()),
                                        Value::Integer(1.into()),
                                    ])
                                    .unwrap_or_else(|_| origin.clone());
                                self.runtime_error(
                                    span,
                                    "ParseError",
                                    "The input is not a valid textual value.",
                                    vec![Value::Location(location.into())],
                                )
                            }
                            ReadError::Type(message) => self.runtime_error(
                                span,
                                "IO",
                                message.clone(),
                                vec![Value::String(message)],
                            ),
                            ReadError::Unsupported(message) => {
                                self.error(span, "UnsupportedOperation", message)
                            }
                            ReadError::Interrupted => self.error(
                                span,
                                "Interrupted",
                                "Text value reading was interrupted.",
                            ),
                            ReadError::Limit => self.error(
                                span,
                                "ResourceLimit",
                                "The text value reader limit was reached.",
                            ),
                        }
                    })?;
            Ok(TypedValue { value, ty })
        })())
    }

    fn read_binary_value(
        &self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if !keywords.is_empty() {
            return Err(self.error(
                span,
                "UndeclaredKeywordParameter",
                format!("{name} does not declare keyword parameters."),
            ));
        }
        let (ty, location) = match args {
            [TypedValue { value: Value::Location(location), .. }] => (&Type::Value, location),
            [TypedValue { value: Value::Data { datatype, constructor, arguments, .. }, .. },
             TypedValue { value: Value::Location(location), .. }]
                if name == "readBinaryValueFile" && datatype == "type" && constructor == "type" && arguments.len() == 1 =>
            {
                (&arguments[0], location)
            }
            _ => return Err(self.error(span, "CallFailed", format!("{name} requires a source location and accepts a reified type before it when using readBinaryValueFile."))),
        };
        let bytes = self.resource_bytes(location, span, false)?;
        let resolve = |datatype: &str, name: &str, signature: &[(Type, String)]| {
            let resolved = self.qualified_constructor(datatype, name, span).ok()??;
            let matches = |constructor: &crate::value::Constructor| constructor.fields == signature;
            match resolved.value {
                Value::Constructor(constructor) if matches(&constructor) => Some(constructor),
                Value::Function(candidates) => {
                    candidates
                        .iter()
                        .find_map(|candidate| match &candidate.body {
                            FunctionBody::Constructor(constructor) if matches(constructor) => {
                                Some(constructor.clone())
                            }
                            _ => None,
                        })
                }
                _ => None,
            }
        };
        let value = crate::binary_value::decode(&bytes, self.interrupt, &resolve)
            .map_err(|error| self.binary_value_error(error, span))?;
        if !value.matches(ty) {
            let message = format!(
                "Requested type {}, but found {}",
                ty.name(),
                value.ty().name()
            );
            return Err(self.runtime_error(
                span,
                "IO",
                message.clone(),
                vec![Value::String(message)],
            ));
        }
        Ok(TypedValue {
            value,
            ty: ty.clone(),
        })
    }

    fn binary_value_error(&self, error: crate::binary_value::Error, span: Span) -> ExecutionError {
        use crate::binary_value::Error;
        match error {
            Error::Format(message) => {
                self.runtime_error(span, "IO", message, vec![Value::String(message.into())])
            }
            Error::Unsupported(message) => self.error(span, "UnsupportedOperation", message),
            Error::Limit => {
                self.error(span, "ResourceLimit", "The binary value limit was reached.")
            }
            Error::Interrupted => {
                self.error(span, "Interrupted", "Binary value IO was interrupted.")
            }
        }
    }

    fn write_text_value(
        &mut self,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if !keywords.is_empty() {
            return Err(self.error(
                span,
                "UndeclaredKeywordParameter",
                "writeTextValueFile does not declare keyword parameters.",
            ));
        }
        let [TypedValue {
            value: Value::Location(location),
            ..
        }, value] = args
        else {
            return Err(self.error(
                span,
                "CallFailed",
                "writeTextValueFile requires a location and a value.",
            ));
        };
        // getOutputStream ignores a source range: the write replaces the file.
        if location.scheme() != "memory" && !self.session.files.is_native(location) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Text value writes require a memory location or enabled native file access.",
            ));
        }
        let bytes = self
            .format_text_value(&value.value, false, span)?
            .into_bytes();
        self.store_file(location, bytes, span)?;
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn format_text_value(
        &self,
        value: &Value,
        indent: bool,
        span: Span,
    ) -> Result<String, ExecutionError> {
        crate::text_value::write(value, indent, self.interrupt).map_err(|error| {
            use crate::text_value::ReadError;
            match error {
                ReadError::Interrupted => {
                    self.error(span, "Interrupted", "Text value writing was interrupted.")
                }
                ReadError::Limit => self.error(
                    span,
                    "ResourceLimit",
                    "The text value writer limit was reached.",
                ),
                ReadError::Unsupported(message) => {
                    self.error(span, "UnsupportedOperation", message)
                }
                _ => unreachable!("The text writer does not parse values."),
            }
        })
    }

    fn write_binary_value(
        &mut self,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let [TypedValue {
            value: Value::Location(location),
            ..
        }, value] = args
        else {
            return Err(self.error(
                span,
                "CallFailed",
                "writeBinaryValueFile requires a location and a value.",
            ));
        };
        // Prelude.writeBinaryValueFile maps optimizeSharing to vallang StrongWithSharing.
        // This writer emits no reference windows. Readers get the same value either way.
        let mut compression = true;
        for (key, argument) in keywords {
            if key != "compression" && key != "optimizeSharing" {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    format!("writeBinaryValueFile does not declare keyword parameter {key:?}."),
                ));
            }
            let Value::Boolean(enabled) = argument.value else {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    format!("The {key} flag must have type bool."),
                ));
            };
            if key == "compression" {
                compression = enabled;
            }
        }
        // getOutputStream ignores a source range: the write replaces the file.
        if location.scheme() != "memory" && !self.session.files.is_native(location) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Binary value writes require a memory location or enabled native file access.",
            ));
        }
        let bytes = crate::binary_value::encode(
            &value.value,
            &self.session.datatypes,
            compression,
            self.interrupt,
        )
        .map_err(|error| self.binary_value_error(error, span))?;
        self.store_file(location, bytes, span)?;
        Ok(TypedValue::plain(Value::Void))
    }
}
