//! Numeric operations from util/Math.rsc and its fixed JVM bindings.
use super::*;
use crate::standard_library::{linked, require};
use crate::{
    decimal::{Decimal, PRECISION},
    decimal_math,
    rational::Rational,
};
use num_traits::Signed;

pub(super) fn exports(name: &str) -> bool {
    matches!(
        name,
        "abs"
            | "arbInt"
            | "arbRat"
            | "arbReal"
            | "ceil"
            | "cos"
            | "denominator"
            | "E"
            | "exp"
            | "fitDouble"
            | "floor"
            | "ln"
            | "log"
            | "log2"
            | "log10"
            | "max"
            | "min"
            | "nroot"
            | "numerator"
            | "PI"
            | "pow"
            | "precision"
            | "remainder"
            | "round"
            | "scale"
            | "sin"
            | "sqrt"
            | "tan"
            | "toInt"
            | "toRat"
            | "toReal"
            | "toString"
            | "unscaled"
    )
}

/// Java Double.toString: plain text for 1e-3 <= |x| < 1e7, else `d.dddEn`.
/// Both forms have at least one fraction digit.
fn java_double_text(x: f64) -> String {
    if x == 0.0 || (1e-3..1e7).contains(&x.abs()) {
        let text = format!("{x}");
        if text.contains('.') {
            text
        } else {
            format!("{text}.0")
        }
    } else {
        let text = format!("{x:e}");
        let (mantissa, exponent) = text.split_once('e').expect("exponent form");
        let mantissa = if mantissa.contains('.') {
            mantissa.to_string()
        } else {
            format!("{mantissa}.0")
        };
        format!("{mantissa}E{exponent}")
    }
}

fn numeric_value(value: &Value) -> bool {
    matches!(
        value,
        Value::Integer(_) | Value::Rational(_) | Value::Real(_)
    )
}

fn decimal(value: &Value) -> Result<Decimal, &'static str> {
    match value {
        Value::Integer(value) => Decimal::integer(&value.big()),
        Value::Rational(value) => value.decimal(PRECISION),
        Value::Real(value) => Ok((**value).clone()),
        _ => unreachable!("The Math signature requires a number."),
    }
}

fn truncate(value: &Value) -> Result<(BigInt, bool), &'static str> {
    match value {
        Value::Integer(value) => Ok((value.big().into_owned(), false)),
        Value::Rational(value) => {
            let (numerator, denominator) = value.parts();
            if denominator.is_zero() {
                return Err("/ by zero");
            }
            Ok((
                &numerator / &denominator,
                !(&numerator % denominator).is_zero(),
            ))
        }
        Value::Real(value) => {
            let integer = value.truncated_coefficient(0)?;
            let fractional = !value.cmp(&Decimal::integer(&integer)?)?.is_eq();
            Ok((integer, fractional))
        }
        _ => unreachable!("The Math signature requires a number."),
    }
}

impl Evaluator<'_> {
    pub(super) fn math_call(
        &self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !self.session.imports.contains("util::Math")
            || qualification.is_some_and(|q| q != "util::Math")
            || !exports(name)
        {
            return None;
        }
        if qualification.is_none()
            && (matches!(name, "min" | "max")
                && (args.len() != 2 || args.iter().any(|arg| !numeric_value(&arg.value)))
                || matches!(name, "toInt" | "toReal" | "toString")
                    && args
                        .first()
                        .is_some_and(|arg| !arg.ty.is_subtype_of(&Type::Num)))
        {
            return None;
        }
        Some(self.math_result(name, args, span))
    }

    fn math_result(
        &self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "util::Math", name, span);
        self.check(span)?;
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a Math signature.",
            )
        };
        let conversion_error = |message| {
            if matches!(
                message,
                "/ by zero" | "Division by zero" | "Illegal fraction 0/0"
            ) {
                self.math_java_error("ArithmeticException", message, span)
            } else {
                self.decimal_error(message, span)
            }
        };
        let math_error = |message| match message {
            "Interrupted" => self.error(span, "Interrupted", "Execution was interrupted."),
            "x < 0"
            | "BigInteger divide by zero"
            | "Division impossible"
            | "x should be between -(pi/2) and (pi/2)"
            | "Division by zero"
            | "/ by zero"
            | "Division undefined"
            | "Invalid operation"
            | "x <= 0" => self.runtime_error(
                span,
                "ArithmeticException",
                message,
                vec![Value::String(message.into())],
            ),
            _ => self.decimal_error(message, span),
        };
        let computed = |result: Result<Decimal, &'static str>| {
            result.map(|n| Value::Real(Box::new(n))).map_err(math_error)
        };
        let number = |arg: &TypedValue| {
            if !arg.ty.is_subtype_of(&Type::Num) || !numeric_value(&arg.value) {
                return Err(fail());
            }
            let result = decimal(&arg.value);
            if matches!(
                name,
                "cos"
                    | "exp"
                    | "ln"
                    | "log"
                    | "log10"
                    | "log2"
                    | "nroot"
                    | "pow"
                    | "scale"
                    | "sin"
                    | "sqrt"
                    | "tan"
            ) {
                result.map_err(math_error)
            } else {
                result.map_err(conversion_error)
            }
        };
        let integer = |arg: &TypedValue| match &arg.value {
            Value::Integer(value) if arg.ty.unlabel() == &Type::Int => Ok(value.big().into_owned()),
            _ => Err(fail()),
        };
        let value = match (name, args) {
            ("abs", [arg]) => {
                let value = match &arg.value {
                    Value::Integer(value) if value.is_negative() => Value::Integer(-value),
                    Value::Real(value) if value.coefficient.is_negative() => {
                        Value::Real(Box::new(value.negate()))
                    }
                    Value::Rational(value) if value.parts().0.is_negative() => {
                        Value::Rational(Box::new(value.clone().negate()))
                    }
                    Value::Integer(_) | Value::Rational(_) | Value::Real(_) => arg.value.clone(),
                    _ => return Err(fail()),
                };
                return Ok(TypedValue {
                    ty: if arg.ty.is_subtype_of(&Type::Num) {
                        arg.ty.clone()
                    } else {
                        value.ty()
                    },
                    value,
                });
            }
            ("ceil" | "floor" | "toInt", [arg])
                if numeric_value(&arg.value)
                    && (name != "toInt" || arg.ty.is_subtype_of(&Type::Num)) =>
            {
                let (mut value, fractional) = truncate(&arg.value).map_err(conversion_error)?;
                if fractional {
                    let negative = match &arg.value {
                        Value::Real(value) => value.coefficient.is_negative(),
                        Value::Rational(value) => value.parts().0.is_negative(),
                        _ => false,
                    };
                    if negative && name == "floor" {
                        value -= 1;
                    } else if !negative && name == "ceil" {
                        value += 1;
                    }
                }
                Value::Integer(value.into())
            }
            ("toReal", [arg]) => Value::Real(Box::new(number(arg)?)),
            ("toString", [arg])
                if arg.ty.is_subtype_of(&Type::Num) && numeric_value(&arg.value) =>
            {
                Value::String(arg.value.display())
            }
            (
                "numerator" | "denominator" | "remainder",
                [TypedValue {
                    ty,
                    value: Value::Rational(value),
                }],
            ) if ty.unlabel() == &Type::Rat => {
                let (numerator, denominator) = value.parts();
                Value::Integer(match name {
                    "numerator" => numerator.into(),
                    "denominator" => denominator.into(),
                    "remainder" if !denominator.is_zero() => (numerator % denominator).into(),
                    "remainder" => return Err(conversion_error("/ by zero")),
                    _ => unreachable!(),
                })
            }
            ("toRat", [a, b]) => Value::Rational(Box::new(
                Rational::new(integer(a)?, integer(b)?).map_err(conversion_error)?,
            )),
            ("precision", [arg, precision])
                if arg.ty.is_subtype_of(&Type::Num) && numeric_value(&arg.value) =>
            {
                let precision = integer(precision)?.to_i32().ok_or_else(|| {
                    self.math_java_error("ArithmeticException", "BigInteger out of int range", span)
                })?;
                if precision < 0 {
                    return Err(self.math_java_error(
                        "IllegalArgumentException",
                        "Digits < 0",
                        span,
                    ));
                }
                if matches!(arg.value, Value::Rational(_)) {
                    return Err(self.math_java_error(
                        "NumberFormatException",
                        "Character r is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark.",
                        span,
                    ));
                }
                Value::Real(Box::new(
                    number(arg)?
                        .round_significant(precision as usize, false)
                        .map_err(conversion_error)?,
                ))
            }
            ("precision" | "scale" | "round", [arg]) => {
                let n = number(arg)?;
                Value::Integer(match name {
                    "precision" => n.precision().into(),
                    "scale" => n.scale.into(),
                    "round" => n.round_integer().map_err(conversion_error)?.into(),
                    _ => unreachable!(),
                })
            }
            (
                "unscaled",
                [TypedValue {
                    ty,
                    value: Value::Real(n),
                }],
            ) if ty.unlabel() == &Type::Real => Value::Integer(n.coefficient.clone().into()),
            // Math.fitDouble: values.real(r.doubleValue()), which is BigDecimal.valueOf.
            ("fitDouble", [arg]) if arg.ty.unlabel() == &Type::Real => {
                let Value::Real(n) = &arg.value else {
                    return Err(fail());
                };
                let x: f64 = n.repr().trim_end_matches('.').parse().map_err(|_| fail())?;
                if x.is_infinite() {
                    // The Java message text has no interpolation.
                    let message = "<r> is outside of float boundaries";
                    return Err(self.runtime_error(
                        span,
                        "ArithmeticException",
                        message,
                        vec![Value::String(message.into())],
                    ));
                }
                computed(Decimal::parse(&java_double_text(x)))?
            }
            ("PI", []) => computed(decimal_math::pi())?,
            // BigDecimalCalculations.E rounded to the default scale.
            ("E", []) => computed(Decimal::parse("2.7182818285"))?,
            ("sin" | "cos" | "sqrt" | "tan" | "exp" | "ln", [arg])
                if const { linked("util::Math", &["sin", "cos", "sqrt", "tan", "exp", "ln"]) } =>
            {
                let n = number(arg)?;
                let operation = match name {
                    "sin" => decimal_math::sin,
                    "cos" => decimal_math::cos,
                    "sqrt" => decimal_math::sqrt,
                    "exp" => decimal_math::exp,
                    "ln" => decimal_math::ln,
                    "tan" => decimal_math::tan,
                    _ => unreachable!(),
                };
                computed(operation(&n, self.interrupt))?
            }
            ("log", [arg, base]) if const { linked("util::Math", &["log"]) } => computed(
                decimal_math::log(&number(arg)?, &number(base)?, self.interrupt),
            )?,
            ("log2" | "log10", [arg]) if const { linked("util::Math", &["log2", "log10"]) } => {
                let base = Decimal::parse(if name == "log2" { "2.0" } else { "10.0" })
                    .expect("A valid logarithm base.");
                computed(decimal_math::log(&number(arg)?, &base, self.interrupt))?
            }
            ("nroot", [arg, index]) if const { linked("util::Math", &["nroot"]) } => computed(
                decimal_math::nroot(&number(arg)?, &integer(index)?, self.interrupt),
            )?,
            ("pow", [arg, exponent])
                if const { linked("util::Math", &["pow"]) }
                    && exponent.ty.unlabel() == &Type::Real =>
            {
                computed(decimal_math::real_power(
                    &number(arg)?,
                    &number(exponent)?,
                    self.interrupt,
                ))?
            }
            ("pow", [arg, exponent])
                if const { linked("util::Math", &["pow"]) }
                    && exponent.ty.unlabel() == &Type::Int =>
            {
                let base = number(arg)?;
                let exponent = integer(exponent)?.to_i32().ok_or_else(|| {
                    self.runtime_error(
                        span,
                        "ArithmeticException",
                        "BigInteger out of int range",
                        vec![Value::String("BigInteger out of int range".into())],
                    )
                })?;
                computed(decimal_math::integer_power(&base, exponent, self.interrupt))?
            }
            ("min" | "max", [a, b]) if numeric_value(&a.value) && numeric_value(&b.value) => {
                let op = if name == "min" { "<" } else { ">" };
                let selected = match (&a.value, &b.value) {
                    (Value::Integer(a), Value::Integer(b)) => {
                        if name == "min" {
                            a < b
                        } else {
                            a > b
                        }
                    }
                    _ => {
                        let a = TypedValue {
                            value: a.value.clone(),
                            ty: Type::Num,
                        };
                        let b = TypedValue {
                            value: b.value.clone(),
                            ty: Type::Num,
                        };
                        matches!(
                            self.numeric_binary(op, &a, &b, span).unwrap()?.value,
                            Value::Boolean(true)
                        )
                    }
                };
                let numeric_type = |arg: &TypedValue| {
                    if arg.ty.is_subtype_of(&Type::Num) {
                        arg.ty.clone()
                    } else {
                        arg.value.ty()
                    }
                };
                return Ok(TypedValue {
                    value: if selected { &a.value } else { &b.value }.clone(),
                    ty: numeric_type(a).lub(&numeric_type(b)),
                });
            }
            ("arbInt", []) => Value::Integer(self.math_random_integer(None, span)?.into()),
            ("arbInt", [limit]) => Value::Integer(
                self.math_random_integer(Some(&integer(limit)?), span)?
                    .into(),
            ),
            ("arbReal", []) => {
                // Java Random.nextDouble samples uniformly from the same 53-bit grid.
                let bits = self.math_random(1 << 53, span)?;
                computed(Decimal::parse(
                    &((bits as f64) / (1u64 << 53) as f64).to_string(),
                ))?
            }
            ("arbRat", []) | ("arbRat", [_, _]) => {
                let (a, b) = if let [a, b] = args {
                    (Some(integer(a)?), Some(integer(b)?))
                } else {
                    (None, None)
                };
                let numerator = self.math_random_integer(a.as_ref(), span)?;
                let denominator = self.math_random_integer(b.as_ref(), span)?;
                let denominator = if denominator.is_zero() {
                    BigInt::from(1)
                } else {
                    denominator
                };
                Value::Rational(Box::new(
                    Rational::new(numerator, denominator).map_err(conversion_error)?,
                ))
            }
            _ => return Err(fail()),
        };
        Ok(TypedValue::plain(value))
    }

    fn math_java_error(&self, class: &str, message: &str, span: Span) -> ExecutionError {
        self.runtime_error(
            span,
            "Java",
            message,
            vec![Value::String(class.into()), Value::String(message.into())],
        )
    }

    fn math_random(&self, bound: u64, span: Span) -> Result<u64, ExecutionError> {
        crate::entropy::random_below(bound).map_err(|message| {
            self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
        })
    }

    fn math_random_integer(
        &self,
        limit: Option<&BigInt>,
        span: Span,
    ) -> Result<BigInt, ExecutionError> {
        if let Some(limit) = limit {
            let bound = limit.to_i32().ok_or_else(|| {
                self.math_java_error("ArithmeticException", "BigInteger out of int range", span)
            })?;
            if bound <= 0 {
                return Err(self.math_java_error(
                    "IllegalArgumentException",
                    "bound must be positive",
                    span,
                ));
            }
            Ok(self.math_random(bound as u64, span)?.into())
        } else {
            Ok((self.math_random(1 << 32, span)? as u32 as i32).into())
        }
    }
}
