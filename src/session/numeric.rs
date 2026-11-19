//! Numeric result dispatch. Reference: RealResult, NumberResult, and IntegerResult.
use super::*;
use crate::decimal::Decimal;
use std::cmp::Ordering;
impl Evaluator<'_> {
    pub(super) fn decimal_error(&self, message: &str, span: Span) -> ExecutionError {
        self.error(
            span,
            if message.contains("limit") || message.contains("range") {
                "ResourceLimit"
            } else {
                "ArithmeticException"
            },
            message,
        )
    }
    pub(super) fn numeric_binary(
        &self,
        op: &str,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let numeric = |v: &Value| matches!(v, Value::Integer(_) | Value::Real(_));
        if !numeric(&left.value) || !numeric(&right.value) {
            return None;
        }
        let real = matches!(left.value, Value::Real(_)) || matches!(right.value, Value::Real(_));
        let num = matches!(left.ty.unlabel(), Type::Num) || matches!(right.ty.unlabel(), Type::Num);
        if !(real || num && matches!(op, "/" | "%" | "mod")) {
            return None;
        }
        if !matches!(
            op,
            "+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">=" | "%" | "mod"
        ) {
            return None;
        }
        Some((|| {
            self.check(span)?;
            if matches!(op, "%" | "mod") {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Remainder is not supported on real or declared num operands.",
                ));
            }
            if matches!(op, "==" | "!=")
                && matches!(left.ty.unlabel(), Type::Value)
                    != matches!(right.ty.unlabel(), Type::Value)
            {
                let same = left
                    .value
                    .equal(&right.value)
                    .map_err(|m| self.semantic(m, span))?;
                return Ok(TypedValue::plain(Value::Boolean(if op == "==" {
                    same
                } else {
                    !same
                })));
            }
            let decimal = |v: &Value| match v {
                Value::Real(r) => Ok(r.clone()),
                Value::Integer(n) => Decimal::integer(n),
                _ => unreachable!(),
            };
            let a = decimal(&left.value).map_err(|m| self.decimal_error(m, span))?;
            let b = decimal(&right.value).map_err(|m| self.decimal_error(m, span))?;
            let value = match op {
                "+" => Value::Real(a.add(&b, false).map_err(|m| self.decimal_error(m, span))?),
                "-" => Value::Real(a.add(&b, true).map_err(|m| self.decimal_error(m, span))?),
                "*" => Value::Real(a.multiply(&b).map_err(|m| self.decimal_error(m, span))?),
                "/" => Value::Real(a.divide(&b).map_err(|m| self.decimal_error(m, span))?),
                _ => {
                    let order = a.cmp(&b).map_err(|m| self.decimal_error(m, span))?;
                    Value::Boolean(match op {
                        "==" => order == Ordering::Equal,
                        "!=" => order != Ordering::Equal,
                        "<" => order == Ordering::Less,
                        "<=" => order != Ordering::Greater,
                        ">" => order == Ordering::Greater,
                        ">=" => order != Ordering::Less,
                        _ => unreachable!(),
                    })
                }
            };
            let ty = if num && matches!(value, Value::Real(_)) {
                Type::Num
            } else {
                value.ty()
            };
            Ok(TypedValue { value, ty })
        })())
    }
}
