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
                let (date, time) = match parts.as_slice() {
                    &[y, m, d] => (Some([y, m, d]), None),
                    &[h, m, s, ms, oh, om] => (None, Some([h, m, s, ms, oh, om])),
                    &[y, mo, d, h, mi, s, ms, oh, om] => {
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
                    ty: Type::Tuple(vec![
                        Type::Label(Box::new(Type::DateTime), "date".into()),
                        Type::Label(Box::new(Type::DateTime), "time".into()),
                    ]),
                });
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
}
