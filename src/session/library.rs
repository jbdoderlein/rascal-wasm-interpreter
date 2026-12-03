//! Selected collection library operations. Reference: List.rsc, Set.rsc, Map.rsc, and Prelude.java.

use super::*;

const LIST: &[&str] = &[
    "size",
    "isEmpty",
    "reverse",
    "head",
    "getFirstFrom",
    "getOneFrom",
    "takeOneFrom",
    "tail",
    "last",
    "prefix",
    "elementAt",
    "delete",
    "insertAt",
    "take",
    "drop",
    "slice",
    "index",
    "indexOf",
    "lastIndexOf",
    "concat",
    "toSet",
    "headTail",
    "pop",
    "push",
    "remove",
    "intercalate",
    "intersperse",
    "distribution",
    "dup",
    "split",
    "mapper",
    "reducer",
    "min",
    "max",
    "sum",
    "sort",
];
const MAP: &[&str] = &[
    "size",
    "isEmpty",
    "delete",
    "domain",
    "range",
    "domainR",
    "domainX",
    "rangeR",
    "rangeX",
    "invert",
    "invertUnique",
    "toList",
    "mapper",
];
const SET: &[&str] = &[
    "size",
    "isEmpty",
    "getFirstFrom",
    "getOneFrom",
    "takeOneFrom",
    "takeFirstFrom",
    "toList",
    "union",
    "mapper",
    "reducer",
    "min",
    "max",
    "sum",
    "sort",
];
fn exports(module: &str, name: &str) -> bool {
    match module {
        "List" => LIST.contains(&name) || super::collection_extras::exports(module, name),
        "Map" => MAP.contains(&name),
        "ListRelation" => name == "carrier",
        "Relation" => super::relation_library::exports(name),
        "Set" => SET.contains(&name) || super::collection_extras::exports(module, name),
        "String" | "Boolean" | "Node" => super::string_library::exports(module, name),
        "IO" => [
            "print",
            "println",
            "iprintToString",
            "readFile",
            "writeFile",
            "exists",
            "isDirectory",
            "isFile",
            "mkDirectory",
            "lastModified",
            "md5Hash",
        ]
        .contains(&name),
        "ValueIO" => super::value_io::exports(name),
        "Content" => super::content::exports(name),
        "util::Webserver" => super::content::exports(name) || matches!(name, "serve" | "shutdown"),
        "util::Math" => [
            "arbInt",
            "min",
            "max",
            "precision",
            "PI",
            "sin",
            "cos",
            "sqrt",
            "toInt",
            "toReal",
        ]
        .contains(&name),
        "Type" => ["typeOf", "typeCast", "subtype"].contains(&name),
        "ParseTree" => ["parse", "parser", "firstAmbiguity"].contains(&name),
        "lang::json::IO" => ["parseJSON", "asJSON"].contains(&name),
        _ => false,
    }
}
pub(super) fn available(name: &str, imports: &BTreeSet<String>) -> bool {
    if let Some((module, function)) = name.rsplit_once("::") {
        imports.contains(module) && exports(module, function)
    } else {
        imports.iter().any(|module| exports(module, name))
    }
}
fn typed(value: Value, ty: Type) -> TypedValue {
    TypedValue { value, ty }
}
fn list(values: Vec<Value>, element: &Type) -> TypedValue {
    typed(
        Value::List(values.into()),
        Type::List(Box::new(element.clone())),
    )
}
fn set(values: Vec<Value>, element: &Type) -> TypedValue {
    typed(
        Value::Set(values.into()),
        Type::Set(Box::new(element.clone())),
    )
}
fn map(values: Vec<(Value, Value)>, key: &Type, value: &Type) -> TypedValue {
    typed(
        Value::Map(values.into()),
        Type::Map(Box::new(key.clone()), Box::new(value.clone())),
    )
}
impl Evaluator<'_> {
    fn random_collection_element(
        &self,
        values: &[Value],
        element: &Type,
        empty: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if values.is_empty() {
            return Err(self.runtime_error(span, empty, "The collection is empty.", vec![]));
        }
        let index = crate::entropy::random_index(values.len()).map_err(|message| {
            self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
        })?;
        Ok(typed(values[index].clone(), element.clone()))
    }

    pub(super) fn library_call(
        &mut self,
        name: &str,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check(span)?;
        let (qualification, name) = name
            .rsplit_once("::")
            .map_or((None, name), |(module, function)| (Some(module), function));
        let source = self.source.clone();
        let fail = || -> ExecutionError {
            Diagnostic::at(
                &source,
                span,
                "CallFailed",
                "The arguments do not match a supported library signature.",
            )
            .into()
        };
        if let Some(result) = self.relation_library_call(qualification, name, &args, span) {
            return result;
        }
        if let Some(result) = self.list_relation_call(qualification, name, &args, span) {
            return result;
        }
        if let Some(result) = self.type_library_call(qualification, name, &args, span) {
            return result;
        }
        if let Some(result) = self.math_call(qualification, name, &args, span) {
            return result;
        }
        let Some(first) = args.first() else {
            // Boolean::arbBool has no parameters.
            if let Some(result) = self.text_library(qualification, name, &args, span) {
                return result;
            }
            return Err(fail());
        };
        if name == "md5Hash" {
            if args.len() != 1 {
                return Err(fail());
            }
            if !matches!(first.value, Value::String(_)) {
                return Err(self.error(span, "UnsupportedOperation", "md5Hash supports strings."));
            }
            use md5::{Digest, Md5};
            let text = first.value.display();
            let mut digest = Md5::new();
            // Prelude's writer encodes each UTF-16 code unit separately.
            // Its UTF-8 encoder replaces the two unpaired surrogates with '?'.
            for (index, part) in text
                .split(|character: char| character.len_utf16() == 2)
                .enumerate()
            {
                if index > 0 {
                    self.check(span)?;
                    digest.update(b"??");
                }
                for chunk in part.as_bytes().chunks(65536) {
                    self.check(span)?;
                    digest.update(chunk);
                }
            }
            return Ok(TypedValue::plain(Value::String(format!(
                "{:x}",
                digest.finalize()
            ))));
        }
        // Prelude.iprintToString writes with `new StandardTextWriter(true, 2)`.
        if name == "iprintToString" {
            if args.len() != 1 || matches!(first.value, Value::Void | Value::Uninitialized) {
                return Err(fail());
            }
            return Ok(TypedValue {
                value: Value::String(first.value.indented_display()),
                ty: Type::Str,
            });
        }
        if matches!(name, "print" | "println") {
            if args.len() != 1 || matches!(first.value, Value::Void | Value::Uninitialized) {
                return Err(fail());
            }
            let text = match &first.value {
                Value::String(s) => s.clone(),
                v => v.display(),
            };
            self.output.push_str(&text);
            if name == "println" {
                self.output.push('\n');
            }
            return Ok(TypedValue::plain(Value::Void));
        }
        if let Some(result) = self.text_library(qualification, name, &args, span) {
            return result;
        }
        if name == "upTill"
            && self.session.imports.contains("List")
            && qualification.is_none_or(|q| q == "List")
        {
            if let Some(result) = self.collection_extra("List", name, &args, span) {
                return result;
            }
        }
        // take, drop, push, intercalate, and intersperse put the list second.
        let receiver = if matches!(
            name,
            "take" | "drop" | "push" | "intercalate" | "intersperse"
        ) {
            args.get(1).ok_or_else(fail)?
        } else {
            first
        };
        let module = match receiver.ty.unlabel() {
            Type::List(_) => "List",
            Type::Set(_) => "Set",
            Type::Map(_, _) => "Map",
            Type::Str => "String",
            _ => return Err(fail()),
        };
        if !self.session.imports.contains(module)
            || !exports(module, name)
            || qualification.is_some_and(|q| q != module)
        {
            return Err(fail());
        }
        if let Some(result) = self.collection_extra(module, name, &args, span) {
            return result;
        }
        if matches!(name, "size" | "isEmpty") {
            if args.len() != 1 {
                return Err(fail());
            }
            let size = match &first.value {
                Value::List(xs) | Value::Set(xs) => xs.len(),
                Value::Map(xs) => xs.len(),
                Value::String(s) => s.chars().count(),
                _ => return Err(fail()),
            };
            return Ok(TypedValue::plain(if name == "size" {
                Value::Integer(size.into())
            } else {
                Value::Boolean(size == 0)
            }));
        }
        match (&receiver.value, receiver.ty.unlabel()) {
            (Value::List(xs), Type::List(element)) => {
                self.list_library(name, &args, xs, element.unlabel(), span)
            }
            (Value::Set(xs), Type::Set(element)) => {
                self.set_library(name, &args, xs, element.unlabel(), span)
            }
            (Value::Map(xs), Type::Map(k, v)) => {
                self.map_library(name, &args, xs, k.unlabel(), v.unlabel(), span)
            }
            _ => Err(fail()),
        }
    }
    pub(super) fn library_integer(
        &self,
        arg: &TypedValue,
        span: Span,
    ) -> Result<i64, ExecutionError> {
        if !matches!(arg.ty.unlabel(), Type::Int) {
            return Err(self.error(span, "CallFailed", "This argument must have type int."));
        }
        let Value::Integer(n) = &arg.value else {
            unreachable!()
        };
        // Do not reproduce Java integer truncation for large indexes.
        n.to_i64().ok_or_else(|| {
            self.error(
                span,
                "UnsupportedOperation",
                "This library index exceeds the supported integer range.",
            )
        })
    }
    fn list_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        xs: &[Value],
        element: &Type,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported List signature.",
            )
        };
        let arity = match name {
            "head" | "tail" => 1..=2,
            "elementAt" | "delete" | "take" | "drop" | "indexOf" | "lastIndexOf" | "push"
            | "remove" | "intercalate" | "intersperse" | "mapper" => 2..=2,
            "insertAt" | "slice" | "reducer" => 3..=3,
            _ => 1..=1,
        };
        if !arity.contains(&args.len()) {
            return Err(fail());
        }
        let empty = || self.error(span, "EmptyList", "The list is empty.");
        let bounds = || self.error(span, "IndexOutOfBounds", "The index is outside the list.");
        let result = match name {
            "getOneFrom" => return self.random_collection_element(xs, element, "EmptyList", span),
            // Prelude.takeOneFrom removes a random element and keeps the order of the others.
            "takeOneFrom" => {
                if xs.is_empty() {
                    return Err(empty());
                }
                let index = crate::entropy::random_index(xs.len()).map_err(|message| {
                    self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
                })?;
                let mut rest = xs.to_vec();
                let pick = rest.remove(index);
                return Ok(typed(
                    Value::Tuple(vec![pick, Value::List(rest.into())].into()),
                    Type::Tuple(vec![element.clone(), Type::List(Box::new(element.clone()))]),
                ));
            }
            "head" | "getFirstFrom" | "last" if args.len() == 1 => {
                let value = if name == "last" {
                    xs.last()
                } else {
                    xs.first()
                }
                .ok_or_else(empty)?;
                return Ok(typed(value.clone(), element.clone()));
            }
            "reverse" => xs.iter().rev().cloned().collect(),
            "prefix" => xs[..xs.len().saturating_sub(1)].to_vec(),
            "tail" if args.len() == 1 => xs.get(1..).ok_or_else(empty)?.to_vec(),
            "head" | "tail" => {
                let n = self.library_integer(&args[1], span)?;
                if n < 0 || n as u64 > xs.len() as u64 {
                    return Err(bounds());
                }
                let n = n as usize;
                if name == "head" {
                    xs[..n].to_vec()
                } else {
                    xs[xs.len() - n..].to_vec()
                }
            }
            "take" | "drop" => {
                let n = self.library_integer(&args[0], span)?;
                if n < 0 {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Negative take and drop counts are not supported.",
                    ));
                }
                let n = (n as u64).min(xs.len() as u64) as usize;
                if name == "take" {
                    xs[..n].to_vec()
                } else {
                    xs[n..].to_vec()
                }
            }
            "elementAt" | "delete" | "insertAt" | "remove" => {
                let n = self.library_integer(&args[1], span)?;
                let index = if name == "elementAt" && n < 0 {
                    n + xs.len() as i64
                } else {
                    n
                };
                if name == "elementAt" && xs.is_empty() {
                    return Err(empty());
                }
                if name == "remove" {
                    return Ok(list(
                        xs.iter()
                            .enumerate()
                            .filter(|(i, _)| *i as i64 != index)
                            .map(|(_, v)| v.clone())
                            .collect(),
                        element,
                    ));
                }
                if index < 0
                    || index as u64 > xs.len() as u64
                    || (index as usize == xs.len() && name != "insertAt")
                {
                    return Err(bounds());
                }
                let index = index as usize;
                if name == "elementAt" {
                    return Ok(typed(xs[index].clone(), element.clone()));
                }
                let mut result = xs.to_vec();
                if name == "insertAt" {
                    result.insert(index, args[2].value.clone());
                    return Ok(list(result, &element.lub(&args[2].ty)));
                }
                result.remove(index);
                result
            }
            "slice" => {
                let start = self.library_integer(&args[1], span)?;
                let len = self.library_integer(&args[2], span)?;
                if start < 0
                    || len < 0
                    || start as u64 > xs.len() as u64
                    || len as u64 > (xs.len() - start as usize) as u64
                {
                    return Err(bounds());
                }
                xs[start as usize..start as usize + len as usize].to_vec()
            }
            "index" => {
                return Ok(list(
                    (0..xs.len()).map(|i| Value::Integer(i.into())).collect(),
                    &Type::Int,
                ))
            }
            "indexOf" | "lastIndexOf" => {
                let mut found = -1i64;
                for (i, v) in xs.iter().enumerate() {
                    self.check(span)?;
                    if v.equal(&args[1].value)
                        .map_err(|m| self.semantic(m, span))?
                    {
                        found = i as i64;
                        if name == "indexOf" {
                            break;
                        }
                    }
                }
                return Ok(TypedValue::plain(Value::Integer(found.into())));
            }
            "concat" => {
                let inner = match element {
                    Type::List(t) => t.unlabel(),
                    Type::Void => &Type::Void,
                    _ => return Err(fail()),
                };
                let mut result = Vec::new();
                for x in xs {
                    self.check(span)?;
                    let Value::List(values) = x else {
                        return Err(fail());
                    };
                    for value in values {
                        self.check(span)?;
                        result.push(value.clone());
                    }
                }
                return Ok(list(result, inner));
            }
            "toSet" | "dup" => {
                let mut result = Vec::new();
                for x in xs {
                    self.check(span)?;
                    if !contains(&result, x).map_err(|m| self.semantic(m, span))? {
                        result.push(x.clone());
                    }
                }
                return Ok(if name == "toSet" {
                    set(result, element)
                } else {
                    list(result, element)
                });
            }
            "headTail" | "pop" => {
                return Ok(TypedValue::tuple(vec![
                    typed(xs.first().ok_or_else(empty)?.clone(), element.clone()),
                    list(xs[1..].to_vec(), element),
                ]))
            }
            "push" => {
                let mut result = vec![args[0].value.clone()];
                result.extend_from_slice(xs);
                return Ok(list(result, &args[0].ty.lub(element)));
            }
            "intercalate" => {
                let Value::String(separator) = &args[0].value else {
                    return Err(fail());
                };
                if !matches!(args[0].ty.unlabel(), Type::Str) {
                    return Err(fail());
                }
                let mut result = String::new();
                for (i, x) in xs.iter().enumerate() {
                    self.check(span)?;
                    if i > 0 {
                        result.push_str(separator);
                    }
                    match x {
                        Value::String(s) => result.push_str(s),
                        v => result.push_str(&v.display()),
                    }
                }
                return Ok(TypedValue::plain(Value::String(result)));
            }
            "intersperse" => {
                let mut result = Vec::new();
                for (i, x) in xs.iter().enumerate() {
                    self.check(span)?;
                    if i > 0 {
                        result.push(args[0].value.clone());
                    }
                    result.push(x.clone());
                }
                return Ok(list(result, &element.lub(&args[0].ty)));
            }
            "distribution" => {
                let mut result: Vec<(Value, Value)> = Vec::new();
                for x in xs {
                    self.check(span)?;
                    if let Some(i) = map_find(&result, x).map_err(|m| self.semantic(m, span))? {
                        let Value::Integer(n) = &mut result[i].1 else {
                            unreachable!()
                        };
                        *n += 1;
                    } else {
                        result.push((x.clone(), Value::Integer(1.into())));
                    }
                }
                return Ok(map(
                    result,
                    &Type::Label(Box::new(element.clone()), "element".into()),
                    &Type::Label(Box::new(Type::Int), "occurs".into()),
                ));
            }
            "split" => {
                return Ok(TypedValue::tuple(vec![
                    list(xs[..xs.len() / 2].to_vec(), element),
                    list(xs[xs.len() / 2..].to_vec(), element),
                ]))
            }
            "mapper" => return self.map_elements(xs, element, &args[1], false, span),
            "reducer" => return self.reduce_elements(xs, element, &args[1], &args[2], span),
            "min" | "max" | "sum" | "sort" => {
                return self.ordered_elements(name, xs, element, false, span)
            }
            _ => return Err(fail()),
        };
        Ok(list(result, element))
    }
    fn map_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        xs: &[(Value, Value)],
        key: &Type,
        value: &Type,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported Map signature.",
            )
        };
        let arity = match name {
            "delete" | "domainR" | "domainX" | "rangeR" | "rangeX" => 2,
            "mapper" => 3,
            _ => 1,
        };
        if args.len() != arity {
            return Err(fail());
        }
        match name {
            "delete" => {
                let mut result = xs.to_vec();
                if let Some(i) = map_find(xs, &args[1].value).map_err(|m| self.semantic(m, span))? {
                    result.remove(i);
                }
                Ok(map(result, &key.lub(&args[1].ty), value))
            }
            "domain" | "range" => {
                let mut result = Vec::new();
                for (k, v) in xs {
                    self.check(span)?;
                    let x = if name == "domain" { k } else { v };
                    if !contains(&result, x).map_err(|m| self.semantic(m, span))? {
                        result.push(x.clone());
                    }
                }
                Ok(set(result, if name == "domain" { key } else { value }))
            }
            "domainR" | "domainX" | "rangeR" | "rangeX" => {
                let (Value::Set(selected), Type::Set(t)) = (&args[1].value, args[1].ty.unlabel())
                else {
                    return Err(fail());
                };
                let mut result = Vec::new();
                for (k, v) in xs {
                    self.check(span)?;
                    let x = if name.starts_with("domain") { k } else { v };
                    if contains(selected, x).map_err(|m| self.semantic(m, span))?
                        != name.ends_with('X')
                    {
                        result.push((k.clone(), v.clone()));
                    }
                }
                let (k, v) = if name.starts_with("domain") {
                    (key.lub(t), value.clone())
                } else {
                    (key.clone(), value.lub(t))
                };
                Ok(map(result, &k, &v))
            }
            "invert" | "invertUnique" => {
                let mut result: Vec<(Value, Value)> = Vec::new();
                for (k, v) in xs {
                    self.check(span)?;
                    if let Some(i) = map_find(&result, v).map_err(|m| self.semantic(m, span))? {
                        if name == "invertUnique" {
                            return Err(self.error(
                                span,
                                "MultipleKey",
                                "The map values are not unique.",
                            ));
                        }
                        let Value::Set(keys) = &mut result[i].1 else {
                            unreachable!()
                        };
                        keys.push(k.clone());
                    } else {
                        result.push((
                            v.clone(),
                            if name == "invert" {
                                Value::Set(vec![k.clone()].into())
                            } else {
                                k.clone()
                            },
                        ));
                    }
                }
                Ok(map(
                    result,
                    value,
                    &if name == "invert" {
                        Type::Set(Box::new(key.clone()))
                    } else {
                        key.clone()
                    },
                ))
            }
            "toList" => Ok(list(
                xs.iter()
                    .map(|(k, v)| Value::Tuple(vec![k.clone(), v.clone()].into()))
                    .collect(),
                &Type::Tuple(vec![key.clone(), value.clone()]),
            )),
            "mapper" => {
                let k = self.callback_type(&args[1], std::slice::from_ref(key), span)?;
                let v = self.callback_type(&args[2], std::slice::from_ref(value), span)?;
                let mut result = Vec::new();
                for (old_key, old_value) in xs {
                    self.check(span)?;
                    let new_key = self.call(
                        args[1].clone(),
                        vec![typed(old_key.clone(), key.clone())],
                        span,
                    )?;
                    let new_value = self.call(
                        args[2].clone(),
                        vec![typed(old_value.clone(), value.clone())],
                        span,
                    )?;
                    if let Some(i) =
                        map_find(&result, &new_key.value).map_err(|m| self.semantic(m, span))?
                    {
                        result[i].1 = new_value.value;
                    } else {
                        result.push((new_key.value, new_value.value));
                    }
                }
                Ok(map(result, &k, &v))
            }
            _ => Err(fail()),
        }
    }
    fn set_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        xs: &[Value],
        element: &Type,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let arity = match name {
            "mapper" => 2,
            "reducer" => 3,
            _ => 1,
        };
        if args.len() != arity {
            return Err(self.error(
                span,
                "CallFailed",
                "The arguments do not match a supported Set signature.",
            ));
        }
        match name {
            "getOneFrom" => self.random_collection_element(xs, element, "EmptySet", span),
            // Prelude.takeOneFrom removes a random element. Set.rsc takeFirstFrom matches
            // {&T f, *&T r}, which binds the first element in iteration order.
            "takeOneFrom" | "takeFirstFrom" => {
                if xs.is_empty() {
                    return Err(self.runtime_error(span, "EmptySet", "The set is empty.", vec![]));
                }
                let index = if name == "takeFirstFrom" {
                    0
                } else {
                    crate::entropy::random_index(xs.len()).map_err(|message| {
                        self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
                    })?
                };
                let mut rest = xs.to_vec();
                let pick = rest.remove(index);
                Ok(typed(
                    Value::Tuple(vec![pick, Value::Set(rest.into())].into()),
                    Type::Tuple(vec![element.clone(), Type::Set(Box::new(element.clone()))]),
                ))
            }
            "getFirstFrom" => xs
                .first()
                .cloned()
                .map(|value| typed(value, element.clone()))
                .ok_or_else(|| self.runtime_error(span, "EmptySet", "The set is empty.", vec![])),
            "toList" => Ok(list(xs.to_vec(), element)),
            "union" => {
                let inner = match element {
                    Type::Set(t) => t.unlabel(),
                    Type::Void => &Type::Void,
                    _ => {
                        return Err(self.error(span, "CallFailed", "Union requires a set of sets."))
                    }
                };
                let mut result = Vec::new();
                for x in xs {
                    self.check(span)?;
                    let Value::Set(values) = x else {
                        unreachable!()
                    };
                    for value in values {
                        self.check(span)?;
                        if !contains(&result, value).map_err(|m| self.semantic(m, span))? {
                            result.push(value.clone());
                        }
                    }
                }
                Ok(set(result, inner))
            }
            "mapper" => self.map_elements(xs, element, &args[1], true, span),
            "reducer" => self.reduce_elements(xs, element, &args[1], &args[2], span),
            "min" | "max" | "sum" | "sort" => self.ordered_elements(name, xs, element, true, span),
            _ => Err(self.error(span, "CallFailed", "This Set signature is not supported.")),
        }
    }
    pub(super) fn callback_type(
        &self,
        function: &TypedValue,
        parameters: &[Type],
        span: Span,
    ) -> Result<Type, ExecutionError> {
        if let Type::Function(result, _) = function.ty.unlabel() {
            let expected = Type::Function(result.clone(), parameters.to_vec());
            if function.ty.is_subtype_of(&expected) && !matches!(result.unlabel(), Type::Void) {
                return Ok(*result.clone());
            }
        }
        Err(self.error(
            span,
            "CallFailed",
            "The callback type does not match the collection element type.",
        ))
    }
    fn map_elements(
        &mut self,
        xs: &[Value],
        element: &Type,
        function: &TypedValue,
        is_set: bool,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let result_type = self.callback_type(function, std::slice::from_ref(element), span)?;
        let mut values = Vec::new();
        for x in xs {
            self.check(span)?;
            let v = self.call(
                function.clone(),
                vec![typed(x.clone(), element.clone())],
                span,
            )?;
            if !is_set || !contains(&values, &v.value).map_err(|m| self.semantic(m, span))? {
                values.push(v.value);
            }
        }
        Ok(if is_set {
            set(values, &result_type)
        } else {
            list(values, &result_type)
        })
    }
    fn reduce_elements(
        &mut self,
        xs: &[Value],
        element: &Type,
        function: &TypedValue,
        unit: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let joined = element.lub(&unit.ty);
        let result_type = self.callback_type(function, &[joined.clone(), joined.clone()], span)?;
        if !result_type.is_subtype_of(&joined) {
            return Err(self.error(
                span,
                "CallFailed",
                "The reducer result type does not match the element type.",
            ));
        }
        let mut result = typed(unit.value.clone(), joined.clone());
        for x in xs {
            self.check(span)?;
            result = self.call(
                function.clone(),
                vec![result, typed(x.clone(), joined.clone())],
                span,
            )?;
        }
        Ok(typed(result.value, joined))
    }
    fn ordered_elements(
        &mut self,
        name: &str,
        xs: &[Value],
        element: &Type,
        is_set: bool,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if name == "sum" && !matches!(element, Type::Int | Type::Void) {
            return Err(self.error(
                span,
                "CallFailed",
                "The sum argument must contain supported numbers.",
            ));
        }
        // List.rsc sort(lst) = sort(lst, bool (&T a, &T b) { return a < b; }). The closure
        // parameters have the element type. With element type value, ValueResult compares
        // only comparable runtime types and gives false for the others.
        let value_elements = matches!(element.unlabel(), Type::Value);
        let less = |this: &Self, x: &Value, y: &Value| -> Result<bool, ExecutionError> {
            if value_elements && !crate::ordering::comparable(x, y) {
                return Ok(false);
            }
            this.ordered_comparison("<", x, y, span)
        };
        if name == "sort" {
            let mut values = xs.to_vec();
            // Keep linear work for an already ordered collection.
            let mut ordered = true;
            for pair in values.windows(2) {
                self.check(span)?;
                if less(self, &pair[1], &pair[0])? {
                    ordered = false;
                    break;
                }
            }
            if !ordered {
                // Choose the left value on equality to preserve stable ordering.
                let mut next = Vec::with_capacity(values.len());
                let mut width: usize = 1;
                while width < values.len() {
                    next.clear();
                    for start in (0..values.len()).step_by(width.saturating_mul(2)) {
                        let middle = start.saturating_add(width).min(values.len());
                        let end = middle.saturating_add(width).min(values.len());
                        let (mut i, mut j) = (start, middle);
                        while i < middle || j < end {
                            self.check(span)?;
                            let take_right = if i == middle {
                                true
                            } else if j == end {
                                false
                            } else {
                                less(self, &values[j], &values[i])?
                            };
                            if take_right {
                                next.push(values[j].clone());
                                j += 1;
                            } else {
                                next.push(values[i].clone());
                                i += 1;
                            }
                        }
                    }
                    std::mem::swap(&mut values, &mut next);
                    width = width.saturating_mul(2);
                }
            }
            return Ok(list(values, element));
        }
        let Some(first) = xs.first() else {
            return Err(self.error(
                span,
                if is_set && name == "sum" {
                    "ArithmeticException"
                } else if is_set {
                    "EmptySet"
                } else {
                    "EmptyList"
                },
                "The collection is empty.",
            ));
        };
        let mut result = first.clone();
        for x in &xs[1..] {
            self.check(span)?;
            if name == "sum" {
                result = self.binary("+", result, x.clone(), span)?;
            } else if if name == "min" {
                less(self, x, &result)?
            } else {
                less(self, &result, x)?
            } {
                result = x.clone();
            }
        }
        Ok(typed(result, element.clone()))
    }
}
