//! Decimal arithmetic for the pinned vallang BigDecimalValue subset.
//! Preserve coefficient and scale for collection equality. Numeric comparison ignores scale.
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use std::cmp::Ordering;

pub(crate) const PRECISION: usize = 10;
const MAX_DIGITS: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decimal {
    pub coefficient: BigInt,
    pub scale: i32,
}
impl Decimal {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let (base, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
        let exponent: i32 = exponent
            .parse()
            .map_err(|_| "The real exponent is outside the supported range.")?;
        let (negative, base) = if let Some(x) = base.strip_prefix('-') {
            (true, x)
        } else {
            (false, base.strip_prefix('+').unwrap_or(base))
        };
        let (whole, fraction) = base.split_once('.').unwrap_or((base, ""));
        if whole.len() + fraction.len() == 0
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|c| c.is_ascii_digit())
        {
            return Err("The real spelling is invalid.");
        }
        if whole.len() + fraction.len() > MAX_DIGITS {
            return Err("The real digit limit was reached.");
        }
        let scale = i32::try_from(fraction.len())
            .ok()
            .and_then(|n| n.checked_sub(exponent))
            .ok_or("The real scale is outside the supported range.")?;
        let mut coefficient = BigInt::parse_bytes(format!("{whole}{fraction}").as_bytes(), 10)
            .ok_or("The real spelling is invalid.")?;
        if negative {
            coefficient = -coefficient;
        }
        Ok(Self { coefficient, scale })
    }
    pub fn integer(value: &BigInt) -> Result<Self, &'static str> {
        Self::checked(value.clone(), 0)
    }
    pub fn precision(&self) -> usize {
        self.coefficient.magnitude().to_str_radix(10).len()
    }
    pub fn repr(&self) -> String {
        let mut text = self.json_number();
        if !text.contains(['.', 'e', 'E']) {
            text.push('.');
        }
        text
    }
    pub fn json_number(&self) -> String {
        let digits = self.coefficient.magnitude().to_str_radix(10);
        let adjusted = digits.len() as i64 - 1 - i64::from(self.scale);
        let sign = if self.coefficient.is_negative() {
            "-"
        } else {
            ""
        };
        if self.scale >= 0 && adjusted >= -6 {
            let split = digits.len() as i64 - i64::from(self.scale);
            if self.scale == 0 {
                format!("{sign}{digits}")
            } else if split > 0 {
                format!(
                    "{sign}{}.{}",
                    &digits[..split as usize],
                    &digits[split as usize..]
                )
            } else {
                format!("{sign}0.{}{digits}", "0".repeat((-split) as usize))
            }
        } else {
            let fraction = if digits.len() > 1 {
                format!(".{}", &digits[1..])
            } else {
                String::new()
            };
            format!(
                "{sign}{}{fraction}E{}{adjusted}",
                &digits[..1],
                if adjusted >= 0 { "+" } else { "" }
            )
        }
    }
    pub fn negate(&self) -> Self {
        Self {
            coefficient: -&self.coefficient,
            scale: self.scale,
        }
    }
    pub fn cmp(&self, other: &Self) -> Result<Ordering, &'static str> {
        if self.coefficient.sign() != other.coefficient.sign() {
            return Ok(self.coefficient.cmp(&other.coefficient));
        }
        if self.coefficient.is_zero() {
            return Ok(Ordering::Equal);
        }
        let a = self.precision() as i64 - i64::from(self.scale);
        let b = other.precision() as i64 - i64::from(other.scale);
        if a != b {
            return Ok(if self.coefficient.is_negative() {
                b.cmp(&a)
            } else {
                a.cmp(&b)
            });
        }
        let (a, b, _) = self.aligned(other)?;
        Ok(a.cmp(&b))
    }
    fn aligned(&self, other: &Self) -> Result<(BigInt, BigInt, i32), &'static str> {
        let scale = self.scale.max(other.scale);
        Ok((
            &self.coefficient * power(i64::from(scale) - i64::from(self.scale))?,
            &other.coefficient * power(i64::from(scale) - i64::from(other.scale))?,
            scale,
        ))
    }
    pub fn add(&self, other: &Self, subtract: bool) -> Result<Self, &'static str> {
        let (a, b, scale) = self.aligned(other)?;
        let coefficient = if subtract { a - b } else { a + b };
        Self::checked(coefficient, scale)
    }
    pub fn multiply(&self, other: &Self) -> Result<Self, &'static str> {
        if self.precision() + other.precision() > MAX_DIGITS {
            return Err("The real digit limit was reached.");
        }
        Self::checked(
            &self.coefficient * &other.coefficient,
            self.scale
                .checked_add(other.scale)
                .ok_or("The real scale is outside the supported range.")?,
        )
    }
    fn checked(coefficient: BigInt, scale: i32) -> Result<Self, &'static str> {
        let result = Self { coefficient, scale };
        if result.precision() > MAX_DIGITS {
            return Err("The real digit limit was reached.");
        }
        Ok(result)
    }
    /// Round to a decimal scale with HALF_EVEN, as required by vallang's math functions.
    pub fn rescale(&self, scale: i32) -> Result<Self, &'static str> {
        let shift = i64::from(scale) - i64::from(self.scale);
        let coefficient = if shift >= 0 {
            &self.coefficient * power(shift)?
        } else {
            rounded_even(&self.coefficient, &power(-shift)?)
        };
        Self::checked(coefficient, scale)
    }
    /// Divide at an explicit scale with HALF_EVEN. Keep ordinary division unchanged.
    pub fn divide_at_scale(&self, other: &Self, scale: i32) -> Result<Self, &'static str> {
        self.divide_to_scale(other, scale, rounded_even)
    }

    pub fn divide_half_up(&self, other: &Self, scale: i32) -> Result<Self, &'static str> {
        self.divide_to_scale(other, scale, rounded_div)
    }

    fn divide_to_scale(
        &self,
        other: &Self,
        scale: i32,
        round: fn(&BigInt, &BigInt) -> BigInt,
    ) -> Result<Self, &'static str> {
        if other.coefficient.is_zero() {
            return Err("Division by zero");
        }
        let shift = i64::from(scale) + i64::from(other.scale) - i64::from(self.scale);
        let (numerator, denominator) = if shift >= 0 {
            (&self.coefficient * power(shift)?, other.coefficient.clone())
        } else {
            (
                self.coefficient.clone(),
                &other.coefficient * power(-shift)?,
            )
        };
        Self::checked(round(&numerator, &denominator), scale)
    }
    pub(crate) fn divide_truncated(&self, other: &Self, scale: i32) -> Result<Self, &'static str> {
        self.divide_to_scale(other, scale, |a, b| a / b)
    }

    pub(crate) fn round_significant(
        &self,
        precision: usize,
        half_even: bool,
    ) -> Result<Self, &'static str> {
        let digits = self.precision();
        if precision == 0 || digits <= precision {
            return Ok(self.clone());
        }
        let removed =
            i64::try_from(digits - precision).map_err(|_| "The real digit limit was reached.")?;
        let divisor = power(removed)?;
        let mut coefficient = if half_even {
            rounded_even(&self.coefficient, &divisor)
        } else {
            rounded_div(&self.coefficient, &divisor)
        };
        let mut scale = i64::from(self.scale) - removed;
        if coefficient.magnitude().to_str_radix(10).len() > precision {
            coefficient /= 10;
            scale -= 1;
        }
        Self::checked(
            coefficient,
            i32::try_from(scale).map_err(|_| "The real scale is outside the supported range.")?,
        )
    }

    pub fn round_integer(&self) -> Result<BigInt, &'static str> {
        if self.scale > 0 {
            Ok(rounded_div(&self.coefficient, &power(self.scale.into())?))
        } else {
            self.truncated_coefficient(0)
        }
    }

    /// Return the coefficient at the requested scale. Truncate toward zero.
    pub fn truncated_coefficient(&self, scale: i32) -> Result<BigInt, &'static str> {
        let shift = i64::from(scale) - i64::from(self.scale);
        if shift >= 0 {
            let result = &self.coefficient * power(shift)?;
            Self::checked(result, scale).map(|value| value.coefficient)
        } else {
            Ok(&self.coefficient / power(-shift)?)
        }
    }
    pub fn divide(&self, other: &Self, minimum_precision: usize) -> Result<Self, &'static str> {
        let precision = minimum_precision
            .max(self.precision())
            .max(other.precision());
        self.divide_to_precision(other, precision, rounded_div)
    }

    pub(crate) fn divide_half_up_precision(
        &self,
        other: &Self,
        precision: usize,
    ) -> Result<Self, &'static str> {
        self.divide_to_precision(other, precision, rounded_div)
    }

    pub(crate) fn divide_half_even_precision(
        &self,
        other: &Self,
        precision: usize,
    ) -> Result<Self, &'static str> {
        self.divide_to_precision(other, precision, rounded_even)
    }

    fn divide_to_precision(
        &self,
        other: &Self,
        precision: usize,
        round: fn(&BigInt, &BigInt) -> BigInt,
    ) -> Result<Self, &'static str> {
        if other.coefficient.is_zero() {
            return Err("Division by zero");
        }
        let preferred = i64::from(self.scale) - i64::from(other.scale);
        if self.coefficient.is_zero() {
            return Ok(Self {
                coefficient: BigInt::zero(),
                scale: i32::try_from(preferred)
                    .map_err(|_| "The real scale is outside the supported range.")?,
            });
        }
        let a = self.coefficient.abs();
        let b = other.coefficient.abs();
        let mut adjusted = self.precision() as i64 - other.precision() as i64;
        let below = if adjusted >= 0 {
            a < &b * power(adjusted)?
        } else {
            &a * power(-adjusted)? < b
        };
        if below {
            adjusted -= 1;
        }
        adjusted -= preferred;
        let mut scale = precision as i64 - 1 - adjusted;
        let shift = scale - preferred;
        let (numerator, denominator) = if shift >= 0 {
            (&self.coefficient * power(shift)?, other.coefficient.clone())
        } else {
            (
                self.coefficient.clone(),
                &other.coefficient * power(-shift)?,
            )
        };
        let exact = (&numerator % &denominator).is_zero();
        let mut coefficient = round(&numerator, &denominator);
        if coefficient.magnitude().to_str_radix(10).len() > precision {
            coefficient /= 10;
            scale -= 1;
        }
        if exact {
            while scale > preferred && (&coefficient % 10u32).is_zero() {
                coefficient /= 10;
                scale -= 1;
            }
        }
        Self::checked(
            coefficient,
            i32::try_from(scale).map_err(|_| "The real scale is outside the supported range.")?,
        )
    }
}
fn rounded_even(a: &BigInt, b: &BigInt) -> BigInt {
    let quotient = a / b;
    let twice_remainder = (a % b).abs() * 2;
    if twice_remainder > b.abs() || (twice_remainder == b.abs() && !(&quotient % 2u32).is_zero()) {
        quotient + if a.sign() == b.sign() { 1 } else { -1 }
    } else {
        quotient
    }
}
fn rounded_div(a: &BigInt, b: &BigInt) -> BigInt {
    let q = a / b;
    let r = a % b;
    if r.abs() * 2 >= b.abs() {
        q + if a.sign() == b.sign() {
            BigInt::from(1)
        } else {
            BigInt::from(-1)
        }
    } else {
        q
    }
}
fn power(exponent: i64) -> Result<BigInt, &'static str> {
    if !(0..=MAX_DIGITS as i64).contains(&exponent) {
        return Err("The real digit limit was reached.");
    }
    Ok(BigInt::from(10u32).pow(exponent as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_display_and_half_up_division_match_decimal_cases() {
        for (input, expected) in [
            ("1", "1."),
            ("1.20e4", "1.20E+4"),
            ("0.0000001", "1E-7"),
            ("-0.00", "0.00"),
            ("0e20", "0E+20"),
        ] {
            assert_eq!(Decimal::parse(input).unwrap().repr(), expected);
        }
        for (a, b, expected) in [
            ("1.0", "3.0", "0.3333333333"),
            ("1.0000", "2.0", "0.500"),
            ("1.234567890123456789", "3.0", "0.411522630041152263"),
        ] {
            assert_eq!(
                Decimal::parse(a)
                    .unwrap()
                    .divide(&Decimal::parse(b).unwrap(), PRECISION)
                    .unwrap()
                    .repr(),
                expected
            );
        }
        assert_eq!(
            Decimal::parse("1e2147483647")
                .unwrap()
                .cmp(&Decimal::parse("1").unwrap())
                .unwrap(),
            Ordering::Greater
        );
    }
}
