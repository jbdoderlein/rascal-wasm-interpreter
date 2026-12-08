// SPDX-License-Identifier: EPL-1.0
// Adapted from vallang BigDecimalCalculations.java.
// Copyright (c) 2011 Centrum Wiskunde en Informatica (CWI).
// Original mathematical routines: Davy Landman.
// See licenses/vallang/NOTICE.md and LICENSE.vallang.
//! Exact decimal steps for vallang 1.1.1 BigDecimalCalculations at scale 10.
//! Reference: io/usethesource/vallang/impl/util/BigDecimalCalculations.java.
//! Preserve its rounding, scale, normalization, and square-root edge behavior.
//! The root and exponential routines also use the methods credited to Ronald Mak.
use crate::decimal::{Decimal, PRECISION};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use std::cmp::Ordering;

// The pinned constant has 1000 fractional digits. Normalization uses all of them.
const PI: &str = "3.1415926535897932384626433832795028841971693993751058209749445923078164062862089986280348253421170679821480865132823066470938446095505822317253594081284811174502841027019385211055596446229489549303819644288109756659334461284756482337867831652712019091456485669234603486104543266482133936072602491412737245870066063155881748815209209628292540917153643678925903600113305305488204665213841469519415116094330572703657595919530921861173819326117931051185480744623799627495673518857527248912279381830119491298336733624406566430860213949463952247371907021798609437027705392171762931767523846748184676694051320005681271452635608277857713427577896091736371787214684409012249534301465495853710507922796892589235420199561121290219608640344181598136297747713099605187072113499999983729780499510597317328160963185950244594553469083026425223082533446850352619311881710100031378387528865875332083814206171776691473035982534904287554687311595628638823537875937519577818577805321712268066130019278766111959092164201988";

pub(crate) fn pi() -> Result<Decimal, &'static str> {
    Decimal::parse(PI)?.rescale(PRECISION as i32)
}

pub(crate) fn sin(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    trig(x, false, PRECISION, interrupted)
}
pub(crate) fn cos(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    trig(x, true, PRECISION, interrupted)
}

pub(crate) fn tan(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    poll(interrupted)?;
    if x.coefficient.is_zero() {
        return Decimal::parse("0");
    }
    let pi = Decimal::parse(PI)?;
    let half_pi = pi.divide_at_scale(&Decimal::parse("2")?, pi.scale)?;
    let magnitude = if x.coefficient.is_negative() {
        x.negate()
    } else {
        x.clone()
    };
    if magnitude.cmp(&half_pi)?.is_gt() {
        return Err("x should be between -(pi/2) and (pi/2)");
    }
    let numerator = trig(x, false, PRECISION + 1, interrupted)?;
    let denominator = trig(x, true, PRECISION + 1, interrupted)?;
    numerator.divide_half_up(&denominator, PRECISION as i32)
}

pub(crate) fn integer_power(
    base: &Decimal,
    exponent: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let mut n = exponent.unsigned_abs();
    if n > 999_999_999 {
        return Err("Invalid operation");
    }
    let one = Decimal::parse("1")?;
    let mut result = one.clone();
    let mut factor = base.clone();
    while n > 0 {
        poll(interrupted)?;
        if n & 1 == 1 {
            result = result.multiply(&factor)?;
        }
        n >>= 1;
        if n != 0 {
            factor = factor.multiply(&factor)?;
        }
    }
    if exponent < 0 {
        if result.coefficient.is_zero() {
            return Err("/ by zero");
        }
        one.divide_at_scale(&result, base.precision() as i32)
    } else {
        Ok(result)
    }
}

fn poll(interrupted: &dyn Fn() -> bool) -> Result<(), &'static str> {
    if interrupted() {
        Err("Interrupted")
    } else {
        Ok(())
    }
}

fn normalize(x: &Decimal, precision: usize) -> Result<Decimal, &'static str> {
    let two_pi = Decimal::parse(PI)?.multiply(&Decimal::parse("2")?)?;
    // BigDecimal.remainder(twoPI, MathContext(precision + 1)) uses an exact integral quotient.
    let mut quotient = Decimal {
        coefficient: BigInt::zero(),
        scale: 0,
    };
    let divisor = two_pi.coefficient.abs();
    let numerator = x.truncated_coefficient(two_pi.scale)?;
    quotient.coefficient = numerator / divisor;
    let preferred_scale = i64::from(x.scale) - i64::from(two_pi.scale);
    while !quotient.coefficient.is_zero()
        && (&quotient.coefficient % 10u32).is_zero()
        && (i64::from(quotient.scale) > preferred_scale || quotient.precision() > precision + 1)
    {
        quotient.coefficient /= 10;
        quotient.scale -= 1;
    }
    if quotient.precision() > precision + 1 {
        return Err("Division impossible");
    }
    x.add(&two_pi.multiply(&quotient)?, true)
}

fn trig(
    x: &Decimal,
    cosine: bool,
    precision: usize,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    poll(interrupted)?;
    let one = Decimal::parse("1")?;
    if x.coefficient.is_zero() {
        return if cosine { Ok(one) } else { Decimal::parse("0") };
    }
    let negative = x.coefficient.is_negative();
    let mut x = Decimal {
        coefficient: x.coefficient.abs(),
        scale: x.scale,
    };
    if x.cmp(&Decimal::parse("500")?)? != Ordering::Less {
        x = normalize(&x, precision)?;
    }
    let mut power = if cosine { one.clone() } else { x.clone() };
    let mut result = power.clone();
    let mut factorial = BigInt::from(if cosine { 2 } else { 6 });
    let mut i = if cosine { 2u32 } else { 3u32 };
    let mut add = false;
    let scale = precision as i32 + 1;
    let tolerance = Decimal {
        coefficient: BigInt::from(5),
        scale,
    };
    loop {
        poll(interrupted)?;
        power = power.multiply(&x)?.multiply(&x)?.rescale(scale)?;
        let term = power.divide_at_scale(&Decimal::integer(&factorial)?, scale)?;
        result = result.add(&term, !add)?;
        i += 2;
        factorial *= BigInt::from(i - 1) * BigInt::from(i);
        add = !add;
        if term.cmp(&tolerance)? != Ordering::Greater {
            break;
        }
    }
    Ok(if !cosine && negative {
        result.negate()
    } else {
        result
    })
}

pub(crate) fn sqrt(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    poll(interrupted)?;
    if x.coefficient.is_negative() {
        return Err("x < 0");
    }
    let scale = PRECISION as i32;
    if x.coefficient.is_zero() {
        return Ok(Decimal {
            coefficient: BigInt::zero(),
            scale,
        });
    }
    let n = x.truncated_coefficient(2 * scale)?;
    let bits = (n.bits() + 1) >> 1;
    let mut estimate = &n >> bits as usize;
    loop {
        poll(interrupted)?;
        if estimate.is_zero() {
            return Err("BigInteger divide by zero");
        }
        let next = (&estimate + &n / &estimate) >> 1usize;
        if next == estimate {
            return Ok(Decimal {
                coefficient: next,
                scale,
            });
        }
        estimate = next;
    }
}

// BigDecimal.pow with a MathContext uses working precision with guard digits.
fn pow_context(
    base: &Decimal,
    exponent: i32,
    precision: usize,
    half_even: bool,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let n = exponent.unsigned_abs();
    let one = Decimal::parse("1")?;
    if n == 0 {
        return Ok(one);
    }
    let exponent_digits = n.to_string().len();
    if n > 999_999_999 || exponent_digits > precision {
        return Err("Invalid operation");
    }
    let working = precision + exponent_digits + 1;
    let mut result = one.clone();
    for shift in (0..u32::BITS - n.leading_zeros()).rev() {
        poll(interrupted)?;
        result = result
            .multiply(&result)?
            .round_significant(working, half_even)?;
        if (n >> shift) & 1 == 1 {
            result = result
                .multiply(base)?
                .round_significant(working, half_even)?;
        }
    }
    if exponent < 0 {
        result = if half_even {
            one.divide_half_even_precision(&result, working)?
        } else {
            one.divide_half_up_precision(&result, working)?
        };
    }
    result.round_significant(precision, half_even)
}

fn power_at_scale(
    base: &Decimal,
    exponent: &BigInt,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let exponent = exponent
        .to_i32()
        .ok_or("The real exponent limit was reached.")?;
    match exponent {
        i32::MIN => Err("Invalid operation"),
        0 => Decimal::parse("1")?.rescale(scale),
        1 => base.rescale(scale),
        -1 => Decimal::parse("1")?.divide_half_even_precision(base, scale as usize),
        n if n > 0 => pow_context(base, n, scale as usize, true, interrupted)?.rescale(scale),
        n => {
            let powered = pow_context(base, -n, scale as usize, true, interrupted)?;
            Decimal::parse("1")?.divide_half_even_precision(&powered, scale as usize)
        }
    }
}

fn root_at_scale(
    input: &Decimal,
    index: &BigInt,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    if input.coefficient.is_negative() {
        return Err("x < 0");
    }
    if index.is_zero() {
        return Err(if input.coefficient.is_zero() {
            "Division undefined"
        } else {
            "/ by zero"
        });
    }
    let index_decimal = Decimal::integer(index)?;
    let index_minus_one = index - 1;
    let multiplier = Decimal::integer(&index_minus_one)?;
    let mut estimate = input.divide_at_scale(&index_decimal, scale)?;
    let zero = Decimal::parse("0")?.rescale(scale + 1)?;
    let tolerance = Decimal {
        coefficient: BigInt::from(5),
        scale: scale + 1,
    };
    loop {
        poll(interrupted)?;
        let power = power_at_scale(&estimate, &index_minus_one, scale + 2, interrupted)?;
        let numerator = input.add(&multiplier.multiply(&estimate.multiply(&power)?)?, false)?;
        let denominator = index_decimal.multiply(&power)?;
        let next = if denominator.coefficient.is_zero() {
            zero.clone()
        } else {
            numerator.divide_truncated(&denominator, scale + 1)?
        };
        let change = next.add(&estimate, true)?;
        let magnitude = if change.coefficient.is_negative() {
            change.negate()
        } else {
            change
        };
        if !magnitude.cmp(&tolerance)?.is_gt() {
            return next.rescale(scale);
        }
        estimate = next;
    }
}

pub(crate) fn nroot(
    input: &Decimal,
    index: &BigInt,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    root_at_scale(input, index, PRECISION as i32, interrupted)
}

fn exp_taylor(
    x: &Decimal,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let one = Decimal::parse("1")?;
    let mut factorial = BigInt::from(1);
    let mut sum = one.add(x, false)?;
    let mut power = x.clone();
    for n in 2u32.. {
        poll(interrupted)?;
        factorial *= n;
        power = power.multiply(x)?.rescale(scale)?;
        let term = power.divide_at_scale(&Decimal::integer(&factorial)?, scale)?;
        if term.coefficient.is_zero() {
            return Ok(sum.add(&term, false)?);
        }
        sum = sum.add(&term, false)?;
    }
    unreachable!()
}

fn exp_at_scale(
    x: &Decimal,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let one = Decimal::parse("1")?;
    if x.coefficient.is_zero() {
        return Ok(one);
    }
    let negative = x.coefficient.is_negative();
    let x = if negative { x.negate() } else { x.clone() };
    let whole = x.truncated_coefficient(0)?;
    let result = if whole.is_zero() {
        exp_taylor(&x, scale, interrupted)?
    } else {
        let whole_decimal = Decimal::integer(&whole)?;
        let fraction = x.add(&whole_decimal, true)?;
        let step = one.add(&fraction.divide_at_scale(&whole_decimal, scale)?, false)?;
        power_at_scale(
            &exp_taylor(&step, scale, interrupted)?,
            &whole,
            scale,
            interrupted,
        )?
    };
    if negative {
        one.divide_half_even_precision(&result, scale as usize)
    } else {
        Ok(result)
    }
}

pub(crate) fn exp(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    exp_at_scale(x, PRECISION as i32, interrupted)
}

fn ln_newton(
    x: &Decimal,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let tolerance = Decimal {
        coefficient: BigInt::from(5),
        scale: scale + 1,
    };
    let mut estimate = x.clone();
    loop {
        poll(interrupted)?;
        let power = exp_at_scale(&estimate, scale + 1, interrupted)?;
        if power.coefficient.is_zero() {
            break;
        }
        let term = power.add(x, true)?.divide_truncated(&power, scale + 1)?;
        estimate = estimate.add(&term, true)?;
        if !term.cmp(&tolerance)?.is_gt() {
            break;
        }
    }
    estimate.rescale(scale)
}

fn ln_at_scale(
    x: &Decimal,
    scale: i32,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    if !x.coefficient.is_positive() {
        return Err("x <= 0");
    }
    let magnitude = x.json_number().len() as i64 - i64::from(x.scale) - 1;
    if magnitude < 3 {
        return ln_newton(x, scale, interrupted);
    }
    let magnitude = BigInt::from(magnitude);
    let root = root_at_scale(x, &magnitude, scale, interrupted)?;
    Decimal::integer(&magnitude)?
        .multiply(&ln_newton(&root, scale, interrupted)?)?
        .rescale(scale)
}

pub(crate) fn ln(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    ln_at_scale(x, PRECISION as i32, interrupted)
}

pub(crate) fn log(
    x: &Decimal,
    base: &Decimal,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    let denominator = ln_at_scale(base, PRECISION as i32 + 1, interrupted)?;
    ln_at_scale(x, PRECISION as i32 + 1, interrupted)?.divide(&denominator, PRECISION)
}

pub(crate) fn real_power(
    base: &Decimal,
    exponent: &Decimal,
    interrupted: &dyn Fn() -> bool,
) -> Result<Decimal, &'static str> {
    if base.coefficient.is_negative() {
        return Err("x < 0");
    }
    if base.coefficient.is_zero() && base.scale == 0 {
        return Decimal::parse("0");
    }
    let precision = PRECISION.max(base.precision()).max(exponent.precision()) + 1;
    let scale =
        i32::try_from(precision).map_err(|_| "The real scale is outside the supported range.")?;
    if exponent.scale == 0 {
        let (_, digits) = exponent.coefficient.to_u32_digits();
        let lower = digits.first().copied().unwrap_or(0) as i32;
        let exponent = if exponent.coefficient.is_negative() {
            lower.wrapping_neg()
        } else {
            lower
        };
        return pow_context(base, exponent, precision, false, interrupted);
    }
    let logarithm = ln_at_scale(base, scale, interrupted)?;
    let product = exponent
        .multiply(&logarithm)?
        .round_significant(precision, false)?;
    exp_at_scale(&product, scale, interrupted)?.rescale(scale - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn pinned_nonconverging_square_root_remains_interruptible() {
        // The pinned Newton loop alternates between 1 and 2 for scaled input 3.
        let polls = Cell::new(0);
        let result = sqrt(&Decimal::parse("3e-20").unwrap(), &|| {
            polls.set(polls.get() + 1);
            polls.get() > 12
        });
        assert_eq!(result, Err("Interrupted"));
        assert_eq!(polls.get(), 13);
    }

    #[test]
    fn taylor_series_observes_interruption() {
        let polls = Cell::new(0);
        let result = sin(&Decimal::parse("499").unwrap(), &|| {
            polls.set(polls.get() + 1);
            polls.get() > 12
        });
        assert_eq!(result, Err("Interrupted"));
    }
}
