//! Selected portable library operations required by Salix.
use super::*;
use crate::fields::{ConstructorFields, Datatype};
use crate::value::Constructor;

fn maybe_schema() -> Datatype {
    let parameter = Type::Parameter("A".into(), Box::new(Type::Value));
    Datatype {
        native_origin: None,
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
                },
            ),
            (
                "just".into(),
                ConstructorFields {
                    common_keywords: 0,
                    positional: vec![(parameter, "val".into())],
                    keywords: vec![],
                },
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
        "ParseTree" => vec![("Tree", super::parse_tree::schema())],
        "Exception" => vec![("RuntimeException", super::exceptions::runtime_schema())],
        "Type" => vec![(
            "Exception",
            Datatype {
                native_origin: None,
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
                            (Type::Applied("type".into(), vec![Type::Value]), "to".into()),
                        ],
                        keywords: vec![],
                    },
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
        if self.session.aliases.contains_key(name) {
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
                if let Some(binding) = self.session.scopes.get(self.scope).bindings.get(&key) {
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
            .or_insert_with(|| schema.clone());
        target.reification_incomplete |= schema.reification_incomplete;
        target.constructors.extend(schema.constructors.clone());
        target.overloads.extend(schema.overloads.clone());
        if let Some(visible) = &mut self.session.visible_types {
            visible.insert(name.into());
        }
        let ty = if schema.parameters.is_empty() {
            Type::Named(name.into())
        } else {
            Type::Applied(name.into(), schema.parameters.clone())
        };
        self.session.aliases.insert(
            format!("{module}::{name}"),
            Alias {
                parameters: schema.parameters.clone(),
                ty,
            },
        );
        for (constructor, fields) in schema.constructors {
            let value = Value::Constructor(Arc::new(Constructor {
                declaration_only: module == "ParseTree",
                datatype: name.into(),
                name: constructor.clone(),
                type_parameters: schema.parameters.clone(),
                fields: fields.positional,
                common_keywords: fields.keywords.len(),
                keywords: fields.keywords,
                environment: self.scope,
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
                Box::new(if c.type_parameters.is_empty() {
                    Type::Named(c.datatype.clone())
                } else {
                    Type::Applied(c.datatype.clone(), c.type_parameters.clone())
                }),
                c.fields
                    .iter()
                    .map(|(ty, name)| Type::Label(Box::new(ty.clone()), name.clone()))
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
                        fields: vec![Value::String(p.name.clone()), symbol].into(),
                        arguments: vec![],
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

    pub(super) fn type_library_call(
        &mut self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !self.session.imports.contains("Type")
            || qualification.is_some_and(|q| q != "Type")
            || !matches!(name, "typeOf" | "typeCast" | "subtype")
        {
            return None;
        }
        Some((|| {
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
                        ))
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
                arguments: vec![],
                keywords: BTreeMap::new().into(),
                declaration: None,
            };
            Err(self.thrown(value, span))
        })())
    }

    /// util::Math.arbInt uses java.util.Random: nextInt() without a limit, and nextInt(limit.intValue()).
    fn arbitrary_integer(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let random = |result: Result<u64, String>| {
            result.map_err(|message| self.error(span, "UnsupportedOperation", message))
        };
        let java = |class: &str, message: &str| {
            self.runtime_error(
                span,
                "Java",
                class,
                vec![Value::String(class.into()), Value::String(message.into())],
            )
        };
        let value = match args {
            [] => num_bigint::BigInt::from(random(crate::entropy::random_u64())? as u32 as i32),
            [TypedValue {
                value: Value::Integer(limit),
                ..
            }] => {
                // IInteger.intValue uses BigInteger.intValueExact outside the int range.
                let limit = i32::try_from(limit)
                    .map_err(|_| java("ArithmeticException", "BigInteger out of int range"))?;
                if limit <= 0 {
                    return Err(java("IllegalArgumentException", "bound must be positive"));
                }
                let index = crate::entropy::random_index(limit as usize)
                    .map_err(|message| self.error(span, "UnsupportedOperation", message))?;
                num_bigint::BigInt::from(index)
            }
            _ => {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "arbInt requires no argument or one integer limit.",
                ))
            }
        };
        Ok(TypedValue::plain(Value::Integer(value)))
    }
    pub(super) fn math_call(
        &self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !self.session.imports.contains("util::Math")
            || qualification.is_some_and(|q| q != "util::Math")
            || !matches!(
                name,
                "min"
                    | "max"
                    | "precision"
                    | "PI"
                    | "sin"
                    | "cos"
                    | "sqrt"
                    | "toInt"
                    | "toReal"
                    | "arbInt"
            )
            || (matches!(name, "min" | "max") && qualification.is_none() && args.len() != 2)
        {
            return None;
        }
        if name == "arbInt" {
            return Some(self.arbitrary_integer(args, span));
        }
        if matches!(name, "toInt" | "toReal")
            && qualification.is_none()
            && args
                .first()
                .is_some_and(|v| !v.ty.is_subtype_of(&Type::Num))
        {
            return None;
        }
        Some((|| {
            if matches!(name, "toInt" | "toReal") {
                let [arg] = args else {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "The conversion requires one numeric argument.",
                    ));
                };
                if !arg.ty.is_subtype_of(&Type::Num) {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "The conversion argument must be numeric.",
                    ));
                }
                let number = match &arg.value {
                    Value::Real(value) => value.clone(),
                    Value::Integer(value) => crate::decimal::Decimal::integer(value)
                        .map_err(|message| self.decimal_error(message, span))?,
                    _ => {
                        return Err(self.error(
                            span,
                            "CallFailed",
                            "The conversion argument must be numeric.",
                        ))
                    }
                };
                return Ok(TypedValue::plain(if name == "toInt" {
                    Value::Integer(
                        number
                            .truncated_coefficient(0)
                            .map_err(|message| self.decimal_error(message, span))?,
                    )
                } else {
                    Value::Real(number)
                }));
            }
            if matches!(name, "PI" | "sin" | "cos" | "sqrt") {
                self.check(span)?;
                let result = if name == "PI" {
                    if !args.is_empty() {
                        return Err(self.error(span, "CallFailed", "PI requires no arguments."));
                    }
                    crate::decimal_math::pi()
                } else {
                    let [arg] = args else {
                        return Err(self.error(
                            span,
                            "CallFailed",
                            "This Math function requires one numeric argument.",
                        ));
                    };
                    let number = match &arg.value {
                        Value::Real(value) => value.clone(),
                        Value::Integer(value) => crate::decimal::Decimal::integer(value)
                            .map_err(|message| self.decimal_error(message, span))?,
                        _ => {
                            return Err(self.error(
                                span,
                                "CallFailed",
                                "The Math argument must be numeric.",
                            ))
                        }
                    };
                    match name {
                        "sin" => crate::decimal_math::sin(&number, self.interrupt),
                        "cos" => crate::decimal_math::cos(&number, self.interrupt),
                        "sqrt" => crate::decimal_math::sqrt(&number, self.interrupt),
                        _ => unreachable!(),
                    }
                };
                let value = result.map_err(|message| {
                    if message == "Interrupted" {
                        self.error(span, "Interrupted", "Execution was interrupted.")
                    } else if matches!(
                        message,
                        "x < 0" | "BigInteger divide by zero" | "Division impossible"
                    ) {
                        self.runtime_error(
                            span,
                            "ArithmeticException",
                            message,
                            vec![Value::String(message.into())],
                        )
                    } else {
                        self.decimal_error(message, span)
                    }
                })?;
                return Ok(TypedValue::plain(Value::Real(value)));
            }
            if name == "precision" {
                let [arg] = args else {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "This precision signature requires one number.",
                    ));
                };
                let precision = match &arg.value {
                    Value::Real(r) => r.precision(),
                    Value::Integer(n) => crate::decimal::Decimal::integer(n)
                        .map_err(|m| self.decimal_error(m, span))?
                        .precision(),
                    _ => {
                        return Err(self.error(
                            span,
                            "CallFailed",
                            "The precision argument must be numeric.",
                        ))
                    }
                };
                return Ok(TypedValue::plain(Value::Integer(precision.into())));
            }
            if args.len() != 2 {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "This Math signature requires two supported numeric arguments.",
                ));
            }
            let less = match (&args[0].value, &args[1].value) {
                (Value::Integer(a), Value::Integer(b)) => {
                    if name == "min" {
                        a < b
                    } else {
                        a > b
                    }
                }
                (Value::Integer(_) | Value::Real(_), Value::Integer(_) | Value::Real(_)) => {
                    let a = TypedValue {
                        value: args[0].value.clone(),
                        ty: Type::Num,
                    };
                    let b = TypedValue {
                        value: args[1].value.clone(),
                        ty: Type::Num,
                    };
                    let r = self
                        .numeric_binary(if name == "min" { "<" } else { ">" }, &a, &b, span)
                        .unwrap()?;
                    matches!(r.value, Value::Boolean(true))
                }
                _ => {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "The Math arguments do not match the numeric signature.",
                    ))
                }
            };
            let index = if less { 0 } else { 1 };
            Ok(TypedValue {
                value: args[index].value.clone(),
                ty: args
                    .iter()
                    .map(|a| {
                        if a.ty.is_subtype_of(&Type::Num) {
                            a.ty.clone()
                        } else {
                            a.value.ty()
                        }
                    })
                    .reduce(|a, b| a.lub(&b))
                    .unwrap(),
            })
        })())
    }
}
