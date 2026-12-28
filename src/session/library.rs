//! Selected collection library operations. Reference: List.rsc, Set.rsc, Map.rsc, and Prelude.java.

use super::*;
use crate::standard_library::{contains as is_linked, require};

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
    "toRel",
    "toString",
    "itoString",
    "permutations",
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
    "getOneFrom",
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
    "toRel",
    "toString",
    "itoString",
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
    "toString",
    "itoString",
    "union",
    "mapper",
    "reducer",
    "min",
    "max",
    "sum",
    "sort",
];
pub(super) const TYPE_FUNCTIONS: &[&str] = &[
    "typeOf",
    "typeCast",
    "subtype",
    "eq",
    "lub",
    "glb",
    "intersects",
    "comparable",
    "equivalent",
    "make",
];
fn exports(module: &str, name: &str) -> bool {
    match module {
        "List" => LIST.contains(&name) || super::collection_extras::exports(module, name),
        "Map" => MAP.contains(&name),
        "Set" => SET.contains(&name) || super::collection_extras::exports(module, name),
        "String" | "Boolean" | "Node" => super::string_library::exports(module, name),
        "IO" => {
            ["print", "println", "iprintToString", "md5Hash"].contains(&name)
                || super::io_library::exports(name)
        }
        "ValueIO" => super::value_io::exports(name),
        "Content" => super::content::exports(name),
        "util::Webserver" => super::content::exports(name) || matches!(name, "serve" | "shutdown"),
        "util::Math" => super::math_library::exports(name),
        "Type" => TYPE_FUNCTIONS.contains(&name),
        "ParseTree" => super::parse_tree::FUNCTIONS.contains(&name),
        "lang::json::IO" => ["parseJSON", "asJSON", "writeJSON", "readJSON"].contains(&name),
        _ => false,
    }
}
// ParseTree.rsc extends List and Type. Its direct and inherited imports
// are also visible through the ParseTree qualifier.
fn parse_tree_libraries(qualified: bool) -> &'static [&'static str] {
    if qualified {
        &["List", "Type", "Map", "IO", "Node", "Set"]
    } else {
        &["List", "Type"]
    }
}

pub(super) fn module_available(
    module: &str,
    qualification: Option<&str>,
    imports: &BTreeSet<String>,
) -> bool {
    if let Some(qualifier) = qualification {
        imports.contains(qualifier)
            && (module == qualifier
                || qualifier == "ParseTree" && parse_tree_libraries(true).contains(&module))
    } else {
        imports.contains(module)
            || imports.contains("ParseTree") && parse_tree_libraries(false).contains(&module)
    }
}

pub(super) fn available(name: &str, imports: &BTreeSet<String>) -> bool {
    let (qualification, name) = crate::scopes::qualification(name);
    let exports_in_scope = |module: &str| {
        exports(module, name)
            || module == "ParseTree"
                && parse_tree_libraries(qualification.is_some())
                    .iter()
                    .any(|base| exports(base, name))
    };
    if let Some(qualifier) = qualification {
        imports.contains(qualifier) && exports_in_scope(qualifier)
    } else {
        imports.iter().any(|module| exports_in_scope(module))
    }
}
fn typed(value: Value, ty: Type) -> TypedValue {
    TypedValue { value, ty }
}
fn list(values: impl Into<Shared<crate::entries::Elements>>, element: &Type) -> TypedValue {
    typed(
        Value::List(values.into()),
        Type::List(Shared::from(element.clone())),
    )
}
fn set(values: impl Into<Shared<crate::entries::Elements>>, element: &Type) -> TypedValue {
    typed(
        Value::Set(values.into()),
        Type::Set(Shared::from(element.clone())),
    )
}
fn map(values: impl Into<Shared<crate::entries::Entries>>, key: &Type, value: &Type) -> TypedValue {
    typed(
        Value::Map(values.into()),
        Type::Map(Shared::from(key.clone()), Shared::from(value.clone())),
    )
}
impl Evaluator<'_> {
    fn random_collection_index(
        &self,
        length: usize,
        empty: &str,
        span: Span,
    ) -> Result<usize, ExecutionError> {
        if length == 0 {
            return Err(self.runtime_error(span, empty, "The collection is empty.", vec![]));
        }
        crate::entropy::random_index(length).map_err(|message| {
            self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
        })
    }

    /// The build did not select this function (`RASCAL_LIBRARY`).
    #[cold]
    pub(super) fn not_linked(&self, module: &str, name: &str, span: Span) -> ExecutionError {
        self.error(
            span,
            "NotLinked",
            format!("This executable does not contain {module}::{name}."),
        )
    }

    /// `size` of a list, a set, or a map. No other native function has this name for these
    /// arguments. None: `call_builtin` finds the result or the error.
    pub(super) fn collection_size(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let [collection] = args else { return None };
        let (module, size) = match (&collection.value, collection.ty.unlabel()) {
            (Value::List(items), Type::List(_)) => ("List", items.len()),
            (Value::Set(items), Type::Set(_)) => ("Set", items.len()),
            (Value::Map(entries), Type::Map(..)) => ("Map", entries.len()),
            _ => return None,
        };
        module_available(module, None, &self.session.imports).then(|| {
            self.check(span)?;
            match module {
                "List" => require!(self, "List", "size", span),
                "Set" => require!(self, "Set", "size", span),
                _ => require!(self, "Map", "size", span),
            }
            Ok(TypedValue::plain(Value::Integer(size.into())))
        })
    }
    pub(super) fn library_call(
        &mut self,
        name: &str,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check(span)?;
        let (qualification, name) = crate::scopes::qualification(name);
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
        if let Some(result) = self.type_library_call(qualification, name, &args, span) {
            return result;
        }
        if let Some(result) = self.math_call(qualification, name, &args, span) {
            return result;
        }
        if name == "implode" && matches!(qualification, None | Some("ParseTree")) {
            require!(self, "ParseTree", "implode", span);
            return self.implode(&args, span);
        }
        if name == "printSymbol" && matches!(qualification, None | Some("ParseTree")) {
            require!(self, "ParseTree", "printSymbol", span);
            let [symbol, layout] = args.as_slice() else {
                return Err(fail());
            };
            let Value::Boolean(with_layout) = layout.value else {
                return Err(fail());
            };
            if !symbol.value.matches(&Type::Named("Symbol".into())) {
                return Err(fail());
            }
            return Ok(TypedValue::plain(Value::String(
                crate::grammar_values::print_symbol(&symbol.value, with_layout),
            )));
        }
        let Some(first) = args.first() else {
            // Boolean::arbBool has no parameters.
            if let Some(result) = self.text_library(qualification, name, &args, span) {
                return result;
            }
            return Err(fail());
        };
        if name == "md5Hash" {
            require!(self, "IO", "md5Hash", span);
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
            require!(self, "IO", "iprintToString", span);
            if args.len() != 1 || matches!(first.value, Value::Void | Value::Uninitialized) {
                return Err(fail());
            }
            return Ok(TypedValue {
                value: Value::String(first.value.indented_display()),
                ty: Type::Str,
            });
        }
        if matches!(name, "print" | "println") {
            require!(self, "IO", name, span);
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
        if name == "upTill" && module_available("List", qualification, &self.session.imports) {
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
        if !module_available(module, qualification, &self.session.imports) || !exports(module, name)
        {
            return Err(fail());
        }
        if !is_linked(module, name) {
            return Err(self.not_linked(module, name, span));
        }
        if let Some(result) = self.collection_extra(module, name, &args, span) {
            return result;
        }
        if matches!(name, "toString" | "itoString") {
            if args.len() != 1 {
                return Err(fail());
            }
            let text = self.format_text_value(&first.value, name == "itoString", span)?;
            return Ok(TypedValue::plain(Value::String(text)));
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
                require!(self, "List", name, span);
                self.list_library(name, &args, xs, element.unlabel(), span)
            }
            (Value::Set(xs), Type::Set(element)) => {
                require!(self, "Set", name, span);
                self.set_library(name, &args, xs, element.unlabel(), span)
            }
            (Value::Map(xs), Type::Map(k, v)) => {
                require!(self, "Map", name, span);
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
        let bounds = |index: Value| {
            self.runtime_error(
                span,
                "IndexOutOfBounds",
                "The index is outside the list.",
                vec![index],
            )
        };
        let result = match name {
            "getOneFrom" | "takeOneFrom" => {
                let index = self.random_collection_index(xs.len(), "EmptyList", span)?;
                let picked = typed(xs[index].clone(), element.clone());
                if name == "getOneFrom" {
                    return Ok(picked);
                }
                let mut rest = Vec::with_capacity(xs.len() - 1);
                rest.extend_from_slice(&xs[..index]);
                rest.extend_from_slice(&xs[index + 1..]);
                return Ok(TypedValue::tuple(vec![picked, list(rest, element)]));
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
                    let offset = if name == "head" { 1 } else { xs.len() };
                    return Err(bounds(Value::Integer((BigInt::from(n) - offset).into())));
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
                            .collect::<Vec<_>>(),
                        element,
                    ));
                }
                if index < 0
                    || index as u64 > xs.len() as u64
                    || (index as usize == xs.len() && name != "insertAt")
                {
                    return Err(bounds(args[1].value.clone()));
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
                    return Err(bounds(Value::Integer((BigInt::from(start) + len).into())));
                }
                xs[start as usize..start as usize + len as usize].to_vec()
            }
            "index" => {
                return Ok(list(
                    (0..xs.len())
                        .map(|i| Value::Integer(i.into()))
                        .collect::<Vec<_>>(),
                    &Type::Int,
                ));
            }
            "toRel" => {
                let mut pairs = crate::entries::Elements::default();
                for pair in xs.windows(2) {
                    self.check(span)?;
                    let pair = Value::Tuple(pair.to_vec().into());
                    if !pairs.holds(&pair).map_err(|m| self.semantic(m, span))? {
                        pairs.push_new(pair);
                    }
                }
                return Ok(set(
                    pairs,
                    &Type::Tuple(vec![element.clone(), element.clone()].into()),
                ));
            }
            "permutations" => {
                let values = self.list_permutations(xs, span)?;
                return Ok(set(values, &Type::List(Shared::from(element.clone()))));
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
                let mut result = crate::entries::Elements::default();
                for x in xs {
                    self.check(span)?;
                    if !result.holds(x).map_err(|m| self.semantic(m, span))? {
                        result.push_new(x.clone());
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
                ]));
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
                let mut result = crate::entries::Entries::default();
                for x in xs {
                    self.check(span)?;
                    if let Some(i) = result.find(x).map_err(|m| self.semantic(m, span))? {
                        let Value::Integer(n) = result.value_mut(i) else {
                            unreachable!()
                        };
                        *n = &*n + &1.into();
                    } else {
                        result.push_new((x.clone(), Value::Integer(1.into())));
                    }
                }
                return Ok(map(
                    result,
                    &Type::Label(Shared::from(element.clone()), "element".into()),
                    &Type::Label(Shared::from(Type::Int), "occurs".into()),
                ));
            }
            "split" => {
                return Ok(TypedValue::tuple(vec![
                    list(xs[..xs.len() / 2].to_vec(), element),
                    list(xs[xs.len() / 2..].to_vec(), element),
                ]));
            }
            "mapper" => return self.map_elements(xs, element, &args[1], false, span),
            "reducer" => return self.reduce_elements(xs, element, &args[1], &args[2], span),
            "min" | "max" | "sum" | "sort" => {
                return self.ordered_elements(name, xs, element, false, span);
            }
            _ => return Err(fail()),
        };
        Ok(list(result, element))
    }

    fn list_permutations(&self, xs: &[Value], span: Span) -> Result<Vec<Value>, ExecutionError> {
        let mut distinct: Vec<&Value> = Vec::new();
        let mut order = Vec::with_capacity(xs.len());
        for value in xs {
            let mut matching_index = None;
            for (index, previous) in distinct.iter().enumerate() {
                self.check(span)?;
                if previous.equal(value).map_err(|m| self.semantic(m, span))? {
                    matching_index = Some(index);
                    break;
                }
            }
            let index = matching_index.unwrap_or(distinct.len());
            if matching_index.is_none() {
                distinct.push(value);
            }
            order.push(index);
        }
        order.sort_unstable();
        let mut result = Vec::new();
        loop {
            self.check(span)?;
            result.push(Value::List(
                order.iter().map(|&index| distinct[index].clone()).collect(),
            ));
            // Advance to the next distinct permutation of the element indexes.
            let Some(pivot) = order.windows(2).rposition(|pair| pair[0] < pair[1]) else {
                return Ok(result);
            };
            let successor = order
                .iter()
                .rposition(|&index| index > order[pivot])
                .unwrap();
            order.swap(pivot, successor);
            order[pivot + 1..].reverse();
        }
    }
    fn map_library(
        &mut self,
        name: &str,
        args: &[TypedValue],
        xs: &crate::entries::Entries,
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
            "getOneFrom" => {
                let index = self.random_collection_index(xs.len(), "EmptyMap", span)?;
                Ok(typed(xs[index].0.clone(), key.clone()))
            }
            "delete" => {
                let mut result = xs.to_vec();
                if let Some(i) = xs
                    .find(&args[1].value)
                    .map_err(|m| self.semantic(m, span))?
                {
                    result.remove(i);
                }
                Ok(map(result, &key.lub(&args[1].ty), value))
            }
            "domain" | "range" => {
                let mut result = crate::entries::Elements::default();
                for (k, v) in xs {
                    self.check(span)?;
                    let x = if name == "domain" { k } else { v };
                    if !result.holds(x).map_err(|m| self.semantic(m, span))? {
                        result.push_new(x.clone());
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
                    if selected.holds(x).map_err(|m| self.semantic(m, span))? != name.ends_with('X')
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
                let mut result = crate::entries::Entries::default();
                for (k, v) in xs {
                    self.check(span)?;
                    if let Some(i) = result.find(v).map_err(|m| self.semantic(m, span))? {
                        if name == "invertUnique" {
                            return Err(self.runtime_error(
                                span,
                                "MultipleKey",
                                "The map values are not unique.",
                                vec![v.clone(), k.clone(), result[i].1.clone()],
                            ));
                        }
                        let Value::Set(keys) = result.value_mut(i) else {
                            unreachable!()
                        };
                        keys.push(k.clone());
                    } else {
                        result.push_new((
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
                        Type::Set(Shared::from(key.clone()))
                    } else {
                        key.clone()
                    },
                ))
            }
            "toList" => Ok(list(
                xs.iter()
                    .map(|(k, v)| Value::Tuple(vec![k.clone(), v.clone()].into()))
                    .collect::<Vec<_>>(),
                &Type::Tuple(vec![key.clone(), value.clone()].into()),
            )),
            "toRel" => {
                let value_type = match value.unlabel() {
                    Type::Set(element) | Type::List(element) => element.as_ref(),
                    _ => value,
                };
                let flatten = matches!(value.unlabel(), Type::Set(_) | Type::List(_));
                let mut pairs = Vec::new();
                for (key, value) in xs {
                    let start = pairs.len();
                    let values = match value {
                        Value::List(items) | Value::Set(items) if flatten => items.as_slice(),
                        _ => std::slice::from_ref(value),
                    };
                    for value in values {
                        self.check(span)?;
                        let pair = Value::Tuple(vec![key.clone(), value.clone()].into());
                        if !contains(&pairs[start..], &pair).map_err(|m| self.semantic(m, span))? {
                            pairs.push(pair);
                        }
                    }
                }
                Ok(set(
                    pairs,
                    &Type::Tuple(vec![key.clone(), value_type.clone()].into()),
                ))
            }
            "mapper" => {
                let k = self.callback_type(&args[1], std::slice::from_ref(key), span)?;
                let v = self.callback_type(&args[2], std::slice::from_ref(value), span)?;
                let mut result = crate::entries::Entries::default();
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
                    if let Some(i) = result
                        .find(&new_key.value)
                        .map_err(|m| self.semantic(m, span))?
                    {
                        *result.value_mut(i) = new_value.value;
                    } else {
                        result.push_new((new_key.value, new_value.value));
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
            // Set.rsc takeFirstFrom matches {&T f, *&T r}, which binds the first element in iteration order.
            "getOneFrom" | "takeOneFrom" | "takeFirstFrom" => {
                let index = if name == "takeFirstFrom" && !xs.is_empty() {
                    0
                } else {
                    self.random_collection_index(xs.len(), "EmptySet", span)?
                };
                let picked = typed(xs[index].clone(), element.clone());
                if name == "getOneFrom" {
                    return Ok(picked);
                }
                let mut rest = xs.to_vec();
                rest.remove(index);
                Ok(TypedValue::tuple(vec![picked, set(rest, element)]))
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
                        return Err(self.error(
                            span,
                            "CallFailed",
                            "Union requires a set of sets.",
                        ));
                    }
                };
                let mut result = crate::entries::Elements::default();
                for x in xs {
                    self.check(span)?;
                    let Value::Set(values) = x else {
                        unreachable!()
                    };
                    for value in values {
                        self.check(span)?;
                        if !result.holds(value).map_err(|m| self.semantic(m, span))? {
                            result.push_new(value.clone());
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
            let expected = Type::Function(result.clone(), parameters.to_vec().into());
            if function.ty.is_subtype_of(&expected) && !matches!(result.unlabel(), Type::Void) {
                return Ok((**result).clone());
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
        let mut values = crate::entries::Elements::default();
        for x in xs {
            self.check(span)?;
            let v = self.call(
                function.clone(),
                vec![typed(x.clone(), element.clone())],
                span,
            )?;
            if !is_set || !values.holds(&v.value).map_err(|m| self.semantic(m, span))? {
                values.push_new(v.value);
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

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// The lines for the file of `RASCAL_LIBRARY`, for an executable that contains these modules.
    pub fn library_functions(sources: &[ModuleSource]) -> Result<BTreeSet<String>, Diagnostic> {
        let parser = crate::command::CommandParser::new();
        let modules = sources
            .iter()
            .map(|source| parser.parse_module(&source.source, &source.code, &|| false))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::module_library_functions(&modules))
    }

    /// A program can use a library function only through its name, or through a native
    /// declaration. Each name in the modules selects the functions of the imported modules.
    pub(crate) fn module_library_functions<'a>(
        modules: impl IntoIterator<Item = &'a crate::command::Module>,
    ) -> BTreeSet<String> {
        use crate::command::{Command, FunctionBody};
        use crate::reflective::Reflective;
        use crate::standard_native::NativeBinding;
        fn native(body: &FunctionBody) -> Option<NativeBinding> {
            match body {
                FunctionBody::Memoized { body, .. } => native(body),
                FunctionBody::Native { binding, .. } => Some(*binding),
                _ => None,
            }
        }
        let mut result = BTreeSet::new();
        let mut imports = BTreeSet::new();
        let mut trees = Vec::new();
        let mut parser = false;
        for module in modules {
            parser |= module.bootstrap_parser;
            for (command, _) in &module.declarations {
                match command {
                    Command::Import(name, _) | Command::Extend(name, _) => {
                        imports.insert(name.clone());
                    }
                    Command::Function { name, body, .. } => {
                        if let Some(binding) = native(body) {
                            parser |= binding == NativeBinding::Reflective(Reflective::ParseModule);
                            result.insert(format!("{}::{name}", module.name));
                        }
                    }
                    _ => {}
                }
                // `to_value` rejects the 128-bit syntax hash.
                let text = serde_json::to_string(command).expect("The tree has a JSON form.");
                trees.push(serde_json::from_str(&text).expect("The text is JSON."));
            }
        }
        let mut words = BTreeSet::new();
        let mut constructs = BTreeSet::new();
        for tree in &trees {
            syntax_words(tree, &mut words, &mut constructs);
        }
        if imports.contains("ParseTree") {
            imports.extend(parse_tree_libraries(true).iter().map(|&name| name.into()));
        }
        for module in &imports {
            // Both modules have the same functions.
            let origin = match module.as_str() {
                "util::Webserver" => "Content",
                module => module,
            };
            let names = words.iter().filter(|name| exports(module, name));
            result.extend(names.map(|name| format!("{origin}::{name}")));
        }
        parser |= ["parse", "parser", "firstAmbiguity"]
            .iter()
            .any(|name| result.contains(&format!("ParseTree::{name}")));
        if parser || constructs.contains("Concrete") || constructs.contains("InlineParse") {
            result.insert("runtime::parser".into());
        }
        if constructs.contains("Regex") {
            result.insert("runtime::regex".into());
        }
        if imports.contains("Content") || imports.contains("util::Webserver") {
            result.insert("runtime::content".into());
        }
        // A program can also compute this scheme. It then gets an error at run time.
        if constructs.contains("compressed+") {
            result.insert("runtime::compression".into());
        }
        result
    }
}

/// Collect each word in the names of a syntax tree. A literal text has no names, but it can
/// contain the scheme of a compressed file. `constructs` gets the constructors of the tree.
#[cfg(not(target_arch = "wasm32"))]
fn syntax_words<'a>(
    tree: &'a serde_json::Value,
    words: &mut BTreeSet<&'a str>,
    constructs: &mut BTreeSet<&'a str>,
) {
    use serde_json::Value as Json;
    match tree {
        Json::String(text) => {
            words.extend(text.split(|c: char| !c.is_alphanumeric() && c != '_'));
        }
        Json::Array(items) => {
            for item in items {
                syntax_words(item, words, constructs);
            }
        }
        Json::Object(fields) => {
            for (key, item) in fields {
                match item {
                    Json::String(text) if matches!(key.as_str(), "String" | "Text") => {
                        if text.contains("compressed+") {
                            constructs.insert("compressed+");
                        }
                    }
                    _ => {
                        constructs.insert(key);
                        syntax_words(item, words, constructs);
                    }
                }
            }
        }
        Json::Null | Json::Bool(_) | Json::Number(_) => {}
    }
}
