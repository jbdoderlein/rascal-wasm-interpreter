//! Match evaluation through the existing AST evaluator and session scopes.
use super::patterns::{MatchBindings, Matcher, ResolvedPattern, ResolvedPatternKind as R};
use super::*;
use crate::command::{Pattern, PatternKind};

type BooleanVisitor<'a, 'e> = dyn FnMut(&mut Evaluator<'e>) -> Result<bool, ExecutionError> + 'a;

impl<'e> Evaluator<'e> {
    pub(super) fn resolved_pattern(
        &mut self,
        pattern: &Pattern,
    ) -> Result<(ResolvedPattern, Type), ExecutionError> {
        self.resolve_pattern_inner(pattern, &mut BTreeSet::new(), None)
    }
    pub(super) fn constructor_pattern_types(&self, name: &str, arity: usize) -> Vec<Type> {
        let qualified = name
            .rsplit_once("::")
            .filter(|(qualifier, _)| self.session.datatypes.contains_key(*qualifier));
        let (datatype, member) = if let Some((datatype, member)) = qualified {
            (Some(datatype), member)
        } else {
            let datatype = self.lookup(name).and_then(|binding| match &binding.value {
                Value::Constructor(constructor) => Some(constructor.datatype.as_str()),
                _ => None,
            });
            (datatype, name)
        };
        self.session
            .datatypes
            .iter()
            .filter(|(name, schema)| {
                datatype.is_none_or(|expected| expected == name.as_str())
                    && schema
                        .variants(member)
                        .any(|fields| fields.positional.len() == arity)
            })
            .map(|(name, schema)| {
                if schema.parameters.is_empty() {
                    Type::Named(name.clone())
                } else {
                    Type::Applied(name.clone(), schema.parameters.clone())
                }
            })
            .collect()
    }
    // CallOrTree.computeConstructorType leaves the pattern at node when none
    // of the constructor signatures accepts its statically untyped children.
    fn untyped_overloaded_node_pattern(&self, name: &str, children: &[Pattern]) -> bool {
        if name.contains("::")
            || children.is_empty()
            || !children.iter().all(|child| match &child.kind {
                PatternKind::Wildcard => true,
                PatternKind::Name(name) => self.lookup_variable(name).is_none(),
                _ => false,
            })
        {
            return false;
        }
        let mut datatypes = 0;
        for (datatype, schema) in &self.session.datatypes {
            if self
                .session
                .visible_types
                .as_ref()
                .is_some_and(|names| !names.contains(datatype))
            {
                continue;
            }
            let mut found = false;
            for fields in schema.variants(name) {
                if fields.positional.len() == children.len() {
                    if fields
                        .positional
                        .iter()
                        .all(|(ty, _)| Type::Value.is_subtype_of(ty))
                    {
                        return false;
                    }
                    found = true;
                }
            }
            datatypes += usize::from(found);
        }
        datatypes > 1
    }
    fn resolve_node_pattern(
        &mut self,
        name: &Pattern,
        children: &[Pattern],
        keywords: &[(String, Pattern)],
        introduced: &mut BTreeSet<String>,
        raw_tree: bool,
    ) -> Result<(R, Type), ExecutionError> {
        let name = self.resolve_pattern_inner(name, introduced, None)?.0;
        let mut resolved_children = Vec::new();
        for child in children {
            let child = if let PatternKind::Splice(inner) = &child.kind {
                if matches!(inner.kind, PatternKind::Typed(..)) {
                    return Err(self.error(
                        child.span,
                        "UnsupportedOperation",
                        "A typed splice in a node pattern is not supported by the pinned matcher.",
                    ));
                }
                inner.as_ref()
            } else {
                child
            };
            resolved_children.push(self.resolve_pattern_inner(child, introduced, None)?.0);
        }
        let mut resolved_keywords = Vec::new();
        let mut seen = BTreeSet::new();
        for (name, child) in keywords {
            if !seen.insert(name) {
                return Err(self.error(
                    child.span,
                    "RedeclaredField",
                    "A keyword pattern is specified twice.",
                ));
            }
            resolved_keywords.push((
                name.clone(),
                self.resolve_pattern_inner(child, introduced, None)?.0,
            ));
        }
        Ok((
            R::Node {
                name: Box::new(name),
                children: resolved_children,
                keywords: resolved_keywords,
                raw_tree,
            },
            Type::Node,
        ))
    }
    fn resolve_pattern_inner(
        &mut self,
        pattern: &Pattern,
        introduced: &mut BTreeSet<String>,
        container: Option<bool>,
    ) -> Result<(ResolvedPattern, Type), ExecutionError> {
        self.check(pattern.span)?;
        if let PatternKind::Name(name) = &pattern.kind {
            self.check_import_collision(name, pattern.span, false)?;
        }
        let (kind, ty) = match &pattern.kind {
            // Expression.Map.buildMatcher in the pinned interpreter.
            PatternKind::Map(_) => {
                return Err(self.error(
                    pattern.span,
                    "ImplementationError",
                    "Map in pattern not yet implemented",
                ))
            }
            PatternKind::Guarded(ty, inner) => {
                let ty = self.resolve_type(ty, pattern.span)?;
                let (inner, inner_type) =
                    self.resolve_pattern_inner(inner, introduced, container)?;
                let use_yield =
                    matches!(ty, Type::Syntax(_)) && inner_type.is_subtype_of(&Type::Str);
                (R::Guarded(ty.clone(), use_yield, Box::new(inner)), ty)
            }
            PatternKind::Descendant(child) => {
                let (child, ty) = self.resolve_pattern_inner(child, introduced, None)?;
                (
                    R::Descendant(Box::new(child), matches!(ty.unlabel(), Type::Syntax(_))),
                    Type::Value,
                )
            }
            PatternKind::Anti(child) => {
                let (child, ty) =
                    self.resolve_pattern_inner(child, &mut introduced.clone(), container)?;
                (R::Anti(Box::new(child)), ty)
            }
            PatternKind::Concrete(ty, parts) => {
                let (resolved, ty) = self.concrete_pattern(ty, parts, pattern.span)?;
                for part in parts {
                    if let crate::command::ConcretePart::Hole(_, name, _) = part {
                        if name != "_" {
                            introduced.insert(name.clone());
                        }
                    }
                }
                (resolved.kind, ty)
            }
            PatternKind::Regex(raw) => {
                let program = super::regex::Program::compile(
                    raw,
                    &|name| {
                        self.lookup_variable(name).map(|b| TypedValue {
                            value: b.value.clone(),
                            ty: b.ty.clone(),
                        })
                    },
                    self.interrupt,
                    Span {
                        start: pattern.span.start,
                        end: pattern.span.start + raw.chars().count(),
                    },
                )
                .map_err(|e| {
                    let span = if matches!(
                        e.kind,
                        "SyntaxError" | "UndeclaredVariable" | "UninitializedVariable"
                    ) {
                        self.current_span
                    } else {
                        e.span
                    };
                    self.error(span, e.kind, e.message)
                })?;
                introduced.extend(program.names.iter().cloned());
                (R::Regex(Arc::new(program)), Type::Str)
            }
            PatternKind::Wildcard => (
                R::Bind {
                    name: None,
                    ty: None,
                },
                Type::Value,
            ),
            PatternKind::Name(name) => {
                if introduced.contains(name) {
                    (
                        R::Bind {
                            name: Some(name.clone()),
                            ty: None,
                        },
                        Type::Value,
                    )
                } else if let Some(binding) = self.lookup_variable(name).cloned() {
                    if matches!(binding.value, Value::Uninitialized) {
                        introduced.insert(name.clone());
                        (
                            R::Bind {
                                name: Some(name.clone()),
                                ty: None,
                            },
                            binding.ty,
                        )
                    } else {
                        let ty = binding.ty.clone();
                        (
                            R::LivePin {
                                name: name.clone(),
                                initial: TypedValue {
                                    value: binding.value,
                                    ty: binding.ty,
                                },
                            },
                            ty,
                        )
                    }
                } else {
                    introduced.insert(name.clone());
                    (
                        R::Bind {
                            name: Some(name.clone()),
                            ty: None,
                        },
                        Type::Value,
                    )
                }
            }
            PatternKind::Typed(ty, name) => {
                let mut ty = self.resolve_type(ty, pattern.span)?;
                if let Some(set) = container {
                    ty = if set {
                        Type::Set(Box::new(ty))
                    } else {
                        Type::List(Box::new(ty))
                    };
                }
                let name = if name == "_" {
                    None
                } else {
                    introduced.insert(name.clone());
                    Some(name.clone())
                };
                (
                    R::Bind {
                        name,
                        ty: Some(ty.clone()),
                    },
                    ty,
                )
            }
            PatternKind::Literal(expression) => {
                if matches!(expression.kind, ExprKind::Location(_)) {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedPattern",
                        "Location literal patterns are not supported by the reference interpreter.",
                    ));
                }
                let supported = matches!(
                    expression.kind,
                    ExprKind::Integer(_)
                        | ExprKind::Rational(_)
                        | ExprKind::Real(_)
                        | ExprKind::Boolean(_)
                        | ExprKind::String(_)
                        | ExprKind::Interpolated(_)
                ) || matches!(
                    &expression.kind,
                    ExprKind::Unary(op, operand)
                        if op == "-" && matches!(
                            operand.kind,
                            ExprKind::Integer(_) | ExprKind::Rational(_) | ExprKind::Real(_)
                        )
                );
                if !supported {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedOperation",
                        "This pattern requires a supported literal.",
                    ));
                }
                let value = self.expr(expression)?;
                if let ExprKind::Interpolated(parts) = &expression.kind {
                    if let Some(StringPart::Text { span, .. }) = parts.last() {
                        self.current_span = *span;
                    }
                }
                let ty = value.ty.clone();
                (R::Literal(value.value), ty)
            }
            PatternKind::Tuple(children) => {
                let mut result = Vec::new();
                let mut types = Vec::new();
                for child in children {
                    let (p, t) = self.resolve_pattern_inner(child, introduced, None)?;
                    result.push(p);
                    types.push(t);
                }
                (R::Tuple(result), Type::Tuple(types))
            }
            PatternKind::List(children) | PatternKind::Set(children) => {
                let set = matches!(pattern.kind, PatternKind::Set(_));
                if set {
                    let mut names = BTreeSet::new();
                    for child in children {
                        let child = if let PatternKind::Splice(inner) = &child.kind {
                            inner.as_ref()
                        } else {
                            child
                        };
                        if let PatternKind::Typed(_, name) = &child.kind {
                            if name != "_" && !names.insert(name) {
                                return Err(self.error(
                                    self.trim_span(pattern.span),
                                    "RedeclaredVariable",
                                    format!(
                                        "Pattern variable {name:?} is declared twice in this set."
                                    ),
                                ));
                            }
                        }
                    }
                }
                let mut result = Vec::new();
                let mut element = Type::Void;
                for child in children {
                    let (mut p, t) = self.resolve_pattern_inner(
                        child,
                        introduced,
                        if matches!(child.kind, PatternKind::Splice(_)) {
                            Some(set)
                        } else {
                            None
                        },
                    )?;
                    if set {
                        if let R::LivePin { initial, .. } = &p.kind {
                            p.kind = R::Pin(initial.clone());
                        }
                    }
                    let t = if matches!(child.kind, PatternKind::Splice(_)) {
                        match t.unlabel() {
                            Type::List(t) | Type::Set(t) => *t.clone(),
                            Type::Map(key, _) => *key.clone(),
                            _ => Type::Value,
                        }
                    } else {
                        t
                    };
                    element = element.lub(&t);
                    result.push(p);
                }
                if set {
                    (R::Set(result), Type::Set(Box::new(element)))
                } else {
                    (R::List(result), Type::List(Box::new(element)))
                }
            }
            PatternKind::Splice(child) => {
                let Some(set) = container else {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedOperation",
                        "A splice pattern requires a list or set pattern.",
                    ));
                };
                let (p, t) = self.resolve_pattern_inner(child, introduced, Some(set))?;
                (R::Splice(Box::new(p)), t)
            }
            PatternKind::Becomes(ty, name, child) => {
                // Expression.buildMatcher constructs the inner matcher first.
                let (child, expected) = self.resolve_pattern_inner(child, introduced, container)?;
                let capture = Pattern {
                    kind: match ty {
                        Some(ty) => PatternKind::Typed(ty.clone(), name.clone()),
                        None if name == "_" => PatternKind::Wildcard,
                        None => PatternKind::Name(name.clone()),
                    },
                    span: pattern.span,
                };
                let (capture, _) = self.resolve_pattern_inner(&capture, introduced, container)?;
                (R::Becomes(Box::new(capture), Box::new(child)), expected)
            }
            PatternKind::Node(name, children, keywords) => {
                self.resolve_node_pattern(name, children, keywords, introduced, false)?
            }
            PatternKind::Constructor(name, children, keywords) => {
                let types = if self.untyped_overloaded_node_pattern(name, children) {
                    Vec::new()
                } else {
                    self.check_import_collision(name, pattern.span, keywords.is_empty())?;
                    self.constructor_pattern_types(name, children.len())
                };
                if types.is_empty() {
                    let raw_tree = matches!(
                        name.as_str(),
                        "appl"
                            | "amb"
                            | "char"
                            | "cycle"
                            | "Tree::appl"
                            | "Tree::amb"
                            | "Tree::char"
                            | "Tree::cycle"
                    );
                    let name = Pattern {
                        kind: PatternKind::Literal(Box::new(Expr {
                            kind: ExprKind::String(name.rsplit("::").next().unwrap().into()),
                            span: pattern.span,
                        })),
                        span: pattern.span,
                    };
                    let (kind, ty) =
                        self.resolve_node_pattern(&name, children, keywords, introduced, raw_tree)?;
                    return Ok((
                        ResolvedPattern {
                            kind,
                            span: pattern.span,
                        },
                        ty,
                    ));
                };
                let mut result = Vec::new();
                for child in children {
                    result.push(self.resolve_pattern_inner(child, introduced, None)?.0);
                }
                let mut resolved_keywords = Vec::new();
                let mut seen = BTreeSet::new();
                for (name, child) in keywords {
                    if !seen.insert(name) {
                        return Err(self.error(
                            child.span,
                            "RedeclaredField",
                            "A keyword pattern is specified twice.",
                        ));
                    }
                    let (child, _) = self.resolve_pattern_inner(child, introduced, None)?;
                    resolved_keywords.push((name.clone(), child));
                }
                let ty = types
                    .iter()
                    .fold(Type::Void, |ty, candidate| ty.lub(candidate));
                let datatypes = types
                    .into_iter()
                    .map(|ty| match ty {
                        Type::Named(name) | Type::Applied(name, _) => name,
                        _ => unreachable!("The pattern types are datatypes."),
                    })
                    .collect();
                (
                    R::Constructor {
                        datatypes,
                        name: name.rsplit("::").next().unwrap().into(),
                        fields: result,
                        keywords: resolved_keywords,
                    },
                    ty,
                )
            }
        };
        Ok((
            ResolvedPattern {
                kind,
                span: pattern.span,
            },
            ty,
        ))
    }
    fn prepare_match(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
        span: Span,
    ) -> Result<Matcher, ExecutionError> {
        let saved = self.current_span;
        let (resolved, expected) = self.resolved_pattern(pattern)?;
        let error_span = if has_interpolated_string(pattern) {
            self.current_span
        } else {
            span
        };
        self.current_span = saved;
        if (matches!(pattern.kind, PatternKind::Regex(_))
            && !matches!(subject.ty.unlabel(), Type::Str))
            || !pattern_may_match(&expected, &subject.ty)
        {
            return Err(self.error(
                error_span,
                "UnexpectedType",
                format!(
                    "Pattern type {} cannot match {}.",
                    expected.name(),
                    subject.ty.name()
                ),
            ));
        }
        Ok(Matcher::new(resolved, subject))
    }
    pub(super) fn install_matches(&mut self, bindings: &MatchBindings) {
        for (name, value) in bindings {
            self.insert(
                name.clone(),
                Binding {
                    ty: value.ty.clone(),
                    value: value.value.clone(),
                    inferred: true,
                    callable_declaration: false,
                },
            );
        }
    }
    pub(super) fn matcher_next(
        &mut self,
        matcher: &mut Matcher,
    ) -> Result<Option<MatchBindings>, ExecutionError> {
        matcher.use_dynamic_types(&self.dynamic_type_bindings);
        let interrupt = self.interrupt;
        let span = self.current_span;
        let evaluator = std::cell::RefCell::new(&mut *self);
        let mut field_error = None;
        let result = matcher.next(
            interrupt,
            &|name| {
                evaluator
                    .borrow()
                    .lookup_variable(name)
                    .map(|b| TypedValue {
                        value: b.value.clone(),
                        ty: b.ty.clone(),
                    })
            },
            &mut |value, name| {
                let mut e = evaluator.borrow_mut();
                let result = if let Value::Data {
                    declaration: Some(c),
                    ..
                } = &value.value
                {
                    if !c.keywords.iter().any(|k| k.name == name) && !c.keywords.is_empty() {
                        let span = c.keywords.last().unwrap().default.span;
                        e.keyword_default(value, name, span)
                    } else {
                        e.field_result(value, name, span)
                    }
                } else {
                    e.field_result(value, name, span)
                };
                result.map_err(|error| {
                    field_error = Some(error);
                    super::patterns::MatchError {
                        span,
                        kind: "UnsupportedOperation",
                        message: "The keyword field could not be evaluated.".into(),
                    }
                })
            },
        );
        if let Some(error) = field_error {
            return Err(error);
        }
        result.map_err(|e| self.error(e.span, e.kind, e.message))
    }
    fn walk_match(
        &mut self,
        pattern: &Pattern,
        subject: &Expr,
        negative: bool,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        let value = self.expr(subject)?;
        let error_span = self.current_span;
        let mut matcher = self.prepare_match(pattern, value, error_span)?;
        let scope = self.scope;
        let mut outcome = WalkResult::default();
        if negative {
            let matched = self.matcher_next(&mut matcher)?;
            self.install_matches(matched.as_ref().unwrap_or_else(|| matcher.last_bindings()));
            if matched.is_none() {
                outcome.matched = true;
                outcome.stopped = visit(self)?;
            } else {
                outcome.rejected = true;
            }
            return Ok(outcome);
        }
        loop {
            self.scope = scope;
            let previous_steps = matcher.steps();
            let Some(bindings) = self.matcher_next(&mut matcher)? else {
                self.install_matches(matcher.last_bindings());
                // ListPattern.next retains a final failed continuation after success.
                // Universal conditions observe that continuation in the reference.
                outcome.rejected = !outcome.matched
                    || pattern_has_list(pattern)
                    || matcher.steps() != previous_steps;
                return Ok(outcome);
            };
            self.install_matches(&bindings);
            outcome.matched = true;
            if visit(self)? {
                outcome.stopped = true;
                return Ok(outcome);
            }
        }
    }
    fn walk_enumerator(
        &mut self,
        pattern: &Pattern,
        iterable: &Expr,
        span: Span,
        mode: ClauseMode,
        fresh: bool,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        let subject = self.expr(iterable)?;
        let error_span = self.current_span;
        let syntax_elements = if matches!(subject.ty.unlabel(), Type::Syntax(_)) {
            Some(
                super::concrete::list_elements(&subject.value).ok_or_else(|| {
                    self.error(
                        iterable.span,
                        "NotEnumerable",
                        "This syntax tree cannot be enumerated.",
                    )
                })?,
            )
        } else {
            None
        };
        let element = match subject.ty.unlabel() {
            Type::Syntax(_) => {
                let mut element = Type::Void;
                for value in syntax_elements.as_ref().unwrap() {
                    element = element.lub(&value.ty());
                }
                element
            }
            Type::List(t) | Type::Set(t) => *t.clone(),
            Type::Map(key, _) => *key.clone(),
            // IteratorFactory.elementType: value for nodes, constructors, and tuples.
            // EnumeratorResult iterates shallowly: NodeChildIterator visits the positional
            // children and TupleElementIterator visits the tuple fields. A descendant pattern
            // then searches inside each child.
            Type::Tuple(_) | Type::Node | Type::Named(_) | Type::Applied(_, _) => Type::Value,
            Type::Value => {
                return Err(self.error(
                    iterable.span,
                    "NotEnumerable",
                    "The declared value type cannot be enumerated.",
                ));
            }
            _ => {
                return Err(self.error(
                    iterable.span,
                    "NotEnumerable",
                    "This generator requires a list, set, or map.",
                ));
            }
        };
        let (resolved, expected) = self.resolved_pattern(pattern)?;
        self.current_span = error_span;
        if !matches!(element.unlabel(), Type::Void) && !pattern_may_match(&expected, &element) {
            return Err(self.error(
                error_span,
                "UnexpectedType",
                "The pattern cannot match the collection element type.",
            ));
        }
        let values = if let Some(elements) = syntax_elements {
            elements.into()
        } else {
            match subject.value {
                Value::List(xs) | Value::Set(xs) => xs,
                Value::Map(entries) => entries.into_iter().map(|(key, _)| key).collect(),
                Value::Tuple(xs) => {
                    // IteratorFactory.make: the lub of the field types must be comparable
                    // with the pattern type.
                    if let Type::Tuple(fields) = subject.ty.unlabel() {
                        let lub = fields.iter().fold(Type::Void, |lub, field| lub.lub(field));
                        if !pattern_may_match(&expected, &lub) {
                            return Err(self.error(
                                error_span,
                                "UnexpectedType",
                                "The pattern cannot match the tuple field types.",
                            ));
                        }
                    }
                    xs
                }
                Value::Node { children, .. } => children,
                Value::Data { fields, .. } => fields,
                _ => {
                    return Err(self.error(
                        iterable.span,
                        "NotEnumerable",
                        "This generator requires a list, set, or map.",
                    ));
                }
            }
        };
        let parent = self.scope;
        let shared = if mode == ClauseMode::Any {
            parent
        } else {
            self.session.scopes.allocate(parent)
        };
        let result = (|| {
            let mut outcome = WalkResult::default();
            let mut last_accepted = false;
            let mut trailing_failure = false;
            for value in values {
                self.check(span)?;
                let mut matcher = Matcher::new(
                    resolved.clone(),
                    TypedValue {
                        value,
                        ty: element.clone(),
                    },
                );
                last_accepted = false;
                loop {
                    self.scope = shared;
                    let previous_steps = matcher.steps();
                    let Some(bindings) = self.matcher_next(&mut matcher)? else {
                        // EnumeratorResult skips failures until its final continuation.
                        trailing_failure =
                            pattern_has_list(pattern) || matcher.steps() != previous_steps;
                        self.install_matches(matcher.last_bindings());
                        break;
                    };
                    last_accepted = true;
                    self.scope = if fresh {
                        self.session.scopes.allocate(parent)
                    } else {
                        shared
                    };
                    self.install_matches(&bindings);
                    outcome.matched = true;
                    if visit(self)? {
                        outcome.stopped = true;
                        return Ok(outcome);
                    }
                }
            }
            outcome.rejected = !last_accepted || trailing_failure;
            Ok(outcome)
        })();
        if mode != ClauseMode::Any {
            self.scope = parent;
        }
        result
    }
    pub(super) fn boolean_value(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        let parent = self.scope;
        // Enumerator.interpret isolates bindings. Boolean backtracking shares them.
        if matches!(expression.kind, ExprKind::Enumerate(_, _)) {
            self.scope = self.session.scopes.allocate(parent);
        }
        let mut found = false;
        let result = self.walk_boolean(expression, &mut |_| {
            found = true;
            Ok(true)
        });
        if matches!(expression.kind, ExprKind::Enumerate(_, _)) {
            self.scope = parent;
        }
        result?;
        Ok(found)
    }
    fn isolated_boolean(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = self.boolean_value(expression);
        self.scope = parent;
        result
    }
    fn walk_boolean(
        &mut self,
        expression: &Expr,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        self.check(expression.span)?;
        match &expression.kind {
            ExprKind::Match(pattern, subject, negative) => {
                self.walk_match(pattern, subject, *negative, visit)
            }
            ExprKind::Enumerate(pattern, iterable) => self.walk_enumerator(
                pattern,
                iterable,
                expression.span,
                ClauseMode::Any,
                false,
                visit,
            ),
            ExprKind::Binary(op, left, right) if op == "&&" => {
                let mut outcome = WalkResult::default();
                let left_result = self.walk_boolean(left, &mut |e| {
                    let right_result = e.walk_boolean(right, visit)?;
                    outcome.matched |= right_result.matched;
                    outcome.rejected = right_result.rejected;
                    outcome.stopped |= right_result.stopped;
                    Ok(right_result.stopped)
                })?;
                outcome.rejected |= left_result.rejected || !left_result.matched;
                Ok(outcome)
            }
            ExprKind::Binary(op, left, right) if op == "||" => {
                let parent = self.scope;
                self.scope = self.session.scopes.allocate(parent);
                let left_result = self.walk_boolean(left, visit);
                let left_result = match left_result {
                    Ok(r) => r,
                    Err(e) => {
                        self.scope = parent;
                        return Err(e);
                    }
                };
                if left_result.stopped {
                    return Ok(left_result);
                }
                self.scope = parent;
                let right_result = self.walk_boolean(right, visit)?;
                Ok(WalkResult {
                    matched: left_result.matched || right_result.matched,
                    rejected: left_result.rejected || right_result.rejected,
                    stopped: right_result.stopped,
                })
            }
            ExprKind::Unary(op, inner) if op == "!" => {
                if !self.isolated_boolean(inner)? {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    Ok(WalkResult {
                        matched: false,
                        rejected: true,
                        stopped: false,
                    })
                }
            }
            ExprKind::Binary(op, left, right) if op == "==>" => {
                if !self.isolated_boolean(left)? {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    self.walk_boolean(right, visit)
                }
            }
            ExprKind::Binary(op, left, right) if op == "<==>" => {
                if contains_match(left) || contains_match(right) {
                    return Err(self.error(
                        expression.span,
                        "UnsupportedOperation",
                        "Matching or enumeration inside Boolean equivalence is not supported yet.",
                    ));
                }
                let a = self.isolated_boolean(left)?;
                let b = self.isolated_boolean(right)?;
                if a == b {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    Ok(WalkResult {
                        matched: false,
                        rejected: true,
                        stopped: false,
                    })
                }
            }
            _ => {
                let value = self.expr(expression)?;
                let (Value::Boolean(value), Type::Bool) = (&value.value, value.ty.unlabel()) else {
                    return Err(self.error(
                        expression.span,
                        "UnexpectedType",
                        "The condition must have type bool.",
                    ));
                };
                if *value {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    Ok(WalkResult {
                        matched: false,
                        rejected: true,
                        stopped: false,
                    })
                }
            }
        }
    }
    pub(super) fn walk_condition_clauses(
        &mut self,
        clauses: &[Clause],
        index: usize,
        mode: ClauseMode,
        visit: &mut dyn FnMut(&mut Self) -> Result<bool, ExecutionError>,
    ) -> Result<WalkResult, ExecutionError> {
        if index == clauses.len() {
            return Ok(WalkResult {
                matched: true,
                rejected: false,
                stopped: visit(self)?,
            });
        }
        match &clauses[index] {
            Clause::Filter(expression) => {
                let parent = self.scope;
                if mode != ClauseMode::Any {
                    self.scope = self.session.scopes.allocate(parent);
                }
                let mut aggregate = WalkResult::default();
                let result = self.walk_boolean(expression, &mut |e| {
                    let previous = e.scope;
                    if matches!(mode, ClauseMode::Fresh | ClauseMode::Universal)
                        && index + 1 == clauses.len()
                    {
                        e.scope = e.snapshot_binding_scope(parent, previous);
                    }
                    let result = e.walk_condition_clauses(clauses, index + 1, mode, visit);
                    e.scope = previous;
                    let result = result?;
                    aggregate.matched |= result.matched;
                    aggregate.rejected |= result.rejected;
                    aggregate.stopped |= result.stopped;
                    Ok(result.stopped)
                });
                self.scope = parent;
                let result = result?;
                if !result.matched || (mode == ClauseMode::Universal && result.rejected) {
                    aggregate.rejected = true;
                    aggregate.stopped = mode == ClauseMode::Universal;
                }
                Ok(aggregate)
            }
            Clause::Bind {
                pattern,
                iterable,
                span,
            } => {
                let mut aggregate = WalkResult::default();
                let result = self.walk_enumerator(
                    pattern,
                    iterable,
                    *span,
                    mode,
                    matches!(mode, ClauseMode::Fresh | ClauseMode::Universal)
                        && index + 1 == clauses.len(),
                    &mut |e| {
                        let result = e.walk_condition_clauses(clauses, index + 1, mode, visit)?;
                        aggregate.matched |= result.matched;
                        aggregate.rejected |= result.rejected;
                        aggregate.stopped |= result.stopped;
                        Ok(result.stopped)
                    },
                )?;
                if !result.stopped
                    && (!result.matched || (mode == ClauseMode::Universal && result.rejected))
                {
                    aggregate.rejected = true;
                    aggregate.stopped = mode == ClauseMode::Universal;
                }
                Ok(aggregate)
            }
        }
    }
    fn snapshot_binding_scope(&mut self, parent: usize, mut scope: usize) -> usize {
        let mut bindings = BTreeMap::new();
        while scope != parent {
            let s = self.session.scopes.get(scope);
            for (name, value) in &s.bindings {
                bindings
                    .entry(name.clone())
                    .or_insert_with(|| value.clone());
            }
            let Some(next) = s.parent else {
                break;
            };
            scope = next;
        }
        let result = self.session.scopes.allocate(parent);
        self.session.scopes.get_mut(result).bindings = bindings;
        result
    }
    pub(super) fn condition_statement(
        &mut self,
        clauses: &[Clause],
        yes: &Stmt,
        no: Option<&Stmt>,
        label: Option<&str>,
    ) -> Result<Flow, ExecutionError> {
        let parent = self.scope;
        let mut value = None;
        let result = self.walk_condition_clauses(clauses, 0, ClauseMode::Shared, &mut |e| {
            let flow = e.control_stmt(yes)?;
            if matches!(&flow,Flow::Fail(target) if target.is_none()||target.as_deref()==label) {
                return Ok(false);
            }
            value = Some(flow);
            Ok(true)
        });
        self.scope = parent;
        result?;
        if let Some(value) = value {
            Ok(value)
        } else if let Some(no) = no {
            self.control_stmt(no)
        } else {
            Ok(Flow::Value(TypedValue::plain(Value::Void)))
        }
    }
}
fn pattern_may_match(a: &Type, b: &Type) -> bool {
    if a.is_subtype_of(b) && b.is_subtype_of(a) {
        return true;
    }
    if matches!(a.unlabel(), Type::Void) || matches!(b.unlabel(), Type::Void) {
        return false;
    }
    if a.is_subtype_of(b) || b.is_subtype_of(a) {
        return true;
    }
    match (a.unlabel(), b.unlabel()) {
        (Type::List(a), Type::List(b)) | (Type::Set(a), Type::Set(b)) => pattern_may_match(a, b),
        (Type::Map(ak, av), Type::Map(bk, bv)) => {
            pattern_may_match(ak, bk) && pattern_may_match(av, bv)
        }
        (Type::Tuple(a), Type::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).any(|(a, b)| pattern_may_match(a, b))
        }
        _ => false,
    }
}
fn contains_match(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Match(_, _, _) | ExprKind::Enumerate(_, _) => true,
        ExprKind::Unary(_, e) => contains_match(e),
        ExprKind::Binary(_, a, b) => contains_match(a) || contains_match(b),
        _ => false,
    }
}

fn pattern_has_list(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::List(_) => true,
        PatternKind::Tuple(xs) | PatternKind::Set(xs) => xs.iter().any(pattern_has_list),
        PatternKind::Constructor(_, xs, keywords) | PatternKind::Node(_, xs, keywords) => {
            xs.iter().any(pattern_has_list) || keywords.iter().any(|(_, p)| pattern_has_list(p))
        }
        PatternKind::Splice(p) | PatternKind::Becomes(_, _, p) | PatternKind::Guarded(_, p) => {
            pattern_has_list(p)
        }
        _ => false,
    }
}

pub(super) fn has_interpolated_string(pattern: &Pattern) -> bool {
    let mut pending = vec![pattern];
    while let Some(pattern) = pending.pop() {
        match &pattern.kind {
            PatternKind::Literal(expression)
                if matches!(expression.kind, ExprKind::Interpolated(_)) =>
            {
                return true;
            }
            PatternKind::Tuple(children)
            | PatternKind::List(children)
            | PatternKind::Set(children) => pending.extend(children),
            PatternKind::Splice(child)
            | PatternKind::Becomes(_, _, child)
            | PatternKind::Anti(child)
            | PatternKind::Guarded(_, child) => pending.push(child),
            PatternKind::Node(name, children, keywords) => {
                pending.push(name);
                pending.extend(children);
                pending.extend(keywords.iter().map(|(_, p)| p));
            }
            PatternKind::Constructor(_, children, keywords) => {
                pending.extend(children);
                pending.extend(keywords.iter().map(|(_, p)| p));
            }
            _ => {}
        }
    }
    false
}
