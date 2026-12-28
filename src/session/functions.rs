//! Function declarations, argument binding, and pattern dispatch.
use super::*;
use crate::command::{Pattern, PatternKind, SwitchCase};
use crate::session::patterns::Matcher;
use std::borrow::Cow;

struct PreparedCall<'a> {
    arguments: Cow<'a, [TypedValue]>,
    bindings: crate::VecMap<Type>,
    restore_parameters: crate::VecMap<Type>,
}

impl Evaluator<'_> {
    pub(super) fn function_operand(value: &TypedValue) -> bool {
        matches!(value.ty.unlabel(), Type::Function(..) | Type::Overloaded(_))
            || matches!(value.value, Value::Composed(_)) && value.ty == Type::Void
    }

    pub(super) fn function_composition(left: TypedValue, right: TypedValue) -> TypedValue {
        let exposed_type = |ty: &Type| match ty.unlabel() {
            Type::Overloaded(types) => crate::types::overload_type(types),
            ty => ty.clone(),
        };
        let ty = match (exposed_type(&left.ty), exposed_type(&right.ty)) {
            (Type::Function(output, parameters), Type::Function(input, arguments)) if matches!(parameters.as_slice(), [parameter] if input.is_subtype_of(parameter)) => {
                Type::Function(output, arguments)
            }
            _ => Type::Void,
        };
        TypedValue::plain(Value::Composed(Arc::new(ComposedFunction {
            choice: false,
            left,
            right,
            ty,
        })))
    }

    pub(super) fn function_choice(left: TypedValue, right: TypedValue) -> TypedValue {
        let (left, right) = if matches!(left.value, Value::Composed(_))
            && !matches!(right.value, Value::Composed(_))
        {
            (right, left)
        } else {
            (left, right)
        };
        let ty = left.ty.lub(&right.ty);
        TypedValue::plain(Value::Composed(Arc::new(ComposedFunction {
            choice: true,
            left,
            right,
            ty,
        })))
    }

    #[inline(never)]
    fn call_composed(
        &mut self,
        function: Arc<ComposedFunction>,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check_stack(span)?;
        self.depth += 1;
        // ComposedFunctionResult.call passes keyword arguments to the left function.
        let result = if function.choice {
            let right = self.call_with_keywords(
                function.right.clone(),
                args.clone(),
                keywords.clone(),
                None,
                span,
            );
            match right {
                Err(ExecutionError::Thrown(error)) if error.dispatch_mismatch => {
                    self.call_with_keywords(function.left.clone(), args, keywords, None, span)
                }
                other => other,
            }
        } else {
            self.call(function.right.clone(), args, span)
                .and_then(|right| {
                    self.call_with_keywords(
                        function.left.clone(),
                        vec![right],
                        keywords,
                        None,
                        span,
                    )
                })
        };
        self.depth -= 1;
        result
    }

    pub(super) fn type_of_function(&self) -> FunctionCandidate {
        self.native_standard_function(
            "Type",
            "typeOf",
            Type::Named("Symbol".into()),
            vec![Type::Value],
            crate::standard_native::NativeBinding::TypeOf,
        )
    }

    pub(super) fn collection_functions(&self, name: &str) -> Vec<FunctionCandidate> {
        use crate::standard_native::NativeBinding;
        let parameter =
            |name: &str| Shared::from(Type::Parameter(name.into(), Shared::from(Type::Value)));
        let list = Type::List(parameter("T"));
        let map_value = parameter("V");
        let map = Type::Map(parameter("K"), map_value.clone());
        let signatures = match name {
            "min" | "max" if self.session.imports.contains("util::Math") => {
                let number = Type::Parameter("T".into(), Shared::from(Type::Num));
                vec![(
                    "util::Math",
                    number.clone(),
                    vec![number.clone(), number],
                    NativeBinding::MathMinMax,
                )]
            }
            "isEmpty" => vec![
                ("List", Type::Bool, vec![list], NativeBinding::IsEmpty),
                (
                    "Set",
                    Type::Bool,
                    vec![Type::Set(parameter("T"))],
                    NativeBinding::IsEmpty,
                ),
                ("Map", Type::Bool, vec![map], NativeBinding::IsEmpty),
                (
                    "String",
                    Type::Bool,
                    vec![Type::Str],
                    NativeBinding::IsEmpty,
                ),
            ],
            "delete" => vec![
                (
                    "List",
                    list.clone(),
                    vec![list, Type::Int],
                    NativeBinding::CollectionDelete,
                ),
                (
                    "Map",
                    map.clone(),
                    vec![map, parameter("K").into_owned()],
                    NativeBinding::CollectionDelete,
                ),
            ],
            "split" => vec![
                (
                    "String",
                    Type::List(Shared::from(Type::Str)),
                    vec![Type::Str, Type::Str],
                    NativeBinding::CollectionSplit,
                ),
                (
                    "List",
                    Type::Tuple(vec![list.clone(), list.clone()].into()),
                    vec![list],
                    NativeBinding::CollectionSplit,
                ),
            ],
            "domain" | "range" | "invert" => {
                let key = parameter("K");
                let result = match name {
                    "domain" => Type::Set(key),
                    "range" => Type::Set(map_value),
                    "invert" => Type::Map(map_value, Shared::from(Type::Set(key))),
                    _ => unreachable!(),
                };
                vec![("Map", result, vec![map], NativeBinding::MapProjection)]
            }
            "index" => vec![(
                "List",
                Type::List(Shared::from(Type::Int)),
                vec![list],
                NativeBinding::ListIndex,
            )],
            _ => return Vec::new(),
        };
        signatures
            .into_iter()
            .filter(|(module, ..)| {
                super::library::module_available(module, None, &self.session.imports)
            })
            .map(|(module, result, arguments, binding)| {
                self.native_standard_function(module, name, result, arguments, binding)
            })
            .collect()
    }

    fn native_standard_function(
        &self,
        module: &str,
        name: &str,
        result: Type,
        arguments: Vec<Type>,
        binding: crate::standard_native::NativeBinding,
    ) -> FunctionCandidate {
        let span = Span { start: 0, end: 0 };
        let types = arguments
            .iter()
            .map(Type::name)
            .collect::<Vec<_>>()
            .join(",");
        let signature = format!("{} {name}({types});", result.name());
        let parameters: Vec<Parameter> = arguments
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, argument)| Parameter {
                pattern: Pattern {
                    kind: PatternKind::Typed(argument, format!("argument{index}").into()),
                    span,
                    resolution: Default::default(),
                },
                varargs: false,
                span,
            })
            .collect();
        // The lookup caches keep this function, so its environment must live as long as they do.
        let environment = match self.session.scopes.get(self.scope).root {
            Some(module) if module != 0 => module,
            _ => {
                self.session.scopes.capture();
                self.scope
            }
        };
        Arc::new(Function {
            environment,
            code: Arc::new(FunctionCode {
                memo: None,
                syntax: format!("native:{module}::{name}").into(),
                result,
                parameter_types: arguments,
                parameters,
                keywords: vec![],
                guard: vec![],
                is_default: false,
                name: Some(name.into()),
                type_bindings: crate::VecMap::new(),
                dynamic_type_bindings: crate::VecMap::new(),
                body: FunctionBody::Native { binding, span },
                signature,
                source: Source::new(format!("stdlib:///{module}.rsc"), "").into(),
                accumulators: vec![],
                property: Default::default(),
                compiled: None,
                plain: false,
            }),
        })
        .into()
    }

    pub(super) fn constructor_alternative(
        &self,
        constructor: &Arc<crate::value::Constructor>,
    ) -> FunctionCandidate {
        let span = Span { start: 0, end: 0 };
        let parameters: Vec<Parameter> = constructor
            .fields
            .iter()
            .enumerate()
            .map(|(i, (ty, _))| Parameter {
                pattern: Pattern {
                    kind: PatternKind::Typed(ty.clone(), format!("argument{i}").into()),
                    span,
                    resolution: Default::default(),
                },
                varargs: false,
                span,
            })
            .collect();
        let callable_type = Value::Constructor(constructor.clone()).ty();
        let Type::Function(result, _) = &callable_type else {
            unreachable!("A constructor has a function type.");
        };
        Arc::new(Function {
            environment: constructor.environment,
            code: Arc::new(FunctionCode {
                memo: None,
                syntax: format!(
                    "constructor:{}::{}:{}",
                    constructor.datatype,
                    constructor.name,
                    callable_type.name()
                )
                .into(),
                result: (**result).clone(),
                parameter_types: constructor.fields.iter().map(|(t, _)| t.clone()).collect(),
                parameters,
                keywords: constructor.keywords.clone(),
                guard: Vec::new(),
                // ConstructorFunction is a default candidate. Box.rsc `Box NULL() = U([])` runs first.
                is_default: true,
                name: Some(constructor.name.into()),
                type_bindings: crate::VecMap::new(),
                dynamic_type_bindings: crate::VecMap::new(),
                body: FunctionBody::Constructor(constructor.clone()),
                signature: callable_type.name(),
                source: constructor.source.clone(),
                accumulators: Vec::new(),
                property: Default::default(),
                compiled: None,
                plain: false,
            }),
        })
        .into()
    }
    /// The type of a pattern inside a formal. AntiPattern.getType is the type of its inner
    /// pattern, as in `[*_, !p, *_]` (analysis::diff::edits::HiFiTreeDiff).
    fn nested_formal_type(&self, pattern: &Pattern) -> Result<Type, ExecutionError> {
        match &pattern.kind {
            PatternKind::Anti(inner) => self.nested_formal_type(inner),
            _ => self.formal_type(pattern),
        }
    }
    fn formal_type(&self, pattern: &Pattern) -> Result<Type, ExecutionError> {
        Ok(match &pattern.kind {
            PatternKind::Concrete(ty, _) => self.concrete_type(ty, pattern.span)?,
            PatternKind::Descendant(_) => Type::Value,
            // Expression.Anti has type void in a formal parameter's type calculation.
            PatternKind::Anti(_) => Type::Void,
            PatternKind::Regex(_) => Type::Str,
            PatternKind::Typed(ty, _) | PatternKind::Guarded(ty, _) => {
                self.resolve_type(ty, pattern.span)?
            }
            PatternKind::Literal(e) => match e.kind {
                ExprKind::Boolean(_) => Type::Bool,
                ExprKind::String(_) | ExprKind::Interpolated(_) => Type::Str,
                _ => Type::Int,
            },
            PatternKind::Tuple(ps) => Type::Tuple(
                ps.iter()
                    .map(|p| self.nested_formal_type(p))
                    .collect::<Result<_, _>>()?,
            ),
            PatternKind::List(ps) | PatternKind::Set(ps) => {
                let mut t = Type::Void;
                for p in ps {
                    t = t.lub(&self.nested_formal_type(p)?);
                }
                if matches!(pattern.kind, PatternKind::List(_)) {
                    Type::List(Shared::from(t))
                } else {
                    Type::Set(Shared::from(t))
                }
            }
            // Expression.Map.typeOf: the key types from void, the value types from value.
            PatternKind::Map(mappings) => {
                let mut key = Type::Void;
                for (from, _) in mappings {
                    key = key.lub(&self.nested_formal_type(from)?);
                }
                Type::Map(Shared::from(key), Shared::from(Type::Value))
            }
            PatternKind::Splice(p) => self.nested_formal_type(p)?,
            PatternKind::Node(..) => Type::Node,
            PatternKind::Constructor(name, children, _) => {
                let mut types = self
                    .constructor_pattern_types(name, children.len())
                    .into_iter();
                let first = types.next().unwrap_or(Type::Node);
                types.fold(first, |ty, candidate| ty.lub(&candidate))
            }
            PatternKind::Becomes(ty, _, p) => {
                if let Some(t) = ty {
                    self.resolve_type(t, pattern.span)?
                } else {
                    self.formal_type(p)?
                }
            }
            PatternKind::Wildcard | PatternKind::Name(_) => Type::Value,
        })
    }
    #[allow(clippy::too_many_arguments)] // These fields mirror the function AST.
    pub(super) fn make_function(
        &mut self,
        syntax: crate::command::SyntaxHash,
        result: Type,
        name: Option<&str>,
        mut parameters: Vec<Parameter>,
        keywords: Vec<KeywordParameter>,
        guard: Vec<Clause>,
        is_default: bool,
        body: FunctionBody,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let (body, memo) = if let FunctionBody::Memoized {
            configuration,
            body,
        } = body
        {
            let value = configuration
                .as_ref()
                .map(|expr| self.expr(expr))
                .transpose()?;
            (
                *body,
                Some(
                    memo::MemoConfig::parse(value.as_ref().map(|v| &v.value))
                        .map_err(|message| self.error(span, "UnsupportedOperation", message))?,
                ),
            )
        } else {
            (body, None)
        };
        let result =
            crate::generics::substitute(&self.resolve_type(&result, span)?, &self.type_bindings);
        let mut types = Vec::new();
        let mut names = BTreeSet::new();
        for p in &mut parameters {
            self.check(p.span)?;
            if matches!(p.pattern.kind, PatternKind::Anti(_)) {
                return Err(self.error(
                    p.span,
                    "IllegalArgumentException",
                    "A function parameter tuple cannot contain a void field.",
                ));
            }
            let mut ty =
                crate::generics::substitute(&self.formal_type(&p.pattern)?, &self.type_bindings);
            if p.varargs {
                ty = Type::List(Shared::from(ty));
            }
            if let PatternKind::Typed(t, _) = &mut p.pattern.kind {
                *t = ty.clone();
            }
            if let PatternKind::Typed(_, n) = &p.pattern.kind {
                if n != "_" {
                    names.insert(*n);
                }
            }
            types.push(ty);
        }
        let mut resolved_keywords = Vec::new();
        for mut p in keywords {
            if !names.insert(p.name) {
                return Err(self.error(
                    p.span,
                    "RedeclaredVariable",
                    "A parameter name occurs more than once.",
                ));
            }
            p.ty = crate::generics::substitute(
                &self.resolve_type(&p.ty, p.span)?,
                &self.type_bindings,
            );
            resolved_keywords.push(p);
        }
        if let FunctionBody::Native { binding, .. } = &body {
            if !binding.accepts(&result, &types) {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "The native declaration does not match its registered Rust signature.",
                ));
            }
        }
        let compiled = if STANDALONE && body.span() == content::ZERO {
            Some(&compiled::FORMATTER)
        } else {
            compiled::find(&self.source, body.span())
        };
        let plain =
            crate::generics::is_plain(&result) && types.iter().all(crate::generics::is_plain);
        // NamedFunction.toString appends each keyword parameter as `type name= ...`.
        let signature = format!(
            "{} {}({});",
            display_type(&result),
            name.unwrap_or(""),
            types
                .iter()
                .map(display_type)
                .chain(resolved_keywords.iter().map(|k| format!(
                    "{} {}= ...",
                    display_type(&k.ty),
                    k.name
                )))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(Value::Function(
            vec![Arc::new(Function {
                environment: {
                    self.session.scopes.capture();
                    self.scope
                },
                code: Arc::new(FunctionCode {
                    memo,
                    syntax,
                    result,
                    parameter_types: types,
                    parameters,
                    keywords: resolved_keywords,
                    guard,
                    is_default,
                    name: name.map(Into::into),
                    type_bindings: self.type_bindings.clone(),
                    dynamic_type_bindings: self.dynamic_type_bindings.clone(),
                    body,
                    source: self.source.clone(),
                    signature,
                    accumulators: self.accumulators.clone(),
                    property: Default::default(),
                    plain,
                    compiled,
                }),
            })
            .into()]
            .into(),
        ))
    }
    #[allow(clippy::too_many_arguments)] // These fields mirror the function AST.
    pub(super) fn declare_function(
        &mut self,
        syntax: crate::command::SyntaxHash,
        result: Type,
        name: String,
        parameters: Vec<Parameter>,
        keywords: Vec<KeywordParameter>,
        guard: Vec<Clause>,
        is_default: bool,
        body: FunctionBody,
        property: crate::command::PropertyTags,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let Value::Function(mut alternatives) = self.make_function(
            syntax,
            result,
            Some(&name),
            parameters,
            keywords,
            guard,
            is_default,
            body,
            span,
        )?
        else {
            unreachable!()
        };
        if property != crate::command::PropertyTags::default() {
            let function = Arc::get_mut(&mut alternatives[0].function)
                .expect("A new declaration has no other owner.");
            Arc::make_mut(&mut function.code).property = property;
        }
        // The declaration result is the declared function. The binding joins it with the
        // earlier alternatives of the same name.
        let declared = Value::Function(alternatives.clone());
        if let Some(binding) = self
            .session
            .scopes
            .get(self.scope)
            .bindings
            .get(name.as_str().into())
        {
            match &binding.value {
                Value::Function(old) => {
                    let mut joined = old.clone();
                    joined.append(&mut alternatives);
                    alternatives = joined;
                }
                Value::Constructor(old) => {
                    alternatives.insert(0, self.constructor_alternative(old))
                }
                _ => {
                    return Err(self.error(
                        span,
                        "RedeclaredVariable",
                        "This name is already bound to a value.",
                    ));
                }
            }
        }
        let value = Value::Function(alternatives);
        self.insert(
            name,
            Binding {
                ty: value.ty(),
                value: value.clone(),
                inferred: false,
                callable_declaration: true,
            },
        );
        Ok(TypedValue::plain(declared))
    }
    pub(super) fn call(
        &mut self,
        callee: TypedValue,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.call_with_keywords(callee, args, crate::VecMap::new(), None, span)
    }
    /// `qualified` is the callee name when the call expression uses a module qualifier.
    pub(super) fn call_with_keywords(
        &mut self,
        callee: TypedValue,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(callee.ty.unlabel(), Type::Value)
            && matches!(
                callee.value,
                Value::Function(_)
                    | Value::Composed(_)
                    | Value::Constructor(_)
                    | Value::String(_)
                    | Value::Location(_)
            )
        {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The declared value type is not callable.",
            ));
        }
        match callee.value {
            Value::Parser(parser) => self.invoke_parser(&parser, args, span),
            Value::Composed(function) => self.call_composed(function, args, keywords, span),
            Value::Location(location) if matches!(callee.ty.unlabel(), Type::Loc) => {
                if !keywords.is_empty() {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Location call keyword arguments are not supported.",
                    ));
                }
                self.location_call(&location, &args, span)
            }
            Value::String(name) if matches!(callee.ty.unlabel(), Type::Str) => {
                if args
                    .iter()
                    .chain(keywords.values())
                    .any(|v| matches!(v.value, Value::Void | Value::Uninitialized))
                {
                    return Err(self.error(
                        span,
                        "UninitializedPatternMatch",
                        "A node argument must have a value.",
                    ));
                }
                Ok(TypedValue::plain(Value::Node {
                    name,
                    children: args.into_iter().map(|v| v.value).collect(),
                    keywords: keywords.into_iter().map(|(n, v)| (n, v.value)).collect(),
                }))
            }
            Value::Builtin(name) => self.call_builtin(name, args, keywords, span),
            Value::Constructor(declaration) => self.construct(declaration, args, keywords, span),
            Value::Function(alternatives) => {
                self.check_stack(span)?;
                // Constructor-dispatched alternatives precede other primary alternatives.
                let priority = |f: &FunctionCandidate| {
                    (
                        f.is_default,
                        f.parameters
                            .iter()
                            .position(|p| pattern_has_constructor(&p.pattern))
                            .unwrap_or(usize::MAX),
                    )
                };
                let production = args
                    .first()
                    .and_then(|argument| super::concrete::tree_application(&argument.value))
                    .map(|(production, _)| crate::entries::hash_of(production));
                // AbstractPatternDispatchedFunction selects by the constructor
                // name of the first argument. ConcretePatternDispatchedFunction selects by
                // its production. Select before the sort: a large overload set then
                // sorts only a few alternatives.
                // Calculate the parts that do not depend on the alternative only one time.
                let kind = args.first().map(|argument| Subject::of(&argument.value));
                let module = self.module_scope().filter(|_| !self.repl_scope());
                let selected = |f: &&FunctionCandidate| {
                    let constructor = match (f.parameters.first(), &kind) {
                        (Some(formal), Some(kind)) => {
                            formal.varargs || !kind.differs(&formal.pattern)
                        }
                        _ => true,
                    };
                    constructor
                        && (f.unresolved_import_order
                            || !production
                                .is_some_and(|actual| self.different_production(f, actual, module)))
                };
                let (mut several, single);
                let candidates: &[((bool, usize), &FunctionCandidate)] =
                    if let [f] = &alternatives[..] {
                        single = [((false, 0), f)];
                        &single[..usize::from(selected(&f))]
                    } else {
                        several = alternatives
                            .iter()
                            .filter(selected)
                            .map(|f| (priority(f), f))
                            .collect::<Vec<_>>();
                        // This sort is fast for runs that have the correct order.
                        several.sort_by_key(|(priority, _)| *priority);
                        &several
                    };
                for (_, f) in candidates {
                    let Some(prepared) = self.prepare_function_arguments(f, &args, span) else {
                        continue;
                    };
                    if f.unresolved_import_order {
                        if f.parameters
                            .iter()
                            .zip(&f.parameter_types)
                            .zip(prepared.arguments.iter())
                            .any(|((formal, ty), actual)| {
                                (pattern_checks_type(&formal.pattern) && !actual.value.matches(ty))
                                    || different_constructor(&formal.pattern, &actual.value)
                            })
                        {
                            continue;
                        }
                        if !f
                            .parameters
                            .iter()
                            .all(|p| pattern_safe_before_dispatch(&p.pattern))
                            || matches!(
                                &f.body,
                                FunctionBody::Constructor(_) | FunctionBody::Native { .. }
                            )
                        {
                            return Err(unresolved_dispatch(&self.source, span));
                        }
                    }
                    if let FunctionBody::Constructor(constructor) = &f.body {
                        // ConstructorFunction.call dispatches on dynamic argument types.
                        let mut bindings = crate::VecMap::new();
                        if !constructor.fields.iter().zip(&*prepared.arguments).all(
                            |((ty, _), actual)| {
                                crate::generics::match_type(ty, &actual.value.ty(), &mut bindings)
                            },
                        ) {
                            continue;
                        }
                        let value = self.construct(
                            constructor.clone(),
                            prepared.arguments.into_owned(),
                            keywords,
                            span,
                        )?;
                        return Self::restore_call_result(value, &prepared.restore_parameters);
                    }
                    if f.memo.is_some() && !f.unresolved_import_order {
                        self.check(span)?;
                        let now = memo::MemoStore::now()
                            .map_err(|(kind, message)| self.error(span, kind, message))?;
                        let cached = self
                            .session
                            .scopes
                            .memo
                            .lookup(&f.function, &args, &keywords, now, self.interrupt)
                            .map_err(|message| {
                                if message == "Interrupted" {
                                    self.error(span, "Interrupted", "Memo lookup was interrupted.")
                                } else {
                                    self.semantic(message, span)
                                }
                            })?;
                        if let Some(value) = cached {
                            return Self::restore_call_result(value, &prepared.restore_parameters);
                        }
                    }
                    match self.call_alternative(
                        f,
                        &prepared.arguments,
                        &keywords,
                        prepared.bindings,
                        span,
                    ) {
                        Ok(Some(value)) => {
                            if f.memo.is_some() {
                                self.check(span)?;
                                let now = memo::MemoStore::now()
                                    .map_err(|(kind, message)| self.error(span, kind, message))?;
                                // RascalFunction looks up raw arguments but stores packed varargs.
                                let existing = self
                                    .session
                                    .scopes
                                    .memo
                                    .lookup(
                                        &f.function,
                                        &prepared.arguments,
                                        &keywords,
                                        now,
                                        self.interrupt,
                                    )
                                    .map_err(|message| {
                                        if message == "Interrupted" {
                                            self.error(
                                                span,
                                                "Interrupted",
                                                "Memo lookup was interrupted.",
                                            )
                                        } else {
                                            self.semantic(message, span)
                                        }
                                    })?;
                                if let Some(existing) = existing {
                                    if matches!(f.body, FunctionBody::Native { .. })
                                        || f.parameters.is_empty()
                                            && matches!(f.body, FunctionBody::Expression(_))
                                    {
                                        return Self::restore_call_result(
                                            existing,
                                            &prepared.restore_parameters,
                                        );
                                    }
                                } else {
                                    self.session.scopes.memo.store(
                                        &f.function,
                                        &prepared.arguments,
                                        &keywords,
                                        value.clone(),
                                        now,
                                    );
                                }
                            }
                            return Self::restore_call_result(value, &prepared.restore_parameters);
                        }
                        Ok(None) => {}
                        Err(ExecutionError::Transfer(flow)) if matches!(&*flow,Flow::Fail(n) if n.is_none() || n.as_ref()==f.name.as_ref()) =>
                            {}
                        Err(e) => return Err(e),
                    }
                }
                self.no_alternative(&alternatives, args, keywords, qualified, span)
            }
            _ => Err(self.error(
                span,
                "UnexpectedType",
                "The selected value is not a function.",
            )),
        }
    }
    /// The result of a call if no source alternative accepts the arguments.
    #[inline(never)]
    pub(super) fn no_alternative(
        &mut self,
        alternatives: &[FunctionCandidate],
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        // OverloadedFunction joins the imported source declarations with the library
        // declarations of the same name, and the reified type constructor `type`.
        // Those are not Function values here. When no source alternative accepts the
        // arguments, they are the only JVM candidates left, so call them.
        // A qualified call keeps its qualifier: ModuleEnvironment.getVariable selects
        // only the declarations of that module.
        let library_name = |session: &Session| {
            alternatives
                .first()
                .and_then(|f| f.name)
                .filter(|name| {
                    (keywords.is_empty() || name == "indent")
                        && alternatives.iter().all(|f| f.name.as_ref() == Some(name))
                })
                .map(|name| match qualified {
                    Some(q) if q.ends_with(&format!("::{name}")) => q.to_string(),
                    _ => name.to_string(),
                })
                .filter(|name| name == "type" || super::library::available(name, &session.imports))
        };
        if let Some(name) = library_name(self.session) {
            // The reified type constructor reports its own static type errors.
            if name == "type" {
                return self.call_builtin(name, args, crate::VecMap::new(), span);
            }
            match self.call_builtin(name, args.clone(), keywords, span) {
                Err(ExecutionError::Diagnostic(d))
                    if matches!(
                        d.kind.as_str(),
                        "CallFailed" | "ArgumentsMismatch" | "UnexpectedType"
                    ) => {}
                result => return result,
            }
        }
        let mut error = self.runtime_error(
            span,
            "CallFailed",
            "The arguments do not match a function alternative.",
            vec![Value::List(
                args.iter().map(|arg| arg.value.clone()).collect(),
            )],
        );
        if let ExecutionError::Thrown(thrown) = &mut error {
            thrown.dispatch_mismatch = true;
        }
        Err(error)
    }
    #[inline(never)]
    fn restore_call_result(
        mut value: TypedValue,
        parameters: &crate::VecMap<Type>,
    ) -> Result<TypedValue, ExecutionError> {
        if !parameters.is_empty() {
            value.ty = crate::generics::substitute(&value.ty, parameters);
        }
        Ok(value)
    }
    // Argument packing and type inference finish before the function body starts.
    /// Tell if the first pattern has another production than the argument. An
    /// unknown production gives `false`, and the matcher then decides.
    /// Source: ConcretePatternDispatchedFunction.call.
    fn different_production(&self, f: &Function, actual: u64, module: Option<usize>) -> bool {
        f.parameters.first().is_some_and(|formal| {
            !formal.varargs
                && matches!(
                    case_pattern(&formal.pattern).kind,
                    PatternKind::Concrete(..)
                )
                && self
                    .known_production(&formal.pattern, f.environment, module)
                    .is_some_and(|expected| expected != actual)
        })
    }
    #[inline(never)]
    fn prepare_function_arguments<'a>(
        &self,
        f: &Function,
        args: &'a [TypedValue],
        span: Span,
    ) -> Option<PreparedCall<'a>> {
        let mut arguments = if f.parameters.last().is_some_and(|p| p.varargs) {
            let fixed = f.parameters.len() - 1;
            if args.len() < fixed {
                return None;
            }
            let tail = &f.parameter_types[fixed];
            if args.len() == f.parameters.len() && args.last().unwrap().ty.is_subtype_of(tail) {
                Cow::Borrowed(args)
            } else {
                let mut packed = args[..fixed].to_vec();
                let rest = &args[fixed..];
                let ty = rest.iter().fold(Type::Void, |t, x| t.lub(&x.ty));
                packed.push(TypedValue {
                    value: Value::List(rest.iter().map(|x| x.value.clone()).collect()),
                    ty: Type::List(Shared::from(ty)),
                });
                Cow::Owned(packed)
            }
        } else {
            if args.len() != f.parameters.len() {
                return None;
            }
            Cow::Borrowed(args)
        };
        if f.plain
            && !matches!(f.body, FunctionBody::Native { .. })
            && arguments.iter().all(|a| crate::generics::is_plain(&a.ty))
        {
            return Some(PreparedCall {
                arguments,
                bindings: f.type_bindings.clone(),
                restore_parameters: crate::VecMap::new(),
            });
        }
        // A type parameter can supply a callable argument. Use its binding for
        // function matching without changing the variable's declared type.
        for (index, formal) in f.parameter_types.iter().enumerate() {
            if matches!(formal.unlabel(), Type::Function(..))
                && matches!(arguments[index].ty.unlabel(), Type::Parameter(..))
            {
                let ty = crate::generics::substitute(&arguments[index].ty, &self.type_bindings);
                if matches!(ty.unlabel(), Type::Function(..) | Type::Overloaded(_)) {
                    arguments.to_mut()[index].ty = ty;
                }
            }
        }
        let mut caller_parameters = BTreeMap::new();
        for argument in arguments.iter() {
            caller_parameters.extend(crate::generics::parameters(&argument.ty));
        }
        let mut renamed = crate::VecMap::new();
        let mut restore_parameters = crate::VecMap::new();
        // AbstractFunction.bindTypeParameters renames open caller parameters before matching.
        for (name, bound) in caller_parameters {
            let fresh = format!(
                "{name}:{}:{}:{}",
                self.source.name(),
                span.start,
                self.depth
            );
            renamed.insert(
                name.clone(),
                Type::Parameter(fresh.clone().into(), Shared::from(bound.clone())),
            );
            restore_parameters.insert(fresh, Type::Parameter(name.into(), Shared::from(bound)));
        }
        if !renamed.is_empty()
            || arguments
                .iter()
                .any(|a| crate::generics::has_overloads(&a.ty))
        {
            for argument in arguments.to_mut() {
                if !renamed.is_empty() || crate::generics::has_overloads(&argument.ty) {
                    argument.ty = crate::generics::substitute(&argument.ty, &renamed);
                }
            }
        }
        let mut bindings = f.type_bindings.clone();
        let mut inferred = crate::VecMap::new();
        // Preserve TupleType.match: subtype precheck, then reverse field order.
        let matched = arguments.len() == f.parameter_types.len()
            && arguments
                .iter()
                .zip(&f.parameter_types)
                .all(|(actual, formal)| actual.ty.is_subtype_of(formal))
            && f.parameter_types
                .iter()
                .zip(arguments.iter())
                .rev()
                .all(|(formal, actual)| {
                    crate::generics::match_type(formal, &actual.ty, &mut inferred)
                });
        if matched {
            bindings.extend(inferred);
        } else if matches!(f.body, FunctionBody::Native { .. }) {
            // JavaFunction requires a static signature match before invoking a native method.
            return None;
        }
        Some(PreparedCall {
            arguments,
            bindings,
            restore_parameters,
        })
    }
    // Keep native dispatch storage off the ordinary function call path.
    #[inline(never)]
    fn call_builtin(
        &mut self,
        name: String,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let Some(name) = name.strip_prefix("type-schema::") {
            for (datatype, schema) in crate::reification::schemas() {
                if let Some(fields) = schema.constructors.get(name) {
                    if fields.positional.len() == args.len()
                        && fields
                            .positional
                            .iter()
                            .zip(&args)
                            .all(|((t, _), v)| v.value.matches(t))
                    {
                        let declaration = Arc::new(crate::value::Constructor {
                            declaration_only: false,
                            datatype: datatype.into(),
                            name: name.into(),
                            type_parameters: vec![],
                            fields: fields.positional.clone(),
                            keywords: vec![],
                            common_keywords: 0,
                            environment: {
                                self.session.scopes.capture();
                                self.scope
                            },
                            source: self.source.clone(),
                        });
                        return self.construct(declaration, args, keywords, span);
                    }
                }
            }
            if keywords.is_empty() && super::library::available(name, &self.session.imports) {
                return self.library_call(name, args, span);
            }
            return Err(self.error(
                span,
                "CallFailed",
                "The arguments do not match a type-symbol constructor.",
            ));
        }
        if name == "type" {
            if args.len() != 2 || !keywords.is_empty() {
                return Err(self.error(
                    span,
                    "ArgumentsMismatch",
                    "Type reconstruction requires a symbol and a definitions map.",
                ));
            }
            if !args[0].value.matches(&Type::Named("Symbol".into()))
                || !args[1].value.matches(&Type::Map(
                    Shared::from(Type::Named("Symbol".into())),
                    Shared::from(Type::Named("Production".into())),
                ))
            {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "Type reconstruction requires Symbol and map[Symbol,Production] values.",
                ));
            }
            return crate::reification::from_parts(args[0].value.clone(), args[1].value.clone())
                .map(|value| TypedValue {
                    value,
                    ty: Type::Applied("type".into(), vec![Type::Value].into()),
                })
                .map_err(|message| self.semantic(message, span));
        }
        if let Some(result) = self.grammar_call(&name, &args, &keywords, span) {
            return result;
        }
        // A module that extends Content exports fixed `Content::head` and
        // `Content::delete` names. A collection library function with the same
        // name stays an alternative, so use the unqualified name for collections.
        let name = match name.strip_prefix("Content::") {
            Some(member @ ("head" | "delete"))
                if args.first().is_some_and(|a| {
                    matches!(a.value, Value::List(_) | Value::Set(_) | Value::Map(_))
                }) && self.session.imports.iter().any(|module| {
                    !super::content::module(module)
                        && super::library::available(member, &BTreeSet::from([module.clone()]))
                }) =>
            {
                member.to_string()
            }
            _ => name,
        };
        if let Some(result) = self.content_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.json_library_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.value_io_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.io_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.string_encoding_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.string_indent_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.make_node_call(&name, &args, &keywords, span) {
            return result;
        }
        if let Some(result) = self.collection_keyword_call(&name, &args, &keywords, span) {
            return result;
        }
        if !keywords.is_empty() {
            return Err(self.error(
                span,
                "UndeclaredKeywordParameter",
                "This native signature does not declare these keyword arguments.",
            ));
        }
        self.library_call(&name, args, span)
    }
    pub(super) fn call_alternative(
        &mut self,
        f: &FunctionCandidate,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        bindings: crate::VecMap<Type>,
        span: Span,
    ) -> Result<Option<TypedValue>, ExecutionError> {
        let mark = self.session.scopes.captures.get();
        let compiled = f
            .compiled
            .filter(|compiled| self.accepts_compiled(f, compiled));
        // Compiled code keeps its variables in Rust. It reads other names from the environment.
        let call_scope = if compiled.is_some() {
            f.environment
        } else {
            self.session.scopes.allocate(f.environment)
        };
        let environment = self.environment_for_scope(f.environment);
        let saved_environment = environment.map(|x| self.session.replace_environment(x));
        let old_scope = std::mem::replace(&mut self.scope, call_scope);
        let old_source = std::mem::replace(&mut self.source, f.source.clone());
        let old_types = std::mem::replace(&mut self.type_bindings, bindings);
        let old_dynamic_types = std::mem::replace(
            &mut self.dynamic_type_bindings,
            f.dynamic_type_bindings.clone(),
        );
        let old_loops = std::mem::replace(&mut self.loops, 0);
        let old_accumulators = std::mem::replace(&mut self.accumulators, f.accumulators.clone());
        let old_labels = std::mem::take(&mut self.control_labels);
        let old_function = std::mem::replace(&mut self.function_name, f.name);
        self.depth += 1;
        let result = if let Some(compiled) = compiled {
            self.run_compiled(
                compiled,
                f,
                args,
                &compiled::Call {
                    keywords,
                    source: &old_source,
                    span,
                },
            )
        } else if f.parameters.iter().all(|p| {
            matches!(
                p.pattern.kind,
                PatternKind::Typed(..) | PatternKind::Wildcard
            )
        }) {
            match self.bind_typed_formals(f, args) {
                Ok(true) => self.execute_bound_body(f, keywords, &old_source, span),
                Ok(false) => Ok(None),
                Err(error) => Err(error),
            }
        } else {
            self.match_formals(f, args, 0, keywords, &old_source, span)
        };
        let result = match result {
            Err(ExecutionError::Transfer(flow)) if matches!(&*flow, Flow::RejectCall) => Ok(None),
            Err(ExecutionError::Transfer(flow)) if matches!(&*flow,Flow::Fail(n) if n.is_some() && n.as_ref()!=f.name.as_ref()) => {
                Err(self.error(
                    f.body.span(),
                    "UnguardedFail",
                    "The fail label has no enclosing target.",
                ))
            }
            other => other,
        };
        self.depth -= 1;
        self.scope = old_scope;
        if compiled.is_none() {
            self.session.scopes.release(call_scope, mark);
        }
        self.source = old_source;
        self.type_bindings = old_types;
        self.dynamic_type_bindings = old_dynamic_types;
        self.loops = old_loops;
        self.accumulators = old_accumulators;
        self.control_labels = old_labels;
        self.function_name = old_function;
        if let Some(x) = saved_environment {
            self.session.replace_environment(x);
        }
        result
    }
    fn match_formals(
        &mut self,
        f: &FunctionCandidate,
        args: &[TypedValue],
        index: usize,
        keywords: &crate::VecMap<TypedValue>,
        call_source: &Source,
        span: Span,
    ) -> Result<Option<TypedValue>, ExecutionError> {
        if STANDALONE {
            no_evaluator()
        }
        if index == args.len() {
            return self.execute_bound_body(f, keywords, call_source, span);
        }
        let pattern = &f.parameters[index].pattern;
        let resolved = self.resolved_pattern(pattern)?.pattern.clone();
        let mut matcher = Matcher::new(resolved, args[index].clone());
        matcher.bind_formal_types(self.dynamic_type_bindings.clone());
        let scope = self.scope;
        let before = self.session.scopes.get(scope).bindings.clone();
        let mut failed = false;
        while let Some(matches) = self.matcher_next(&mut matcher)? {
            self.scope = scope;
            self.session.scopes.get_mut(scope).bindings = before.clone();
            self.install_matches(&matches);
            let old_dynamic_types = std::mem::replace(
                &mut self.dynamic_type_bindings,
                matcher.dynamic_types().clone(),
            );
            let result = self.match_formals(f, args, index + 1, keywords, call_source, span);
            self.dynamic_type_bindings = old_dynamic_types;
            match result {
                Ok(Some(result)) => return Ok(Some(result)),
                Ok(None) => {}
                Err(ExecutionError::Transfer(flow)) if matches!(&*flow,Flow::Fail(n) if n.is_none()||n.as_ref()==f.name.as_ref()) => {
                    failed = true
                }
                Err(error) => return Err(error),
            }
        }
        self.scope = scope;
        if failed {
            Err(ExecutionError::Transfer(Box::new(Flow::Fail(f.name))))
        } else {
            Ok(None)
        }
    }
    fn bind_typed_formals(
        &mut self,
        f: &Function,
        args: &[TypedValue],
    ) -> Result<bool, ExecutionError> {
        for ((parameter, ty), actual) in f.parameters.iter().zip(&f.parameter_types).zip(args) {
            self.check(parameter.span)?;
            if let PatternKind::Typed(_, name) = &parameter.pattern.kind {
                if !actual.value.matches(ty) {
                    return Ok(false);
                }
                if !self.bind_type_parameters(ty, actual) {
                    return Ok(false);
                }
                if name != "_" {
                    self.insert(
                        *name,
                        Binding {
                            ty: ty.clone(),
                            value: actual.value.clone(),
                            inferred: false,
                            callable_declaration: false,
                        },
                    );
                }
            }
        }
        Ok(true)
    }
    /// Bind the type parameters in the type of one formal parameter.
    pub(super) fn bind_type_parameters(&mut self, ty: &Type, actual: &TypedValue) -> bool {
        // TypedVariablePattern.next repeats static matching in formal order.
        // Keep open caller parameters after the initial tuple match.
        crate::generics::match_type(ty, &actual.ty, &mut self.type_bindings);
        crate::generics::match_dynamic_type(ty, &actual.value, &mut self.dynamic_type_bindings)
    }
    fn execute_bound_body(
        &mut self,
        f: &FunctionCandidate,
        keywords: &crate::VecMap<TypedValue>,
        call_source: &Source,
        span: Span,
    ) -> Result<Option<TypedValue>, ExecutionError> {
        if f.unresolved_import_order {
            return Err(unresolved_dispatch(call_source, span));
        }
        self.bind_keywords(&f.keywords, keywords, call_source, span)?;
        if f.guard.is_empty() {
            return self.execute_function_body(f).map(Some);
        }
        let mut result = None;
        let mut failed = false;
        self.walk_condition_clauses(&f.guard,0,ClauseMode::Shared,&mut |e|{
            match e.execute_function_body(f){
                Ok(value)=>{result=Some(value);Ok(true)},
                Err(ExecutionError::Transfer(flow)) if matches!(&*flow,Flow::Fail(n) if n.is_none()||n.as_ref()==f.name.as_ref())=>{failed=true;Ok(false)},
                Err(error)=>Err(error),
            }
        })?;
        if result.is_none() && failed {
            Err(ExecutionError::Transfer(Box::new(Flow::Fail(f.name))))
        } else {
            Ok(result)
        }
    }
    fn execute_function_body(&mut self, f: &Function) -> Result<TypedValue, ExecutionError> {
        let returned = match &f.body {
            FunctionBody::Memoized { .. } => {
                unreachable!("Memo tags are evaluated when functions are declared.")
            }
            FunctionBody::Constructor(_) => unreachable!("Dispatch calls constructors directly."),
            FunctionBody::Expression(e) => self.expr(e),
            FunctionBody::Native { binding, span } => self.native_function_body(f, *binding, *span),
            FunctionBody::Block(s) => self.control_stmt(s).and_then(|flow| match flow {
                Flow::Return(v) => Ok(v),
                Flow::Value(_) if f.result == Type::Void => Ok(TypedValue::plain(Value::Void)),
                Flow::Value(_) => Err(self.error(
                    s.span,
                    "MissingReturn",
                    "The function requires a return value.",
                )),
                other => Err(ExecutionError::Transfer(Box::new(other))),
            }),
        };
        let value = match returned {
            Err(ExecutionError::Transfer(flow)) => match *flow {
                Flow::Return(v) => Ok(v),
                other => Err(ExecutionError::Transfer(Box::new(other))),
            },
            other => other,
        }?;
        self.check_function_result(f, value)
    }
    #[inline(never)]
    pub(super) fn check_function_result(
        &self,
        f: &Function,
        value: TypedValue,
    ) -> Result<TypedValue, ExecutionError> {
        // NamedFunction.checkReturnTypeIsNotVoid rejects this candidate before computeReturn.
        if matches!(f.result.unlabel(), Type::Parameter(..))
            && matches!(
                crate::generics::substitute(&f.result, &self.dynamic_type_bindings),
                Type::Void
            )
        {
            return Err(ExecutionError::Transfer(Box::new(Flow::RejectCall)));
        }
        // RascalFunction.computeReturn checks the declared result before instantiation.
        if !value.ty.is_subtype_of(&f.result)
            || (matches!(value.ty.unlabel(), Type::Void)
                && !matches!(f.result.unlabel(), Type::Void))
        {
            return Err(self.error(
                f.body.span(),
                "UnexpectedType",
                format!("The result must have type {}.", f.result.name()),
            ));
        }
        let expected = if crate::generics::is_plain(&f.result) {
            Cow::Borrowed(&f.result)
        } else {
            let mut bindings = crate::generics::parameters(&f.result);
            if !bindings.is_empty() {
                bindings.extend(self.type_bindings.clone());
            }
            Cow::Owned(crate::generics::substitute(&f.result, &bindings))
        };
        if !value.value.matches(&expected) {
            return Err(self.error(
                f.body.span(),
                "UnexpectedType",
                format!("The result value does not match {}.", expected.name()),
            ));
        }
        Ok(TypedValue {
            value: value.value,
            ty: expected.into_owned(),
        })
    }
    pub(super) fn bind_keywords(
        &mut self,
        parameters: &[KeywordParameter],
        provided: &crate::VecMap<TypedValue>,
        call_source: &Source,
        span: Span,
    ) -> Result<(), ExecutionError> {
        for p in parameters {
            let expected = self.resolve_type(&p.ty, p.span)?;
            let actual = provided.get(&p.name);
            // The pinned interpreter records presence separately from the value.
            // Assignment to the keyword does not change this flag.
            self.insert(
                keyword_presence_name(&p.name),
                Binding {
                    ty: Type::Bool,
                    value: Value::Boolean(actual.is_some()),
                    inferred: false,
                    callable_declaration: false,
                },
            );
            let value = if let Some(v) = actual {
                v.clone()
            } else {
                self.insert(
                    p.name,
                    Binding {
                        ty: expected.clone(),
                        value: Value::Uninitialized,
                        inferred: false,
                        callable_declaration: false,
                    },
                );
                self.collection_value(&p.default)?
            };
            if !value.value.matches(&expected) {
                let source = if actual.is_some() {
                    call_source
                } else {
                    &self.source
                };
                return Err(Diagnostic::at(
                    source,
                    span,
                    "UnexpectedType",
                    format!("Keyword {:?} requires {}.", p.name, expected.name()),
                )
                .into());
            }
            self.insert(
                p.name,
                Binding {
                    ty: expected,
                    value: value.value,
                    inferred: false,
                    callable_declaration: false,
                },
            );
        }
        Ok(())
    }
    pub(super) fn switch_statement(
        &mut self,
        subject: &Expr,
        cases: &[SwitchCase],
    ) -> Result<Flow, ExecutionError> {
        let value = self.expr(subject)?;
        if let Some(pattern) = cases
            .iter()
            .filter_map(|c| c.pattern.as_ref())
            .find(|p| super::matching::has_interpolated_string(p))
        {
            return Err(self.error(pattern.span,"UnsupportedOperation","Interpolated patterns in switch and visit require persistent matcher state and are not supported."));
        }

        let parent = self.scope;
        let result = (|| {
            for case in cases {
                self.check(case.span)?;
                if case
                    .pattern
                    .as_ref()
                    .is_some_and(|p| skips_case(p, &value.value))
                {
                    continue;
                }
                let mark = self.session.scopes.captures.get();
                let scope = self.session.scopes.allocate(parent);
                self.scope = scope;
                let pattern = if let Some(p) = &case.pattern {
                    Some(self.resolved_pattern(p)?.pattern.clone())
                } else {
                    None
                };
                let mut matcher = pattern.map(|p| Matcher::new(p, value.clone()));
                loop {
                    if let Some(m) = &mut matcher {
                        let Some(bindings) = self.matcher_next(m)? else {
                            break;
                        };
                        self.install_matches(&bindings);
                    }
                    let mut result = None;
                    self.walk_condition_clauses(&case.guard, 0, ClauseMode::Shared, &mut |e| {
                        let mut flow = Flow::Value(TypedValue::plain(Value::Void));
                        for s in &case.body {
                            drop(flow);
                            flow = e.control_stmt(s)?;
                            if !matches!(flow, Flow::Value(_)) {
                                break;
                            }
                        }
                        if matches!(flow, Flow::Fail(_)) {
                            return Ok(false);
                        }
                        result = Some(flow);
                        Ok(true)
                    })?;
                    if let Some(x) = result {
                        // Statement.Switch.interpret returns nothing() after a matching case.
                        // Control flow such as return and break still leaves the switch.
                        return Ok(match x {
                            Flow::Value(_) => Flow::Value(TypedValue::plain(Value::Void)),
                            other => other,
                        });
                    }
                    if matcher.is_none() {
                        break;
                    }
                }
                self.scope = parent;
                self.session.scopes.release(scope, mark);
            }
            Ok(Flow::Value(TypedValue::plain(Value::Void)))
        })();
        self.scope = parent;
        result
    }
}
fn unresolved_dispatch(source: &Source, span: Span) -> ExecutionError {
    Diagnostic::at(
        source,
        span,
        "UnsupportedOperation",
        "Imported clauses share an unresolved candidate order.",
    )
    .into()
}

fn pattern_safe_before_dispatch(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Typed(..) | PatternKind::Wildcard | PatternKind::Concrete(..) => true,
        PatternKind::Constructor(_, children, keywords) => {
            keywords.is_empty() && children.iter().all(pattern_safe_before_dispatch)
        }
        PatternKind::Becomes(_, _, inner) => pattern_safe_before_dispatch(inner),
        _ => false,
    }
}

fn pattern_checks_type(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Typed(..) | PatternKind::Constructor(..) | PatternKind::Concrete(..) => true,
        PatternKind::Becomes(None, _, inner) => pattern_checks_type(inner),
        _ => false,
    }
}

/// Tell if a switch or visit never tries the case for this subject.
/// Source: Cases.NodeCaseBlock and Cases.ConcreteBlock. They select by the
/// constructor name and by the production, before they build a matcher.
pub(super) fn skips_case(pattern: &Pattern, subject: &Value) -> bool {
    let pattern = case_pattern(pattern);
    match (&pattern.kind, subject) {
        (PatternKind::Constructor(name, ..), _) if is_tree_constructor(name) => false,
        (PatternKind::Constructor(..), Value::Node { .. } | Value::Data { .. }) => {
            different_constructor(pattern, subject)
        }
        (PatternKind::Constructor(..), _) => true,
        (PatternKind::Concrete(..), _) => super::concrete::tree_application(subject).is_none(),
        _ => false,
    }
}

/// The constructor name if `skips_case` skips each value without that name.
/// The exception is a value of the datatype `Tree`.
pub(super) fn selected_constructor(pattern: &Pattern) -> Option<crate::name::Name> {
    let pattern = case_pattern(pattern);
    match &pattern.kind {
        PatternKind::Constructor(name, ..) if !is_tree_constructor(name) => pattern.constructor(),
        _ => None,
    }
}

fn case_pattern(pattern: &Pattern) -> &Pattern {
    match &pattern.kind {
        PatternKind::Becomes(_, _, inner) => inner,
        _ => pattern,
    }
}

/// Source: Cases.IUPTR_NAMES. These cases are always tried.
fn is_tree_constructor(name: &str) -> bool {
    matches!(
        name.strip_prefix("Tree::").unwrap_or(name),
        "appl" | "amb" | "char" | "cycle"
    )
}

fn different_constructor(pattern: &Pattern, value: &Value) -> bool {
    Subject::of(value).differs(pattern)
}

/// The part of an argument that a constructor pattern can reject.
enum Subject<'a> {
    Unknown,
    Data(crate::name::Name),
    Node(&'a str),
    NoConstructor,
}
impl<'a> Subject<'a> {
    fn of(value: &'a Value) -> Self {
        match value {
            // An abstract pattern also matches a concrete tree by its production label.
            Value::Data { datatype, .. } if datatype == "Tree" => Self::Unknown,
            Value::Data { constructor, .. } => Self::Data(*constructor),
            Value::Node { name, .. } => Self::Node(name),
            Value::Integer(_)
            | Value::Boolean(_)
            | Value::String(_)
            | Value::Location(_)
            | Value::List(_)
            | Value::Set(_)
            | Value::Map(_)
            | Value::Tuple(_) => Self::NoConstructor,
            _ => Self::Unknown,
        }
    }
    fn differs(&self, pattern: &Pattern) -> bool {
        match self {
            Self::Unknown => false,
            Self::Data(actual) => pattern.constructor().is_some_and(|name| name != *actual),
            Self::Node(actual) => pattern.constructor().is_some_and(|name| name != *actual),
            Self::NoConstructor => pattern.constructor().is_some(),
        }
    }
}

fn pattern_has_constructor(p: &Pattern) -> bool {
    match &p.kind {
        PatternKind::Constructor(..) | PatternKind::Node(..) => true,
        PatternKind::Becomes(_, _, p) => pattern_has_constructor(p),
        _ => false,
    }
}
