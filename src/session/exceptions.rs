//! Value-carrying exceptions and catch/finally evaluation through the existing matcher.
use super::*;
use crate::command::CatchHandler;

impl Evaluator<'_> {
    pub(super) fn tree_recovery_error(
        &self,
        tree: &Value,
        error: ExecutionError,
        span: Span,
    ) -> ExecutionError {
        let Value::Data { keywords, .. } = tree else {
            return error;
        };
        let Some(location @ Value::Location(_)) = keywords.get("src") else {
            return self.error(
                span,
                "NullPointerException",
                "The error tree has no source location.",
            );
        };
        let ExecutionError::Thrown(cause) = error else {
            return error;
        };
        self.runtime_error(
            span,
            "ParseErrorRecovery",
            cause.diagnostic.message,
            vec![cause.value, location.clone()],
        )
    }

    pub(super) fn thrown(&self, value: Value, span: Span) -> ExecutionError {
        ExecutionError::Thrown(Box::new(ThrownValue {
            dispatch_mismatch: false,
            diagnostic: Diagnostic::at(&self.source, span, "Throw", value.display()),
            value,
        }))
    }
    pub(super) fn runtime_error(
        &self,
        span: Span,
        kind: &str,
        message: impl Into<String>,
        fields: Vec<Value>,
    ) -> ExecutionError {
        let value = Value::Data {
            datatype: "RuntimeException".into(),
            constructor: kind.into(),
            arguments: Default::default(),
            fields: fields.into(),
            keywords: BTreeMap::new().into(),
            declaration: None,
        };
        ExecutionError::Thrown(Box::new(ThrownValue {
            dispatch_mismatch: false,
            value,
            diagnostic: Diagnostic::at(&self.source, span, kind, message),
        }))
    }
    fn catch_value(
        &mut self,
        value: TypedValue,
        handlers: &[CatchHandler],
    ) -> Result<Option<Flow>, ExecutionError> {
        let parent = self.scope;
        for handler in handlers {
            self.check(handler.body.span)?;
            let Some(pattern) = &handler.pattern else {
                return self.control_stmt(&handler.body).map(Some);
            };
            let resolved = self.resolved_pattern(pattern)?.pattern.clone();
            let mut matcher = super::patterns::Matcher::new(resolved, value.clone());
            while let Some(bindings) = self.matcher_next(&mut matcher)? {
                self.scope = self.session.scopes.allocate(parent);
                self.install_matches(&bindings);
                let result = self.control_stmt(&handler.body);
                self.scope = parent;
                match result {
                    Ok(Flow::Fail(_)) => continue,
                    Err(ExecutionError::Transfer(flow)) if matches!(*flow, Flow::Fail(_)) => {
                        continue;
                    }
                    Ok(Flow::Value(_)) => {
                        return Ok(Some(Flow::Value(TypedValue::plain(Value::Void))));
                    }
                    other => return other.map(Some),
                }
            }
        }
        Ok(None)
    }
    pub(super) fn try_statement(
        &mut self,
        body: &Stmt,
        handlers: &[CatchHandler],
        finally: Option<&Stmt>,
    ) -> Result<Flow, ExecutionError> {
        self.check_stack(body.span)?;
        let mut outcome = self.control_stmt(body);
        if let Some(exception) = self.caught(&mut outcome, body.span) {
            match self.catch_value(exception, handlers) {
                Ok(Some(flow)) => outcome = Ok(flow),
                Ok(None) => {}
                Err(error) => outcome = Err(error),
            }
        }
        if let Some(finally) = finally {
            let cleanup = self.control_stmt(finally);
            if !matches!(cleanup, Ok(Flow::Value(_))) && !stops(&outcome) {
                return cleanup;
            }
        }
        outcome
    }
    /// The value that the handlers of a `try` statement can catch.
    pub(super) fn caught<T>(
        &self,
        outcome: &mut Result<T, ExecutionError>,
        body: Span,
    ) -> Option<TypedValue> {
        match outcome {
            Err(ExecutionError::Thrown(exception)) => {
                Some(TypedValue::plain(exception.value.clone()))
            }
            Err(error) if Self::runtime_failure(error) => {
                *outcome = Err(self.error(
                    body,
                    "UnsupportedOperation",
                    "Catching this native runtime failure is not supported yet.",
                ));
                None
            }
            _ => None,
        }
    }
}

/// The evaluation cannot continue. The result of a `finally` statement does not replace
/// this error.
pub(super) fn stops<T>(outcome: &Result<T, ExecutionError>) -> bool {
    matches!(outcome, Err(ExecutionError::Diagnostic(d))
        if matches!(d.kind.as_str(), "Interrupted" | "ResourceLimit" | "NotLinked"))
}

pub(super) fn runtime_schema() -> crate::fields::Datatype {
    use crate::fields::{ConstructorFields, Datatype};
    let entries = [
        ("NoSuchField", vec![(Type::Str, "name")]),
        (
            "CallFailed",
            vec![(Type::List(Shared::from(Type::Value)), "arguments")],
        ),
        ("IndexOutOfBounds", vec![(Type::Int, "index")]),
        ("IllegalArgument", vec![]),
        ("ArithmeticException", vec![(Type::Str, "message")]),
        ("NoSuchKey", vec![(Type::Value, "key")]),
        (
            "MultipleKey",
            vec![
                (Type::Value, "key"),
                (Type::Value, "first"),
                (Type::Value, "second"),
            ],
        ),
        ("EmptyList", vec![]),
        ("EmptyMap", vec![]),
        ("EmptySet", vec![]),
        ("UnavailableInformation", vec![]),
        ("IO", vec![(Type::Str, "message")]),
        ("PathNotFound", vec![(Type::Loc, "location")]),
        ("ParseError", vec![(Type::Loc, "location")]),
        (
            "Ambiguity",
            vec![
                (Type::Loc, "location"),
                (Type::Str, "nonterminal"),
                (Type::Str, "sentence"),
            ],
        ),
        ("Java", vec![(Type::Str, "class"), (Type::Str, "message")]),
        ("MalFormedURI", vec![(Type::Str, "uri")]),
        (
            "MultipleKey",
            vec![
                (Type::Value, "key"),
                (Type::Value, "first"),
                (Type::Value, "second"),
            ],
        ),
    ];
    Datatype {
        native_origin: None,
        order: Vec::new(),
        overloads: BTreeMap::from([(
            "IllegalArgument".into(),
            vec![ConstructorFields {
                common_keywords: 0,
                positional: vec![(Type::Value, "v".into()), (Type::Str, "message".into())],
                keywords: vec![],
            }
            .into()],
        )]),
        common_keywords: Vec::new(),
        reification_incomplete: true,
        parameters: vec![],
        constructors: entries
            .into_iter()
            .map(|(name, fields)| {
                (
                    name.into(),
                    ConstructorFields {
                        common_keywords: 0,
                        positional: fields
                            .into_iter()
                            .map(|(ty, name)| (ty, name.into()))
                            .collect(),
                        keywords: vec![],
                    }
                    .into(),
                )
            })
            .collect(),
    }
}
