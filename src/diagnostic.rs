use serde::Serialize;

use crate::{Location, Source, Span};

#[derive(Clone, Debug, Serialize)]
pub struct Diagnostic {
    pub kind: String,
    pub message: String,
    pub location: Location,
}

impl Diagnostic {
    pub(crate) fn at(source: &Source, span: Span, kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            location: source
                .location(span)
                .expect("The diagnostic span belongs to its source."),
        }
    }
}
