//! Reflective module parsing uses the same fixed grammar as bootstrap fragments.
use super::*;
use crate::grammar_values::SyntaxType;
use crate::reflective::Reflective;

impl Evaluator<'_> {
    pub(super) fn reflective_function(
        &self,
        operation: Reflective,
        name: &str,
        arguments: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        match operation {
            Reflective::LineSeparator => Ok(TypedValue::plain(Value::String(
                if cfg!(target_os = "windows") {
                    "\r\n"
                } else {
                    "\n"
                }
                .into(),
            ))),
            Reflective::CompiledMode => Ok(TypedValue::plain(Value::Boolean(false))),
            Reflective::ParseModule => {
                let Value::Location(input) = &arguments[0].value else {
                    unreachable!()
                };
                let origin = input.uri();
                let text = self.resource_text(input, span, true, None)?;
                let environment = self.fixed_rascal_grammar(span)?;
                let root = SyntaxType::Start(Box::new(SyntaxType::Sort("Module".into())));
                let grammar = crate::grammar_values::prepare(
                    &root.symbol(),
                    &Value::Map(environment.definitions.clone()),
                    self.interrupt,
                )
                .map_err(|message| self.grammar_error(message, span))?;
                let value = grammar
                    .parse(&origin, &text, Default::default(), self.interrupt)
                    // Reflective parsing keeps an ambiguity as a diagnostic, as before forest support.
                    .map_err(|failure| self.parse_exception((*failure.diagnostic).into()))?;
                Ok(TypedValue::plain(value))
            }
            _ => Err(self.error(
                span,
                "UnsupportedOperation",
                format!("util::Reflective::{name} is not implemented in this runtime."),
            )),
        }
    }
}
