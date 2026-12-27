//! Execute bounded regex searches with capture-dependent transitions.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ExtensionKind {
    Backref(usize),
    Ahead(bool),
    Behind(bool),
}

#[derive(Clone, Debug)]
pub(super) enum Extension {
    Backref(usize),
    Look {
        nfa: NFA,
        positive: bool,
        behind: Option<(usize, usize)>,
    },
}

impl Extension {
    pub(super) fn memory_usage(&self) -> usize {
        match self {
            Self::Backref(_) => 0,
            Self::Look { nfa, .. } => nfa.memory_usage(),
        }
    }
}

/// Replace each extension with a capture marker. A lookaround body runs as
/// a separate anchored search on the original subject.
pub(super) fn extract(
    hir: Hir,
    kinds: &[ExtensionKind],
    extensions: &mut BTreeMap<usize, Extension>,
    span: Span,
) -> Result<Hir, MatchError> {
    Ok(match hir.into_kind() {
        HirKind::Capture(mut capture) => {
            if let Some(index) = capture
                .name
                .as_deref()
                .and_then(|name| name.strip_prefix("rascal_extension_"))
                .and_then(|index| index.parse::<usize>().ok())
            {
                let extension = match kinds[index] {
                    ExtensionKind::Backref(group) => Extension::Backref(group),
                    ExtensionKind::Ahead(positive) | ExtensionKind::Behind(positive) => {
                        let properties = capture.sub.properties();
                        if properties.explicit_captures_len() != 0 {
                            return Err(unsupported(span, "Captures and nested operators inside lookaround are not supported."));
                        }
                        let behind = if matches!(kinds[index], ExtensionKind::Behind(_)) {
                            let min = properties.minimum_len().unwrap_or(0);
                            let max = properties.maximum_len().ok_or_else(|| {
                                unsupported(span, "Lookbehind requires a bounded match length.")
                            })?;
                            Some((min, max))
                        } else {
                            None
                        };
                        Extension::Look {
                            nfa: compile_nfa(&capture.sub, span)?,
                            positive,
                            behind,
                        }
                    }
                };
                extensions.insert(capture.index as usize, extension);
                capture.sub = Box::new(Hir::empty());
            } else {
                capture.sub = Box::new(extract(*capture.sub, kinds, extensions, span)?);
            }
            Hir::capture(capture)
        }
        HirKind::Concat(parts) => Hir::concat(
            parts
                .into_iter()
                .map(|part| extract(part, kinds, extensions, span))
                .collect::<Result<_, _>>()?,
        ),
        HirKind::Alternation(parts) => Hir::alternation(
            parts
                .into_iter()
                .map(|part| extract(part, kinds, extensions, span))
                .collect::<Result<_, _>>()?,
        ),
        HirKind::Repetition(mut repetition) => {
            repetition.sub = Box::new(extract(*repetition.sub, kinds, extensions, span)?);
            Hir::repetition(repetition)
        }
        HirKind::Empty => Hir::empty(),
        HirKind::Literal(literal) => Hir::literal(literal.0),
        HirKind::Class(class) => Hir::class(class),
        HirKind::Look(look) => Hir::look(look),
    })
}

pub(super) struct Search<'a> {
    pub program: &'a Program,
    pub subject: &'a str,
    pub work: &'a mut usize,
    pub interrupt: &'a dyn Fn() -> bool,
    pub span: Span,
}

impl Search<'_> {
    fn step(&mut self) -> Result<(), MatchError> {
        *self.work += 1;
        if *self.work % 64 == 1 {
            poll(self.interrupt, self.span)?;
        }
        if *self.work > WORK_LIMIT {
            return Err(self.limit());
        }
        Ok(())
    }

    fn limit(&self) -> MatchError {
        error(
            self.span,
            "ResourceLimit",
            "The regex search exceeds its state or transition limit.",
        )
    }

    fn transition(
        &mut self,
        extension: &Extension,
        slots: &[Option<usize>],
        at: usize,
    ) -> Result<Option<usize>, MatchError> {
        let next = match extension {
            Extension::Backref(group) => {
                let Some(&(start, end)) = self.program.capture_slots.get(group - 1) else {
                    return Ok(None);
                };
                let (Some(start), Some(end)) = (slots[start], slots[end]) else {
                    return Ok(None);
                };
                let bytes = self.subject.as_bytes();
                let Some(expected) = bytes.get(start..end) else {
                    return Ok(None);
                };
                let Some(actual) = bytes.get(at..at + expected.len()) else {
                    return Ok(None);
                };
                for (left, right) in expected.chunks(64).zip(actual.chunks(64)) {
                    self.step()?;
                    let equal = if self.program.flags.insensitive {
                        left.eq_ignore_ascii_case(right)
                    } else {
                        left == right
                    };
                    if !equal {
                        return Ok(None);
                    }
                }
                Some(at + expected.len())
            }
            Extension::Look {
                nfa,
                positive,
                behind,
            } => {
                if !self.subject.is_char_boundary(at) {
                    return Ok(None);
                }
                let matched = if let Some((min, max)) = behind {
                    if *min > at {
                        false
                    } else {
                        let mut matched = false;
                        for start in (at.saturating_sub(*max)..=at - min).rev() {
                            self.step()?;
                            if self.subject.is_char_boundary(start)
                                && self.run(nfa, start, true, Some(at))?.is_some()
                            {
                                matched = true;
                                break;
                            }
                        }
                        matched
                    }
                } else {
                    self.run(nfa, at, true, None)?.is_some()
                };
                (matched == *positive).then_some(at)
            }
        };
        Ok(next)
    }

    pub(super) fn run(
        &mut self,
        nfa: &NFA,
        start: usize,
        anchored: bool,
        required_end: Option<usize>,
    ) -> Result<Option<Vec<Option<usize>>>, MatchError> {
        let mut slots = vec![None; nfa.group_info().slot_len()];
        let mut undo = Vec::new();
        let initial = if anchored {
            nfa.start_anchored()
        } else {
            nfa.start_unanchored()
        };
        let mut stack = vec![(initial, start, 0)];
        let mut visited = HashSet::new();
        let extended = !anchored && !self.program.extensions.is_empty();
        let bytes = self.subject.as_bytes();
        while let Some((state, at, restore)) = stack.pop() {
            self.step()?;
            if stack.len() > STACK_LIMIT || visited.len() > STATE_LIMIT || undo.len() > STACK_LIMIT
            {
                return Err(self.limit());
            }
            if required_end.is_some_and(|end| at > end) {
                continue;
            }
            while undo.len() > restore {
                let (slot, old) = undo.pop().unwrap();
                slots[slot] = old;
            }
            // Captures can change whether a backreference succeeds.
            if !extended && !visited.insert((state, at)) {
                continue;
            }
            let depth = undo.len();
            match nfa.state(state) {
                State::ByteRange { trans } => {
                    if bytes
                        .get(at)
                        .is_some_and(|b| trans.start <= *b && *b <= trans.end)
                    {
                        stack.push((trans.next, at + 1, depth));
                    }
                }
                State::Sparse(trans) => {
                    if let Some(next) = trans.matches(bytes, at) {
                        stack.push((next, at + 1, depth));
                    }
                }
                State::Dense(trans) => {
                    if let Some(next) = trans.matches(bytes, at) {
                        stack.push((next, at + 1, depth));
                    }
                }
                State::Look { look, next } => {
                    if self.program.assertion(*look, self.subject, at) {
                        stack.push((*next, at, depth));
                    }
                }
                State::Union { alternates } => {
                    stack.extend(alternates.iter().rev().map(|next| (*next, at, depth)));
                }
                State::BinaryUnion { alt1, alt2 } => {
                    stack.push((*alt2, at, depth));
                    stack.push((*alt1, at, depth));
                }
                State::Capture {
                    slot,
                    next,
                    group_index,
                    ..
                } => {
                    let index = slot.as_usize();
                    let extension = extended
                        .then(|| self.program.extensions.get(&group_index.as_usize()))
                        .flatten();
                    if let Some(extension) = extension {
                        let (open, _) = nfa
                            .group_info()
                            .slots(PatternID::ZERO, group_index.as_usize())
                            .unwrap();
                        let next_at = if index == open {
                            self.transition(extension, &slots, at)?
                        } else {
                            Some(at)
                        };
                        if let Some(next_at) = next_at {
                            stack.push((*next, next_at, depth));
                        }
                    } else {
                        undo.push((index, slots[index]));
                        slots[index] = Some(at);
                        stack.push((*next, at, undo.len()));
                    }
                }
                State::Fail => {}
                State::Match { .. } => {
                    if required_end.is_none_or(|end| at == end)
                        && slots[0].is_some_and(|start| self.subject.is_char_boundary(start))
                        && self.subject.is_char_boundary(at)
                    {
                        poll(self.interrupt, self.span)?;
                        return Ok(Some(slots));
                    }
                }
            }
        }
        poll(self.interrupt, self.span)?;
        Ok(None)
    }
}
