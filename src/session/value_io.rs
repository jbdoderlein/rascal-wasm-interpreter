//! Text value input. Reference: ValueIO.rsc and Prelude.readTextValueString.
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
        &self,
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
}
