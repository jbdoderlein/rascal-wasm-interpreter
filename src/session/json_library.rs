//! String JSON operations. Reference: lang/json/IO.rsc and JsonValueReader/Writer.java.
use super::*;
use serde::de::{MapAccess, Visitor};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::fmt;

const MODULE: &str = "lang::json::IO";
const MAX_DEPTH: usize = 64;

// Keep object occurrences in source order. A duplicate must not hide a type error.
struct Object(Vec<(String, Box<RawValue>)>);
impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Object;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Object, M::Error> {
                let mut fields = vec![];
                while let Some(pair) = map.next_entry()? {
                    fields.push(pair);
                }
                Ok(Object(fields))
            }
        }
        d.deserialize_map(Fields)
    }
}

#[derive(Default)]
struct WriteOptions {
    indent: usize,
    drop_origins: bool,
    constructors: bool,
    datatypes: bool,
}

impl Evaluator<'_> {
    pub(super) fn json_library_call(
        &self,
        name: &str,
        args: &[TypedValue],
        keywords: &BTreeMap<String, TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, name) = name
            .rsplit_once("::")
            .map_or((None, name), |(q, n)| (Some(q), n));
        if !self.session.imports.contains(MODULE)
            || qualification.is_some_and(|q| q != MODULE)
            || !matches!(name, "parseJSON" | "asJSON")
        {
            return None;
        }
        let span = self.trim_span(span);
        Some((|| {
            if name == "asJSON" {
                if args.len() != 1 {
                    return Err(self.error(span, "CallFailed", "asJSON requires one value."));
                }
                let mut options = WriteOptions {
                    drop_origins: true,
                    ..WriteOptions::default()
                };
                for (key, value) in keywords {
                    match key.as_str() {
                        "indent" => {
                            let Value::Integer(n) = &value.value else {
                                return Err(self.error(
                                    span,
                                    "UnexpectedType",
                                    "The JSON indentation must have type int.",
                                ));
                            };
                            let Some(n) = n.to_i32() else {
                                return Err(self.error(span,"UnsupportedOperation","JSON indentation outside the signed 32-bit range is not supported."));
                            };
                            options.indent = if n > 0 { (n % 9) as usize } else { 0 };
                        }
                        "explicitConstructorNames" => {
                            options.constructors = self.json_bool(value, span)?
                        }
                        "explicitDataTypes" => options.datatypes = self.json_bool(value, span)?,
                        "dropOrigins" => options.drop_origins = self.json_bool(value, span)?,
                        "unpackedLocations"
                        | "dateTimeAsInt"
                        | "rationalsAsString"
                        | "fileLocationsAsPathOnly" => {
                            self.json_bool(value, span)?;
                        }
                        "dateTimeFormat" => {
                            if !matches!(value.value, Value::String(_)) {
                                return Err(self.error(
                                    span,
                                    "UnexpectedType",
                                    "The JSON date format must have type str.",
                                ));
                            }
                        }
                        "formatter" => {
                            return Err(self.error(
                                span,
                                "UnsupportedOperation",
                                "Custom JSON formatters are not supported.",
                            ))
                        }
                        _ => {} // The pinned function ignores unknown keyword arguments.
                    }
                }
                let mut out = String::new();
                self.write_json(&args[0].value, &options, &mut out, 0, span)?;
                return Ok(TypedValue::plain(Value::String(out)));
            }
            if args.len() != 2 {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "parseJSON requires a reified type and a string.",
                ));
            }
            let Value::Data {
                datatype,
                constructor,
                arguments,
                ..
            } = &args[0].value
            else {
                return Err(self.error(span, "CallFailed", "parseJSON requires a reified type."));
            };
            if datatype != "type" || constructor != "type" || arguments.len() != 1 {
                return Err(self.error(span, "CallFailed", "parseJSON requires a reified type."));
            }
            let Value::String(text) = &args[1].value else {
                return Err(self.error(span, "CallFailed", "parseJSON requires a string."));
            };
            for (key, value) in keywords {
                match key.as_str() {
                    "lenient"
                    | "trackOrigins"
                    | "explicitConstructorNames"
                    | "explicitDataTypes" => {
                        if self.json_bool(value, span)? {
                            return Err(self.error(
                                span,
                                "UnsupportedOperation",
                                format!("JSON option {key:?} is not supported when true."),
                            ));
                        }
                    }
                    "dateTimeFormat" => {
                        if !matches!(value.value, Value::String(_)) {
                            return Err(self.error(
                                span,
                                "UnexpectedType",
                                "The JSON date format must have type str.",
                            ));
                        }
                    }
                    "parser" | "nulls" => {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "Custom JSON parsers and null mappings are not supported.",
                        ))
                    }
                    _ => {}
                }
            }
            self.check(span)?;
            // Raw values retain large integers. Decode only the first document, as the reference does.
            let mut decoder = serde_json::Deserializer::from_str(text).into_iter::<Box<RawValue>>();
            let raw = decoder
                .next()
                .transpose()
                .map_err(|e| self.json_decode_error(e, span))?
                .ok_or_else(|| self.error(span, "ParseError", "The JSON input is empty."))?;
            let end = decoder.byte_offset();
            if matches!(raw.get().as_bytes().first(), Some(b'0'..=b'9' | b'-'))
                && text.as_bytes().get(end).is_some_and(u8::is_ascii_digit)
            {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Legacy JSON number spellings are not supported.",
                ));
            }
            let ty = arguments[0].clone();
            let value = self.read_json(&raw, &ty, 0, span)?;
            Ok(TypedValue { value, ty })
        })())
    }

    fn json_bool(&self, value: &TypedValue, span: Span) -> Result<bool, ExecutionError> {
        if let Value::Boolean(b) = value.value {
            Ok(b)
        } else {
            Err(self.error(
                span,
                "UnexpectedType",
                "The JSON option must have type bool.",
            ))
        }
    }
    fn json_decode_error(&self, error: serde_json::Error, span: Span) -> ExecutionError {
        // Gson accepts legacy lexical forms which serde_json does not accept.
        let kind = if error.is_syntax() {
            "UnsupportedOperation"
        } else {
            "ParseError"
        };
        self.error(span, kind, format!("The JSON decoder stopped: {error}"))
    }
    fn json_depth(&self, depth: usize, span: Span) -> Result<(), ExecutionError> {
        self.check(span)?;
        if depth > MAX_DEPTH {
            return Err(self.error(span, "ResourceLimit", "The JSON nesting limit was reached."));
        }
        Ok(())
    }
    fn read_json(
        &self,
        raw: &RawValue,
        expected: &Type,
        depth: usize,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        self.json_depth(depth, span)?;
        let ty = expected.unlabel();
        let text = raw.get();
        let failure = || {
            self.error(
                span,
                "ParseError",
                format!("The JSON value does not match {}.", expected.name()),
            )
        };
        if text == "null" {
            return match ty {
                Type::Int => Ok(Value::Integer((-1).into())),
                Type::Real | Type::Num => {
                    Ok(Value::Real(crate::decimal::Decimal::parse("-1.0").unwrap()))
                }
                Type::Bool => Ok(Value::Boolean(false)),
                Type::Str => Ok(Value::String(String::new())),
                Type::Value | Type::Node => Ok(Value::Node {
                    name: "null".into(),
                    children: vec![].into(),
                    keywords: BTreeMap::new().into(),
                }),
                Type::List(_) => Ok(Value::List(vec![].into())),
                Type::Set(_) => Ok(Value::Set(vec![].into())),
                Type::Map(..) => Ok(Value::Map(vec![].into())),
                _ => Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "The JSON null default for this type is not supported.",
                )),
            };
        }
        match ty {
            Type::Value => {
                let inferred = match text.as_bytes()[0] {
                    b'"' => Type::Str,
                    b'[' => Type::List(Box::new(Type::Value)),
                    b'{' => Type::Node,
                    b't' | b'f' => Type::Bool,
                    _ => Type::Num,
                };
                self.read_json(raw, &inferred, depth + 1, span)
            }
            Type::Int | Type::Num | Type::Real => {
                let token = if text.starts_with('"') {
                    serde_json::from_str::<String>(text)
                        .map_err(|e| self.json_decode_error(e, span))?
                } else {
                    text.into()
                };
                if matches!(ty, Type::Num)
                    && (token.starts_with('[')
                        || token.contains('r')
                            && token
                                .as_bytes()
                                .first()
                                .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-')))
                {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Rational JSON numbers are not supported.",
                    ));
                }
                if matches!(ty, Type::Real)
                    || matches!(ty, Type::Num) && token.contains(['.', 'e', 'E'])
                {
                    return crate::decimal::Decimal::parse(&token)
                        .map(Value::Real)
                        .map_err(|m| {
                            if m.contains("limit") || m.contains("range") {
                                self.decimal_error(m, span)
                            } else {
                                self.error(span, "ParseError", m)
                            }
                        });
                }
                BigInt::parse_bytes(token.as_bytes(), 10)
                    .map(Value::Integer)
                    .ok_or_else(failure)
            }
            Type::Bool => match text {
                "true" => Ok(Value::Boolean(true)),
                "false" => Ok(Value::Boolean(false)),
                _ => Err(failure()),
            },
            Type::Str => {
                if text.starts_with('"') {
                    serde_json::from_str(text)
                        .map(Value::String)
                        .map_err(|e| self.json_decode_error(e, span))
                } else if matches!(text.as_bytes()[0], b'0'..=b'9' | b'-') {
                    Ok(Value::String(text.into()))
                } else {
                    Err(failure())
                }
            }
            Type::List(element) | Type::Set(element) => {
                let array: Vec<Box<RawValue>> =
                    serde_json::from_str(text).map_err(|_| failure())?;
                let mut values = vec![];
                for raw in array {
                    let value = self.read_json(&raw, element, depth + 1, span)?;
                    if !matches!(ty, Type::Set(_))
                        || !crate::value::contains(&values, &value)
                            .map_err(|m| self.semantic(m, span))?
                    {
                        values.push(value);
                    }
                }
                Ok(if matches!(ty, Type::Set(_)) {
                    Value::Set(values.into())
                } else {
                    Value::List(values.into())
                })
            }
            Type::Tuple(types) => {
                let array: Vec<Box<RawValue>> =
                    serde_json::from_str(text).map_err(|_| failure())?;
                if array.len() != types.len() {
                    return Err(failure());
                }
                Ok(Value::Tuple(
                    array
                        .iter()
                        .zip(types)
                        .map(|(r, t)| self.read_json(r, t, depth + 1, span))
                        .collect::<Result<_, _>>()?,
                ))
            }
            Type::Map(key, value) => {
                let mut pairs = vec![];
                if text.starts_with('{') {
                    let Object(fields) =
                        serde_json::from_str(text).map_err(|e| self.json_decode_error(e, span))?;
                    if !fields.is_empty() && !matches!(key.unlabel(), Type::Str) {
                        return Err(failure());
                    }
                    for (name, raw) in fields {
                        let value = self.read_json(&raw, value, depth + 1, span)?;
                        self.json_put(&mut pairs, Value::String(name), value, span)?;
                    }
                } else {
                    let array: Vec<Vec<Box<RawValue>>> =
                        serde_json::from_str(text).map_err(|_| failure())?;
                    for pair in array {
                        let [k, v] = pair.as_slice() else {
                            return Err(failure());
                        };
                        let k = self.read_json(k, key, depth + 1, span)?;
                        let v = self.read_json(v, value, depth + 1, span)?;
                        self.json_put(&mut pairs, k, v, span)?;
                    }
                }
                Ok(Value::Map(pairs.into()))
            }
            Type::Node => {
                let Object(fields) = serde_json::from_str(text).map_err(|_| failure())?;
                let mut name = "object".into();
                let mut children = BTreeMap::new();
                let mut keywords = BTreeMap::new();
                for (key, raw) in fields {
                    if key == "_name" {
                        let Value::String(n) = self.read_json(&raw, &Type::Str, depth + 1, span)?
                        else {
                            unreachable!()
                        };
                        name = n;
                    } else {
                        let value = self.read_json(&raw, &Type::Value, depth + 1, span)?;
                        if key.starts_with("__arg") {
                            children.insert(key, value);
                        } else {
                            keywords.insert(key, value);
                        }
                    }
                }
                Ok(Value::Node {
                    name,
                    children: children.into_values().collect(),
                    keywords: keywords.into(),
                })
            }
            _ => Err(self.error(
                span,
                "UnsupportedOperation",
                "JSON decoding for this type is not supported.",
            )),
        }
    }
    fn json_put(
        &self,
        pairs: &mut Vec<(Value, Value)>,
        key: Value,
        value: Value,
        span: Span,
    ) -> Result<(), ExecutionError> {
        for (old, target) in pairs.iter_mut() {
            if old.equal(&key).map_err(|m| self.semantic(m, span))? {
                *target = value;
                return Ok(());
            }
        }
        pairs.push((key, value));
        Ok(())
    }

    pub(super) fn content_json(&self, value: &Value, span: Span) -> Result<String, ExecutionError> {
        let mut out = String::new();
        self.write_json(
            value,
            &WriteOptions {
                drop_origins: true,
                ..WriteOptions::default()
            },
            &mut out,
            0,
            span,
        )?;
        Ok(out)
    }
    fn write_json(
        &self,
        value: &Value,
        options: &WriteOptions,
        out: &mut String,
        depth: usize,
        span: Span,
    ) -> Result<(), ExecutionError> {
        self.json_depth(depth, span)?;
        match value {
            Value::Integer(n) => out.push_str(&n.to_string()),
            Value::Real(n) => {
                let text = n.repr();
                if text.ends_with('.') {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "The reference rejects this whole-real JSON spelling.",
                    ));
                }
                out.push_str(&text);
            }
            Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::String(s) => out.push_str(&json_string(s)),
            Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => {
                out.push('[');
                for (i, v) in xs.iter().enumerate() {
                    json_separator(out, i, depth + 1, options.indent);
                    self.write_json(v, options, out, depth + 1, span)?;
                }
                json_close(out, xs.is_empty(), depth, options.indent, ']');
            }
            Value::Map(xs) if xs.iter().all(|(k, _)| matches!(k, Value::String(_))) => {
                let fields = xs
                    .iter()
                    .map(|(k, v)| {
                        let Value::String(k) = k else { unreachable!() };
                        (k.clone(), v)
                    })
                    .collect();
                self.write_json_object(fields, options, out, depth, span)?;
            }
            Value::Map(xs) => {
                out.push('[');
                for (i, (k, v)) in xs.iter().enumerate() {
                    json_separator(out, i, depth + 1, options.indent);
                    out.push('[');
                    json_separator(out, 0, depth + 2, options.indent);
                    self.write_json(k, options, out, depth + 2, span)?;
                    json_separator(out, 1, depth + 2, options.indent);
                    self.write_json(v, options, out, depth + 2, span)?;
                    json_close(out, false, depth + 1, options.indent, ']');
                }
                json_close(out, xs.is_empty(), depth, options.indent, ']');
            }
            Value::Node {
                name,
                children,
                keywords,
            } => {
                let name_value = Value::String(name.clone());
                let mut fields = vec![("_name".into(), &name_value)];
                fields.extend(
                    children
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (format!("__arg{i}"), v)),
                );
                let origin = if keywords.contains_key("rascal-src") {
                    "rascal-src"
                } else {
                    "src"
                };
                fields.extend(
                    keywords
                        .iter()
                        .filter(|(k, _)| !options.drop_origins || k.as_str() != origin)
                        .map(|(k, v)| (k.clone(), v)),
                );
                self.write_json_object(fields, options, out, depth, span)?;
            }
            Value::Data {
                datatype,
                constructor,
                fields,
                keywords,
                declaration,
                arguments,
            } => {
                if datatype == "Maybe" && arguments.len() == 1 {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Maybe JSON serialization has a reference failure and is not supported.",
                    ));
                }
                if !options.constructors
                    && !options.datatypes
                    && fields.is_empty()
                    && keywords.is_empty()
                {
                    out.push_str(&json_string(constructor));
                    return Ok(());
                }
                let schema_fields = declaration
                    .as_ref()
                    .map(|c| &c.fields)
                    .or_else(|| {
                        self.session
                            .datatypes
                            .get(datatype)
                            .and_then(|d| d.constructors.get(constructor))
                            .map(|c| &c.positional)
                    })
                    .ok_or_else(|| {
                        self.error(
                            span,
                            "UnsupportedOperation",
                            "The JSON constructor field labels are not available.",
                        )
                    })?;
                if schema_fields.len() != fields.len() {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "The JSON constructor fields do not match their schema.",
                    ));
                }
                let constructor_value = Value::String(constructor.clone());
                let datatype_value = Value::String(datatype.clone());
                let mut object = vec![];
                if options.constructors || options.datatypes {
                    object.push(("_constructor".into(), &constructor_value));
                }
                if options.datatypes {
                    object.push(("_type".into(), &datatype_value));
                }
                object.extend(
                    schema_fields
                        .iter()
                        .zip(fields)
                        .map(|((_, name), v)| (name.clone(), v)),
                );
                object.extend(keywords.iter().map(|(name, v)| (name.clone(), v)));
                self.write_json_object(object, options, out, depth, span)?;
            }
            _ => {
                return Err(self.error(
                    span,
                    "IO",
                    "External values are not supported by JSON serialization.",
                ))
            }
        }
        Ok(())
    }
    fn write_json_object(
        &self,
        fields: Vec<(String, &Value)>,
        options: &WriteOptions,
        out: &mut String,
        depth: usize,
        span: Span,
    ) -> Result<(), ExecutionError> {
        out.push('{');
        for (i, (name, value)) in fields.iter().enumerate() {
            json_separator(out, i, depth + 1, options.indent);
            out.push_str(&json_string(name));
            out.push(':');
            if options.indent > 0 {
                out.push(' ');
            }
            self.write_json(value, options, out, depth + 1, span)?;
        }
        json_close(out, fields.is_empty(), depth, options.indent, '}');
        Ok(())
    }
}
fn json_string(s: &str) -> String {
    serde_json::to_string(s)
        .unwrap()
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
fn json_separator(out: &mut String, index: usize, depth: usize, indent: usize) {
    if index > 0 {
        out.push(',');
    }
    if indent > 0 {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth * indent));
    }
}
fn json_close(out: &mut String, empty: bool, depth: usize, indent: usize, close: char) {
    if !empty && indent > 0 {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth * indent));
    }
    out.push(close);
}
