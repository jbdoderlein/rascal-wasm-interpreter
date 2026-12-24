//! Resume failed continuations at token boundaries.
//! Reference: ToTokenRecoverer.java and RecoveryPointStackNode.java.

use super::*;

// ToTokenRecoverer.MAX_RECOVERY_LOOKAHEAD.
const LOOKAHEAD: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecoveryRole {
    Sort,
    Layout,
    Literal,
    Expandable,
    Other,
}

pub(crate) struct RecoveryGrammar<'a> {
    pub roles: &'a [RecoveryRole],
    pub max_attempts: i32,
    pub max_tokens: i32,
}

pub(super) struct Recovery<'a> {
    grammar: RecoveryGrammar<'a>,
    attempts: i32,
    failed: BTreeMap<usize, Vec<Item>>,
    processed: FastSet<Item>,
    agenda: BTreeMap<usize, VecDeque<Item>>,
    skips: BTreeMap<usize, Vec<(Item, NodeId)>>,
}

impl<'a> Recovery<'a> {
    pub(super) fn new(grammar: RecoveryGrammar<'a>) -> Self {
        Self {
            grammar,
            attempts: 0,
            failed: BTreeMap::new(),
            processed: FastSet::default(),
            agenda: BTreeMap::new(),
            skips: BTreeMap::new(),
        }
    }

    pub(super) fn schedule(&mut self, item: Item) {
        self.agenda
            .entry(item.position())
            .or_default()
            .push_back(item);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Literal(&'a str),
    CaseInsensitive(ProductionId),
}

impl<'a> Parser<'a> {
    pub(super) fn run_recovery_agenda(&mut self) -> Result<(), ParseError> {
        loop {
            let recovery = self.recovery.as_ref().unwrap();
            if recovery.agenda.is_empty() && recovery.skips.is_empty() {
                return Ok(());
            }
            // Pending skip tokens alone must not prevent recovery at this offset.
            if recovery.agenda.is_empty() && recovery.failed.contains_key(&self.failure_offset) {
                self.recover()?;
            }
            let recovery = self.recovery.as_mut().unwrap();
            let next_item = recovery
                .agenda
                .first_key_value()
                .map(|(position, _)| *position);
            let next_skip = recovery
                .skips
                .first_key_value()
                .map(|(position, _)| *position);
            if let Some(position) =
                next_skip.filter(|skip| next_item.is_none_or(|item| *skip <= item))
            {
                let skips = recovery.skips.remove(&position).unwrap();
                // A skip starts a new parse level. Collect fresh failures there.
                recovery.failed.remove(&position);
                if position < self.failure_offset {
                    self.failure_offset = position;
                    self.expected.clear();
                }
                self.advance_failure_offset(position);
                for (item, skipped) in skips {
                    self.check_interrupt(position)?;
                    self.reduce(item, Some(skipped));
                }
            } else {
                let mut entry = recovery.agenda.first_entry().unwrap();
                let item = entry.get_mut().pop_front().unwrap();
                if entry.get().is_empty() {
                    entry.remove_entry();
                }
                self.run_item(item)?;
            }
        }
    }

    pub(super) fn remember_failed(&mut self, item: Item, offset: usize) {
        // SGTDBF does not put matchable nodes beyond the end of input on
        // its mid-production error stack.
        if offset == self.failure_offset && offset < self.source.len() {
            if let Some(recovery) = &mut self.recovery {
                recovery.failed.entry(offset).or_default().push(item);
            }
        }
    }

    pub(super) fn remember_unexpandable_at_eof(&mut self, item: Item, key: CallKey) {
        let Some(recovery) = &mut self.recovery else {
            return;
        };
        if item.position() != self.source.len() {
            return;
        }
        let roles = recovery.grammar.roles;
        let alternatives = &self.grammar.alternatives[key.symbol.0];
        let forbidden = &self.grammar.forbidden[key.context];
        // handleExpects reports a nonterminal as unexpandable when every
        // initial matchable symbol would extend past the end of the input.
        let can_expand = alternatives.iter().any(|id| {
            if forbidden.binary_search(id).is_ok() {
                return false;
            }
            match self.grammar.production(*id).symbols.first() {
                None => true,
                Some(Symbol::Literal(text)) => text.is_empty(),
                Some(Symbol::CharClass(_)) => false,
                Some(Symbol::Nonterminal(symbol)) => {
                    self.grammar.alternatives[symbol.0].iter().any(|id| {
                        roles[id.0] != RecoveryRole::Literal
                            || self.grammar.production(*id).symbols.is_empty()
                    })
                }
            }
        });
        if !can_expand {
            recovery
                .failed
                .entry(item.position())
                .or_default()
                .push(item);
        }
    }

    fn parent_items(&self, item: Item) -> Vec<Item> {
        let mut items = Vec::new();
        let call = &self.calls[item.call.0 as usize];
        let position = small(call.key.start);
        let mut next = call.waiting.map(|(first, _)| first);
        while let Some(index) = next {
            let (parent, following) = self.waiting_item(position, index);
            items.push(parent);
            next = following;
        }
        items
    }

    /// The nonterminal of this item also has an empty match at its start.
    fn matched_empty(&self, item: Item) -> bool {
        let call = &self.calls[item.call.0 as usize];
        call.result(call.key.start).is_ok()
    }

    fn skipped(&mut self, error_offset: usize, span: Span) -> NodeId {
        let id = NodeId(self.nodes.len());
        match self.skipped.entry((error_offset, span)) {
            Entry::Occupied(entry) => return *entry.get(),
            Entry::Vacant(entry) => entry.insert(id),
        };
        self.nodes.push(ForestNode {
            span,
            kind: NodeKind::Skipped { error_offset },
        });
        id
    }

    pub(super) fn recover(&mut self) -> Result<bool, ParseError> {
        let Some(recovery) = &mut self.recovery else {
            return Ok(false);
        };
        if recovery.attempts >= recovery.grammar.max_attempts {
            return Ok(false);
        }
        recovery.attempts += 1;
        // A skip can rewind the cursor. The agenda does not rerun shared items
        // at a revisited offset, so keep their failures until recovery uses them.
        let mut pending = recovery
            .failed
            .remove(&self.failure_offset)
            .unwrap_or_default();
        pending.retain(|item| recovery.processed.insert(*item));
        let roles = recovery.grammar.roles;
        let max_tokens = recovery.grammar.max_tokens.max(0) as usize;
        let error_offset = self.failure_offset;
        let mut seen = FastSet::default();
        let mut candidates = Vec::new();
        let mut unique_candidates = FastSet::default();
        for start in pending {
            // A failed first item in a nullable repetition is a leaf failure.
            // The JVM does not recover from that leaf when the empty branch matched.
            if start.dot() == 0
                && roles[start.production().0] == RecoveryRole::Expandable
                && (self.matched_empty(start)
                    // A star list takes its first items through a nonempty helper.
                    || self.parent_items(start).iter().any(|parent| {
                        parent.dot() == 0
                            && roles[parent.production().0] == RecoveryRole::Expandable
                            && self.matched_empty(*parent)
                    }))
            {
                continue;
            }
            let mut pending = vec![(start, false)];
            seen.clear();
            let mut nonterminals = BTreeSet::new();
            while let Some((item, prefix)) = pending.pop() {
                self.check_interrupt(error_offset)?;
                // A failed terminal inside a lowered token can have its prefix in a caller.
                let prefix = prefix || item.dot() > 0;
                if !seen.insert((item, prefix)) {
                    continue;
                }
                if roles[item.production().0] == RecoveryRole::Sort {
                    if let Some(key) = self.nonterminal_recovery_key(item, roles) {
                        // The JVM compares nonterminal stack nodes by their
                        // grammar symbol and filters, without the input position.
                        if !nonterminals.insert(key) {
                            continue;
                        }
                    }
                    // A failed repetition element can revive a sort at its first slot.
                    if (prefix || self.is_expandable_slot(item, roles))
                        && unique_candidates.insert(item)
                    {
                        candidates.push(item);
                    }
                }
                pending.extend(
                    self.parent_items(item)
                        .iter()
                        .rev()
                        .map(|parent| (*parent, prefix)),
                );
            }
        }
        candidates.sort_by_key(|item| std::cmp::Reverse(item.position()));
        let mut resumed = false;
        for item in candidates {
            self.check_interrupt(error_offset)?;
            for end in self.recovery_ends(item, roles, error_offset, max_tokens)? {
                let skipped = self.skipped(
                    error_offset,
                    Span {
                        start: item.position(),
                        end,
                    },
                );
                self.recovery
                    .as_mut()
                    .unwrap()
                    .skips
                    .entry(end)
                    .or_default()
                    .push((
                        Item {
                            position: small(end),
                            ..item
                        },
                        skipped,
                    ));
                resumed = true;
            }
        }
        Ok(resumed)
    }

    fn is_expandable_slot(&self, item: Item, roles: &[RecoveryRole]) -> bool {
        let production = self.grammar.production(item.production());
        let Some(Symbol::Nonterminal(symbol)) = production.symbols.get(item.dot()) else {
            return false;
        };
        self.grammar.alternatives[symbol.0]
            .first()
            .is_some_and(|id| roles[id.0] == RecoveryRole::Expandable)
    }

    fn nonterminal_recovery_key(
        &self,
        item: Item,
        roles: &[RecoveryRole],
    ) -> Option<(Nonterminal, usize, &[Condition])> {
        let production = self.grammar.production(item.production());
        let Symbol::Nonterminal(symbol) = production.symbols.get(item.dot())? else {
            return None;
        };
        let first = self.grammar.alternatives[symbol.0].first()?;
        (roles[first.0] != RecoveryRole::Literal).then_some((
            *symbol,
            self.grammar.contexts[item.production().0][item.dot()],
            &self.grammar.conditions[item.production().0][item.dot()],
        ))
    }

    fn recovery_ends(
        &self,
        item: Item,
        roles: &[RecoveryRole],
        error_offset: usize,
        max_tokens: usize,
    ) -> Result<Vec<usize>, ParseError> {
        let length = self.source.len();
        if error_offset == length {
            // SGTDBF cannot shift a recovery token queued at the current EOF.
            return Ok(if item.position() < length {
                vec![length]
            } else {
                Vec::new()
            });
        }
        if max_tokens == 0 {
            return Ok(Vec::new());
        }
        let last = self.grammar.production(item.production()).symbols.len() - 1;
        let mut ends = self.boundary_tokens(item.production(), last, true, roles)?;
        // The JVM tests for a context-free parent production at the current
        // stack node. In an unshared production only the final slot has one.
        if item.dot() == last {
            ends.push(Token::Literal("\n"));
        }
        let parents = self.parent_items(item);
        let parent = parents.first().map(|first| {
            // ExpectBuilder shares a prefix with the longest production first.
            // Match the following token from that production's continuation.
            let first_prod = self.grammar.production(first.production());
            let prefix_len = first.dot() + 1;
            parents
                .iter()
                .filter(|parent| {
                    let production = self.grammar.production(parent.production());
                    production.head == first_prod.head
                        && parent.dot() == first.dot()
                        && self.calls[parent.call.0 as usize].key.start
                            == self.calls[first.call.0 as usize].key.start
                        && production.symbols[..prefix_len] == first_prod.symbols[..prefix_len]
                        && self.grammar.contexts[parent.production().0][..prefix_len]
                            == self.grammar.contexts[first.production().0][..prefix_len]
                        && self.grammar.conditions[parent.production().0][..prefix_len]
                            == self.grammar.conditions[first.production().0][..prefix_len]
                })
                .max_by_key(|parent| self.grammar.production(parent.production()).symbols.len())
                .unwrap_or(first)
        });
        let mut next = match parent {
            // A list element ends its helper rule. The next token follows the
            // recursive call of that rule.
            Some(parent) if roles[parent.production().0] == RecoveryRole::Expandable => {
                let mut tokens = Vec::new();
                for element in parents.iter().copied() {
                    for token in self.repetition_tokens(element, roles)? {
                        if !tokens.contains(&token) {
                            tokens.push(token);
                        }
                    }
                }
                tokens
            }
            Some(parent) => {
                self.boundary_tokens(parent.production(), parent.dot() + 1, false, roles)?
            }
            None => Vec::new(),
        };
        let mut results = Vec::new();
        let limit = (item.position() + LOOKAHEAD).min(length);
        for position in item.position()..limit {
            self.check_interrupt(position)?;
            if results.len() >= max_tokens || (ends.is_empty() && next.is_empty()) {
                break;
            }
            ends.retain(|token| {
                if let Some(end) = self.match_recovery_token(*token, position) {
                    if !results.contains(&end) {
                        results.push(end);
                        return false;
                    }
                }
                true
            });
            if position > item.position() && !results.contains(&position) {
                if let Some(index) = next
                    .iter()
                    .position(|token| self.match_recovery_token(*token, position).is_some())
                {
                    results.push(position);
                    next.remove(index);
                }
            }
        }
        Ok(results)
    }

    /// The tokens that can start a further repetition after this list element.
    fn repetition_tokens(
        &self,
        element: Item,
        roles: &[RecoveryRole],
    ) -> Result<Vec<Token<'_>>, ParseError> {
        let mut tokens = Vec::new();
        if roles[element.production().0] != RecoveryRole::Expandable {
            return Ok(tokens);
        }
        let head = self.grammar.production(element.production()).head;
        for caller in self.parent_items(element) {
            let symbols = &self.grammar.production(caller.production()).symbols;
            if roles[caller.production().0] == RecoveryRole::Expandable
                && caller.dot() == 0
                && symbols.len() > 1
                && matches!(symbols.first(), Some(Symbol::Nonterminal(s)) if *s == head)
            {
                tokens.extend(self.boundary_tokens(caller.production(), 1, false, roles)?);
            }
        }
        Ok(tokens)
    }

    fn boundary_tokens(
        &self,
        production: ProductionId,
        index: usize,
        reverse: bool,
        roles: &[RecoveryRole],
    ) -> Result<Vec<Token<'_>>, ParseError> {
        let mut pending = vec![(production, index)];
        let mut seen = FastSet::default();
        let mut tokens = Vec::new();
        while let Some((production, index)) = pending.pop() {
            self.check_interrupt(self.failure_offset)?;
            if !seen.insert((production, index)) {
                continue;
            }
            match self.grammar.production(production).symbols.get(index) {
                Some(Symbol::Literal(text)) if !text.is_empty() => {
                    let token = Token::Literal(text);
                    if !tokens.contains(&token) {
                        tokens.push(token);
                    }
                }
                Some(Symbol::Nonterminal(symbol)) => {
                    let alternatives = &self.grammar.alternatives[symbol.0];
                    for &alternative in alternatives.iter().rev() {
                        if roles[alternative.0] == RecoveryRole::Literal {
                            let token = Token::CaseInsensitive(alternative);
                            if !tokens.contains(&token) {
                                tokens.push(token);
                            }
                        } else if !(reverse && roles[alternative.0] == RecoveryRole::Expandable) {
                            // The reference descends at position zero, also for end matchers.
                            pending.push((alternative, 0));
                        }
                    }
                    let nullable = alternatives.iter().any(|id| {
                        roles[id.0] == RecoveryRole::Layout
                            || (roles[id.0] == RecoveryRole::Expandable
                                && self.grammar.production(*id).symbols.is_empty())
                    });
                    if nullable {
                        if reverse {
                            if let Some(previous) = index.checked_sub(1) {
                                pending.push((production, previous));
                            }
                        } else {
                            pending.push((production, index + 1));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(tokens)
    }

    fn match_recovery_token(&self, token: Token<'_>, position: usize) -> Option<usize> {
        let mut input = self.source.characters()[position..].iter();
        let length = match token {
            Token::Literal(text) => {
                let mut length = 0;
                for ch in text.chars() {
                    if input.next() != Some(&ch) {
                        return None;
                    }
                    length += 1;
                }
                length
            }
            Token::CaseInsensitive(production) => {
                let symbols = &self.grammar.production(production).symbols;
                for symbol in symbols {
                    let Symbol::CharClass(ranges) = symbol else {
                        return None;
                    };
                    let ch = input.next()?;
                    if !ranges.iter().any(|(start, end)| start <= ch && ch <= end) {
                        return None;
                    }
                }
                symbols.len()
            }
        };
        (length > 0).then_some(position + length)
    }
}
