//! Compiled functions, and the operations that only compiled code needs.
//!
//! `src/compiler` writes Rust code for Rascal functions. The build links that code
//! (see `build.rs`). A module uses it if the module text is the text that was compiled.
//! Compiled code keeps local variables in Rust variables, and calls the evaluator for the
//! semantics of each operation. An assignment to a part of a value gives the evaluator the
//! syntax node of its target, and copies of the local variables in a temporary scope.
#![cfg_attr(not(compiled_modules), allow(dead_code))] // Only compiled code uses the operations.
use super::patterns::{
    dynamic_matches, literal_matches, pin_matches, MatchBindings, MatchError, Matcher,
};
use super::patterns::{ResolvedPattern, ResolvedPatternKind as R};
use super::traversal::VisitResult;
use super::*;
use crate::command::{Assignable, Pattern, VisitCase};
#[cfg(not(feature = "standalone"))]
use crate::compiler::walk;
use crate::compiler::walk::Node;
use crate::entries::{Elements, Entries};
use std::ops::Range;
use std::sync::OnceLock;

pub(super) type CompiledResult = Result<Option<TypedValue>, ExecutionError>;

/// The compiled functions of one module text.
pub(crate) struct CompiledModule {
    pub length: usize,
    /// The MD5 hash of the module text.
    pub hash: u128,
    pub functions: &'static [CompiledFunction],
    /// The initial values. Only a standalone program has them.
    pub values: &'static [CompiledValue],
}
/// An expression that the evaluator runs in the interpreter: the initial value of a module
/// variable or a keyword, or a part of an assignment target or a pattern.
pub(crate) struct CompiledValue {
    pub start: usize,
    pub end: usize,
    run: for<'a, 'b> fn(&'a mut Evaluator<'b>, &Expr) -> CompiledResult,
}
/// `None` from `run` rejects the call. Then the next alternative gets the arguments.
pub(crate) struct CompiledFunction {
    pub start: usize,
    pub end: usize,
    pub assumptions: Assumptions,
    run: for<'a, 'b> fn(&'a mut Evaluator<'b>, &Function, &[TypedValue], &Call) -> CompiledResult,
}
/// A resolved callee. A call of functions does not need a copy of their type.
enum Callee {
    Functions(Shared<Vec<FunctionCandidate>>),
    Value(TypedValue),
}
impl From<&TypedValue> for Callee {
    fn from(value: &TypedValue) -> Self {
        match &value.value {
            // `call_with_keywords` rejects a function in a variable of type `value`.
            Value::Function(functions) if !matches!(value.ty.unlabel(), Type::Value) => {
                Self::Functions(functions.clone())
            }
            _ => Self::Value(value.clone()),
        }
    }
}
/// The parts of a call that only a function with keyword parameters reads.
pub(super) struct Call<'a> {
    pub keywords: &'a crate::VecMap<TypedValue>,
    pub source: &'a Source,
    pub span: Span,
}
/// A module that extends the compiled module can add names to the environment. The
/// compiled code is correct only if these conditions are true. If one is false, the
/// evaluator interprets the function.
pub(crate) struct Assumptions {
    /// The environment has no variable with one of these names.
    pub no_variable: &'static [&'static str],
    /// The environment has no variable or function with one of these names.
    pub no_name: &'static [&'static str],
    pub names: OnceLock<[Vec<Ident>; 2]>,
}
impl std::fmt::Debug for CompiledFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "compiled {}..{}", self.start, self.end)
    }
}
impl std::fmt::Debug for CompiledModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "compiled {:032x}", self.hash)
    }
}

/// The code of the default `formatter` in `Content`. Its body is `fail`, so it rejects each call.
pub(super) static FORMATTER: CompiledFunction = CompiledFunction {
    start: 0,
    end: 0,
    assumptions: Assumptions {
        no_variable: &[],
        no_name: &[],
        names: OnceLock::new(),
    },
    run: |_, _, _, _| Ok(None),
};

pub(super) fn find(source: &Source, span: Span) -> Option<&'static CompiledFunction> {
    let module = find_module(source)?;
    let at = module
        .functions
        .binary_search_by_key(&(span.start, span.end), |f| (f.start, f.end));
    at.ok().map(|at| &module.functions[at])
}
fn find_module(source: &Source) -> Option<&'static CompiledModule> {
    *source.compiled.get_or_init(|| {
        let text = source.text();
        let mut modules = generated::MODULES.iter().filter(|m| m.length == text.len());
        let first = modules.next()?;
        let hash = text_hash(text);
        std::iter::once(first)
            .chain(modules)
            .find(|m| m.hash == hash)
    })
}
/// The compiled module at a position in the generated table.
pub(crate) fn module(at: usize) -> &'static CompiledModule {
    &generated::MODULES[at]
}
pub(crate) fn text_hash(text: &str) -> u128 {
    use md5::{Digest, Md5};
    u128::from_be_bytes(Md5::digest(text).into())
}

/// Visit the syntax nodes of a function in a fixed order.
type NodeWalk<'a> = &'a dyn Fn(&mut dyn FnMut(Node));
/// The names and the syntax nodes that the compiled code of one function uses.
pub(crate) struct Constants {
    names: &'static [&'static str],
    /// Positions in the order of `walk::function_nodes`.
    nodes: &'static [usize],
    ready: OnceLock<Ready>,
}
#[derive(Debug)]
pub(crate) struct Ready {
    names: Vec<Ident>,
    nodes: Vec<Owned>,
}
/// The constants of a standalone program. An executable has one program.
#[cfg(feature = "standalone")]
static CONSTANTS: OnceLock<Vec<Ready>> = OnceLock::new();
#[cfg(feature = "standalone")]
pub(super) fn set_constants(constants: Vec<Ready>) {
    // An application that starts again after an error has the same constants.
    let _ = CONSTANTS.set(constants);
}
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // Each node lives in the static table of a function.
enum Owned {
    Expr(Expr),
    Stmt(Stmt),
    Pattern(Pattern),
    Target(Assignable),
}
impl Constants {
    const fn new(names: &'static [&'static str], nodes: &'static [usize]) -> Self {
        Self {
            names,
            nodes,
            ready: OnceLock::new(),
        }
    }
    #[cfg(not(feature = "standalone"))]
    fn of(&self, f: &Function) -> &Ready {
        self.collect(&|visit| walk::function_nodes(&f.guard, &f.body, visit))
    }
    /// The image of a standalone program contains the constants. `nodes` has their position.
    #[cfg(feature = "standalone")]
    fn of<T>(&self, _: &T) -> &Ready {
        &CONSTANTS.get().expect("The image is loaded.")[self.nodes[0]]
    }
    #[cfg(not(feature = "standalone"))]
    fn collect(&self, walk: NodeWalk) -> &Ready {
        self.ready.get_or_init(|| {
            let names = self.names.iter().map(|name| (*name).into()).collect();
            Ready::new(names, self.nodes, walk)
        })
    }
}
crate::image::record!(Ready { names, nodes });
crate::image::variants!(Owned { 0 Expr(a), 1 Stmt(a), 2 Pattern(a), 3 Target(a) });
impl Ready {
    /// `positions`: the necessary nodes, in the order of `walk`.
    pub(crate) fn new(names: Vec<Ident>, positions: &[usize], walk: NodeWalk) -> Self {
        let mut nodes = Vec::new();
        let mut at = 0;
        walk(&mut |node| {
            if positions.get(nodes.len()) == Some(&at) {
                nodes.push(match node {
                    Node::Expr(e) => Owned::Expr(e.clone()),
                    Node::Stmt(s) => Owned::Stmt(s.clone()),
                    Node::Pattern(p) => Owned::Pattern(p.clone()),
                    Node::Target(t) => Owned::Target(t.clone()),
                });
            }
            at += 1;
        });
        let found = nodes.len();
        assert_eq!(found, positions.len(), "The text and the code agree.");
        Self { names, nodes }
    }
    fn name(&self, at: usize) -> Ident {
        self.names[at]
    }
    fn expr(&self, at: usize) -> &Expr {
        let Owned::Expr(e) = &self.nodes[at] else {
            unreachable!()
        };
        e
    }
    fn stmt(&self, at: usize) -> &Stmt {
        let Owned::Stmt(s) = &self.nodes[at] else {
            unreachable!()
        };
        s
    }
    fn pattern(&self, at: usize) -> &Pattern {
        let Owned::Pattern(p) = &self.nodes[at] else {
            unreachable!()
        };
        p
    }
    fn target(&self, at: usize) -> &Assignable {
        let Owned::Target(t) = &self.nodes[at] else {
            unreachable!()
        };
        t
    }
}

const fn s(start: usize, end: usize) -> Span {
    Span { start, end }
}
fn int(value: Integer) -> TypedValue {
    TypedValue {
        value: Value::Integer(value),
        ty: Type::Int,
    }
}
fn boolean(value: bool) -> TypedValue {
    TypedValue {
        value: Value::Boolean(value),
        ty: Type::Bool,
    }
}
fn string(value: String) -> TypedValue {
    TypedValue {
        value: Value::String(value),
        ty: Type::Str,
    }
}
fn void() -> TypedValue {
    TypedValue {
        value: Value::Void,
        ty: Type::Void,
    }
}
fn unset(ty: Type) -> TypedValue {
    TypedValue {
        value: Value::Uninitialized,
        ty,
    }
}
// The static type of these values is known. Another value is an error in the compiler.
fn to_int(value: TypedValue) -> Integer {
    match value.value {
        Value::Integer(value) => value,
        other => panic!("Compiled code expected an integer, not {other:?}."),
    }
}
fn to_bool(value: TypedValue) -> bool {
    match value.value {
        Value::Boolean(value) => value,
        other => panic!("Compiled code expected a Boolean, not {other:?}."),
    }
}
fn to_str(value: TypedValue) -> String {
    match value.value {
        Value::String(value) => value,
        other => panic!("Compiled code expected a string, not {other:?}."),
    }
}

/// The solutions of one pattern for one value.
enum Match {
    /// The pattern has at most one solution.
    Single(Option<Bound>),
    /// The pattern does not match. These are the variables before the failure.
    Failed(Bound),
    Search(Box<Matcher>),
    /// A regular expression in a visit of a string.
    Regex(Box<RegexMatch>),
}
struct RegexMatch {
    cursor: super::regex::Cursor,
    span: Span,
    /// The part of the string that the last solution matches.
    range: Option<Range<usize>>,
}
enum Bound {
    Values(Vec<(Ident, TypedValue)>),
    Shared(MatchBindings),
}
impl Bound {
    fn take(&mut self, name: Ident) -> TypedValue {
        self.find(name).expect("The pattern sets this variable.")
    }
    fn find(&mut self, name: Ident) -> Option<TypedValue> {
        match self {
            Self::Values(values) => {
                let at = values.iter().position(|(n, _)| *n == name)?;
                Some(values.swap_remove(at).1)
            }
            Self::Shared(values) => values.get(name).cloned(),
        }
    }
}
impl Match {
    fn next(&mut self, e: &mut Evaluator) -> Result<Option<Bound>, ExecutionError> {
        match self {
            Self::Single(bound) => Ok(bound.take()),
            Self::Failed(_) => Ok(None),
            Self::Search(matcher) => Ok(e.matcher_next(matcher)?.map(Bound::Shared)),
            Self::Regex(found) => {
                let next = found.cursor.next_with_range(e.interrupt, found.span);
                let next = next.map_err(|m| e.error(m.span, m.kind, m.message))?;
                Ok(next.map(|(bindings, range)| {
                    found.range = Some(range);
                    Bound::Shared(bindings)
                }))
            }
        }
    }
    /// Set the variables of the next solution in the current scope. False: there is none.
    fn set_next(&mut self, e: &mut Evaluator) -> Result<bool, ExecutionError> {
        let Self::Search(matcher) = self else {
            unreachable!("The steps of a condition use the matcher.")
        };
        let next = e.matcher_next(matcher)?;
        e.install_matches(next.as_ref().unwrap_or_else(|| matcher.last_bindings()));
        Ok(next.is_some())
    }
    /// The variables that the evaluator keeps after the last solution.
    fn last(self) -> Option<Bound> {
        match self {
            Self::Failed(bound) => Some(bound),
            Self::Search(matcher) => Some(Bound::Shared(matcher.last_bindings().clone())),
            Self::Single(_) | Self::Regex(_) => None,
        }
    }
    /// Use the type parameters that the last solution of a formal parameter binds.
    fn bind_type_parameters(&self, e: &mut Evaluator) {
        if let Self::Search(matcher) = self {
            e.dynamic_type_bindings.clone_from(matcher.dynamic_types());
        }
    }
    /// See `Matcher::steps`. Only a search counts its steps.
    fn steps(&self) -> u64 {
        match self {
            Self::Search(matcher) => matcher.steps(),
            _ => 0,
        }
    }
    fn range(&self) -> Option<Range<usize>> {
        match self {
            Self::Regex(found) => found.range.clone(),
            _ => None,
        }
    }
}
/// False: the pattern can have more than one solution, or needs the matcher.
pub(super) fn is_single(pattern: &ResolvedPattern, names: &mut Vec<Ident>) -> bool {
    let mut add = |name: &Option<Ident>| {
        name.is_none_or(|name| {
            let fresh = !names.contains(&name);
            names.push(name);
            fresh
        })
    };
    match &*pattern.kind {
        R::Bind { name, ty } => {
            !ty.as_ref().is_some_and(crate::generics::has_parameters) && add(name)
        }
        R::Literal(_) | R::LivePin { .. } => true,
        R::Tuple(fields) => fields.iter().all(|field| is_single(field, names)),
        R::Constructor {
            fields, keywords, ..
        } => keywords.is_empty() && fields.iter().all(|field| is_single(field, names)),
        R::Becomes(capture, child) => is_single(child, names) && is_single(capture, names),
        _ => false,
    }
}

/// The result of the compiled cases of a visit for one value.
enum Rule {
    /// No case accepts the value.
    Skip,
    Keep,
    Insert(TypedValue),
}
/// The value that a visit reaches, and the case that the compiled code tries.
struct Visited<'a> {
    value: &'a Value,
    /// The value is a suffix of a string that the visit rewrites.
    string: bool,
    cases: &'a [VisitCase],
    case: usize,
    pattern: Option<Arc<super::matching::Resolved>>,
    range: Option<Range<usize>>,
    /// The body of the case runs. A called function can then give its replacement.
    active: bool,
}
impl Visited<'_> {
    fn enter(&mut self, range: Option<Range<usize>>) {
        self.range = range;
        self.active = true;
    }
}
/// The error that leaves a closure for a target outside it. The closure sets a variable
/// that selects the target.
fn leaving() -> ExecutionError {
    ExecutionError::Transfer(Box::new(Flow::Leave))
}
fn is_leaving<T>(result: &Result<T, ExecutionError>) -> bool {
    matches!(result, Err(ExecutionError::Transfer(flow)) if matches!(**flow, Flow::Leave))
}

/// The runtime scope of a syntax node that the evaluator interprets, or of the variables
/// that a nested function can use.
#[derive(Clone, Copy)]
struct Frame {
    scope: usize,
    parent: usize,
    mark: u64,
}

/// The result of a condition of `all`. See `WalkResult` of the evaluator.
#[derive(Clone, Copy, Default)]
struct Walk {
    matched: bool,
    rejected: bool,
    stopped: bool,
}
impl Walk {
    /// A condition with one result.
    fn of(matched: bool) -> Self {
        Self {
            matched,
            rejected: !matched,
            stopped: false,
        }
    }
    fn add(&mut self, other: Self) {
        self.matched |= other.matched;
        self.rejected |= other.rejected;
        self.stopped |= other.stopped;
    }
    /// Add the result of the right operand of `&&`.
    fn and(&mut self, right: Self) {
        self.add(right);
        self.rejected = right.rejected;
    }
    fn reject(&mut self) {
        self.rejected = true;
        self.stopped = true;
    }
}

/// The next results of an operand of `<==>`. These are the steps of
/// `Evaluator::boolean_steps`, for compiled operands. None: the operand has no more
/// results.
type Steps<'a> = Box<dyn FnMut(&mut Evaluator) -> Result<Option<bool>, ExecutionError> + 'a>;
type Start<'a> = dyn Fn(&mut Evaluator) -> Result<Steps<'a>, ExecutionError> + 'a;
type Enumeration = (Shared<Elements>, Type, ResolvedPattern);
fn value_steps<'a>(value: &'a dyn Fn(&mut Evaluator) -> Result<bool, ExecutionError>) -> Steps<'a> {
    let mut pending = true;
    Box::new(move |e| {
        if !std::mem::take(&mut pending) {
            return Ok(None);
        }
        value(e).map(Some)
    })
}
fn match_steps<'a>(mut found: Match, negative: bool, has_list: bool) -> Steps<'a> {
    let mut first = true;
    let mut finished = false;
    Box::new(move |e| {
        if finished {
            return Ok(None);
        }
        let before = found.steps();
        let matched = found.set_next(e)?;
        let rejected = std::mem::take(&mut first) || has_list || found.steps() != before;
        if matched {
            return Ok(Some(!negative));
        }
        finished = true;
        Ok(rejected.then_some(negative))
    })
}
fn generator_steps<'a>(
    start: &'a dyn Fn(&mut Evaluator) -> Result<Enumeration, ExecutionError>,
    has_list: bool,
    span: Span,
) -> Steps<'a> {
    let mut enumeration = None;
    let mut found: Option<Match> = None;
    let mut pending = true;
    let mut accepted = false;
    Box::new(move |e| {
        if !pending {
            return Ok(None);
        }
        if enumeration.is_none() {
            let (values, ty, pattern) = start(e)?;
            enumeration = Some((values.into_iter(), ty, pattern));
        }
        let (values, ty, pattern) = enumeration.as_mut().unwrap();
        loop {
            let mut trailing = false;
            if let Some(active) = &mut found {
                let before = active.steps();
                if active.set_next(e)? {
                    accepted = true;
                    return Ok(Some(true));
                }
                trailing = has_list || active.steps() != before;
            }
            let Some(value) = values.next() else {
                pending = false;
                return Ok((!accepted || trailing).then_some(false));
            };
            e.check(span)?;
            accepted = false;
            found = Some(e.match_element(pattern, false, &value, ty)?);
        }
    })
}
fn not_steps(operand: Steps) -> Steps {
    let mut operand = Some(operand);
    Box::new(move |e| {
        let Some(mut step) = operand.take() else {
            return Ok(None);
        };
        Ok(Some(!e.isolated(&mut step)?.unwrap_or(false)))
    })
}
fn and_steps<'a>(mut left: Steps<'a>, right: &'a Start<'a>) -> Steps<'a> {
    let mut current: Option<Steps> = None;
    Box::new(move |e| {
        let mut rejected = false;
        loop {
            if let Some(step) = &mut current {
                match step(e)? {
                    Some(true) => return Ok(Some(true)),
                    Some(false) => rejected = true,
                    None => {}
                }
            }
            match left(e)? {
                Some(true) => current = Some(right(e)?),
                Some(false) => {
                    current = None;
                    return Ok(Some(false));
                }
                None => {
                    current = None;
                    return Ok(rejected.then_some(false));
                }
            }
        }
    })
}
/// The steps of `||` and of `==>`.
fn or_steps<'a>(left: Steps<'a>, right: &'a Start<'a>, implication: bool) -> Steps<'a> {
    let mut left = Some(left);
    let mut current: Option<Steps> = None;
    Box::new(move |e| {
        if let Some(step) = &mut left {
            let accepted = if implication {
                !e.isolated(step)?.unwrap_or(false)
            } else {
                step(e)?.unwrap_or(false)
            };
            if implication || !accepted {
                left = None;
            }
            if accepted {
                return Ok(Some(true));
            }
        }
        if current.is_none() {
            current = Some(right(e)?);
        }
        current.as_mut().unwrap()(e)
    })
}
/// `restarts` is false for a generator: only its first result counts after a restart.
fn equal_steps<'a>(
    mut left: Steps<'a>,
    mut current: Steps<'a>,
    right: &'a Start<'a>,
    restarts: bool,
) -> Steps<'a> {
    let mut last = None;
    Box::new(move |e| {
        if last.is_none() {
            last = e.isolated(&mut left)?;
        }
        let Some(value) = last else {
            return Ok(None);
        };
        if let Some(other) = e.isolated(&mut current)? {
            return Ok(Some(value == other));
        }
        last = e.isolated(&mut left)?;
        let Some(value) = last else {
            return Ok(None);
        };
        let scope = e.scope;
        current = right(e)?;
        let other = current(e);
        if !restarts {
            current = Box::new(|_| Ok(None));
        }
        e.scope = scope;
        Ok(Some(value == other?.unwrap_or(false)))
    })
}

/// The elements of a list, a set, or a comprehension.
struct Collector {
    set: bool,
    items: Elements,
    ty: Type,
}
impl Collector {
    fn new(set: bool) -> Self {
        Self {
            set,
            items: Elements::default(),
            ty: Type::Void,
        }
    }
    fn add(&mut self, e: &Evaluator, value: TypedValue, span: Span) -> Result<(), ExecutionError> {
        let value = e.required_value(value, span)?;
        self.widen(&value.ty);
        self.push(e, value.value, span)
    }
    fn widen(&mut self, ty: &Type) {
        if self.ty != *ty {
            self.ty = self.ty.lub(ty);
        }
    }
    fn push(&mut self, e: &Evaluator, value: Value, span: Span) -> Result<(), ExecutionError> {
        if !self.set || !self.items.holds(&value).map_err(|m| e.semantic(m, span))? {
            self.items.push_new(value);
        }
        Ok(())
    }
    /// Add the elements of `*value`.
    fn splice(
        &mut self,
        e: &Evaluator,
        value: TypedValue,
        span: Span,
    ) -> Result<(), ExecutionError> {
        let (Type::List(element) | Type::Set(element)) = value.ty.unlabel() else {
            if matches!(value.value, Value::Void | Value::Uninitialized) {
                return Err(e.error(
                    span,
                    "NonVoidTypeRequired",
                    "A splice must produce a value.",
                ));
            }
            self.widen(&value.ty);
            return self.push(e, value.value, span);
        };
        self.widen(element);
        let (Value::List(items) | Value::Set(items)) = value.value else {
            return Err(e.error(
                span,
                "UnexpectedType",
                "The splice value does not match its declared collection type.",
            ));
        };
        for item in items {
            self.push(e, item, span)?;
        }
        Ok(())
    }
    fn finish(self) -> TypedValue {
        let ty = Shared::from(self.ty);
        if self.set {
            TypedValue {
                value: Value::Set(self.items.into()),
                ty: Type::Set(ty),
            }
        } else {
            TypedValue {
                value: Value::List(self.items.into()),
                ty: Type::List(ty),
            }
        }
    }
}
struct MapCollector {
    entries: Entries,
    key: Type,
    value: Type,
}
impl MapCollector {
    fn new() -> Self {
        Self {
            entries: Entries::default(),
            key: Type::Void,
            value: Type::Void,
        }
    }
    /// `unique` selects the rule of a map literal: a second equal key is an error.
    fn add(
        &mut self,
        e: &Evaluator,
        (key, key_span): (TypedValue, Span),
        value: TypedValue,
        span: Span,
        unique: bool,
    ) -> Result<(), ExecutionError> {
        self.key = self.key.lub(&key.ty);
        self.value = self.value.lub(&value.ty);
        let at = self
            .entries
            .find(&key.value)
            .map_err(|m| e.semantic(m, span))?;
        match at {
            Some(_) if unique => {
                return Err(e.error(
                    key_span,
                    "MultipleKey",
                    "A map literal contains the same key more than once.",
                ))
            }
            Some(at) => *self.entries.value_mut(at) = value.value,
            None => self.entries.push_new((key.value, value.value)),
        }
        Ok(())
    }
    fn finish(self) -> TypedValue {
        TypedValue {
            value: Value::Map(self.entries.into()),
            ty: Type::Map(Shared::from(self.key), Shared::from(self.value)),
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn accepts_compiled(&self, f: &FunctionCandidate, c: &CompiledFunction) -> bool {
        let a = &c.assumptions;
        let [no_variable, no_name] = a.names.get_or_init(|| {
            [a.no_variable, a.no_name]
                .map(|names| names.iter().map(|name| (*name).into()).collect())
        });
        let scopes = &self.session.scopes;
        if f.unresolved_import_order {
            return false;
        }
        if no_variable.is_empty() && no_name.is_empty() {
            return true;
        }
        // A nested function that uses no name of its scopes gives the result of the module.
        let key = [no_variable, no_name]
            .iter()
            .try_fold(f.environment, |_, names| {
                scopes.root_without(f.environment, names)
            })
            .map(|root| (root, std::ptr::from_ref(c).addr()));
        if let Some(key) = key {
            let mut resolved = scopes.resolved.borrow_mut();
            if let Some(accepted) = resolved.current(scopes.declarations()).accepted.get(&key) {
                return *accepted;
            }
        }
        let find = |name: &Ident, variables| scopes.lookup(f.environment, *name, variables);
        let accepted = no_variable.iter().all(|name| find(name, true).is_none())
            && no_name.iter().all(|name| find(name, false).is_none());
        if let Some(key) = key {
            scopes.resolved.borrow_mut().accepted.insert(key, accepted);
        }
        accepted
    }
    /// The value of a name that is not a local variable.
    fn global(&self, name: Ident, span: Span) -> Result<TypedValue, ExecutionError> {
        self.resolved(name, span, |value| value.clone())
    }
    fn resolved<T>(
        &self,
        name: Ident,
        span: Span,
        read: impl FnOnce(&TypedValue) -> T,
    ) -> Result<T, ExecutionError> {
        let scopes = &self.session.scopes;
        let Some(root) = scopes.root_without(self.scope, &[name]) else {
            return self.resolve_name(name, span).map(|value| read(&value));
        };
        let key = (root, name);
        let imports = &self.session.imports;
        if let Some((known, value)) = scopes
            .resolved
            .borrow_mut()
            .current(scopes.declarations())
            .names
            .get(&key)
        {
            if known.as_ref().is_none_or(|known| imports.is(known)) {
                return Ok(read(value));
            }
        }
        let value = self.resolve_name(name, span)?;
        let result = read(&value);
        if crate::scopes::split_qualified(&name).is_none() {
            let imports = match self.lookup(name) {
                None => Some(Some(imports.downgrade())),
                Some(declared) if declared.callable_declaration => Some(None),
                // An assignment to a variable does not change `declarations`.
                Some(_) => None,
            };
            if let Some(imports) = imports {
                let mut resolved = scopes.resolved.borrow_mut();
                resolved.names.insert(key, (imports, value));
            }
        }
        Ok(result)
    }
    /// The callee for a name that is not a local variable.
    fn callee(&self, name: Ident, span: Span) -> Result<Callee, ExecutionError> {
        let callee = self.resolved(name, span, |value| Callee::from(value))?;
        if let Callee::Value(value) = &callee {
            self.check_callee(value, span)?;
        }
        Ok(callee)
    }
    /// Call a value. `end` is the end of `span` without the white space.
    fn invoke(
        &mut self,
        callee: Callee,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
        end: usize,
    ) -> Result<TypedValue, ExecutionError> {
        self.at(span.start, end);
        let mut result = match callee {
            Callee::Functions(alternatives) => match &alternatives[..] {
                [f] if self.is_direct(f, &args) => {
                    self.call_direct(&alternatives, args, keywords, qualified, span)
                }
                _ => {
                    let callee = TypedValue {
                        value: Value::Function(alternatives),
                        // The call reads the type only to reject `value`.
                        ty: Type::Void,
                    };
                    self.call_with_keywords(callee, args, keywords, qualified, span)
                }
            },
            Callee::Value(callee) => {
                self.call_with_keywords(callee, args, keywords, qualified, span)
            }
        };
        if let Err(ExecutionError::Thrown(error)) = &mut result {
            error.dispatch_mismatch = false;
        }
        self.at(span.start, end);
        result
    }
    /// The general dispatch does nothing for this call except `call_alternative`.
    fn is_direct(&self, f: &FunctionCandidate, args: &[TypedValue]) -> bool {
        f.plain
            && f.compiled.is_some()
            && f.memo.is_none()
            && !f.unresolved_import_order
            && f.parameters.len() == args.len()
            && !f.parameters.last().is_some_and(|p| p.varargs)
            && args.iter().all(|a| crate::generics::is_plain(&a.ty))
    }
    fn call_direct(
        &mut self,
        alternatives: &[FunctionCandidate],
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check_stack(span)?;
        let f = &alternatives[0];
        match self.call_alternative(f, &args, &keywords, f.type_bindings.clone(), span) {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(ExecutionError::Transfer(flow)) if matches!(&*flow, Flow::Fail(n) if n.is_none() || *n == f.name) =>
                {}
            Err(error) => return Err(error),
        }
        self.no_alternative(alternatives, args, keywords, qualified, span)
    }
    pub(super) fn run_compiled(
        &mut self,
        compiled: &CompiledFunction,
        f: &Function,
        args: &[TypedValue],
        call: &Call,
    ) -> CompiledResult {
        (compiled.run)(self, f, args, call)
    }
    #[inline(always)]
    fn at(&mut self, start: usize, end: usize) {
        self.current_span = s(start, end);
    }
    fn initialized(
        &self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<(), ExecutionError> {
        if matches!(value.value, Value::Uninitialized) {
            return Err(self.error(
                self.trim_span(span),
                "UninitializedVariable",
                format!("Variable {name:?} is not initialized."),
            ));
        }
        Ok(())
    }
    fn argument(&self, value: TypedValue, span: Span) -> Result<TypedValue, ExecutionError> {
        if matches!(value.ty.unlabel(), Type::Void) {
            return Err(self.error(
                span,
                "UninitializedPatternMatch",
                "A positional argument has type void.",
            ));
        }
        Ok(value)
    }
    /// The value of a declaration with an initializer.
    fn declared(
        &self,
        value: TypedValue,
        ty: Type,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(value.ty.unlabel(), Type::Void) || !value.matches(&ty) {
            return Err(self.error(
                span,
                "UnexpectedType",
                format!("The initializer must have type {}.", ty.name()),
            ));
        }
        Ok(TypedValue {
            value: value.value,
            ty,
        })
    }
    fn declared_type(&mut self, statement: &Stmt) -> Result<Type, ExecutionError> {
        let StmtKind::Declare(ty, _) = &statement.kind else {
            unreachable!()
        };
        self.resolve_type(ty, statement.span)
    }
    /// Fill the holes of a concrete syntax tree with the variables in the scope.
    fn concrete(&mut self, expression: &Expr) -> Result<TypedValue, ExecutionError> {
        let ExprKind::Concrete(ty, parts, start) = &expression.kind else {
            unreachable!()
        };
        self.concrete_expression(ty, parts, *start, expression.span)
    }
    /// The type of `#T` and of `[T] input`.
    fn type_operand(expression: &Expr) -> &Type {
        match &expression.kind {
            ExprKind::Reify(ty) | ExprKind::InlineParse(ty, _) => ty,
            _ => unreachable!(),
        }
    }
    /// Assign to a Rust variable. This is `assign` for a name, without the scope. After an
    /// error, the variable has its value only if `keep` is true.
    fn assign_local(
        &mut self,
        slot: &mut TypedValue,
        (inferred, keep): (bool, bool),
        op: &str,
        rhs: TypedValue,
        target: Span,
    ) -> Result<(), ExecutionError> {
        let span = self.current_span;
        if op == "+="
            && !matches!(rhs.value, Value::Void | Value::Uninitialized)
            && self.append_local(slot, inferred, &rhs, span)?
        {
            return Ok(());
        }
        let old = if keep {
            slot.clone()
        } else {
            std::mem::replace(slot, void())
        };
        let operation = if matches!(old.value, Value::Uninitialized) {
            self.trim_span(target)
        } else {
            span
        };
        let ty = match &old.ty {
            Type::Overloaded(types) if op != "?=" => crate::types::overload_type(types),
            ty => ty.clone(),
        };
        let mut next = self.assignment_value(Some(old), op, rhs, operation)?;
        if inferred {
            next.ty = ty.lub(&next.ty);
        } else {
            if !next.value.matches(&ty) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    format!("The assignment must have type {}.", ty.name()),
                ));
            }
            next.ty = ty;
        }
        *slot = next;
        Ok(())
    }
    /// Assign to an element of a Rust variable. This is `assign` for an index of a name.
    fn assign_local_element(
        &mut self,
        slot: &mut TypedValue,
        inferred: bool,
        key: TypedValue,
        op: &str,
        rhs: TypedValue,
        spans: (Span, Span, Span),
    ) -> Result<(), ExecutionError> {
        let old = std::mem::replace(slot, void());
        let ty = old.ty.clone();
        let mut fits = inferred;
        let mut next = self.assign_element(
            (old, inferred),
            key,
            op,
            rhs,
            spans,
            &mut |_, _, _, test| {
                fits = fits || test(&ty);
                Ok(())
            },
        )?;
        if inferred {
            next.ty = ty.lub(&next.ty);
        } else {
            if !fits && !next.value.matches(&ty) {
                return Err(self.error(
                    spans.2,
                    "UnexpectedType",
                    format!("The assignment must have type {}.", ty.name()),
                ));
            }
            next.ty = ty;
        }
        *slot = next;
        Ok(())
    }
    /// `append_in_place` for a Rust variable. False: the variable did not change.
    fn append_local(
        &self,
        held: &mut TypedValue,
        inferred: bool,
        rhs: &TypedValue,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        let empty = Vec::new().into();
        let empty = match (&held.value, held.ty.unlabel()) {
            (Value::List(_), Type::List(_)) => Value::List(empty),
            (Value::Set(_), Type::Set(_)) => Value::Set(empty),
            _ => return Ok(false),
        };
        let left = TypedValue {
            value: empty,
            ty: held.ty.clone(),
        };
        let added = self.binary_typed("+", left, rhs.clone(), span)?;
        let (Value::List(tail) | Value::Set(tail)) = added.value else {
            return Ok(false);
        };
        if !inferred {
            let (Type::List(element) | Type::Set(element)) = held.ty.unlabel() else {
                unreachable!()
            };
            if !tail.iter().all(|value| value.matches(element)) {
                return Ok(false);
            }
        }
        match &mut held.value {
            Value::List(items) => items.extend(tail),
            Value::Set(items) => {
                let mut fresh = Vec::new();
                for value in tail {
                    if !items.holds(&value).map_err(|m| self.semantic(m, span))? {
                        fresh.push(value);
                    }
                }
                fresh.into_iter().for_each(|value| items.push_new(value));
            }
            _ => unreachable!(),
        }
        if inferred {
            held.ty = held.ty.lub(&added.ty);
        }
        Ok(true)
    }
    /// The first value of a new variable.
    fn introduced(&self, value: TypedValue, target: Span) -> Result<TypedValue, ExecutionError> {
        if matches!(value.value, Value::Void | Value::Uninitialized) {
            return Err(self.error(
                self.trim_span(target),
                "NonVoidTypeRequired",
                "The assignment requires a value.",
            ));
        }
        Ok(value)
    }
    /// The parts of a tuple for the assignment `<a, b> = value`.
    fn tuple_parts<const N: usize>(
        &self,
        value: TypedValue,
        target: Span,
    ) -> Result<[TypedValue; N], ExecutionError> {
        let message = |kind, text: &str| self.error(target, kind, text);
        let Type::Tuple(types) = value.ty.unlabel() else {
            return Err(message(
                if matches!(value.ty, Type::Value) {
                    "UnsupportedOperation"
                } else {
                    "UnexpectedType"
                },
                "Tuple assignment requires a tuple type.",
            ));
        };
        let Value::Tuple(values) = value.value else {
            return Err(message(
                "UnexpectedType",
                "Tuple assignment requires a tuple value.",
            ));
        };
        if values.len() != N {
            return Err(message(
                "UnexpectedType",
                "The tuple assignment arities do not match.",
            ));
        }
        let mut parts = values.into_iter().zip(types).map(|(value, ty)| TypedValue {
            value,
            ty: ty.unlabel().clone(),
        });
        Ok(std::array::from_fn(|_| parts.next().unwrap()))
    }

    // Patterns
    fn matching(
        &mut self,
        pattern: &ResolvedPattern,
        single: bool,
        subject: TypedValue,
    ) -> Result<Match, ExecutionError> {
        if single {
            let found = self.match_once(pattern, &subject.value, Some(&subject.ty))?;
            if let Some(found) = found {
                return Ok(found);
            }
        }
        Ok(Match::Search(Box::new(Matcher::new(
            pattern.clone(),
            subject,
        ))))
    }
    /// Match a pattern for which `is_single` is true. None: this value needs the matcher.
    fn match_once(
        &self,
        pattern: &ResolvedPattern,
        value: &Value,
        ty: Option<&Type>,
    ) -> Result<Option<Match>, ExecutionError> {
        let mut values = Vec::new();
        let matched = self
            .match_single(pattern, value, ty, &mut values)
            .map_err(|e| self.error(e.span, e.kind, e.message))?;
        Ok(matched.map(|matched| {
            let bound = Bound::Values(values);
            if matched {
                Match::Single(Some(bound))
            } else {
                Match::Failed(bound)
            }
        }))
    }
    /// Match a pattern for which `is_single` is true. The order of the checks is the order
    /// of `Matcher`. None: this value needs the matcher.
    fn match_single(
        &self,
        pattern: &ResolvedPattern,
        value: &Value,
        ty: Option<&Type>,
        values: &mut Vec<(Ident, TypedValue)>,
    ) -> Result<Option<bool>, MatchError> {
        let children = |fields: &[ResolvedPattern], items: &[Value], values: &mut Vec<_>| {
            if fields.len() != items.len() {
                return Ok(Some(false));
            }
            for (field, item) in fields.iter().zip(items) {
                match self.match_single(field, item, None, values)? {
                    Some(true) => {}
                    other => return Ok(other),
                }
            }
            Ok(Some(true))
        };
        match &*pattern.kind {
            R::Bind { name, ty: expected } => {
                if let Some(expected) = expected {
                    if !dynamic_matches(value, expected, self.interrupt, pattern.span)? {
                        return Ok(Some(false));
                    }
                }
                if let Some(name) = name {
                    let ty = expected
                        .as_ref()
                        .or(ty)
                        .cloned()
                        .unwrap_or_else(|| value.ty());
                    let value = value.clone();
                    values.push((*name, TypedValue { value, ty }));
                }
                Ok(Some(true))
            }
            R::Literal(literal) => {
                literal_matches(literal, value, self.interrupt, pattern.span).map(Some)
            }
            R::LivePin { name, .. } => {
                let pin = self.lookup_variable(*name);
                match pin.filter(|pin| !matches!(pin.value, Value::Uninitialized)) {
                    Some(pin) => {
                        pin_matches(value, &pin.value, self.interrupt, pattern.span).map(Some)
                    }
                    None => Ok(None),
                }
            }
            R::Tuple(fields) => match value {
                Value::Tuple(items) => children(fields, items, values),
                _ => Ok(Some(false)),
            },
            R::Constructor {
                datatypes,
                name,
                fields,
                ..
            } => {
                let (constructor, items) = match value {
                    // The matcher reads a concrete tree as its production label.
                    Value::Data { datatype, .. } if datatype == "Tree" => return Ok(None),
                    Value::Data {
                        datatype,
                        constructor,
                        fields,
                        ..
                    } => {
                        if !datatypes.iter().any(|name| datatype == name) {
                            return Ok(Some(false));
                        }
                        (constructor.as_str(), fields)
                    }
                    Value::Node { name, children, .. } => (name.as_str(), children),
                    _ => return Ok(Some(false)),
                };
                if datatypes.as_slice() == ["type"] || name != constructor {
                    return Ok(Some(false));
                }
                children(fields, items, values)
            }
            R::Becomes(capture, child) => match self.match_single(child, value, ty, values)? {
                Some(true) => self.match_single(capture, value, ty, values),
                other => Ok(other),
            },
            _ => Ok(None),
        }
    }
    /// `pattern := subject`
    fn match_value(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
    ) -> Result<Match, ExecutionError> {
        let (resolved, subject) = self.prepare_subject(pattern, subject, self.current_span)?;
        self.matching(&resolved.pattern, resolved.single, subject)
    }
    /// `pattern := subject` for a pattern that sets a variable in a runtime scope.
    fn match_shared(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
    ) -> Result<Match, ExecutionError> {
        let (resolved, subject) = self.prepare_subject(pattern, subject, self.current_span)?;
        self.matching(&resolved.pattern, false, subject)
    }
    /// A `switch` case.
    fn match_case(
        &mut self,
        pattern: &Pattern,
        subject: &TypedValue,
    ) -> Result<Match, ExecutionError> {
        let resolved = self.resolved_pattern(pattern)?;
        self.matching(&resolved.pattern, resolved.single, subject.clone())
    }
    /// A formal parameter that is a pattern.
    fn match_formal(
        &mut self,
        pattern: &Pattern,
        actual: &TypedValue,
    ) -> Result<Match, ExecutionError> {
        let resolved = self.resolved_pattern(pattern)?;
        let mut found = self.matching(&resolved.pattern, resolved.single, actual.clone())?;
        if let Match::Search(matcher) = &mut found {
            matcher.bind_formal_types(self.dynamic_type_bindings.clone());
        }
        Ok(found)
    }
    /// Select a case of a visit. None: the visit never tries the case for this value.
    fn visit_case(
        &mut self,
        visited: &mut Visited,
        index: usize,
    ) -> Result<Option<Match>, ExecutionError> {
        let case = &visited.cases[index];
        self.check(case.span)?;
        self.current_span = case.span;
        visited.case = index;
        let Some(pattern) = &case.pattern else {
            return Ok(Some(Match::Single(None)));
        };
        if super::functions::skips_case(pattern, visited.value) {
            return Ok(None);
        }
        let resolved = self.resolved_pattern(pattern)?;
        let resolved = &*visited.pattern.insert(resolved);
        if let (true, R::Regex(program), Value::String(text)) =
            (visited.string, &*resolved.pattern.kind, visited.value)
        {
            let cursor = program
                .cursor(text.clone(), case.span)
                .map_err(|m| self.error(m.span, m.kind, m.message))?;
            return Ok(Some(Match::Regex(Box::new(RegexMatch {
                cursor,
                span: case.span,
                range: None,
            }))));
        }
        if resolved.single {
            let found = self.match_once(&resolved.pattern, visited.value, None)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        let subject = TypedValue::plain(visited.value.clone());
        self.matching(&resolved.pattern, false, subject).map(Some)
    }
    fn match_element(
        &mut self,
        pattern: &ResolvedPattern,
        single: bool,
        value: &Value,
        ty: &Type,
    ) -> Result<Match, ExecutionError> {
        let subject = TypedValue {
            value: value.clone(),
            ty: ty.clone(),
        };
        self.matching(pattern, single, subject)
    }
    /// `match_element` for a pattern that sets a variable in a runtime scope. After a
    /// match, the evaluator sets the variables again only if it uses a matcher.
    fn match_shared_element(
        &mut self,
        pattern: &ResolvedPattern,
        single: bool,
        value: &Value,
        ty: &Type,
    ) -> Result<Match, ExecutionError> {
        let is_variable = |p: &ResolvedPattern| matches!(&*p.kind, R::Bind { .. });
        let direct = single
            && match &*pattern.kind {
                R::Tuple(fields) => fields.iter().all(is_variable),
                _ => is_variable(pattern),
            };
        self.match_element(pattern, direct, value, ty)
    }
    /// Match an element with a variable, or with a tuple of variables and wildcards.
    fn element<const N: usize>(
        &self,
        pattern: &ResolvedPattern,
        value: &Value,
        ty: &Type,
    ) -> Result<Option<[TypedValue; N]>, ExecutionError> {
        let fail = |e: MatchError| self.error(e.span, e.kind, e.message);
        let mut parts = [const { None::<TypedValue> }; N];
        let mut part = |pattern: &ResolvedPattern, value: &Value, ty: Option<&Type>, at: usize| {
            let R::Bind { name, ty: expected } = &*pattern.kind else {
                unreachable!("The compiler selects this operation only for variables.")
            };
            if let Some(expected) = expected {
                if !dynamic_matches(value, expected, self.interrupt, pattern.span)? {
                    return Ok(false);
                }
            }
            parts[at] = Some(if name.is_none() {
                void()
            } else {
                TypedValue {
                    ty: match expected.as_ref().or(ty) {
                        Some(ty) => ty.clone(),
                        None => value.ty(),
                    },
                    value: value.clone(),
                }
            });
            Ok(true)
        };
        if let R::Tuple(fields) = &*pattern.kind {
            let Value::Tuple(items) = value else {
                return Ok(None);
            };
            if items.len() != N {
                return Ok(None);
            }
            for (at, (field, item)) in fields.iter().zip(items.iter()).enumerate() {
                if !part(field, item, None, at).map_err(fail)? {
                    return Ok(None);
                }
            }
        } else if !part(pattern, value, Some(ty), 0).map_err(fail)? {
            return Ok(None);
        }
        Ok(Some(parts.map(|part| part.unwrap())))
    }

    // Operations
    /// `value ? otherwise` for a value that `defined` tests and `read` computes. None
    /// selects the other value.
    fn optional(
        &mut self,
        defined: Result<bool, ExecutionError>,
        read: impl FnOnce(&mut Self) -> Result<TypedValue, ExecutionError>,
    ) -> CompiledResult {
        if !defined? {
            return Ok(None);
        }
        Self::if_computed(read(self))
    }
    /// None: the evaluation of a value gave a runtime error.
    fn if_computed(result: Result<TypedValue, ExecutionError>) -> CompiledResult {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error) if Self::runtime_failure(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }
    fn has_field(
        &self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        crate::fields::has(&value.value, &value.ty, name, &self.session.datatypes)
            .map_err(|error| self.error(self.trim_span(span), error.kind, error.message))
    }
    fn is_constructor(
        &self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        has_constructor(&value.value, &value.ty, name).ok_or_else(|| {
            self.error(
                self.trim_span(span),
                "UnsupportedOperation",
                "The is operator requires a node or constructor value.",
            )
        })
    }
    fn project(&self, value: &TypedValue, node: &Expr) -> Result<TypedValue, ExecutionError> {
        let ExprKind::Project(receiver, selectors) = &node.kind else {
            unreachable!()
        };
        self.project_fields(value, receiver.span, selectors, node.span)
    }
    /// The target of an `append` statement that is outside the function, or that a nested
    /// function also uses.
    fn accumulator(
        &self,
        target: Option<Ident>,
        statement: Span,
    ) -> Result<AccumulationFrame, ExecutionError> {
        let mut frames = self.accumulators.iter().rev();
        let frame = frames.find(|frame| target.is_none() || frame.label == target);
        frame.cloned().ok_or_else(|| {
            self.error(
                statement,
                "UnguardedAppend",
                "Append requires an active accumulation target.",
            )
        })
    }
    /// The end of `append_statement`. `span` is the statement that gives the value.
    fn accumulate(
        &mut self,
        frame: &AccumulationFrame,
        value: TypedValue,
        span: Span,
        statement: Span,
    ) -> Result<(), ExecutionError> {
        let closed = "$closed".into();
        let scope = self.session.scopes.get(frame.scope);
        if scope.bindings.contains_key(closed) {
            return Err(self.error(
                statement,
                "UnsupportedOperation",
                "A finalized nonempty accumulation target cannot receive values.",
            ));
        }
        let value = self.appended(value, span)?;
        let scope = self.session.scopes.get_mut(frame.scope);
        let binding = scope.bindings.get_mut("$accumulator".into()).unwrap();
        let (Type::List(element), Value::List(values)) = (&binding.ty, &mut binding.value) else {
            unreachable!()
        };
        binding.ty = Type::List(Shared::from(element.lub(&value.ty())));
        values.push(value);
        Ok(())
    }
    /// End a loop whose values are in a runtime scope. The result is the value of the loop.
    fn end_accumulation(&mut self, frame: &AccumulationFrame) -> TypedValue {
        let ended = self.finish_accumulation(frame.clone(), Ok(Flow::Value(void())));
        let Ok(Flow::Value(value)) = ended else {
            unreachable!("The end of a loop has no error.")
        };
        value
    }
    /// End the loops that an error left.
    fn end_accumulations(&mut self, open: usize) {
        while let Some(frame) = self.accumulators[open..].last().cloned() {
            self.end_accumulation(&frame);
        }
    }
    fn appended(&self, value: TypedValue, span: Span) -> Result<Value, ExecutionError> {
        if matches!(value.value, Value::Void | Value::Uninitialized) {
            return Err(self.error(span, "NonVoidTypeRequired", "Append requires a value."));
        }
        Ok(value.value)
    }
    /// The value of an `insert` statement.
    fn inserted(&self, value: TypedValue, span: Span) -> Result<TypedValue, ExecutionError> {
        if matches!(value.ty.unlabel(), Type::Void) {
            return Err(self.error(span, "NonVoidTypeRequired", "Insert requires a value."));
        }
        Ok(value)
    }
    /// Visit a value with compiled cases. `node` is the visit expression.
    fn run_visit(
        &mut self,
        node: &Expr,
        subject: TypedValue,
        rules: &mut dyn FnMut(&mut Evaluator, &mut Visited) -> Result<Rule, ExecutionError>,
    ) -> Result<TypedValue, ExecutionError> {
        let ExprKind::Visit {
            label,
            strategy,
            cases,
            ..
        } = &node.kind
        else {
            unreachable!()
        };
        let mut run = |e: &mut Evaluator, value: Value, string: bool| {
            let (saved_span, saved_scope) = (e.current_span, e.scope);
            let mut visited = Visited {
                value: &value,
                string,
                cases,
                case: 0,
                pattern: None,
                range: None,
                active: false,
            };
            let rule = rules(e, &mut visited);
            e.scope = saved_scope;
            let rule = match rule {
                Err(ExecutionError::Transfer(flow)) if visited.active => match *flow {
                    Flow::Insert(value) => Ok(Rule::Insert(value)),
                    other => Err(ExecutionError::Transfer(Box::new(other))),
                },
                other => other,
            };
            let Visited {
                case,
                pattern,
                range,
                ..
            } = visited;
            let result = match rule {
                Ok(Rule::Skip) => Ok((VisitResult::unchanged(value), None)),
                Ok(Rule::Keep) => Ok((
                    VisitResult {
                        value,
                        matched: true,
                        changed: false,
                    },
                    None,
                )),
                Ok(Rule::Insert(new)) => {
                    let expected = pattern.as_ref().map_or(&Type::Value, |p| &p.ty);
                    e.visit_replacement(&cases[case], expected, string, range, new, node.span)
                }
                Err(error) => Err(error),
            };
            e.current_span = saved_span;
            result
        };
        self.visit_value(
            label.as_deref(),
            *strategy,
            subject,
            cases,
            node.span,
            &mut run,
        )
    }
    /// Add a computed part to the text of a location.
    fn location_part(
        &self,
        uri: &mut String,
        value: TypedValue,
        span: Span,
    ) -> Result<(), ExecutionError> {
        match self.required_value(value, span)?.value {
            Value::String(text) => uri.push_str(&text),
            other => uri.push_str(&other.display()),
        }
        Ok(())
    }
    /// Call the function `main` of the program.
    #[cfg(feature = "standalone")]
    pub(super) fn call_main(
        &mut self,
        name: &str,
        arguments: Option<&[String]>,
    ) -> Result<TypedValue, ExecutionError> {
        let text = self.source.characters();
        // The command is `NAME(ARGUMENTS);`.
        let open = text.iter().position(|c| *c == '(').unwrap();
        let end = text.len() - 1;
        self.at(0, open);
        let callee = self.callee(name.into(), s(0, open))?;
        let arguments = arguments.map(|texts| {
            let values = texts.iter().map(|text| Value::String(text.clone()));
            let ty = if texts.is_empty() {
                Type::Void
            } else {
                Type::Str
            };
            TypedValue {
                value: Value::List(values.collect::<Elements>().into()),
                ty: Type::List(ty.into()),
            }
        });
        let keywords = crate::VecMap::new();
        self.invoke(
            callee,
            arguments.into_iter().collect(),
            keywords,
            Some(name),
            s(0, end),
            end,
        )
    }
    /// The value of an expression in a standalone program. The program has no evaluator.
    /// The expression is compiled, or it is a constant in a pattern or in a built-in type.
    pub(super) fn compiled_value(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        self.check(e.span)?;
        self.current_span = self.trim_span(e.span);
        let value = find_module(&self.source).and_then(|module| {
            let at = module
                .values
                .binary_search_by_key(&(e.span.start, e.span.end), |v| (v.start, v.end));
            at.ok().map(|at| &module.values[at])
        });
        if let Some(value) = value {
            return Ok((value.run)(self, e)?.unwrap_or_else(|| no_evaluator()));
        }
        Ok(match &e.kind {
            ExprKind::Boolean(value) => boolean(*value),
            ExprKind::Integer(raw) => int(parse_integer(raw)),
            ExprKind::String(value) => string(value.clone()),
            ExprKind::Real(raw) => self.real_literal(raw, e.span)?,
            ExprKind::Rational(raw) => self.rational_literal(raw, e.span)?,
            ExprKind::DateTime(raw) => self.datetime_literal(raw, e.span)?,
            ExprKind::Location(parts) => self.location_literal(parts, e.span)?,
            ExprKind::Unary(op, operand) => {
                let operand = self.compiled_value(operand)?;
                self.unary_value(op, operand, e.span)?
            }
            ExprKind::List(..) | ExprKind::Tuple(..) | ExprKind::Set(..) | ExprKind::Map(..) => {
                self.collection_expr(e)?
            }
            ExprKind::Call(callee, arguments) => self.call_expr(callee, arguments, e.span)?,
            // Only the default values of `Content` contain a name and a function.
            ExprKind::Name(name) => self.resolve_name(*name, e.span)?,
            ExprKind::Lambda { .. }
                if const { crate::standard_library::linked("runtime", &["content"]) } =>
            {
                self.lambda_expression(e)?
            }
            _ => no_evaluator(),
        })
    }
    fn finish(&self, f: &Function, value: TypedValue) -> CompiledResult {
        self.check_function_result(f, value).map(Some)
    }
    fn missing_return(&self, f: &Function) -> CompiledResult {
        Err(self.error(
            f.body.span(),
            "MissingReturn",
            "The function requires a return value.",
        ))
    }

    // Runtime scopes
    fn enter(&mut self) -> Frame {
        let parent = self.scope;
        let mark = self.session.scopes.captures.get();
        self.scope = self.session.scopes.allocate(parent);
        Frame {
            scope: self.scope,
            parent,
            mark,
        }
    }
    fn give(&mut self, name: Ident, value: TypedValue, inferred: bool) {
        self.insert(
            name,
            Binding {
                ty: value.ty,
                value: value.value,
                inferred,
                callable_declaration: false,
            },
        );
    }
    fn take(&mut self, frame: &Frame, name: Ident) -> TypedValue {
        let scope = self.session.scopes.get_mut(frame.scope);
        let binding = scope
            .bindings
            .get_mut(name)
            .expect("The code gave this variable.");
        TypedValue {
            value: std::mem::replace(&mut binding.value, Value::Uninitialized),
            ty: binding.ty.clone(),
        }
    }
    fn leave(&mut self, frame: Frame) {
        self.scope = frame.parent;
        self.session.scopes.release(frame.scope, frame.mark);
    }
    /// The variables of the current scope.
    fn bindings(&self) -> crate::scopes::Bindings {
        self.session.scopes.get(self.scope).bindings.clone()
    }
    /// Remove the variables of the last solution for the formal parameters.
    fn restore(&mut self, bindings: &crate::scopes::Bindings) {
        let scope = self.session.scopes.get_mut(self.scope);
        scope.bindings.clone_from(bindings);
    }
    /// Set a variable of a pattern in the current scope. If the scope had the variable
    /// before the match, the pattern compared the values and did not set it.
    fn bind(&mut self, bound: &mut Bound, name: Ident) {
        if let Some(value) = bound.find(name) {
            self.give(name, value, true);
        }
    }
    /// Set the variables that the evaluator keeps after the last solution.
    fn bind_last(&mut self, found: Match, names: &[Ident]) {
        if let Some(mut bound) = found.last() {
            names.iter().for_each(|name| self.bind(&mut bound, *name));
        }
    }
    /// Copy the variables of the enclosing scope, for one solution of a reducer.
    fn copy_bindings(&mut self) {
        let scopes = &mut self.session.scopes;
        let parent = scopes.get(self.scope).parent.expect("A block is open.");
        let bindings = scopes.get(parent).bindings.clone();
        scopes.get_mut(self.scope).bindings = bindings;
    }
    /// The function value of a closure in the current scope.
    fn closure(&mut self, node: &Expr) -> Result<TypedValue, ExecutionError> {
        self.lambda_expression(node)
    }
    /// Declare a nested function in the current scope.
    fn nested_function(&mut self, node: &Stmt) -> Result<TypedValue, ExecutionError> {
        match self.function_statement(node)? {
            Flow::Value(function) => Ok(function),
            _ => unreachable!("A declaration has no control flow."),
        }
    }
    /// The value of `name?` for a keyword parameter of an enclosing function.
    fn is_present(&self, presence: Ident) -> Option<bool> {
        match self.lookup_variable(presence)?.value {
            Value::Boolean(present) => Some(present),
            _ => None,
        }
    }
    /// The check of a declaration.
    fn check_undeclared(&self, name: Ident, span: Span) -> Result<(), ExecutionError> {
        if self.exists_here(&name) {
            return Err(self.error(
                span,
                "RedeclaredVariable",
                format!(
                    "Variable {:?} is already declared in this scope.",
                    name.as_str()
                ),
            ));
        }
        Ok(())
    }
    /// Set the nearest variable with this name, or a new variable in the current scope. A
    /// reducer does this for `it`.
    fn set_nearest(&mut self, name: Ident, value: TypedValue) {
        let nearest = self.session.scopes.find(self.scope, name);
        let current = self.scope;
        self.scope = nearest.unwrap_or(current);
        self.give(name, value, true);
        self.scope = current;
    }
    /// Take a step of a condition in a new scope.
    fn isolated(&mut self, step: &mut Steps) -> Result<Option<bool>, ExecutionError> {
        let frame = self.enter();
        let result = step(self);
        self.leave(frame);
        result
    }
}

#[allow(warnings, clippy::all)]
pub(super) mod generated {
    use super::super::exceptions::stops;
    use super::super::functions::skips_case;
    use super::*;
    use crate::command::LocationPart;
    use crate::standard_native::NativeBinding;
    /// The operations of the bindings have the names of the bindings.
    mod native {
        pub(crate) use crate::{
            benchmark::Benchmark,
            datetime_native::DateTimeNative as DateTime,
            ide_services::IdeService,
            location::LocationNative as Location,
            monitor::Monitor,
            reflective::Reflective,
            semver::SemVerNative as SemVer,
            standard_native::{HtmlIo, ParseErrorRecovery},
        };
    }
    include!(concat!(env!("OUT_DIR"), "/compiled.rs"));
}
