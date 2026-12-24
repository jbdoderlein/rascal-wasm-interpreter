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
                Value::Real(r) => Ok((**r).clone()),
                Value::Rational(r) => r.decimal(precision),
                Value::Integer(n) => Decimal::integer(&n.big()),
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
                "+" => Value::Real(Box::new(
                    a.add(&b, false).map_err(|m| self.decimal_error(m, span))?,
                )),
                "-" => Value::Real(Box::new(
                    a.add(&b, true).map_err(|m| self.decimal_error(m, span))?,
                )),
                "*" => Value::Real(Box::new(
                    a.multiply(&b).map_err(|m| self.decimal_error(m, span))?,
                )),
                "/" => Value::Real(Box::new(a.divide(&b, precision).map_err(arithmetic_error)?)),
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

    pub(super) fn numeric_range(
        &self,
        mut first: TypedValue,
        second: Option<TypedValue>,
        mut last: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let start = first.ty.unlabel();
        let end = last.ty.unlabel();
        let numeric = |ty: &Type| matches!(ty, Type::Int | Type::Real | Type::Rat | Type::Num);
        if !numeric(start)
            || !numeric(end)
            || matches!(
                (start, end),
                (Type::Rat, Type::Int | Type::Real | Type::Num)
            )
            || second.is_some() && matches!((start, end), (Type::Int, Type::Rat))
        {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                format!(
                    "Range construction is not supported on {} and {}.",
                    start.name(),
                    end.name()
                ),
            ));
        }

        // RealResult widens the integer endpoint for these dispatches.
        if matches!((start, end), (Type::Int, Type::Real)) {
            first = self.range_real(first, span)?;
        } else if second.is_some() && matches!((start, end), (Type::Real, Type::Int)) {
            last = self.range_real(last, span)?;
        }

        // The JVM range loop operates on INumber values. The declared types
        // select the dispatch above and determine the result list type.
        let op = |op, left: &Value, right: &Value| {
            let left = TypedValue::plain(left.clone());
            let right = TypedValue::plain(right.clone());
            self.numeric_binary(op, &left, &right, span).map_or_else(
                || self.binary(op, left.value, right.value, span),
                |result| result.map(|value| value.value),
            )
        };
        let second = if let Some(second) = second {
            if !numeric(second.ty.unlabel()) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    format!("Expected num, but got {}.", second.ty.name()),
                ));
            }
            second
        } else {
            let ascending = matches!(op("<", &first.value, &last.value)?, Value::Boolean(true));
            let one = BigInt::from(1);
            let (unit, ty) = match last.ty.unlabel() {
                Type::Real => (
                    Value::Real(Box::new(Decimal {
                        coefficient: BigInt::from(10),
                        scale: 1,
                    })),
                    Type::Real.lub(&first.ty),
                ),
                Type::Rat if ascending => {
                    if matches!(first.ty.unlabel(), Type::Int) {
                        return Err(self.error(
                            span,
                            "ClassCastException",
                            "The rational second value does not match the declared int type.",
                        ));
                    }
                    (
                        Value::Rational(Box::new(Rational::integer(&one))),
                        first.ty.clone(),
                    )
                }
                _ => (Value::Integer(one.into()), first.ty.clone()),
            };
            TypedValue {
                value: op(if ascending { "+" } else { "-" }, &first.value, &unit)?,
                ty,
            }
        };
        let ty = Type::List(Shared::from(second.ty.lub(&first.ty.lub(&last.ty))));
        let value = match (first.value, second.value, last.value) {
            (Value::Integer(first), Value::Integer(second), Value::Integer(last)) => {
                self.integer_range(first, second, last, span)?
            }
            (mut first, second, last) => {
                let step = op("-", &second, &first)?;
                let zero = op("-", &step, &step)?;
                let compare = if matches!(op(">", &step, &zero)?, Value::Boolean(true)) {
                    "<"
                } else if matches!(op("<", &step, &zero)?, Value::Boolean(true)) {
                    ">"
                } else {
                    return Ok(TypedValue {
                        value: Value::List(vec![].into()),
                        ty,
                    });
                };
                let mut values = Vec::new();
                while matches!(op(compare, &first, &last)?, Value::Boolean(true)) {
                    self.check(span)?;
                    let next = op("+", &first, &step)?;
                    values.push(first);
                    first = next;
                }
                Value::List(values.into())
            }
        };
        Ok(TypedValue { value, ty })
    }

    fn range_real(&self, value: TypedValue, span: Span) -> Result<TypedValue, ExecutionError> {
        let value = self.integer_value(value, span)?;
        let real =
            Decimal::integer(&value.big()).map_err(|message| self.decimal_error(message, span))?;
        Ok(TypedValue::plain(Value::Real(Box::new(real))))
    }

    fn rational_binary(
        &self,
        op: &str,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let rational = |value: &Value| match value {
            Value::Rational(value) => (**value).clone(),
            Value::Integer(value) => Rational::integer(&value.big()),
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
        let value = Value::Rational(Box::new(result.map_err(|message| {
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
        })?));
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
