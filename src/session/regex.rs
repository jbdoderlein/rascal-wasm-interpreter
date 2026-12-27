//! Selected Java-compatible regex patterns with interruptible NFA execution.
use super::patterns::{MatchBindings, MatchError};
use super::*;
use regex_automata::{
    nfa::thompson::{self, State, NFA},
    util::look::Look,
    PatternID,
};
use regex_syntax::hir::{Hir, HirKind};
use std::cell::RefCell;
use std::collections::HashSet;

mod extended;
use extended::{Extension, ExtensionKind, Search};

pub(super) fn supplementary_visit_pattern(raw: &str) -> bool {
    let Some(body) = raw.strip_prefix('/').and_then(|raw| raw.strip_suffix('/')) else {
        return false;
    };
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.next() != Some('/') => return false,
            '.' | '(' | ')' | '<' | '>' | '|' | '?' => return false,
            _ => {}
        }
    }
    !body.contains("[^") && (body.is_ascii() || !body.contains('-'))
}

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

/// The memory of the programs in a cache.
const CACHE_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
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
    capture_slots: Vec<(usize, usize)>,
    extensions: BTreeMap<usize, Extension>,
}

/// The input of the regex compiler after the expansion of names. Equal inputs have equal programs.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: String,
    names: Vec<String>,
    flags: Flags,
    ascii_subject: bool,
    extensions: Vec<ExtensionKind>,
}
/// The compiled programs of a session. A full cache starts again.
#[derive(Default)]
pub(super) struct Cache {
    programs: crate::hash::FastMap<Key, Arc<Program>>,
    memory: usize,
}
impl Cache {
    fn insert(&mut self, key: Key, program: Arc<Program>) {
        let extensions = program.extensions.values().map(Extension::memory_usage);
        let memory = key.text.len() + program.nfa.memory_usage() + extensions.sum::<usize>();
        if self.memory + memory > CACHE_LIMIT {
            *self = Self::default();
        }
        self.memory += memory;
        self.programs.insert(key, program);
    }
}

struct Expansion<'a> {
    text: String,
    names: Vec<String>,
    flags: Flags,
    ascii_subject: bool,
    in_class: bool,
    class_first: bool,
    extensions: Vec<ExtensionKind>,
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
    fn interpolate(&mut self, name: &str, allow_backreference: bool) -> Result<(), MatchError> {
        if let Some(index) = self
            .names
            .iter()
            .position(|n| allow_backreference && n == name)
        {
            if self.in_class {
                return Err(unsupported(
                    self.span,
                    "Backreferences inside a class are not supported.",
                ));
            }
            self.extension(ExtensionKind::Backref(index + 1), true)?;
            return Ok(());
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
        self.static_part(&escaped, false)
    }
    fn extension(&mut self, kind: ExtensionKind, empty: bool) -> Result<(), MatchError> {
        let index = self.extensions.len();
        if index >= 32 {
            return Err(error(
                self.span,
                "ResourceLimit",
                "A regex permits at most 32 extended operators.",
            ));
        }
        self.extensions.push(kind);
        self.append(&format!(
            "(?P<rascal_extension_{index}>{}",
            if empty { ")" } else { "" }
        ))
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
            if chars[i] != '<' || i >= 2 && chars[i - 2..i] == ['(', '?'] {
                i += 1;
                continue;
            }
            self.static_part(&chars[start..i].iter().collect::<String>(), true)?;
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
                    self.interpolate(&name, declarations)?;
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
                        if chars[end] == '<' && !(end >= 2 && chars[end - 2..end] == ['(', '?']) {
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
        self.static_part(&chars[start..].iter().collect::<String>(), declarations)
    }
    fn static_part(&mut self, source: &str, bind_groups: bool) -> Result<(), MatchError> {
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
                    '1'..='9' if !class && !chars.get(i + 2).is_some_and(char::is_ascii_digit) => {
                        self.extension(
                            ExtensionKind::Backref(next.to_digit(10).unwrap() as usize),
                            true,
                        )?;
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
                            let extension = match chars.get(i + 2..) {
                                Some(['=', ..]) => Some((ExtensionKind::Ahead(true), 3)),
                                Some(['!', ..]) => Some((ExtensionKind::Ahead(false), 3)),
                                Some(['<', '=', ..]) => Some((ExtensionKind::Behind(true), 4)),
                                Some(['<', '!', ..]) => Some((ExtensionKind::Behind(false), 4)),
                                Some(['\\', '<', '=', ..]) => {
                                    Some((ExtensionKind::Behind(true), 5))
                                }
                                Some(['\\', '<', '!', ..]) => {
                                    Some((ExtensionKind::Behind(false), 5))
                                }
                                Some([':', ..]) => None,
                                _ => {
                                    return Err(unsupported(
                                        self.span,
                                        "This regex group or inline flag is not supported.",
                                    ))
                                }
                            };
                            if let Some((kind, width)) = extension {
                                self.extension(kind, false)?;
                                i += width;
                                utf16 += width;
                                continue;
                            }
                        } else if bind_groups {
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
        cache: &RefCell<Cache>,
    ) -> Result<Arc<Self>, MatchError> {
        if const { !crate::standard_library::linked("runtime", &["regex"]) } {
            return Err(error(
                span,
                "NotLinked",
                "This executable does not contain runtime::regex.",
            ));
        }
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
        let mut flags = Flags {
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
        let mut body = &raw[1..end];
        while let Some(suffix) = body.strip_prefix("(?s)") {
            flags.dotall = true;
            body = suffix;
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
            extensions: Vec::new(),
        };
        expansion.expand(body, true)?;
        let key = Key {
            text: expansion.text,
            names: expansion.names,
            flags,
            ascii_subject: expansion.ascii_subject,
            extensions: expansion.extensions,
        };
        if let Some(program) = cache.borrow().programs.get(&key) {
            poll(interrupt, span)?;
            return Ok(program.clone());
        }
        let program = Arc::new(Self::new(&key, span)?);
        poll(interrupt, span)?;
        cache.borrow_mut().insert(key, program.clone());
        Ok(program)
    }
    fn new(key: &Key, span: Span) -> Result<Self, MatchError> {
        let Key {
            text, names, flags, ..
        } = key;
        if flags.insensitive && !text.is_ascii() {
            return Err(unsupported(
                span,
                "Unicode regex case matching is not supported.",
            ));
        }
        if names.len() > 32 {
            return Err(error(
                span,
                "ResourceLimit",
                "A regex permits at most 32 capture groups.",
            ));
        }
        let mut seen = BTreeSet::new();
        if names.iter().any(|name| !seen.insert(name)) {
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
            .parse(text)
            .map_err(|e| error(span, "SyntaxError", e.to_string()))?;
        let mut extensions = BTreeMap::new();
        let hir = if key.extensions.is_empty() {
            hir
        } else {
            extended::extract(hir, &key.extensions, &mut extensions, span)?
        };
        let nfa = compile_nfa(&hir, span)?;
        if !extensions.is_empty()
            && nfa.memory_usage()
                + extensions
                    .values()
                    .map(Extension::memory_usage)
                    .sum::<usize>()
                > NFA_LIMIT
        {
            return Err(error(
                span,
                "ResourceLimit",
                "The extended regex exceeds 256 KiB.",
            ));
        }
        let capture_slots: Vec<_> = (1..nfa.group_info().group_len(PatternID::ZERO))
            .filter(|index| !extensions.contains_key(index))
            .filter_map(|index| nfa.group_info().slots(PatternID::ZERO, index))
            .collect();
        if names.len() > capture_slots.len() || capture_slots.len() > 32 {
            return Err(unsupported(
                span,
                "The regex captures cannot be represented.",
            ));
        }
        Ok(Self {
            nfa,
            names: names.clone(),
            flags: flags.clone(),
            ascii_subject: key.ascii_subject,
            capture_slots,
            extensions,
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
        extensions: Vec::new(),
        lookup: &|_| None,
        span,
    };
    expansion.static_part(&pattern, false)?;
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
        let mut bindings = MatchBindings::default();
        for (i, name) in self.program.names.iter().enumerate() {
            let (start_slot, end_slot) = self.program.capture_slots[i];
            if let (Some(start), Some(end)) = (slots[start_slot], slots[end_slot]) {
                self.previous[i] = self.subject[start..end].to_owned();
            }
            bindings.insert(
                name.clone().into(),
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
        Search {
            program: &self.program,
            subject: &self.subject,
            work: &mut self.work,
            interrupt,
            span,
        }
        .run(&self.program.nfa, start, false, None)
    }
}

fn compile_nfa(hir: &Hir, span: Span) -> Result<NFA, MatchError> {
    let mut pending = vec![hir];
    while let Some(node) = pending.pop() {
        if let HirKind::Repetition(repetition) = node.kind() {
            if repetition.sub.properties().minimum_len() == Some(0) {
                return Err(unsupported(
                    span,
                    "Regex repetition of a nullable expression is not supported.",
                ));
            }
        }
        pending.extend(node.kind().subs());
    }
    NFA::compiler()
        .configure(thompson::Config::new().nfa_size_limit(Some(NFA_LIMIT)))
        .build_from_hir(hir)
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
        })
}

#[cfg(test)]
mod search_tests;
