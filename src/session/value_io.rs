//! ValueIO bindings for text and binary values.
use super::*;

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
        keywords: &BTreeMap<String, TypedValue>,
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
            self.check(span)?;
            if matches!(name, "readBinaryValueFile" | "readValueFile") {
                return self.read_binary_value(name, args, keywords, span);
            }
            if name == "writeBinaryValueFile" {
                return self.write_binary_value(args, keywords, span);
            }
            if name != "readTextValueString" {
                return Err(self.error(span,"UnsupportedOperation","ValueIO file operations require a resource backend. This backend is not implemented."));
            }
            if !keywords.is_empty() {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    "readTextValueString does not declare keyword parameters.",
                ));
            }
            let empty = Value::Map(vec![].into());
            let (ty, definitions, text) =
                match args {
                    [TypedValue {
                        value: Value::String(text),
                        ..
                    }] => (Type::Value, &empty, text),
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
                    }, TypedValue {
                        value: Value::String(text),
                        ..
                    }] if datatype == "type"
                        && constructor == "type"
                        && arguments.len() == 1
                        && fields.len() == 2 =>
                    {
                        (arguments[0].clone(), &fields[1], text)
                    }
                    _ => return Err(self.error(
                        span,
                        "CallFailed",
                        "readTextValueString requires a string, or a reified type and a string.",
                    )),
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
                                let location =
                                    crate::location::SourceLocationValue::parse("unknown:///")
                                        .unwrap()
                                        .call(&[
                                            Value::Integer(offset.into()),
                                            Value::Integer(1.into()),
                                        ])
                                        .unwrap();
                                self.runtime_error(
                                    span,
                                    "ParseError",
                                    "The input is not a valid textual value.",
                                    vec![Value::Location(Box::new(location))],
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
        keywords: &BTreeMap<String, TypedValue>,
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

    fn write_binary_value(
        &mut self,
        args: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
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
        if location.scheme() != "memory" || location.defined("offset").unwrap_or(false) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Binary value writes require a memory location without a source range.",
            ));
        }
        let bytes = crate::binary_value::encode(
            &value.value,
            &self.session.datatypes,
            compression,
            self.interrupt,
        )
        .map_err(|error| self.binary_value_error(error, span))?;
        self.session
            .memory_files
            .store(location, Some(bytes))
            .map_err(|error| self.resource_failure(location, error, span, false))?;
        Ok(TypedValue::plain(Value::Void))
    }
}
