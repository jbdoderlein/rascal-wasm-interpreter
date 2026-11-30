//! Numeric result dispatch for the pinned Rascal interpreter.
use super::*;
use crate::decimal::{Decimal, PRECISION};
use crate::rational::Rational;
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
        let numeric =
            |v: &Value| matches!(v, Value::Integer(_) | Value::Rational(_) | Value::Real(_));
        if !numeric(&left.value) || !numeric(&right.value) {
            return None;
        }
        let real = matches!(left.value, Value::Real(_)) || matches!(right.value, Value::Real(_));
        let rational =
            matches!(left.value, Value::Rational(_)) || matches!(right.value, Value::Rational(_));
        let num = matches!(left.ty.unlabel(), Type::Num) || matches!(right.ty.unlabel(), Type::Num);
        if !(real || rational || num && matches!(op, "/" | "%" | "mod")) {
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
                    "Remainder requires operands declared as int.",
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
            let types = (left.ty.unlabel(), right.ty.unlabel());
            if rational
                && matches!(
                    (op, types),
                    (
                        "!=",
                        (Type::Rat, Type::Int | Type::Real) | (Type::Int, Type::Rat)
                    ) | ("-" | "*" | "/", (Type::Rat, Type::Num))
                )
            {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    format!(
                        "Operator {op} is not supported on {} and {}.",
                        left.ty.name(),
                        right.ty.name()
                    ),
                ));
            }
            // INumber division widens an integer numerator and a rational denominator.
            let widen_division = op == "/"
                && num
                && matches!(
                    (&left.value, &right.value),
                    (Value::Integer(_), Value::Rational(_))
                );
            if rational && !real && !widen_division {
                return self.rational_binary(op, left, right, span);
            }
            let comparison = matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=");
            let precision = match (&left.value, &right.value) {
                (Value::Real(r), _) | (_, Value::Real(r)) if comparison || num && op != "/" => {
                    r.precision()
                }
                // RealResult.divideNumber requests 60 digits for this dispatch.
                _ if rational && op == "/" && matches!(types, (Type::Num, Type::Real)) => 60,
                _ => PRECISION,
            };
            let decimal = |v: &Value| match v {
                Value::Real(r) => Ok(r.clone()),
                Value::Rational(r) => r.decimal(precision),
                Value::Integer(n) => Decimal::integer(n),
                _ => unreachable!(),
            };
            let arithmetic_error = |message: &'static str| {
                if rational && op == "/" && !message.contains("limit") && !message.contains("range")
                {
                    self.runtime_error(
                        span,
                        "ArithmeticException",
                        message,
                        vec![Value::String(message.into())],
                    )
                } else {
                    self.decimal_error(message, span)
                }
            };
            let a = decimal(&left.value).map_err(arithmetic_error)?;
            let b = decimal(&right.value).map_err(arithmetic_error)?;
            let value = match op {
                "+" => Value::Real(a.add(&b, false).map_err(|m| self.decimal_error(m, span))?),
                "-" => Value::Real(a.add(&b, true).map_err(|m| self.decimal_error(m, span))?),
                "*" => Value::Real(a.multiply(&b).map_err(|m| self.decimal_error(m, span))?),
                "/" => Value::Real(a.divide(&b, precision).map_err(arithmetic_error)?),
                _ => comparison_value(op, a.cmp(&b).map_err(|m| self.decimal_error(m, span))?),
            };
            if matches!(types, (Type::Num, Type::Rat)) && matches!(op, "+" | "-" | "*") {
                return Err(self.error(
                    span,
                    "ClassCastException",
                    "The numeric result is real and the result type is rat.",
                ));
            }
            let ty = if num
                && matches!(value, Value::Real(_))
                && !(rational && matches!(types, (Type::Num, Type::Real)))
            {
                Type::Num
            } else {
                value.ty()
            };
            Ok(TypedValue { value, ty })
        })())
    }

    fn rational_binary(
        &self,
        op: &str,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let rational = |value: &Value| match value {
            Value::Rational(value) => value.clone(),
            Value::Integer(value) => Rational::integer(value),
            _ => unreachable!(),
        };
        let a = rational(&left.value);
        let b = rational(&right.value);
        if !matches!(op, "+" | "-" | "*" | "/") {
            let order = a.compare(&b).map_err(|m| self.decimal_error(m, span))?;
            return Ok(TypedValue::plain(comparison_value(op, order)));
        }
        let result = if op == "/" && matches!(&right.value, Value::Integer(n) if n.is_zero()) {
            Err("/ by zero")
        } else {
            a.arithmetic(op, &b)
        };
        let value = Value::Rational(result.map_err(|message| {
            if op == "/" {
                self.runtime_error(
                    span,
                    "ArithmeticException",
                    message,
                    vec![Value::String(message.into())],
                )
            } else {
                self.decimal_error(message, span)
            }
        })?);
        // RationalResult and NumberResult select the result type by dispatch.
        let ty = match (left.ty.unlabel(), right.ty.unlabel(), op) {
            (Type::Num, Type::Rat, "/") | (_, Type::Num, _) | (Type::Num, Type::Int, _) => {
                Type::Num
            }
            _ => Type::Rat,
        };
        Ok(TypedValue { value, ty })
    }
}

fn comparison_value(op: &str, order: Ordering) -> Value {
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
