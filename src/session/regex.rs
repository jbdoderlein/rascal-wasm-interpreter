//! Selected Java-compatible regex patterns with interruptible NFA execution.
use super::patterns::{MatchBindings, MatchError};
use super::*;
use regex_automata::{
    nfa::thompson::{self, State, NFA},
    util::look::Look,
};
use std::collections::HashSet;

const SOURCE_LIMIT: usize = 4096;
const NFA_LIMIT: usize = 256 * 1024;
const STATE_LIMIT: usize = 262_144;
const WORK_LIMIT: usize = 1_000_000;
const STACK_LIMIT: usize = 65_536;

fn error(span: Span, kind: &'static str, message: impl Into<String>) -> MatchError {
    MatchError {
        span,
        kind,
        message: message.into(),
    }
}
fn unsupported(span: Span, message: &str) -> MatchError {
    error(span, "UnsupportedOperation", message)
}
fn poll(interrupt: &dyn Fn() -> bool, span: Span) -> Result<(), MatchError> {
    if interrupt() {
        Err(error(span, "Interrupted", "Evaluation was interrupted."))
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
struct Flags {
    insensitive: bool,
    multiline: bool,
    dotall: bool,
    unix: bool,
}
#[derive(Clone, Debug)]
pub(super) struct Program {
    nfa: NFA,
    pub names: Vec<String>,
    flags: Flags,
    ascii_subject: bool,
}

struct Expansion<'a> {
    text: String,
    names: Vec<String>,
    flags: Flags,
    ascii_subject: bool,
    in_class: bool,
    class_first: bool,
    lookup: &'a dyn Fn(&str) -> Option<TypedValue>,
    span: Span,
}
impl Expansion<'_> {
    fn append(&mut self, text: &str) -> Result<(), MatchError> {
        self.text.push_str(text);
        if self.text.len() > SOURCE_LIMIT {
            return Err(error(
                self.span,
                "ResourceLimit",
                "The expanded regex exceeds 4096 bytes.",
            ));
        }
        Ok(())
    }
    fn interpolate(&mut self, name: &str) -> Result<(), MatchError> {
        if self.names.iter().any(|n| n == name) {
            return Err(unsupported(
                self.span,
                "Regex backreferences are not supported.",
            ));
        }
        let value = (self.lookup)(name).ok_or_else(|| {
            error(
                self.span,
                "UndeclaredVariable",
                format!("Variable {name:?} is not declared."),
            )
        })?;
        if matches!(value.value, Value::Uninitialized) {
            return Err(error(
                self.span,
                "UninitializedVariable",
                format!("Variable {name:?} is not initialized."),
            ));
        }
        let text = if let Value::String(s) = value.value {
            s
        } else {
            value.value.display()
        };
        if text.len() > SOURCE_LIMIT {
            return Err(error(
                self.span,
                "ResourceLimit",
                "The regex interpolation exceeds 4096 bytes.",
            ));
        }
        // RegExpLiteral.NamedInterpolationElement.escape has this exact escape set.
        let mut escaped = String::new();
        for c in text.chars() {
            if "^.|?*+()[\\".contains(c) {
                escaped.push('\\');
            }
            escaped.push(c);
        }
        // Interpolated text remains regex source under the pinned escape rule.
        self.static_part(&escaped)
    }
    fn expand(&mut self, source: &str, declarations: bool) -> Result<(), MatchError> {
        let chars: Vec<char> = source.chars().collect();
        let mut i = 0;
        let mut start = 0;
        while i < chars.len() {
            if chars[i] == '\\' {
                i = (i + 2).min(chars.len());
                continue;
            }
            if chars[i] != '<' {
                i += 1;
                continue;
            }
            self.static_part(&chars[start..i].iter().collect::<String>())?;
            let mut end = i + 1;
            while end < chars.len() && chars[end].is_ascii_alphanumeric() {
                end += 1;
            }
            let name: String = chars[i + 1..end].iter().collect();
            if name.is_empty() || end == chars.len() {
                return Err(unsupported(
                    self.span,
                    "This regex capture or interpolation name is not supported.",
                ));
            }
            match chars[end] {
                '>' => {
                    self.interpolate(&name)?;
                    i = end + 1;
                }
                ':' if declarations => {
                    if self.in_class {
                        return Err(unsupported(
                            self.span,
                            "A named regex capture inside a class is not supported.",
                        ));
                    }
                    if self.names.contains(&name) {
                        return Err(error(
                            self.span,
                            "RedeclaredVariable",
                            format!("Capture {name:?} is declared twice."),
                        ));
                    }
                    self.names.push(name);
                    self.append("(")?;
                    // The JVM skips regex whitespace after the capture colon.
                    let body = end + 1;
                    let inner_start = body
                        + chars[body..]
                            .iter()
                            .take_while(|c| {
                                matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
                            })
                            .count();
                    end = inner_start;
                    while end < chars.len() {
                        if chars[end] == '\\' {
                            end += 2;
                            continue;
                        }
                        if chars[end] == '<' {
                            end += 1;
                            while end < chars.len() && chars[end] != '>' {
                                end += 1;
                            }
                            if end < chars.len() {
                                end += 1;
                            }
                            continue;
                        }
                        if chars[end] == '>' {
                            break;
                        }
                        end += 1;
                    }
                    if end >= chars.len() {
                        return Err(error(
                            self.span,
                            "SyntaxError",
                            "The regex capture is not closed.",
                        ));
                    }
                    self.expand(&chars[inner_start..end].iter().collect::<String>(), false)?;
                    self.append(")")?;
                    i = end + 1;
                }
                _ => {
                    return Err(unsupported(
                        self.span,
                        "This regex capture or interpolation form is not supported.",
                    ))
                }
            }
            start = i;
        }
        self.static_part(&chars[start..].iter().collect::<String>())
    }
    fn static_part(&mut self, source: &str) -> Result<(), MatchError> {
        let chars: Vec<char> = source.chars().collect();
        let mut i = 0;
        let mut class = self.in_class;
        let mut first = self.class_first;
        let mut utf16 = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' {
                let Some(&next) = chars.get(i + 1) else {
                    return Err(error(
                        self.span,
                        "SyntaxError",
                        "The regex escape is incomplete.",
                    ));
                };
                if class {
                    first = false;
                }
                if next == 'x' && chars.get(i + 2) == Some(&'{') {
                    let digits: String = chars[i + 3..].iter().take_while(|c| **c != '}').collect();
                    if u32::from_str_radix(&digits, 16)
                        .is_ok_and(|n| (0xD800..=0xDFFF).contains(&n))
                    {
                        return Err(unsupported(
                            self.span,
                            "Surrogate regex escapes are not supported.",
                        ));
                    }
                }
                if next == 'u' {
                    let digits: String = chars.iter().skip(i + 2).take(4).collect();
                    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Err(error(
                            self.span,
                            "SyntaxError",
                            "A Java Unicode regex escape requires four hexadecimal digits.",
                        ));
                    }
                    let value = u16::from_str_radix(&digits, 16).unwrap();
                    if (0xD800..=0xDFFF).contains(&value) {
                        return Err(unsupported(
                            self.span,
                            "Surrogate regex escapes are not supported.",
                        ));
                    }
                }
                match next {
                    'e' => self.append("\\x1b")?,
                    '/' | '<' | '>' => self.append(&next.to_string())?,
                    'b' if class => {
                        return Err(error(
                            self.span,
                            "SyntaxError",
                            "Java does not permit a backspace escape inside a regex class.",
                        ))
                    }
                    'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'b' | 'B' => {
                        self.ascii_subject = true;
                        self.append(&format!("\\{next}"))?;
                    }
                    '0'..='9'
                    | 'p'
                    | 'P'
                    | 'Q'
                    | 'E'
                    | 'k'
                    | 'G'
                    | 'R'
                    | 'h'
                    | 'H'
                    | 'v'
                    | 'V'
                    | 'X'
                    | 'N'
                    | 'Z' => {
                        return Err(unsupported(
                            self.span,
                            "This Java regex escape is not supported.",
                        ))
                    }
                    'a' | 'f' | 'n' | 'r' | 't' | 'A' | 'z' | 'x' | 'u' => {
                        self.append(&format!("\\{next}"))?
                    }
                    _ if next.is_ascii_alphabetic() => {
                        return Err(unsupported(
                            self.span,
                            "This regex escape is not supported.",
                        ))
                    }
                    _ => self.append(&format!("\\{next}"))?,
                }
                i += 2;
                utf16 += 1 + next.len_utf16();
                continue;
            }
            if class {
                if c == ']' && first {
                    return Err(unsupported(
                        self.span,
                        "A literal closing bracket at the start of a regex class is not supported.",
                    ));
                }
                if c != '^' {
                    first = false;
                }
                if c == '['
                    || (c == '|' && chars.get(i + 1) == Some(&'|'))
                    || (c == '&' && chars.get(i + 1) == Some(&'&'))
                    || (matches!(c, '-' | '~') && chars.get(i + 1) == Some(&c))
                {
                    return Err(unsupported(
                        self.span,
                        "Java class operations and nested classes are not supported.",
                    ));
                }
                if c == ']' {
                    class = false;
                }
            } else {
                match c {
                    '[' => {
                        class = true;
                        first = true;
                    }
                    '(' => {
                        if chars.get(i + 1) == Some(&'?') {
                            if chars.get(i + 2) != Some(&':') {
                                return Err(unsupported(
                                    self.span,
                                    "Regex lookaround and inline flags are not supported.",
                                ));
                            }
                        } else {
                            self.names.push(format!("_{utf16}"));
                        }
                    }
                    '.' => {
                        let dot = if self.flags.dotall {
                            "."
                        } else if self.flags.unix {
                            "[^\\n]"
                        } else {
                            "[^\\n\\r\\x{85}\\x{2028}\\x{2029}]"
                        };
                        self.append(dot)?;
                        i += 1;
                        utf16 += 1;
                        continue;
                    }
                    '+' if i > 0 && matches!(chars[i - 1], '*' | '+' | '?' | '}') => {
                        return Err(unsupported(
                            self.span,
                            "Possessive regex repetition is not supported.",
                        ))
                    }
                    _ => {}
                }
            }
            self.append(&c.to_string())?;
            i += 1;
            utf16 += c.len_utf16();
        }
        self.in_class = class;
        self.class_first = first;
        Ok(())
    }
}
impl Program {
    pub fn compile(
        raw: &str,
        lookup: &dyn Fn(&str) -> Option<TypedValue>,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<Self, MatchError> {
        poll(interrupt, span)?;
        if raw.len() > SOURCE_LIMIT {
            return Err(error(
                span,
                "ResourceLimit",
                "The regex source exceeds 4096 bytes.",
            ));
        }
        let end = raw
            .rfind('/')
            .filter(|i| *i > 0)
            .ok_or_else(|| error(span, "SyntaxError", "The regex literal is not closed."))?;
        let flags = Flags {
            insensitive: raw[end + 1..].contains('i'),
            multiline: raw[end + 1..].contains('m'),
            dotall: raw[end + 1..].contains('s'),
            unix: raw[end + 1..].contains('d'),
        };
        if flags.insensitive && !raw.is_ascii() {
            return Err(unsupported(
                span,
                "Unicode regex case matching is not supported.",
            ));
        }
        let mut expansion = Expansion {
            text: String::new(),
            names: vec![],
            ascii_subject: flags.insensitive,
            flags: flags.clone(),
            lookup,
            span,
            in_class: false,
            class_first: false,
        };
        expansion.expand(&raw[1..end], true)?;
        if flags.insensitive && !expansion.text.is_ascii() {
            return Err(unsupported(
                span,
                "Unicode regex case matching is not supported.",
            ));
        }
        if expansion.names.len() > 32 {
            return Err(error(
                span,
                "ResourceLimit",
                "A regex permits at most 32 capture groups.",
            ));
        }
        let mut seen = BTreeSet::new();
        if expansion.names.iter().any(|name| !seen.insert(name)) {
            return Err(unsupported(
                span,
                "Colliding generated regex capture names are not supported.",
            ));
        }
        let hir = regex_syntax::ParserBuilder::new()
            .case_insensitive(flags.insensitive)
            .multi_line(true)
            .dot_matches_new_line(true)
            .nest_limit(64)
            .build()
            .parse(&expansion.text)
            .map_err(|e| error(span, "SyntaxError", e.to_string()))?;
        let mut pending = vec![&hir];
        while let Some(node) = pending.pop() {
            if let regex_syntax::hir::HirKind::Repetition(repetition) = node.kind() {
                if repetition.sub.properties().minimum_len() == Some(0) {
                    return Err(unsupported(
                        span,
                        "Regex repetition of a nullable expression is not supported.",
                    ));
                }
            }
            pending.extend(node.kind().subs());
        }
        let nfa = NFA::compiler()
            .configure(thompson::Config::new().nfa_size_limit(Some(NFA_LIMIT)))
            .build_from_hir(&hir)
            .map_err(|e| {
                error(
                    span,
                    if e.size_limit().is_some() {
                        "ResourceLimit"
                    } else {
                        "SyntaxError"
                    },
                    e.to_string(),
                )
            })?;
        poll(interrupt, span)?;
        Ok(Self {
            nfa,
            names: expansion.names,
            flags,
            ascii_subject: expansion.ascii_subject,
        })
    }
    pub fn cursor(self: &Arc<Self>, subject: String, span: Span) -> Result<Cursor, MatchError> {
        if self.ascii_subject && !subject.is_ascii() {
            return Err(unsupported(
                span,
                "Unicode regex character classes and case matching are not supported.",
            ));
        }
        if self.nfa.has_empty() && subject.chars().any(|c| c.len_utf16() == 2) {
            return Err(unsupported(
                span,
                "Empty regex searches over supplementary characters are not supported.",
            ));
        }
        Ok(Cursor {
            program: self.clone(),
            subject,
            next: Some(0),
            previous: vec![String::new(); self.names.len()],
            work: 0,
        })
    }
    fn assertion(&self, look: Look, subject: &str, at: usize) -> bool {
        let bytes = subject.as_bytes();
        let line = |c: char| {
            if self.flags.unix {
                c == '\n'
            } else {
                matches!(c, '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
            }
        };
        match look {
            Look::StartLF => {
                at == 0
                    || (self.flags.multiline
                        && at < bytes.len()
                        && subject.is_char_boundary(at)
                        && subject[..at].chars().next_back().is_some_and(|c| {
                            line(c) && !(c == '\r' && bytes.get(at) == Some(&b'\n'))
                        }))
            }
            Look::EndLF => {
                if at == bytes.len() {
                    return true;
                }
                if !subject.is_char_boundary(at) {
                    return false;
                }
                if !self.flags.unix
                    && bytes.get(at) == Some(&b'\n')
                    && at > 0
                    && bytes[at - 1] == b'\r'
                {
                    return false;
                }
                let tail = &subject[at..];
                let first = tail.chars().next().unwrap();
                line(first)
                    && (self.flags.multiline
                        || tail.len() == first.len_utf8()
                        || (!self.flags.unix && tail == "\r\n"))
            }
            _ => self.nfa.look_matcher().matches(look, bytes, at),
        }
    }
}

/// Parse the single-codepoint character class used by String.squeeze.
pub(super) fn character_class(
    source: &str,
    interrupt: &dyn Fn() -> bool,
    span: Span,
) -> Result<Vec<(char, char)>, MatchError> {
    use regex_syntax::{
        ast::ErrorKind,
        hir::{Class, HirKind},
        Error,
    };
    poll(interrupt, span)?;
    if source.is_empty() {
        return Ok(Vec::new());
    }
    if source.len() > SOURCE_LIMIT - 2 {
        return Err(error(
            span,
            "ResourceLimit",
            "The regex character class exceeds 4096 bytes.",
        ));
    }
    let pattern = format!("[{source}]");
    let mut expansion = Expansion {
        text: String::new(),
        names: Vec::new(),
        flags: Flags::default(),
        ascii_subject: false,
        in_class: false,
        class_first: false,
        lookup: &|_| None,
        span,
    };
    expansion.static_part(&pattern)?;
    // Prelude.squeeze enables Java's Unicode character classes.
    let hir = regex_syntax::ParserBuilder::new()
        .nest_limit(64)
        .build()
        .parse(&expansion.text)
        .map_err(|failure| {
            if let Error::Parse(parse) = &failure {
                if matches!(parse.kind(), ErrorKind::ClassRangeInvalid)
                    && expansion.text == pattern
                    && pattern.is_ascii()
                {
                    let index = parse.span().end.offset - 1;
                    return error(
                        span,
                        "PatternSyntaxException",
                        format!(
                            "Illegal character range near index {index}\n{pattern}\n{}^",
                            " ".repeat(index)
                        ),
                    );
                }
            }
            unsupported(span, &failure.to_string())
        })?;
    poll(interrupt, span)?;
    match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => Ok(class
            .iter()
            .map(|range| (range.start(), range.end()))
            .collect()),
        HirKind::Literal(literal) => {
            let mut chars = std::str::from_utf8(&literal.0)
                .expect("A Unicode regex literal is UTF-8.")
                .chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                return Ok(vec![(c, c)]);
            }
            Err(unsupported(
                span,
                "Expected a regex class that matches a single code point.",
            ))
        }
        _ => Err(unsupported(
            span,
            "Expected a regex class that matches a single code point.",
        )),
    }
}

pub(super) struct Cursor {
    program: Arc<Program>,
    subject: String,
    next: Option<usize>,
    previous: Vec<String>,
    work: usize,
}
impl Cursor {
    pub fn next(
        &mut self,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<Option<MatchBindings>, MatchError> {
        Ok(self
            .next_with_range(interrupt, span)?
            .map(|(bindings, _)| bindings))
    }

    pub fn next_with_range(
        &mut self,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<Option<(MatchBindings, std::ops::Range<usize>)>, MatchError> {
        let Some(start) = self.next else {
            return Ok(None);
        };
        let Some(slots) = self.search(start, interrupt, span)? else {
            self.next = None;
            return Ok(None);
        };
        let begin = slots[0].unwrap();
        let end = slots[1].unwrap();
        self.next = if end > begin {
            Some(end)
        } else if end < self.subject.len() {
            Some(end + self.subject[end..].chars().next().unwrap().len_utf8())
        } else {
            None
        };
        let mut bindings = BTreeMap::new();
        for (i, name) in self.program.names.iter().enumerate() {
            if let (Some(start), Some(end)) = (slots[(i + 1) * 2], slots[(i + 1) * 2 + 1]) {
                self.previous[i] = self.subject[start..end].to_owned();
            }
            bindings.insert(
                name.clone(),
                TypedValue::plain(Value::String(self.previous[i].clone())),
            );
        }
        Ok(Some((bindings, begin..end)))
    }
    fn search(
        &mut self,
        start: usize,
        interrupt: &dyn Fn() -> bool,
        span: Span,
    ) -> Result<Option<Vec<Option<usize>>>, MatchError> {
        let mut slots = vec![None; self.program.nfa.group_info().slot_len()];
        let mut undo: Vec<(usize, Option<usize>)> = Vec::new();
        let mut stack = vec![(self.program.nfa.start_unanchored(), start, 0)];
        let mut visited = HashSet::new();
        while let Some((state, at, restore)) = stack.pop() {
            self.work += 1;
            if self.work % 64 == 1 {
                poll(interrupt, span)?;
            }
            if self.work > WORK_LIMIT
                || stack.len() > STACK_LIMIT
                || visited.len() > STATE_LIMIT
                || undo.len() > STACK_LIMIT
            {
                return Err(error(
                    span,
                    "ResourceLimit",
                    "The regex search exceeds its state or transition limit.",
                ));
            }
            while undo.len() > restore {
                let (slot, old) = undo.pop().unwrap();
                slots[slot] = old;
            }
            if !visited.insert((state, at)) {
                continue;
            }
            let depth = undo.len();
            let next_at = at + 1;
            match self.program.nfa.state(state) {
                State::ByteRange { trans } => {
                    if self
                        .subject
                        .as_bytes()
                        .get(at)
                        .is_some_and(|b| trans.start <= *b && *b <= trans.end)
                    {
                        stack.push((trans.next, next_at, depth));
                    }
                }
                State::Sparse(trans) => {
                    if let Some(next) = trans.matches(self.subject.as_bytes(), at) {
                        stack.push((next, next_at, depth));
                    }
                }
                State::Dense(trans) => {
                    if let Some(next) = trans.matches(self.subject.as_bytes(), at) {
                        stack.push((next, next_at, depth));
                    }
                }
                State::Look { look, next } => {
                    if self.program.assertion(*look, &self.subject, at) {
                        stack.push((*next, at, depth));
                    }
                }
                State::Union { alternates } => {
                    for next in alternates.iter().rev() {
                        stack.push((*next, at, depth));
                    }
                }
                State::BinaryUnion { alt1, alt2 } => {
                    stack.push((*alt2, at, depth));
                    stack.push((*alt1, at, depth));
                }
                State::Capture { slot, next, .. } => {
                    let index = slot.as_usize();
                    undo.push((index, slots[index]));
                    slots[index] = Some(at);
                    stack.push((*next, at, undo.len()));
                }
                State::Fail => {}
                State::Match { .. } => {
                    if slots[0].is_some_and(|start| self.subject.is_char_boundary(start))
                        && self.subject.is_char_boundary(at)
                    {
                        poll(interrupt, span)?;
                        return Ok(Some(slots));
                    }
                }
            }
        }
        poll(interrupt, span)?;
        Ok(None)
    }
}
