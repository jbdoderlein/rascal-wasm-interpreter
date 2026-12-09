//! A JSON token reader with the lenient rules of Gson's JsonReader (D53).
//! The pinned interpreter reads JSON leniently, also when `lenient=false`:
//! comments, unquoted names and values, single quotes, `=` and `=>` after names,
//! `;` between values, and a missing array element (read as `null`).
//! Positions count characters. Lines start at 1 and columns at 0.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Token {
    BeginArray,
    EndArray,
    BeginObject,
    EndObject,
    Name,
    String,
    Number,
    Boolean,
    Null,
    EndDocument,
}

impl Token {
    /// The Gson JsonToken name, used in error messages.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::BeginArray => "BEGIN_ARRAY",
            Self::EndArray => "END_ARRAY",
            Self::BeginObject => "BEGIN_OBJECT",
            Self::EndObject => "END_OBJECT",
            Self::Name => "NAME",
            Self::String => "STRING",
            Self::Number => "NUMBER",
            Self::Boolean => "BOOLEAN",
            Self::Null => "NULL",
            Self::EndDocument => "END_DOCUMENT",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    EmptyArray,
    NonEmptyArray,
    EmptyObject,
    DanglingName,
    NonEmptyObject,
    EmptyDocument,
    NonEmptyDocument,
}

/// How the text of a peeked name or string value is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    Double,
    Single,
    Unquoted,
}

#[derive(Clone, Copy)]
struct Peeked {
    token: Token,
    quote: Quote,
    /// For a keyword or number: its text ends here.
    end: usize,
    value: bool,
}

/// A position: character offset, line (from 1), and column (from 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Position {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

pub(crate) struct Cursor {
    text: Vec<char>,
    pos: usize,
    line: usize,
    line_start: usize,
    stack: Vec<Scope>,
    /// The JSON path: an object member name or an array index for each scope.
    names: Vec<Option<String>>,
    indices: Vec<usize>,
    peeked: Option<Peeked>,
    /// The position of the last peeked token.
    token_start: Position,
}

pub(crate) type Result<T> = std::result::Result<T, String>;

fn literal(c: char) -> bool {
    !matches!(
        c,
        '/' | '\\'
            | ';'
            | '#'
            | '='
            | '{'
            | '}'
            | '['
            | ']'
            | ':'
            | ','
            | ' '
            | '\t'
            | '\u{c}'
            | '\r'
            | '\n'
    )
}

impl Cursor {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            pos: 0,
            line: 0,
            line_start: 0,
            stack: vec![Scope::EmptyDocument],
            names: vec![None],
            indices: vec![0],
            peeked: None,
            token_start: Position {
                offset: 0,
                line: 1,
                column: 0,
            },
        }
    }

    /// The current position, as JsonValueReader computes it from the Gson fields.
    pub(crate) fn position(&self) -> Position {
        Position {
            offset: self.pos,
            line: self.line + 1,
            column: self.pos - self.line_start,
        }
    }

    /// The position of the last peeked token.
    pub(crate) fn token_start(&self) -> Position {
        self.token_start
    }

    /// Gson JsonReader.getPath.
    pub(crate) fn path(&self) -> String {
        let mut path = String::from("$");
        for (i, scope) in self.stack.iter().enumerate() {
            match scope {
                Scope::EmptyArray | Scope::NonEmptyArray => {
                    path.push_str(&format!("[{}]", self.indices[i]))
                }
                Scope::EmptyObject | Scope::DanglingName | Scope::NonEmptyObject => {
                    path.push('.');
                    if let Some(name) = &self.names[i] {
                        path.push_str(name);
                    }
                }
                Scope::EmptyDocument | Scope::NonEmptyDocument => (),
            }
        }
        path
    }

    /// JsonReader.unexpectedTokenError.
    fn unexpected<T>(&self, expected: &str, token: Token) -> Result<T> {
        self.error(&format!("Expected {expected} but was {}", token.name()))
            .map_err(|m| format!("{m}\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#unexpected-json-structure"))
    }

    fn error<T>(&self, message: &str) -> Result<T> {
        let Position { line, column, .. } = self.position();
        Err(format!(
            "{message} at line {line} column {} path {}",
            column + 1,
            self.path()
        ))
    }

    fn top(&mut self) -> &mut Scope {
        self.stack.last_mut().expect("the document scope stays")
    }

    /// The next character that is not whitespace or a comment. It is consumed.
    fn next_non_whitespace(&mut self) -> Result<Option<char>> {
        while let Some(&c) = self.text.get(self.pos) {
            self.pos += 1;
            match c {
                '\n' => {
                    self.line += 1;
                    self.line_start = self.pos;
                }
                ' ' | '\r' | '\t' => (),
                '/' if self.text.get(self.pos) == Some(&'*') => {
                    self.pos += 1;
                    loop {
                        match self.text.get(self.pos) {
                            None => return self.error("Unterminated comment"),
                            Some('*') if self.text.get(self.pos + 1) == Some(&'/') => {
                                self.pos += 2;
                                break;
                            }
                            Some('\n') => {
                                self.pos += 1;
                                self.line += 1;
                                self.line_start = self.pos;
                            }
                            Some(_) => self.pos += 1,
                        }
                    }
                }
                '/' if self.text.get(self.pos) == Some(&'/') => self.skip_to_end_of_line(),
                '#' => self.skip_to_end_of_line(),
                c => return Ok(Some(c)),
            }
        }
        Ok(None)
    }

    fn skip_to_end_of_line(&mut self) {
        while let Some(&c) = self.text.get(self.pos) {
            self.pos += 1;
            if c == '\n' {
                self.line += 1;
                self.line_start = self.pos;
                return;
            }
            if c == '\r' {
                return;
            }
        }
    }

    pub(crate) fn peek(&mut self) -> Result<Token> {
        if let Some(peeked) = self.peeked {
            return Ok(peeked.token);
        }
        let peeked = self.do_peek()?;
        self.peeked = Some(peeked);
        Ok(peeked.token)
    }

    fn mark(&mut self) {
        // The token character was consumed; it starts one character back.
        let offset = self.pos.saturating_sub(1);
        self.token_start = Position {
            offset,
            line: self.line + 1,
            column: offset.saturating_sub(self.line_start),
        };
    }

    fn simple(&self, token: Token) -> Peeked {
        Peeked {
            token,
            quote: Quote::Unquoted,
            end: self.pos,
            value: false,
        }
    }

    fn do_peek(&mut self) -> Result<Peeked> {
        let scope = *self.top();
        match scope {
            Scope::EmptyArray => *self.top() = Scope::NonEmptyArray,
            Scope::NonEmptyArray => match self.next_non_whitespace()? {
                Some(']') => {
                    self.mark();
                    return Ok(self.simple(Token::EndArray));
                }
                Some(';' | ',') => (),
                _ => return self.error("Unterminated array"),
            },
            Scope::EmptyObject | Scope::NonEmptyObject => {
                *self.top() = Scope::DanglingName;
                if scope == Scope::NonEmptyObject {
                    match self.next_non_whitespace()? {
                        Some('}') => {
                            self.mark();
                            return Ok(self.simple(Token::EndObject));
                        }
                        Some(';' | ',') => (),
                        _ => return self.error("Unterminated object"),
                    }
                }
                let c = self.next_non_whitespace()?;
                self.mark();
                return match c {
                    Some('"') => Ok(Peeked {
                        token: Token::Name,
                        quote: Quote::Double,
                        end: self.pos,
                        value: false,
                    }),
                    Some('\'') => Ok(Peeked {
                        token: Token::Name,
                        quote: Quote::Single,
                        end: self.pos,
                        value: false,
                    }),
                    Some('}') if scope != Scope::NonEmptyObject => {
                        Ok(self.simple(Token::EndObject))
                    }
                    Some('}') => self.error("Expected name"),
                    Some(c) if literal(c) => {
                        self.pos -= 1;
                        Ok(Peeked {
                            token: Token::Name,
                            quote: Quote::Unquoted,
                            end: self.pos,
                            value: false,
                        })
                    }
                    _ => self.error("Expected name"),
                };
            }
            Scope::DanglingName => {
                *self.top() = Scope::NonEmptyObject;
                match self.next_non_whitespace()? {
                    Some(':') => (),
                    Some('=') => {
                        if self.text.get(self.pos) == Some(&'>') {
                            self.pos += 1;
                        }
                    }
                    _ => return self.error("Expected ':'"),
                }
            }
            Scope::EmptyDocument => *self.top() = Scope::NonEmptyDocument,
            Scope::NonEmptyDocument => match self.next_non_whitespace()? {
                None => {
                    self.mark();
                    return Ok(self.simple(Token::EndDocument));
                }
                Some(_) => self.pos -= 1,
            },
        }
        let c = self.next_non_whitespace()?;
        self.mark();
        let in_array = matches!(*self.top(), Scope::EmptyArray | Scope::NonEmptyArray);
        match c {
            Some(']') if scope == Scope::EmptyArray => Ok(self.simple(Token::EndArray)),
            // A missing array element is `null` in lenient mode.
            Some(']' | ';' | ',') if in_array => {
                self.pos -= 1;
                Ok(Peeked {
                    token: Token::Null,
                    quote: Quote::Unquoted,
                    end: self.pos,
                    value: false,
                })
            }
            Some('"') => Ok(Peeked {
                token: Token::String,
                quote: Quote::Double,
                end: self.pos,
                value: false,
            }),
            Some('\'') => Ok(Peeked {
                token: Token::String,
                quote: Quote::Single,
                end: self.pos,
                value: false,
            }),
            Some('[') => Ok(self.simple(Token::BeginArray)),
            Some('{') => Ok(self.simple(Token::BeginObject)),
            None => self.error("End of input"),
            Some(_) => {
                self.pos -= 1;
                if let Some(peeked) = self.peek_keyword() {
                    // Gson consumes a keyword when it peeks it.
                    self.pos = peeked.end;
                    return Ok(peeked);
                }
                if let Some(end) = self.peek_number() {
                    return Ok(Peeked {
                        token: Token::Number,
                        quote: Quote::Unquoted,
                        end,
                        value: false,
                    });
                }
                if !literal(self.text[self.pos]) {
                    return self.error("Expected value");
                }
                Ok(Peeked {
                    token: Token::String,
                    quote: Quote::Unquoted,
                    end: self.pos,
                    value: false,
                })
            }
        }
    }

    /// `true`, `false`, or `null`, in any letter case, not followed by a literal character.
    fn peek_keyword(&self) -> Option<Peeked> {
        for (word, token, value) in [
            ("true", Token::Boolean, true),
            ("false", Token::Boolean, false),
            ("null", Token::Null, false),
        ] {
            let end = self.pos + word.len();
            let matches = word.chars().enumerate().all(|(i, w)| {
                self.text
                    .get(self.pos + i)
                    .is_some_and(|c| c.eq_ignore_ascii_case(&w))
            });
            if matches && self.text.get(end).is_none_or(|&c| !literal(c)) {
                return Some(Peeked {
                    token,
                    quote: Quote::Unquoted,
                    end,
                    value,
                });
            }
        }
        None
    }

    /// JsonReader.peekNumber: the JSON number grammar, without a leading zero before
    /// a digit, and not followed by a literal character.
    fn peek_number(&self) -> Option<usize> {
        let mut i = self.pos;
        let at = |i: usize| self.text.get(i).copied();
        if at(i) == Some('-') {
            i += 1;
        }
        match at(i) {
            Some('0') => {
                i += 1;
                if at(i).is_some_and(|c| c.is_ascii_digit()) {
                    return None;
                }
            }
            Some('1'..='9') => {
                while at(i).is_some_and(|c| c.is_ascii_digit()) {
                    i += 1;
                }
            }
            _ => return None,
        }
        if at(i) == Some('.') {
            i += 1;
            if !at(i).is_some_and(|c| c.is_ascii_digit()) {
                return None;
            }
            while at(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
        }
        if matches!(at(i), Some('e' | 'E')) {
            i += 1;
            if matches!(at(i), Some('+' | '-')) {
                i += 1;
            }
            if !at(i).is_some_and(|c| c.is_ascii_digit()) {
                return None;
            }
            while at(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
        }
        if at(i).is_some_and(literal) {
            return None;
        }
        Some(i)
    }

    fn expect(&mut self, token: Token) -> Result<Peeked> {
        self.peek()?;
        let peeked = self.peeked.take().expect("peek sets the token");
        if peeked.token != token {
            self.peeked = Some(peeked);
            return self.unexpected(token.name(), peeked.token);
        }
        Ok(peeked)
    }

    /// A value was consumed: advance the index of the enclosing array.
    fn consumed(&mut self) {
        if let Some(index) = self.indices.last_mut() {
            *index += 1;
        }
    }

    pub(crate) fn begin_array(&mut self) -> Result<()> {
        self.expect(Token::BeginArray)?;
        self.stack.push(Scope::EmptyArray);
        self.names.push(None);
        self.indices.push(0);
        Ok(())
    }

    pub(crate) fn end_array(&mut self) -> Result<()> {
        self.expect(Token::EndArray)?;
        self.pop();
        Ok(())
    }

    pub(crate) fn begin_object(&mut self) -> Result<()> {
        self.expect(Token::BeginObject)?;
        self.stack.push(Scope::EmptyObject);
        self.names.push(None);
        self.indices.push(0);
        Ok(())
    }

    pub(crate) fn end_object(&mut self) -> Result<()> {
        self.expect(Token::EndObject)?;
        self.pop();
        Ok(())
    }

    fn pop(&mut self) {
        self.stack.pop();
        self.names.pop();
        self.indices.pop();
        self.consumed();
    }

    pub(crate) fn has_next(&mut self) -> Result<bool> {
        Ok(!matches!(
            self.peek()?,
            Token::EndArray | Token::EndObject | Token::EndDocument
        ))
    }

    pub(crate) fn next_name(&mut self) -> Result<String> {
        let peeked = self.expect(Token::Name)?;
        let name = self.read_text(peeked)?;
        if let Some(slot) = self.names.last_mut() {
            *slot = Some(name.clone());
        }
        Ok(name)
    }

    /// JsonReader.nextString: a string or number token as text.
    pub(crate) fn next_string(&mut self) -> Result<String> {
        let token = self.peek()?;
        if !matches!(token, Token::String | Token::Number) {
            return self.unexpected("a string", token);
        }
        let peeked = self.peeked.take().expect("peek sets the token");
        let text = self.read_text(peeked)?;
        self.consumed();
        Ok(text)
    }

    pub(crate) fn next_boolean(&mut self) -> Result<bool> {
        let peeked = self.expect(Token::Boolean)?;
        self.pos = peeked.end;
        self.consumed();
        Ok(peeked.value)
    }

    pub(crate) fn next_null(&mut self) -> Result<()> {
        let peeked = self.expect(Token::Null)?;
        self.pos = peeked.end;
        self.consumed();
        Ok(())
    }

    /// JsonReader.nextLong: a number or a string with an integer value.
    pub(crate) fn next_long(&mut self) -> Result<i64> {
        let token = self.peek()?;
        if !matches!(token, Token::String | Token::Number) {
            return self.unexpected("a long", token);
        }
        let text = self.next_string()?;
        match text.parse::<i64>() {
            Ok(n) => Ok(n),
            Err(_) => match text.parse::<f64>() {
                Ok(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(f as i64),
                _ => self.error(&format!("Expected a long but was {text}")),
            },
        }
    }

    /// JsonReader.nextInt.
    pub(crate) fn next_int(&mut self) -> Result<i32> {
        let n = self.next_long()?;
        i32::try_from(n).or_else(|_| self.error(&format!("Expected an int but was {n}")))
    }

    fn read_text(&mut self, peeked: Peeked) -> Result<String> {
        if matches!(peeked.token, Token::Number) {
            let text = self.text[self.pos..peeked.end].iter().collect();
            self.pos = peeked.end;
            return Ok(text);
        }
        match peeked.quote {
            Quote::Unquoted => {
                let start = self.pos;
                while self.text.get(self.pos).is_some_and(|&c| literal(c)) {
                    self.pos += 1;
                }
                Ok(self.text[start..self.pos].iter().collect())
            }
            Quote::Double | Quote::Single => {
                let quote = if peeked.quote == Quote::Double {
                    '"'
                } else {
                    '\''
                };
                let mut text = String::new();
                loop {
                    let Some(&c) = self.text.get(self.pos) else {
                        return self.error("Unterminated string");
                    };
                    self.pos += 1;
                    match c {
                        c if c == quote => return Ok(text),
                        '\\' => text.push(self.read_escape()?),
                        '\n' => {
                            self.line += 1;
                            self.line_start = self.pos;
                            text.push(c);
                        }
                        c => text.push(c),
                    }
                }
            }
        }
    }

    fn read_escape(&mut self) -> Result<char> {
        let Some(&c) = self.text.get(self.pos) else {
            return self.error("Unterminated escape sequence");
        };
        self.pos += 1;
        Ok(match c {
            'u' => {
                let unit = |cursor: &mut Self| -> Result<u16> {
                    let digits: String = cursor
                        .text
                        .get(cursor.pos..cursor.pos + 4)
                        .map(|d| d.iter().collect())
                        .unwrap_or_default();
                    let value = u16::from_str_radix(&digits, 16)
                        .or_else(|_| cursor.error("Malformed Unicode escape"))?;
                    cursor.pos += 4;
                    Ok(value)
                };
                let first = unit(self)?;
                // A surrogate pair is two escapes; a lone surrogate becomes U+FFFD.
                if (0xd800..0xdc00).contains(&first)
                    && self.text.get(self.pos) == Some(&'\\')
                    && self.text.get(self.pos + 1) == Some(&'u')
                {
                    let save = self.pos;
                    self.pos += 2;
                    let second = unit(self)?;
                    if (0xdc00..0xe000).contains(&second) {
                        return Ok(char::decode_utf16([first, second])
                            .next()
                            .and_then(|r| r.ok())
                            .unwrap_or(char::REPLACEMENT_CHARACTER));
                    }
                    self.pos = save;
                }
                char::from_u32(u32::from(first)).unwrap_or(char::REPLACEMENT_CHARACTER)
            }
            't' => '\t',
            'b' => '\u{8}',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            '\n' => {
                self.line += 1;
                self.line_start = self.pos;
                '\n'
            }
            '\'' | '"' | '\\' | '/' => c,
            _ => return self.error("Invalid escape sequence"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenient_tokens_follow_gson() {
        let mut cursor = Cursor::new("/* c */ {x: 01, 'y' => [1,], z = tru} 3");
        cursor.begin_object().unwrap();
        assert_eq!(cursor.next_name().unwrap(), "x");
        assert_eq!(cursor.peek().unwrap(), Token::String);
        assert_eq!(cursor.next_string().unwrap(), "01");
        assert_eq!(cursor.next_name().unwrap(), "y");
        cursor.begin_array().unwrap();
        assert_eq!(cursor.next_string().unwrap(), "1");
        assert_eq!(cursor.peek().unwrap(), Token::Null);
        cursor.next_null().unwrap();
        cursor.end_array().unwrap();
        assert_eq!(cursor.next_name().unwrap(), "z");
        assert_eq!(cursor.next_string().unwrap(), "tru");
        assert!(!cursor.has_next().unwrap());
        cursor.end_object().unwrap();
    }

    #[test]
    fn object_positions_match_the_jvm_origins() {
        let mut cursor = Cursor::new("\n [ {\"n\" : 1},\n  {\"n\":2}]");
        cursor.begin_array().unwrap();
        assert_eq!(cursor.peek().unwrap(), Token::BeginObject);
        assert_eq!(
            cursor.token_start(),
            Position {
                offset: 4,
                line: 2,
                column: 3
            }
        );
        cursor.begin_object().unwrap();
        cursor.next_name().unwrap();
        cursor.next_string().unwrap();
        assert!(!cursor.has_next().unwrap());
        assert_eq!(
            cursor.token_start(),
            Position {
                offset: 12,
                line: 2,
                column: 11
            }
        );
    }
}
