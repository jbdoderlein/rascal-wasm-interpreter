//! Fixed bindings for the pinned util::Reflective declarations.
use crate::command::{KeywordParameter, Type};
use crate::grammar_values::SyntaxType;
use crate::rational::Rational;
use crate::shared::Shared;
use crate::value::Value;
use num_bigint::{BigInt, Sign};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Reflective {
    LineSeparator,
    CompiledMode,
    ParseModule,
    EvalCommands,
    ResolveProject,
    ResolveModule,
    ProjectConfig,
    Diff,
    Fingerprint,
    FingerprintNode,
    HashCode,
    NullPointer,
    Version,
}

impl Reflective {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "getLineSeparator" => Self::LineSeparator,
            "inCompiledMode" => Self::CompiledMode,
            "parseModuleWithSpaces" => Self::ParseModule,
            "evalCommands" => Self::EvalCommands,
            "resolveProjectOnClasspath" => Self::ResolveProject,
            "resolveModuleOnCurrentInterpreterSearchPath" => Self::ResolveModule,
            "getProjectPathConfig" => Self::ProjectConfig,
            "diff" => Self::Diff,
            "getFingerprint" => Self::Fingerprint,
            "getFingerprintNode" => Self::FingerprintNode,
            "getHashCode" => Self::HashCode,
            "throwNullPointerException" => Self::NullPointer,
            "getRascalVersion" => Self::Version,
            _ => return None,
        })
    }
    pub(crate) fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        if self == Self::ProjectConfig {
            matches!(keywords,[parameter] if parameter.name == "mode" && parameter.ty.unlabel() == &Type::Named("RascalConfigMode".into()))
        } else {
            keywords.is_empty()
        }
    }
    pub(crate) fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        let result = result.unlabel();
        match self {
            Self::LineSeparator | Self::Version => result == &Type::Str && parameters.is_empty(),
            Self::CompiledMode => result == &Type::Bool && parameters.is_empty(),
            Self::ParseModule => {
                result
                    == &Type::Syntax(
                        SyntaxType::Start(Box::new(SyntaxType::Sort("Module".into()))).into(),
                    )
                    && parameters == [Type::Loc]
            }
            Self::EvalCommands => {
                matches!(result,Type::List(row) if matches!(row.unlabel(), Type::Tuple(fields) if fields.len()==3 && fields.iter().all(|t|t.unlabel()==&Type::Str)))
                    && parameters == [Type::List(Shared::from(Type::Str)), Type::Loc]
            }
            Self::ResolveProject | Self::ResolveModule => {
                result == &Type::Loc && parameters == [Type::Str]
            }
            Self::ProjectConfig => {
                result == &Type::Named("PathConfig".into()) && parameters == [Type::Loc]
            }
            Self::Diff => result == &Type::Str && parameters == [Type::Value, Type::Value],
            Self::Fingerprint => {
                result == &Type::Int
                    && (parameters == [Type::Value, Type::Bool]
                        || parameters == [Type::Value, Type::Int, Type::Bool])
            }
            Self::FingerprintNode => result == &Type::Int && parameters == [Type::Node],
            Self::HashCode => result == &Type::Int && parameters == [Type::Value],
            Self::NullPointer => result == &Type::Void && parameters.is_empty(),
        }
    }
}

/// The result of `ToplevelType.getFingerprint` in the pinned interpreter. The
/// numbers are Java and Vallang 1.1.2 hash codes, with Java `int` arithmetic.
/// `None` means that this runtime does not have the hash code of the value.
pub(crate) fn fingerprint(value: &Value, concrete_patterns: bool) -> Option<i32> {
    Some(match value {
        Value::String(text) => string_hash(text),
        Value::Boolean(value) => {
            if *value {
                1
            } else {
                2
            }
        }
        Value::Integer(value) => integer_hash(&value.big()),
        Value::Rational(value) if matches!(**value, Rational::Finite(_)) => {
            let (numerator, denominator) = value.parts();
            if denominator == BigInt::from(1) {
                integer_hash(&numerator)
            } else {
                [numerator, denominator].iter().fold(1, |hash: i32, part| {
                    hash.wrapping_mul(31).wrapping_add(integer_hash(part))
                })
            }
        }
        // Java Double.hashCode of BigDecimal.doubleValue.
        Value::Real(value) => {
            let number: f64 = format!("{}e{}", value.coefficient, -i64::from(value.scale))
                .parse()
                .ok()?;
            let bits = number.to_bits();
            (bits ^ (bits >> 32)) as i32
        }
        Value::List(_) => string_hash("list"),
        Value::Set(_) => string_hash("set"),
        Value::Map(_) => string_hash("map"),
        Value::Tuple(fields) => with_arity(string_hash("tuple"), fields.len() as i32),
        Value::Node { name, children, .. } => with_arity(string_hash(name), children.len() as i32),
        // A concrete application hashes its production. That is not implemented.
        Value::Data {
            datatype,
            constructor,
            ..
        } if concrete_patterns && datatype == "Tree" && constructor == "appl" => return None,
        Value::Data {
            constructor,
            fields,
            ..
        } => with_arity(string_hash(constructor), fields.len() as i32),
        _ => return None,
    })
}

/// Java `hash << 2 + arity`.
pub(crate) fn with_arity(hash: i32, arity: i32) -> i32 {
    hash.wrapping_shl(arity.wrapping_add(2) as u32)
}

/// Java `String.hashCode` over UTF-16 code units.
fn string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0, |hash: i32, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// Vallang `IntegerValue.hashCode`, or `BigInteger.hashCode` outside `int`.
fn integer_hash(value: &BigInt) -> i32 {
    if let Some(small) = value.to_i32() {
        let mut hash = small as u32 ^ 0x85eb_ca6b;
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(1_540_483_477);
        hash ^= hash >> 15;
        return hash as i32;
    }
    let hash = value
        .magnitude()
        .to_u32_digits()
        .iter()
        .rev()
        .fold(0_u32, |hash, &word| {
            hash.wrapping_mul(31).wrapping_add(word)
        }) as i32;
    if value.sign() == Sign::Minus {
        hash.wrapping_neg()
    } else {
        hash
    }
}
