//! Visit evaluation uses bounded recursion and the session match search.
use super::patterns::{Matcher, ResolvedPatternKind};
use super::*;
use crate::command::{Pattern, PatternKind, VisitCase, VisitCaseBody, VisitStrategy};
use crate::entries::Names;
use std::ops::Range;

#[derive(Clone)]
pub(super) struct VisitResult {
    pub value: Value,
    pub matched: bool,
    pub changed: bool,
}
/// The result of the cases for one value. The range is the replaced part of a string.
pub(super) type RuleResult = Result<(VisitResult, Option<Range<usize>>), ExecutionError>;
/// Try the cases for one value. The last argument is true for a suffix of a string.
pub(super) type Rules<'r> = dyn FnMut(&mut Evaluator, Value, bool) -> RuleResult + 'r;
type AmbiguityMemo = Vec<(Value, VisitResult)>;

/// The parts of a visit that are equal for each visited value.
struct Visit<'a> {
    strategy: VisitStrategy,
    cases: &'a [VisitCase],
    rules: &'a mut Rules<'a>,
    span: Span,
    concrete: bool,
    /// The constructor names that the cases select.
    names: Names,
}

enum VisitMatcher {
    Default,
    Pattern(Matcher),
    Regex(Box<super::regex::Cursor>),
}
impl VisitResult {
    pub fn unchanged(value: Value) -> Self {
        Self {
            value,
            matched: false,
            changed: false,
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn visit_expression(
        &mut self,
        label: Option<&str>,
        strategy: VisitStrategy,
        subject: &Expr,
        cases: &[VisitCase],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let parent = self.scope;
        let result = (|| {
            // Visit.java evaluates the subject in the caller's visit context.
            let subject = self.expr(subject)?;
            if let Some(pattern) = cases
                .iter()
                .filter_map(|c| c.pattern.as_ref())
                .find(|p| super::matching::has_interpolated_string(p))
            {
                return Err(self.error(pattern.span,"UnsupportedOperation","Interpolated patterns in switch and visit require persistent matcher state and are not supported."));
            }
            self.visit_value(
                label,
                strategy,
                subject,
                cases,
                span,
                &mut |e, value, string| e.visit_rules(value, cases, span, string),
            )
        })();
        self.scope = parent;
        result
    }
    /// Traverse a value. `rules` executes the cases, in the evaluator or in compiled code.
    pub(super) fn visit_value(
        &mut self,
        label: Option<&str>,
        strategy: VisitStrategy,
        subject: TypedValue,
        cases: &[VisitCase],
        span: Span,
        rules: &mut Rules,
    ) -> Result<TypedValue, ExecutionError> {
        self.visits.push(label.map(str::to_owned));
        let mut visit = Visit {
            strategy,
            cases,
            rules,
            span,
            concrete: cases
                .iter()
                .all(|case| case.pattern.as_ref().is_some_and(is_concrete_pattern)),
            names: selected_names(cases),
        };
        let result = self.visit_node(subject.value, &mut visit, &mut Vec::new());
        self.visits.pop();
        let value = result?.value;
        let ty = if matches!(strategy, VisitStrategy::Default) {
            if !value.matches(&subject.ty) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "The visit result does not match the subject type.",
                ));
            }
            subject.ty
        } else {
            value.ty()
        };
        Ok(TypedValue { value, ty })
    }

    fn visit_node(
        &mut self,
        value: Value,
        visit: &mut Visit,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        self.check(visit.span)?;
        self.check_stack(visit.span)?;
        if !Names::of(&value).intersect(visit.names) {
            return Ok(VisitResult::unchanged(value));
        }
        self.visit_node_inner(value, visit, memo)
    }

    fn visit_node_inner(
        &mut self,
        value: Value,
        visit: &mut Visit,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        let (strategy, span) = (visit.strategy, visit.span);
        // TraversalEvaluator treats strings separately for every strategy.
        if let Value::String(text) = value {
            return self.visit_string(text, visit);
        }
        let top_down = matches!(
            strategy,
            VisitStrategy::TopDown | VisitStrategy::TopDownBreak | VisitStrategy::Outermost
        );
        let breaking = matches!(
            strategy,
            VisitStrategy::TopDownBreak | VisitStrategy::BottomUpBreak
        );
        let fixed = matches!(
            strategy,
            VisitStrategy::Innermost | VisitStrategy::Outermost
        );
        // The pinned evaluator selects child traversal from the original kind.
        let original_kind = std::mem::discriminant(&value);
        let has_children = matches!(
            &value,
            Value::List(_)
                | Value::Set(_)
                | Value::Map(_)
                | Value::Tuple(_)
                | Value::Data { .. }
                | Value::Node { .. }
        );
        let mut result = VisitResult::unchanged(value);
        if top_down {
            result = self.visit_rules_fixed(result.value, visit, fixed)?;
            if breaking && result.matched {
                return Ok(result);
            }
            if !has_children {
                return Ok(result);
            }
            if std::mem::discriminant(&result.value) != original_kind {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Top-down replacement changes the child traversal kind.",
                ));
            }
        }
        let mut children = if super::concrete::parts(&result.value, "Tree", "amb").is_some() {
            // The JVM remembers the traversal of an amb constructor's children.
            // Rules on the constructor itself still run for each occurrence.
            let mut cached = None;
            for (key, previous) in memo.iter() {
                self.check(span)?;
                if key
                    .equal(&result.value)
                    .map_err(|m| self.semantic(m, span))?
                {
                    cached = Some(previous.clone());
                    break;
                }
            }
            if let Some(cached) = cached {
                cached
            } else {
                let key = result.value.clone();
                let children = self.visit_children(result.value, visit, memo)?;
                memo.push((key, children.clone()));
                children
            }
        } else {
            self.visit_children(result.value, visit, memo)?
        };
        if top_down {
            children.matched |= result.matched;
            children.changed |= result.changed;
            return Ok(children);
        }
        if breaking && children.matched {
            return Ok(children);
        }
        let mut top = self.visit_rules_fixed(children.value, visit, fixed)?;
        top.matched |= children.matched;
        top.changed |= children.changed;
        Ok(top)
    }

    fn visit_rules_fixed(
        &mut self,
        value: Value,
        visit: &mut Visit,
        fixed: bool,
    ) -> Result<VisitResult, ExecutionError> {
        let (mut result, _) = (visit.rules)(self, value, false)?;
        if fixed && result.changed {
            loop {
                self.check(visit.span)?;
                let (next, _) = (visit.rules)(self, result.value, false)?;
                result.value = next.value;
                result.matched |= next.matched;
                // An insert counts as a change, including an equal replacement.
                if !next.changed {
                    break;
                }
            }
        }
        Ok(result)
    }

    fn visit_rules(
        &mut self,
        value: Value,
        cases: &[VisitCase],
        span: Span,
        string: bool,
    ) -> RuleResult {
        let parent = self.scope;
        let saved_span = self.current_span;
        let result = (|| {
            for case in cases {
                self.check(case.span)?;
                self.current_span = case.span;
                if case
                    .pattern
                    .as_ref()
                    .is_some_and(|p| super::functions::skips_case(p, &value))
                {
                    continue;
                }
                let mark = self.session.scopes.captures.get();
                self.scope = self.session.scopes.allocate(parent);
                let (mut matcher, expected) = if let Some(pattern) = &case.pattern {
                    let resolved = self.resolved_pattern(pattern)?;
                    let (expected, resolved) = (resolved.ty.clone(), resolved.pattern.clone());
                    let matcher = match (string, &*resolved.kind, &value) {
                        (true, ResolvedPatternKind::Regex(program), Value::String(text)) => {
                            let cursor =
                                program.cursor(text.clone(), case.span).map_err(|error| {
                                    self.error(error.span, error.kind, error.message)
                                })?;
                            VisitMatcher::Regex(Box::new(cursor))
                        }
                        // A visit can reach values with unrelated types.
                        _ => VisitMatcher::Pattern(Matcher::new(
                            resolved,
                            TypedValue::plain(value.clone()),
                        )),
                    };
                    (matcher, expected)
                } else {
                    (VisitMatcher::Default, Type::Value)
                };
                let case_scope = self.scope;
                loop {
                    self.scope = case_scope;
                    let range = match &mut matcher {
                        VisitMatcher::Default => None,
                        VisitMatcher::Pattern(matcher) => {
                            let Some(bindings) = self.matcher_next(matcher)? else {
                                break;
                            };
                            self.install_matches(&bindings);
                            None
                        }
                        VisitMatcher::Regex(cursor) => {
                            let next = cursor.next_with_range(self.interrupt, case.span).map_err(
                                |error| self.error(error.span, error.kind, error.message),
                            )?;
                            let Some((bindings, range)) = next else { break };
                            self.install_matches(&bindings);
                            Some(range)
                        }
                    };
                    let mut applied = None;
                    self.walk_condition_clauses(&case.guard, 0, ClauseMode::Shared, &mut |e| {
                        let execution = (|| match &case.body {
                            VisitCaseBody::Rewrite(expr) => Ok(Flow::Insert(e.expr(expr)?)),
                            VisitCaseBody::Action(statements) => {
                                for statement in statements {
                                    let flow = e.control_stmt(statement)?;
                                    if !matches!(flow, Flow::Value(_)) {
                                        return Ok(flow);
                                    }
                                }
                                Ok(Flow::Value(TypedValue::plain(Value::Void)))
                            }
                        })();
                        // Expression evaluation can carry the same transfers as
                        // statement evaluation. Restore scopes for both paths.
                        let flow = match execution {
                            Ok(flow) => flow,
                            Err(ExecutionError::Transfer(flow)) => *flow,
                            Err(error) => return Err(error),
                        };
                        match flow {
                            // Cases.matchAndEval catches every named Failure.
                            Flow::Fail(_) => Ok(false),
                            Flow::Insert(replacement) => {
                                applied = Some(e.visit_replacement(
                                    case,
                                    &expected,
                                    string,
                                    range.clone(),
                                    replacement,
                                    span,
                                )?);
                                Ok(true)
                            }
                            Flow::Value(_) => {
                                applied = Some((
                                    VisitResult {
                                        value: value.clone(),
                                        matched: true,
                                        changed: false,
                                    },
                                    None,
                                ));
                                Ok(true)
                            }
                            flow => Err(ExecutionError::Transfer(Box::new(flow))),
                        }
                    })?;
                    if let Some(result) = applied {
                        return Ok(result);
                    }
                    if matches!(matcher, VisitMatcher::Default) {
                        break;
                    }
                }
                self.scope = parent;
                self.session.scopes.release(case_scope, mark);
            }
            Ok((VisitResult::unchanged(value), None))
        })();
        self.scope = parent;
        self.current_span = saved_span;
        result
    }

    /// The result of a case that gives another value. `expected` is the pattern type.
    pub(super) fn visit_replacement(
        &self,
        case: &VisitCase,
        expected: &Type,
        string: bool,
        range: Option<Range<usize>>,
        replacement: TypedValue,
        span: Span,
    ) -> RuleResult {
        let Some(pattern) = &case.pattern else {
            return Err(self.error(
                case.span,
                "UnsupportedOperation",
                "Insert from a default visit case is not supported.",
            ));
        };
        if string {
            if range.is_none()
                && !matches!(
                    pattern.kind,
                    PatternKind::Literal(_) | PatternKind::Typed(_, _)
                )
            {
                return Err(self.error(
                    case.span,
                    "UnsupportedOperation",
                    "String replacement requires a literal, typed, or regex pattern.",
                ));
            }
            if !matches!(replacement.value, Value::String(_)) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "A string visit requires a string replacement.",
                ));
            }
        } else if !replacement.ty.is_subtype_of(expected) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The replacement type does not match the pattern type.",
            ));
        }
        let result = VisitResult {
            value: replacement.value,
            matched: true,
            changed: true,
        };
        Ok((result, range))
    }

    fn visit_string(
        &mut self,
        text: String,
        visit: &mut Visit,
    ) -> Result<VisitResult, ExecutionError> {
        let (cases, span) = (visit.cases, visit.span);
        // The pinned implementation advances Java UTF-16 positions. Rust
        // strings cannot represent the isolated surrogates of those suffixes.
        if text.chars().any(|c| c.len_utf16() != 1) {
            if cases
                .iter()
                .all(|case| case.pattern.as_ref().is_some_and(cannot_match_string))
            {
                // Resolve each pattern to retain declaration and type errors.
                // No suffix can match, so no guard or action can execute.
                let saved_span = self.current_span;
                let result = cases.iter().try_for_each(|case| {
                    self.resolved_pattern(case.pattern.as_ref().unwrap())
                        .map(|_| ())
                });
                self.current_span = saved_span;
                result?;
                return Ok(VisitResult::unchanged(Value::String(text)));
            }
            if !cases.iter().all(|case| {
                case.guard.is_empty()
                    && matches!(case.body, crate::command::VisitCaseBody::Rewrite(_))
                    && case
                        .pattern
                        .as_ref()
                        .is_some_and(|pattern| match &pattern.kind {
                            PatternKind::Regex(raw) => {
                                super::regex::supplementary_visit_pattern(raw)
                            }
                            _ => false,
                        })
            }) {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This string visit can observe an isolated UTF-16 surrogate.",
                ));
            }
        }
        if text.is_empty() {
            return (visit.rules)(self, Value::String(text), true).map(|(result, _)| result);
        }
        let mut matched = false;
        let mut offset = 0;
        let mut copied = 0;
        let mut rewritten = None;
        while offset < text.len() {
            self.check(span)?;
            let (result, range) =
                (visit.rules)(self, Value::String(text[offset..].to_owned()), true)?;
            matched |= result.matched;
            if !result.changed {
                offset += text[offset..].chars().next().unwrap().len_utf8();
                continue;
            }
            // A literal or typed pattern consumes the suffix. A regex can
            // replace a later part of it and leave more text to visit.
            let range = range.unwrap_or(0..text.len() - offset);
            if range.end == 0 {
                return Err(self.error(
                    span,
                    "ResourceLimit",
                    "A zero-width regex replacement did not advance the string visit.",
                ));
            }
            let Value::String(replacement) = result.value else {
                unreachable!()
            };
            let output = rewritten.get_or_insert_with(String::new);
            output.push_str(&text[copied..offset + range.start]);
            output.push_str(&replacement);
            offset += range.end;
            copied = offset;
        }
        let changed = rewritten.is_some();
        let value = match rewritten {
            Some(mut output) => {
                output.push_str(&text[copied..]);
                output
            }
            None => text,
        };
        Ok(VisitResult {
            value: Value::String(value),
            matched,
            changed,
        })
    }

    /// Visit the items in order. The result is `None` if no item changed.
    fn visit_items(
        &mut self,
        items: &[Value],
        visit: &mut Visit,
        memo: &mut AmbiguityMemo,
        matched: &mut bool,
    ) -> Result<Option<Vec<Value>>, ExecutionError> {
        let mut changed: Option<Vec<Value>> = None;
        for (index, item) in items.iter().enumerate() {
            let result = self.visit_node(item.clone(), visit, memo)?;
            *matched |= result.matched;
            if result.changed && changed.is_none() {
                let mut copied = Vec::with_capacity(items.len());
                copied.extend_from_slice(&items[..index]);
                changed = Some(copied);
            }
            if let Some(changed) = &mut changed {
                changed.push(result.value);
            }
        }
        Ok(changed)
    }

    /// The result shares the original value if no child changed.
    fn visit_children(
        &mut self,
        value: Value,
        visit: &mut Visit,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        let span = visit.span;
        if visit.concrete {
            if let Some(Value::Data { constructor, .. }) = super::concrete::tree_symbol(&value) {
                if matches!(constructor.as_str(), "lex" | "lit") {
                    return Ok(VisitResult::unchanged(value));
                }
                let is_top = constructor == "start";
                return self.visit_tree_arguments(value, visit, is_top, memo);
            }
            if super::concrete::parts(&value, "Tree", "char").is_some() {
                return Ok(VisitResult::unchanged(value));
            }
        }
        let mut matched = false;
        let changed = match &value {
            Value::List(values) => self
                .visit_items(values, visit, memo, &mut matched)?
                .map(|values| Value::List(values.into())),
            Value::Tuple(values) => self
                .visit_items(values, visit, memo, &mut matched)?
                .map(|values| Value::Tuple(values.into())),
            Value::Set(values) => match self.visit_items(values, visit, memo, &mut matched)? {
                Some(values) => {
                    let mut result = crate::entries::Elements::default();
                    for value in values {
                        if !result.holds(&value).map_err(|m| self.semantic(m, span))? {
                            result.push_new(value);
                        }
                    }
                    Some(Value::Set(result.into()))
                }
                None => None,
            },
            Value::Map(entries) => {
                let mut visited = Vec::new();
                let mut changed = false;
                for (key, value) in entries.iter() {
                    let key = self.visit_node(key.clone(), visit, memo)?;
                    let value = self.visit_node(value.clone(), visit, memo)?;
                    matched |= key.matched | value.matched;
                    changed |= key.changed | value.changed;
                    visited.push((key.value, value.value));
                }
                if changed {
                    let mut result = crate::entries::Entries::default();
                    for (key, value) in visited {
                        if let Some(index) =
                            result.find(&key).map_err(|m| self.semantic(m, span))?
                        {
                            result.replace(index, (key, value));
                        } else {
                            result.push_new((key, value));
                        }
                    }
                    Some(Value::Map(result.into()))
                } else {
                    None
                }
            }
            Value::Node {
                name,
                children,
                keywords,
            } => {
                let new_children = self.visit_items(children, visit, memo, &mut matched)?;
                let new_keywords = self.visit_keywords(keywords, visit, memo, &mut matched)?;
                (new_children.is_some() || new_keywords.is_some()).then(|| Value::Node {
                    name: name.clone(),
                    children: new_children.map_or_else(|| children.clone(), Into::into),
                    keywords: new_keywords.map_or_else(|| keywords.clone(), Into::into),
                })
            }
            Value::Data {
                datatype,
                constructor,
                fields,
                arguments,
                keywords,
                declaration,
            } => {
                let new_fields = self.visit_items(fields, visit, memo, &mut matched)?;
                let new_keywords = self.visit_keywords(keywords, visit, memo, &mut matched)?;
                if new_fields.is_none() && new_keywords.is_none() {
                    None
                } else {
                    let fields = new_fields.unwrap_or_else(|| fields.to_vec());
                    let keywords = new_keywords.map_or_else(|| keywords.clone(), Into::into);
                    if datatype == "type" && constructor == "type" {
                        let [symbol, definitions] = fields.as_slice() else {
                            return Err(self.error(
                                span,
                                "UnexpectedType",
                                "A reified type requires two fields.",
                            ));
                        };
                        let mut value =
                            crate::reification::from_parts(symbol.clone(), definitions.clone())
                                .map_err(|m| self.semantic(m, span))?;
                        if let Value::Data {
                            declaration: stored,
                            arguments: stored_arguments,
                            keywords: stored_keywords,
                            ..
                        } = &mut value
                        {
                            *stored = declaration.clone();
                            // The pinned traversal retains the original type
                            // arguments even when the represented symbol changes.
                            *stored_arguments = arguments.clone();
                            *stored_keywords = keywords;
                        }
                        Some(value)
                    } else if let Some(c) = declaration {
                        // Positional children determine generic type arguments.
                        // Explicit keywords retain their values without changing
                        // those arguments in the pinned constructor reconstruction.
                        for parameter in &c.keywords {
                            if let Some(value) = keywords.get(parameter.name.as_str()) {
                                if !value.matches(&parameter.ty) {
                                    return Err(self.error(
                                        span,
                                        "UnexpectedType",
                                        "A visited keyword field has an incompatible type.",
                                    ));
                                }
                            }
                        }
                        // construct does not evaluate absent keyword defaults.
                        let result = self
                            .construct(
                                c.clone(),
                                fields.into_iter().map(TypedValue::plain).collect(),
                                crate::VecMap::new(),
                                span,
                            )
                            .map_err(|error| match error {
                                ExecutionError::Diagnostic(d) if d.kind == "CallFailed" => self
                                    .error(
                                        span,
                                        "UnexpectedType",
                                        "A visited constructor field has an incompatible type.",
                                    ),
                                error => error,
                            })?;
                        let mut value = result.value;
                        if let Value::Data {
                            keywords: stored, ..
                        } = &mut value
                        {
                            *stored = keywords;
                        }
                        Some(value)
                    } else {
                        Some(Value::Data {
                            datatype: *datatype,
                            constructor: *constructor,
                            fields: fields.into(),
                            arguments: arguments.clone(),
                            keywords,
                            declaration: None,
                        })
                    }
                }
            }
            _ => None,
        };
        Ok(VisitResult {
            matched,
            changed: changed.is_some(),
            value: changed.unwrap_or(value),
        })
    }

    fn visit_keywords(
        &mut self,
        keywords: &crate::keywords::Keywords,
        visit: &mut Visit,
        memo: &mut AmbiguityMemo,
        matched: &mut bool,
    ) -> Result<Option<BTreeMap<String, Value>>, ExecutionError> {
        if keywords.is_empty() {
            return Ok(None);
        }
        let values: Vec<_> = keywords.values().cloned().collect();
        let Some(values) = self.visit_items(&values, visit, memo, matched)? else {
            return Ok(None);
        };
        Ok(Some(keywords.keys().cloned().zip(values).collect()))
    }

    // TraversalEvaluator.visitADTOnce traverses the concrete arguments directly
    // when every case is a concrete syntax pattern.
    fn visit_tree_arguments(
        &mut self,
        mut value: Value,
        visit: &mut Visit,
        is_top: bool,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        let (_, args) = super::concrete::tree_application(&value).unwrap();
        let mut matched = false;
        let mut replacements = Vec::new();
        for (index, arg) in args.iter().enumerate() {
            let concrete_argument = if is_top { index == 1 } else { index % 2 == 0 };
            if !concrete_argument {
                continue;
            }
            let child = self.visit_node(arg.clone(), visit, memo)?;
            matched |= child.matched;
            if child.changed {
                replacements.push((index, child.value));
            }
        }
        let changed = !replacements.is_empty();
        if changed {
            let Value::Data {
                fields, keywords, ..
            } = &mut value
            else {
                unreachable!()
            };
            let Value::List(args) = &mut fields[1] else {
                unreachable!()
            };
            for (index, replacement) in replacements {
                args[index] = replacement;
            }
            // The reference reconstructs an application without its keywords.
            *keywords = Default::default();
        }
        Ok(VisitResult {
            value,
            matched,
            changed,
        })
    }
}

/// The names that the cases select, if each case selects a constructor.
fn selected_names(cases: &[VisitCase]) -> Names {
    let mut names = Names::default();
    for case in cases {
        match case
            .pattern
            .as_ref()
            .and_then(super::functions::selected_constructor)
        {
            Some(name) => names.add(&name),
            None => return Names::ALL,
        }
    }
    names
}

fn is_concrete_pattern(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Concrete(..) => true,
        PatternKind::Becomes(_, _, inner) => is_concrete_pattern(inner),
        _ => false,
    }
}

// Unknown names and aliases can denote string types or string values.
fn cannot_match_string(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Constructor(..)
        | PatternKind::Node(..)
        | PatternKind::List(_)
        | PatternKind::Set(_)
        | PatternKind::Tuple(_) => true,
        PatternKind::Literal(expression) => {
            matches!(
                &expression.kind,
                ExprKind::Integer(_) | ExprKind::Boolean(_)
            ) || matches!(&expression.kind, ExprKind::Unary(op, inner) if op == "-" && matches!(inner.kind, ExprKind::Integer(_)))
        }
        PatternKind::Typed(ty, _) => matches!(
            ty.unlabel(),
            Type::Int
                | Type::Num
                | Type::Bool
                | Type::Void
                | Type::Node
                | Type::List(_)
                | Type::Set(_)
                | Type::Map(_, _)
                | Type::Tuple(_)
                | Type::Function(_, _)
                | Type::Overloaded(_)
        ),
        PatternKind::Becomes(_, _, inner) => cannot_match_string(inner),
        _ => false,
    }
}
