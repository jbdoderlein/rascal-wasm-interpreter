//! Enumerate structural matches through session lookup and field callbacks.

use super::*;

#[derive(Clone, Debug)]
pub(crate) struct ResolvedPattern {
    pub span: Span,
    /// Shared, because a syntax tree node keeps its resolved pattern for later matches.
    pub kind: crate::shared::Shared<ResolvedPatternKind>,
}

#[derive(Clone, Debug)]
pub(crate) enum ResolvedPatternKind {
    Bind {
        name: Option<crate::name::Ident>,
        ty: Option<Type>,
    },
    ConcreteListBind {
        name: Option<crate::name::Ident>,
        symbol: crate::grammar_values::SyntaxType,
    },
    Pin(TypedValue),
    LivePin {
        name: crate::name::Ident,
        initial: TypedValue,
    },
    Literal(Value),
    Regex(Arc<super::regex::Program>),
    Guarded(Type, bool, Box<ResolvedPattern>),
    Descendant(Box<ResolvedPattern>, bool),
    Anti(Box<ResolvedPattern>),
    Concrete {
        production: Value,
        list_stride: Option<usize>,
        children: crate::shared::Shared<Vec<ResolvedPattern>>,
    },
    Tuple(Vec<ResolvedPattern>),
    List(Arc<Vec<ResolvedPattern>>),
    Set(Vec<ResolvedPattern>),
    Splice(Box<ResolvedPattern>),
    Becomes(Box<ResolvedPattern>, Box<ResolvedPattern>),
    Node {
        name: Box<ResolvedPattern>,
        children: Vec<ResolvedPattern>,
        keywords: Vec<(String, ResolvedPattern)>,
        raw_tree: bool,
    },
    Constructor {
        datatypes: Vec<String>,
        name: String,
        fields: Vec<ResolvedPattern>,
        keywords: Vec<(String, ResolvedPattern)>,
    },
}

impl ResolvedPatternKind {
    /// Tell if a match reads the static type of the subject. That type can cost a
    /// visit of the whole value.
    pub(super) fn reads_type(&self) -> bool {
        match self {
            Self::Bind { name, ty } => name.is_some() && ty.is_none(),
            Self::Pin(_) | Self::Literal(_) | Self::Tuple(_) | Self::Constructor { .. } => false,
            _ => true,
        }
    }
    fn list_splice_minimum(&self) -> Option<usize> {
        use crate::grammar_values::SyntaxType;
        match self {
            Self::Splice(_) => Some(0),
            Self::ConcreteListBind { symbol, .. } => Some(usize::from(matches!(
                symbol,
                SyntaxType::Iter(_, true) | SyntaxType::Separated(_, _, true)
            ))),
            _ => None,
        }
    }
}

pub(super) type MatchBindings = crate::shared::Shared<crate::name_map::NameMap<TypedValue>>;

#[derive(Clone, Debug)]
pub(super) struct MatchError {
    pub span: Span,
    pub kind: &'static str,
    pub message: String,
}

#[derive(Clone, Debug)]
enum Task {
    RegexBindings(MatchBindings),
    Match(ResolvedPattern, TypedValue),
    List {
        patterns: Arc<Vec<ResolvedPattern>>,
        values: crate::shared::Shared<crate::entries::Elements>,
        pattern: usize,
        value: usize,
        stride: usize,
    },
    Set {
        patterns: Arc<Vec<ResolvedPattern>>,
        values: crate::shared::Shared<crate::entries::Elements>,
        pattern: usize,
        remaining: Vec<usize>,
        ty: Type,
    },
}

impl Task {
    fn matching(pattern: ResolvedPattern, value: TypedValue) -> Self {
        Self::Match(pattern, value)
    }
}

// Each frame retains one cursor, not a collection of alternatives.
struct Choice {
    pending: Vec<Task>,
    bindings: MatchBindings,
    task: Task,
    cursor: Cursor,
}

enum Cursor {
    Regex(Box<super::regex::Cursor>),
    Descendants {
        pending: Vec<(Value, bool)>,
        syntax: bool,
        visited_ambiguities: Vec<Value>,
    },
    Length {
        next: usize,
        max: usize,
    },
    Element {
        next: usize,
        end: usize,
    },
    Subset {
        bits: Vec<bool>,
        done: bool,
    },
}

pub(super) struct Matcher {
    pending: Vec<Task>,
    choices: Vec<Choice>,
    bindings: MatchBindings,
    last: Option<MatchBindings>,
    dynamic_types: crate::VecMap<Type>,
    bind_formal_types: bool,
    resume: bool,
    finished: bool,
    span: Span,
    steps: u64,
}

impl Matcher {
    pub(super) fn new(pattern: ResolvedPattern, subject: TypedValue) -> Self {
        Self {
            span: pattern.span,
            steps: 0,
            pending: vec![Task::matching(pattern, subject)],
            choices: Vec::new(),
            bindings: MatchBindings::default(),
            last: None,
            dynamic_types: crate::VecMap::new(),
            bind_formal_types: false,
            resume: false,
            finished: false,
        }
    }

    pub(super) fn steps(&self) -> u64 {
        self.steps
    }

    pub(super) fn last_bindings(&self) -> &MatchBindings {
        self.last.as_ref().unwrap_or(&self.bindings)
    }

    pub(super) fn bind_formal_types(&mut self, bindings: crate::VecMap<Type>) {
        // RascalFunction keeps this environment until the whole formal is exhausted.
        self.bind_formal_types = true;
        self.dynamic_types = bindings;
    }

    pub(super) fn use_dynamic_types(&mut self, bindings: &crate::VecMap<Type>) {
        if !self.bind_formal_types {
            self.dynamic_types.clone_from(bindings);
        }
    }

    pub(super) fn dynamic_types(&self) -> &crate::VecMap<Type> {
        &self.dynamic_types
    }

    pub(super) fn next(
        &mut self,
        interrupt: &dyn Fn() -> bool,
        lookup: &dyn Fn(&str) -> Option<TypedValue>,
        field: &mut dyn FnMut(&TypedValue, &str) -> Result<TypedValue, MatchError>,
    ) -> Result<Option<MatchBindings>, MatchError> {
        if self.finished {
            return Ok(None);
        }
        check_interrupt(interrupt, self.span)?;
        if self.resume {
            self.resume = false;
            if !self.advance(interrupt)? {
                self.finished = true;
                return Ok(None);
            }
        }
        loop {
            check_interrupt(interrupt, self.span)?;
            let Some(task) = self.pending.pop() else {
                self.last = Some(self.bindings.clone());
                self.resume = true;
                return Ok(Some(self.bindings.clone()));
            };
            self.steps = self.steps.saturating_add(1);
            if !self.step(task, interrupt, lookup, field)? {
                self.last = Some(self.bindings.clone());
                if !self.advance(interrupt)? {
                    self.finished = true;
                    return Ok(None);
                }
            }
        }
    }

    fn choice(&mut self, task: Task, cursor: Cursor) {
        self.choices.push(Choice {
            pending: self.pending.clone(),
            bindings: self.bindings.clone(),
            task,
            cursor,
        });
    }

    fn advance(&mut self, interrupt: &dyn Fn() -> bool) -> Result<bool, MatchError> {
        while let Some(choice) = self.choices.last_mut() {
            check_interrupt(interrupt, self.span)?;
            if let Some(tasks) = choice.next(interrupt, self.span)? {
                self.pending = choice.pending.clone();
                self.pending.extend(tasks);
                self.bindings = choice.bindings.clone();
                return Ok(true);
            }
            self.choices.pop();
        }
        Ok(false)
    }

    fn step(
        &mut self,
        task: Task,
        interrupt: &dyn Fn() -> bool,
        lookup: &dyn Fn(&str) -> Option<TypedValue>,
        field: &mut dyn FnMut(&TypedValue, &str) -> Result<TypedValue, MatchError>,
    ) -> Result<bool, MatchError> {
        match task {
            Task::RegexBindings(bindings) => {
                self.bindings.extend(bindings);
                Ok(true)
            }
            Task::Match(pattern, subject) => {
                self.span = pattern.span;
                match &*pattern.kind {
                    ResolvedPatternKind::Anti(child) => {
                        if !can_start_match(child, &subject.value, interrupt)? {
                            return Ok(false);
                        }
                        let mut probe = Self::new((**child).clone(), subject);
                        probe.bindings = self.bindings.clone();
                        probe.dynamic_types = self.dynamic_types.clone();
                        probe.bind_formal_types = self.bind_formal_types;
                        Ok(probe.next(interrupt, lookup, field)?.is_none())
                    }
                    ResolvedPatternKind::Descendant(child, syntax) => {
                        let value = subject.value.clone();
                        self.choice(
                            Task::matching((**child).clone(), subject),
                            Cursor::Descendants {
                                pending: vec![(value, false)],
                                syntax: *syntax,
                                visited_ambiguities: Vec::new(),
                            },
                        );
                        Ok(false)
                    }
                    ResolvedPatternKind::Concrete {
                        production,
                        children,
                        list_stride,
                    } => {
                        let Some((actual, args)) =
                            super::concrete::tree_application(&subject.value)
                        else {
                            return Ok(false);
                        };
                        if !equal(production, actual, interrupt, pattern.span)? {
                            return Ok(false);
                        }
                        // ConcreteApplicationPattern matches literal trees by production.
                        if super::concrete::tree_symbol(&subject.value).is_some_and(|symbol| {
                            super::concrete::parts(symbol, "Symbol", "lit").is_some()
                                || super::concrete::parts(symbol, "Symbol", "cilit").is_some()
                        }) {
                            return Ok(true);
                        }
                        if let Some(stride) = *list_stride {
                            if children
                                .iter()
                                .any(|child| child.kind.list_splice_minimum().is_some())
                            {
                                self.pending.push(Task::List {
                                    patterns: Arc::new(children.to_vec()),
                                    values: args.to_vec().into(),
                                    pattern: 0,
                                    value: 0,
                                    stride,
                                });
                                return Ok(true);
                            }
                            return self.fields(
                                children,
                                args.iter().step_by(stride).cloned().collect(),
                                interrupt,
                                pattern.span,
                            );
                        }
                        let args = args
                            .iter()
                            .filter(|a| !super::concrete::is_layout(a))
                            .cloned()
                            .collect();
                        self.fields(children, args, interrupt, pattern.span)
                    }
                    ResolvedPatternKind::ConcreteListBind { name, symbol } => {
                        let Some(value) = super::concrete::capture_list(&subject.value, symbol)
                        else {
                            return Ok(false);
                        };
                        if let Some(name) = name {
                            self.bindings.insert(
                                *name,
                                TypedValue {
                                    value,
                                    ty: Type::Syntax(symbol.clone()),
                                },
                            );
                        }
                        Ok(true)
                    }
                    ResolvedPatternKind::Guarded(ty, use_yield, inner) => {
                        if !dynamic_matches(&subject.value, ty, interrupt, pattern.span)? {
                            return Ok(false);
                        }
                        let subject = if *use_yield {
                            let Some(text) = subject.value.tree_yield() else {
                                return Ok(false);
                            };
                            TypedValue::plain(Value::String(text))
                        } else {
                            subject
                        };
                        self.pending
                            .push(Task::matching((**inner).clone(), subject));
                        Ok(true)
                    }
                    ResolvedPatternKind::Bind { name, ty } => {
                        if let Some(ty) = ty {
                            if !dynamic_matches(&subject.value, ty, interrupt, pattern.span)? {
                                return Ok(false);
                            }
                            if self.bind_formal_types {
                                if !crate::generics::match_dynamic_type(
                                    ty,
                                    &subject.value,
                                    &mut self.dynamic_types,
                                ) {
                                    return Ok(false);
                                }
                            } else if !self.dynamic_types.is_empty()
                                && crate::generics::has_parameters(ty)
                            {
                                let expected = crate::generics::substitute(ty, &self.dynamic_types);
                                if !dynamic_matches(
                                    &subject.value,
                                    &expected,
                                    interrupt,
                                    pattern.span,
                                )? {
                                    return Ok(false);
                                }
                            }
                        }
                        if let Some(name) = name {
                            if ty.is_none() {
                                if let Some(bound) = self.bindings.get(*name) {
                                    return pin_matches(
                                        &subject.value,
                                        &bound.value,
                                        interrupt,
                                        pattern.span,
                                    );
                                }
                            }
                            self.bindings.insert(
                                *name,
                                TypedValue {
                                    value: subject.value,
                                    ty: ty.clone().unwrap_or(subject.ty),
                                },
                            );
                        }
                        Ok(true)
                    }
                    ResolvedPatternKind::Pin(pin) => {
                        equal(&pin.value, &subject.value, interrupt, pattern.span)
                    }
                    ResolvedPatternKind::LivePin { name, .. } => {
                        // QualifiedNamePattern:136 reads the environment for each attempt.
                        let pin = lookup(name).ok_or_else(|| MatchError {
                            span: pattern.span,
                            kind: "UndeclaredVariable",
                            message: format!("Variable {name} is not declared."),
                        })?;
                        if matches!(pin.value, Value::Uninitialized) {
                            return Err(MatchError {
                                span: pattern.span,
                                kind: "UninitializedVariable",
                                message: format!("Variable {name} is not initialized."),
                            });
                        }
                        pin_matches(&subject.value, &pin.value, interrupt, pattern.span)
                    }
                    ResolvedPatternKind::Regex(program) => {
                        let Value::String(text) = subject.value else {
                            return Ok(false);
                        };
                        for name in &program.names {
                            self.bindings.insert(
                                name.clone().into(),
                                TypedValue::plain(Value::String(String::new())),
                            );
                        }
                        let cursor = program.cursor(text, pattern.span)?;
                        self.choice(
                            Task::RegexBindings(MatchBindings::default()),
                            Cursor::Regex(Box::new(cursor)),
                        );
                        Ok(false)
                    }
                    ResolvedPatternKind::Literal(value) => {
                        if !matches!(
                            value,
                            Value::Integer(_)
                                | Value::Rational(_)
                                | Value::Real(_)
                                | Value::Location(_)
                                | Value::Boolean(_)
                                | Value::String(_)
                        ) {
                            return Err(MatchError {
                                span: pattern.span,
                                kind: "UnsupportedOperation",
                                message: "This literal pattern is not supported.".into(),
                            });
                        }
                        if let (Value::Rational(a), Value::Rational(b)) = (value, &subject.value) {
                            return a.compare(b).map(|order| order.is_eq()).map_err(|message| {
                                MatchError {
                                    span: pattern.span,
                                    kind: "ArithmeticException",
                                    message: message.into(),
                                }
                            });
                        }
                        if let (Value::Real(a), Value::Real(b)) = (value, &subject.value) {
                            return a.cmp(b).map(|o| o == std::cmp::Ordering::Equal).map_err(
                                |message| MatchError {
                                    span: pattern.span,
                                    kind: "ResourceLimit",
                                    message: message.into(),
                                },
                            );
                        }
                        equal(value, &subject.value, interrupt, pattern.span)
                    }
                    ResolvedPatternKind::Tuple(patterns) => {
                        let Value::Tuple(values) = subject.value else {
                            return Ok(false);
                        };
                        self.fields(patterns, values, interrupt, pattern.span)
                    }
                    ResolvedPatternKind::Becomes(capture, child) => {
                        // VariableBecomesPattern.next matches the child before the capture.
                        self.pending
                            .push(Task::matching((**capture).clone(), subject.clone()));
                        self.pending
                            .push(Task::matching((**child).clone(), subject));
                        Ok(true)
                    }
                    ResolvedPatternKind::Node {
                        name,
                        children,
                        keywords,
                        raw_tree,
                    } => {
                        let (actual_name, values, actual_keywords) = match &subject.value {
                            Value::Node {
                                name,
                                children,
                                keywords,
                            } => (name.as_str(), children.clone(), keywords),
                            Value::Data {
                                datatype,
                                constructor,
                                keywords,
                                ..
                            } if !raw_tree && datatype == "Tree" && constructor == "appl" => {
                                let Some(name) = super::concrete::constructor_name(&subject.value)
                                else {
                                    return Ok(false);
                                };
                                let Some(arguments) =
                                    super::concrete::constructor_arguments(&subject.value)
                                else {
                                    return Ok(false);
                                };
                                (name, arguments.into(), keywords)
                            }
                            Value::Data {
                                constructor,
                                fields,
                                keywords,
                                ..
                            } => (constructor.as_str(), fields.clone(), keywords),
                            _ => return Ok(false),
                        };
                        if !self.step(
                            Task::matching(
                                (**name).clone(),
                                TypedValue::plain(Value::String(actual_name.into())),
                            ),
                            interrupt,
                            lookup,
                            field,
                        )? {
                            return Ok(false);
                        }
                        if children.len() != values.len() {
                            return Ok(false);
                        }
                        let mut tasks = Vec::new();
                        for (name, child) in keywords {
                            check_interrupt(interrupt, child.span)?;
                            let value = if let Some(value) = actual_keywords.get(name) {
                                TypedValue {
                                    value: value.clone(),
                                    ty: Type::Value,
                                }
                            } else if let Value::Data {
                                declaration: Some(_),
                                ..
                            } = &subject.value
                            {
                                field(&TypedValue::plain(subject.value.clone()), name)?
                            } else {
                                return Ok(false);
                            };
                            tasks.push(Task::matching(child.clone(), value));
                        }
                        self.pending.extend(tasks.into_iter().rev());
                        self.fields(children, values, interrupt, pattern.span)?;
                        Ok(true)
                    }
                    ResolvedPatternKind::Constructor {
                        datatypes,
                        name,
                        fields,
                        keywords,
                    } => {
                        let tree = tree_as_node(name, &subject.value);
                        let (actual, constructor, values, general_keywords) = match &subject.value {
                            _ if tree.is_some() => {
                                let (label, arguments) = tree.as_ref().unwrap();
                                (None, label.as_str(), arguments, None)
                            }
                            Value::Data {
                                datatype,
                                constructor,
                                fields,
                                ..
                            } => (Some(datatype), constructor.as_str(), fields, None),
                            Value::Node {
                                name,
                                children,
                                keywords,
                            } => (None, name.as_str(), children, Some(keywords)),
                            _ => return Ok(false),
                        };
                        // The pinned ReifiedTypePattern does not match the specialized type value.
                        // Reference: mr-reconstruction-pattern in module-reification-results.json.
                        if datatypes.as_slice() == ["type"] {
                            return Ok(false);
                        }
                        if actual.is_some_and(|actual| !datatypes.iter().any(|name| actual == name))
                            || name != constructor
                            || fields.len() != values.len()
                        {
                            return Ok(false);
                        }
                        // NodePattern.initMatch evaluates requested keyword defaults before search.
                        let mut keyword_tasks = Vec::new();
                        let dynamic_subject = TypedValue::plain(subject.value.clone());
                        for (name, child) in keywords {
                            check_interrupt(interrupt, child.span)?;
                            let value = if let Some(keywords) = general_keywords {
                                let Some(value) = keywords.get(name) else {
                                    return Ok(false);
                                };
                                TypedValue {
                                    value: value.clone(),
                                    ty: Type::Value,
                                }
                            } else {
                                field(&dynamic_subject, name)?
                            };
                            keyword_tasks.push(Task::matching(child.clone(), value));
                        }
                        self.pending.extend(keyword_tasks.into_iter().rev());
                        self.fields(fields, values.clone(), interrupt, pattern.span)
                    }
                    ResolvedPatternKind::List(patterns) => {
                        let Value::List(values) = subject.value else {
                            return Ok(false);
                        };
                        self.pending.push(Task::List {
                            patterns: patterns.clone(),
                            values,
                            pattern: 0,
                            value: 0,
                            stride: 1,
                        });
                        Ok(true)
                    }
                    ResolvedPatternKind::Set(patterns) => {
                        let Value::Set(values) = subject.value else {
                            return Ok(false);
                        };
                        check_set_patterns(patterns)?;
                        let patterns = set_patterns(patterns, interrupt, pattern.span)?;
                        // Only a splice reads the type of the whole set.
                        let ty = if patterns
                            .iter()
                            .any(|p| matches!(&*p.kind, ResolvedPatternKind::Splice(_)))
                        {
                            Value::Set(values.clone()).ty()
                        } else {
                            Type::Void
                        };
                        let remaining = (0..values.len()).collect();
                        self.pending.push(Task::Set {
                            patterns: Arc::new(patterns),
                            values,
                            pattern: 0,
                            remaining,
                            ty,
                        });
                        Ok(true)
                    }
                    ResolvedPatternKind::Splice(_) => Err(MatchError {
                        span: pattern.span,
                        kind: "UnsupportedOperation",
                        message: "A splice requires a list or set pattern.".into(),
                    }),
                }
            }
            Task::List {
                ref patterns,
                ref values,
                pattern,
                value,
                stride,
            } => {
                let count = values.len().div_ceil(stride);
                if pattern == patterns.len() {
                    return Ok(value == count);
                }
                if let Some(min) = patterns[pattern].kind.list_splice_minimum() {
                    let mut required = 0;
                    for p in &patterns[pattern + 1..] {
                        check_interrupt(interrupt, p.span)?;
                        required += p.kind.list_splice_minimum().unwrap_or(1);
                    }
                    let Some(max) = count.checked_sub(value + required) else {
                        return Ok(false);
                    };
                    if max < min {
                        return Ok(false);
                    }
                    let next = if pattern + 1 == patterns.len() {
                        max
                    } else {
                        min
                    };
                    self.choice(task, Cursor::Length { next, max });
                    // The normal failure path starts the new choice.
                    Ok(false)
                } else if value < count {
                    let child = Task::matching(
                        patterns[pattern].clone(),
                        TypedValue::plain(values[value * stride].clone()),
                    );
                    self.pending.push(Task::List {
                        patterns: patterns.clone(),
                        values: values.clone(),
                        pattern: pattern + 1,
                        value: value + 1,
                        stride,
                    });
                    self.pending.push(child);
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Task::Set {
                ref patterns,
                ref values,
                ref remaining,
                ref ty,
                pattern,
            } => {
                if pattern == patterns.len() {
                    return Ok(remaining.is_empty());
                }
                if let ResolvedPatternKind::Pin(pin) = &*patterns[pattern].kind {
                    // SetPattern keeps initialized fixed elements in a strict set.
                    for (position, &index) in remaining.iter().enumerate() {
                        if equal(
                            &pin.value,
                            &values[index],
                            interrupt,
                            patterns[pattern].span,
                        )? {
                            let mut next = remaining.clone();
                            next.remove(position);
                            self.pending.push(Task::Set {
                                patterns: patterns.clone(),
                                values: values.clone(),
                                pattern: pattern + 1,
                                remaining: next,
                                ty: ty.clone(),
                            });
                            return Ok(true);
                        }
                    }
                    return Ok(false);
                }
                let cursor = if matches!(*patterns[pattern].kind, ResolvedPatternKind::Splice(_)) {
                    Cursor::Subset {
                        bits: vec![pattern + 1 == patterns.len(); remaining.len()],
                        done: false,
                    }
                } else {
                    // A last variable cannot match a set with more elements. The failure
                    // shows only the state of the last attempt, so make only that one.
                    let fails = pattern + 1 == patterns.len()
                        && remaining.len() > 1
                        && matches!(*patterns[pattern].kind, ResolvedPatternKind::Bind { .. });
                    Cursor::Element {
                        next: if fails { remaining.len() - 1 } else { 0 },
                        end: remaining.len(),
                    }
                };
                self.choice(task, cursor);
                Ok(false)
            }
        }
    }

    fn fields(
        &mut self,
        patterns: &[ResolvedPattern],
        values: crate::shared::Shared<crate::entries::Elements>,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<bool, MatchError> {
        if patterns.len() != values.len() {
            return Ok(false);
        }
        // TuplePattern:70 and NodePattern:139 use each child's dynamic type.
        for (pattern, value) in patterns.iter().zip(values.iter()).rev() {
            check_interrupt(interrupt, span)?;
            // A wildcard matches each value.
            if matches!(
                &*pattern.kind,
                ResolvedPatternKind::Bind {
                    name: None,
                    ty: None
                }
            ) {
                continue;
            }
            let ty = if pattern.kind.reads_type() {
                value.ty()
            } else {
                Type::Value
            };
            let value = value.clone();
            self.pending
                .push(Task::matching(pattern.clone(), TypedValue { value, ty }));
        }
        Ok(true)
    }
}

impl Choice {
    fn next(
        &mut self,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<Option<Vec<Task>>, MatchError> {
        match (&self.task, &mut self.cursor) {
            (
                Task::Match(pattern, _),
                Cursor::Descendants {
                    pending,
                    syntax,
                    visited_ambiguities,
                },
            ) => {
                'descendants: while let Some((value, ready)) = pending.pop() {
                    check_interrupt(interrupt, span)?;
                    if ready {
                        return Ok(Some(vec![Task::matching(
                            pattern.clone(),
                            TypedValue::plain(value),
                        )]));
                    }
                    let children = if let Some(alternatives) = ambiguity_children(&value) {
                        // DescendantReader visits an ambiguity once and traverses its alternatives directly.
                        for seen in visited_ambiguities.iter() {
                            if equal(&value, seen, interrupt, span)? {
                                continue 'descendants;
                            }
                        }
                        visited_ambiguities.push(value.clone());
                        // DescendantReader.pushAmb pushes alternatives onto a LIFO stack.
                        alternatives.iter().rev().cloned().collect()
                    } else {
                        descendant_children(&value, *syntax)
                    };
                    pending.push((value, true));
                    for child in children.into_iter().rev() {
                        pending.push((child, false));
                    }
                }
                Ok(None)
            }
            (_, Cursor::Regex(cursor)) => Ok(cursor
                .next(interrupt, span)?
                .map(|bindings| vec![Task::RegexBindings(bindings)])),
            (
                Task::List {
                    patterns,
                    values,
                    pattern,
                    value,
                    stride,
                },
                Cursor::Length { next, max },
            ) => {
                if *next > *max {
                    return Ok(None);
                }
                let length = *next;
                *next += 1;
                let start = (*value * *stride).min(values.len());
                let size = if length == 0 {
                    0
                } else {
                    (length - 1) * *stride + 1
                };
                let mut segment = Vec::with_capacity(size);
                for v in &values[start..start + size] {
                    check_interrupt(interrupt, span)?;
                    segment.push(v.clone());
                }
                // ListPattern matches a splice without the separators at its edges.
                let (pattern_to_match, captured) = match &*patterns[*pattern].kind {
                    ResolvedPatternKind::Splice(child) => {
                        ((**child).clone(), Value::List(segment.into()))
                    }
                    ResolvedPatternKind::ConcreteListBind { symbol, .. } => (
                        patterns[*pattern].clone(),
                        super::concrete::list_capture(symbol, segment),
                    ),
                    _ => unreachable!(),
                };
                Ok(Some(vec![
                    Task::List {
                        patterns: patterns.clone(),
                        values: values.clone(),
                        pattern: pattern + 1,
                        value: value + length,
                        stride: *stride,
                    },
                    Task::matching(pattern_to_match, TypedValue::plain(captured)),
                ]))
            }
            (
                Task::Set {
                    patterns,
                    values,
                    pattern,
                    remaining,
                    ty,
                },
                cursor,
            ) => {
                let mut selected = Vec::new();
                let mut rest = Vec::new();
                let splice = matches!(*patterns[*pattern].kind, ResolvedPatternKind::Splice(_));
                match cursor {
                    Cursor::Element { next, end } => {
                        if *next == *end {
                            return Ok(None);
                        }
                        for (i, index) in remaining.iter().enumerate() {
                            check_interrupt(interrupt, span)?;
                            if i == *next {
                                selected.push(values[*index].clone());
                            } else {
                                rest.push(*index);
                            }
                        }
                        *next += 1;
                    }
                    Cursor::Subset { bits, done } => {
                        if *done {
                            return Ok(None);
                        }
                        for (bit, index) in bits.iter().zip(remaining) {
                            check_interrupt(interrupt, span)?;
                            if *bit {
                                selected.push(values[*index].clone());
                            } else {
                                rest.push(*index);
                            }
                        }
                        // Increment a binary cursor without an integer size limit.
                        *done = true;
                        for bit in bits {
                            check_interrupt(interrupt, span)?;
                            *bit = !*bit;
                            if *bit {
                                *done = false;
                                break;
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                let (child, subject) = if splice {
                    let ResolvedPatternKind::Splice(child) = &*patterns[*pattern].kind else {
                        unreachable!()
                    };
                    let value = Value::Set(selected.into());
                    // SetPattern:642 widens a subset to the dynamic subject type.
                    let subject = TypedValue {
                        ty: value.ty().lub(ty),
                        value,
                    };
                    ((**child).clone(), subject)
                } else {
                    (
                        patterns[*pattern].clone(),
                        TypedValue::plain(selected.pop().unwrap()),
                    )
                };
                Ok(Some(vec![
                    Task::Set {
                        patterns: patterns.clone(),
                        values: values.clone(),
                        pattern: pattern + 1,
                        remaining: rest,
                        ty: ty.clone(),
                    },
                    Task::matching(child, subject),
                ]))
            }
            _ => unreachable!(),
        }
    }
}

fn ambiguity_children(value: &Value) -> Option<&[Value]> {
    let Value::Data { declaration, .. } = value else {
        return None;
    };
    if declaration.as_ref().is_some_and(|c| !c.declaration_only) {
        return None;
    }
    let [Value::Set(alternatives)] = super::concrete::parts(value, "Tree", "amb")? else {
        return None;
    };
    Some(alternatives)
}

// DescendantReader visits children before their parent.
fn descendant_children(value: &Value, syntax: bool) -> Vec<Value> {
    if syntax {
        if let Some(elements) = super::concrete::list_elements(value) {
            return elements;
        }
        if let Some((production, args)) = super::concrete::tree_application(value) {
            if let Value::Data { fields, .. } = production {
                if fields.first().is_some_and(|s| matches!(s, Value::Data {constructor,..} if constructor == "lit" || constructor == "cilit")) {return vec![];}
            }
            return args
                .iter()
                .filter(|a| !super::concrete::is_layout(a))
                .cloned()
                .collect();
        }
        return vec![];
    }
    match value {
        Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => xs.to_vec(),
        Value::Map(entries) => entries
            .iter()
            .flat_map(|(k, v)| [k.clone(), v.clone()])
            .collect(),
        Value::Node {
            children, keywords, ..
        } => keywords.values().rev().chain(children).cloned().collect(),
        Value::Data {
            fields, keywords, ..
        } => keywords.values().rev().chain(fields).cloned().collect(),
        _ => vec![],
    }
}

fn check_interrupt(interrupt: &dyn Fn() -> bool, span: Span) -> Result<(), MatchError> {
    if interrupt() {
        Err(MatchError {
            span,
            kind: "Interrupted",
            message: "Execution was interrupted.".into(),
        })
    } else {
        Ok(())
    }
}

/// NodePattern matches a parse tree as TreeAsNode: its production label and its
/// arguments without layout and literals. The raw tree constructors in
/// Cases.IUPTR_NAMES match the tree value itself.
fn tree_as_node(
    name: &str,
    subject: &Value,
) -> Option<(String, crate::shared::Shared<crate::entries::Elements>)> {
    let Value::Data {
        datatype,
        constructor,
        ..
    } = subject
    else {
        return None;
    };
    if datatype != "Tree"
        || constructor != "appl"
        || matches!(name, "appl" | "cycle" | "amb" | "char")
    {
        return None;
    }
    let label = super::concrete::constructor_name(subject)?;
    let arguments = super::concrete::constructor_arguments(subject)?;
    Some((label.to_string(), arguments.into()))
}

pub(super) fn dynamic_matches(
    value: &Value,
    ty: &Type,
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    check_interrupt(interrupt, span)?;
    match (value, ty.unlabel()) {
        (Value::List(xs), Type::List(t)) | (Value::Set(xs), Type::Set(t)) => {
            for x in xs {
                if !dynamic_matches(x, t, interrupt, span)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Tuple(xs), Type::Tuple(ts)) => {
            if xs.len() != ts.len() {
                return Ok(false);
            }
            for (x, t) in xs.iter().zip(ts) {
                if !dynamic_matches(x, t, interrupt, span)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Map(xs), Type::Map(k, v)) => {
            for (key, value) in xs {
                if !dynamic_matches(key, k, interrupt, span)?
                    || !dynamic_matches(value, v, interrupt, span)?
                {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => Ok(value.matches(ty)),
    }
}

// QualifiedNamePattern.next checks the dynamic subtype before IValue.match.
fn pin_matches(
    subject: &Value,
    pin: &Value,
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    check_interrupt(interrupt, span)?;
    if !subject.ty().is_subtype_of(&pin.ty()) {
        return Ok(false);
    }
    value_match(subject, pin, interrupt, span)
}

// IValue.match ignores keyword parameters recursively. Collection membership and
// fixed set-pattern deduplication still use strict equality below.
fn value_match(
    subject: &Value,
    pin: &Value,
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    check_interrupt(interrupt, span)?;
    let fields_match = |a: &[Value], b: &[Value]| -> Result<bool, MatchError> {
        if a.len() != b.len() {
            return Ok(false);
        }
        for (a, b) in a.iter().zip(b) {
            if !value_match(a, b, interrupt, span)? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // AbstractAppl.match: an ignorable tree matches any value. Other trees need the
    // same production and call `match` on the peer arguments.
    if let Some((production, args)) = super::concrete::tree_application(subject) {
        if super::concrete::is_match_ignorable(subject) {
            return Ok(true);
        }
        let Some((other_production, other_args)) = super::concrete::tree_application(pin) else {
            return Ok(false);
        };
        if !equal(production, other_production, interrupt, span)? {
            return Ok(false);
        }
        return fields_match(other_args, args);
    }
    match (subject, pin) {
        (Value::List(a), Value::List(b)) => fields_match(a, b),
        (Value::Tuple(a), Value::Tuple(b)) => {
            if subject.ty() != pin.ty() {
                return Ok(false);
            }
            fields_match(a, b)
        }
        (Value::Set(a), Value::Set(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for a in a {
                let mut found = false;
                for b in b {
                    // ISet.containsMatch calls the peer element's match method.
                    if value_match(b, a, interrupt, span)? {
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Map(a), Value::Map(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for (key, value) in a {
                let mut found = false;
                for (other_key, other_value) in b {
                    // IMap.match selects the first matching key and then checks its value.
                    if value_match(other_key, key, interrupt, span)? {
                        if !value_match(other_value, value, interrupt, span)? {
                            return Ok(false);
                        }
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (
            Value::Node {
                name: a,
                children: ac,
                ..
            },
            Value::Node {
                name: b,
                children: bc,
                ..
            },
        ) => Ok(a == b && fields_match(ac, bc)?),
        (
            Value::Data {
                datatype: a,
                constructor: an,
                fields: af,
                arguments: aa,
                declaration: ad,
                ..
            },
            Value::Data {
                datatype: b,
                constructor: bn,
                fields: bf,
                arguments: ba,
                declaration: bd,
                ..
            },
        ) => {
            // IConstructor.match requires the same instantiated constructor type.
            if a != b || an != bn || aa != ba || af.len() != bf.len() {
                return Ok(false);
            }
            if let (Some(ad), Some(bd)) = (ad, bd) {
                let instantiate = |declaration: &crate::value::Constructor, arguments: &[Type]| {
                    let bindings = declaration
                        .type_parameters
                        .iter()
                        .zip(arguments)
                        .filter_map(|(parameter, argument)| {
                            if let Type::Parameter(name, _) = parameter {
                                Some((name.clone(), argument.clone()))
                            } else {
                                None
                            }
                        })
                        .collect();
                    declaration
                        .fields
                        .iter()
                        .map(|(ty, name)| {
                            (crate::generics::substitute(ty, &bindings), name.clone())
                        })
                        .collect::<Vec<_>>()
                };
                if instantiate(ad, aa) != instantiate(bd, ba) {
                    return Ok(false);
                }
            }
            fields_match(af, bf)
        }
        _ => equal(subject, pin, interrupt, span),
    }
}

// Retain Value::equal semantics and poll within collection comparisons.
fn equal(
    a: &Value,
    b: &Value,
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    check_interrupt(interrupt, span)?;
    match (a, b) {
        (Value::List(a), Value::List(b)) | (Value::Tuple(a), Value::Tuple(b)) => {
            equal_fields(a, b, interrupt, span)
        }
        (Value::Set(a), Value::Set(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            let mut same = true;
            for a in a {
                same &= member(a, b, interrupt, span)?;
            }
            Ok(same)
        }
        (Value::Map(a), Value::Map(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            let mut same = true;
            for (key, value) in a {
                let mut found = false;
                for (other_key, other_value) in b {
                    if equal(other_key, key, interrupt, span)? {
                        same &= equal(value, other_value, interrupt, span)?;
                        found = true;
                        break;
                    }
                }
                same &= found;
            }
            Ok(same)
        }
        (
            Value::Data {
                datatype: a,
                constructor: ac,
                fields: af,
                keywords: ak,
                ..
            },
            Value::Data {
                datatype: b,
                constructor: bc,
                fields: bf,
                keywords: bk,
                ..
            },
        ) => {
            if a != b || ac != bc {
                return Ok(false);
            }
            if !equal_fields(af, bf, interrupt, span)? || ak.len() != bk.len() {
                return Ok(false);
            }
            for (name, value) in ak {
                let Some(other) = bk.get(name) else {
                    return Ok(false);
                };
                if !equal(value, other, interrupt, span)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => a.equal(b).map_err(|message| MatchError {
            span,
            kind: "UnsupportedOperation",
            message: message.into(),
        }),
    }
}

fn equal_fields(
    a: &[Value],
    b: &[Value],
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (a, b) in a.iter().zip(b) {
        if !equal(a, b, interrupt, span)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn member(
    value: &Value,
    values: &[Value],
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<bool, MatchError> {
    for other in values {
        if equal(other, value, interrupt, span)? {
            return Ok(true);
        }
    }
    Ok(false)
}

// AntiPattern.hasNext delegates to the child before it tries any match.
fn can_start_match(
    pattern: &ResolvedPattern,
    subject: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<bool, MatchError> {
    use ResolvedPatternKind as R;

    check_interrupt(interrupt, pattern.span)?;
    let fields = |patterns: &[ResolvedPattern], values: &[Value]| {
        if patterns.len() != values.len() {
            return Ok(false);
        }
        for (pattern, value) in patterns.iter().zip(values) {
            if !can_start_match(pattern, value, interrupt)? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    let keywords =
        |patterns: &[(String, ResolvedPattern)], values: &crate::VecMap<Value>, has_defaults| {
            for (name, pattern) in patterns {
                let Some(value) = values.get(name) else {
                    if has_defaults {
                        continue;
                    }
                    return Ok(false);
                };
                if !can_start_match(pattern, value, interrupt)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
    match (&*pattern.kind, subject) {
        (R::Anti(child) | R::Becomes(_, child), value) => can_start_match(child, value, interrupt),
        (R::Tuple(patterns), Value::Tuple(values)) => fields(patterns, values),
        (R::List(patterns), Value::List(values)) => {
            let mut required = 0;
            for child in patterns.iter() {
                check_interrupt(interrupt, child.span)?;
                if !matches!(*child.kind, R::Splice(_)) {
                    required += 1;
                }
            }
            Ok(values.len() >= required)
        }
        (R::Set(patterns), Value::Set(values)) => {
            check_set_patterns(patterns)?;
            for child in patterns {
                check_interrupt(interrupt, child.span)?;
                let fixed = match &*child.kind {
                    R::Literal(value) => value,
                    R::Pin(pin) => &pin.value,
                    _ => continue,
                };
                if !member(fixed, values, interrupt, child.span)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (
            R::Constructor {
                datatypes,
                name,
                fields: children,
                keywords: parameters,
            },
            Value::Data {
                datatype,
                constructor,
                fields: values,
                keywords: arguments,
                declaration,
                ..
            },
        ) => {
            if let Some((label, values)) = tree_as_node(name, subject) {
                return Ok(*name == label && fields(children, &values)?);
            }
            Ok(name == constructor
                && datatypes.iter().any(|name| datatype == name)
                && fields(children, values)?
                && keywords(parameters, arguments, declaration.is_some())?)
        }
        (
            R::Constructor {
                name,
                fields: children,
                keywords: parameters,
                ..
            },
            Value::Node {
                name: actual,
                children: values,
                keywords: arguments,
            },
        ) => Ok(name == actual
            && fields(children, values)?
            && keywords(parameters, arguments, false)?),
        (
            R::Node {
                name,
                children,
                keywords: parameters,
                ..
            },
            Value::Node {
                name: actual,
                children: values,
                keywords: arguments,
            },
        ) => Ok(
            !matches!(&*name.kind, R::Literal(Value::String(expected)) if expected != actual)
                && fields(children, values)?
                && keywords(parameters, arguments, false)?,
        ),
        (R::Node { .. }, Value::Data { .. }) => Ok(true),
        (R::Regex(_), Value::String(_)) => Ok(true),
        (
            R::Tuple(_)
            | R::List(_)
            | R::Set(_)
            | R::Constructor { .. }
            | R::Node { .. }
            | R::Regex(_),
            _,
        ) => Ok(false),
        _ => Ok(true),
    }
}

fn check_set_patterns(patterns: &[ResolvedPattern]) -> Result<(), MatchError> {
    if let Some(pattern) = patterns
        .iter()
        .find(|p| matches!(*p.kind, ResolvedPatternKind::Anti(_)))
    {
        return Err(MatchError {
            span: pattern.span,
            kind: "UnsupportedOperation",
            message: "An anti-pattern cannot be a direct element of a set pattern.".into(),
        });
    }
    Ok(())
}

fn set_patterns(
    patterns: &[ResolvedPattern],
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<Vec<ResolvedPattern>, MatchError> {
    let mut result: Vec<ResolvedPattern> = Vec::new();
    // SetPattern's first pass removes repeated fixed elements and direct names.
    for pattern in patterns {
        check_interrupt(interrupt, span)?;
        let mut duplicate = false;
        for previous in &result {
            check_interrupt(interrupt, span)?;
            duplicate = match (&*pattern.kind, &*previous.kind) {
                (ResolvedPatternKind::Literal(a), ResolvedPatternKind::Literal(b)) => {
                    equal(a, b, interrupt, span)?
                }
                (ResolvedPatternKind::Pin(a), ResolvedPatternKind::Pin(b)) => {
                    equal(&a.value, &b.value, interrupt, span)?
                }
                (ResolvedPatternKind::Literal(a), ResolvedPatternKind::Pin(b))
                | (ResolvedPatternKind::Pin(b), ResolvedPatternKind::Literal(a)) => {
                    equal(a, &b.value, interrupt, span)?
                }
                (
                    ResolvedPatternKind::Bind {
                        name: Some(a),
                        ty: None,
                    },
                    ResolvedPatternKind::Bind { name: Some(b), .. },
                ) => a == b,
                _ => false,
            };
            if duplicate {
                break;
            }
        }
        if !duplicate {
            result.push(pattern.clone());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn no_field(_: &TypedValue, _: &str) -> Result<TypedValue, MatchError> {
        panic!("This test must not read a keyword field.");
    }

    fn no_lookup(_: &str) -> Option<TypedValue> {
        None
    }

    fn p(kind: ResolvedPatternKind) -> ResolvedPattern {
        ResolvedPattern {
            span: Span { start: 4, end: 9 },
            kind: kind.into(),
        }
    }
    fn bind(name: &str) -> ResolvedPattern {
        p(ResolvedPatternKind::Bind {
            name: Some(name.into()),
            ty: None,
        })
    }
    fn typed(name: Option<&str>, ty: Type) -> ResolvedPattern {
        p(ResolvedPatternKind::Bind {
            name: name.map(Into::into),
            ty: Some(ty),
        })
    }
    fn splice(name: &str) -> ResolvedPattern {
        p(ResolvedPatternKind::Splice(Box::new(bind(name))))
    }
    fn int(n: i32) -> Value {
        Value::Integer(n.into())
    }
    fn literal(n: i32) -> ResolvedPattern {
        p(ResolvedPatternKind::Literal(int(n)))
    }
    fn matcher(pattern: ResolvedPattern, value: Value) -> Matcher {
        Matcher::new(pattern, TypedValue::plain(value))
    }
    fn all(mut matcher: Matcher) -> Vec<MatchBindings> {
        let mut result = Vec::new();
        while let Some(bindings) = matcher.next(&|| false, &no_lookup, &mut no_field).unwrap() {
            result.push(bindings);
            assert!(result.len() < 1000, "The cursor did not terminate.");
        }
        assert!(matcher
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_none());
        result
    }
    fn assert_value(binding: &TypedValue, expected: Value) {
        assert!(binding.value.equal(&expected).unwrap());
    }

    #[test]
    fn list_splices_enumerate_one_two_and_three_splits() {
        for length in [1, 2, 3] {
            let results = all(matcher(
                p(ResolvedPatternKind::List(Arc::new(vec![
                    splice("a"),
                    splice("b"),
                ]))),
                Value::List((1..=length).map(int).collect()),
            ));
            assert_eq!(results.len(), length as usize + 1);
            for (split, bindings) in results.iter().enumerate() {
                assert_value(
                    &bindings["a"],
                    Value::List((1..=split as i32).map(int).collect()),
                );
                assert_value(
                    &bindings["b"],
                    Value::List((split as i32 + 1..=length).map(int).collect()),
                );
            }
        }
    }

    #[test]
    fn list_splices_allow_prefix_suffix_and_nested_choices() {
        let results = all(matcher(
            p(ResolvedPatternKind::List(Arc::new(vec![
                literal(0),
                splice("a"),
                literal(2),
                splice("b"),
                literal(4),
            ]))),
            Value::List(vec![int(0), int(1), int(2), int(3), int(4)].into()),
        ));
        assert_eq!(results.len(), 1);
        assert_value(&results[0]["a"], Value::List(vec![int(1)].into()));
        assert_value(&results[0]["b"], Value::List(vec![int(3)].into()));
        let inner = || {
            p(ResolvedPatternKind::List(Arc::new(vec![
                splice("a"),
                splice("b"),
            ])))
        };
        let results = all(matcher(
            p(ResolvedPatternKind::Tuple(vec![inner(), inner()])),
            Value::Tuple(
                vec![
                    Value::List(vec![int(1)].into()),
                    Value::List(vec![int(1)].into()),
                ]
                .into(),
            ),
        ));
        assert_eq!(results.len(), 2);
        let results = all(matcher(
            p(ResolvedPatternKind::List(Arc::new(vec![
                splice("a"),
                splice("b"),
                splice("c"),
            ]))),
            Value::List(vec![int(1), int(2)].into()),
        ));
        assert_eq!(results.len(), 6);
    }

    #[test]
    fn set_elements_enumerate_permutations() {
        let results = all(matcher(
            p(ResolvedPatternKind::Set(vec![
                bind("a"),
                bind("b"),
                bind("c"),
            ])),
            Value::Set(vec![int(1), int(2), int(3)].into()),
        ));
        let pairs: BTreeSet<_> = results
            .iter()
            .map(|b| {
                (
                    b["a"].value.display(),
                    b["b"].value.display(),
                    b["c"].value.display(),
                )
            })
            .collect();
        assert_eq!(results.len(), 6);
        assert_eq!(pairs.len(), 6);
    }

    #[test]
    fn set_splices_enumerate_subsets_once() {
        let results = all(matcher(
            p(ResolvedPatternKind::Set(vec![splice("a"), splice("b")])),
            Value::Set(vec![int(1), int(2)].into()),
        ));
        assert_eq!(results.len(), 4);
        for result in &results {
            let (Value::Set(a), Value::Set(b)) = (&result["a"].value, &result["b"].value) else {
                panic!()
            };
            assert_eq!(a.len() + b.len(), 2);
            for v in a {
                assert!(!member(v, b, &|| false, Span { start: 0, end: 0 }).unwrap());
            }
            assert_eq!(result["a"].ty, Type::Set(Shared::from(Type::Int)));
            assert_eq!(result["b"].ty, Type::Set(Shared::from(Type::Int)));
        }
        let mut counts: Vec<_> = results
            .iter()
            .map(|r| {
                let Value::Set(a) = &r["a"].value else {
                    panic!()
                };
                a.len()
            })
            .collect();
        counts.sort();
        assert_eq!(counts, vec![0, 1, 1, 2]);
    }

    #[test]
    fn repeated_names_compare_values_and_set_fixed_elements_are_unique() {
        let tuple = || p(ResolvedPatternKind::Tuple(vec![bind("x"), bind("x")]));
        assert_eq!(
            all(matcher(tuple(), Value::Tuple(vec![int(1), int(1)].into()))).len(),
            1
        );
        let mut failed = matcher(tuple(), Value::Tuple(vec![int(1), int(2)].into()));
        assert!(failed
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_none());
        assert_value(&failed.last_bindings()["x"], int(1));
        assert_eq!(
            all(matcher(
                p(ResolvedPatternKind::Set(vec![
                    typed(Some("x"), Type::Int),
                    bind("x"),
                    literal(2),
                    literal(2)
                ])),
                Value::Set(vec![int(1), int(2)].into())
            ))
            .len(),
            1
        );
        let repeated_nested = p(ResolvedPatternKind::Set(vec![
            p(ResolvedPatternKind::Tuple(vec![bind("x"), bind("y")])),
            p(ResolvedPatternKind::Tuple(vec![bind("x"), bind("z")])),
        ]));
        assert_eq!(
            all(matcher(
                repeated_nested,
                Value::Set(
                    vec![
                        Value::Tuple(vec![int(1), int(2)].into()),
                        Value::Tuple(vec![int(1), int(3)].into()),
                    ]
                    .into()
                )
            ))
            .len(),
            2
        );
    }

    #[test]
    fn typed_bindings_check_dynamic_values_and_keep_explicit_types() {
        let subject = TypedValue {
            value: int(1),
            ty: Type::Value,
        };
        let bindings = Matcher::new(typed(Some("x"), Type::Int), subject.clone())
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .unwrap();
        assert_eq!(bindings["x"].ty, Type::Int);
        let bindings = Matcher::new(bind("x"), subject.clone())
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .unwrap();
        assert_eq!(bindings["x"].ty, Type::Value);
        assert!(Matcher::new(typed(None, Type::Bool), subject.clone())
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_none());
        assert!(Matcher::new(typed(None, Type::Int), subject)
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_some());
        let pattern = p(ResolvedPatternKind::Tuple(vec![
            bind("x"),
            typed(Some("x"), Type::Bool),
        ]));
        assert!(all(matcher(pattern, Value::Tuple(vec![int(1), int(1)].into()))).is_empty());
    }

    #[test]
    fn repeated_typed_bindings_replace_the_previous_value() {
        let pattern = p(ResolvedPatternKind::Tuple(vec![
            typed(Some("x"), Type::Int),
            typed(Some("x"), Type::Int),
        ]));
        let results = all(matcher(pattern, Value::Tuple(vec![int(1), int(2)].into())));
        assert_eq!(results.len(), 1);
        assert_value(&results[0]["x"], int(2));
        assert_eq!(results[0]["x"].ty, Type::Int);
    }

    #[test]
    fn repeated_typed_bindings_replace_the_previous_type() {
        let pattern = p(ResolvedPatternKind::Tuple(vec![
            typed(Some("x"), Type::Int),
            typed(Some("x"), Type::Str),
        ]));
        let results = all(matcher(
            pattern,
            Value::Tuple(vec![int(1), Value::String("a".into())].into()),
        ));
        assert_eq!(results.len(), 1);
        assert_value(&results[0]["x"], Value::String("a".into()));
        assert_eq!(results[0]["x"].ty, Type::Str);
    }

    #[test]
    fn constructors_check_nominal_identity_name_arity_and_dynamic_fields() {
        let pattern = || {
            p(ResolvedPatternKind::Constructor {
                datatypes: vec!["D".into()],
                name: "c".into(),
                fields: vec![bind("x")],
                keywords: vec![],
            })
        };
        let value = |datatype: &str, name: &str, fields| Value::Data {
            datatype: datatype.into(),
            constructor: name.into(),
            fields,
            arguments: Default::default(),
            keywords: BTreeMap::new().into(),
            declaration: None,
        };
        let results = all(matcher(pattern(), value("D", "c", vec![int(1)].into())));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0]["x"].ty, Type::Int);
        for subject in [
            value("E", "c", vec![int(1)].into()),
            value("D", "d", vec![int(1)].into()),
            value("D", "c", vec![].into()),
        ] {
            assert!(all(matcher(pattern(), subject)).is_empty());
        }
    }

    #[test]
    fn structural_children_discard_static_labels() {
        let labelled = Type::Tuple(vec![Type::Label(Shared::from(Type::Int), "field".into())]);
        let value = Value::Tuple(vec![int(1)].into());
        let subject = TypedValue {
            value: Value::Tuple(vec![value.clone()].into()),
            ty: Type::Tuple(vec![labelled.clone()]),
        };
        let result = Matcher::new(p(ResolvedPatternKind::Tuple(vec![bind("x")])), subject)
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .unwrap();
        assert_eq!(result["x"].ty, value.ty());
        let subject = TypedValue {
            value: Value::List(vec![value.clone()].into()),
            ty: Type::List(Shared::from(labelled)),
        };
        let result = Matcher::new(
            p(ResolvedPatternKind::List(Arc::new(vec![bind("x")]))),
            subject,
        )
        .next(&|| false, &no_lookup, &mut no_field)
        .unwrap()
        .unwrap();
        assert_eq!(result["x"].ty, value.ty());
        let subject = TypedValue {
            value: Value::List(vec![int(1)].into()),
            ty: Type::List(Shared::from(Type::Value)),
        };
        let result = Matcher::new(
            p(ResolvedPatternKind::List(Arc::new(vec![splice("x")]))),
            subject,
        )
        .next(&|| false, &no_lookup, &mut no_field)
        .unwrap()
        .unwrap();
        assert_eq!(result["x"].ty, Type::List(Shared::from(Type::Int)));
    }

    #[test]
    fn empty_collections_and_splices_have_one_solution() {
        for (pattern, subject) in [
            (
                p(ResolvedPatternKind::Tuple(vec![])),
                Value::Tuple(vec![].into()),
            ),
            (
                p(ResolvedPatternKind::List(Arc::new(vec![]))),
                Value::List(vec![].into()),
            ),
            (
                p(ResolvedPatternKind::Set(vec![])),
                Value::Set(vec![].into()),
            ),
            (
                p(ResolvedPatternKind::List(Arc::new(vec![
                    splice("a"),
                    splice("b"),
                ]))),
                Value::List(vec![].into()),
            ),
            (
                p(ResolvedPatternKind::Set(vec![splice("a"), splice("b")])),
                Value::Set(vec![].into()),
            ),
        ] {
            assert_eq!(all(matcher(pattern, subject)).len(), 1);
        }
        let results = all(matcher(
            p(ResolvedPatternKind::List(Arc::new(vec![splice("x")]))),
            Value::List(vec![].into()),
        ));
        assert_eq!(results[0]["x"].ty, Type::List(Shared::from(Type::Void)));
    }

    #[test]
    fn literals_pins_errors_and_partial_failures() {
        for value in [int(1), Value::Boolean(true), Value::String("s".into())] {
            assert_eq!(
                all(matcher(
                    p(ResolvedPatternKind::Literal(value.clone())),
                    value
                ))
                .len(),
                1
            );
        }
        let mut cursor = matcher(
            p(ResolvedPatternKind::Tuple(vec![bind("x"), literal(2)])),
            Value::Tuple(vec![int(1), int(3)].into()),
        );
        assert!(cursor
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_none());
        assert_value(&cursor.last_bindings()["x"], int(1));
        let mut cursor = matcher(
            p(ResolvedPatternKind::Pin(TypedValue::plain(Value::Builtin(
                "f".into(),
            )))),
            Value::Builtin("f".into()),
        );
        let error = cursor
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap_err();
        assert_eq!(error.kind, "UnsupportedOperation");
        assert_eq!(error.span.start, 4);
        assert!(!error.message.is_empty());
        let pin = Value::Map(vec![(int(1), Value::Set(vec![int(2), int(3)].into()))].into());
        let subject = Value::Map(vec![(int(1), Value::Set(vec![int(3), int(2)].into()))].into());
        assert_eq!(
            all(matcher(
                p(ResolvedPatternKind::Pin(TypedValue::plain(pin))),
                subject
            ))
            .len(),
            1
        );
    }

    #[test]
    fn live_pins_read_guard_changes_before_the_next_candidate() {
        let pin = Cell::new(1);
        let lookup = |name: &str| {
            assert_eq!(name, "pin");
            Some(TypedValue::plain(int(pin.get())))
        };
        let pattern = p(ResolvedPatternKind::List(Arc::new(vec![
            p(ResolvedPatternKind::Splice(Box::new(typed(
                Some("a"),
                Type::List(Shared::from(Type::Int)),
            )))),
            p(ResolvedPatternKind::LivePin {
                name: "pin".into(),
                initial: TypedValue::plain(int(1)),
            }),
            p(ResolvedPatternKind::Splice(Box::new(typed(
                Some("b"),
                Type::List(Shared::from(Type::Int)),
            )))),
        ])));
        let mut cursor = matcher(pattern, Value::List(vec![int(1), int(2)].into()));
        let first = cursor
            .next(&|| false, &lookup, &mut no_field)
            .unwrap()
            .unwrap();
        assert_value(&first["a"], Value::List(vec![].into()));
        assert_value(&first["b"], Value::List(vec![int(2)].into()));
        pin.set(2);
        let second = cursor
            .next(&|| false, &lookup, &mut no_field)
            .unwrap()
            .unwrap();
        assert_value(&second["a"], Value::List(vec![int(1)].into()));
        assert_value(&second["b"], Value::List(vec![].into()));
        assert!(cursor
            .next(&|| false, &lookup, &mut no_field)
            .unwrap()
            .is_none());
    }

    #[test]
    fn live_pins_report_missing_and_uninitialized_values() {
        let pattern = || {
            p(ResolvedPatternKind::LivePin {
                name: "pin".into(),
                initial: TypedValue::plain(int(1)),
            })
        };
        let mut missing = matcher(pattern(), int(1));
        let error = missing
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap_err();
        assert_eq!(error.kind, "UndeclaredVariable");
        assert_eq!(error.span.start, 4);
        let mut uninitialized = matcher(pattern(), int(1));
        let error = uninitialized
            .next(
                &|| false,
                &|_| {
                    Some(TypedValue {
                        value: Value::Uninitialized,
                        ty: Type::Int,
                    })
                },
                &mut no_field,
            )
            .unwrap_err();
        assert_eq!(error.kind, "UninitializedVariable");
    }

    #[test]
    fn interruption_stops_search_and_equality_loops() {
        let mut cursor = matcher(
            p(ResolvedPatternKind::Set(vec![splice("a"), splice("b")])),
            Value::Set((0..100).map(int).collect()),
        );
        // A first result must not require enumeration of all subsets.
        assert!(cursor
            .next(&|| false, &no_lookup, &mut no_field)
            .unwrap()
            .is_some());
        assert!(cursor.choices.len() <= 2);
        assert_eq!(
            cursor
                .next(&|| true, &no_lookup, &mut no_field)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        let value = Value::List((0..100).map(int).collect());
        let mut cursor = matcher(
            p(ResolvedPatternKind::Pin(TypedValue::plain(value.clone()))),
            value,
        );
        let count = Cell::new(0);
        let interrupt = || {
            count.set(count.get() + 1);
            count.get() > 20
        };
        assert_eq!(
            cursor
                .next(&interrupt, &no_lookup, &mut no_field)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        assert!(count.get() <= 21);
        let value = Value::List((0..100).map(int).collect());
        let mut cursor = matcher(typed(Some("x"), Type::List(Shared::from(Type::Int))), value);
        count.set(0);
        assert_eq!(
            cursor
                .next(&interrupt, &no_lookup, &mut no_field)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
    }
}
