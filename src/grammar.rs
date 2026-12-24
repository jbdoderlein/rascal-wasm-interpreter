use std::collections::HashMap;
use std::fmt;

use crate::restrictions::{prepare_nesting, Associativity, Condition};

/// An identifier local to one grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Nonterminal(pub(crate) usize);

/// An identifier local to one grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProductionId(pub(crate) usize);

/// One symbol in a production. Layout must occur explicitly in the grammar.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Symbol {
    Nonterminal(Nonterminal),
    Literal(String),
    CharClass(Vec<(char, char)>),
}

impl Symbol {
    pub fn literal(text: impl Into<String>) -> Self {
        Self::Literal(text.into())
    }
}

impl From<Nonterminal> for Symbol {
    fn from(symbol: Nonterminal) -> Self {
        Self::Nonterminal(symbol)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Production {
    pub head: Nonterminal,
    pub label: String,
    pub symbols: Vec<Symbol>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrammarError {
    InvalidStart,
    InvalidProduction(ProductionId),
    InvalidPosition {
        production: ProductionId,
        position: usize,
    },
    InvalidNesting,
    MixedRelationHeads,
    CyclicPriority,
    ConflictingAssociativity,
    UnknownNonterminal,
    MissingProduction(String),
    ReversedCharacterRange(char, char),
}

impl fmt::Display for GrammarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProduction(id) => write!(f, "Production {id:?} does not exist."),
            Self::InvalidPosition {
                production,
                position,
            } => write!(
                f,
                "Production {production:?} has no symbol at position {position}."
            ),
            Self::InvalidNesting => write!(
                f,
                "The forbidden production does not define the child nonterminal."
            ),
            Self::MixedRelationHeads => {
                write!(f, "Related productions must define the same nonterminal.")
            }
            Self::CyclicPriority => write!(f, "The priority relation contains a cycle."),
            Self::ConflictingAssociativity => write!(
                f,
                "The same production relation is both left and right associative."
            ),
            Self::InvalidStart => write!(f, "The start symbol does not belong to this grammar."),
            Self::UnknownNonterminal => write!(f, "A production refers to an unknown nonterminal."),
            Self::MissingProduction(name) => write!(f, "Nonterminal {name:?} has no production."),
            Self::ReversedCharacterRange(start, end) => {
                write!(f, "Character range {start:?}..{end:?} is reversed.")
            }
        }
    }
}

impl std::error::Error for GrammarError {}

/// Prepare grammar data without source generation or an external lexer.
#[derive(Default)]
pub struct GrammarBuilder {
    names: Vec<String>,
    interned: HashMap<String, Nonterminal>,
    productions: Vec<Production>,
    conditions: Vec<(ProductionId, usize, Condition)>,
    nesting: Vec<(ProductionId, usize, ProductionId)>,
    priorities: Vec<(ProductionId, ProductionId)>,
    groups: Vec<(Associativity, Vec<ProductionId>)>,
}

impl GrammarBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reuse the identifier when the name already exists.
    pub fn nonterminal(&mut self, name: impl Into<String>) -> Nonterminal {
        let name = name.into();
        if let Some(symbol) = self.interned.get(&name) {
            return *symbol;
        }
        let symbol = Nonterminal(self.names.len());
        self.names.push(name.clone());
        self.interned.insert(name, symbol);
        symbol
    }

    /// An empty symbol sequence denotes epsilon. Distinct productions retain distinct identities.
    pub fn production(
        &mut self,
        head: Nonterminal,
        label: impl Into<String>,
        symbols: Vec<Symbol>,
    ) -> ProductionId {
        let id = ProductionId(self.productions.len());
        self.productions.push(Production {
            head,
            label: label.into(),
            symbols,
        });
        id
    }

    /// Apply a condition to one symbol occurrence.
    pub fn condition(&mut self, production: ProductionId, position: usize, condition: Condition) {
        self.conditions.push((production, position, condition));
    }

    /// Forbid an immediate child production at the selected nonterminal occurrence.
    pub fn disallow_child(&mut self, parent: ProductionId, position: usize, child: ProductionId) {
        self.nesting.push((parent, position, child));
    }

    /// Declare higher binding strength. Preparation closes the relation transitively.
    pub fn priority(&mut self, higher: ProductionId, lower: ProductionId) {
        self.priorities.push((higher, lower));
    }

    /// Set associativity within a flat group of productions.
    pub fn associativity(&mut self, associativity: Associativity, productions: &[ProductionId]) {
        self.groups.push((associativity, productions.to_vec()));
    }

    pub fn build(mut self, start: Nonterminal) -> Result<Grammar, GrammarError> {
        if start.0 >= self.names.len() {
            return Err(GrammarError::InvalidStart);
        }
        let mut alternatives = vec![Vec::new(); self.names.len()];
        for (index, production) in self.productions.iter().enumerate() {
            if production.head.0 >= self.names.len() {
                return Err(GrammarError::UnknownNonterminal);
            }
            for symbol in &production.symbols {
                match symbol {
                    Symbol::Nonterminal(id) if id.0 >= self.names.len() => {
                        return Err(GrammarError::UnknownNonterminal);
                    }
                    Symbol::CharClass(ranges) => {
                        for &(start, end) in ranges {
                            if start > end {
                                return Err(GrammarError::ReversedCharacterRange(start, end));
                            }
                        }
                    }
                    _ => {}
                }
            }
            alternatives[production.head.0].push(ProductionId(index));
        }
        for (index, rules) in alternatives.iter().enumerate() {
            if rules.is_empty() {
                return Err(GrammarError::MissingProduction(self.names[index].clone()));
            }
        }
        let mut conditions: Vec<Vec<Vec<Condition>>> = self
            .productions
            .iter()
            .map(|production| vec![Vec::new(); production.symbols.len()])
            .collect();
        for (id, position, condition) in self.conditions {
            let positions = conditions
                .get_mut(id.0)
                .ok_or(GrammarError::InvalidProduction(id))?;
            let target = positions
                .get_mut(position)
                .ok_or(GrammarError::InvalidPosition {
                    production: id,
                    position,
                })?;
            for &(first, last) in condition.ranges() {
                if first > last {
                    return Err(GrammarError::ReversedCharacterRange(first, last));
                }
            }
            if let Condition::Except(label) = &condition {
                let Symbol::Nonterminal(head) = self.productions[id.0].symbols[position] else {
                    return Err(GrammarError::InvalidNesting);
                };
                for (index, child) in self.productions.iter().enumerate() {
                    if child.head == head && child.label == *label {
                        self.nesting.push((id, position, ProductionId(index)));
                    }
                }
                continue;
            }
            if !target.contains(&condition) {
                target.push(condition);
            }
        }
        let nesting = prepare_nesting(
            &self.productions,
            &self.nesting,
            &self.priorities,
            &self.groups,
        )?;
        Ok(Grammar {
            conditions,
            contexts: nesting.contexts,
            forbidden: nesting.forbidden,
            names: self.names,
            productions: self.productions,
            alternatives,
            start,
        })
    }
}

/// Immutable runtime grammar data. Identifiers must not cross grammar instances.
#[derive(Debug)]
pub struct Grammar {
    pub(crate) names: Vec<String>,
    pub(crate) productions: Vec<Production>,
    pub(crate) alternatives: Vec<Vec<ProductionId>>,
    pub(crate) start: Nonterminal,
    pub(crate) conditions: Vec<Vec<Vec<Condition>>>,
    pub(crate) contexts: Vec<Vec<usize>>,
    pub(crate) forbidden: Vec<Vec<ProductionId>>,
}

impl Grammar {
    /// Add an alternative that is one literal, without a priority or a condition.
    pub(crate) fn push_literal(&mut self, head: Nonterminal, text: String) -> ProductionId {
        let id = ProductionId(self.productions.len());
        self.productions.push(Production {
            head,
            label: String::new(),
            symbols: vec![Symbol::Literal(text)],
        });
        self.alternatives[head.0].push(id);
        self.conditions.push(vec![Vec::new()]);
        self.contexts.push(vec![0]);
        id
    }
    /// Remove the production that was added last.
    pub(crate) fn pop_literal(&mut self) {
        let production = self.productions.pop().expect("A production was added.");
        self.alternatives[production.head.0].pop();
        self.conditions.pop();
        self.contexts.pop();
    }
    pub fn name(&self, symbol: Nonterminal) -> &str {
        &self.names[symbol.0]
    }

    pub fn production(&self, id: ProductionId) -> &Production {
        &self.productions[id.0]
    }
}
