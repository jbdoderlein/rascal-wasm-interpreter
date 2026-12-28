//! Selected portable library operations required by Salix.
use super::*;
use crate::fields::{ConstructorFields, Datatype};
use crate::standard_library::require;
use crate::value::Constructor;

fn maybe_schema() -> Datatype {
    let parameter = Type::Parameter("A".into(), Shared::from(Type::Value));
    Datatype {
        native_origin: None,
        order: Vec::new(),
        overloads: BTreeMap::new(),
        common_keywords: Vec::new(),
        reification_incomplete: false,
        parameters: vec![parameter.clone()],
        constructors: BTreeMap::from([
            (
                "nothing".into(),
                ConstructorFields {
                    common_keywords: 0,
                    positional: vec![],
                    keywords: vec![],
                }
                .into(),
            ),
            (
                "just".into(),
                ConstructorFields {
                    common_keywords: 0,
                    positional: vec![(parameter, "val".into())],
                    keywords: vec![],
                }
                .into(),
            ),
        ]),
    }
}

pub(super) fn native_type_schemas(module: &str) -> Vec<(&'static str, Datatype)> {
    if super::content::module(module) {
        return super::content::schemas()
            .into_iter()
            .map(|(name, schema)| {
                (
                    match name.as_str() {
                        "Content" => "Content",
                        "Request" => "Request",
                        "Response" => "Response",
                        "Status" => "Status",
                        _ => unreachable!(),
                    },
                    schema,
                )
            })
            .collect();
    }
    match module {
        "util::Maybe" => vec![("Maybe", maybe_schema())],
        "ParseTree" => vec![
            ("Tree", super::parse_tree::schema()),
            (
                "RuntimeException",
                super::parse_tree::recovery_error_schema(),
            ),
        ],
        "Exception" => vec![("RuntimeException", super::exceptions::runtime_schema())],
        "Type" => vec![(
            "Exception",
            Datatype {
                native_origin: None,
                order: Vec::new(),
                overloads: BTreeMap::new(),
                common_keywords: Vec::new(),
                reification_incomplete: false,
                parameters: vec![],
                constructors: BTreeMap::from([(
                    "typeCastException".into(),
                    ConstructorFields {
                        common_keywords: 0,
                        positional: vec![
                            (Type::Named("Symbol".into()), "from".into()),
                            (
                                Type::Applied("type".into(), vec![Type::Value].into()),
                                "to".into(),
                            ),
                        ],
                        keywords: vec![],
                    }
                    .into(),
                )]),
            },
        )],
        _ => vec![],
    }
}

// Function types do not store keyword parameters in the current Type representation.
// Constructor function types also need positional labels from their declarations.
fn needs_callable_metadata(value: &Value) -> bool {
    match value {
        Value::Builtin(_) | Value::Constructor(_) => true,
        Value::Function(fs) => fs.len() != 1 || !fs[0].keywords.is_empty(),
        Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => {
            xs.iter().any(needs_callable_metadata)
        }
        Value::Map(xs) => xs
            .iter()
            .any(|(k, v)| needs_callable_metadata(k) || needs_callable_metadata(v)),
        Value::Data {
            datatype,
            arguments,
            fields,
            keywords,
            ..
        } if datatype != "type" && !arguments.is_empty() => {
            fields.iter().any(needs_callable_metadata)
                || keywords.values().any(needs_callable_metadata)
        }
        _ => false,
    }
}

impl Evaluator<'_> {
    pub(super) fn import_maybe(&mut self, span: Span) -> Result<(), ExecutionError> {
        self.import_native_adt("util::Maybe", "Maybe", maybe_schema(), span)
    }

    pub(super) fn import_native_adt(
        &mut self,
        module: &str,
        name: &str,
        schema: Datatype,
        span: Span,
    ) -> Result<(), ExecutionError> {
        // A source datatype with this name has a module-qualified identity (D57).
        // Its alias does not conflict with the built-in datatype.
        let source_type = format!("::{name}");
        if self.session.aliases.get(name).is_some_and(|alias| {
            !matches!(&alias.ty, Type::Named(target) | Type::Applied(target, _)
                if target.ends_with(&source_type))
        }) {
            return Err(self.error(
                span,
                "RedeclaredType",
                format!("An alias already uses {name:?}."),
            ));
        }
        if let Some(existing) = self.session.datatypes.get(name) {
            if existing.parameters != schema.parameters {
                return Err(self.error(
                    span,
                    "RedeclaredType",
                    "The native datatype parameters do not match the existing declaration.",
                ));
            }
            for (constructor, fields) in &schema.constructors {
                if existing.constructors.get(constructor).is_some_and(|old| {
                    old.positional != fields.positional
                        || old
                            .keywords
                            .iter()
                            .map(|k| (&k.name, &k.ty))
                            .collect::<Vec<_>>()
                            != fields
                                .keywords
                                .iter()
                                .map(|k| (&k.name, &k.ty))
                                .collect::<Vec<_>>()
                }) {
                    return Err(self.error(
                        span,
                        "UnsupportedOverloading",
                        "A native constructor conflicts with the existing declaration.",
                    ));
                }
            }
        }
        for (constructor, fields) in &schema.constructors {
            for key in [constructor.clone(), format!("{module}::{constructor}")] {
                if let Some(binding) = self
                    .session
                    .scopes
                    .get(self.scope)
                    .bindings
                    .get(key.as_str().into())
                {
                    let same = matches!(&binding.value,Value::Constructor(c) if c.datatype==name && c.declaration_only==(module=="ParseTree") && c.name==*constructor && c.type_parameters==schema.parameters && c.fields==fields.positional && c.keywords.iter().map(|k|(&k.name,&k.ty)).collect::<Vec<_>>()==fields.keywords.iter().map(|k|(&k.name,&k.ty)).collect::<Vec<_>>());
                    if !same {
                        return Err(self.error(
                            span,
                            "UnsupportedOverloading",
                            format!("Name {key:?} is already declared."),
                        ));
                    }
                }
            }
        }
        self.check(span)?;
        let target = self
            .session
            .datatypes
            .entry(name.into())
            .or_insert_with(|| schema.clone().into());
        target.reification_incomplete |= schema.reification_incomplete;
        target.constructors.extend(schema.constructors.clone());
        target.overloads.extend(schema.overloads.clone());
        if let Some(visible) = &mut self.session.visible_types {
            visible.insert(name.into());
        }
        let ty = if schema.parameters.is_empty() {
            Type::Named(name.into())
        } else {
            Type::Applied(name.into(), schema.parameters.clone().into())
        };
        self.session.aliases.insert(
            format!("{module}::{name}").into(),
            Alias {
                parameters: schema.parameters.clone(),
                ty,
            }
            .into(),
        );
        for (constructor, fields) in schema.constructors {
            let value = Value::Constructor(Arc::new(Constructor {
                declaration_only: module == "ParseTree",
                datatype: name.into(),
                name: constructor.as_str().into(),
                type_parameters: schema.parameters.clone(),
                fields: fields.positional.clone(),
                common_keywords: fields.keywords.len(),
                keywords: fields.keywords.clone(),
                environment: {
                    self.session.scopes.capture();
                    self.scope
                },
                source: self.source.clone(),
            }));
            let binding = Binding {
                ty: value.ty(),
                value,
                inferred: false,
                callable_declaration: true,
            };
            for key in [constructor.clone(), format!("{module}::{constructor}")] {
                if !self.exists_here(&key) {
                    self.insert(key, binding.clone());
                }
            }
        }
        Ok(())
    }

    pub(super) fn import_type_cast_exception(&mut self, span: Span) -> Result<(), ExecutionError> {
        let (name, schema) = native_type_schemas("Type").into_iter().next().unwrap();
        self.import_native_adt("Type", name, schema, span)
    }

    pub(super) fn dynamic_symbol(
        &self,
        value: &Value,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        if matches!(value, Value::Builtin(_)) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Type inspection of native library function values is not supported.",
            ));
        }
        if !matches!(value, Value::Function(_) | Value::Constructor(_))
            && needs_callable_metadata(value)
        {
            return Err(self.error(span, "UnsupportedOperation",
                "Type inspection of nested callable values with additional type metadata is not supported."));
        }
        let ty = match value {
            Value::Constructor(c) => Type::Function(
                Shared::from(if c.type_parameters.is_empty() {
                    Type::Named(c.datatype)
                } else {
                    Type::Applied(c.datatype, c.type_parameters.clone().into())
                }),
                c.fields
                    .iter()
                    .map(|(ty, name)| Type::Label(Shared::from(ty.clone()), name.clone().into()))
                    .collect(),
            ),
            _ => value.ty(),
        };
        let mut symbol = crate::reification::type_symbol(&ty, self.interrupt)
            .map_err(|m| self.semantic(m, span))?;
        let keyword_types: Option<&[KeywordParameter]> = match value {
            Value::Function(alternatives) if alternatives.len() == 1 => {
                Some(&alternatives[0].keywords)
            }
            Value::Constructor(c) => Some(&c.keywords[c.common_keywords..]),
            _ => None,
        };
        if let Some(parameters) = keyword_types {
            let mut keywords = vec![];
            for p in parameters {
                let symbol = crate::reification::type_symbol(&p.ty, self.interrupt)
                    .map_err(|m| self.semantic(m, span))?;
                keywords.push(if matches!(value, Value::Constructor(_)) {
                    Value::Data {
                        datatype: "Symbol".into(),
                        constructor: "label".into(),
                        fields: vec![Value::String(p.name.to_string()), symbol].into(),
                        arguments: Default::default(),
                        keywords: BTreeMap::new().into(),
                        declaration: None,
                    }
                } else {
                    symbol
                });
            }
            if let Value::Data { fields, .. } = &mut symbol {
                fields[2] = Value::List(keywords.into());
            }
        }
        Ok(symbol)
    }

    /// `eq`, `lub`, `glb`, `intersects`, `comparable`, `equivalent`, and `make` of Type.rsc.
    /// Reference: Type.rsc and org.rascalmpl.library.Type in the pinned Rascal source.
    fn type_lattice_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "Type", name, span);
        if name == "eq" {
            let [x, y] = args else {
                return Err(self.error(span, "CallFailed", "eq requires two values."));
            };
            // Type.eq uses IValue.equals: no coercion between numbers of different types.
            let same = x
                .value
                .equal(&y.value)
                .map_err(|m| self.semantic(m, span))?;
            return Ok(TypedValue::plain(Value::Boolean(same)));
        }
        if name == "make" {
            return self.type_make(args, span);
        }
        // Each function has a Symbol form and a reified type form.
        let operand = |value: &Value| -> Option<(Value, bool)> {
            match value {
                Value::Data {
                    datatype, fields, ..
                } if datatype == "type" && fields.len() == 2 => Some((fields[0].clone(), true)),
                Value::Data { datatype, .. } if datatype == "Symbol" => {
                    Some((value.clone(), false))
                }
                _ => None,
            }
        };
        let (Some((left, left_type)), Some((right, right_type))) = (
            args.first().and_then(|a| operand(&a.value)),
            args.get(1).and_then(|a| operand(&a.value)),
        ) else {
            return Err(self.error(
                span,
                "CallFailed",
                format!("{name} requires two Symbols or two reified types."),
            ));
        };
        if args.len() != 2 || left_type != right_type {
            return Err(self.error(
                span,
                "CallFailed",
                format!("{name} requires two Symbols or two reified types."),
            ));
        }
        let unsupported = |e: &Self, message: &str| e.error(span, "UnsupportedOperation", message);
        let left = crate::reification::symbol_type(&left).map_err(|m| unsupported(self, m))?;
        let right = crate::reification::symbol_type(&right).map_err(|m| unsupported(self, m))?;
        let result = match name {
            "comparable" => left.is_subtype_of(&right) || right.is_subtype_of(&left),
            "equivalent" => left.is_subtype_of(&right) && right.is_subtype_of(&left),
            "intersects" => left.intersects(&right),
            _ => {
                let ty = if name == "lub" {
                    left.lub(&right)
                } else {
                    left.glb(&right)
                };
                let symbol = crate::reification::type_symbol(&ty, self.interrupt)
                    .map_err(|m| unsupported(self, m))?;
                if !left_type {
                    return Ok(TypedValue {
                        value: symbol,
                        ty: Type::Named("Symbol".into()),
                    });
                }
                // `type(lub(t.symbol, u.symbol), ())`.
                let value = crate::reification::from_parts(symbol, Value::Map(Vec::new().into()))
                    .map_err(|m| unsupported(self, m))?;
                return Ok(TypedValue {
                    value,
                    ty: Type::Applied("type".into(), vec![Type::Value].into()),
                });
            }
        };
        Ok(TypedValue::plain(Value::Boolean(result)))
    }

    /// `make(type[&T] typ, str name, list[value] args, map[str,value] keywordArgs = ())`.
    /// The JVM looks up the constructor by name and argument types, and throws
    /// `IllegalArgument(typ)` when there is no such constructor.
    fn type_make(&mut self, args: &[TypedValue], span: Span) -> Result<TypedValue, ExecutionError> {
        let fail = |e: &Self| {
            e.error(
                span,
                "CallFailed",
                "make requires a reified type, a name, a list, and an optional map.",
            )
        };
        let (reified, name, children, keywords) = match args {
            [t, n, c] => (t, n, c, None),
            [t, n, c, k] => (t, n, c, Some(k)),
            _ => return Err(fail(self)),
        };
        let (
            Value::Data {
                datatype,
                arguments,
                ..
            },
            Value::String(constructor),
            Value::List(children),
        ) = (&reified.value, &name.value, &children.value)
        else {
            return Err(fail(self));
        };
        if datatype != "type" || arguments.len() != 1 {
            return Err(fail(self));
        }
        let mut named = crate::VecMap::new();
        if let Some(keywords) = keywords {
            let Value::Map(entries) = &keywords.value else {
                return Err(fail(self));
            };
            for (key, value) in entries.iter() {
                let Value::String(key) = key else {
                    return Err(fail(self));
                };
                named.insert(key.clone(), TypedValue::plain(value.clone()));
            }
        }
        let illegal = |e: &Self| {
            e.runtime_error(
                span,
                "IllegalArgument",
                "make found no constructor for this name and these arguments.",
                vec![reified.value.clone()],
            )
        };
        let (Type::Named(adt) | Type::Applied(adt, _)) = arguments[0].unlabel() else {
            return Err(illegal(self));
        };
        let adt = *adt;
        let callee = match self.qualified_constructor(&adt, constructor, span) {
            Ok(Some(callee)) => callee,
            Ok(None) => return Err(illegal(self)),
            Err(error) if error.kind() == Some("UndeclaredVariable") => {
                return Err(illegal(self));
            }
            Err(error) => return Err(error),
        };
        let children = children.iter().cloned().map(TypedValue::plain).collect();
        match self.call_with_keywords(callee, children, named, None, span) {
            Err(error)
                if matches!(
                    error.kind(),
                    Some("CallFailed" | "ArgumentsMismatch" | "UndeclaredKeywordParameter")
                ) =>
            {
                Err(illegal(self))
            }
            result => result,
        }
    }

    pub(super) fn type_library_call(
        &mut self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !super::library::TYPE_FUNCTIONS.contains(&name)
            || !super::library::module_available("Type", qualification, &self.session.imports)
        {
            return None;
        }
        if !matches!(name, "typeOf" | "typeCast" | "subtype") {
            return Some(self.type_lattice_call(name, args, span));
        }
        Some((|| {
            require!(self, "Type", name, span);
            if name == "subtype" {
                let symbols = match args {
                    [TypedValue {
                        value:
                            Value::Data {
                                datatype: a,
                                fields: left,
                                ..
                            },
                        ..
                    }, TypedValue {
                        value:
                            Value::Data {
                                datatype: b,
                                fields: right,
                                ..
                            },
                        ..
                    }] if a == "type" && b == "type" && left.len() == 2 && right.len() == 2 => {
                        (&left[0], &right[0])
                    }
                    [TypedValue {
                        value: left @ Value::Data { datatype: a, .. },
                        ..
                    }, TypedValue {
                        value: right @ Value::Data { datatype: b, .. },
                        ..
                    }] if a == "Symbol" && b == "Symbol" => (left, right),
                    _ => {
                        return Err(self.error(
                            span,
                            "CallFailed",
                            "subtype requires two Symbols or two reified types.",
                        ));
                    }
                };
                let left = crate::reification::symbol_type(symbols.0)
                    .map_err(|message| self.error(span, "UnsupportedOperation", message))?;
                let right = crate::reification::symbol_type(symbols.1)
                    .map_err(|message| self.error(span, "UnsupportedOperation", message))?;
                return Ok(TypedValue::plain(Value::Boolean(
                    left.is_subtype_of(&right),
                )));
            }
            if name == "typeOf" {
                if args.len() != 1 {
                    return Err(self.error(span, "CallFailed", "typeOf requires one value."));
                }
                return Ok(TypedValue {
                    value: self.dynamic_symbol(&args[0].value, span)?,
                    ty: Type::Named("Symbol".into()),
                });
            }
            if args.len() != 2 {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "typeCast requires a reified type and a value.",
                ));
            }
            let Value::Data {
                datatype,
                constructor,
                arguments,
                ..
            } = &args[0].value
            else {
                return Err(self.error(span, "CallFailed", "typeCast requires a reified type."));
            };
            if datatype != "type" || constructor != "type" || arguments.len() != 1 {
                return Err(self.error(span, "CallFailed", "typeCast requires a reified type."));
            }
            let target = arguments[0].clone();
            if args[1].value.matches(&target) {
                return Ok(TypedValue {
                    value: args[1].value.clone(),
                    ty: target,
                });
            }
            let from = self.dynamic_symbol(&args[1].value, span)?;
            let value = Value::Data {
                datatype: "Exception".into(),
                constructor: "typeCastException".into(),
                fields: vec![from, args[0].value.clone()].into(),
                arguments: Default::default(),
                keywords: BTreeMap::new().into(),
                declaration: None,
            };
            Err(self.thrown(value, span))
        })())
    }
}
