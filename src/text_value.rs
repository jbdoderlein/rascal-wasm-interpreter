//! Read and write Vallang text values.
//! Reference: Prelude.readTextValueString and vallang StandardTextReader.
use crate::shared::Shared;
use crate::value::Constructor;
use crate::{command::Type, value::Value};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug)]
pub(crate) enum ReadError {
    Syntax(usize),
    Type(String),
    Unsupported(&'static str),
    Interrupted,
    Limit,
}
type Result<T> = std::result::Result<T, ReadError>;

pub(crate) fn write(value: &Value, indent: bool, interrupt: &dyn Fn() -> bool) -> Result<String> {
    let mut output = String::new();
    Writer {
        output: &mut output,
        indent,
        tabs: 0,
        interrupt,
    }
    .value(value, 0)?;
    Ok(output)
}

struct Writer<'a> {
    output: &'a mut String,
    indent: bool,
    tabs: usize,
    interrupt: &'a dyn Fn() -> bool,
}

fn indented_value(value: &Value) -> bool {
    match value {
        Value::Data { datatype, .. } => !matches!(datatype.as_str(), "Tree" | "type"),
        Value::Node { .. }
        | Value::List(_)
        | Value::Set(_)
        | Value::Map(_)
        | Value::Tuple(_)
        | Value::Location(_) => true,
        _ => false,
    }
}

impl Writer<'_> {
    fn check(&self) -> Result<()> {
        if (self.interrupt)() {
            Err(ReadError::Interrupted)
        } else if self.output.len() > crate::resources::MAX_RESOURCE_BYTES {
            Err(ReadError::Limit)
        } else {
            Ok(())
        }
    }

    fn quoted(&mut self, text: &str) -> Result<()> {
        self.output.push('"');
        for (index, c) in text.chars().enumerate() {
            if index % 256 == 0 {
                self.check()?;
            }
            crate::value::quote_character(self.output, c);
        }
        self.output.push('"');
        self.check()
    }

    fn line_break(&mut self, indent: bool) {
        if indent {
            self.output.push('\n');
            self.output.extend(std::iter::repeat_n(' ', self.tabs * 2));
        }
    }

    fn value(&mut self, value: &Value, depth: usize) -> Result<()> {
        self.check()?;
        if depth > 64 {
            return Err(ReadError::Limit);
        }
        match value {
            Value::String(text) => self.quoted(text)?,
            Value::Node {
                name,
                children,
                keywords,
            } => {
                self.quoted(name)?;
                self.node(children, keywords, depth, true)?;
            }
            Value::Data {
                constructor,
                fields,
                keywords,
                ..
            } => {
                if constructor.contains('-') || constructor == "loc" {
                    self.output.push('\\');
                }
                self.output.push_str(constructor);
                self.node(fields, keywords, depth, false)?;
            }
            Value::List(items) | Value::Set(items) => {
                let (open, close, indent) = match value {
                    Value::List(_) => (
                        '[',
                        ']',
                        self.indent && items.len() > 1 && items.iter().any(indented_value),
                    ),
                    _ => (
                        '{',
                        '}',
                        self.indent && items.len() > 1 && indented_value(&items[0]),
                    ),
                };
                self.output.push(open);
                self.tabs += 1;
                self.line_break(indent);
                self.items(items, depth, indent)?;
                self.tabs -= 1;
                self.line_break(indent);
                self.output.push(close);
            }
            Value::Tuple(items) => {
                self.output.push('<');
                self.items(items, depth, false)?;
                self.output.push('>');
            }
            Value::Map(entries) => {
                let indent = self.indent
                    && entries.len() > 1
                    && entries
                        .iter()
                        .any(|(key, value)| indented_value(key) || indented_value(value));
                self.output.push('(');
                self.tabs += 1;
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        self.output.push(',');
                    }
                    self.line_break(indent);
                    self.value(key, depth + 1)?;
                    self.output.push(':');
                    self.value(value, depth + 1)?;
                }
                self.tabs -= 1;
                self.line_break(indent);
                self.output.push(')');
            }
            Value::Boolean(_)
            | Value::Integer(_)
            | Value::Real(_)
            | Value::Rational(_)
            | Value::Location(_)
            | Value::DateTime(_) => self.output.push_str(&value.display()),
            _ => {
                return Err(ReadError::Unsupported(
                    "The value has no supported text encoding.",
                ))
            }
        }
        self.check()
    }

    fn items(&mut self, items: &[Value], depth: usize, indent: bool) -> Result<()> {
        for (index, value) in items.iter().enumerate() {
            if index > 0 {
                self.output.push(',');
                self.line_break(indent);
            }
            self.value(value, depth + 1)?;
        }
        Ok(())
    }

    fn node(
        &mut self,
        children: &[Value],
        keywords: &crate::VecMap<Value>,
        depth: usize,
        quoted_name: bool,
    ) -> Result<()> {
        let indent = self.indent
            && children.len() + keywords.len() > 1
            && children.iter().chain(keywords.values()).any(indented_value);
        self.output.push('(');
        self.tabs += 1;
        self.line_break(indent);
        self.items(children, depth, indent)?;
        for (index, (name, value)) in keywords.iter().enumerate() {
            if !children.is_empty() || index > 0 {
                self.output.push(',');
                self.line_break(indent && (!quoted_name || index > 0));
            }
            // Vallang adds a line break for every keyword field of a plain node.
            self.line_break(quoted_name && self.indent);
            self.output.push_str(name);
            self.output.push('=');
            self.value(value, depth + 1)?;
        }
        self.output.push(')');
        self.tabs -= 1;
        Ok(())
    }
}

#[derive(Clone)]
struct Schema {
    datatype: String,
    parameters: Vec<Type>,
    name: String,
    fields: Vec<Type>,
    keywords: crate::VecMap<Type>,
}

pub(crate) fn read(
    text: &str,
    expected: &Type,
    definitions: &Value,
    interrupt: &dyn Fn() -> bool,
    constructor: &dyn Fn(&str, &str) -> Option<Arc<Constructor>>,
) -> Result<Value> {
    let mut characters = Vec::new();
    for (index, character) in text.chars().enumerate() {
        if index % 256 == 0 && interrupt() {
            return Err(ReadError::Interrupted);
        }
        if index >= 1_000_000 {
            return Err(ReadError::Limit);
        }
        characters.push(character);
    }
    let mut reader = Reader {
        text: characters,
        position: 0,
        schemas: vec![],
        interrupt,
        nodes: 0,
        constructor,
    };
    reader.schemas(definitions)?;
    let value = reader.value(expected, 0)?;
    reader.space();
    if reader.position != reader.text.len() {
        return Err(reader.syntax());
    }
    Ok(value)
}

struct Reader<'a> {
    text: Vec<char>,
    position: usize,
    schemas: Vec<Schema>,
    interrupt: &'a dyn Fn() -> bool,
    nodes: usize,
    constructor: &'a dyn Fn(&str, &str) -> Option<Arc<Constructor>>,
}
impl Reader<'_> {
    fn check(&mut self, depth: usize) -> Result<()> {
        if (self.interrupt)() {
            return Err(ReadError::Interrupted);
        }
        self.nodes += 1;
        if depth > 64 || self.nodes > 1_000_000 {
            return Err(ReadError::Limit);
        }
        Ok(())
    }
    fn syntax(&self) -> ReadError {
        ReadError::Syntax(
            self.text[..self.position.min(self.text.len())]
                .iter()
                .map(|c| c.len_utf16())
                .sum::<usize>()
                + 1,
        )
    }
    fn space(&mut self) {
        while self
            .text
            .get(self.position)
            .is_some_and(|c| c.is_whitespace())
        {
            self.position += 1;
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.space();
        self.text.get(self.position).copied()
    }
    fn take(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.position += 1;
        Some(c)
    }
    fn expect(&mut self, c: char) -> Result<()> {
        if self.peek() == Some(c) {
            self.take();
            Ok(())
        } else {
            Err(self.syntax())
        }
    }
    fn mismatch(expected: &Type, actual: &Type) -> ReadError {
        ReadError::Type(format!(
            "Expected {}, but got {}",
            expected.name(),
            actual.name()
        ))
    }
    fn typed(&self, value: Value, expected: &Type) -> Result<Value> {
        if value.ty().is_subtype_of(expected) {
            Ok(value)
        } else {
            Err(Self::mismatch(expected, &value.ty()))
        }
    }
    fn schemas(&mut self, definitions: &Value) -> Result<()> {
        let Value::Map(definitions) = definitions else {
            return Err(ReadError::Unsupported(
                "The reified definitions must be a map.",
            ));
        };
        for (symbol, production) in definitions {
            self.check(0)?;
            let ty = crate::reification::symbol_type(symbol).map_err(ReadError::Unsupported)?;
            let (datatype, parameters) = match ty {
                Type::Named(n) => (n, vec![]),
                Type::Applied(n, p) => (n, p.into_owned()),
                _ => continue,
            };
            let Some(fields) = data(production, "Production", "choice") else {
                return Err(ReadError::Unsupported(
                    "ADT definitions must use choice productions.",
                ));
            };
            let [_, Value::Set(alternatives)] = fields else {
                return Err(ReadError::Unsupported(
                    "The ADT alternatives are not a set.",
                ));
            };
            for alternative in alternatives {
                self.check(0)?;
                let Some(fields) = data(alternative, "Production", "cons") else {
                    return Err(ReadError::Unsupported(
                        "This ADT production is not supported.",
                    ));
                };
                let [label, Value::List(positional), Value::List(keywords), _] = fields else {
                    return Err(ReadError::Unsupported(
                        "This constructor production is not supported.",
                    ));
                };
                let Some([Value::String(name), _]) = data(label, "Symbol", "label") else {
                    return Err(ReadError::Unsupported(
                        "A constructor production must have a label.",
                    ));
                };
                let fields = positional
                    .iter()
                    .map(field_type)
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(ReadError::Unsupported)?;
                let mut kw = crate::VecMap::new();
                for keyword in keywords {
                    let Some([Value::String(name), ty]) = data(keyword, "Symbol", "label") else {
                        return Err(ReadError::Unsupported("A keyword type must have a label."));
                    };
                    kw.insert(
                        name.clone(),
                        crate::reification::symbol_type(ty).map_err(ReadError::Unsupported)?,
                    );
                }
                self.schemas.push(Schema {
                    datatype: datatype.into(),
                    parameters: parameters.clone(),
                    name: name.clone(),
                    fields,
                    keywords: kw,
                });
            }
        }
        Ok(())
    }
    fn value(&mut self, expected: &Type, depth: usize) -> Result<Value> {
        self.check(depth)?;
        let expected = expected.unlabel();
        if matches!(expected, Type::Syntax(_)) {
            return Err(ReadError::Unsupported(
                "Reading serialized concrete syntax trees is not supported.",
            ));
        }
        let value = match self.peek() {
            Some('[') => self.sequence(expected, ']', depth)?,
            Some('{') => self.sequence(expected, '}', depth)?,
            Some('<') => self.sequence(expected, '>', depth)?,
            Some('(') => self.map(expected, depth)?,
            Some('"') => {
                let text = self.string()?;
                if self.peek() == Some('(') {
                    self.node(text, None, depth)?
                } else {
                    Value::String(text)
                }
            }
            Some('|') => self.location(depth)?,
            Some('$') => {
                let start = self.position;
                self.position += 1;
                while self.position < self.text.len() && self.text[self.position] != '$' {
                    self.position += 1;
                    self.check(depth)?;
                }
                if self.position == self.text.len() {
                    return Err(self.syntax());
                }
                self.position += 1;
                let text: String = self.text[start..self.position].iter().collect();
                let date=crate::datetime::DateTimeValue::parse(&text,false).map_err(|error|{
                    if error.kind=="UnsupportedOperation"{ReadError::Unsupported("Datetime text without an explicit numeric offset is not supported.")}else{ReadError::Syntax(start)}
                })?;
                Value::DateTime(Box::new(date))
            }
            Some(c) if c == '-' || c.is_ascii_digit() => self.number()?,
            Some(c) if c == '\\' || c.is_alphabetic() || c == '_' => {
                let escaped = c == '\\';
                let name = self.identifier()?;
                if !escaped
                    && !matches!(expected, Type::Named(_) | Type::Applied(_, _))
                    && (name == "true" || name == "false")
                {
                    Value::Boolean(name == "true")
                } else if self.peek() == Some('(') {
                    self.node(name, Some(expected), depth)?
                } else {
                    return Err(self.syntax());
                }
            }
            _ => return Err(self.syntax()),
        };
        if self.peek() == Some('[') {
            return Err(ReadError::Unsupported(
                "Text value annotations are not supported.",
            ));
        }
        self.typed(value, expected)
    }
    fn sequence(&mut self, expected: &Type, end: char, depth: usize) -> Result<Value> {
        self.take();
        let mut values = crate::entries::Elements::default();
        while self.peek() != Some(end) {
            let element = match expected {
                Type::List(t) if end == ']' => t.unlabel(),
                Type::Set(t) if end == '}' => t.unlabel(),
                Type::Tuple(fields) if end == '>' => {
                    fields.get(values.len()).unwrap_or(&Type::Value).unlabel()
                }
                _ => &Type::Value,
            };
            let value = self.value(element, depth + 1)?;
            if end != '}' || !values.holds(&value).map_err(ReadError::Unsupported)? {
                values.push_new(value);
            }
            if self.peek() != Some(',') {
                break;
            }
            self.take();
        }
        self.expect(end)?;
        Ok(match end {
            ']' => Value::List(values.into()),
            '}' => Value::Set(values.into()),
            _ => Value::Tuple(values.into()),
        })
    }
    fn map(&mut self, expected: &Type, depth: usize) -> Result<Value> {
        self.take();
        let mut values = crate::entries::Entries::default();
        let (key, val) = match expected {
            Type::Map(k, v) => (k.unlabel(), v.unlabel()),
            _ => (&Type::Value, &Type::Value),
        };
        while self.peek() != Some(')') {
            let k = self.value(key, depth + 1)?;
            self.expect(':')?;
            let v = self.value(val, depth + 1)?;
            if let Some(i) = values.find(&k).map_err(ReadError::Unsupported)? {
                values.replace(i, (k, v));
            } else {
                values.push_new((k, v));
            }
            if self.peek() != Some(',') {
                break;
            }
            self.take();
        }
        self.expect(')')?;
        Ok(Value::Map(values.into()))
    }
    fn identifier(&mut self) -> Result<String> {
        let escaped = self.peek() == Some('\\');
        if escaped {
            self.take();
        }
        let mut text = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' || c == '$' || (escaped && c == '-') {
                self.take();
                text.push(c);
            } else {
                break;
            }
        }
        if text.is_empty() {
            Err(self.syntax())
        } else {
            Ok(text)
        }
    }
    fn node(&mut self, name: String, expected: Option<&Type>, depth: usize) -> Result<Value> {
        // StandardTextReader.readConstructor reads the external type type[T] as the abstract data
        // type `type`, with the constructor type(Symbol symbol, map[Symbol,Production] definitions).
        // The type store has that constructor only when the definitions declare Symbol and
        // Production, as for a model with a type[Tree] field (salix::util::SaveLoad).
        let declared =
            |reader: &Self, datatype: &str| reader.schemas.iter().any(|s| s.datatype == datatype);
        if name == "type"
            && matches!(expected, Some(Type::Applied(n, args)) if n == "type" && args.len() == 1)
            && declared(self, "Symbol")
            && declared(self, "Production")
        {
            let symbol_type = Type::Named("Symbol".into());
            self.expect('(')?;
            let symbol = self.value(&symbol_type, depth + 1)?;
            self.expect(',')?;
            let definitions = self.value(
                &Type::Map(
                    Shared::from(symbol_type),
                    Shared::from(Type::Named("Production".into())),
                ),
                depth + 1,
            )?;
            self.expect(')')?;
            return crate::reification::from_parts(symbol, definitions)
                .map_err(ReadError::Unsupported);
        }
        let mut selected = None;
        let mut bindings = crate::VecMap::new();
        let datatype = match expected {
            Some(Type::Named(n)) | Some(Type::Applied(n, _)) => Some(n),
            _ => None,
        };
        if let Some(datatype) = datatype {
            let candidates: Vec<_> = self
                .schemas
                .iter()
                .filter(|s| &s.datatype == datatype && s.name == name)
                .cloned()
                .collect();
            if candidates.len() > 1 {
                return Err(ReadError::Type(
                    "Text value reading does not support overloaded constructors.".into(),
                ));
            }
            if let Some(schema) = candidates.into_iter().next() {
                if let Some(Type::Applied(_, args)) = expected {
                    for (p, a) in schema.parameters.iter().zip(args) {
                        if let Type::Parameter(n, _) = p.unlabel() {
                            bindings.insert(n.clone(), a.clone());
                        }
                    }
                }
                selected = Some(schema);
            }
        }
        self.expect('(')?;
        let mut fields = vec![];
        let mut keywords = BTreeMap::new();
        let mut index = 0;
        while self.peek() != Some(')') {
            self.check(depth)?;
            let saved = self.position;
            let ty = selected
                .as_ref()
                .and_then(|s| s.fields.get(index))
                .map(|t| crate::generics::substitute(t, &bindings))
                .unwrap_or(Type::Value);
            let keyword = if self
                .peek()
                .is_some_and(|c| c == '"' || c == '\\' || c == '_' || c.is_alphabetic())
            {
                let quoted = self.peek() == Some('"');
                let label = if quoted {
                    self.string()?
                } else {
                    self.identifier()?
                };
                if self.peek() == Some('=') {
                    if quoted {
                        self.typed(Value::String(label.clone()), &ty)?;
                    }
                    self.take();
                    Some(label)
                } else {
                    self.position = saved;
                    None
                }
            } else {
                None
            };
            if let Some(label) = keyword {
                let v = self.value(&Type::Value, depth + 1)?;
                keywords.insert(label, v);
            } else {
                fields.push(self.value(&ty, depth + 1)?);
            }
            index += 1;
            if self.peek() != Some(',') {
                break;
            }
            self.take();
        }
        self.expect(')')?;
        if expected == Some(&Type::Value) {
            selected = self
                .schemas
                .iter()
                .find(|s| {
                    s.name == name
                        && s.fields.len() == fields.len()
                        && s.fields
                            .iter()
                            .zip(&fields)
                            .all(|(t, v)| v.ty().is_subtype_of(t))
                })
                .cloned();
        }
        if let Some(schema) = selected {
            if fields.len() != schema.fields.len() {
                return Err(self.syntax());
            }
            for (key, value) in &keywords {
                if let Some(ty) = schema.keywords.get(key) {
                    let ty = crate::generics::substitute(ty, &bindings);
                    if !value.ty().is_subtype_of(&ty) {
                        return Err(Self::mismatch(&ty, &value.ty()));
                    }
                }
            }
            let mut inferred = crate::VecMap::new();
            for (ty, value) in schema.fields.iter().zip(&fields) {
                crate::generics::match_type(ty, &value.ty(), &mut inferred);
            }
            let arguments: Vec<_> = schema
                .parameters
                .iter()
                .map(|p| crate::generics::substitute(p, &inferred))
                .map(|p| {
                    if let Type::Parameter(_, bound) = p {
                        bound.into_owned()
                    } else {
                        p
                    }
                })
                .collect();
            let visible = (self.constructor)(&schema.datatype, &name);
            let has_visible = visible.is_some();
            let declaration = visible.filter(|c| {
                c.type_parameters == schema.parameters
                    && c.fields.len() == schema.fields.len()
                    && c.fields
                        .iter()
                        .zip(&schema.fields)
                        .all(|((ty, name), field)| match field {
                            Type::Label(inner, label) => inner.as_ref() == ty && label == name,
                            field => field == ty && name.is_empty(),
                        })
                    && c.keywords.len() == schema.keywords.len()
                    && c.keywords
                        .iter()
                        .all(|k| schema.keywords.get(&k.name) == Some(&k.ty))
            });
            if has_visible && declaration.is_none() {
                return Err(ReadError::Unsupported(
                    "The reified constructor schema differs from the visible source declaration.",
                ));
            }
            Ok(Value::Data {
                datatype: schema.datatype.into(),
                constructor: name.into(),
                fields: fields.into(),
                arguments: arguments.into(),
                keywords: keywords.into(),
                declaration,
            })
        } else {
            Ok(Value::Node {
                name,
                children: fields.into(),
                keywords: keywords.into(),
            })
        }
    }
    fn number(&mut self) -> Result<Value> {
        let mut text = String::new();
        while let Some(c) = self.peek() {
            self.check(0)?;
            if text.len() > 8192 {
                return Err(ReadError::Limit);
            }
            if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E' | 'r') {
                self.take();
                text.push(c);
            } else {
                break;
            }
        }
        if text.contains('r') {
            return crate::rational::Rational::parse(&text)
                .map(|n| Value::Rational(Box::new(n)))
                .map_err(|_| self.syntax());
        }
        if text.contains(['.', 'e', 'E']) {
            Ok(Value::Real(Box::new(
                crate::decimal::Decimal::parse(&text).map_err(|_| self.syntax())?,
            )))
        } else {
            Ok(Value::Integer(text.parse().map_err(|_| self.syntax())?))
        }
    }
    fn string(&mut self) -> Result<String> {
        self.expect('"')?;
        let mut text = String::new();
        loop {
            self.check(0)?;
            let c = *self.text.get(self.position).ok_or_else(|| self.syntax())?;
            self.position += 1;
            if c == '"' {
                return Ok(text);
            }
            if c != '\\' {
                text.push(c);
                continue;
            }
            let c = *self.text.get(self.position).ok_or_else(|| self.syntax())?;
            self.position += 1;
            text.push(match c {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'a' | 'u' | 'U' => {
                    let count = match c {
                        'a' => 2,
                        'u' => 4,
                        _ => 6,
                    };
                    let mut code = self.hex(count)?;
                    if c == 'u' && (0xd800..=0xdbff).contains(&code) {
                        if self.text.get(self.position..self.position + 2) != Some(&['\\', 'u'][..])
                        {
                            return Err(ReadError::Unsupported(
                                "Unpaired Unicode surrogates are not supported.",
                            ));
                        }
                        self.position += 2;
                        let low = self.hex(4)?;
                        if !(0xdc00..=0xdfff).contains(&low) {
                            return Err(ReadError::Unsupported(
                                "Unpaired Unicode surrogates are not supported.",
                            ));
                        }
                        code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                    }
                    char::from_u32(code).ok_or(ReadError::Unsupported(
                        "Unpaired Unicode surrogates are not supported.",
                    ))?
                }
                c => c,
            });
        }
    }
    fn hex(&mut self, count: usize) -> Result<u32> {
        let mut code = 0;
        for _ in 0..count {
            let digit = self
                .text
                .get(self.position)
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| ReadError::Type("Invalid hexadecimal string escape.".into()))?;
            self.position += 1;
            code = code * 16 + digit;
        }
        Ok(code)
    }
    fn location(&mut self, depth: usize) -> Result<Value> {
        self.expect('|')?;
        let mut uri = String::new();
        while self.peek() != Some('|') {
            self.check(depth)?;
            uri.push(self.take().ok_or_else(|| self.syntax())?);
        }
        self.expect('|')?;
        let mut location = crate::location::SourceLocationValue::parse(&uri)
            .map_err(|e| ReadError::Type(e.message))?;
        if self.peek() == Some('(') {
            self.take();
            let mut args = vec![];
            while self.peek() != Some(')') {
                args.push(self.value(&Type::Value, depth + 1)?);
                if self.peek() != Some(',') {
                    break;
                }
                self.take();
            }
            self.expect(')')?;
            location = location
                .call(&args)
                .map_err(|e| ReadError::Type(e.message))?;
        }
        Ok(Value::Location(location.into()))
    }
}
fn data<'a>(value: &'a Value, datatype: &str, name: &str) -> Option<&'a [Value]> {
    match value {
        Value::Data {
            datatype: d,
            constructor,
            fields,
            ..
        } if d == datatype && constructor == name => Some(fields),
        _ => None,
    }
}

fn field_type(value: &Value) -> std::result::Result<Type, &'static str> {
    if let Some([Value::String(name), inner]) = data(value, "Symbol", "label") {
        return Ok(Type::Label(
            Shared::from(crate::reification::symbol_type(inner)?),
            name.into(),
        ));
    }
    crate::reification::symbol_type(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn interruption_during_value_reading_returns_no_partial_value() {
        let text = format!("[{}]", vec!["0"; 2000].join(","));
        let polls = Cell::new(0);
        let interrupt = || {
            polls.set(polls.get() + 1);
            polls.get() > 300
        };
        let result = read(
            &text,
            &Type::Value,
            &Value::Map(vec![].into()),
            &interrupt,
            &|_, _| None,
        );
        assert!(matches!(result, Err(ReadError::Interrupted)));
        assert!(read(
            "[1]",
            &Type::Value,
            &Value::Map(vec![].into()),
            &|| false,
            &|_, _| None
        )
        .is_ok());
    }

    #[test]
    fn unsupported_values_and_resource_limits_are_explicit() {
        for text in [
            format!("{}0{}", "[".repeat(66), "]".repeat(66)),
            "1".repeat(9000),
            " ".repeat(1_000_001),
        ] {
            assert!(matches!(
                read(
                    &text,
                    &Type::Value,
                    &Value::Map(vec![].into()),
                    &|| false,
                    &|_, _| None
                ),
                Err(ReadError::Limit)
            ));
        }
        assert!(matches!(
            read(
                r#""\uD800""#,
                &Type::Value,
                &Value::Map(vec![].into()),
                &|| false,
                &|_, _| None
            ),
            Err(ReadError::Unsupported(_))
        ));
    }
}
