//! Read a JAR manifest through the project resource provider.
use super::*;
use crate::{location::SourceLocationValue, ResourceError};

impl Evaluator<'_> {
    pub(super) fn read_manifest(
        &self,
        location: &SourceLocationValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let bytes = self.resource_bytes(location, span, true)?;
        let attrs =
            crate::manifest::parse(&bytes, self.interrupt).map_err(|error| match error {
                ResourceError::Io(message) => {
                    self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
                }
                ResourceError::Interrupted => {
                    self.error(span, "Interrupted", "Manifest reading was interrupted.")
                }
                _ => unreachable!("The parser reports malformed input and interruption."),
            })?;
        let values = attrs
            .into_values()
            .map(|(name, value)| (Value::String(name), Value::String(value)))
            .collect();
        Ok(TypedValue::plain(Value::Map(values)))
    }
}
