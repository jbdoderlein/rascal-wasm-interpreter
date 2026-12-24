use std::collections::{BTreeMap, BTreeSet};

use crate::{GrammarError, Production, ProductionId, Source, Span, Symbol};

/// A condition on one symbol occurrence.
/// Boundary classes match one Unicode scalar value. Exclusion matches the complete symbol text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Follow(Vec<(char, char)>),
    NotFollow(Vec<(char, char)>),
    Precede(Vec<(char, char)>),
    NotPrecede(Vec<(char, char)>),
    Exclude(String),
    ExcludeClass(Vec<(char, char)>),
    ExcludeKeywords {
        name: String,
        words: Vec<String>,
    },
    /// Forbid child productions with this label. Preparation uses nesting contexts.
    Except(String),
    FollowText(String),
    NotFollowText(String),
    PrecedeText(String),
    NotPrecedeText(String),
    FollowInsensitive(String),
    NotFollowInsensitive(String),
    PrecedeInsensitive(String),
    NotPrecedeInsensitive(String),
    ExcludeInsensitive(String),
    BeginLine,
    AtColumn(usize),
    EndLine,
}

impl Condition {
    pub(crate) fn ranges(&self) -> &[(char, char)] {
        match self {
            Self::Follow(ranges)
            | Self::NotFollow(ranges)
            | Self::Precede(ranges)
            | Self::NotPrecede(ranges)
            | Self::ExcludeClass(ranges) => ranges,
            Self::Except(_)
            | Self::ExcludeKeywords { .. }
            | Self::Exclude(_)
            | Self::FollowText(_)
            | Self::NotFollowText(_)
            | Self::PrecedeText(_)
            | Self::NotPrecedeText(_)
            | Self::FollowInsensitive(_)
            | Self::NotFollowInsensitive(_)
            | Self::PrecedeInsensitive(_)
            | Self::NotPrecedeInsensitive(_)
            | Self::ExcludeInsensitive(_)
            | Self::BeginLine
            | Self::AtColumn(_)
            | Self::EndLine => &[],
        }
    }

    pub(crate) fn is_enter(&self) -> bool {
        matches!(
            self,
            Self::Precede(_)
                | Self::NotPrecede(_)
                | Self::PrecedeText(_)
                | Self::NotPrecedeText(_)
                | Self::PrecedeInsensitive(_)
                | Self::NotPrecedeInsensitive(_)
                | Self::BeginLine
                | Self::AtColumn(_)
        )
    }

    pub(crate) fn allows(&self, source: &Source, span: Span) -> bool {
        // Literals.rsc folds ASCII letters when it generates these filters.
        let matches_insensitive = |input: &[char], text: &str| {
            input.len() == text.chars().count()
                && input
                    .iter()
                    .zip(text.chars())
                    .all(|(a, b)| a.eq_ignore_ascii_case(&b))
        };
        let in_class = |offset: Option<usize>, ranges: &[(char, char)]| {
            offset
                .and_then(|offset| source.characters().get(offset))
                .is_some_and(|character| {
                    ranges
                        .iter()
                        .any(|(first, last)| first <= character && character <= last)
                })
        };
        match self {
            Self::Follow(ranges) => in_class(Some(span.end), ranges),
            Self::NotFollow(ranges) => !in_class(Some(span.end), ranges),
            Self::Precede(ranges) => in_class(span.start.checked_sub(1), ranges),
            Self::NotPrecede(ranges) => !in_class(span.start.checked_sub(1), ranges),
            Self::ExcludeKeywords { words, .. } => !words
                .iter()
                .any(|text| source.slice(span) == Some(text.as_str())),
            Self::Exclude(text) => source.slice(span) != Some(text.as_str()),
            Self::ExcludeClass(ranges) => {
                span.end.checked_sub(span.start) != Some(1) || !in_class(Some(span.start), ranges)
            }
            Self::FollowText(text) => source.characters()[span.end..]
                .iter()
                .copied()
                .take(text.chars().count())
                .eq(text.chars()),
            Self::NotFollowText(text) => !source.characters()[span.end..]
                .iter()
                .copied()
                .take(text.chars().count())
                .eq(text.chars()),
            Self::PrecedeText(text) => source.characters()[..span.start]
                .iter()
                .rev()
                .copied()
                .take(text.chars().count())
                .eq(text.chars().rev()),
            Self::NotPrecedeText(text) => !source.characters()[..span.start]
                .iter()
                .rev()
                .copied()
                .take(text.chars().count())
                .eq(text.chars().rev()),
            Self::FollowInsensitive(text) | Self::NotFollowInsensitive(text) => {
                let matched = source.characters()[span.end..]
                    .get(..text.chars().count())
                    .is_some_and(|input| matches_insensitive(input, text));
                matched == matches!(self, Self::FollowInsensitive(_))
            }
            Self::PrecedeInsensitive(text) | Self::NotPrecedeInsensitive(text) => {
                let matched = span
                    .start
                    .checked_sub(text.chars().count())
                    .is_some_and(|start| {
                        matches_insensitive(&source.characters()[start..span.start], text)
                    });
                matched == matches!(self, Self::PrecedeInsensitive(_))
            }
            Self::ExcludeInsensitive(text) => {
                !matches_insensitive(&source.characters()[span.start..span.end], text)
            }
            Self::Except(_) => unreachable!("Label exclusions use nesting contexts."),
            Self::BeginLine => source.position(span.start).is_some_and(|p| p.column == 0),
            Self::AtColumn(column) => source
                .position(span.start)
                .is_some_and(|p| p.column == *column),
            Self::EndLine => source
                .characters()
                .get(span.end)
                .is_none_or(|c| *c == '\n' || *c == '\r'),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Associativity {
    Left,
    Right,
    NonAssoc,
}

type Relation = BTreeSet<(ProductionId, ProductionId)>;

pub(crate) struct Nesting {
    pub contexts: Vec<Vec<usize>>,
    pub forbidden: Vec<Vec<ProductionId>>,
}

// Reference: grammar/definition/Priorities.rsc, doNotNest.
// This prepares flat production groups, not a Rascal syntax AST or modular priority references.
fn related(relation: &Relation, id: ProductionId) -> impl Iterator<Item = ProductionId> + '_ {
    relation
        .range((id, ProductionId(0))..=(id, ProductionId(usize::MAX)))
        .map(|(_, other)| *other)
}
pub(crate) fn prepare_nesting(
    productions: &[Production],
    explicit: &[(ProductionId, usize, ProductionId)],
    priorities: &[(ProductionId, ProductionId)],
    groups: &[(Associativity, Vec<ProductionId>)],
) -> Result<Nesting, GrammarError> {
    let mut blocked: Vec<Vec<BTreeSet<ProductionId>>> = productions
        .iter()
        .map(|production| vec![BTreeSet::new(); production.symbols.len()])
        .collect();
    for &(parent, position, child) in explicit {
        let parent_rule = production(productions, parent)?;
        let child_rule = production(productions, child)?;
        match parent_rule.symbols.get(position) {
            Some(Symbol::Nonterminal(symbol)) if *symbol == child_rule.head => {}
            Some(_) => return Err(GrammarError::InvalidNesting),
            None => {
                return Err(GrammarError::InvalidPosition {
                    production: parent,
                    position,
                })
            }
        }
        blocked[parent.0][position].insert(child);
    }
    let mut prios = Relation::new();
    for &(higher, lower) in priorities {
        same_head(productions, higher, lower)?;
        prios.insert((higher, lower));
    }
    let (mut lefts, mut rights, mut nons) = (Relation::new(), Relation::new(), Relation::new());
    for (associativity, group) in groups {
        for &id in group {
            production(productions, id)?;
        }
        for &parent in group {
            for &child in group {
                same_head(productions, parent, child)?;
                match associativity {
                    Associativity::Left => &mut lefts,
                    Associativity::Right => &mut rights,
                    Associativity::NonAssoc => &mut nons,
                }
                .insert((parent, child));
            }
        }
    }
    close(&mut lefts);
    close(&mut rights);
    close(&mut nons);
    if !lefts.is_disjoint(&rights) {
        return Err(GrammarError::ConflictingAssociativity);
    }
    let groups: Relation = lefts.iter().chain(&rights).chain(&nons).copied().collect();
    loop {
        let before = prios.len();
        let mut extra = Vec::new();
        for &(a, b) in &prios {
            // A group relates each pair in both directions.
            extra.extend(related(&groups, b).map(|d| (a, d)));
            extra.extend(related(&groups, a).map(|c| (c, b)));
        }
        prios.extend(extra);
        close(&mut prios);
        if prios.len() == before {
            break;
        }
    }
    if prios.iter().any(|(a, b)| a == b) {
        return Err(GrammarError::CyclicPriority);
    }
    for (relation, left, right) in [
        (&prios, true, true),
        (&lefts, false, true),
        (&rights, true, false),
        (&nons, true, true),
    ] {
        for &(parent, child) in relation {
            let parent_rule = &productions[parent.0];
            let child_rule = &productions[child.0];
            let parent_last = parent_rule.symbols.len().checked_sub(1);
            let child_last = child_rule.symbols.len().checked_sub(1);
            let recursive = |rule: &Production, position: Option<usize>| {
                position.and_then(|position| rule.symbols.get(position))
                    == Some(&Symbol::Nonterminal(rule.head))
            };
            if left && recursive(parent_rule, Some(0)) && recursive(child_rule, child_last) {
                blocked[parent.0][0].insert(child);
            }
            if right && recursive(parent_rule, parent_last) && recursive(child_rule, Some(0)) {
                blocked[parent.0][parent_last.unwrap()].insert(child);
            }
        }
    }
    let mut forbidden = vec![Vec::new()];
    let mut interned = BTreeMap::from([(Vec::new(), 0)]);
    let contexts = blocked
        .into_iter()
        .map(|positions| {
            positions
                .into_iter()
                .map(|set| {
                    let set: Vec<_> = set.into_iter().collect();
                    *interned.entry(set.clone()).or_insert_with(|| {
                        let id = forbidden.len();
                        forbidden.push(set);
                        id
                    })
                })
                .collect()
        })
        .collect();
    Ok(Nesting {
        contexts,
        forbidden,
    })
}

fn production(productions: &[Production], id: ProductionId) -> Result<&Production, GrammarError> {
    productions
        .get(id.0)
        .ok_or(GrammarError::InvalidProduction(id))
}

fn same_head(
    productions: &[Production],
    a: ProductionId,
    b: ProductionId,
) -> Result<(), GrammarError> {
    if production(productions, a)?.head != production(productions, b)?.head {
        return Err(GrammarError::MixedRelationHeads);
    }
    Ok(())
}

/// Make the relation transitive. Search the successors of each parent once.
fn close(relation: &mut Relation) {
    let mut successors: BTreeMap<ProductionId, Vec<ProductionId>> = BTreeMap::new();
    for &(parent, child) in relation.iter() {
        successors.entry(parent).or_default().push(child);
    }
    for (&parent, children) in &successors {
        let mut pending = children.clone();
        while let Some(child) = pending.pop() {
            for &next in successors.get(&child).into_iter().flatten() {
                if relation.insert((parent, next)) {
                    pending.push(next);
                }
            }
        }
    }
}
