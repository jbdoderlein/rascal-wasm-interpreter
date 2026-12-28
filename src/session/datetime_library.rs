//! Execute DateTime operations that have portable equivalents.
use super::*;
use crate::{datetime::DateTimeValue, datetime_native::DateTimeNative};

impl Evaluator<'_> {
    pub(super) fn datetime_function(
        &self,
        operation: DateTimeNative,
        name: &str,
        arguments: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let failure = |error: crate::datetime::DateError| match error.kind {
            "InvalidUseOfDate" | "InvalidUseOfTime" => self.runtime_error(
                span,
                error.kind,
                error.message.clone(),
                vec![Value::String(error.message)],
            ),
            _ => self.error(span, error.kind, error.message),
        };
        let wrap = |value| Value::DateTime(Box::new(value));
        let dt = |i: usize| match &arguments[i].value {
            Value::DateTime(value) => value.as_ref(),
            _ => unreachable!("The native declaration takes a datetime."),
        };
        let result = match operation {
            DateTimeNative::Now => {
                let millis = crate::benchmark::Benchmark::RealTime
                    .execute()
                    .map_err(|(kind, message)| self.error(span, kind, message))?;
                wrap(DateTimeValue::from_epoch_millis(millis).map_err(failure)?)
            }
            DateTimeNative::Date | DateTimeNative::Time | DateTimeNative::DateTime => {
                if matches!(
                    (operation, arguments.len()),
                    (DateTimeNative::Time, 4) | (DateTimeNative::DateTime, 7)
                ) {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "This datetime constructor requires the host default timezone.",
                    ));
                }
                let parts = arguments
                    .iter()
                    .map(|argument| match &argument.value {
                        Value::Integer(value) => value.to_i32().ok_or_else(|| {
                            self.error(
                                span,
                                "UnsupportedOperation",
                                "A datetime component is outside the JVM integer range.",
                            )
                        }),
                        _ => unreachable!("Datetime components have type int."),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let (date, time) = match *parts.as_slice() {
                    [y, m, d] => (Some([y, m, d]), None),
                    [h, m, s, ms, oh, om] => (None, Some([h, m, s, ms, oh, om])),
                    [y, mo, d, h, mi, s, ms, oh, om] => {
                        (Some([y, mo, d]), Some([h, mi, s, ms, oh, om]))
                    }
                    _ => unreachable!("The native declaration has a checked arity."),
                };
                wrap(DateTimeValue::from_parts(date, time).map_err(failure)?)
            }
            DateTimeNative::Join => wrap(dt(0).join(dt(1)).map_err(failure)?),
            DateTimeNative::Split => {
                let (date, time) = dt(0).split().map_err(failure)?;
                return Ok(TypedValue {
                    value: Value::Tuple(vec![wrap(date), wrap(time)].into()),
                    ty: Type::Tuple(
                        vec![
                            Type::Label(Shared::from(Type::DateTime), "date".into()),
                            Type::Label(Shared::from(Type::DateTime), "time".into()),
                        ]
                        .into(),
                    ),
                });
            }
            DateTimeNative::Print => {
                return self.print_datetime(name, dt(0), arguments.get(1), span);
            }
            _ => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    format!("DateTime::{name} is unavailable in this runtime."),
                ))
            }
        };
        Ok(TypedValue::plain(result))
    }

    /// Prelude.printDate, printTime, and printDateTime. The value must have the fields
    /// that the function prints. The JVM reports a missing date or time as
    /// DateTimePrintingError with a format string and as IllegalArgumentException without one.
    fn print_datetime(
        &self,
        name: &str,
        value: &DateTimeValue,
        pattern: Option<&TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        use crate::datetime_format::{format, Fields, FormatError};
        let (date, time) = value.binary_parts();
        let (default, fields, missing) = match name {
            "printDate" => ("yyyy-MM-dd", Fields { date, time: None }, date.is_none()),
            "printTime" => ("HH:mm:ss.SSSZ", Fields { date: None, time }, time.is_none()),
            _ => (
                "yyyy-MM-dd HH:mm:ss.SSSZ",
                Fields { date, time },
                date.is_none() || time.is_none(),
            ),
        };
        let pattern = match pattern.map(|p| &p.value) {
            Some(Value::String(text)) => Some(text.as_str()),
            Some(_) => unreachable!("The native declaration takes a format string."),
            None => None,
        };
        if missing {
            let message = format!("Cannot print {} with {name}.", value.display());
            return Err(match pattern {
                Some(_) => self.runtime_error(
                    span,
                    "DateTimePrintingError",
                    message.clone(),
                    vec![Value::String(message)],
                ),
                None => self.runtime_error(
                    span,
                    "Java",
                    "IllegalArgumentException",
                    vec![
                        Value::String("IllegalArgumentException".into()),
                        Value::String(message),
                    ],
                ),
            });
        }
        let text = format(pattern.unwrap_or(default), &fields).map_err(|error| {
            let detail = match error {
                FormatError::Unsupported(what) => format!("{what} is not supported"),
                // ICU fills the other fields from the current date or time.
                FormatError::Missing(part) => {
                    format!("{name} with {part} pattern letters is not supported")
                }
            };
            self.error(
                span,
                "UnsupportedOperation",
                format!("DateTime::{name}: {detail}."),
            )
        })?;
        Ok(TypedValue::plain(Value::String(text)))
    }
}
