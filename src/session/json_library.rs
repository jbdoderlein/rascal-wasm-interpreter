//! String JSON operations. Reference: lang/json/IO.rsc and JsonValueReader/Writer.java.
use super::json_reader::{NullValue, ReadOptions};
use super::*;
use crate::standard_library::require;

const MODULE: &str = "lang::json::IO";
const MAX_DEPTH: usize = 64;

/// JsonValueWriter settings, with the defaults of `asJSON` in lang/json/IO.rsc.
struct WriteOptions {
    indent: usize,
    drop_origins: bool,
    constructors: bool,
    datatypes: bool,
    dates_as_int: bool,
    date_format: String,
    rationals_as_string: bool,
    unpacked_locations: bool,
    file_locations_as_path: bool,
    formatter: Option<TypedValue>,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            indent: 0,
            drop_origins: true,
            constructors: false,
            datatypes: false,
            dates_as_int: false,
            date_format: "yyyy-MM-dd'T'HH:mm:ssZ".into(),
            rationals_as_string: false,
            unpacked_locations: false,
            file_locations_as_path: true,
            formatter: None,
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn json_library_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, name) =
            crate::scopes::split_qualified(name).map_or((None, name), |(q, n)| (Some(q), n));
        if !self.session.imports.contains(MODULE)
            || qualification.is_some_and(|q| q != MODULE)
            || !matches!(name, "parseJSON" | "asJSON" | "writeJSON" | "readJSON")
        {
            return None;
        }
        let span = self.trim_span(span);
        Some((|| {
            require!(self, "lang::json::IO", name, span);
            if matches!(name, "asJSON" | "writeJSON") {
                let (target, value) = match (name, args) {
                    ("asJSON", [value]) => (None, value),
                    (
                        "writeJSON",
                        [TypedValue {
                            value: Value::Location(target),
                            ..
                        }, value],
                    ) => (Some(target), value),
                    _ => {
                        return Err(self.error(
                            span,
                            "CallFailed",
                            format!("The arguments do not match the signature of {name}."),
                        ))
                    }
                };
                let options = self.json_write_options(keywords, span)?;
                let mut out = String::new();
                self.write_json(&value.value, &options, &mut out, 0, span)?;
                return match target {
                    None => Ok(TypedValue::plain(Value::String(out))),
                    // IO.writeJSON writes UTF-8 without a byte order mark.
                    Some(target) => {
                        self.store_file(target, out.into_bytes(), span)?;
                        Ok(TypedValue::plain(Value::Void))
                    }
                };
            }
            if args.len() != 2 {
                return Err(self.error(
                    span,
                    "CallFailed",
                    format!("{name} requires a reified type and a source."),
                ));
            }
            let Value::Data {
                datatype,
                constructor,
                arguments,
                ..
            } = &args[0].value
            else {
                return Err(self.error(
                    span,
                    "CallFailed",
                    format!("{name} requires a reified type."),
                ));
            };
            if datatype != "type" || constructor != "type" || arguments.len() != 1 {
                return Err(self.error(
                    span,
                    "CallFailed",
                    format!("{name} requires a reified type."),
                ));
            }
            let file_text;
            let text = match (name, &args[1].value) {
                ("parseJSON", Value::String(text)) => text,
                // IO.readJSON reads with URIResolverRegistry.getCharacterReader.
                ("readJSON", Value::Location(location)) => {
                    file_text = self.resource_text(location, span, false, None)?;
                    &file_text
                }
                _ => {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        format!("The arguments do not match the signature of {name}."),
                    ))
                }
            };
            let ty = arguments[0].clone();
            let options = self.json_read_options(name, &args[1].value, keywords, span)?;
            self.check(span)?;
            let value = self.json_read_document(text, &ty, &options, span)?;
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
    pub(super) fn json_depth(&self, depth: usize, span: Span) -> Result<(), ExecutionError> {
        self.check(span)?;
        if depth > MAX_DEPTH {
            return Err(self.error(span, "ResourceLimit", "The JSON nesting limit was reached."));
        }
        Ok(())
    }
    pub(super) fn json_put(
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

    pub(super) fn content_json(
        &mut self,
        value: &Value,
        span: Span,
    ) -> Result<String, ExecutionError> {
        let mut out = String::new();
        self.write_json(value, &WriteOptions::default(), &mut out, 0, span)?;
        Ok(out)
    }

    fn json_read_options(
        &self,
        name: &str,
        source: &Value,
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<ReadOptions, ExecutionError> {
        let root = match (name, source) {
            ("readJSON", Value::Location(location)) => location.as_ref().clone(),
            _ => crate::location::SourceLocationValue::parse("unknown:///").unwrap(),
        };
        let mut options = ReadOptions {
            date_format: "yyyy-MM-dd'T'HH:mm:ssZ".into(),
            track_origins: false,
            constructors: false,
            datatypes: false,
            parser: None,
            nulls: ReadOptions::default_nulls(),
            root,
        };
        for (key, value) in keywords {
            match key.as_str() {
                // The pinned interpreter reads leniently in both cases.
                "lenient" => {
                    self.json_bool(value, span)?;
                }
                "trackOrigins" => options.track_origins = self.json_bool(value, span)?,
                "explicitConstructorNames" => options.constructors = self.json_bool(value, span)?,
                "explicitDataTypes" => options.datatypes = self.json_bool(value, span)?,
                "dateTimeFormat" => {
                    let Value::String(format) = &value.value else {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The JSON date format must have type str.",
                        ));
                    };
                    options.date_format = format.clone();
                }
                "parser" => options.parser = Some(value.clone()),
                "nulls" => {
                    let Value::Map(pairs) = &value.value else {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The JSON nulls must be a map.",
                        ));
                    };
                    options.nulls = pairs
                        .iter()
                        .map(|(key, value)| match key {
                            Value::Data { arguments, .. } if arguments.len() == 1 => {
                                Ok((arguments[0].clone(), NullValue::Value(value.clone())))
                            }
                            _ => Err(self.error(
                                span,
                                "UnexpectedType",
                                "The JSON nulls keys must be reified types.",
                            )),
                        })
                        .collect::<Result<_, _>>()?;
                }
                _ => {}
            }
        }
        // JsonValueReader.setExplicitDataTypes also sets explicitConstructorNames.
        options.constructors |= options.datatypes;
        Ok(options)
    }

    fn json_write_options(
        &self,
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<WriteOptions, ExecutionError> {
        let mut options = WriteOptions::default();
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
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "JSON indentation outside the signed 32-bit range is not supported.",
                        ));
                    };
                    options.indent = if n > 0 { (n % 9) as usize } else { 0 };
                }
                "explicitConstructorNames" => options.constructors = self.json_bool(value, span)?,
                "explicitDataTypes" => options.datatypes = self.json_bool(value, span)?,
                "dropOrigins" => options.drop_origins = self.json_bool(value, span)?,
                "dateTimeAsInt" => options.dates_as_int = self.json_bool(value, span)?,
                "rationalsAsString" => options.rationals_as_string = self.json_bool(value, span)?,
                "unpackedLocations" => options.unpacked_locations = self.json_bool(value, span)?,
                "fileLocationsAsPathOnly" => {
                    options.file_locations_as_path = self.json_bool(value, span)?
                }
                "dateTimeFormat" => {
                    let Value::String(format) = &value.value else {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The JSON date format must have type str.",
                        ));
                    };
                    options.date_format = format.clone();
                }
                // JsonValueWriter.setFormatters ignores a formatter for `value`, such as
                // the default `str (value _) { fail; }`.
                "formatter" => {
                    let ignored = matches!(&value.ty, Type::Function(_, parameters)
                        if parameters.first().is_some_and(|p| matches!(p.unlabel(), Type::Value)));
                    if !ignored {
                        options.formatter = Some(value.clone());
                    }
                }
                _ => {} // The pinned function ignores unknown keyword arguments.
            }
        }
        Ok(options)
    }

    fn write_json(
        &mut self,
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
            Value::Map(xs)
                if !options.unpacked_locations
                    && xs.iter().all(|(k, _)| matches!(k, Value::Location(_))) =>
            {
                // JsonValueWriter.visitMap writes a `file` key as its path in all cases.
                let fields = xs
                    .iter()
                    .map(|(k, v)| {
                        let Value::Location(k) = k else {
                            unreachable!()
                        };
                        (json_location(k, true), v)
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
                if let Some(formatter) = &options.formatter {
                    let argument = TypedValue::plain(value.clone());
                    match self.call(formatter.clone(), vec![argument], span) {
                        Ok(TypedValue {
                            value: Value::String(text),
                            ..
                        }) => {
                            out.push_str(&json_string(&text));
                            return Ok(());
                        }
                        Ok(_) => (),
                        // JsonValueWriter ignores a Rascal exception of the formatter.
                        Err(error) if Self::runtime_failure(&error) => (),
                        Err(error) => return Err(error),
                    }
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
                            .get(datatype.as_str())
                            .and_then(|d| d.constructors.get(constructor.as_str()))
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
                let constructor_value = Value::String(constructor.to_string());
                let datatype_value = Value::String(datatype.to_string());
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
            Value::Rational(r) if options.rationals_as_string => {
                out.push_str(&json_string(&r.repr()))
            }
            Value::Rational(r) => {
                let (numerator, denominator) = r.parts();
                out.push('[');
                json_separator(out, 0, depth + 1, options.indent);
                out.push_str(&numerator.to_string());
                json_separator(out, 1, depth + 1, options.indent);
                out.push_str(&denominator.to_string());
                json_close(out, false, depth, options.indent, ']');
            }
            Value::Location(location) if options.unpacked_locations => {
                let text = |name: &str| match location.read(name) {
                    Ok((value, _)) => value,
                    Err(_) => Value::String(String::new()),
                };
                let mut fields = vec![
                    ("scheme".to_string(), text("scheme")),
                    ("authority".into(), text("authority")),
                    ("path".into(), text("path")),
                ];
                for name in ["fragment", "query"] {
                    if !matches!(text(name), Value::String(ref part) if part.is_empty()) {
                        fields.push((name.into(), text(name)));
                    }
                }
                if location.defined("offset").unwrap_or(false) {
                    fields.push(("offset".into(), text("offset")));
                    fields.push(("length".into(), text("length")));
                }
                if location.defined("begin").unwrap_or(false) {
                    fields.push(("begin".into(), text("begin")));
                    fields.push(("end".into(), text("end")));
                }
                let fields = fields
                    .iter()
                    .map(|(name, value)| (name.clone(), value))
                    .collect();
                self.write_json_object(fields, options, out, depth, span)?;
            }
            Value::Location(location) => out.push_str(&json_string(&json_location(
                location,
                options.file_locations_as_path,
            ))),
            Value::DateTime(date) if options.dates_as_int => {
                out.push_str(&date.instant().to_string())
            }
            Value::DateTime(date) => {
                use crate::datetime_format::{format, Fields, FormatError};
                let (date_part, time) = date.binary_parts();
                // Prelude.getCalendarForDateTime requires a date and a time.
                if date_part.is_none() || time.is_none() {
                    let message = format!(
                        "Cannot print datetime {} using format string: {}",
                        date.display(),
                        options.date_format
                    );
                    return Err(self.runtime_error(
                        span,
                        "DateTimePrintingError",
                        message.clone(),
                        vec![Value::String(message)],
                    ));
                }
                let text = format(
                    &options.date_format,
                    &Fields {
                        date: date_part,
                        time,
                    },
                )
                .map_err(|error| {
                    let detail = match error {
                        FormatError::Unsupported(what) => format!("{what} is not supported"),
                        FormatError::Missing(part) => {
                            format!("a value without {part} fields is not supported")
                        }
                    };
                    self.error(
                        span,
                        "UnsupportedOperation",
                        format!("JSON datetime formatting: {detail}."),
                    )
                })?;
                out.push_str(&json_string(&text));
            }
            _ => {
                return Err(self.error(
                    span,
                    "IO",
                    "External values are not supported by JSon serialisation yet",
                ))
            }
        }
        Ok(())
    }
    fn write_json_object(
        &mut self,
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
/// A location without an offset is its URI, or its path for a `file` location.
/// A location with an offset is its Rascal text.
fn json_location(location: &crate::location::SourceLocationValue, file_as_path: bool) -> String {
    if location.defined("offset").unwrap_or(false) {
        location.display()
    } else if file_as_path && location.scheme() == "file" {
        location.authority_and_path().1.to_string()
    } else {
        location.uri()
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
