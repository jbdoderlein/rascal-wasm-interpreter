//! Rational numbers with the zero-denominator values from Vallang 1.1.1.

use std::cmp::Ordering;

use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::decimal::Decimal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Rational {
    Finite(BigRational),
    ZeroDenominator { negative: bool },
}

impl Rational {
    pub fn new(numerator: BigInt, denominator: BigInt) -> Result<Self, &'static str> {
        if denominator.is_zero() {
            let negative = match numerator.sign() {
                Sign::Minus => true,
                Sign::Plus => false,
                Sign::NoSign => return Err("Illegal fraction 0/0"),
            };
            Ok(Self::ZeroDenominator { negative })
        } else {
            Ok(Self::Finite(BigRational::new(numerator, denominator)))
        }
    }

    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let (numerator, denominator) = text.split_once('r').ok_or("Invalid rational spelling.")?;
        let numerator = numerator
            .parse()
            .map_err(|_| "Invalid rational spelling.")?;
        let denominator = if denominator.is_empty() {
            BigInt::one()
        } else {
            denominator
                .parse()
                .map_err(|_| "Invalid rational spelling.")?
        };
        Self::new(numerator, denominator)
    }

    pub fn integer(value: &BigInt) -> Self {
        Self::Finite(BigRational::from_integer(value.clone()))
    }

    pub fn parts(&self) -> (BigInt, BigInt) {
        match self {
            Self::Finite(value) => (value.numer().clone(), value.denom().clone()),
            Self::ZeroDenominator { negative } => {
                (BigInt::from(if *negative { -1 } else { 1 }), BigInt::zero())
            }
        }
    }

    pub fn repr(&self) -> String {
        match self {
            Self::Finite(value) if value.denom().is_one() => format!("{}r", value.numer()),
            Self::Finite(value) => format!("{}r{}", value.numer(), value.denom()),
            Self::ZeroDenominator { negative: false } => "1r0".into(),
            Self::ZeroDenominator { negative: true } => "-1r0".into(),
        }
    }

    pub fn negate(self) -> Self {
        match self {
            Self::Finite(value) => Self::Finite(-value),
            Self::ZeroDenominator { negative } => Self::ZeroDenominator {
                negative: !negative,
            },
        }
    }

    pub fn decimal(&self, precision: usize) -> Result<Decimal, &'static str> {
        let Self::Finite(value) = self else {
            return Err("Division by zero");
        };
        let numerator = Decimal::integer(value.numer())?;
        let denominator = Decimal::integer(value.denom())?;
        numerator.divide(&denominator, precision)
    }

    pub fn compare(&self, other: &Self) -> Result<Ordering, &'static str> {
        match (self, other) {
            (Self::Finite(a), Self::Finite(b)) => Ok(a.cmp(b)),
            (Self::ZeroDenominator { .. }, Self::ZeroDenominator { .. }) => {
                Err("Illegal fraction 0/0")
            }
            (Self::ZeroDenominator { negative: false }, _)
            | (_, Self::ZeroDenominator { negative: true }) => Ok(Ordering::Greater),
            _ => Ok(Ordering::Less),
        }
    }

    pub fn arithmetic(&self, op: &str, other: &Self) -> Result<Self, &'static str> {
        if let (Self::Finite(a), Self::Finite(b)) = (self, other) {
            match op {
                "+" => return Ok(Self::Finite(a + b)),
                "-" => return Ok(Self::Finite(a - b)),
                "*" => return Ok(Self::Finite(a * b)),
                "/" if !b.is_zero() => return Ok(Self::Finite(a / b)),
                _ => {}
            }
        }
        // Vallang evaluates these cases with the fraction formulas.
        let (a, b) = self.parts();
        let (c, d) = other.parts();
        let (numerator, denominator) = match op {
            "+" => (&a * &d + &b * &c, b * d),
            "-" => (&a * &d - &b * &c, b * d),
            "*" => (a * c, b * d),
            "/" => (a * d, b * c),
            _ => unreachable!(),
        };
        Self::new(numerator, denominator)
    }
}
