use std::sync::OnceLock;

/// Offsets count Unicode scalar values, not UTF-8 bytes or UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Location {
    pub source: String,
    pub offset: usize,
    pub length: usize,
    pub begin: Position,
    pub end: Position,
}

/// Own the input and the conversions required by parser positions.
#[derive(Debug)]
pub struct Source {
    name: String,
    text: String,
    length: usize,
    // The parser needs the characters. A module that is not parsed does not.
    characters: OnceLock<Vec<char>>,
    // The byte offset of each character. ASCII text needs no table.
    bytes: Option<Vec<usize>>,
    line_starts: Vec<usize>,
}

impl Source {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let bytes = (!text.is_ascii()).then(|| {
            let offsets = text.char_indices().map(|(byte, _)| byte);
            offsets.chain([text.len()]).collect::<Vec<_>>()
        });
        let length = bytes.as_ref().map_or(text.len(), |bytes| bytes.len() - 1);
        let mut line_starts = vec![0];
        let mut carriage_return = false;
        // Follow PositionStore.index in the pinned Rascal parser.
        for (offset, character) in text.chars().enumerate() {
            if character == '\r' {
                carriage_return = true;
            } else if character == '\n' {
                line_starts.push(offset + 1);
                carriage_return = false;
            } else if carriage_return {
                line_starts.push(offset);
                carriage_return = false;
            }
        }
        Self {
            name: name.into(),
            text,
            length,
            characters: OnceLock::new(),
            bytes,
            line_starts,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn characters(&self) -> &[char] {
        self.characters
            .get_or_init(|| self.text.chars().collect())
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn byte_offset(&self, offset: usize) -> Option<usize> {
        match &self.bytes {
            Some(bytes) => bytes.get(offset).copied(),
            None => (offset <= self.length).then_some(offset),
        }
    }

    pub fn position(&self, offset: usize) -> Option<Position> {
        if offset > self.len() {
            return None;
        }
        let line = self.line_starts.partition_point(|start| *start <= offset) - 1;
        Some(Position {
            line: line + 1,
            column: offset - self.line_starts[line],
        })
    }

    pub fn slice(&self, span: Span) -> Option<&str> {
        if span.start > span.end {
            return None;
        }
        self.text
            .get(self.byte_offset(span.start)?..self.byte_offset(span.end)?)
    }

    /// Find out cheaply if a span ends with a visible ASCII character.
    pub(crate) fn ends_with_text(&self, span: Span) -> bool {
        span.start < span.end
            && self.byte_offset(span.end).is_some_and(|end| {
                self.text
                    .as_bytes()
                    .get(end - 1)
                    .is_some_and(u8::is_ascii_graphic)
            })
    }

    pub fn location(&self, span: Span) -> Option<Location> {
        if span.start > span.end {
            return None;
        }
        Some(Location {
            source: self.name.clone(),
            offset: span.start,
            length: span.end - span.start,
            begin: self.position(span.start)?,
            end: self.position(span.end)?,
        })
    }
}
