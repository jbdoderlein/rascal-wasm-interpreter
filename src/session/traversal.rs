//! Visit evaluation uses bounded recursion and the session match search.
use super::patterns::{Matcher, ResolvedPatternKind};
use super::*;
use crate::command::{Pattern, PatternKind, VisitCase, VisitCaseBody, VisitStrategy};
use std::ops::Range;

pub(super) const VISIT_DEPTH_LIMIT: usize = 32;

#[derive(Clone)]
struct VisitResult {
    value: Value,
    matched: bool,
    changed: bool,
}
type AmbiguityMemo = Vec<(Value, VisitResult)>;

enum VisitMatcher {
    Default,
    Pattern(Matcher),
    Regex(Box<super::regex::Cursor>),
}
impl VisitResult {
    fn unchanged(value: Value) -> Self {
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

            if self.visits.len() >= VISIT_DEPTH_LIMIT {
                return Err(self.error(
                    span,
                    "ResourceLimit",
                    "Visit nesting exceeded the depth limit of 32.",
                ));
            }
            let concrete = cases
                .iter()
                .all(|case| case.pattern.as_ref().is_some_and(is_concrete_pattern));
            self.visits.push(label.map(str::to_owned));
            let result = (|| {
                let result = self.visit_node(
                    subject.value,
                    strategy,
                    cases,
                    span,
                    concrete,
                    &mut Vec::new(),
                )?;
                let ty = if matches!(strategy, VisitStrategy::Default) {
                    if !result.value.matches(&subject.ty) {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The visit result does not match the subject type.",
                        ));
                    }
                    subject.ty
                } else {
                    result.value.ty()
                };
                Ok(TypedValue {
                    value: result.value,
                    ty,
                })
            })();
            self.visits.pop();
            result
        })();
        self.scope = parent;
        result
    }

    fn visit_node(
        &mut self,
        value: Value,
        strategy: VisitStrategy,
        cases: &[VisitCase],
        span: Span,
        concrete: bool,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        self.check(span)?;
        if self.traversal_depth >= VISIT_DEPTH_LIMIT {
            return Err(self.error(
                span,
                "ResourceLimit",
                "Visit traversal exceeded the depth limit of 32.",
            ));
        }
        self.traversal_depth += 1;
        let result = self.visit_node_inner(value, strategy, cases, span, concrete, memo);
        self.traversal_depth -= 1;
        result
    }

    fn visit_node_inner(
        &mut self,
        value: Value,
        strategy: VisitStrategy,
        cases: &[VisitCase],
        span: Span,
        concrete: bool,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        // TraversalEvaluator treats strings separately for every strategy.
        if let Value::String(text) = value {
            return self.visit_string(text, cases, span);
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
            result = self.visit_rules_fixed(result.value, cases, span, fixed)?;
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
                let children =
                    self.visit_children(result.value, strategy, cases, span, concrete, memo)?;
                memo.push((key, children.clone()));
                children
            }
        } else {
            self.visit_children(result.value, strategy, cases, span, concrete, memo)?
        };
        if top_down {
            children.matched |= result.matched;
            children.changed |= result.changed;
            return Ok(children);
        }
        if breaking && children.matched {
            return Ok(children);
        }
        let mut top = self.visit_rules_fixed(children.value, cases, span, fixed)?;
        top.matched |= children.matched;
        top.changed |= children.changed;
        Ok(top)
    }

    fn visit_rules_fixed(
        &mut self,
        value: Value,
        cases: &[VisitCase],
        span: Span,
        fixed: bool,
    ) -> Result<VisitResult, ExecutionError> {
        let (mut result, _) = self.visit_rules(value, cases, span, false)?;
        if fixed && result.changed {
            loop {
                self.check(span)?;
                let (next, _) = self.visit_rules(result.value, cases, span, false)?;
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
    ) -> Result<(VisitResult, Option<Range<usize>>), ExecutionError> {
        let parent = self.scope;
        let saved_span = self.current_span;
        let result = (|| {
            for case in cases {
                self.check(case.span)?;
                self.current_span = case.span;
                if case.pattern.as_ref().is_some_and(|p| super::functions::skips_case(p, &value)) {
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
                        let execution = (|| {
                            match &case.body {
                                VisitCaseBody::Rewrite(expr) => Ok(Flow::Insert(e.expr(expr)?)),
                                VisitCaseBody::Action(statements) => {
                                    for statement in statements {
                                        let flow = e.control_stmt(statement)?;
                                        if !matches!(flow, Flow::Value(_)) { return Ok(flow); }
                                    }
                                    Ok(Flow::Value(TypedValue::plain(Value::Void)))
                                }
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
                                if case.pattern.is_none() {
                                    return Err(e.error(case.span, "UnsupportedOperation", "Insert from a default visit case is not supported."));
                                }
                                if string {
                                    if range.is_none() && !matches!(case.pattern.as_ref().map(|p| &p.kind), Some(PatternKind::Literal(_) | PatternKind::Typed(_, _))) {
                                        return Err(e.error(case.span, "UnsupportedOperation", "String replacement requires a literal, typed, or regex pattern."));
                                    }
                                    if !matches!(replacement.value, Value::String(_)) {
                                        return Err(e.error(span, "UnexpectedType", "A string visit requires a string replacement."));
                                    }
                                } else if !replacement.ty.is_subtype_of(&expected) {
                                    return Err(e.error(span, "UnexpectedType", "The replacement type does not match the pattern type."));
                                }
                                applied = Some((VisitResult { value: replacement.value, matched: true, changed: true }, range.clone()));
                                Ok(true)
                            }
                            Flow::Value(_) => {
                                applied = Some((VisitResult { value: value.clone(), matched: true, changed: false }, None));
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

    fn visit_string(
        &mut self,
        text: String,
        cases: &[VisitCase],
        span: Span,
    ) -> Result<VisitResult, ExecutionError> {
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
                    && case.pattern.as_ref().is_some_and(|pattern| match &pattern.kind {
                        PatternKind::Regex(raw) => super::regex::supplementary_visit_pattern(raw),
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
            return self
                .visit_rules(Value::String(text), cases, span, true)
                .map(|(result, _)| result);
        }
        let mut matched = false;
        let mut offset = 0;
        let mut copied = 0;
        let mut rewritten = None;
        while offset < text.len() {
            self.check(span)?;
            let (result, range) =
                self.visit_rules(Value::String(text[offset..].to_owned()), cases, span, true)?;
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

    fn visit_children(
        &mut self,
        value: Value,
        strategy: VisitStrategy,
        cases: &[VisitCase],
        span: Span,
        concrete: bool,
        memo: &mut AmbiguityMemo,
    ) -> Result<VisitResult, ExecutionError> {
        if concrete {
            if let Some(Value::Data { constructor, .. }) = super::concrete::tree_symbol(&value) {
                if matches!(constructor.as_str(), "lex" | "lit") {
                    return Ok(VisitResult::unchanged(value));
                }
                let is_top = constructor == "start";
                return self.visit_tree_arguments(value, strategy, cases, span, is_top, memo);
            }
            if super::concrete::parts(&value, "Tree", "char").is_some() {
                return Ok(VisitResult::unchanged(value));
            }
        }
        let mut matched = false;
        let mut changed = false;
        let mut child = |e: &mut Self, value| {
            let result = e.visit_node(value, strategy, cases, span, concrete, memo)?;
            matched |= result.matched;
            changed |= result.changed;
            Ok::<_, ExecutionError>(result.value)
        };
        let value = match value {
            Value::List(values) => Value::List(
                values
                    .into_iter()
                    .map(|v| child(self, v))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Tuple(values) => Value::Tuple(
                values
                    .into_iter()
                    .map(|v| child(self, v))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Set(values) => {
                let values: Vec<_> = values
                    .into_iter()
                    .map(|v| child(self, v))
                    .collect::<Result<_, _>>()?;
                if !changed {
                    return Ok(VisitResult {
                        value: Value::Set(values.into()),
                        matched,
                        changed,
                    });
                }
                let mut result = crate::entries::Elements::default();
                for value in values {
                    if !result.holds(&value).map_err(|m| self.semantic(m, span))? {
                        result.push_new(value);
                    }
                }
                Value::Set(result.into())
            }
            Value::Map(values) => {
                let values: Vec<_> = values
                    .into_iter()
                    .map(|(k, v)| Ok((child(self, k)?, child(self, v)?)))
                    .collect::<Result<_, ExecutionError>>()?;
                if !changed {
                    return Ok(VisitResult {
                        value: Value::Map(values.into()),
                        matched,
                        changed,
                    });
                }
                let mut result = crate::entries::Entries::default();
                for (key, value) in values {
                    if let Some(index) =
                        result.find(&key).map_err(|m| self.semantic(m, span))?
                    {
                        result.replace(index, (key, value));
                    } else {
                        result.push_new((key, value));
                    }
                }
                Value::Map(result.into())
            }
            Value::Node {
                name,
                children,
                keywords,
            } => {
                let children = children
                    .into_iter()
                    .map(|v| child(self, v))
                    .collect::<Result<_, _>>()?;
                let keywords = keywords
                    .into_iter()
                    .map(|(name, value)| Ok((name, child(self, value)?)))
                    .collect::<Result<_, ExecutionError>>()?;
                Value::Node {
                    name,
                    children,
                    keywords,
                }
            }
            Value::Data {
                datatype,
                constructor,
                fields,
                arguments,
                keywords,
                declaration,
            } => {
                let fields: Vec<_> = fields
                    .into_iter()
                    .map(|v| child(self, v))
                    .collect::<Result<_, _>>()?;
                let keywords: BTreeMap<_, _> = keywords
                    .into_iter()
                    .map(|(n, v)| Ok((n, child(self, v)?)))
                    .collect::<Result<_, ExecutionError>>()?;
                if changed {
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
                            *stored = declaration;
                            // The pinned traversal retains the original type
                            // arguments even when the represented symbol changes.
                            *stored_arguments = arguments;
                            **stored_keywords = keywords.into();
                        }
                        return Ok(VisitResult {
                            value,
                            matched,
                            changed,
                        });
                    }
                    // Positional children determine generic type arguments.
                    // Explicit keywords retain their values without changing
                    // those arguments in the pinned constructor reconstruction.
                    if let Some(c) = &declaration {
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
                            **stored = keywords.into();
                        }
                        return Ok(VisitResult {
                            value,
                            matched,
                            changed,
                        });
                    }
                }
                Value::Data {
                    datatype,
                    constructor,
                    fields: fields.into(),
                    arguments,
                    keywords: keywords.into(),
                    declaration,
                }
            }
            value => value,
        };
        Ok(VisitResult {
            value,
            matched,
            changed,
        })
    }

    // TraversalEvaluator.visitADTOnce traverses the concrete arguments directly
    // when every case is a concrete syntax pattern.
    fn visit_tree_arguments(
        &mut self,
        mut value: Value,
        strategy: VisitStrategy,
        cases: &[VisitCase],
        span: Span,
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
            let child = self.visit_node(arg.clone(), strategy, cases, span, true, memo)?;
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
