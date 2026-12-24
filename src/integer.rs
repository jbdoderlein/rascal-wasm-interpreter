//! An unbounded integer. A number that fits in 64 bits needs no allocation.
use num_bigint::BigInt;
use num_traits::{FromPrimitive, ToPrimitive};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Integer {
    Small(i64),
    /// This number does not fit in 64 bits.
    Big(Box<BigInt>),
}

impl Integer {
    pub fn big(&self) -> Cow<'_, BigInt> {
        match self {
            Self::Small(n) => Cow::Owned(BigInt::from(*n)),
            Self::Big(n) => Cow::Borrowed(n),
        }
    }
    pub fn is_zero(&self) -> bool {
        matches!(self, Self::Small(0))
    }
    pub fn is_negative(&self) -> bool {
        match self {
            Self::Small(n) => *n < 0,
            Self::Big(n) => n.sign() == num_bigint::Sign::Minus,
        }
    }
    fn operate(
        &self,
        other: &Self,
        small: impl Fn(i64, i64) -> Option<i64>,
        big: impl Fn(&BigInt, &BigInt) -> BigInt,
    ) -> Self {
        if let (Self::Small(a), Self::Small(b)) = (self, other) {
            if let Some(n) = small(*a, *b) {
                return Self::Small(n);
            }
        }
        big(&self.big(), &other.big()).into()
    }
}
macro_rules! operators {
    ($($operator:ident $method:ident $checked:ident),*) => {$(
        impl std::ops::$operator for &Integer {
            type Output = Integer;
            fn $method(self, other: Self) -> Integer {
                self.operate(other, i64::$checked, |a, b| a.$method(b))
            }
        }
    )*};
}
operators!(Add add checked_add, Sub sub checked_sub, Mul mul checked_mul, Div div checked_div, Rem rem checked_rem);

impl std::ops::Neg for &Integer {
    type Output = Integer;
    fn neg(self) -> Integer {
        &Integer::Small(0) - self
    }
}
impl From<BigInt> for Integer {
    fn from(n: BigInt) -> Self {
        match n.to_i64() {
            Some(n) => Self::Small(n),
            None => Self::Big(Box::new(n)),
        }
    }
}
macro_rules! convert {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Integer {
            fn from(n: $ty) -> Self {
                match i64::try_from(n) {
                    Ok(n) => Self::Small(n),
                    Err(_) => BigInt::from(n).into(),
                }
            }
        }
    )*};
}
convert!(u8, i32, u32, i64, u64, usize, i128);

impl From<Integer> for BigInt {
    fn from(n: Integer) -> Self {
        match n {
            Integer::Small(n) => n.into(),
            Integer::Big(n) => *n,
        }
    }
}
impl std::str::FromStr for Integer {
    type Err = num_bigint::ParseBigIntError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse::<BigInt>().map(Into::into)
    }
}
impl std::fmt::Display for Integer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Small(n) => n.fmt(f),
            Self::Big(n) => n.fmt(f),
        }
    }
}
impl PartialOrd for Integer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Integer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Small(a), Self::Small(b)) => a.cmp(b),
            _ => self.big().cmp(&other.big()),
        }
    }
}
impl ToPrimitive for Integer {
    fn to_i64(&self) -> Option<i64> {
        match self {
            Self::Small(n) => Some(*n),
            Self::Big(_) => None,
        }
    }
    fn to_u64(&self) -> Option<u64> {
        match self {
            Self::Small(n) => u64::from_i64(*n),
            Self::Big(n) => n.to_u64(),
        }
    }
    fn to_i128(&self) -> Option<i128> {
        match self {
            Self::Small(n) => Some((*n).into()),
            Self::Big(n) => n.to_i128(),
        }
    }
    fn to_f64(&self) -> Option<f64> {
        match self {
            Self::Small(n) => Some(*n as f64),
            Self::Big(n) => n.to_f64(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_big_numbers_agree_with_big_integers() {
        let edge = [
            0i128,
            1,
            -1,
            2,
            -2,
            7,
            -7,
            i64::MAX as i128,
            i64::MIN as i128,
            i64::MAX as i128 + 1,
            i64::MIN as i128 - 1,
        ];
        for a in edge {
            for b in edge {
                let (x, y) = (Integer::from(a), Integer::from(b));
                let (p, q) = (BigInt::from(a), BigInt::from(b));
                assert_eq!(&x + &y, (&p + &q).into());
                assert_eq!(&x - &y, (&p - &q).into());
                assert_eq!(&x * &y, (&p * &q).into());
                if b != 0 {
                    assert_eq!(&x / &y, (&p / &q).into());
                    assert_eq!(&x % &y, (&p % &q).into());
                }
                assert_eq!(x.cmp(&y), p.cmp(&q));
                assert_eq!(x == y, p == q);
            }
            let x = Integer::from(a);
            assert_eq!(matches!(x, Integer::Small(_)), i64::try_from(a).is_ok());
            assert_eq!(x.to_string(), a.to_string());
            assert_eq!(-&x, (-BigInt::from(a)).into());
            assert_eq!(
                (x.to_i64(), x.to_u64()),
                (i64::try_from(a).ok(), u64::try_from(a).ok())
            );
            assert_eq!(x.is_negative(), a < 0);
        }
    }
}
