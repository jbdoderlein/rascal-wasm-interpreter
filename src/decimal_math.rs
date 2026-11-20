// SPDX-License-Identifier: EPL-1.0
// Adapted from vallang BigDecimalCalculations.java.
// Copyright (c) 2011 Centrum Wiskunde en Informatica (CWI).
// Original mathematical routines: Davy Landman.
// See licenses/vallang/NOTICE.md and LICENSE.vallang.
//! Exact decimal steps for vallang 1.1.1 BigDecimalCalculations at scale 10.
//! Reference: io/usethesource/vallang/impl/util/BigDecimalCalculations.java.
//! Preserve its rounding, scale, normalization, and square-root edge behavior.
use crate::decimal::{Decimal, PRECISION};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use std::cmp::Ordering;

// The pinned constant has 1000 fractional digits. Normalization uses all of them.
const PI: &str = "3.1415926535897932384626433832795028841971693993751058209749445923078164062862089986280348253421170679821480865132823066470938446095505822317253594081284811174502841027019385211055596446229489549303819644288109756659334461284756482337867831652712019091456485669234603486104543266482133936072602491412737245870066063155881748815209209628292540917153643678925903600113305305488204665213841469519415116094330572703657595919530921861173819326117931051185480744623799627495673518857527248912279381830119491298336733624406566430860213949463952247371907021798609437027705392171762931767523846748184676694051320005681271452635608277857713427577896091736371787214684409012249534301465495853710507922796892589235420199561121290219608640344181598136297747713099605187072113499999983729780499510597317328160963185950244594553469083026425223082533446850352619311881710100031378387528865875332083814206171776691473035982534904287554687311595628638823537875937519577818577805321712268066130019278766111959092164201988";

pub(crate) fn pi() -> Result<Decimal, &'static str> {
    Decimal::parse(PI)?.rescale(PRECISION as i32)
}

pub(crate) fn sin(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    trig(x, false, interrupted)
}
pub(crate) fn cos(x: &Decimal, interrupted: &dyn Fn() -> bool) -> Result<Decimal, &'static str> {
    trig(x, true, interrupted)
}

fn poll(interrupted: &dyn Fn() -> bool) -> Result<(), &'static str> {
    if interrupted() {
        Err("Interrupted")
    } else {
        Ok(())
    }
}

fn normalize(x: &Decimal) -> Result<Decimal, &'static str> {
    let two_pi = Decimal::parse(PI)?.multiply(&Decimal::parse("2")?)?;
    // BigDecimal.remainder(twoPI, MathContext(11)) uses an exact integral quotient.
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
        && (i64::from(quotient.scale) > preferred_scale || quotient.precision() > PRECISION + 1)
    {
        quotient.coefficient /= 10;
        quotient.scale -= 1;
    }
    if quotient.precision() > PRECISION + 1 {
        return Err("Division impossible");
    }
    x.add(&two_pi.multiply(&quotient)?, true)
}

fn trig(
    x: &Decimal,
    cosine: bool,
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
        x = normalize(&x)?;
    }
    let mut power = if cosine { one.clone() } else { x.clone() };
    let mut result = power.clone();
    let mut factorial = BigInt::from(if cosine { 2 } else { 6 });
    let mut i = if cosine { 2u32 } else { 3u32 };
    let mut add = false;
    let scale = PRECISION as i32 + 1;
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
