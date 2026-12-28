//! Owned Rascal location values. Reference: SourceLocationResult and vallang 1.1.1.
use crate::shared::Shared;
use crate::{command::Type, value::Value};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum LocationNative {
    Relativize,
    Mavenize,
    Jarify,
    SameFile,
    StrictlyContained,
    Contained,
    Overlapping,
}

impl LocationNative {
    pub fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "relativize" => Self::Relativize,
            "mavenize" => Self::Mavenize,
            "jarify" => Self::Jarify,
            "isSameFile" => Self::SameFile,
            "isStrictlyContainedIn" => Self::StrictlyContained,
            "isContainedIn" => Self::Contained,
            "isOverlapping" => Self::Overlapping,
            _ => return None,
        })
    }

    pub fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        match self {
            Self::Relativize => {
                result.unlabel() == &Type::Loc && parameters == [Type::Loc, Type::Loc]
            }
            Self::Mavenize | Self::Jarify => {
                result.unlabel() == &Type::Loc && parameters == [Type::Loc]
            }
            _ => result.unlabel() == &Type::Bool && parameters == [Type::Loc, Type::Loc],
        }
    }

    pub fn execute(
        self,
        first: &SourceLocationValue,
        second: Option<&SourceLocationValue>,
    ) -> Result<Value, LocationError> {
        let location = |value: SourceLocationValue| Value::Location(value.into());
        match self {
            Self::Relativize => Ok(location(
                first.relativize(second.expect("Binary location binding")),
            )),
            Self::Mavenize => Err(error(
                "UnsupportedOperation",
                "Maven repository resolution is unavailable.",
            )),
            Self::Jarify => Ok(location(first.jarify())),
            operation => {
                let second = second.expect("Binary location binding");
                if !first.same_file(second) {
                    return Ok(Value::Boolean(false));
                }
                let contains = match (&first.region, &second.region) {
                    (Some(inner), Some(outer)) => {
                        outer.offset <= inner.offset && inner.end_offset() <= outer.end_offset()
                    }
                    (None, Some(_)) => false,
                    (_, None) => true,
                };
                Ok(Value::Boolean(match operation {
                    Self::SameFile => true,
                    Self::Contained => contains,
                    // Prelude uses signed Java int arithmetic for range ends.
                    Self::StrictlyContained => match (&first.region, &second.region) {
                        (Some(inner), Some(outer)) => {
                            contains
                                && (inner.offset != outer.offset
                                    || inner.end_offset() != outer.end_offset())
                        }
                        (Some(inner), None) => inner.length > 0,
                        _ => false,
                    },
                    Self::Overlapping => match (&first.region, &second.region) {
                        (Some(a), Some(b)) => {
                            let includes_start = |inner: &Region, outer: &Region| {
                                outer.offset <= inner.offset
                                    && inner.offset <= outer.end_offset().wrapping_sub(1)
                            };
                            includes_start(a, b) || includes_start(b, a)
                        }
                        _ => true,
                    },
                    _ => unreachable!(),
                }))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceLocationValue {
    // Equality compares the fields in this order. Locations of one file differ
    // only in the region, so it comes first.
    region: Option<Region>,
    uri: crate::shared::Shared<Uri>,
}
impl std::hash::Hash for SourceLocationValue {
    // A collection search hashes many locations. The region and the length of the
    // path separate almost all of them. Equality compares the other parts.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let path = self.uri.path.as_deref().unwrap_or_default();
        match &self.region {
            Some(region) => {
                (region.offset, region.length).hash(state);
                path.len().hash(state);
            }
            None => (path, &self.uri.authority).hash(state),
        }
    }
}
/// The locations in one file share this part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Uri {
    scheme: String,
    authority: Option<String>,
    path: Option<String>,
    query: Option<String>,
    fragment: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Region {
    offset: i32,
    length: i32,
    lines: Option<((i32, i32), (i32, i32))>,
}
impl Region {
    fn end_offset(&self) -> i32 {
        self.offset.wrapping_add(self.length)
    }
}

#[derive(Debug)]
pub(crate) struct LocationError {
    pub kind: &'static str,
    pub message: String,
}
fn error(kind: &'static str, message: impl Into<String>) -> LocationError {
    LocationError {
        kind,
        message: message.into(),
    }
}
fn nonempty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}
fn decode(s: &str) -> Result<String, LocationError> {
    let mut bytes = Vec::new();
    let mut input = s.bytes();
    while let Some(b) = input.next() {
        if b == b'%' {
            let digit = |b: Option<u8>| b.and_then(|b| (b as char).to_digit(16));
            let a = digit(input.next());
            let b = digit(input.next());
            let (Some(a), Some(b)) = (a, b) else {
                return Err(error(
                    "MalFormedURI",
                    "The URI contains an invalid percent escape.",
                ));
            };
            bytes.push((a * 16 + b) as u8);
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8(bytes).map_err(|_| {
        error(
            "UnsupportedOperation",
            "URI escapes with invalid UTF-8 are not supported.",
        )
    })
}
fn encode(s: &str, part: &str) -> String {
    let mut result = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric()
            || b"-._~!$&'()*+,;=".contains(&b)
            || match part {
                "authority" => b"[]:@".contains(&b),
                "path" => b"/:@".contains(&b),
                _ => b"/?:@".contains(&b),
            }
        {
            result.push(b as char);
        } else {
            result.push_str(&format!("%{b:02X}"));
        }
    }
    result
}
fn position(value: &Value, update: bool) -> Result<(i32, i32), LocationError> {
    let Value::Tuple(xs) = value else {
        return Err(error(
            "UnexpectedType",
            "A line position requires tuple[int,int].",
        ));
    };
    if xs.len() != 2 {
        return Err(error(
            "UnexpectedType",
            "A line position requires tuple[int,int].",
        ));
    }
    let (Value::Integer(a), Value::Integer(b)) = (&xs[0], &xs[1]) else {
        return Err(error(
            "UnexpectedType",
            "A line position requires tuple[int,int].",
        ));
    };
    let converted = if update {
        (Some(update_integer(a)?), Some(update_integer(b)?))
    } else {
        (a.to_i32(), b.to_i32())
    };
    let (Some(a), Some(b)) = converted else {
        return Err(error(
            "IllegalArgument",
            "The line position exceeds the signed 32-bit range.",
        ));
    };
    if a < 0 || b < 0 {
        return Err(error(
            "IllegalArgument",
            "Line positions must be nonnegative.",
        ));
    }
    Ok((a, b))
}
fn update_integer(n: &crate::integer::Integer) -> Result<i32, LocationError> {
    n.to_i32()
        .ok_or_else(|| error("ArithmeticException", "BigInteger out of int range"))
}
fn int_value(value: &Value) -> Result<i32, LocationError> {
    let Value::Integer(n) = value else {
        return Err(error("UnexpectedType", "This location field requires int."));
    };
    n.to_i32().ok_or_else(|| {
        error(
            "NumberFormatException",
            "The integer exceeds the signed 32-bit range.",
        )
    })
}
fn valid_server_host(host: &str) -> bool {
    if let Some(address) = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
    {
        return address.parse::<std::net::Ipv6Addr>().is_ok();
    }
    !host.is_empty()
        && host.trim_end_matches('.').split('.').all(|label| {
            label
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn int(n: i32) -> Value {
    Value::Integer(n.into())
}
fn pair((a, b): (i32, i32)) -> Value {
    Value::Tuple(vec![int(a), int(b)].into())
}
fn pair_type() -> Type {
    Type::Tuple(
        vec![
            Type::Label(Shared::from(Type::Int), "line".into()),
            Type::Label(Shared::from(Type::Int), "column".into()),
        ]
        .into(),
    )
}
impl std::ops::Deref for SourceLocationValue {
    type Target = Uri;
    fn deref(&self) -> &Uri {
        &self.uri
    }
}
impl SourceLocationValue {
    pub(crate) fn from_binary_parts(
        scheme: &str,
        authority: &str,
        path: &str,
        query: Option<&str>,
        fragment: Option<&str>,
    ) -> Result<Self, LocationError> {
        Self::parts(
            scheme.into(),
            authority.into(),
            path.into(),
            query.map(str::to_owned),
            fragment.map(str::to_owned),
        )
    }

    pub(crate) fn with_binary_region(
        mut self,
        offset: i32,
        length: i32,
        lines: Option<((i32, i32), (i32, i32))>,
    ) -> Result<Self, LocationError> {
        self.region = Some(Region {
            offset,
            length,
            lines,
        });
        self.validate_region()?;
        Ok(self)
    }
    pub(crate) fn scheme(&self) -> &str {
        &self.scheme
    }

    pub(crate) fn authority_and_path(&self) -> (&str, &str) {
        (
            self.authority.as_deref().unwrap_or(""),
            self.path.as_deref().unwrap_or("/"),
        )
    }

    pub fn parse(uri: &str) -> Result<Self, LocationError> {
        if uri.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '"' | '<' | '>' | '\\' | '|' | '{' | '}' | '^' | '`')
        }) {
            return Err(error(
                "MalFormedURI",
                "The URI contains an invalid character.",
            ));
        }
        if uri.matches('#').count() > 1 || uri.ends_with("://") {
            return Err(error(
                "MalFormedURI",
                "The URI is incomplete or contains a second fragment marker.",
            ));
        }
        let Some((scheme, rest)) = uri.split_once("://") else {
            return Err(error(
                "MalFormedURI",
                "A location requires a hierarchical URI with a scheme.",
            ));
        };
        let (rest, fragment) = rest
            .split_once('#')
            .map_or((rest, None), |(a, b)| (a, Some(b)));
        let (rest, query) = rest
            .split_once('?')
            .map_or((rest, None), |(a, b)| (a, Some(b)));
        let (authority, path) = rest
            .find('/')
            .map_or((rest, ""), |i| (&rest[..i], &rest[i..]));
        let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        if host.contains(['[', ']']) {
            let valid = host.strip_prefix('[').and_then(|h| h.split_once(']'));
            let Some((address, suffix)) = valid else {
                return Err(error(
                    "MalFormedURI",
                    "The URI authority has invalid brackets.",
                ));
            };
            if address.contains('%') {
                return Err(error(
                    "UnsupportedOperation",
                    "IPv6 zone identifiers are not supported.",
                ));
            }
            if address.parse::<std::net::Ipv6Addr>().is_err()
                || !(suffix.is_empty()
                    || suffix
                        .strip_prefix(':')
                        .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit())))
            {
                return Err(error("MalFormedURI", "The IPv6 authority is invalid."));
            }
        }
        Self::parts(
            scheme.into(),
            decode(authority)?,
            decode(path)?,
            query.map(decode).transpose()?,
            fragment.map(decode).transpose()?,
        )
    }
    fn parts(
        scheme: String,
        authority: String,
        path: String,
        query: Option<String>,
        fragment: Option<String>,
    ) -> Result<Self, LocationError> {
        if !scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            || !scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        {
            return Err(error("MalFormedURI", "The URI scheme is invalid."));
        }
        let authority = if let Some((user, host)) = authority.rsplit_once('@') {
            format!("{user}@{}", host.to_lowercase())
        } else {
            authority.to_lowercase()
        };
        let mut normalized = String::new();
        if !path.is_empty() && !path.starts_with('/') {
            normalized.push('/');
        }
        for c in path.chars() {
            if c != '/' || !normalized.ends_with('/') {
                normalized.push(c);
            }
        }
        if normalized == "/" {
            normalized.clear();
        }
        Ok(Self {
            region: None,
            uri: Uri {
                scheme: scheme.to_ascii_lowercase(),
                authority: nonempty(authority),
                path: nonempty(normalized),
                query: query.and_then(nonempty),
                fragment: fragment.and_then(nonempty),
            }
            .into(),
        })
    }
    // Prelude compares resource locations without regions or fragments.
    fn same_file(&self, other: &Self) -> bool {
        self.scheme == other.scheme
            && self.authority == other.authority
            && self.path == other.path
            && self.query == other.query
    }

    fn relativize(&self, inside: &Self) -> Self {
        fn trim_trailing_slash(location: &SourceLocationValue) -> SourceLocationValue {
            let mut result = location.clone();
            // URIUtil.changePath discards a region when it removes the trailing slash.
            if let Some(path) = location.path.as_deref().unwrap_or("/").strip_suffix('/') {
                result.uri.path = nonempty(path.into());
                result.region = None;
            }
            result
        }

        let outside = trim_trailing_slash(self);
        let child = trim_trailing_slash(inside);
        let relative_path = if outside == child {
            None
        } else {
            if outside.scheme != child.scheme || outside.authority != child.authority {
                return inside.clone();
            }
            let parent = outside.path.as_deref().unwrap_or("");
            let path = child.path.as_deref().unwrap_or("");
            let Some(suffix) = path
                .strip_prefix(parent)
                .filter(|s| s.starts_with('/') && s.len() > 1)
            else {
                return inside.clone();
            };
            Some(suffix.to_owned())
        };
        Self {
            region: None,
            uri: Uri {
                scheme: "relative".into(),
                authority: None,
                path: relative_path,
                query: None,
                fragment: None,
            }
            .into(),
        }
    }

    fn jarify(&self) -> Self {
        let Some(path) = self.path.as_deref().filter(|path| path.ends_with(".jar")) else {
            return self.clone();
        };
        Self {
            region: None,
            uri: Uri {
                scheme: format!("jar+{}", self.scheme),
                path: Some(format!("{path}!/")),
                ..Uri::clone(&self.uri)
            }
            .into(),
        }
    }

    pub fn uri(&self) -> String {
        let mut s = format!(
            "{}://{}",
            self.scheme,
            encode(self.authority.as_deref().unwrap_or(""), "authority")
        );
        if let Some(path) = &self.path {
            s.push_str(&encode(path, "path"));
        } else if self.authority.is_none() {
            s.push('/');
        }
        if let Some(query) = &self.query {
            s.push('?');
            s.push_str(&encode(query, "query"));
        }
        if let Some(fragment) = &self.fragment {
            s.push('#');
            s.push_str(&encode(fragment, "fragment"));
        }
        s
    }
    pub fn display(&self) -> String {
        let mut s = format!("|{}|", self.uri());
        if let Some(r) = &self.region {
            s.push_str(&format!("({},{})", r.offset, r.length));
            if let Some(((a, b), (c, d))) = r.lines {
                s.pop();
                s.push_str(&format!(",<{a},{b}>,<{c},{d}>)"));
            }
        }
        s
    }
    fn validate_region(&self) -> Result<(), LocationError> {
        if let Some(r) = &self.region {
            if r.offset < 0 || r.length < 0 {
                return Err(error(
                    "IllegalArgument",
                    "Offset and length must be nonnegative.",
                ));
            }
            if let Some((a, b)) = r.lines {
                if a.0 < 0
                    || a.1 < 0
                    || b.0 < 0
                    || b.1 < 0
                    || b.0 < a.0
                    || (a.0 == b.0 && b.1 < a.1)
                {
                    return Err(error("IllegalArgument", "The line range is invalid."));
                }
            }
        }
        Ok(())
    }
    /// Return the location of a source region in this file.
    pub fn region(&self, region: &crate::source::Location) -> Result<Self, LocationError> {
        let int = |value: usize| {
            i32::try_from(value).map_err(|_| {
                error(
                    "NumberFormatException",
                    "The integer exceeds the signed 32-bit range.",
                )
            })
        };
        let result = Self {
            region: Some(Region {
                offset: int(region.offset)?,
                length: int(region.length)?,
                lines: Some((
                    (int(region.begin.line)?, int(region.begin.column)?),
                    (int(region.end.line)?, int(region.end.column)?),
                )),
            }),
            uri: self.uri.clone(),
        };
        result.validate_region()?;
        Ok(result)
    }
    pub fn call(&self, args: &[Value]) -> Result<Self, LocationError> {
        if args.len() != 2 && args.len() != 4 {
            return Err(error(
                "SyntaxError",
                "A location call requires two or four arguments.",
            ));
        }
        let offset = int_value(&args[0])?;
        let length = int_value(&args[1])?;
        let lines = if args.len() == 4 {
            Some((position(&args[2], false)?, position(&args[3], false)?))
        } else {
            None
        };
        let mut result = self.clone();
        result.region = Some(Region {
            offset,
            length,
            lines,
        });
        result.validate_region()?;
        Ok(result)
    }
    pub(crate) fn offset_and_length(&self) -> Option<(i32, i32)> {
        self.region.as_ref().map(|r| (r.offset, r.length))
    }

    pub fn defined(&self, name: &str) -> Result<bool, LocationError> {
        Ok(match name {
            "scheme" | "authority" | "path" | "query" | "fragment" | "uri" | "top"
            | "extension" | "params" => true,
            "offset" | "length" => self.region.is_some(),
            "begin" | "end" => self.region.as_ref().is_some_and(|r| r.lines.is_some()),
            "parent" | "file" => self.path.is_some(),
            "host" | "user" | "port" => self.host_scheme()?,
            "ls" => {
                return Err(error(
                    "UnsupportedOperation",
                    "Directory access requires a location resolver.",
                ));
            }
            _ => false,
        })
    }
    fn host_scheme(&self) -> Result<bool, LocationError> {
        match self.scheme.as_str() {
            "http" | "https" => Ok(true),
            "memory" | "file" | "test" | "tmp" | "unknown" | "browser" | "project" => Ok(false),
            _ => Err(error(
                "UnsupportedOperation",
                "Host fields for this scheme are not supported.",
            )),
        }
    }
    fn server_authority(&self) -> Option<(&str, &str, i32)> {
        let authority = self.authority.as_deref()?;
        let (user, address) = authority.rsplit_once('@').unwrap_or(("", authority));
        if user.contains('@') {
            return None;
        }
        let (host, port) = if address.starts_with('[') {
            let close = address.find(']')? + 1;
            let (host, suffix) = address.split_at(close);
            let port = if suffix.is_empty() {
                ""
            } else {
                suffix.strip_prefix(':')?
            };
            (host, port)
        } else {
            address.rsplit_once(':').unwrap_or((address, ""))
        };
        if !valid_server_host(host) {
            return None;
        }
        let port = if port.is_empty() {
            -1
        } else if port.bytes().all(|byte| byte.is_ascii_digit()) {
            port.parse().ok()?
        } else {
            return None;
        };
        Some((user, host, port))
    }
    pub fn read(&self, name: &str) -> Result<(Value, Type), LocationError> {
        let path = self.path.as_deref().unwrap_or("/");
        let string = match name {
            "scheme" => self.scheme.clone(),
            "authority" => self.authority.clone().unwrap_or_default(),
            "path" => path.into(),
            "query" => self.query.clone().unwrap_or_default(),
            "fragment" => self.fragment.clone().unwrap_or_default(),
            "uri" => self.uri(),
            "top" => {
                let mut top = self.clone();
                top.region = None;
                return Ok((Value::Location(top.into()), Type::Loc));
            }
            "offset" | "length" => {
                let r = self.region.as_ref().ok_or_else(|| {
                    error(
                        "UnavailableInformation",
                        "This location has no offset and length.",
                    )
                })?;
                return Ok((
                    int(if name == "offset" { r.offset } else { r.length }),
                    Type::Int,
                ));
            }
            "begin" | "end" => {
                let lines = self.region.as_ref().and_then(|r| r.lines).ok_or_else(|| {
                    error(
                        "UnavailableInformation",
                        "This location has no line positions.",
                    )
                })?;
                return Ok((
                    pair(if name == "begin" { lines.0 } else { lines.1 }),
                    pair_type(),
                ));
            }
            "file" => path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .into(),
            "extension" => path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .and_then(|s| s.rsplit_once('.'))
                .map_or("", |(_, ext)| ext)
                .into(),
            "parent" => {
                if self.path.is_none() {
                    return Err(error("NoParent", "The location has no parent."));
                }
                let path = path.strip_suffix('/').unwrap_or(path);
                let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
                let parent = if self.scheme == "file"
                    && parent.starts_with('/')
                    && !parent[1..].contains('/')
                    && parent.ends_with(':')
                {
                    format!("{parent}/")
                } else {
                    parent.into()
                };
                return self
                    .update("path", &Value::String(parent))
                    .map(|l| (Value::Location(l.into()), Type::Loc));
            }
            "host" | "user" | "port" => {
                if !self.host_scheme()? {
                    return Err(error(
                        "UndeclaredField",
                        "This scheme does not support host fields.",
                    ));
                }
                let Some((user, host, number)) = self.server_authority() else {
                    return if name == "port" {
                        Ok((int(-1), Type::Int))
                    } else {
                        Ok((Value::String(String::new()), Type::Str))
                    };
                };
                if name == "port" {
                    return Ok((int(number), Type::Int));
                }
                if name == "user" {
                    user.into()
                } else {
                    host.into()
                }
            }
            "params" | "ls" => {
                return Err(error(
                    "UnsupportedOperation",
                    "This location operation is not supported yet.",
                ));
            }
            _ => {
                return Err(error(
                    "UndeclaredField",
                    format!("Location field {name:?} is not declared."),
                ));
            }
        };
        Ok((Value::String(string), Type::Str))
    }
    pub fn update(&self, name: &str, value: &Value) -> Result<Self, LocationError> {
        let mut result = self.clone();
        match name {
            "offset" | "length" => {
                let Value::Integer(n) = value else {
                    return Err(error("UnexpectedType", "This location field requires int."));
                };
                let n = update_integer(n)?;
                let r = result.region.get_or_insert(Region {
                    offset: 0,
                    length: 0,
                    lines: None,
                });
                if name == "offset" {
                    r.offset = n;
                } else {
                    r.length = n;
                }
            }
            "begin" | "end" => {
                let p = position(value, true)?;
                let r = result.region.as_mut().ok_or_else(|| {
                    error(
                        "InvalidUseOfLocation",
                        "Line positions require offset and length.",
                    )
                })?;
                let lines = r.lines.get_or_insert((p, p));
                if name == "begin" {
                    lines.0 = p;
                } else {
                    lines.1 = p;
                }
            }
            "top" if matches!(value, Value::Location(_)) => {
                let Value::Location(top) = value else {
                    unreachable!()
                };
                result = (**top).clone();
                result.region = self.region.clone();
            }
            "uri" | "top" => {
                let Value::String(uri) = value else {
                    return Err(error(
                        "UnexpectedType",
                        "This location field requires str or loc.",
                    ));
                };
                result = Self::parse(uri)?;
                result.region = self.region.clone();
            }
            "scheme" | "authority" | "path" | "query" | "fragment" | "file" | "parent"
            | "extension" => {
                let Value::String(s) = value else {
                    return Err(error("UnexpectedType", "This location field requires str."));
                };
                let path = self.path.as_deref().unwrap_or("/");
                match name {
                    "scheme" => result.uri.scheme = s.clone(),
                    "authority" => result.uri.authority = Some(s.clone()),
                    "path" => result.uri.path = Some(s.clone()),
                    "query" => result.uri.query = Some(s.clone()),
                    "fragment" => result.uri.fragment = Some(s.clone()),
                    "file" => {
                        let trailing = path.ends_with('/');
                        let base = path
                            .trim_end_matches('/')
                            .rsplit_once('/')
                            .map_or("", |(p, _)| p);
                        result.uri.path =
                            Some(format!("{base}/{s}{}", if trailing { "/" } else { "" }));
                    }
                    "parent" => {
                        let file = path.rsplit_once('/').map_or("", |(_, f)| f);
                        result.uri.path = Some(format!("{s}/{file}"));
                    }
                    "extension" => {
                        let name_path = path.trim_end_matches('/');
                        if let Some(slash) = name_path.rfind('/') {
                            let name = &name_path[slash + 1..];
                            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
                            let dot = if s.is_empty() || s.starts_with('.') {
                                ""
                            } else {
                                "."
                            };
                            let trailing = &path[name_path.len()..];
                            result.uri.path =
                                Some(format!("{}{stem}{dot}{s}{trailing}", &path[..=slash]));
                        }
                    }
                    _ => unreachable!(),
                }
                let region = result.region.take();
                let uri = result.uri.into_owned();
                result = Self::parts(
                    uri.scheme,
                    uri.authority.unwrap_or_default(),
                    uri.path.unwrap_or_default(),
                    uri.query,
                    uri.fragment,
                )?;
                result.region = region;
            }
            "host" | "user" | "port" => {
                if !self.host_scheme()? {
                    return Err(error(
                        "UndeclaredField",
                        "This scheme does not support host fields.",
                    ));
                }
                let authority = self.server_authority();
                let (user, host, port) = authority.unwrap_or(("", "", -1));
                let (user, host, port) = match (name, value) {
                    ("host", Value::String(host)) => (user, host.as_str(), port),
                    ("user", Value::String(user)) if authority.is_some() => {
                        (user.as_str(), host, port)
                    }
                    ("port", Value::Integer(port)) if authority.is_some() => {
                        (user, host, update_integer(port)?)
                    }
                    ("user" | "port", _) if authority.is_none() => return Ok(result),
                    _ => {
                        return Err(error(
                            "UnexpectedType",
                            "The replacement type does not match the location field.",
                        ))
                    }
                };
                if !valid_server_host(host) {
                    return Err(error("MalFormedURI", "The URI host is invalid."));
                }
                let mut authority = String::new();
                if !user.is_empty() {
                    authority.push_str(user);
                    authority.push('@');
                }
                authority.push_str(host);
                if port != -1 {
                    authority.push(':');
                    authority.push_str(&port.to_string());
                }
                return self.update("authority", &Value::String(authority));
            }
            "ls" | "params" => {
                return Err(error(
                    "UnsupportedOperation",
                    "This location update is not supported yet.",
                ));
            }
            _ => {
                return Err(error(
                    "UndeclaredField",
                    format!("Location field {name:?} is not declared."),
                ));
            }
        }
        result.validate_region()?;
        Ok(result)
    }
    pub fn less_equal(&self, other: &Self) -> (bool, bool) {
        use std::cmp::Ordering;
        match format!("|{}|", self.uri()).cmp(&format!("|{}|", other.uri())) {
            Ordering::Less => return (true, false),
            Ordering::Greater => return (false, false),
            _ => (),
        }
        match (&self.region, &other.region) {
            (None, _) => (false, true),
            (Some(_), None) => (false, false),
            (Some(a), Some(b)) => {
                if a.offset == b.offset {
                    (a.length < b.length, a.length == b.length)
                } else {
                    (
                        b.offset < a.offset
                            && b.offset.wrapping_add(b.length) >= a.offset.wrapping_add(a.length),
                        false,
                    )
                }
            }
        }
    }
}
