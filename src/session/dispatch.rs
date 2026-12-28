//! Selection of the alternatives of an overloaded function by its first argument.
//!
//! Source: AbstractPatternDispatchedFunction selects by the constructor name, and
//! ConcretePatternDispatchedFunction selects by the production. An alternative that this
//! selection keeps can still reject the arguments.
use super::functions::{pattern_has_constructor, Subject};
use super::*;
use crate::command::PatternKind;
use crate::hash::FastMap;
use std::sync::Weak;

/// The priority and the index of an alternative. The calls follow this order.
/// Constructor-dispatched alternatives precede other primary alternatives.
pub(super) type Choice = (u32, u32);

fn priority(f: &FunctionCandidate) -> u32 {
    const DEFAULT: u32 = 1 << 31;
    let constructor = f
        .parameters
        .iter()
        .position(|p| pattern_has_constructor(&p.pattern));
    let position = constructor.map_or(DEFAULT - 1, |position| position as u32);
    position | if f.is_default { DEFAULT } else { 0 }
}

/// A smaller set of alternatives has no index. Such sets are often new for each call.
const INDEXED: usize = 5;
/// The index starts again when it has this number of sets.
const SETS: usize = 256;

/// The parts of the arguments that select the alternatives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// The hash of the production of a tree, and if the tree has no arguments.
    Tree(u64, bool),
    Constructor(crate::name::Name),
    NoConstructor,
    Unknown,
}
/// The possible alternatives of one overloaded function for the calls in one module.
///
/// The address of the alternatives identifies the function. The weak reference keeps the
/// address, and a writer moves the alternatives. A production of a pattern depends on the
/// declarations, and on the type tables of the session if the pattern is in the module of
/// the call. A change of the declarations removes all entries (`Resolutions::current`).
/// `tables` finds a change of the type tables.
#[derive(Debug)]
pub(crate) struct Dispatch {
    _alternatives: Weak<Vec<FunctionCandidate>>,
    tables: super::concrete::TypeTables,
    choices: FastMap<(Key, usize), Choices>,
}
#[derive(Debug)]
struct Choices {
    /// Two productions can have one hash.
    production: Option<Value>,
    list: Arc<[Choice]>,
}

/// The alternatives of one call, and the parts of the arguments that select from them.
pub(super) struct Selection<'a> {
    alternatives: &'a Shared<Vec<FunctionCandidate>>,
    args: &'a [TypedValue],
    subject: Subject<'a>,
    /// The production of the first argument and its hash.
    production: Option<(&'a Value, u64)>,
    /// The module of the call. None: the REPL scope.
    module: Option<usize>,
    /// The place in the index. None: the call does not use the index.
    key: Option<(Key, usize)>,
}
impl Selection<'_> {
    fn address(&self) -> (usize, Option<usize>) {
        let address = std::ptr::from_ref::<Vec<_>>(self.alternatives).addr();
        (address, self.module)
    }
    /// False: the first pattern has another constructor name. See also `different_production`.
    pub(super) fn is_possible(&self, f: &FunctionCandidate) -> bool {
        f.parameters
            .first()
            .is_none_or(|formal| formal.varargs || !self.subject.differs(&formal.pattern))
    }
}

impl Evaluator<'_> {
    #[inline]
    pub(super) fn selection<'a>(
        &self,
        alternatives: &'a Shared<Vec<FunctionCandidate>>,
        args: &'a [TypedValue],
    ) -> Selection<'a> {
        let first = args.first().map(|argument| &argument.value);
        let subject = first.map_or(Subject::Unknown, Subject::of);
        let tree = first.and_then(super::concrete::tree_application);
        let production =
            tree.map(|(production, _)| (production, crate::entries::hash_of(production)));
        let key = match (&subject, tree, production) {
            _ if alternatives.len() < INDEXED => None,
            (_, Some((_, arguments)), Some((_, hash))) => {
                Some(Key::Tree(hash, arguments.is_empty()))
            }
            (Subject::Data(name), ..) => Some(Key::Constructor(*name)),
            (Subject::NoConstructor, ..) => Some(Key::NoConstructor),
            (Subject::Unknown, ..) => Some(Key::Unknown),
            // The names of nodes have no limit.
            (Subject::Node(_), ..) => None,
        };
        Selection {
            alternatives,
            args,
            subject,
            production,
            module: self.module_scope().filter(|_| !self.repl_scope()),
            key: key.map(|key| (key, args.len())),
        }
    }
    pub(super) fn choices(&self, selection: &Selection) -> Vec<Choice> {
        let mut choices: Vec<_> = (0..)
            .zip(selection.alternatives.iter())
            .filter(|(_, f)| {
                selection.is_possible(f)
                    && (selection.key.is_none() || accepts_shape(f, selection.args))
            })
            .map(|(index, f)| (priority(f), index))
            .collect();
        // The index of an alternative makes this order stable.
        if !choices.is_sorted() {
            choices.sort_unstable();
        }
        if let Some(key) = selection.key {
            self.keep_choices(selection, key, &choices);
        }
        choices
    }
    #[inline]
    pub(super) fn known_choices(&self, selection: &Selection) -> Option<Arc<[Choice]>> {
        self.find_choices(selection, selection.key?)
    }
    fn find_choices(&self, selection: &Selection, key: (Key, usize)) -> Option<Arc<[Choice]>> {
        let scopes = &self.session.scopes;
        let mut resolved = scopes.resolved.borrow_mut();
        let dispatch = resolved
            .current(scopes.declarations())
            .dispatch
            .get(&selection.address())
            .filter(|dispatch| dispatch.tables.are_current(self.session))?;
        let choices = dispatch.choices.get(&key)?;
        let same = match (&choices.production, selection.production) {
            (Some(known), Some((production, _))) => known.equal(production) == Ok(true),
            (known, production) => known.is_none() && production.is_none(),
        };
        same.then(|| choices.list.clone())
    }
    fn keep_choices(&self, selection: &Selection, key: (Key, usize), list: &[Choice]) {
        let scopes = &self.session.scopes;
        let mut resolved = scopes.resolved.borrow_mut();
        let sets = &mut resolved.current(scopes.declarations()).dispatch;
        let address = selection.address();
        if sets
            .get(&address)
            .is_none_or(|dispatch| !dispatch.tables.are_current(self.session))
        {
            if sets.len() == SETS {
                sets.clear();
            }
            let dispatch = Dispatch {
                _alternatives: selection.alternatives.downgrade(),
                tables: super::concrete::TypeTables::of(self.session),
                choices: FastMap::default(),
            };
            sets.insert(address, dispatch);
        }
        let production = selection
            .production
            .map(|(production, _)| production.clone());
        if let Some(dispatch) = sets.get_mut(&address) {
            let list = list.into();
            dispatch.choices.insert(key, Choices { production, list });
        }
    }
    /// Remove the alternatives with another production from the index. The first call of a
    /// function does not know the productions of all patterns.
    #[inline(never)]
    pub(super) fn select_again(&self, selection: &Selection) {
        let Some(key) = selection.key else {
            return;
        };
        if let Some(list) = self.find_choices(selection, key) {
            let list = list
                .iter()
                .filter(|(_, index)| {
                    let f = &selection.alternatives[*index as usize];
                    !self.different_production(f, selection)
                })
                .copied()
                .collect::<Vec<_>>();
            self.keep_choices(selection, key, &list);
        }
    }
    /// Tell if the first pattern has another production than the argument. An
    /// unknown production gives `false`, and the matcher then decides.
    /// Source: ConcretePatternDispatchedFunction.call.
    #[inline]
    pub(super) fn different_production(
        &self,
        f: &FunctionCandidate,
        selection: &Selection,
    ) -> bool {
        selection
            .production
            .is_some_and(|(_, actual)| self.differs_from(f, selection, actual))
    }
    fn differs_from(&self, f: &FunctionCandidate, selection: &Selection, actual: u64) -> bool {
        !f.unresolved_import_order
            && f.parameters.first().is_some_and(|formal| {
                !formal.varargs
                    && matches!(
                        super::functions::case_pattern(&formal.pattern).kind,
                        PatternKind::Concrete(..)
                    )
                    && self
                        .known_production(&formal.pattern, f.environment, selection.module)
                        .is_some_and(|expected| expected != actual)
            })
    }
}
/// False: the function does not have this number of parameters, or the first parameter has a
/// syntax type that the tree does not have. The type of a tree depends only on its production,
/// and on the presence of arguments.
fn accepts_shape(f: &FunctionCandidate, args: &[TypedValue]) -> bool {
    if f.parameters.last().is_some_and(|p| p.varargs) {
        return true;
    }
    if f.parameters.len() != args.len() {
        return false;
    }
    let (Some(formal), Some(actual)) = (f.parameters.first(), args.first()) else {
        return true;
    };
    let ty = &f.parameter_types[0];
    !matches!(formal.pattern.kind, PatternKind::Typed(..))
        || !matches!(ty.unlabel(), Type::Syntax(_))
        || matches!(f.body, FunctionBody::Constructor(_))
        || super::concrete::tree_application(&actual.value).is_none()
        || actual.value.matches(ty)
}
