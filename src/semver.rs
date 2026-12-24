//! Version comparisons and ranges from the pinned Rascal SemVer library.
use crate::command::Type;
use std::{cmp::Ordering, iter::Peekable, str::Split};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum SemVerNative {
    Satisfies,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    Version,
    JavaVersion,
}

impl SemVerNative {
    pub fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "satisfiesVersion" => Self::Satisfies,
            "lessVersion" => Self::Less,
            "lessEqualVersion" => Self::LessEqual,
            "greaterVersion" => Self::Greater,
            "greaterEqualVersion" => Self::GreaterEqual,
            "equalVersion" => Self::Equal,
            "getRascalVersion" | "getRascalRuntimeVersion" | "getRascalCompilerVersion" => {
                Self::Version
            }
            "getJavaRuntimeVersion" => Self::JavaVersion,
            _ => return None,
        })
    }

    pub fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        match self {
            Self::Version | Self::JavaVersion => {
                result.unlabel() == &Type::Str && parameters.is_empty()
            }
            _ => result.unlabel() == &Type::Bool && parameters == [Type::Str, Type::Str],
        }
    }

    pub fn test(self, left: &str, right: &str) -> Result<bool, SemVerError> {
        let a = Version::parse(left).map_err(|_| match self {
            Self::Satisfies => SemVerError::InvalidRight,
            _ => SemVerError::InvalidLeft,
        })?;
        if self == Self::Satisfies {
            return a.satisfies(right).map_err(|_| SemVerError::InvalidRight);
        }
        let b = Version::parse(right).map_err(|_| SemVerError::InvalidRight)?;
        let result = match self {
            Self::Less => a.less(&b),
            Self::LessEqual => a.less_equal(&b),
            Self::Greater => a.greater(&b),
            Self::GreaterEqual => a.greater_equal(&b),
            Self::Equal => Ok(a.equal(&b)),
            _ => unreachable!("Metadata bindings do not compare versions."),
        };
        result.map_err(|_| SemVerError::PrereleaseOverflow)
    }
}

pub(crate) enum SemVerError {
    InvalidLeft,
    InvalidRight,
    PrereleaseOverflow,
}

type Tokens<'a> = Peekable<Split<'a, char>>;
type Parsed<T> = Result<T, ()>;

fn tokens(input: &str) -> Tokens<'_> {
    let mut tokens = input
        .strip_suffix('.')
        .unwrap_or(input)
        .split('.')
        .peekable();
    if tokens.peek() == Some(&"") {
        tokens.next();
    }
    tokens
}

fn digits(input: &str) -> bool {
    !input.is_empty() && input.bytes().all(|b| b.is_ascii_digit())
}

fn wildcard(input: &str) -> bool {
    matches!(input, "x" | "X" | "*")
}

fn whitespace(input: &str) -> bool {
    !input.is_empty() && input.bytes().all(|b| matches!(b, b' ' | b'\t'..=b'\r'))
}

fn or(input: &str) -> bool {
    input.trim_matches(|c: char| matches!(c, ' ' | '\t'..='\r')) == "||"
}

fn take_if<'a>(input: &mut Tokens<'a>, test: impl FnOnce(&str) -> bool) -> Option<&'a str> {
    if test(input.peek()?) {
        input.next()
    } else {
        None
    }
}

// The reference inserts dots around range tokens, then replaces each pair
// of adjacent dots with a single dot.
fn delimit_range(mut text: &str) -> String {
    let is_space = |b: u8| matches!(b, b' ' | b'\t'..=b'\r');
    let space_prefix = |s: &str| s.bytes().take_while(|b| is_space(*b)).count();
    let mut delimited = String::with_capacity(text.len());
    while let Some(first) = text.chars().next() {
        let spaces = space_prefix(text);
        if spaces > 0 {
            let rest = &text[spaces..];
            let joined = ["-", "||"].into_iter().find_map(|marker| {
                let after = rest.strip_prefix(marker)?;
                let trailing = space_prefix(after);
                (trailing > 0).then_some(spaces + marker.len() + trailing)
            });
            if let Some(length) = joined {
                delimited.push('.');
                delimited.push_str(&text[..length]);
                delimited.push('.');
                text = &text[length..];
            } else {
                for space in text[..spaces].chars() {
                    delimited.push('.');
                    delimited.push(space);
                    delimited.push('.');
                }
                text = rest;
            }
        } else {
            if matches!(first, '+' | '-' | '~' | '^' | '<' | '>' | '=') {
                delimited.push('.');
                delimited.push(first);
                delimited.push('.');
            } else {
                delimited.push(first);
            }
            text = &text[first.len_utf8()..];
        }
    }
    delimited.replace("..", ".")
}

#[derive(Clone)]
struct Version {
    number: [i32; 3],
    prerelease: String,
    build: String,
}

impl Version {
    fn parse(text: &str) -> Parsed<Self> {
        let delimited = text.replace('+', ".+.").replace('-', ".-.");
        Self::read(&mut tokens(&delimited), false)
    }

    fn read(input: &mut Tokens<'_>, range: bool) -> Parsed<Self> {
        if !input
            .peek()
            .is_some_and(|part| wildcard(part) || digits(part))
        {
            return Err(());
        }
        let mut number = [-1; 3];
        for part in &mut number {
            match take_if(input, |s| {
                wildcard(s) || s == "0" || (digits(s) && !s.starts_with('0'))
            }) {
                Some(s) if !wildcard(s) => *part = s.parse().map_err(|_| ())?,
                Some(_) => {}
                None => break,
            }
        }
        let prerelease = Self::qualifier(input, "-")?;
        let build = Self::qualifier(input, "+")?;
        if input
            .peek()
            .is_some_and(|token| !range || !(whitespace(token) || *token == " - " || or(token)))
        {
            return Err(());
        }
        Ok(Self {
            number,
            prerelease,
            build,
        })
    }

    fn qualifier(input: &mut Tokens<'_>, marker: &str) -> Parsed<String> {
        if take_if(input, |token| token == marker).is_none() {
            return Ok(String::new());
        }
        let is_part = |token: &str| {
            !token.is_empty()
                && token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let mut parts = take_if(input, is_part).ok_or(())?.to_owned();
        while let Some(part) = take_if(input, is_part) {
            parts.push('.');
            parts.push_str(part);
        }
        Ok(parts)
    }

    fn equal(&self, other: &Self) -> bool {
        self.number.iter().all(|part| *part >= 0)
            && self.number == other.number
            && self.prerelease == other.prerelease
            && self.build == other.build
    }

    fn matches(&self, other: &Self) -> bool {
        self.number
            .iter()
            .zip(other.number)
            .all(|(&a, b)| a < 0 || b < 0 || a == b)
    }

    fn number_order(&self, other: &Self) -> Ordering {
        self.number
            .iter()
            .zip(other.number)
            .filter(|(a, b)| **a >= 0 && *b >= 0)
            .map(|(&a, b)| a.cmp(&b))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    }

    fn less_prerelease(&self, other: &Self) -> Parsed<bool> {
        let a = self.prerelease.split('.');
        let b = other.prerelease.split('.');
        for (a, b) in a.clone().zip(b.clone()) {
            if !a.is_empty() && b.is_empty() {
                return Ok(true);
            }
            if digits(a) && digits(b) {
                let a: i32 = a.parse().map_err(|_| ())?;
                let b: i32 = b.parse().map_err(|_| ())?;
                if a < b {
                    return Ok(true);
                }
            } else if digits(a) || digits(b) {
                // The reference returns true in either mixed numeric case.
                return Ok(true);
            }
            if a < b {
                return Ok(true);
            }
        }
        Ok(a.count() < b.count())
    }

    fn less(&self, other: &Self) -> Parsed<bool> {
        match self.number_order(other) {
            Ordering::Less => Ok(true),
            Ordering::Greater => Ok(false),
            Ordering::Equal if self.prerelease == other.prerelease => Ok(false),
            Ordering::Equal => self.less_prerelease(other),
        }
    }

    fn greater(&self, other: &Self) -> Parsed<bool> {
        match self.number_order(other) {
            Ordering::Less => Ok(false),
            Ordering::Greater => Ok(true),
            Ordering::Equal if self.prerelease == other.prerelease => Ok(false),
            Ordering::Equal => Ok(!self.less_prerelease(other)?),
        }
    }

    fn less_equal(&self, other: &Self) -> Parsed<bool> {
        Ok(self.less(other)? || self.equal(other))
    }

    fn greater_equal(&self, other: &Self) -> Parsed<bool> {
        Ok(self.greater(other)? || self.equal(other))
    }

    fn zero_wildcards(&mut self) {
        self.number = self.number.map(|part| part.max(0));
    }

    fn increment(&self, component: usize) -> Self {
        let mut number = self.number;
        number[component] = number[component].wrapping_add(1);
        number[component + 1..].fill(0);
        Self {
            number,
            prerelease: String::new(),
            build: String::new(),
        }
    }

    fn satisfies(&self, text: &str) -> Parsed<bool> {
        let delimited = delimit_range(text);
        let mut input = tokens(&delimited);
        if self.range(&mut input)? {
            return if input.peek().is_none_or(|token| or(token)) {
                Ok(true)
            } else {
                Err(())
            };
        }
        while take_if(&mut input, or).is_some() {
            if self.range(&mut input)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn range(&self, input: &mut Tokens<'_>) -> Parsed<bool> {
        let is_operator = |s: &str| matches!(s, "<" | "=" | ">" | "^" | "~");
        if !input.peek().is_some_and(|s| is_operator(s)) {
            let mut start = Self::read(input, true)?;
            if take_if(input, |s| s == " - ").is_some() {
                let mut end = Self::read(input, true)?;
                start.zero_wildcards();
                end.zero_wildcards();
                return Ok(self.greater_equal(&start)? && self.less_equal(&end)?);
            }
            return Ok(self.matches(&start));
        }
        while let Some(operator) = take_if(input, is_operator) {
            let inclusive =
                (operator == "<" || operator == ">") && take_if(input, |s| s == "=").is_some();
            let mut bound = Self::read(input, true)?;
            let matches = match operator {
                "<" if inclusive => self.less_equal(&bound)?,
                "<" => self.less(&bound)?,
                ">" if inclusive => self.greater_equal(&bound)?,
                ">" => self.greater(&bound)?,
                "=" => self.equal(&bound),
                "~" => {
                    let component = usize::from(bound.number[1] >= 0);
                    bound.zero_wildcards();
                    self.greater_equal(&bound)? && self.less(&bound.increment(component))?
                }
                "^" if self.matches(&bound) => true,
                "^" => match bound.number.iter().position(|part| *part > 0) {
                    Some(component) => {
                        self.greater_equal(&bound)? && self.less(&bound.increment(component))?
                    }
                    None => false,
                },
                _ => unreachable!("The guard accepts only known operators."),
            };
            if !matches {
                return if input.peek().is_none_or(|s| whitespace(s)) {
                    Ok(false)
                } else {
                    Err(())
                };
            }
            take_if(input, whitespace);
        }
        Ok(true)
    }
}
