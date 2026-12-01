//! Text operations and scalar conversions from the pinned standard library.
use super::*;
#[path = "case_tables.rs"]
mod case_tables;

pub(super) fn exports(module: &str, name: &str) -> bool {
    match module {
        "String" => [
            "size",
            "isEmpty",
            "reverse",
            "charAt",
            "chars",
            "stringChar",
            "stringChars",
            "isValidCharacter",
            "contains",
            "startsWith",
            "endsWith",
            "findAll",
            "findFirst",
            "findLast",
            "replaceAll",
            "replaceFirst",
            "replaceLast",
            "substring",
            "split",
            "trim",
            "removeWhitespace",
            "toLowerCase",
            "escape",
            "toInt",
            "left",
            "right",
            "center",
            "capitalize",
            "uncapitalize",
        ]
        .contains(&name),
        "Boolean" => ["arbBool", "fromString", "toInt", "toString"].contains(&name),
        "Node" => [
            "arity",
            "getName",
            "getChildren",
            "getKeywordParameters",
            "setKeywordParameters",
            "unset",
            "unsetRec",
            "toString",
        ]
        .contains(&name),
        _ => false,
    }
}
fn java_whitespace(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{1c}'..='\u{20}' | '\u{1680}' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{205f}' | '\u{3000}')
}
fn case(c: char, upper: bool) -> char {
    let table = if upper {
        case_tables::UPPER
    } else {
        case_tables::LOWER
    };
    table
        .binary_search_by_key(&(c as u32), |&(from, _)| from)
        .ok()
        .and_then(|i| char::from_u32(table[i].1))
        .unwrap_or(c)
}
fn plain(value: Value) -> TypedValue {
    TypedValue::plain(value)
}
impl Evaluator<'_> {
    pub(super) fn text_library(
        &mut self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        // Boolean.rsc declares arbBool without parameters. Prelude.arbBool uses a uniform random bit.
        if name == "arbBool"
            && args.is_empty()
            && self.session.imports.contains("Boolean")
            && qualification.is_none_or(|q| q == "Boolean")
        {
            return Some(
                crate::entropy::random_index(2)
                    .map(|bit| plain(Value::Boolean(bit == 1)))
                    .map_err(|message| self.error(span, "UnsupportedOperation", message)),
            );
        }
        let first = args.first()?;
        // Node.rsc declares unsetRec(&T x) for every value, not only for nodes.
        if name == "unsetRec"
            && self.session.imports.contains("Node")
            && qualification.is_none_or(|q| q == "Node")
        {
            return Some(self.unset_recursive(args, span));
        }
        let boolean =self.session.imports.contains("Boolean")
            && exports("Boolean", name)
            && qualification.is_none_or(|q| q == "Boolean")
            && (name == "fromString" || matches!(first.value, Value::Boolean(_)));
        if boolean {
            return Some(self.boolean_library(name, args, span));
        }
        let node = self.session.imports.contains("Node")
            && exports("Node", name)
            && qualification.is_none_or(|q| q == "Node")
            && first.ty.is_subtype_of(&Type::Node);
        if node {
            return Some(self.node_library(name, args, span));
        }
        if self.session.imports.contains("String")
            && exports("String", name)
            && qualification.is_none_or(|q| q == "String")
        {
            // Shared names still permit List, Set, and Map overloads.
            if matches!(name, "size" | "isEmpty" | "reverse" | "split" | "toInt")
                && !matches!(first.ty.unlabel(), Type::Str)
            {
                return None;
            }
            return Some(self.string_library(name, args, span));
        }
        None
    }
    fn boolean_library(
        &self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported Boolean signature.",
            )
        };
        if args.len() != 1 {
            return Err(fail());
        }
        let value = match (name, &args[0].value) {
            ("fromString", Value::String(s)) => Value::Boolean(match s.as_str() {
                "true" => true,
                "false" => false,
                _ => {
                    return Err(self.error(
                        span,
                        "IllegalArgument",
                        "The string must be true or false.",
                    ))
                }
            }),
            ("toInt", Value::Boolean(b)) => Value::Integer(if *b { 1 } else { 0 }.into()),
            ("toString", Value::Boolean(b)) => Value::String(b.to_string()),
            _ => return Err(fail()),
        };
        Ok(plain(value))
    }
    fn node_library(
        &self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if name == "setKeywordParameters" {
            return self.set_node_keywords(args, span);
        }
        if name == "unset" {
            return self.unset_node_keywords(args, span);
        }
        if name == "unsetRec" {
            return self.unset_recursive(args, span);
        }
        if args.len() != 1 {
            return Err(self.error(
                span,
                "CallFailed",
                "This Node signature requires one argument.",
            ));
        }
        let (constructor, fields, keywords) = match &args[0].value {
            Value::Node {
                name,
                children,
                keywords,
            } => (name, children, keywords),
            Value::Data {
                constructor,
                fields,
                keywords,
                ..
            } => (constructor, fields, keywords),
            _ => {
                return Err(self.error(span, "CallFailed", "This Node signature requires a node."))
            }
        };
        Ok(match name {
            "arity" => plain(Value::Integer(fields.len().into())),
            "getName" => plain(Value::String(constructor.clone())),
            "getChildren" => TypedValue {
                value: Value::List(fields.clone()),
                ty: Type::List(Box::new(Type::Value)),
            },
            "getKeywordParameters" => TypedValue {
                value: Value::Map(
                    keywords
                        .iter()
                        .map(|(name, value)| (Value::String(name.clone()), value.clone()))
                        .collect(),
                ),
                ty: Type::Map(Box::new(Type::Str), Box::new(Type::Value)),
            },
            "toString" => plain(Value::String(args[0].value.display())),
            _ => unreachable!(),
        })
    }
    fn set_node_keywords(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "setKeywordParameters requires a node and map[str,value].",
            )
        };
        let [original, map] = args else {
            return Err(fail());
        };
        let Type::Map(keys, _) = map.ty.unlabel() else {
            return Err(fail());
        };
        if !keys.is_subtype_of(&Type::Str) {
            return Err(fail());
        }
        let Value::Map(entries) = &map.value else {
            return Err(fail());
        };
        let mut result = original.clone();
        let (Value::Node { keywords, .. } | Value::Data { keywords, .. }) = &mut result.value
        else {
            return Err(fail());
        };
        let mut replacement = BTreeMap::new();
        for (key, value) in entries {
            self.check(span)?;
            let Value::String(name) = key else {
                return Err(fail());
            };
            replacement.insert(name.clone(), value.clone());
        }
        *keywords = replacement.into();
        Ok(result)
    }
    /// Prelude.unsetRec(x) removes all keyword parameters with an IdentityVisitor. It visits node children
    /// and container elements. Node.rsc unsetRec(x, names) uses a bottom-up visit with unset(n, name).
    fn unset_recursive(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "unsetRec requires a value and an optional keyword name or set of names.",
            )
        };
        let (original, rest) = args.split_first().ok_or_else(fail)?;
        let names = match rest {
            [] => None,
            [TypedValue {
                value: Value::String(name),
                ty,
            }] if ty.unlabel() == &Type::Str => Some(vec![name.clone()]),
            [TypedValue {
                value: Value::Set(names),
                ty,
            }] if matches!(ty.unlabel(), Type::Set(element) if element.is_subtype_of(&Type::Str)) => {
                // Node.rsc restricts the set form to nodes.
                if !original.ty.is_subtype_of(&Type::Node) {
                    return Err(fail());
                }
                Some(
                    names
                        .iter()
                        .map(|name| match name {
                            Value::String(name) => Ok(name.clone()),
                            _ => Err(fail()),
                        })
                        .collect::<Result<_, _>>()?,
                )
            }
            _ => return Err(fail()),
        };
        let value = self.unset_value(&original.value, names.as_deref(), span)?;
        Ok(TypedValue {
            value,
            ty: original.ty.clone(),
        })
    }
    fn unset_value(
        &self,
        value: &Value,
        names: Option<&[String]>,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        self.check(span)?;
        let each = |items: &[Value]| -> Result<Vec<Value>, ExecutionError> {
            items.iter().map(|item| self.unset_value(item, names, span)).collect()
        };
        // The named form is a Rascal visit. It also visits the remaining keyword parameter values.
        let strip = |keywords: &BTreeMap<String, Value>| -> Result<BTreeMap<String, Value>, ExecutionError> {
            match names {
                None => Ok(BTreeMap::new()),
                Some(names) => keywords
                    .iter()
                    .filter(|(name, _)| !names.contains(name))
                    .map(|(name, value)| Ok((name.clone(), self.unset_value(value, Some(names), span)?)))
                    .collect(),
            }
        };
        Ok(match value {
            Value::List(items) => Value::List(each(items)?.into()),
            Value::Tuple(items) => Value::Tuple(each(items)?.into()),
            Value::Set(items) => {
                let mut result: Vec<Value> = Vec::with_capacity(items.len());
                for item in each(items)? {
                    if !crate::value::contains(&result, &item)
                        .map_err(|message| self.error(span, "UnsupportedOperation", message))?
                    {
                        result.push(item);
                    }
                }
                Value::Set(result.into())
            }
            Value::Map(entries) => {
                let mut result: Vec<(Value, Value)> = Vec::with_capacity(entries.len());
                for (key, item) in entries.iter() {
                    let key = self.unset_value(key, names, span)?;
                    let item = self.unset_value(item, names, span)?;
                    match crate::value::map_find(&result, &key)
                        .map_err(|message| self.error(span, "UnsupportedOperation", message))?
                    {
                        Some(index) => result[index] = (key, item),
                        None => result.push((key, item)),
                    }
                }
                Value::Map(result.into())
            }
            Value::Node {
                name,
                children,
                keywords,
            } => Value::Node {
                name: name.clone(),
                children: each(children)?.into(),
                keywords: strip(keywords)?.into(),
            },
            Value::Data {
                datatype,
                constructor,
                fields,
                arguments,
                keywords,
                declaration,
            } => Value::Data {
                datatype: datatype.clone(),
                constructor: constructor.clone(),
                fields: each(fields)?.into(),
                arguments: arguments.clone(),
                keywords: strip(keywords)?.into(),
                declaration: declaration.clone(),
            },
            other => other.clone(),
        })
    }
    fn unset_node_keywords(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "unset requires a node and an optional keyword name or set of names.",
            )
        };
        let (original, names) = args.split_first().ok_or_else(fail)?;
        let mut result = original.clone();
        let (Value::Node { keywords, .. } | Value::Data { keywords, .. }) = &mut result.value
        else {
            return Err(fail());
        };
        match names {
            [] => *keywords = Default::default(),
            [TypedValue {
                value: Value::String(name),
                ty,
            }] if ty.unlabel() == &Type::Str => {
                if keywords.contains_key(name) {
                    keywords.remove(name);
                }
            }
            [TypedValue {
                value: Value::Set(names),
                ty,
            }] if matches!(ty.unlabel(), Type::Set(element) if element.is_subtype_of(&Type::Str)) => {
                for name in names {
                    self.check(span)?;
                    let Value::String(name) = name else {
                        return Err(fail());
                    };
                    if keywords.contains_key(name) {
                        keywords.remove(name);
                    }
                }
            }
            _ => return Err(fail()),
        }
        Ok(result)
    }
    fn string_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported String signature.",
            )
        };
        let illegal = || {
            self.error(
                span,
                "IllegalArgument",
                "The argument is not valid for this operation.",
            )
        };
        if matches!(name, "stringChar" | "isValidCharacter") {
            if args.len() != 1 {
                return Err(fail());
            }
            let n = self.library_integer(&args[0], span)?;
            if name == "isValidCharacter" {
                return Ok(plain(Value::Boolean((0..=0x10ffff).contains(&n))));
            }
            if !(0..=0x10ffff).contains(&n) {
                return Err(illegal());
            }
            let c = char::from_u32(n as u32).ok_or_else(|| {
                self.error(
                    span,
                    "UnsupportedOperation",
                    "Surrogate code points are not supported in Rust strings.",
                )
            })?;
            return Ok(plain(Value::String(c.to_string())));
        }
        if name == "stringChars" {
            if args.len() != 1 {
                return Err(fail());
            }
            let (Value::List(values), Type::List(element)) = (&args[0].value, args[0].ty.unlabel())
            else {
                return Err(fail());
            };
            if !element.is_subtype_of(&Type::Int) {
                return Err(fail());
            }
            let mut text = String::new();
            for value in values {
                self.check(span)?;
                let n = self.library_integer(
                    &TypedValue {
                        value: value.clone(),
                        ty: Type::Int,
                    },
                    span,
                )?;
                if !(0..=0x10ffff).contains(&n) {
                    return Err(illegal());
                }
                let c = char::from_u32(n as u32).ok_or_else(|| {
                    self.error(
                        span,
                        "UnsupportedOperation",
                        "Surrogate code points are not supported in Rust strings.",
                    )
                })?;
                text.push(c);
            }
            return Ok(plain(Value::String(text)));
        }
        let Some(first) = args.first() else {
            return Err(fail());
        };
        let Value::String(text) = &first.value else {
            return Err(fail());
        };
        if !matches!(first.ty.unlabel(), Type::Str) {
            return Err(fail());
        }
        let arity = match name {
            "left" | "right" | "center" | "substring" => 2..=3,
            "toInt" => 1..=2,
            "charAt" | "contains" | "startsWith" | "endsWith" | "findAll" | "findFirst"
            | "findLast" | "split" | "escape" => 2..=2,
            "replaceAll" | "replaceFirst" | "replaceLast" => 3..=3,
            _ => 1..=1,
        };
        if !arity.contains(&args.len()) {
            return Err(fail());
        }
        if name == "toLowerCase" {
            let mut lower = String::with_capacity(text.len());
            for c in text.chars() {
                self.check(span)?;
                match c {
                    '\u{0130}' => lower.push_str("i\u{0307}"),
                    '\u{03a3}' => {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "Lowercasing capital Greek sigma requires Java word boundaries.",
                        ));
                    }
                    _ => lower.push(case(c, false)),
                }
            }
            return Ok(plain(Value::String(lower)));
        }
        let second_string = || -> Result<&str, ExecutionError> {
            match args.get(1) {
                Some(TypedValue {
                    value: Value::String(s),
                    ty,
                }) if matches!(ty.unlabel(), Type::Str) => Ok(s),
                _ => Err(fail()),
            }
        };
        let scalar: Vec<char> = text.chars().collect();
        let result = match name {
            "size" => Value::Integer(scalar.len().into()),
            "isEmpty" => Value::Boolean(text.is_empty()),
            "reverse" => Value::String(scalar.iter().rev().collect()),
            "charAt" => {
                let i = self.library_integer(&args[1], span)?;
                let c = if i < 0 { None } else { scalar.get(i as usize) }.ok_or_else(|| {
                    self.error(
                        span,
                        "IndexOutOfBounds",
                        "The character index is outside the string.",
                    )
                })?;
                Value::Integer((*c as u32).into())
            }
            "chars" => Value::List(
                scalar
                    .iter()
                    .map(|&c| Value::Integer((c as u32).into()))
                    .collect(),
            ),
            "contains" => Value::Boolean(text.contains(second_string()?)),
            "startsWith" => Value::Boolean(text.starts_with(second_string()?)),
            "endsWith" => Value::Boolean(text.ends_with(second_string()?)),
            "findAll" | "findFirst" | "findLast" => {
                let needle: Vec<char> = second_string()?.chars().collect();
                let mut indexes = Vec::new();
                if needle.len() <= scalar.len() {
                    for i in 0..=scalar.len() - needle.len() {
                        self.check(span)?;
                        if scalar[i..i + needle.len()] == needle {
                            indexes.push(i);
                            if name == "findFirst" {
                                break;
                            }
                        }
                    }
                }
                if name == "findAll" {
                    Value::List(
                        indexes
                            .into_iter()
                            .map(|i| Value::Integer(i.into()))
                            .collect(),
                    )
                } else {
                    Value::Integer(indexes.last().map_or(-1, |i| *i as i64).into())
                }
            }
            "replaceAll" | "replaceFirst" | "replaceLast" => {
                let needle: Vec<char> = second_string()?.chars().collect();
                let TypedValue {
                    value: Value::String(replacement),
                    ty,
                } = &args[2]
                else {
                    return Err(fail());
                };
                if !matches!(ty.unlabel(), Type::Str) {
                    return Err(fail());
                }
                if needle.is_empty() {
                    return Ok(plain(Value::String(text.clone())));
                }
                let last = if name == "replaceLast" {
                    (0..=scalar.len().saturating_sub(needle.len()))
                        .rev()
                        .find(|&i| {
                            i + needle.len() <= scalar.len()
                                && scalar[i..i + needle.len()] == needle
                        })
                } else {
                    None
                };
                let mut result = String::new();
                let mut i = 0;
                let mut replaced = false;
                while i < scalar.len() {
                    self.check(span)?;
                    let matches =
                        i + needle.len() <= scalar.len() && scalar[i..i + needle.len()] == needle;
                    if matches
                        && (name == "replaceAll"
                            || name == "replaceFirst" && !replaced
                            || name == "replaceLast" && last == Some(i))
                    {
                        result.push_str(replacement);
                        i += needle.len();
                        replaced = true;
                    } else {
                        result.push(scalar[i]);
                        i += 1;
                    }
                }
                Value::String(result)
            }
            "substring" => {
                let begin = self.library_integer(&args[1], span)?;
                let end = if args.len() == 3 {
                    self.library_integer(&args[2], span)?
                } else {
                    scalar.len() as i64
                };
                if begin < 0 || end < begin || end as u64 > scalar.len() as u64 {
                    return Err(self.error(
                        span,
                        "IndexOutOfBounds",
                        "The substring region is outside the string.",
                    ));
                }
                Value::String(scalar[begin as usize..end as usize].iter().collect())
            }
            "split" => {
                let subject = second_string()?;
                let mut parts: Vec<String> = if subject.is_empty() {
                    vec![String::new()]
                } else if text.is_empty() {
                    if subject.chars().any(|c| c as u32 > 0xffff) {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "Empty-separator split cannot represent split surrogate pairs.",
                        ));
                    }
                    subject.chars().map(|c| c.to_string()).collect()
                } else {
                    subject.split(text).map(str::to_string).collect()
                };
                if !subject.is_empty() {
                    while parts.last().is_some_and(String::is_empty) {
                        parts.pop();
                    }
                }
                Value::List(parts.into_iter().map(Value::String).collect())
            }
            "trim" => Value::String(text.trim_matches(|c: char| (c as u32) <= 0x20).to_string()),
            "removeWhitespace" => {
                let mut result = String::new();
                for &c in &scalar {
                    self.check(span)?;
                    if !c.is_whitespace() {
                        result.push(c);
                    }
                }
                Value::String(result)
            }
            "capitalize" | "uncapitalize" => {
                let mut result = String::new();
                let mut word_start = true;
                for &c in &scalar {
                    self.check(span)?;
                    let whitespace = java_whitespace(c);
                    result.push(if word_start && !whitespace {
                        case(c, name == "capitalize")
                    } else {
                        c
                    });
                    word_start = whitespace;
                }
                Value::String(result)
            }
            "escape" => {
                let TypedValue {
                    value: Value::Map(mapping),
                    ty,
                } = &args[1]
                else {
                    return Err(fail());
                };
                if !ty.is_subtype_of(&Type::Map(Box::new(Type::Str), Box::new(Type::Str))) {
                    return Err(fail());
                }
                let mut result = String::new();
                for &c in &scalar {
                    self.check(span)?;
                    if let Some(i) = map_find(mapping, &Value::String(c.to_string()))
                        .map_err(|m| self.semantic(m, span))?
                    {
                        let Value::String(sub) = &mapping[i].1 else {
                            unreachable!()
                        };
                        result.push_str(sub);
                    } else {
                        result.push(c);
                    }
                }
                Value::String(result)
            }
            "left" | "right" | "center" => {
                let width = self.library_integer(&args[1], span)?;
                if width <= scalar.len() as i64 {
                    return Ok(plain(Value::String(text.clone())));
                }
                let pad = if args.len() == 3 {
                    let TypedValue {
                        value: Value::String(s),
                        ty,
                    } = &args[2]
                    else {
                        return Err(fail());
                    };
                    if !matches!(ty.unlabel(), Type::Str) {
                        return Err(fail());
                    }
                    s.as_str()
                } else {
                    " "
                };
                let pad: Vec<char> = pad.chars().collect();
                if pad.is_empty() {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Empty padding would not terminate in the reference.",
                    ));
                }
                let remaining = width as usize - scalar.len();
                let left = if name == "left" {
                    0
                } else if name == "right" {
                    remaining
                } else {
                    remaining / 2
                };
                let mut result = String::new();
                for i in 0..left {
                    self.check(span)?;
                    result.push(pad[i % pad.len()]);
                }
                result.push_str(text);
                for i in 0..remaining - left {
                    self.check(span)?;
                    result.push(pad[i % pad.len()]);
                }
                Value::String(result)
            }
            "toInt" => {
                if !text.is_ascii() {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Non-ASCII integer text is not supported yet.",
                    ));
                }
                let mut digits = text.as_str();
                let mut negative = false;
                if let Some(rest) = digits.strip_prefix('-') {
                    digits = rest;
                    negative = true;
                }
                let radix = if args.len() == 2 {
                    let r = self.library_integer(&args[1], span)?;
                    if text == "0" {
                        return Ok(plain(Value::Integer(0.into())));
                    }
                    if !(2..=36).contains(&r) {
                        return Err(illegal());
                    }
                    r as u32
                } else if text == "0" {
                    return Ok(plain(Value::Integer(0.into())));
                } else if digits.starts_with("0x") || digits.starts_with("0X") {
                    digits = &digits[2..];
                    16
                } else if digits.starts_with('0') {
                    digits = &digits[1..];
                    8
                } else {
                    10
                };
                let signed = if negative {
                    format!("-{digits}")
                } else {
                    digits.to_string()
                };
                let unsigned = signed
                    .strip_prefix('-')
                    .or_else(|| signed.strip_prefix('+'))
                    .unwrap_or(&signed);
                if unsigned.is_empty() || !unsigned.chars().all(|c| c.is_digit(radix)) {
                    return Err(illegal());
                }
                Value::Integer(BigInt::parse_bytes(signed.as_bytes(), radix).ok_or_else(illegal)?)
            }
            _ => return Err(fail()),
        };
        let ty = match name {
            "chars" | "findAll" => Type::List(Box::new(Type::Int)),
            "split" => Type::List(Box::new(Type::Str)),
            _ => result.ty(),
        };
        Ok(TypedValue { value: result, ty })
    }
}
