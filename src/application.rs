//! The entry module of a compiled Salix application (D71).
//!
//! The compiler and the program have the same text of this module. Thus the program can
//! give the position in the expression for an error in this module.
use crate::Diagnostic;

/// The name of the source of the entry module.
pub(crate) const SOURCE: &str = "application:///expression";
/// The function that makes the `Content` value. Its name is not `main`, because the
/// expression can call a function `main` of the application.
pub(crate) const FUNCTION: &str = "rascalApplication";
const START: &str = "Content rascalApplication() =\n";
const END: &str = "\n;\n";

/// The expression without the white space around it and without the semicolon.
pub(crate) fn normalize(expression: &str) -> &str {
    expression.trim().trim_end_matches(';').trim_end()
}

/// The entry module. The normalized expression starts at the first column of a line.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn text(imports: &[String], expression: &str) -> String {
    let mut text = String::from("module RascalApplication\n");
    for module in imports {
        // The backslash permits a keyword as a name.
        text += &format!("import \\{};\n", module.replace("::", "::\\"));
    }
    text + START + expression + END
}

/// The expression in the text of an entry module.
pub(crate) fn expression(text: &str) -> &str {
    let start = text.find(START).expect("The text is an entry module.") + START.len();
    &text[start..text.len() - END.len()]
}

/// Change an error in the entry module to an error in the expression.
pub(crate) fn relocate(error: &mut Diagnostic, text: &str, source: &str) {
    let location = &mut error.location;
    if location.source != SOURCE {
        return;
    }
    let expression = expression(text);
    let header = &text[..text.len() - END.len() - expression.len()];
    location.source = source.into();
    location.offset = location.offset.saturating_sub(header.chars().count());
    for position in [&mut location.begin, &mut location.end] {
        position.line = position.line.saturating_sub(header.lines().count()).max(1);
    }
}
