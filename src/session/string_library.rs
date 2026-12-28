//! Text operations and scalar conversions from the pinned standard library.
use super::*;
use crate::case_tables;
use crate::standard_library::{linked, require};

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
            "indent",
            "contains",
            "startsWith",
            "endsWith",
            "findAll",
            "findFirst",
            "findLast",
            "squeeze",
            "replaceAll",
            "replaceFirst",
            "replaceLast",
            "substring",
            "split",
            "trim",
            "removeWhitespace",
            "toLowerCase",
            "toUpperCase",
            "escape",
            "deescape",
            "toInt",
            "toReal",
            "toBase32",
            "fromBase32",
            "toBase64",
            "fromBase64",
            "left",
            "right",
            "center",
            "capitalize",
            "uncapitalize",
            "wrap",
            "toLocation",
        ]
        .contains(&name),
        "Boolean" => ["arbBool", "fromString", "toInt", "toReal", "toString"].contains(&name),
        "Node" => [
            "arity",
            "getName",
            "getChildren",
            "getKeywordParameters",
            "getAnnotations",
            "setKeywordParameters",
            "setAnnotations",
            "makeNode",
            "unset",
            "delAnnotation",
            "delAnnotations",
            "unsetRec",
            "delAnnotationsRec",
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
    pub(super) fn string_indent_call(
        &self,
        name: &str,
        arguments: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !matches!(name, "indent" | "String::indent") || !self.session.imports.contains("String")
        {
            return None;
        }
        Some((|| {
            require!(self, "String", "indent", span);
            let fail = || {
                self.error(
                    span,
                    "CallFailed",
                    "indent requires two strings and an optional indentFirstLine bool.",
                )
            };
            let [indentation, content] = arguments else {
                return Err(fail());
            };
            if indentation.ty.unlabel() != &Type::Str || content.ty.unlabel() != &Type::Str {
                return Err(fail());
            }
            let (Value::String(indentation), Value::String(content)) =
                (&indentation.value, &content.value)
            else {
                return Err(fail());
            };
            let first = match keywords.get("indentFirstLine") {
                None if keywords.is_empty() => false,
                Some(TypedValue {
                    value: Value::Boolean(first),
                    ty,
                }) if keywords.len() == 1 && ty.unlabel() == &Type::Bool => *first,
                _ => return Err(fail()),
            };
            if indentation.is_empty() {
                return Ok(plain(Value::String(content.clone())));
            }
            let mut result = String::new();
            if first {
                result.push_str(indentation);
            }
            let mut chars = content.char_indices().peekable();
            let mut start = 0;
            while let Some((index, c)) = chars.next() {
                self.check(span)?;
                let end = match c {
                    '\r' if chars.peek().is_some_and(|(_, next)| *next == '\n') => {
                        chars.next();
                        index + 2
                    }
                    '\r' | '\n' => index + 1,
                    _ => continue,
                };
                result.push_str(&content[start..end]);
                if end < content.len() {
                    result.push_str(indentation);
                }
                start = end;
            }
            result.push_str(&content[start..]);
            Ok(plain(Value::String(result)))
        })())
    }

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
            return Some((|| {
                require!(self, "Boolean", "arbBool", span);
                crate::entropy::random_index(2)
                    .map(|bit| plain(Value::Boolean(bit == 1)))
                    .map_err(|message| self.error(span, "UnsupportedOperation", message))
            })());
        }
        let first = args.first()?;
        let boolean = self.session.imports.contains("Boolean")
            && exports("Boolean", name)
            && qualification.is_none_or(|q| q == "Boolean")
            && (name == "fromString" || matches!(first.value, Value::Boolean(_)));
        if boolean {
            return Some(self.boolean_library(name, args, span));
        }
        if super::library::module_available("Node", qualification, &self.session.imports)
            && exports("Node", name)
        {
            if matches!(name, "unsetRec" | "delAnnotationsRec") {
                return Some(self.unset_recursive_keywords(name, args, span));
            }
            if first.ty.is_subtype_of(&Type::Node) {
                return Some(self.node_library(name, args, span));
            }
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
    /// Prelude.wrap. Positions count code points, and the line separator is `\n`.
    fn wrap_text(&self, text: &str, width: i32, span: Span) -> Result<String, ExecutionError> {
        let src: Vec<char> = text.chars().collect();
        let wrap_at = width.max(1) as usize;
        let length = src.len();
        let mut result = String::new();
        let mut begin = 0;
        while length - begin > wrap_at {
            self.check(span)?;
            while begin < length && src[begin] == ' ' {
                begin += 1;
            }
            let mut end = begin + wrap_at;
            while end > begin && end < length && src[end] != ' ' {
                end -= 1;
            }
            if end > length {
                // The JVM substring call fails here with an index error.
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "wrap of trailing spaces is not supported: the reference fails with an index error.",
                ));
            }
            if end > begin {
                result.extend(&src[begin..end]);
                result.push('\n');
                begin = end + 1;
            } else {
                end = begin + wrap_at;
                while end < length && src[end] != ' ' {
                    end += 1;
                }
                result.extend(&src[begin..end]);
                if end < length {
                    result.push('\n');
                }
                begin = end + 1;
            }
        }
        if begin < length {
            result.extend(&src[begin..]);
        }
        Ok(result)
    }

    /// String.rsc: `(/<car:.*>\:\/\/<cdr:.*>/ := s) ? |<car>://<cdr>| : |cwd:///<s>|`.
    /// The JVM regex uses `find`, and `.` does not match a line terminator. Thus the match
    /// is the first line that contains `://`, split at its last `://`.
    fn string_to_location(&self, text: &str, span: Span) -> Result<TypedValue, ExecutionError> {
        let line = text
            .split(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
            .find(|line| line.contains("://"));
        let uri = match line {
            Some(line) => {
                let (car, cdr) = line.rsplit_once("://").expect("the line contains ://");
                format!("{car}://{cdr}")
            }
            None => format!("cwd:///{text}"),
        };
        crate::location::SourceLocationValue::parse(&uri)
            .map(|location| TypedValue {
                value: Value::Location(location.into()),
                ty: Type::Loc,
            })
            .map_err(|e| self.error(span, e.kind, e.message))
    }

    fn boolean_library(
        &self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "Boolean", name, span);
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
            // Boolean.rsc: `return b ? 1.0 : 0.0;`. The literals have one decimal digit.
            ("toReal", Value::Boolean(b)) => Value::Real(Box::new(
                crate::decimal::Decimal::parse(if *b { "1.0" } else { "0.0" })
                    .map_err(|message| self.semantic(message, span))?,
            )),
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
        require!(self, "Node", name, span);
        if matches!(name, "setKeywordParameters" | "setAnnotations") {
            return self.set_node_keywords(args, span);
        }
        if name == "unset"
            || name == "delAnnotation" && args.len() == 2 && args[1].ty.unlabel() == &Type::Str
            || name == "delAnnotations" && args.len() == 1
        {
            return self.unset_node_keywords(args, span);
        }
        if matches!(name, "delAnnotation" | "delAnnotations" | "makeNode") {
            return Err(self.error(
                span,
                "CallFailed",
                "The arguments do not match a Node signature.",
            ));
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
            } => (name.as_str(), children, keywords),
            Value::Data {
                constructor,
                fields,
                keywords,
                ..
            } => (constructor.as_str(), fields, keywords),
            _ => {
                return Err(self.error(span, "CallFailed", "This Node signature requires a node."))
            }
        };
        Ok(match name {
            "arity" => plain(Value::Integer(fields.len().into())),
            "getName" => plain(Value::String(constructor.into())),
            "getChildren" => TypedValue {
                value: Value::List(fields.clone()),
                ty: Type::List(Shared::from(Type::Value)),
            },
            "getKeywordParameters" | "getAnnotations" => TypedValue {
                value: Value::Map(
                    keywords
                        .iter()
                        .map(|(name, value)| (Value::String(name.clone()), value.clone()))
                        .collect(),
                ),
                ty: Type::Map(Shared::from(Type::Str), Shared::from(Type::Value)),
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
        let mut result = original.clone();
        let (Value::Node { keywords, .. } | Value::Data { keywords, .. }) = &mut result.value
        else {
            return Err(fail());
        };
        *keywords = self.node_keyword_map(map, span)?.into();
        Ok(result)
    }

    fn node_keyword_map(
        &self,
        map: &TypedValue,
        span: Span,
    ) -> Result<crate::VecMap<Value>, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "Keyword parameters require a map[str,value].",
            )
        };
        let (Type::Map(keys, _), Value::Map(entries)) = (map.ty.unlabel(), &map.value) else {
            return Err(fail());
        };
        if !keys.is_subtype_of(&Type::Str) {
            return Err(fail());
        }
        let mut result = BTreeMap::new();
        for (key, value) in entries {
            self.check(span)?;
            let Value::String(name) = key else {
                return Err(fail());
            };
            result.insert(name.clone(), value.clone());
        }
        Ok(result.into())
    }

    pub(super) fn make_node_call(
        &self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, member) = name
            .rsplit_once("::")
            .map_or((None, name), |(module, member)| (Some(module), member));
        if member != "makeNode"
            || !super::library::module_available("Node", qualification, &self.session.imports)
        {
            return None;
        }
        Some((|| {
            require!(self, "Node", "makeNode", span);
            let Some((name, rest)) = args.split_first() else {
                return Err(self.error(span, "CallFailed", "makeNode requires a string name."));
            };
            let (Type::Str, Value::String(name)) = (name.ty.unlabel(), &name.value) else {
                return Err(self.error(span, "CallFailed", "makeNode requires a string name."));
            };
            let children = match rest {
                [TypedValue {
                    ty,
                    value: Value::List(children),
                }] if matches!(ty.unlabel(), Type::List(_)) => children.clone(),
                _ => rest.iter().map(|value| value.value.clone()).collect(),
            };
            let mut fields = BTreeMap::new();
            for (name, value) in keywords {
                if name != "keywordParameters" {
                    return Err(self.error(
                        span,
                        "UndeclaredKeywordParameter",
                        format!("makeNode does not declare keyword parameter {name:?}."),
                    ));
                }
                fields = self.node_keyword_map(value, span)?.into_iter().collect();
            }
            Ok(plain(Value::Node {
                name: name.clone(),
                children,
                keywords: fields.into(),
            }))
        })())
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
    fn unset_recursive_keywords(
        &self,
        member: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "Node", member, span);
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
                ty,
                value: Value::String(name),
            }] if member != "delAnnotationsRec" && ty.unlabel() == &Type::Str => {
                Some(BTreeSet::from([name.as_str()]))
            }
            [TypedValue {
                ty,
                value: Value::Set(values),
            }] if member != "delAnnotationsRec"
                && original.ty.is_subtype_of(&Type::Node)
                && matches!(ty.unlabel(), Type::Set(element) if element.is_subtype_of(&Type::Str)) =>
            {
                let mut names = BTreeSet::new();
                for value in values {
                    self.check(span)?;
                    let Value::String(name) = value else {
                        return Err(fail());
                    };
                    names.insert(name.as_str());
                }
                Some(names)
            }
            _ => return Err(fail()),
        };
        if names.as_ref().is_some_and(BTreeSet::is_empty) {
            return Ok(original.clone());
        }
        let mut result = original.clone();
        self.unset_keyword_tree(&mut result.value, names.as_ref(), span)?;
        Ok(result)
    }

    fn unset_keyword_tree(
        &self,
        value: &mut Value,
        names: Option<&BTreeSet<&str>>,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        self.check(span)?;
        self.check_stack(span)?;
        let child = |value: &mut Value| self.unset_keyword_tree(value, names, span);
        let children = |values: &mut Shared<crate::entries::Elements>| {
            let mut changed = false;
            for index in 0..values.len() {
                let mut value = values[index].clone();
                if child(&mut value)? {
                    values[index] = value;
                    changed = true;
                }
            }
            Ok::<_, ExecutionError>(changed)
        };
        match value {
            Value::Node {
                children: fields,
                keywords,
                ..
            }
            | Value::Data {
                fields, keywords, ..
            } => {
                let mut changed = children(fields)?;
                if let Some(names) = names {
                    let mut replacement = BTreeMap::new();
                    let mut keywords_changed = false;
                    for (name, value) in keywords.iter() {
                        self.check(span)?;
                        let mut value = value.clone();
                        keywords_changed |= child(&mut value)?;
                        if names.contains(name.as_str()) {
                            keywords_changed = true;
                        } else {
                            replacement.insert(name.clone(), value);
                        }
                    }
                    if keywords_changed {
                        *keywords = replacement.into();
                        changed = true;
                    }
                } else if !keywords.is_empty() {
                    // Prelude.unsetRec clears keywords and only visits positional children.
                    *keywords = Default::default();
                    changed = true;
                }
                Ok(changed)
            }
            Value::List(values) | Value::Tuple(values) => children(values),
            Value::Set(values) => {
                if !children(values)? {
                    return Ok(false);
                }
                let mut distinct = crate::entries::Elements::default();
                for value in values.iter() {
                    self.check(span)?;
                    if !distinct
                        .holds(value)
                        .map_err(|message| self.semantic(message, span))?
                    {
                        distinct.push_new(value.clone());
                    }
                }
                *values = distinct.into();
                Ok(true)
            }
            Value::Map(entries) => {
                let mut changed = false;
                let mut pairs = Vec::with_capacity(entries.len());
                let mut rewritten = Vec::new();
                for (key, value) in entries.iter() {
                    let (mut key, mut value) = (key.clone(), value.clone());
                    let pair_changed = child(&mut key)? | child(&mut value)?;
                    changed |= pair_changed;
                    if pair_changed && names.is_none() {
                        // The native all-keywords overload joins changed entries last.
                        rewritten.push((key, value));
                    } else {
                        pairs.push((key, value));
                    }
                }
                if changed {
                    let mut distinct = crate::entries::Entries::default();
                    for (key, value) in pairs.into_iter().chain(rewritten) {
                        self.check(span)?;
                        if let Some(index) = distinct
                            .find(&key)
                            .map_err(|message| self.semantic(message, span))?
                        {
                            distinct.replace(index, (key, value));
                        } else {
                            distinct.push_new((key, value));
                        }
                    }
                    *entries = distinct.into();
                }
                Ok(changed)
            }
            _ => Ok(false),
        }
    }

    fn string_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "String", name, span);
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported String signature.",
            )
        };
        let illegal = || {
            self.runtime_error(
                span,
                "IllegalArgument",
                "The argument is not valid for this operation.",
                vec![],
            )
        };
        if name == "wrap" {
            require!(self, "String", "wrap", span);
            let [text, width] = args else {
                return Err(fail());
            };
            let Value::String(text) = &text.value else {
                return Err(fail());
            };
            // Prelude.wrap uses intValue: the low 32 bits.
            let width = self.library_integer(width, span)? as i32;
            return Ok(plain(Value::String(self.wrap_text(text, width, span)?)));
        }
        if name == "toLocation" {
            let [TypedValue {
                value: Value::String(text),
                ..
            }] = args
            else {
                return Err(fail());
            };
            return self.string_to_location(text, span);
        }
        if matches!(name, "stringChar" | "isValidCharacter") {
            if args.len() != 1 {
                return Err(fail());
            }
            let n = self.library_integer(&args[0], span)?;
            if name == "isValidCharacter" {
                return Ok(plain(Value::Boolean((0..=0x10ffff).contains(&n))));
            }
            if !(0..=0x10ffff).contains(&n) {
                return Err(self.invalid_code_point(n, span));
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
                    return Err(self.invalid_code_point(n, span));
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
            | "findLast" | "split" | "escape" | "squeeze" => 2..=2,
            "replaceAll" | "replaceFirst" | "replaceLast" => 3..=3,
            _ => 1..=1,
        };
        if !arity.contains(&args.len()) {
            return Err(fail());
        }
        if name == "squeeze" {
            require!(self, "String", "squeeze", span);
            return self.squeeze(text, args, span);
        }
        if name == "toLowerCase" {
            require!(self, "String", "toLowerCase", span);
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
        if name == "toUpperCase" {
            require!(self, "String", "toUpperCase", span);
            let mut upper = String::with_capacity(text.len());
            for c in text.chars() {
                self.check(span)?;
                let expansions = case_tables::UPPER_EXPANSIONS;
                match expansions.binary_search_by_key(&(c as u32), |&(from, _)| from) {
                    Ok(index) => upper.push_str(expansions[index].1),
                    Err(_) => upper.push(case(c, true)),
                }
            }
            return Ok(plain(Value::String(upper)));
        }
        if name == "toReal" {
            require!(self, "String", "toReal", span);
            let normalized;
            let text = if text.is_ascii() {
                text.as_str()
            } else {
                normalized = text
                    .chars()
                    .map(|c| {
                        let cp = c as u32;
                        let zeroes = case_tables::DECIMAL_ZEROES;
                        let index = zeroes.partition_point(|zero| *zero <= cp);
                        index
                            .checked_sub(1)
                            .map(|index| cp - zeroes[index])
                            .filter(|digit| *digit < 10)
                            .map_or(c, |digit| (b'0' + digit as u8) as char)
                    })
                    .collect::<String>();
                &normalized
            };
            let number = crate::decimal::Decimal::parse(text).map_err(|message| {
                if message == "The real digit limit was reached." {
                    self.error(span, "ResourceLimit", message)
                } else {
                    illegal()
                }
            })?;
            return Ok(plain(Value::Real(Box::new(number))));
        }
        if name == "deescape" {
            return self.deescape(text, span).map(|s| plain(Value::String(s)));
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
                    self.runtime_error(
                        span,
                        "IndexOutOfBounds",
                        "The character index is outside the string.",
                        vec![args[1].value.clone()],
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
                    let culprit = if args.len() == 2 || begin < 0 || begin >= scalar.len() as i64 {
                        &args[1]
                    } else {
                        &args[2]
                    };
                    return Err(self.runtime_error(
                        span,
                        "IndexOutOfBounds",
                        "The substring region is outside the string.",
                        vec![culprit.value.clone()],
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
            "capitalize" | "uncapitalize"
                if const { linked("String", &["capitalize", "uncapitalize"]) } =>
            {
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
                if !ty.is_subtype_of(&Type::Map(Shared::from(Type::Str), Shared::from(Type::Str))) {
                    return Err(fail());
                }
                let mut result = String::new();
                for &c in &scalar {
                    self.check(span)?;
                    if let Some(i) = mapping
                        .find(&Value::String(c.to_string()))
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
                if let Some(number) = BigInt::parse_bytes(signed.as_bytes(), radix)
                    .filter(|_| !unsigned.is_empty() && unsigned.chars().all(|c| c.is_digit(radix)))
                {
                    Value::Integer(number.into())
                } else {
                    if args.len() == 2 {
                        return Err(illegal());
                    }
                    let message = integer_parse_error(unsigned, radix);
                    return Err(self.runtime_error(
                        span,
                        "IllegalArgument",
                        &message,
                        vec![Value::String(text.clone()), Value::String(message.clone())],
                    ));
                }
            }
            _ => return Err(fail()),
        };
        let ty = match name {
            "chars" | "findAll" => Type::List(Shared::from(Type::Int)),
            "split" => Type::List(Shared::from(Type::Str)),
            _ => result.ty(),
        };
        Ok(TypedValue { value: result, ty })
    }

    fn squeeze(
        &self,
        text: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        use crate::grammar_values::SyntaxType::CharClass;
        let fail = || {
            self.runtime_error(
                span,
                "CallFailed",
                "squeeze requires a string or a reified character class.",
                vec![Value::List(
                    args.iter().map(|arg| arg.value.clone()).collect(),
                )],
            )
        };
        let legacy;
        let (ranges, skip_line_breaks) = match &args[1].value {
            Value::String(chars) => {
                legacy = super::regex::character_class(chars, self.interrupt, span).map_err(
                    |error| {
                        if error.kind == "PatternSyntaxException" {
                            self.runtime_error(
                                error.span,
                                "Java",
                                &error.message,
                                vec![
                                    Value::String("PatternSyntaxException".into()),
                                    Value::String(error.message.clone()),
                                ],
                            )
                        } else {
                            self.error(error.span, error.kind, error.message)
                        }
                    },
                )?;
                (legacy.as_slice(), false)
            }
            Value::Data {
                datatype,
                arguments,
                ..
            } if datatype == "type" => match arguments.as_slice() {
                [Type::Syntax(symbol)] => match &**symbol {
                    CharClass(ranges) if !ranges.iter().any(|(start, _)| *start == '\0') => {
                        (ranges.as_slice(), true)
                    }
                    _ => return Err(fail()),
                },
                _ => return Err(fail()),
            },
            _ => return Err(fail()),
        };
        let mut previous = None;
        let mut output = String::with_capacity(text.len());
        for character in text.chars() {
            self.check(span)?;
            // The reified overload uses a Java regex dot to select repeated characters.
            if previous == Some(character)
                && !(skip_line_breaks
                    && matches!(character, '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}'))
                && ranges
                    .iter()
                    .any(|&(first, last)| first <= character && character <= last)
            {
                continue;
            }
            output.push(character);
            previous = Some(character);
        }
        Ok(plain(Value::String(output)))
    }

    fn deescape(&self, mut text: &str, span: Span) -> Result<String, ExecutionError> {
        let mut output = String::with_capacity(text.len());
        while let Some(c) = text.chars().next() {
            self.check(span)?;
            text = &text[c.len_utf8()..];
            if c == '\\' {
                let simple = match text.as_bytes().first() {
                    Some(b'"' | b'\'' | b'<' | b'>' | b'\\' | b' ') => {
                        Some(text.as_bytes()[0] as char)
                    }
                    Some(b't') => Some('\t'),
                    Some(b'n') => Some('\n'),
                    Some(b'f') => Some('\u{c}'),
                    Some(b'b') => Some('\u{8}'),
                    _ => None,
                };
                if let Some(replacement) = simple {
                    output.push(replacement);
                    text = &text[1..];
                    continue;
                }
                let count = match text.as_bytes() {
                    [b'u', ..] => 4,
                    [b'U', ..] => 6,
                    [b'a', b'0'..=b'7', ..] => 2,
                    _ => 0,
                };
                if count > 0 {
                    if let Some(digits) = text
                        .get(1..=count)
                        .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
                    {
                        let code =
                            u32::from_str_radix(digits, 16).expect("six hex digits fit in u32");
                        let replacement = char::from_u32(code).ok_or_else(|| {
                            if code > 0x10ffff {
                                self.invalid_code_point(i64::from(code), span)
                            } else {
                                self.error(
                                    span,
                                    "UnsupportedOperation",
                                    "Surrogate code points are not supported in Rust strings.",
                                )
                            }
                        })?;
                        output.push(replacement);
                        text = &text[count + 1..];
                        continue;
                    }
                }
            }
            output.push(c);
        }
        Ok(output)
    }

    fn invalid_code_point(&self, n: i64, span: Span) -> ExecutionError {
        self.runtime_error(
            span,
            "IllegalArgument",
            "The integer is outside the Unicode code point range.",
            vec![Value::Integer(n.into()), Value::String(String::new())],
        )
    }
}

pub(super) fn integer_parse_error(digits: &str, radix: u32) -> String {
    if digits.is_empty() {
        return "Zero length BigInteger".into();
    }
    if digits.contains(['+', '-']) {
        return "Illegal embedded sign character".into();
    }
    // Java parses groups of digits that fit in a positive signed int.
    let digits = digits.trim_start_matches('0');
    let mut group_size = 1;
    let mut power = radix as i32;
    while let Some(next) = power.checked_mul(radix as i32) {
        power = next;
        group_size += 1;
    }
    let first_size = (digits.len() - 1) % group_size + 1;
    let mut start = 0;
    let mut end = first_size;
    while end <= digits.len() {
        let group = &digits[start..end];
        if !group.chars().all(|c| c.is_digit(radix)) {
            return if radix == 10 {
                format!("For input string: \"{group}\"")
            } else {
                format!("For input string: \"{group}\" under radix {radix}")
            };
        }
        start = end;
        end += group_size;
    }
    unreachable!("An invalid digit must occur in a digit group.")
}
