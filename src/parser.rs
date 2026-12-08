//! The first data-driven increment of the shared generalized top-down parser.
//!
//! Reference: rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java at revision
//! 01991b1c25ea380044ce082eac799ac8ab44cccc.
//! Expansion, continuation edges, result sharing, and late edge propagation follow
//! the reference's handleExpects, moveToNext, handleEdgeList, and nullable propagation roles.
//! This increment uses an explicit agenda instead of generated methods and Java stack objects.
//! Result groups separate forbidden child productions. Continuations share interned child prefixes.

mod recovery;
use recovery::Recovery;
pub(crate) use recovery::{RecoveryGrammar, RecoveryRole};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;
use std::hash::{BuildHasherDefault, Hasher};

// Parser states use internal integer IDs. Their hash needs no byte-string encoding.
#[derive(Default)]
struct StateHasher(usize);
impl Hasher for StateHasher {
    fn finish(&self) -> u64 {
        self.0 as u64
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_usize(*byte as usize);
        }
    }
    fn write_usize(&mut self, value: usize) {
        #[cfg(target_pointer_width = "64")]
        const FACTOR: usize = 0x517cc1b727220a95;
        #[cfg(target_pointer_width = "32")]
        const FACTOR: usize = 0x9e3779b9;
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(FACTOR);
    }
}
type StateMap<K, V> = HashMap<K, V, BuildHasherDefault<StateHasher>>;
type StateSet<T> = HashSet<T, BuildHasherDefault<StateHasher>>;

use crate::{
    Alternative, Condition, ForestNode, Grammar, Location, NodeId, NodeKind, Nonterminal,
    ParseForest, ProductionId, Source, Span, Symbol,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expected {
    Literal(String),
    CharClass(Vec<(char, char)>),
    EndOfInput,
    Condition(Condition),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    Syntax,
    Interrupted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub location: Location,
    pub expected: Vec<Expected>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kind == ParseErrorKind::Interrupted {
            return write!(
                f,
                "Parsing was interrupted in {} at offset {}.",
                self.location.source, self.location.offset
            );
        }
        write!(
            f,
            "Parse error in {} at line {}, column {}. Expected {:?}.",
            self.location.source,
            self.location.begin.line,
            self.location.begin.column,
            self.expected
        )
    }
}

impl std::error::Error for ParseError {}

// A call shares expansion and completed results for one symbol at one input position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct CallKey {
    symbol: Nonterminal,
    start: usize,
    context: usize,
}

// Zero identifies the empty prefix. Other IDs index the per-parse prefix store, plus one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PrefixId(usize);

impl PrefixId {
    const EMPTY: Self = Self(0);
}

// An item is a continuation with an interned sequence of shared result nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Item {
    production: ProductionId,
    start: usize,
    context: usize,
    dot: usize,
    position: usize,
    children: PrefixId,
}

#[derive(Default)]
struct Call {
    waiting: Vec<Item>,
    results: BTreeMap<usize, NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Terminal {
    Literal(String),
    Character(char),
    Skipped(usize),
}

struct Parser<'a> {
    grammar: &'a Grammar,
    interrupt: &'a dyn Fn() -> bool,
    start: Nonterminal,
    source: Source,
    agenda: VecDeque<Item>,
    scheduled: StateSet<Item>,
    calls: StateMap<CallKey, Call>,
    prefixes: Vec<(PrefixId, NodeId)>,
    prefix_ids: StateMap<(PrefixId, NodeId), PrefixId>,
    nodes: Vec<ForestNode>,
    terminals: HashMap<(Terminal, Span), NodeId>,
    failure_offset: usize,
    expected: BTreeSet<Expected>,
    recovery: Option<Recovery<'a>>,
}

impl Grammar {
    /// Parse the full input and retain all alternatives in an internal graph.
    /// This low-level operation does not implement Rascal's public ambiguity policy.
    pub fn parse(
        &self,
        source_name: impl Into<String>,
        input: impl Into<String>,
    ) -> Result<ParseForest, ParseError> {
        self.parse_with_interrupt(source_name, input, &|| false)
    }

    /// Stop at a parser checkpoint when the host requests interruption.
    pub fn parse_with_interrupt(
        &self,
        source_name: impl Into<String>,
        input: impl Into<String>,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<ParseForest, ParseError> {
        self.parse_start(self.start, source_name, input, interrupt)
    }

    pub(crate) fn parse_start(
        &self,
        start: Nonterminal,
        source_name: impl Into<String>,
        input: impl Into<String>,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<ParseForest, ParseError> {
        self.parse_input(
            start,
            Source::new(source_name, input),
            interrupt,
            true,
            None,
        )
    }

    pub(crate) fn parse_start_recovering(
        &self,
        start: Nonterminal,
        source_name: &str,
        input: &str,
        interrupt: &dyn Fn() -> bool,
        recovery: RecoveryGrammar<'_>,
    ) -> Result<ParseForest, ParseError> {
        self.parse_input(
            start,
            Source::new(source_name, input),
            interrupt,
            true,
            Some(recovery),
        )
    }

    pub(crate) fn parse_prefix(
        &self,
        source_name: &str,
        input: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<ParseForest, ParseError> {
        self.parse_input(
            self.start,
            Source::new(source_name, input),
            interrupt,
            false,
            None,
        )
    }

    fn parse_input(
        &self,
        start: Nonterminal,
        source: Source,
        interrupt: &dyn Fn() -> bool,
        require_full_input: bool,
        recovery: Option<RecoveryGrammar<'_>>,
    ) -> Result<ParseForest, ParseError> {
        Parser {
            interrupt,
            grammar: self,
            start,
            source,
            agenda: VecDeque::new(),
            scheduled: StateSet::default(),
            calls: StateMap::default(),
            prefixes: Vec::new(),
            prefix_ids: StateMap::default(),
            nodes: Vec::new(),
            terminals: HashMap::new(),
            failure_offset: 0,
            expected: BTreeSet::new(),
            recovery: recovery.map(Recovery::new),
        }
        .parse(require_full_input)
    }
}

impl Parser<'_> {
    fn parse(mut self, require_full_input: bool) -> Result<ParseForest, ParseError> {
        let initial = CallKey {
            symbol: self.start,
            start: 0,
            context: 0,
        };
        self.check_interrupt(0)?;
        self.expand(initial);
        loop {
            if self.recovery.is_some() {
                self.run_recovery_agenda()?;
            } else {
                self.run_agenda()?;
            }
            let results = &self.calls[&initial].results;
            let root = if require_full_input {
                results.get(&self.source.len())
            } else {
                results.last_key_value().map(|(_, root)| root)
            };
            if let Some(&root) = root {
                return Ok(ParseForest {
                    source: self.source,
                    nodes: self.nodes,
                    root,
                });
            }
            if !self.recover()? {
                break;
            }
        }
        let offset = self.failure_offset;
        let location = self
            .source
            .location(Span {
                start: offset,
                end: offset + usize::from(offset < self.source.len()),
            })
            .expect("The failure offset belongs to the input.");
        Err(ParseError {
            kind: ParseErrorKind::Syntax,
            location,
            expected: self.expected.into_iter().collect(),
        })
    }

    fn run_agenda(&mut self) -> Result<(), ParseError> {
        while let Some(item) = self.agenda.pop_front() {
            self.run_item(item)?;
        }
        Ok(())
    }

    fn run_item(&mut self, item: Item) -> Result<(), ParseError> {
        self.check_interrupt(item.position)?;
        self.advance_failure_offset(item.position);
        let production = self.grammar.production(item.production);
        if item.dot == production.symbols.len() {
            self.reduce(item, None);
            return Ok(());
        }
        let rejected = self.grammar.conditions[item.production.0][item.dot]
            .iter()
            .find(|condition| {
                condition.is_enter()
                    && !condition.allows(
                        &self.source,
                        Span {
                            start: item.position,
                            end: item.position,
                        },
                    )
            })
            .cloned();
        if let Some(condition) = rejected {
            self.fail(item.position, Expected::Condition(condition));
            return Ok(());
        }
        match production.symbols[item.dot].clone() {
            Symbol::Nonterminal(symbol) => self.wait(item, symbol),
            Symbol::Literal(text) => self.match_literal(item, text)?,
            Symbol::CharClass(ranges) => self.match_class(item, ranges),
        }
        Ok(())
    }

    fn check_interrupt(&self, offset: usize) -> Result<(), ParseError> {
        if !(self.interrupt)() {
            return Ok(());
        }
        Err(ParseError {
            kind: ParseErrorKind::Interrupted,
            location: self
                .source
                .location(Span {
                    start: offset,
                    end: offset,
                })
                .expect("The checkpoint belongs to the input."),
            expected: Vec::new(),
        })
    }

    fn schedule(&mut self, item: Item) {
        if self.scheduled.insert(item) {
            if let Some(recovery) = &mut self.recovery {
                recovery.schedule(item);
            } else {
                self.agenda.push_back(item);
            }
        }
    }

    // Expand each call once. A left-recursive call subscribes to the existing call.
    fn expand(&mut self, key: CallKey) {
        if self.calls.contains_key(&key) {
            return;
        }
        self.calls.insert(key, Call::default());
        for production in &self.grammar.alternatives[key.symbol.0] {
            if self.grammar.forbidden[key.context]
                .binary_search(production)
                .is_ok()
            {
                continue;
            }
            self.schedule(Item {
                production: *production,
                start: key.start,
                context: key.context,
                dot: 0,
                position: key.start,
                children: PrefixId::EMPTY,
            });
        }
    }

    fn wait(&mut self, item: Item, symbol: Nonterminal) {
        let key = CallKey {
            symbol,
            start: item.position,
            context: self.grammar.contexts[item.production.0][item.dot],
        };
        self.remember_unexpandable_at_eof(item, key);
        self.expand(key);
        let call = self.calls.get_mut(&key).expect("The call is expanded.");
        // The agenda processes each scheduled item once.
        call.waiting.push(item);
        // Replay prior reductions to late edges. This includes zero-width results.
        let previous: Vec<_> = call
            .results
            .iter()
            .map(|(end, node)| (*end, *node))
            .collect();
        for (end, node) in previous {
            self.advance(item, end, node);
        }
    }

    fn advance(&mut self, mut item: Item, end: usize, node: NodeId) {
        let rejected = self.grammar.conditions[item.production.0][item.dot]
            .iter()
            .find(|condition| {
                !condition.is_enter()
                    && !condition.allows(
                        &self.source,
                        Span {
                            start: item.position,
                            end,
                        },
                    )
            })
            .cloned();
        if let Some(condition) = rejected {
            self.fail(end, Expected::Condition(condition));
            return;
        }
        item.dot += 1;
        item.position = end;
        item.children = self.extend_prefix(item.children, node);
        self.schedule(item);
    }

    fn extend_prefix(&mut self, prefix: PrefixId, node: NodeId) -> PrefixId {
        *self.prefix_ids.entry((prefix, node)).or_insert_with(|| {
            let id = PrefixId(self.prefixes.len() + 1);
            self.prefixes.push((prefix, node));
            id
        })
    }

    fn children(&self, mut prefix: PrefixId, length: usize) -> Vec<NodeId> {
        let mut children = Vec::with_capacity(length);
        while prefix != PrefixId::EMPTY {
            let (previous, node) = self.prefixes[prefix.0 - 1];
            children.push(node);
            prefix = previous;
        }
        debug_assert_eq!(children.len(), length);
        children.reverse();
        children
    }

    fn reduce(&mut self, item: Item, skipped: Option<NodeId>) {
        let head = self.grammar.production(item.production).head;
        let key = CallKey {
            symbol: head,
            start: item.start,
            context: item.context,
        };
        let existing = self.calls[&key].results.get(&item.position).copied();
        let node = match existing {
            Some(id) => id,
            None => {
                let id = NodeId(self.nodes.len());
                self.nodes.push(ForestNode {
                    span: Span {
                        start: item.start,
                        end: item.position,
                    },
                    kind: NodeKind::Nonterminal {
                        symbol: head,
                        alternatives: Vec::new(),
                    },
                });
                id
            }
        };
        let mut alternative = Alternative {
            production: item.production,
            children: self.children(item.children, item.dot),
        };
        alternative.children.extend(skipped);
        let NodeKind::Nonterminal { alternatives, .. } = &mut self.nodes[node.0].kind else {
            unreachable!("A call result is a nonterminal node.");
        };
        if !alternatives.contains(&alternative) {
            alternatives.push(alternative);
        }
        if existing.is_some() {
            // Parents already refer to this shared node. New alternatives remain visible there.
            return;
        }
        let call = self
            .calls
            .get_mut(&key)
            .expect("The production has an expanded call.");
        call.results.insert(item.position, node);
        let waiting = call.waiting.clone();
        for continuation in waiting {
            self.advance(continuation, item.position, node);
        }
        if key.symbol == self.start
            && key.start == 0
            && key.context == 0
            && item.position < self.source.len()
        {
            self.fail(item.position, Expected::EndOfInput);
        }
    }

    fn terminal(&mut self, terminal: Terminal, span: Span) -> NodeId {
        if let Some(id) = self.terminals.get(&(terminal.clone(), span)) {
            return *id;
        }
        let kind = match &terminal {
            Terminal::Literal(text) => NodeKind::Literal(text.clone()),
            Terminal::Character(character) => NodeKind::Character(*character),
            Terminal::Skipped(error_offset) => NodeKind::Skipped {
                error_offset: *error_offset,
            },
        };
        let id = NodeId(self.nodes.len());
        self.nodes.push(ForestNode { span, kind });
        self.terminals.insert((terminal, span), id);
        id
    }

    fn match_literal(&mut self, item: Item, text: String) -> Result<(), ParseError> {
        let mut end = item.position;
        for character in text.chars() {
            self.check_interrupt(end)?;
            if self.source.characters.get(end) != Some(&character) {
                self.fail(end, Expected::Literal(text));
                self.remember_failed(item, end);
                return Ok(());
            }
            end += 1;
        }
        let node = self.terminal(
            Terminal::Literal(text),
            Span {
                start: item.position,
                end,
            },
        );
        self.advance(item, end, node);
        Ok(())
    }

    fn match_class(&mut self, item: Item, ranges: Vec<(char, char)>) {
        if let Some(character) = self.source.characters.get(item.position).copied() {
            if ranges
                .iter()
                .any(|(start, end)| *start <= character && character <= *end)
            {
                let end = item.position + 1;
                let node = self.terminal(
                    Terminal::Character(character),
                    Span {
                        start: item.position,
                        end,
                    },
                );
                self.advance(item, end, node);
                return;
            }
        }
        self.fail(item.position, Expected::CharClass(ranges));
        self.remember_failed(item, item.position);
    }

    fn advance_failure_offset(&mut self, offset: usize) {
        if offset > self.failure_offset {
            self.failure_offset = offset;
            self.expected.clear();
        }
    }

    fn fail(&mut self, offset: usize, expected: Expected) {
        self.advance_failure_offset(offset);
        if offset == self.failure_offset {
            self.expected.insert(expected);
        }
    }
}
