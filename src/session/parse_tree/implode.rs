//! Convert UPTR trees with the rules in the pinned Prelude.implode.
use super::super::concrete::{
    constructor_name, is_layout, iterative, parts, tree_application, tree_symbol,
};
use super::*;

struct Imploder<'a, 's> {
    evaluator: &'a Evaluator<'s>,
    definitions: &'a [(Value, Value)],
    span: Span,
}

impl Evaluator<'_> {
    pub(in crate::session) fn implode(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = || {
            self.error(
                span,
                "CallFailed",
                "implode requires a reified type and a tree.",
            )
        };
        let [reified, tree] = args else {
            return Err(fail());
        };
        let Some([symbol, Value::Map(definitions)]) = parts(&reified.value, "type", "type") else {
            return Err(fail());
        };
        if !matches!(&tree.value, Value::Data { datatype, .. } if datatype == "Tree") {
            return Err(fail());
        }
        let expected = crate::reification::symbol_type(symbol)
            .map_err(|message| self.semantic(message, span))?;
        let imploder = Imploder {
            evaluator: self,
            definitions,
            span,
        };
        let mut value = imploder.convert(&tree.value, &expected, false, 0)?;
        if expected == Type::Node
            && matches!(&value, Value::List(_))
            && tree_symbol(&tree.value)
                .is_some_and(|s| is_symbol(s, "opt") || iterative(s).is_some())
        {
            value = Value::Node {
                name: String::new(),
                children: vec![value].into(),
                keywords: BTreeMap::new().into(),
            };
        }
        if expected == Type::Node && !value.matches(&Type::Node) {
            return Err(imploder.unsupported("The tree does not implode to a node."));
        }
        let ty = match reified.ty.unlabel() {
            Type::Applied(name, types) if name == "type" && types.len() == 1 => types[0].clone(),
            _ => expected,
        };
        Ok(TypedValue { ty, value })
    }
}

fn is_symbol(value: &Value, name: &str) -> bool {
    parts(value, "Symbol", name).is_some()
}

fn is_literal(tree: &Value) -> bool {
    tree_symbol(tree).is_some_and(|s| is_symbol(s, "lit") || is_symbol(s, "cilit"))
}

fn keywords_mut(value: &mut Value) -> Option<&mut crate::keywords::Keywords> {
    match value {
        Value::Node { keywords, .. } | Value::Data { keywords, .. } => Some(keywords),
        _ => None,
    }
}

impl Imploder<'_, '_> {
    fn illegal(&self, tree: &Value, message: impl Into<String>) -> ExecutionError {
        let message = message.into();
        self.evaluator.runtime_error(
            self.span,
            "IllegalArgument",
            &message,
            vec![tree.clone(), Value::String(message.clone())],
        )
    }

    fn unsupported(&self, message: &str) -> ExecutionError {
        self.evaluator
            .error(self.span, "UnsupportedOperation", message)
    }

    fn yield_text(&self, tree: &Value) -> Result<String, ExecutionError> {
        let text = tree.tree_yield();
        self.evaluator.check(self.span)?;
        text.ok_or_else(|| self.unsupported("The tree has no text yield."))
    }

    fn convert(
        &self,
        tree: &Value,
        ty: &Type,
        splice: bool,
        depth: usize,
    ) -> Result<Value, ExecutionError> {
        self.evaluator.check(self.span)?;
        if depth > 96 {
            return Err(self.evaluator.error(
                self.span,
                "ResourceLimit",
                "The implosion depth limit was exceeded.",
            ));
        }
        let ty = ty.unlabel();
        if *ty == Type::Str && !splice {
            return self.yield_text(tree).map(Value::String);
        }

        if let Some([Value::Set(alternatives)]) = parts(tree, "Tree", "amb") {
            let Type::Set(element) = ty else {
                return Err(self.illegal(
                    tree,
                    format!("Ambiguous node should match with set and not {}", ty.name()),
                ));
            };
            return self.sequence(alternatives.iter(), element, true, depth);
        }
        let Some((production, children)) = tree_application(tree) else {
            return Err(self.illegal(tree, format!("Cannot find a constructor for {}", ty.name())));
        };
        let symbol = tree_symbol(tree)
            .ok_or_else(|| self.unsupported("The tree has no production symbol."))?;
        let untyped = matches!(ty, Type::Node | Type::Value);
        if is_symbol(symbol, "start") {
            let [before, child, after] = children else {
                return Err(self.unsupported("The start tree must have three children."));
            };
            let mut value = self.convert(child, ty, splice, depth + 1)?;
            // The JVM applies the outer comments only to untyped nodes.
            if let Value::Node {
                children, keywords, ..
            } = &mut value
            {
                let mut comments = BTreeMap::new();
                self.insert_comments(&mut comments, -1, before)?;
                if let Some(Value::Map(inner)) = keywords.get("comments") {
                    for (key, value) in inner.iter() {
                        if let Value::Integer(key) = key {
                            use num_traits::ToPrimitive;
                            if let Some(key) = key.to_i64() {
                                comments.insert(key, value.clone());
                            }
                        }
                    }
                }
                self.insert_comments(&mut comments, children.len() as i64, after)?;
                keywords.insert("comments".into(), comments_value(comments));
            }
            return Ok(value);
        }

        let name = constructor_name(tree).map(|name| name.replace('\\', ""));
        if is_symbol(symbol, "lex") {
            return self.lexical(tree, ty, name.as_deref(), depth);
        }
        if let Some((_, step)) = iterative(symbol) {
            let (element, set) = match ty {
                _ if splice || untyped => (ty, false),
                Type::List(t) => (&**t, false),
                Type::Set(t) => (&**t, true),
                _ => {
                    return Err(self.illegal(tree, format!("Cannot match list with {}", ty.name())))
                }
            };
            return self.sequence(children.iter().step_by(step.max(2)), element, set, depth);
        }
        if is_symbol(symbol, "opt") {
            let element = match ty {
                Type::Bool => return Ok(Value::Boolean(!children.is_empty())),
                Type::List(t) => &**t,
                _ if untyped => ty,
                _ => {
                    return Err(self.illegal(
                        tree,
                        format!("Optional should match with a list and not {}", ty.name()),
                    ))
                }
            };
            let Some(child) = children.iter().step_by(2).find(|child| !is_literal(child)) else {
                return Ok(Value::List(vec![].into()));
            };
            return Ok(match self.convert(child, element, true, depth + 1)? {
                list @ Value::List(_) => list,
                value => Value::List(vec![value].into()),
            });
        }

        let bracket = attributes(production)
            .iter()
            .any(|a| parts(a, "Attr", "bracket").is_some());
        if bracket {
            let child = children
                .iter()
                .step_by(2)
                .find(|child| !is_literal(child))
                .ok_or_else(|| self.unsupported("The bracket tree has no argument."))?;
            return self.convert(child, ty, false, depth + 1);
        }

        let mut args = Vec::new();
        let mut comments = BTreeMap::new();
        let mut layout_index = 0;
        for child in children {
            self.evaluator.check(self.span)?;
            if is_layout(child) {
                if name.is_some() {
                    self.insert_comments(&mut comments, layout_index, child)?;
                }
                layout_index += 1;
            } else if !is_literal(child)
                && !tree_symbol(child).is_some_and(|s| is_symbol(s, "empty"))
            {
                args.push(child);
            }
        }
        if let Some(name) = name {
            let result = if untyped {
                let children = self.arguments(&args, std::iter::repeat(ty), depth)?;
                Value::Node {
                    name,
                    children: children.into(),
                    keywords: BTreeMap::new().into(),
                }
            } else {
                self.constructor(tree, ty, &name, &args, None, depth)?
            };
            return self.metadata(tree, result, Some(comments));
        }
        if let [child] = args.as_slice() {
            return self.convert(child, ty, splice, depth + 1);
        }
        let values = match ty {
            _ if untyped => self.arguments(&args, std::iter::repeat(ty), depth)?,
            Type::Tuple(fields) if fields.len() == args.len() => {
                self.arguments(&args, fields.iter(), depth)?
            }
            Type::Tuple(fields) => {
                let message = format!(
                    "Expected {} arguments, but received {}.",
                    fields.len(),
                    args.len()
                );
                return Err(self.evaluator.runtime_error(
                    self.span,
                    "ArityMismatch",
                    message,
                    vec![
                        Value::Integer(fields.len().into()),
                        Value::Integer(args.len().into()),
                    ],
                ));
            }
            _ => {
                return Err(self.illegal(
                    tree,
                    format!("Constructor does not match with {}", ty.name()),
                ))
            }
        };
        Ok(Value::Tuple(values.into()))
    }

    fn sequence<'a>(
        &self,
        elements: impl Iterator<Item = &'a Value>,
        ty: &Type,
        set: bool,
        depth: usize,
    ) -> Result<Value, ExecutionError> {
        let mut values = Vec::new();
        for element in elements {
            let value = self.convert(element, ty, false, depth + 1)?;
            if !set
                || !crate::collections::checked_contains(&values, &value, self.evaluator.interrupt)
                    .map_err(|error| self.evaluator.error(self.span, error.kind, error.message))?
            {
                values.push(value);
            }
        }
        Ok(if set {
            Value::Set(values.into())
        } else {
            Value::List(values.into())
        })
    }

    fn arguments<'a>(
        &self,
        children: &[&Value],
        types: impl Iterator<Item = &'a Type>,
        depth: usize,
    ) -> Result<Vec<Value>, ExecutionError> {
        children
            .iter()
            .zip(types)
            .map(|(child, ty)| self.convert(child, ty, false, depth + 1))
            .collect()
    }

    fn lexical(
        &self,
        tree: &Value,
        ty: &Type,
        name: Option<&str>,
        depth: usize,
    ) -> Result<Value, ExecutionError> {
        let text = self.yield_text(tree)?;
        if let Some(name) = name {
            if matches!(ty, Type::Node | Type::Value) {
                return Ok(Value::Node {
                    name: name.into(),
                    children: vec![Value::String(text)].into(),
                    keywords: BTreeMap::new().into(),
                });
            }
            let value = self.constructor(tree, ty, name, &[], Some(text), depth)?;
            return self.metadata(tree, value, None);
        }
        if matches!(ty, Type::Int | Type::Real) && !text.is_ascii() {
            return Err(self.unsupported("Non-ASCII numeric lexicals are not supported."));
        }
        match ty {
            Type::Str | Type::Value | Type::Node => Ok(Value::String(text)),
            Type::Bool if text == "true" || text == "false" => Ok(Value::Boolean(text == "true")),
            Type::Bool => Err(self.illegal(tree, format!("Bool type does not match with {text}"))),
            Type::Int => {
                let unsigned = text.strip_prefix(['+', '-']).unwrap_or(&text);
                if let Some(number) = BigInt::parse_bytes(text.as_bytes(), 10)
                    .filter(|_| unsigned.bytes().all(|byte| byte.is_ascii_digit()))
                {
                    return Ok(Value::Integer(number.into()));
                }
                Err(self.number_format(
                    super::super::string_library::integer_parse_error(unsigned, 10),
                ))
            }
            Type::Real => crate::decimal::Decimal::parse(&text).map(|n| Value::Real(Box::new(n))).map_err(|message| {
                let unsigned = text.strip_prefix(['+', '-']).unwrap_or(&text);
                if let Some(ch) = unsigned.chars().find(|c| c.is_ascii() && !matches!(c, '0'..='9' | '.' | 'e' | 'E' | '+' | '-')) {
                    return self.number_format(format!(
                        "Character {ch} is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark."
                    ));
                }
                self.evaluator.decimal_error(message, self.span)
            }),
            _ => Err(self.illegal(tree, "Missing lexical constructor")),
        }
    }

    fn number_format(&self, message: String) -> ExecutionError {
        self.evaluator.runtime_error(
            self.span,
            "Java",
            &message,
            vec![
                Value::String("NumberFormatException".into()),
                Value::String(message.clone()),
            ],
        )
    }

    fn constructor(
        &self,
        tree: &Value,
        ty: &Type,
        name: &str,
        children: &[&Value],
        lexical: Option<String>,
        depth: usize,
    ) -> Result<Value, ExecutionError> {
        let datatype = match ty {
            Type::Named(name) | Type::Applied(name, _) => name,
            _ => {
                return Err(self.illegal(
                    tree,
                    format!(
                        "Constructor ({name}) should match with abstract data type and not with {}",
                        ty.name()
                    ),
                ))
            }
        };
        let arity = if lexical.is_some() { 1 } else { children.len() };
        let mut result = None;
        for (symbol, definition) in self.definitions {
            self.evaluator.check(self.span)?;
            let Some([Value::String(adt), Value::List(parameters)]) =
                parts(symbol, "Symbol", "adt")
            else {
                continue;
            };
            if adt != datatype {
                continue;
            }
            let Some([_, Value::Set(alternatives)]) = parts(definition, "Production", "choice")
            else {
                continue;
            };
            for alternative in alternatives.iter() {
                self.evaluator.check(self.span)?;
                let Some([label, Value::List(fields), _, _]) =
                    parts(alternative, "Production", "cons")
                else {
                    continue;
                };
                let Some([Value::String(label), _]) = parts(label, "Symbol", "label") else {
                    continue;
                };
                if label != name || fields.len() != arity {
                    continue;
                }
                let types = fields
                    .iter()
                    .map(crate::reification::symbol_type)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|message| self.unsupported(message))?;
                if lexical.is_some() && !Type::Str.is_subtype_of(&types[0]) {
                    continue;
                }
                if result.is_some() {
                    return Err(self.unsupported("Implosion with overloaded constructors of the same arity is not supported."));
                }
                result = Some((types, parameters));
            }
        }
        let Some((types, parameters)) = result else {
            let message = if lexical.is_some() {
                format!(
                    "Cannot find a matching constructor {name} for lexical type {}",
                    ty.name()
                )
            } else {
                let sort = tree_symbol(tree)
                    .and_then(|symbol| match symbol {
                        Value::Data { fields, .. } => match fields.first() {
                            Some(Value::String(name)) => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    })
                    .unwrap_or("");
                format!("Cannot find a constructor for {} with name {name} and arity {arity} for syntax type '{sort}'", ty.name())
            };
            return Err(self.illegal(tree, message));
        };
        let fields = if let Some(text) = lexical {
            vec![Value::String(text)]
        } else {
            self.arguments(children, types.iter(), depth)?
        };
        let mut bindings = crate::VecMap::new();
        for (ty, field) in types.iter().zip(&fields) {
            if !crate::generics::match_type(ty, &field.ty(), &mut bindings) {
                return Err(self.illegal(
                    tree,
                    format!("Constructor {name} cannot accept the imploded arguments."),
                ));
            }
        }
        let arguments = parameters
            .iter()
            .map(|parameter| {
                crate::reification::symbol_type(parameter).map(|ty| match &ty {
                    Type::Parameter(name, _) => bindings.get(name).cloned().unwrap_or(Type::Void),
                    _ => ty,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|message| self.unsupported(message))?;
        Ok(Value::Data {
            datatype: datatype.into(),
            constructor: name.into(),
            fields: fields.into(),
            arguments: arguments.into(),
            keywords: BTreeMap::new().into(),
            declaration: None,
        })
    }

    fn metadata(
        &self,
        tree: &Value,
        mut value: Value,
        comments: Option<BTreeMap<i64, Value>>,
    ) -> Result<Value, ExecutionError> {
        let Value::Data {
            keywords: source, ..
        } = tree
        else {
            unreachable!()
        };
        let keywords = keywords_mut(&mut value).expect("imploded constructor");
        let Some(location) = source.get("src") else {
            return Err(self.unsupported("The tree has no source location."));
        };
        // Reified Rascal declarations restore constructor keywords. The JVM uses
        // src for those declarations, including ADTs that declare location.
        keywords.insert("src".into(), location.clone());
        if let Some(comments) = comments {
            keywords.insert("comments".into(), comments_value(comments));
        }
        Ok(value)
    }

    fn insert_comments(
        &self,
        comments: &mut BTreeMap<i64, Value>,
        index: i64,
        layout: &Value,
    ) -> Result<(), ExecutionError> {
        let mut texts = Vec::new();
        let mut pending = vec![layout];
        while let Some(tree) = pending.pop() {
            self.evaluator.check(self.span)?;
            let Some((production, children)) = tree_application(tree) else {
                continue;
            };
            if attributes(production).iter().any(|attr| matches!(
                parts(attr, "Attr", "tag"),
                Some([Value::Node { name, children, .. }]) if name == "category"
                    && matches!(children.first(), Some(Value::String(category)) if matches!(category.as_str(), "comment" | "Comment"))
            )) {
                texts.push(Value::String(self.yield_text(tree)?));
            } else {
                pending.extend(children.iter().rev());
            }
        }
        if !texts.is_empty() {
            comments.insert(index, Value::List(texts.into()));
        }
        Ok(())
    }
}

fn attributes(production: &Value) -> &[Value] {
    match parts(production, "Production", "prod") {
        Some([_, _, Value::Set(attributes)]) => attributes,
        _ => &[],
    }
}

fn comments_value(comments: BTreeMap<i64, Value>) -> Value {
    Value::Map(
        comments
            .into_iter()
            .map(|(index, value)| (Value::Integer(index.into()), value))
            .collect(),
    )
}
