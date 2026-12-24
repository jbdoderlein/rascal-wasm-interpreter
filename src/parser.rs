//! The first data-driven increment of the shared generalized top-down parser.
//!
//! Reference: rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java at revision
//! 01991b1c25ea380044ce082eac799ac8ab44cccc.
//! Expansion, continuation edges, result sharing, and late edge propagation follow
//! the reference's handleExpects, moveToNext, handleEdgeList, and nullable propagation roles.
//! This increment uses an explicit agenda instead of generated methods and Java stack objects.
//! Result groups separate forbidden child productions. Continuations share child prefixes.

mod recovery;
mod store;
use recovery::Recovery;
pub(crate) use recovery::{RecoveryGrammar, RecoveryRole};
use store::Store;

use std::collections::{hash_map::Entry, BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::hash::{FastMap, FastSet};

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
struct PrefixId(u32);

impl PrefixId {
    const EMPTY: Self = Self(0);
}

// The position where an item failed, and whether a terminal did not match there.
struct Rejection {
    position: usize,
    terminal: bool,
}

// Zero-based index of a call in the per-parse call store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct CallId(u32);

// An item is a continuation with a chain of shared result nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Item {
    production: u32,
    call: CallId,
    dot: u32,
    position: u32,
    children: PrefixId,
}

impl Item {
    fn production(&self) -> ProductionId {
        ProductionId(self.production as usize)
    }
    fn dot(&self) -> usize {
        self.dot as usize
    }
    fn position(&self) -> usize {
        self.position as usize
    }
}

// An item that waits for the results of a call. The call has the position of the item.
struct Waiting {
    production: u32,
    call: CallId,
    dot: u32,
    children: PrefixId,
    // The next continuation of the same call. Zero is the end, because a new entry
    // always comes after the entries that it follows.
    next: u32,
}

// The stores use 32-bit indices to keep the many items small.
fn small(index: usize) -> u32 {
    u32::try_from(index).expect("The parser supports 32-bit indices.")
}

struct Call {
    key: CallKey,
    // The first and last index in `Parser::waiting`.
    waiting: Option<(u32, u32)>,
    // Results in the order of their end positions.
    results: Vec<(usize, NodeId)>,
}

impl Call {
    fn result(&self, end: usize) -> Result<NodeId, usize> {
        self.results
            .binary_search_by_key(&end, |(end, _)| *end)
            .map(|index| self.results[index].1)
    }
}

// The grammar parts that did not match at the failure offset.
#[derive(Clone, Copy)]
enum Failure<'a> {
    Symbol(&'a Symbol),
    Condition(&'a Condition),
    EndOfInput,
}

impl From<Failure<'_>> for Expected {
    fn from(failure: Failure<'_>) -> Self {
        match failure {
            Failure::Symbol(Symbol::Literal(text)) => Self::Literal(text.clone()),
            Failure::Symbol(Symbol::CharClass(ranges)) => Self::CharClass(ranges.clone()),
            Failure::Symbol(Symbol::Nonterminal(_)) => {
                unreachable!("Only a terminal can fail to match.")
            }
            Failure::Condition(condition) => Self::Condition(condition.clone()),
            Failure::EndOfInput => Self::EndOfInput,
        }
    }
}

struct Parser<'a> {
    grammar: &'a Grammar,
    interrupt: &'a dyn Fn() -> bool,
    start: Nonterminal,
    source: Source,
    agenda: VecDeque<Item>,
    scheduled: FastSet<Item>,
    call_ids: FastMap<CallKey, CallId>,
    calls: Vec<Call>,
    waiting: Store<Waiting>,
    prefixes: Store<(PrefixId, u32)>,
    // Only error recovery compares items, so only it interns prefixes.
    prefix_ids: FastMap<(PrefixId, NodeId), PrefixId>,
    nodes: Vec<ForestNode>,
    characters: Vec<Option<NodeId>>,
    literals: FastMap<(usize, &'a str), NodeId>,
    skipped: FastMap<(usize, Span), NodeId>,
    failure_offset: usize,
    expected: Vec<Failure<'a>>,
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
        Parser::new(self, start, source, interrupt, recovery).parse(require_full_input)
    }
}

impl<'a> Parser<'a> {
    fn new(
        grammar: &'a Grammar,
        start: Nonterminal,
        source: Source,
        interrupt: &'a dyn Fn() -> bool,
        recovery: Option<RecoveryGrammar<'a>>,
    ) -> Self {
        Self {
            interrupt,
            grammar,
            start,
            characters: vec![None; source.len()],
            source,
            agenda: VecDeque::new(),
            scheduled: FastSet::default(),
            call_ids: FastMap::default(),
            calls: Vec::new(),
            waiting: Store::new(),
            prefixes: Store::new(),
            prefix_ids: FastMap::default(),
            nodes: Vec::new(),
            literals: FastMap::default(),
            skipped: FastMap::default(),
            failure_offset: 0,
            expected: Vec::new(),
            recovery: recovery.map(Recovery::new),
        }
    }
    fn parse(mut self, require_full_input: bool) -> Result<ParseForest, ParseError> {
        let initial = CallKey {
            symbol: self.start,
            start: 0,
            context: 0,
        };
        self.check_interrupt(0)?;
        let initial = self.expand(initial);
        loop {
            if self.recovery.is_some() {
                self.run_recovery_agenda()?;
            } else {
                self.run_agenda()?;
            }
            let call = &self.calls[initial.0 as usize];
            let root = if require_full_input {
                call.result(self.source.len()).ok()
            } else {
                call.results.last().map(|(_, root)| *root)
            };
            if let Some(root) = root {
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
            expected: self
                .expected
                .into_iter()
                .map(Expected::from)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        })
    }

    fn run_agenda(&mut self) -> Result<(), ParseError> {
        while let Some(item) = self.agenda.pop_front() {
            self.run_item(item)?;
        }
        Ok(())
    }

    fn run_item(&mut self, item: Item) -> Result<(), ParseError> {
        self.check_interrupt(item.position())?;
        if self.recovery.is_some() {
            // Recovery can move the failure offset back, so test the item now.
            if let Some(rejection) = self.reject(item) {
                if rejection.terminal {
                    self.remember_failed(item, rejection.position);
                }
                return Ok(());
            }
        }
        let grammar = self.grammar;
        match grammar
            .production(item.production())
            .symbols
            .get(item.dot())
        {
            None => self.reduce(item, None),
            Some(Symbol::Nonterminal(symbol)) => self.wait(item, *symbol),
            Some(Symbol::Literal(text)) => {
                let node = self.literal(item.position(), text);
                self.advance(item, item.position() + text.chars().count(), node);
            }
            Some(Symbol::CharClass(_)) => {
                let node = self.character(item.position());
                self.advance(item, item.position() + 1, node);
            }
        }
        Ok(())
    }

    /// Test the conditions before the next symbol, and the symbol if it is a terminal.
    fn reject(&mut self, item: Item) -> Option<Rejection> {
        self.advance_failure_offset(item.position());
        let grammar = self.grammar;
        let symbol = grammar
            .production(item.production())
            .symbols
            .get(item.dot())?;
        let here = Span {
            start: item.position(),
            end: item.position(),
        };
        if let Some(condition) = grammar.conditions[item.production().0][item.dot()]
            .iter()
            .find(|condition| condition.is_enter() && !condition.allows(&self.source, here))
        {
            self.fail(item.position(), Failure::Condition(condition));
            return Some(Rejection {
                position: item.position(),
                terminal: false,
            });
        }
        let input = &self.source.characters()[item.position()..];
        let mismatch = match symbol {
            Symbol::Nonterminal(_) => return None,
            Symbol::Literal(text) => {
                let mut input = input.iter();
                text.chars()
                    .position(|character| input.next() != Some(&character))
            }
            Symbol::CharClass(ranges) => {
                let matched = input.first().is_some_and(|character| {
                    ranges
                        .iter()
                        .any(|(start, end)| start <= character && character <= end)
                });
                (!matched).then_some(0)
            }
        };
        let position = item.position() + mismatch?;
        self.fail(position, Failure::Symbol(symbol));
        Some(Rejection {
            position,
            terminal: true,
        })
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
        // A call expands once, and each waiting item receives each result once.
        // `children` records that path, so two steps never produce the same item.
        // Error recovery adds items of its own and can repeat one.
        let Some(recovery) = &mut self.recovery else {
            // Many items fail at once. Do not put them in the agenda.
            if self.reject(item).is_none() {
                self.agenda.push_back(item);
            }
            return;
        };
        if self.scheduled.insert(item) {
            recovery.schedule(item);
        }
    }

    // Expand each call once. A left-recursive call subscribes to the existing call.
    fn expand(&mut self, key: CallKey) -> CallId {
        let id = CallId(small(self.calls.len()));
        match self.call_ids.entry(key) {
            Entry::Occupied(entry) => return *entry.get(),
            Entry::Vacant(entry) => entry.insert(id),
        };
        self.calls.push(Call {
            key,
            waiting: None,
            results: Vec::new(),
        });
        let grammar = self.grammar;
        for production in &grammar.alternatives[key.symbol.0] {
            if grammar.forbidden[key.context]
                .binary_search(production)
                .is_ok()
            {
                continue;
            }
            self.schedule(Item {
                production: small(production.0),
                call: id,
                dot: 0,
                position: small(key.start),
                children: PrefixId::EMPTY,
            });
        }
        id
    }

    fn wait(&mut self, item: Item, symbol: Nonterminal) {
        let key = CallKey {
            symbol,
            start: item.position(),
            context: self.grammar.contexts[item.production().0][item.dot()],
        };
        self.remember_unexpandable_at_eof(item, key);
        let id = self.expand(key);
        // The agenda processes each scheduled item once.
        let index = small(self.waiting.len());
        self.waiting.push(Waiting {
            production: item.production,
            call: item.call,
            dot: item.dot,
            children: item.children,
            next: 0,
        });
        let call = &mut self.calls[id.0 as usize];
        call.waiting = Some(match call.waiting {
            None => (index, index),
            Some((first, last)) => {
                self.waiting[last as usize].next = index;
                (first, index)
            }
        });
        // Replay prior reductions to late edges. This includes zero-width results.
        for index in 0..self.calls[id.0 as usize].results.len() {
            let (end, node) = self.calls[id.0 as usize].results[index];
            self.advance(item, end, node);
        }
    }

    /// Return an item that waits at this position, and the index of the next one.
    fn waiting_item(&self, position: u32, index: u32) -> (Item, Option<u32>) {
        let waiting = &self.waiting[index as usize];
        let item = Item {
            production: waiting.production,
            call: waiting.call,
            dot: waiting.dot,
            position,
            children: waiting.children,
        };
        (item, (waiting.next != 0).then_some(waiting.next))
    }

    fn advance(&mut self, mut item: Item, end: usize, node: NodeId) {
        let grammar = self.grammar;
        let span = Span {
            start: item.position(),
            end,
        };
        if let Some(condition) = grammar.conditions[item.production().0][item.dot()]
            .iter()
            .find(|condition| !condition.is_enter() && !condition.allows(&self.source, span))
        {
            self.fail(end, Failure::Condition(condition));
            return;
        }
        item.dot += 1;
        item.position = small(end);
        item.children = self.extend_prefix(item.children, node);
        self.schedule(item);
    }

    fn extend_prefix(&mut self, prefix: PrefixId, node: NodeId) -> PrefixId {
        let id = PrefixId(small(self.prefixes.len() + 1));
        if self.recovery.is_some() {
            match self.prefix_ids.entry((prefix, node)) {
                Entry::Occupied(entry) => return *entry.get(),
                Entry::Vacant(entry) => entry.insert(id),
            };
        }
        self.prefixes.push((prefix, small(node.0)));
        id
    }

    fn children(&self, mut prefix: PrefixId, length: usize) -> Vec<NodeId> {
        let mut children = Vec::with_capacity(length);
        while prefix != PrefixId::EMPTY {
            let (previous, node) = self.prefixes[prefix.0 as usize - 1];
            children.push(NodeId(node as usize));
            prefix = previous;
        }
        debug_assert_eq!(children.len(), length);
        children.reverse();
        children
    }

    fn reduce(&mut self, item: Item, skipped: Option<NodeId>) {
        let mut children = self.children(item.children, item.dot());
        children.extend(skipped);
        let alternative = Alternative {
            production: item.production(),
            children,
        };
        let call = &mut self.calls[item.call.0 as usize];
        let index = match call.result(item.position()) {
            Ok(node) => {
                let NodeKind::Nonterminal { alternatives, .. } = &mut self.nodes[node.0].kind
                else {
                    unreachable!("A call result is a nonterminal node.");
                };
                // Parents already refer to this shared node. New alternatives remain visible there.
                if !alternatives.contains(&alternative) {
                    alternatives.push(alternative);
                }
                return;
            }
            Err(index) => index,
        };
        let key = call.key;
        let node = NodeId(self.nodes.len());
        call.results.insert(index, (item.position(), node));
        self.nodes.push(ForestNode {
            span: Span {
                start: key.start,
                end: item.position(),
            },
            kind: NodeKind::Nonterminal {
                symbol: key.symbol,
                alternatives: vec![alternative],
            },
        });
        let position = small(key.start);
        let mut next = call.waiting.map(|(first, _)| first);
        while let Some(index) = next {
            let (continuation, following) = self.waiting_item(position, index);
            self.advance(continuation, item.position(), node);
            next = following;
        }
        if key.symbol == self.start
            && key.start == 0
            && key.context == 0
            && item.position() < self.source.len()
        {
            self.fail(item.position(), Failure::EndOfInput);
        }
    }

    fn literal(&mut self, start: usize, text: &'a str) -> NodeId {
        let id = NodeId(self.nodes.len());
        match self.literals.entry((start, text)) {
            Entry::Occupied(entry) => return *entry.get(),
            Entry::Vacant(entry) => entry.insert(id),
        };
        self.nodes.push(ForestNode {
            span: Span {
                start,
                end: start + text.chars().count(),
            },
            kind: NodeKind::Literal(text.to_owned()),
        });
        id
    }

    fn character(&mut self, start: usize) -> NodeId {
        let id = NodeId(self.nodes.len());
        if let Some(id) = self.characters[start] {
            return id;
        }
        self.characters[start] = Some(id);
        self.nodes.push(ForestNode {
            span: Span {
                start,
                end: start + 1,
            },
            kind: NodeKind::Character(self.source.characters()[start]),
        });
        id
    }

    fn advance_failure_offset(&mut self, offset: usize) {
        if offset > self.failure_offset {
            self.failure_offset = offset;
            self.expected.clear();
        }
    }

    fn fail(&mut self, offset: usize, expected: Failure<'a>) {
        self.advance_failure_offset(offset);
        if offset == self.failure_offset {
            self.expected.push(expected);
        }
    }
}
