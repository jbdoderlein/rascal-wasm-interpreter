//! Collect loop results in scopes owned by the existing session store.
use super::*;

static VALUES: std::sync::LazyLock<crate::name::Ident> =
    std::sync::LazyLock::new(|| "$accumulator".into());
// This binding exists after the loop if the loop has values.
const CLOSED: &str = "$closed";

impl Evaluator<'_> {
    pub(super) fn begin_accumulation(&mut self, label: Option<&str>) -> AccumulationFrame {
        // A function value that captures the frame adds a capture, and keeps the scope.
        let mark = self.session.scopes.captures.get();
        let scope = self.session.scopes.allocate_detached();
        self.session.scopes.get_mut(scope).bindings.insert(
            *VALUES,
            Binding {
                ty: Type::List(Shared::from(Type::Void)),
                value: Value::List(Vec::new().into()),
                inferred: true,
                callable_declaration: false,
            },
        );
        let frame = AccumulationFrame {
            scope,
            mark,
            label: label.map(Into::into),
        };
        self.accumulators.push(frame.clone());
        frame
    }
    pub(super) fn finish_accumulation(
        &mut self,
        frame: AccumulationFrame,
        result: Result<Flow, ExecutionError>,
    ) -> Result<Flow, ExecutionError> {
        let popped = self
            .accumulators
            .pop()
            .expect("An active loop has an accumulation frame.");
        debug_assert_eq!(popped.scope, frame.scope);
        let written = matches!(&self.session.scopes.get(frame.scope).bindings[*VALUES].value,Value::List(values) if !values.is_empty());
        if written {
            self.session
                .scopes
                .get_mut(frame.scope)
                .bindings
                .insert(
                    CLOSED.into(),
                    Binding {
                        ty: Type::Bool,
                        value: Value::Boolean(true),
                        inferred: false,
                        callable_declaration: false,
                    },
                );
        }
        let result = match result {
            Ok(Flow::Value(_)) => Ok(Flow::Value(TypedValue::plain(
                self.session.scopes.get(frame.scope).bindings[*VALUES]
                    .value
                    .clone(),
            ))),
            other => other,
        };
        self.session.scopes.release(frame.scope, frame.mark);
        result
    }
    pub(super) fn finish_string_accumulation(&mut self, frame: AccumulationFrame) {
        // Accumulator.done returns its string before finalizing a separate list writer.
        let popped = self
            .accumulators
            .pop()
            .expect("A rendered string has an accumulation frame.");
        debug_assert_eq!(popped.scope, frame.scope);
        self.session.scopes.release(frame.scope, frame.mark);
    }
    pub(super) fn append_statement(
        &mut self,
        target: Option<&str>,
        body: &Stmt,
        span: Span,
    ) -> Result<Flow, ExecutionError> {
        let span = self.trim_span(span);
        // Resolve the target before evaluating its statement, as Statement.Append does.
        let frame = self
            .accumulators
            .iter()
            .rev()
            .find(|frame| target.is_none() || frame.label.as_deref() == target)
            .cloned()
            .ok_or_else(|| {
                self.error(
                    span,
                    "UnguardedAppend",
                    "Append requires an active accumulation target.",
                )
            })?;
        let result = self.control_stmt(body)?;
        if let Flow::Value(value) = &result {
            let bindings = &self.session.scopes.get(frame.scope).bindings;
            if bindings.contains_key(CLOSED.into()) {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "A finalized nonempty accumulation target cannot receive values.",
                ));
            }
            if matches!(value.value, Value::Void | Value::Uninitialized) {
                return Err(self.error(body.span, "NonVoidTypeRequired", "Append requires a value."));
            }
            let binding = self
                .session
                .scopes
                .get_mut(frame.scope)
                .bindings
                .get_mut(*VALUES)
                .unwrap();
            let Type::List(element) = &binding.ty else {
                unreachable!()
            };
            binding.ty = Type::List(Shared::from(element.lub(&value.value.ty())));
            let Value::List(values) = &mut binding.value else {
                unreachable!()
            };
            values.push(value.value.clone());
        }
        Ok(result)
    }
    pub(super) fn accumulating_for(
        &mut self,
        clauses: &[Clause],
        body: &Stmt,
        label: Option<&str>,
        _span: Span,
    ) -> Result<Flow, ExecutionError> {
        let frame = self.begin_accumulation(label);
        let parent = self.scope;
        let mark = self.session.scopes.captures.get();
        let scope = self.session.scopes.allocate(parent);
        self.scope = scope;
        self.loops += 1;
        let result = self
            .walk_clauses(
                clauses,
                0,
                ClauseMode::Shared,
                &mut |e| match e.control_stmt(body)? {
                    Flow::Break(None)|Flow::Continue(None) if label.is_some()=>Err(e.error(_span,"UnsupportedOperation","Unlabeled control in this labeled loop exposes an upstream error. Use the explicit loop label.")),
                    Flow::Value(_) => Ok(false),
                    Flow::Continue(target) if target.as_deref() == label => Ok(false),
                    Flow::Break(target) if target.as_deref() == label => Ok(true),
                    Flow::Fail(target) if target.is_none() || target.as_deref() == label => {
                        Ok(false)
                    }
                    flow => Err(ExecutionError::Transfer(Box::new(flow))),
                },
            )
            .map(|_| Flow::Value(TypedValue::plain(Value::Void)));
        self.loops -= 1;
        self.scope = parent;
        self.session.scopes.release(scope, mark);
        self.finish_accumulation(frame, result)
    }
    pub(super) fn accumulating_loop(
        &mut self,
        label: Option<&str>,
        run: impl FnOnce(&mut Self) -> Result<Flow, ExecutionError>,
    ) -> Result<Flow, ExecutionError> {
        let frame = self.begin_accumulation(label);
        let parent = self.scope;
        self.loops += 1;
        let result = run(self);
        self.loops -= 1;
        self.scope = parent;
        self.finish_accumulation(frame, result)
    }
    pub(super) fn iterate_while(
        &mut self,
        condition: &Expr,
        do_first: bool,
        label: Option<&str>,
        span: Span,
        body: &mut dyn FnMut(&mut Self) -> Result<Flow, ExecutionError>,
    ) -> Result<Flow, ExecutionError> {
        if do_first {
            self.iterate_do_while(condition, body)
        } else {
            self.iterate_condition_while(&[Clause::Filter(condition.clone())], label, span, body)
        }
    }
    #[inline(never)]
    pub(super) fn iterate_do_while(
        &mut self,
        condition: &Expr,
        body: &mut dyn FnMut(&mut Self) -> Result<Flow, ExecutionError>,
    ) -> Result<Flow, ExecutionError> {
        loop {
            match body(self)? {
                // The pinned do-while evaluator does not inspect break/continue labels.
                Flow::Break(_) => break,
                Flow::Continue(_) | Flow::Value(_) => {}
                flow => return Ok(flow),
            }
            if !self.boolean(condition)? {
                break;
            }
        }
        Ok(Flow::Value(TypedValue::plain(Value::Void)))
    }
    #[inline(never)]
    pub(super) fn iterate_condition_while(
        &mut self,
        clauses: &[Clause],
        label: Option<&str>,
        span: Span,
        body: &mut dyn FnMut(&mut Self) -> Result<Flow, ExecutionError>,
    ) -> Result<Flow, ExecutionError> {
        loop {
            let mut ran = false;
            let mut stop = false;
            self.walk_clauses(clauses, 0, ClauseMode::Shared, &mut |e| match body(e)?
                    {
                        Flow::Break(None)|Flow::Continue(None) if label.is_some()=>Err(e.error(span,"UnsupportedOperation","Unlabeled control in this labeled loop exposes an upstream error. Use the explicit loop label.")),
                        Flow::Fail(target) if target.as_deref() == label => Ok(false),
                        Flow::Value(_) => {
                            ran = true;
                            Ok(true)
                        }
                        Flow::Continue(target) if target.as_deref() == label => {
                            ran = true;
                            Ok(true)
                        }
                        Flow::Break(target) if target.as_deref() == label => {
                            ran = true;
                            stop = true;
                            Ok(true)
                        }
                        flow => Err(ExecutionError::Transfer(Box::new(flow))),
                    })?;
            if !ran || stop {
                break;
            }
        }
        Ok(Flow::Value(TypedValue::plain(Value::Void)))
    }
}
