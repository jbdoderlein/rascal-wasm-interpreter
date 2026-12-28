//! The start expression of a compiled Salix application (D71).
//!
//! The compiler adds a function with the expression at the end of the application module. Thus
//! the expression can use each declaration of the module, and no position in the module changes.
use crate::Diagnostic;

/// The name of the source of the expression in an error of the compiler.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SOURCE: &str = "application:///expression";
/// The function that makes the application. Its name is not `main`, because the expression can
/// call a function `main` of the module.
pub(crate) const FUNCTION: &str = "rascalApplication";

/// The expression without the white space around it and without the semicolon.
pub(crate) fn normalize(expression: &str) -> &str {
    expression.trim().trim_end_matches(';').trim_end()
}

/// The position of the expression in the application module.
pub(crate) struct Start<'a> {
    module: &'a str,
    offset: usize,
    /// The number of lines before the expression. The expression starts at the first column.
    lines: usize,
    pub expression: &'a str,
}
impl<'a> Start<'a> {
    /// Add the function to the text of the module.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn add(module: &'a str, code: &mut String, expression: &'a str) -> Self {
        *code += &format!("\nvalue {FUNCTION}() =\n");
        let start = Self {
            module,
            offset: code.chars().count(),
            lines: code.matches('\n').count(),
            expression,
        };
        *code += &format!("{expression};\n");
        start
    }
    /// The file `application.txt` of the build.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(&self) -> String {
        let (offset, lines) = (self.offset, self.lines);
        format!("{}\n{offset}\n{lines}\n{}", self.module, self.expression)
    }
    #[cfg(all(feature = "standalone", feature = "browser-salix"))]
    pub fn read(text: &'a str) -> Self {
        let mut parts = text.splitn(4, '\n');
        let mut part = || parts.next().expect("The compiler wrote this file.");
        let module = part();
        let mut number = || part().parse().expect("The compiler wrote this number.");
        Self {
            module,
            offset: number(),
            lines: number(),
            expression: part(),
        }
    }
    /// Change an error in the function to an error in the expression.
    pub fn relocate(&self, error: &mut Diagnostic, source: &str) {
        let location = &mut error.location;
        if location.source != self.module || location.offset < self.offset {
            return;
        }
        location.source = source.into();
        location.offset -= self.offset;
        for position in [&mut location.begin, &mut location.end] {
            position.line -= self.lines;
        }
    }
}
