//! `parseJSON` and `readJSON`: JsonValueReader of the pinned interpreter (D53).
use super::*;
use crate::json_cursor::{Cursor, Position, Token};
use crate::location::SourceLocationValue;
use std::cmp::Ordering;

/// A value of the `nulls` map. `nothing()` is made when it is used.
pub(super) enum NullValue {
    Value(Value),
    Nothing,
}

pub(super) struct ReadOptions {
    pub date_format: String,
    pub track_origins: bool,
    pub constructors: bool,
    pub datatypes: bool,
    pub parser: Option<TypedValue>,
    pub nulls: Vec<(Type, NullValue)>,
    /// The `src` of origins and errors: the file, or `|unknown:///|` for a string.
    pub root: SourceLocationValue,
}

impl ReadOptions {
    /// `defaultJSONNULLValues` in lang/json/IO.rsc.
    pub(super) fn default_nulls() -> Vec<(Type, NullValue)> {
        let real = || Value::Real(Box::new(crate::decimal::Decimal::parse("-1.0").unwrap()));
        let null_node = || Value::Node {
            name: "null".into(),
            children: vec![].into(),
            keywords: BTreeMap::new().into(),
        };
        vec![
            (
                Type::Applied("Maybe".into(), vec![Type::Value].into()),
                NullValue::Nothing,
            ),
            (Type::Node, NullValue::Value(null_node())),
            (Type::Int, NullValue::Value(Value::Integer((-1).into()))),
            (Type::Num, NullValue::Value(real())),
            (Type::Real, NullValue::Value(real())),
            (
                Type::Rat,
                NullValue::Value(Value::Rational(Box::new(
                    crate::rational::Rational::integer(&(-1).into()),
                ))),
            ),
            (Type::Value, NullValue::Value(null_node())),
            (Type::Str, NullValue::Value(Value::String(String::new()))),
            (
                Type::List(Shared::from(Type::Value)),
                NullValue::Value(Value::List(vec![].into())),
            ),
            (
                Type::Set(Shared::from(Type::Value)),
                NullValue::Value(Value::Set(vec![].into())),
            ),
            (
                Type::Map(Shared::from(Type::Value), Shared::from(Type::Value)),
                NullValue::Value(Value::Map(vec![].into())),
            ),
            (
                Type::Loc,
                NullValue::Value(Value::Location(
                    SourceLocationValue::parse("unknown:///").unwrap().into(),
                )),
            ),
            (Type::Bool, NullValue::Value(Value::Boolean(false))),
        ]
    }
}

pub(super) struct Reader<'o> {
    cursor: Cursor,
    options: &'o ReadOptions,
    depth: usize,
}

/// vallang Type.compareTo: a strict subtype first, else by the type text.
fn type_order(a: &Type, b: &Type) -> Ordering {
    match (a.is_subtype_of(b), b.is_subtype_of(a)) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a.name().cmp(&b.name()),
    }
}

/// Convert a cursor error into a JSON ParseError at the cursor position.
macro_rules! json {
    ($self:ident, $r:ident, $span:ident, $e:expr) => {
        $e.map_err(|message| $self.json_parse_error($r, &message, $span))?
    };
}

impl Evaluator<'_> {
    pub(super) fn json_read_document(
        &mut self,
        text: &str,
        expected: &Type,
        options: &ReadOptions,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let mut reader = Reader {
            cursor: Cursor::new(text),
            options,
            depth: 0,
        };
        let r = &mut reader;
        match self.json_read(r, expected, span)? {
            Some(value) => Ok(value),
            None => Err(self.json_parse_error(
                r,
                "null occurred outside an optionality context and without a registered representation.",
                span,
            )),
        }
    }

    /// JsonValueReader.parseErrorHere: `ParseError` with the reason and the JSON path.
    fn json_parse_error(&self, r: &Reader, cause: &str, span: Span) -> ExecutionError {
        let Position {
            offset,
            line,
            column,
        } = r.cursor.position();
        let location = self.json_region(r, offset, 1, (line, column), (line, column + 1));
        let mut keywords = BTreeMap::new();
        keywords.insert("reason".to_string(), Value::String(cause.into()));
        keywords.insert("path".to_string(), Value::String(r.cursor.path()));
        let value = Value::Data {
            datatype: "RuntimeException".into(),
            constructor: "ParseError".into(),
            arguments: Default::default(),
            fields: vec![location].into(),
            keywords: keywords.into(),
            declaration: None,
        };
        ExecutionError::Thrown(Box::new(ThrownValue {
            dispatch_mismatch: false,
            value,
            diagnostic: Diagnostic::at(&self.source, span, "ParseError", cause),
        }))
    }

    fn json_region(
        &self,
        r: &Reader,
        offset: usize,
        length: usize,
        begin: (usize, usize),
        end: (usize, usize),
    ) -> Value {
        let int = |n: usize| Value::Integer(n.into());
        let pair = |(a, b): (usize, usize)| Value::Tuple(vec![int(a), int(b)].into());
        let root = &r.options.root;
        Value::Location(
            root.call(&[int(offset), int(length), pair(begin), pair(end)])
                .unwrap_or_else(|_| root.clone())
                .into(),
        )
    }

    /// The origin of an object from `{` to `}`.
    fn json_origin(&self, r: &Reader, start: Position, end: Position) -> Value {
        self.json_region(
            r,
            start.offset,
            end.offset - start.offset + 1,
            (start.line, start.column),
            (end.line, end.column + 1),
        )
    }

    /// JsonValueReader.isNull: consume a `null` token.
    fn json_is_null(&self, r: &mut Reader, span: Span) -> Result<bool, ExecutionError> {
        if json!(self, r, span, r.cursor.peek()) == Token::Null {
            json!(self, r, span, r.cursor.next_null());
            return Ok(true);
        }
        Ok(false)
    }

    /// JsonValueReader.inferNullValue: the value of the most specific supertype in the
    /// `nulls` map, if that value has the expected type.
    fn json_null(
        &mut self,
        r: &Reader,
        expected: &Type,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        let best = r
            .options
            .nulls
            .iter()
            .filter(|(ty, _)| expected.is_subtype_of(ty))
            .min_by(|(a, _), (b, _)| type_order(a, b));
        let value = match best {
            None => return Ok(None),
            Some((_, NullValue::Value(value))) => value.clone(),
            Some((_, NullValue::Nothing)) => {
                match self.json_constructor("Maybe", "nothing", vec![], Default::default(), span)? {
                    Some(value) => value,
                    None => return Ok(None),
                }
            }
        };
        Ok(value.ty().is_subtype_of(expected).then_some(value))
    }

    /// Make a constructor value through its declaration, with keyword defaults.
    fn json_constructor(
        &mut self,
        datatype: &str,
        constructor: &str,
        args: Vec<Value>,
        keywords: crate::VecMap<Value>,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        let Some(callee) = self.qualified_constructor(datatype, constructor, span)? else {
            return Ok(None);
        };
        let args = args.into_iter().map(TypedValue::plain).collect();
        let keywords = keywords
            .into_iter()
            .map(|(name, value)| (name, TypedValue::plain(value)))
            .collect();
        Ok(Some(
            self.call_with_keywords(callee, args, keywords, None, span)?
                .value,
        ))
    }

    fn json_read(
        &mut self,
        r: &mut Reader,
        expected: &Type,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        r.depth += 1;
        self.json_depth(r.depth, span)?;
        let result = self.json_read_type(r, expected, span);
        r.depth -= 1;
        result
    }

    fn json_read_type(
        &mut self,
        r: &mut Reader,
        expected: &Type,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        let ty = self.resolve_type(expected, span)?.unlabel().clone();
        let fail = |this: &Self, r: &Reader, message: String| {
            Err(this.json_parse_error(r, &message, span))
        };
        match &ty {
            Type::Int | Type::Real => {
                let what = if ty == Type::Int { "integer" } else { "real" };
                match json!(self, r, span, r.cursor.peek()) {
                    Token::Number | Token::String => {
                        let text = json!(self, r, span, r.cursor.next_string());
                        if ty == Type::Int {
                            match BigInt::parse_bytes(text.as_bytes(), 10) {
                                Some(n) => Ok(Some(Value::Integer(n.into()))),
                                None => fail(
                                    self,
                                    r,
                                    format!(
                                        "Expected integer but got For input string: \"{text}\""
                                    ),
                                ),
                            }
                        } else {
                            match crate::decimal::Decimal::parse(&text) {
                                Ok(n) => Ok(Some(Value::Real(Box::new(n)))),
                                Err(m) if m.contains("limit") || m.contains("range") => {
                                    Err(self.decimal_error(m, span))
                                }
                                Err(_) => fail(self, r, format!("Expected real but got Character {} is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark.", text.chars().find(|c| !c.is_ascii_digit()).unwrap_or(' '))),
                            }
                        }
                    }
                    Token::Null => {
                        json!(self, r, span, r.cursor.next_null());
                        self.json_null(r, &ty, span)
                    }
                    token => fail(self, r, format!("Expected {what} but got {}", token.name())),
                }
            }
            Type::Str => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                Ok(Some(Value::String(json!(
                    self,
                    r,
                    span,
                    r.cursor.next_string()
                ))))
            }
            Type::Bool => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                Ok(Some(Value::Boolean(json!(
                    self,
                    r,
                    span,
                    r.cursor.next_boolean()
                ))))
            }
            Type::Tuple(types) => {
                if self.json_is_null(r, span)? {
                    return Ok(None);
                }
                json!(self, r, span, r.cursor.begin_array());
                let mut values = Vec::new();
                for element in types {
                    values.push(self.json_read(r, element, span)?);
                }
                json!(self, r, span, r.cursor.end_array());
                match values.into_iter().collect::<Option<Vec<_>>>() {
                    Some(values) => Ok(Some(Value::Tuple(values.into()))),
                    None => fail(self, r, "Tuples can not have null elements.".into()),
                }
            }
            Type::List(element) | Type::Set(element) => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                json!(self, r, span, r.cursor.begin_array());
                let mut values = crate::entries::Elements::default();
                while json!(self, r, span, r.cursor.has_next()) {
                    let value = if self.json_is_null(r, span)? {
                        self.json_null(r, element, span)?
                    } else {
                        self.json_read(r, element, span)?
                    };
                    if let Some(value) = value {
                        if !matches!(ty, Type::Set(_))
                            || !values.holds(&value).map_err(|m| self.semantic(m, span))?
                        {
                            values.push_new(value);
                        }
                    }
                }
                json!(self, r, span, r.cursor.end_array());
                Ok(Some(if matches!(ty, Type::Set(_)) {
                    Value::Set(values.into())
                } else {
                    Value::List(values.into())
                }))
            }
            Type::Map(key, value) => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                let mut pairs = Vec::new();
                match json!(self, r, span, r.cursor.peek()) {
                    Token::BeginObject => {
                        json!(self, r, span, r.cursor.begin_object());
                        if !matches!(key.unlabel(), Type::Str)
                            && json!(self, r, span, r.cursor.peek()) != Token::EndObject
                        {
                            return fail(self, r, format!("Can not read JSon object as a map if the key type of the map ({}) is not a string at {}", ty.name(), r.cursor.path()));
                        }
                        while json!(self, r, span, r.cursor.has_next()) {
                            let name = json!(self, r, span, r.cursor.next_name());
                            if let Some(v) = self.json_read(r, value, span)? {
                                self.json_put(&mut pairs, Value::String(name), v, span)?;
                            }
                        }
                        json!(self, r, span, r.cursor.end_object());
                    }
                    Token::BeginArray => {
                        json!(self, r, span, r.cursor.begin_array());
                        while json!(self, r, span, r.cursor.has_next()) {
                            json!(self, r, span, r.cursor.begin_array());
                            let k = self.json_read(r, key, span)?;
                            let v = self.json_read(r, value, span)?;
                            if let (Some(k), Some(v)) = (k, v) {
                                self.json_put(&mut pairs, k, v, span)?;
                            }
                            json!(self, r, span, r.cursor.end_array());
                        }
                        json!(self, r, span, r.cursor.end_array());
                    }
                    _ => {
                        return fail(
                            self,
                            r,
                            format!(
                            "Expected a map encoded as an object or an nested array to match {}",
                            ty.name()
                        ),
                        )
                    }
                }
                Ok(Some(Value::Map(pairs.into())))
            }
            Type::Value => match json!(self, r, span, r.cursor.peek()) {
                Token::Number => self.json_read(r, &Type::Num, span),
                Token::String => self.json_read(r, &Type::Str, span),
                Token::BeginArray => {
                    self.json_read(r, &Type::List(Shared::from(Type::Value)), span)
                }
                Token::BeginObject => self.json_read(r, &Type::Node, span),
                Token::Boolean => self.json_read(r, &Type::Bool, span),
                Token::Name => Ok(Some(Value::String(json!(
                    self,
                    r,
                    span,
                    r.cursor.next_name()
                )))),
                Token::Null => {
                    json!(self, r, span, r.cursor.next_null());
                    self.json_null(r, &ty, span)
                }
                _ => fail(
                    self,
                    r,
                    format!(
                        "Did not expect end of Json value here, while looking for value + at {}",
                        r.cursor.path()
                    ),
                ),
            },
            Type::Num => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                if json!(self, r, span, r.cursor.peek()) == Token::BeginArray {
                    return self.json_read(r, &Type::Rat, span);
                }
                let text = json!(self, r, span, r.cursor.next_string());
                if text.contains('r') {
                    self.json_rational(r, &text, span)
                } else if text.contains(['.', 'e', 'E']) {
                    match crate::decimal::Decimal::parse(&text) {
                        Ok(n) => Ok(Some(Value::Real(Box::new(n)))),
                        Err(m) if m.contains("limit") || m.contains("range") => {
                            Err(self.decimal_error(m, span))
                        }
                        Err(m) => fail(self, r, m.to_string()),
                    }
                } else {
                    match BigInt::parse_bytes(text.as_bytes(), 10) {
                        Some(n) => Ok(Some(Value::Integer(n.into()))),
                        None => fail(self, r, format!("For input string: \"{text}\"")),
                    }
                }
            }
            Type::Rat => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                match json!(self, r, span, r.cursor.peek()) {
                    Token::BeginArray => {
                        json!(self, r, span, r.cursor.begin_array());
                        let numerator = self.json_read(r, &Type::Int, span)?;
                        let denominator = self.json_read(r, &Type::Int, span)?;
                        json!(self, r, span, r.cursor.end_array());
                        let (Some(Value::Integer(n)), Some(Value::Integer(d))) =
                            (numerator, denominator)
                        else {
                            return fail(
                                self,
                                r,
                                "Unexpected internal NullPointerException".into(),
                            );
                        };
                        match crate::rational::Rational::new(n.into(), d.into()) {
                            Ok(q) => Ok(Some(Value::Rational(Box::new(q)))),
                            Err(m) => fail(self, r, m.into()),
                        }
                    }
                    Token::String => {
                        let text = json!(self, r, span, r.cursor.next_string());
                        self.json_rational(r, &text, span)
                    }
                    token => fail(
                        self,
                        r,
                        format!("Expected rational but got {}", token.name()),
                    ),
                }
            }
            Type::Loc => {
                if self.json_is_null(r, span)? {
                    return self.json_null(r, &ty, span);
                }
                match json!(self, r, span, r.cursor.peek()) {
                    Token::String => {
                        let text = json!(self, r, span, r.cursor.next_string());
                        self.json_location_string(r, text.trim(), span).map(Some)
                    }
                    Token::BeginObject => self.json_location_object(r, span).map(Some),
                    _ => fail(
                        self,
                        r,
                        format!(
                            "Could not find string or source location object here: {}",
                            r.cursor.path()
                        ),
                    ),
                }
            }
            Type::DateTime => match json!(self, r, span, r.cursor.peek()) {
                Token::String => {
                    let text = json!(self, r, span, r.cursor.next_string());
                    let parsed = crate::datetime_format::parse(&r.options.date_format, &text)
                        .map_err(|failure| match failure {
                            crate::datetime_format::ParseFailure::Unsupported(what) => self.error(
                                span,
                                "UnsupportedOperation",
                                format!("JSON datetime parsing: {what} are not supported."),
                            ),
                            crate::datetime_format::ParseFailure::Mismatch => self
                                .json_parse_error(
                                    r,
                                    &format!("Could not parse date: {}", r.cursor.path()),
                                    span,
                                ),
                        })?;
                    let date =
                        crate::datetime::DateTimeValue::from_parts(Some(parsed.0), Some(parsed.1))
                            .and_then(|date| {
                                crate::datetime::DateTimeValue::from_epoch_millis(i128::from(
                                    date.instant(),
                                ))
                            })
                            .map_err(|_| {
                                self.json_parse_error(
                                    r,
                                    &format!("Could not parse date: {}", r.cursor.path()),
                                    span,
                                )
                            })?;
                    Ok(Some(Value::DateTime(Box::new(date))))
                }
                Token::Number => {
                    let millis = json!(self, r, span, r.cursor.next_long());
                    let date =
                        crate::datetime::DateTimeValue::from_epoch_millis(i128::from(millis))
                            .map_err(|error| self.error(span, error.kind, error.message))?;
                    Ok(Some(Value::DateTime(Box::new(date))))
                }
                _ => fail(
                    self,
                    r,
                    format!("Expected a datetime instant {}", r.cursor.path()),
                ),
            },
            Type::Node => self.json_read_node(r, span),
            Type::Parameter(_, bound) => self.json_read(r, bound, span),
            Type::Named(name) | Type::Applied(name, _)
                if self.session.datatypes.contains_key(name.as_str()) =>
            {
                self.json_read_data(r, &ty, name, span)
            }
            Type::Void => fail(
                self,
                r,
                format!("Can not read json values of type void: {}", r.cursor.path()),
            ),
            Type::Function(..) | Type::Overloaded(_) => fail(
                self,
                r,
                format!(
                    "Can not read json values of function types: {}",
                    r.cursor.path()
                ),
            ),
            _ => fail(
                self,
                r,
                format!(
                    "External type {}is not implemented yet by the json reader:{}",
                    ty.name(),
                    r.cursor.path()
                ),
            ),
        }
    }

    fn json_rational(
        &self,
        r: &Reader,
        text: &str,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        crate::rational::Rational::parse(text)
            .map(|q| Some(Value::Rational(Box::new(q))))
            .map_err(|m| self.json_parse_error(r, m, span))
    }

    /// JsonValueReader.sourceLocationString.
    fn json_location_string(
        &self,
        r: &Reader,
        text: &str,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let parsed = if text.starts_with('|') && (text.ends_with('|') || text.ends_with(')')) {
            let no_constructor = |_: &str, _: &str| None;
            crate::text_value::read(
                text,
                &Type::Loc,
                &Value::Map(vec![].into()),
                self.interrupt,
                &no_constructor,
            )
            .map_err(|_| format!("Could not parse location {text}"))
        } else if text.contains("://") {
            SourceLocationValue::parse(text)
                .map(|l| Value::Location(l.into()))
                .map_err(|e| e.message)
        } else {
            // URIUtil.createFileLocation.
            let path = if text.starts_with('/') {
                text.to_string()
            } else {
                format!("/{text}")
            };
            SourceLocationValue::parse(&format!("file://{path}"))
                .map(|l| Value::Location(l.into()))
                .map_err(|e| e.message)
        };
        parsed.map_err(|message| self.json_parse_error(r, &message, span))
    }

    /// JsonValueReader.sourceLocationObject.
    fn json_location_object(&self, r: &mut Reader, span: Span) -> Result<Value, ExecutionError> {
        let (mut scheme, mut authority, mut path) = (None, None, None);
        let (mut fragment, mut query) = (String::new(), String::new());
        let (mut offset, mut length) = (-1, -1);
        let (mut begin, mut end) = (None, None);
        json!(self, r, span, r.cursor.begin_object());
        while json!(self, r, span, r.cursor.has_next()) {
            let name = json!(self, r, span, r.cursor.next_name());
            match name.as_str() {
                "scheme" => scheme = Some(json!(self, r, span, r.cursor.next_string())),
                "authority" => authority = Some(json!(self, r, span, r.cursor.next_string())),
                "path" => path = Some(json!(self, r, span, r.cursor.next_string())),
                "fragment" => fragment = json!(self, r, span, r.cursor.next_string()),
                "query" => query = json!(self, r, span, r.cursor.next_string()),
                "offset" => offset = json!(self, r, span, r.cursor.next_int()),
                "length" => length = json!(self, r, span, r.cursor.next_int()),
                "start" | "begin" | "end" => {
                    json!(self, r, span, r.cursor.begin_array());
                    let line = json!(self, r, span, r.cursor.next_int());
                    let column = json!(self, r, span, r.cursor.next_int());
                    json!(self, r, span, r.cursor.end_array());
                    if name == "end" {
                        end = Some((line, column));
                    } else {
                        begin = Some((line, column));
                    }
                }
                _ => {
                    return Err(self.json_parse_error(
                        r,
                        &format!("unexpected property name {name} :{}", r.cursor.path()),
                        span,
                    ))
                }
            }
        }
        json!(self, r, span, r.cursor.end_object());
        // The components are not encoded, as for vf.sourceLocation(scheme, authority, path, ...).
        let (base, path) = match (scheme, path) {
            (Some(scheme), path) => (format!("{scheme}:///"), path),
            // URIUtil.createFileLocation.
            (None, Some(path)) => {
                let path = if path.starts_with('/') {
                    path
                } else {
                    format!("/{path}")
                };
                ("file:///".to_string(), Some(path))
            }
            (None, None) => {
                return Err(self.json_parse_error(
                    r,
                    &format!(
                        "Could not parse complete source location: {}",
                        r.cursor.path()
                    ),
                    span,
                ))
            }
        };
        let mut root = SourceLocationValue::parse(&base)
            .map_err(|e| self.json_parse_error(r, &e.message, span))?;
        for (field, text) in [
            ("authority", authority.unwrap_or_default()),
            ("path", path.unwrap_or_default()),
            ("query", query),
            ("fragment", fragment),
        ] {
            if !text.is_empty() {
                root = root
                    .update(field, &Value::String(text))
                    .map_err(|e| self.json_parse_error(r, &e.message, span))?;
            }
        }
        let int = |n: i32| Value::Integer(n.into());
        let pair = |(a, b): (i32, i32)| Value::Tuple(vec![int(a), int(b)].into());
        let args = match (begin, end) {
            _ if offset == -1 || length == -1 => vec![],
            (Some(b), Some(e)) => vec![int(offset), int(length), pair(b), pair(e)],
            _ => vec![int(offset), int(length)],
        };
        let location = if args.is_empty() {
            root
        } else {
            root.call(&args)
                .map_err(|e| self.json_parse_error(r, &e.message, span))?
        };
        Ok(Value::Location(location.into()))
    }

    /// JsonValueReader.visitNode.
    fn json_read_node(
        &mut self,
        r: &mut Reader,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        if self.json_is_null(r, span)? {
            return self.json_null(r, &Type::Node, span);
        }
        let start = r.cursor.token_start();
        json!(self, r, span, r.cursor.begin_object());
        let mut keywords = BTreeMap::new();
        let mut args = BTreeMap::new();
        let mut name = "object".to_string();
        while json!(self, r, span, r.cursor.has_next()) {
            let key = json!(self, r, span, r.cursor.next_name());
            if key == "_name" {
                if let Some(Value::String(n)) = self.json_read(r, &Type::Str, span)? {
                    name = n;
                }
                continue;
            }
            let value = if self.json_is_null(r, span)? {
                self.json_null(r, &Type::Value, span)?
            } else {
                self.json_read(r, &Type::Value, span)?
            };
            if let Some(value) = value {
                if key.starts_with("__arg") {
                    args.insert(key, value);
                } else {
                    keywords.insert(key, value);
                }
            }
        }
        let end = r.cursor.token_start();
        json!(self, r, span, r.cursor.end_object());
        if r.options.track_origins {
            let key = if keywords.contains_key("src") {
                "rascal-src"
            } else {
                "src"
            };
            keywords.insert(key.into(), self.json_origin(r, start, end));
        }
        Ok(Some(Value::Node {
            name,
            children: args.into_values().collect::<Vec<_>>().into(),
            keywords: keywords.into(),
        }))
    }

    /// JsonValueReader.visitAbstractData.
    fn json_read_data(
        &mut self,
        r: &mut Reader,
        ty: &Type,
        datatype: &str,
        span: Span,
    ) -> Result<Option<Value>, ExecutionError> {
        if datatype == "Maybe" {
            if json!(self, r, span, r.cursor.peek()) == Token::Null {
                json!(self, r, span, r.cursor.next_null());
                return self.json_constructor("Maybe", "nothing", vec![], Default::default(), span);
            }
            let inner = match ty {
                Type::Applied(_, params) if params.len() == 1 => params[0].clone(),
                _ => Type::Value,
            };
            let Some(value) = self.json_read(r, &inner, span)? else {
                return Err(self.json_parse_error(
                    r,
                    "Unexpected internal NullPointerException",
                    span,
                ));
            };
            return self.json_constructor("Maybe", "just", vec![value], Default::default(), span);
        }
        match json!(self, r, span, r.cursor.peek()) {
            // visitNullAsAbstractData does not consume the null token.
            Token::Null => self.json_null(r, ty, span),
            Token::String => self.json_read_enum(r, ty, datatype, span).map(Some),
            Token::BeginObject => self.json_read_object(r, datatype, span).map(Some),
            token => Err(self.json_parse_error(
                r,
                &format!("Expected ADT:{}, but found {}", ty.name(), token.name()),
                span,
            )),
        }
    }

    /// JsonValueReader.visitStringAsAbstractData: the parser, then a nullary constructor.
    fn json_read_enum(
        &mut self,
        r: &mut Reader,
        ty: &Type,
        datatype: &str,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let text = json!(self, r, span, r.cursor.next_string());
        if let Some(parser) = r.options.parser.clone() {
            let reified = self
                .reify_with_grammar(ty)
                .map_err(|m| self.error(span, "UnsupportedOperation", m))?;
            let args = vec![
                TypedValue {
                    value: reified,
                    ty: Type::Applied("type".into(), vec![ty.clone()].into()),
                },
                TypedValue::plain(Value::String(text.clone())),
            ];
            match self.call(parser, args, span) {
                Ok(result) => return Ok(result.value),
                Err(ExecutionError::Thrown(thrown)) if matches!(&thrown.value, Value::Data { constructor, .. } if constructor == "ParseError") => {
                    return Err(ExecutionError::Thrown(thrown))
                }
                Err(error) if Self::runtime_failure(&error) => (),
                Err(error) => return Err(error),
            }
        }
        let nullary = self.session.datatypes.get(datatype).and_then(|schema| {
            schema
                .variants(&text)
                .any(|fields| fields.positional.is_empty())
                .then_some(())
        });
        if nullary.is_some() {
            if let Some(value) =
                self.json_constructor(datatype, &text, vec![], Default::default(), span)?
            {
                return Ok(value);
            }
        }
        // The pinned interpreter always has a parser: the default one throws "".
        Err(self.json_parse_error(
            r,
            &format!("parser failed to recognize \"{text}\" and no nullary constructor found for {}either", ty.name()),
            span,
        ))
    }

    /// JsonValueReader.visitObjectAsAbstractData. Of several candidate constructors, the
    /// first declared one is used (D53); the JVM uses an arbitrary one.
    fn json_read_object(
        &mut self,
        r: &mut Reader,
        datatype: &str,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let start = r.cursor.token_start();
        json!(self, r, span, r.cursor.begin_object());
        let (explicit_constructor, explicit_type) = (r.options.constructors, r.options.datatypes);
        let candidates: Vec<(String, String, crate::fields::ConstructorFields)> =
            if explicit_constructor || explicit_type {
                let mut constructor_name = None;
                let mut type_name = None;
                let label = json!(self, r, span, r.cursor.next_name());
                if explicit_constructor && label == "_constructor" {
                    constructor_name = Some(json!(self, r, span, r.cursor.next_string()));
                } else if explicit_type && label == "_type" {
                    type_name = Some(json!(self, r, span, r.cursor.next_string()));
                }
                if explicit_type && type_name.is_none() {
                    let label = json!(self, r, span, r.cursor.next_name());
                    if label == "_type" {
                        type_name = Some(json!(self, r, span, r.cursor.next_string()));
                    }
                } else if explicit_type && constructor_name.is_none() {
                    let label = json!(self, r, span, r.cursor.next_name());
                    if label == "_constructor" {
                        constructor_name = Some(json!(self, r, span, r.cursor.next_string()));
                    }
                }
                if explicit_type && type_name.is_none() {
                    return Err(self.json_parse_error(
                        r,
                        &format!("Missing a _type field: {}", r.cursor.path()),
                        span,
                    ));
                }
                if explicit_constructor && constructor_name.is_none() {
                    return Err(self.json_parse_error(
                        r,
                        &format!("Missing a _constructor field: {}", r.cursor.path()),
                        span,
                    ));
                }
                let constructor_name = constructor_name.unwrap_or_default();
                let datatypes = &self.session.datatypes;
                let names: Vec<&String> = match &type_name {
                    Some(name) => datatypes
                        .get_key_value(name)
                        .map(|(k, _)| k)
                        .into_iter()
                        .collect(),
                    None => datatypes
                        .get_key_value(datatype)
                        .map(|(k, _)| k)
                        .into_iter()
                        .chain(datatypes.keys().filter(|name| name.as_str() != datatype))
                        .collect(),
                };
                names
                    .into_iter()
                    .flat_map(|name| {
                        datatypes[name]
                            .variants(&constructor_name)
                            .map(|fields| (name.clone(), constructor_name.clone(), fields.clone()))
                    })
                    .take(1)
                    .collect()
            } else {
                self.session
                    .datatypes
                    .get(datatype)
                    .map(|schema| {
                        schema
                            .alternatives()
                            .into_iter()
                            .map(|(name, fields)| {
                                (datatype.to_string(), name.to_string(), fields.clone())
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
        let Some((owner, constructor, fields)) = candidates.into_iter().next() else {
            return Err(self.json_parse_error(
                r,
                &format!("No fitting constructor found for {}", r.cursor.path()),
                span,
            ));
        };
        let mut args: Vec<Option<Value>> = vec![None; fields.positional.len()];
        let mut keywords = BTreeMap::new();
        while json!(self, r, span, r.cursor.has_next()) {
            let label = json!(self, r, span, r.cursor.next_name());
            if let Some(index) = fields
                .positional
                .iter()
                .position(|(_, name)| *name == label)
            {
                match self.json_read(r, &fields.positional[index].0, span)? {
                    Some(value) => args[index] = Some(value),
                    None => {
                        return Err(self.json_parse_error(
                            r,
                            &format!("Could not parse argument {label}:{}", r.cursor.path()),
                            span,
                        ))
                    }
                }
            } else if let Some(keyword) = fields.keywords.iter().find(|k| k.name == label) {
                if !self.json_is_null(r, span)? {
                    if let Some(value) = self.json_read(r, &keyword.ty, span)? {
                        keywords.insert(label, value);
                    }
                } else if let Some(value) =
                    self.json_null(r, &Type::Named(owner.clone().into()), span)?
                {
                    keywords.insert(label, value);
                }
            } else if !explicit_constructor && label == "_constructor"
                || !explicit_type && label == "_type"
            {
                json!(self, r, span, r.cursor.next_string());
            } else {
                return Err(self.json_parse_error(
                    r,
                    &format!("Unknown field {label}:{}", r.cursor.path()),
                    span,
                ));
            }
        }
        let end = r.cursor.token_start();
        json!(self, r, span, r.cursor.end_object());
        let mut values = Vec::with_capacity(args.len());
        for (index, arg) in args.into_iter().enumerate() {
            match arg {
                Some(value) => values.push(value),
                None => {
                    // The vallang constructor type text, for example `P = p(int x)`.
                    let parameters: Vec<String> = fields
                        .positional
                        .iter()
                        .map(|(ty, name)| format!("{} {name}", ty.name()))
                        .collect();
                    let message = format!(
                        "Missing argument {} to {owner} = {constructor}({}):{}",
                        fields.positional[index].1,
                        parameters.join(", "),
                        r.cursor.path()
                    );
                    return Err(self.json_parse_error(r, &message, span));
                }
            }
        }
        let origin = r.options.track_origins.then(|| {
            let key = if keywords.contains_key("src") {
                "rascal-src"
            } else {
                "src"
            };
            (key, self.json_origin(r, start, end))
        });
        let Some(mut value) =
            self.json_constructor(&owner, &constructor, values, keywords.into(), span)?
        else {
            return Err(self.json_parse_error(
                r,
                &format!("No fitting constructor found for {}", r.cursor.path()),
                span,
            ));
        };
        if let (Some((key, origin)), Value::Data { keywords, .. }) = (origin, &mut value) {
            keywords.insert(key.into(), origin);
        }
        Ok(value)
    }
}
