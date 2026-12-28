//! Compiled functions, and the operations that only compiled code needs.
//!
//! `src/compiler` writes Rust code for Rascal functions. The build links that code
//! (see `build.rs`). A module uses it if the module text is the text that was compiled.
//! Compiled code keeps local variables in Rust variables, and calls the evaluator for the
//! semantics of each operation. An assignment to a part of a value gives the evaluator the
//! syntax node of its target, and copies of the local variables in a temporary scope.
//!
//! The size of the compiled code depends on the form of the operations. An operation puts its
//! value in a variable of the caller, and its result fits in a register: `Done` or `Test`. An
//! `Arg` tells the operation to copy a variable or to take a value, so the caller has no copy.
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
/// An error in one pointer.
type Stop = Box<ExecutionError>;
type Done = Result<(), Stop>;
type Test = Result<bool, Stop>;
impl From<Stop> for ExecutionError {
    #[inline(never)]
    fn from(stop: Stop) -> Self {
        *stop
    }
}
#[inline(always)]
fn copy(value: &TypedValue) -> TypedValue {
    TypedValue {
        value: value.value.clone(),
        ty: value.ty.clone(),
    }
}
/// An argument of an operation.
enum Arg<'a> {
    /// The operation takes the value. The variable of the caller is then void.
    Take(&'a mut TypedValue),
    Copy(&'a TypedValue),
}
use Arg::{Copy, Take};
impl Arg<'_> {
    #[inline(always)]
    fn get(self) -> TypedValue {
        match self {
            Take(value) => std::mem::replace(value, void()),
            Copy(value) => copy(value),
        }
    }
    fn view(&self) -> &TypedValue {
        match self {
            Take(value) => value,
            Copy(value) => value,
        }
    }
}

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
    run: for<'a, 'b> fn(&'a mut Evaluator<'b>, &Expr, &mut TypedValue) -> Done,
}
/// `run` puts the result in its last argument. An uninitialized value rejects the call. Then the
/// next alternative gets the arguments.
pub(crate) struct CompiledFunction {
    pub start: usize,
    pub end: usize,
    pub assumptions: Assumptions,
    run: for<'a, 'b> fn(
        &'a mut Evaluator<'b>,
        &Function,
        &[TypedValue],
        &Call,
        &mut TypedValue,
    ) -> Done,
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
    run: |_, _, _, _, out| reject(out),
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

#[inline(always)]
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
const fn void() -> TypedValue {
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
fn to_int(value: &mut TypedValue) -> Integer {
    match std::mem::replace(&mut value.value, Value::Void) {
        Value::Integer(value) => value,
        other => panic!("Compiled code expected an integer, not {other:?}."),
    }
}
fn to_bool(value: &mut TypedValue) -> bool {
    match value.value {
        Value::Boolean(value) => value,
        _ => panic!("Compiled code expected a Boolean, not {value:?}."),
    }
}
fn to_str(value: &mut TypedValue) -> String {
    match std::mem::replace(&mut value.value, Value::Void) {
        Value::String(value) => value,
        other => panic!("Compiled code expected a string, not {other:?}."),
    }
}
fn text(value: &str) -> String {
    value.into()
}
fn set_text(place: &mut TypedValue, value: &str) {
    *place = string(value.into());
}
fn store(place: &mut TypedValue, value: Arg) {
    *place = value.get();
}
fn fill(place: &mut TypedValue, value: TypedValue) {
    *place = value;
}
/// Store the result of an operation of the evaluator.
fn put(place: &mut TypedValue, result: Result<TypedValue, ExecutionError>) -> Done {
    *place = result?;
    Ok(())
}
/// The variables for the parts of a tuple, or for the function and the arguments of a call.
#[inline(always)]
fn slots<const N: usize>() -> [TypedValue; N] {
    [const { void() }; N]
}
fn take_all(values: &mut [TypedValue]) -> Vec<TypedValue> {
    values.iter_mut().map(|value| Take(value).get()).collect()
}
fn tuple(place: &mut TypedValue, parts: &mut [TypedValue]) {
    *place = TypedValue::tuple(take_all(parts));
}
fn keyword(keywords: &mut crate::VecMap<TypedValue>, name: &str, value: Arg) {
    keywords.insert(name.into(), value.get());
}
fn name(k: &Ready, at: usize) -> Ident {
    k.name(at)
}
/// The type of `#T` and of `[T] input`.
fn type_operand(k: &Ready, node: usize) -> &Type {
    match &k.expr(node).kind {
        ExprKind::Reify(ty) | ExprKind::InlineParse(ty, _) => ty,
        _ => unreachable!(),
    }
}
fn accepts(f: &Function, args: &[TypedValue], at: usize) -> bool {
    args[at].value.matches(&f.parameter_types[at])
}
/// Read an argument. False: it does not have the type of the parameter.
fn formal(place: &mut TypedValue, f: &Function, args: &[TypedValue], at: usize) -> bool {
    let (value, ty) = (&args[at].value, &f.parameter_types[at]);
    let accepted = value.matches(ty);
    if accepted {
        let (value, ty) = (value.clone(), ty.clone());
        *place = TypedValue { value, ty };
    }
    accepted
}
fn int_formal(args: &[TypedValue], at: usize) -> Option<Integer> {
    match &args[at].value {
        Value::Integer(value) => Some(value.clone()),
        _ => None,
    }
}
fn bool_formal(args: &[TypedValue], at: usize) -> Option<bool> {
    match args[at].value {
        Value::Boolean(value) => Some(value),
        _ => None,
    }
}
fn str_formal(args: &[TypedValue], at: usize) -> Option<String> {
    match &args[at].value {
        Value::String(value) => Some(value.clone()),
        _ => None,
    }
}
/// The function of a call. The call reads the type only to reject `value`, or to accept a
/// location or a string. The other functions thus do not need a copy of their type.
fn callable(value: &Value, ty: &Type) -> TypedValue {
    let typed = matches!(value, Value::Location(_) | Value::String(_))
        || matches!(ty.unlabel(), Type::Value);
    let ty = if typed { ty.clone() } else { Type::Void };
    let value = match value {
        Value::Function(alternatives) => Value::Function(alternatives.clone()),
        _ => value.clone(),
    };
    TypedValue { value, ty }
}
/// The end of a function that does not accept the arguments.
fn reject(out: &mut TypedValue) -> Done {
    *out = unset(Type::Void);
    Ok(())
}
fn transfer(flow: Flow) -> ExecutionError {
    ExecutionError::Transfer(Box::new(flow))
}
fn skips(k: &Ready, pattern: usize, value: &TypedValue) -> bool {
    super::functions::skips_case(k.pattern(pattern), &value.value)
}
/// False: the evaluation of a value gave a runtime error.
fn computed(result: Done) -> Test {
    match result {
        Ok(()) => Ok(true),
        Err(error) if Evaluator::runtime_failure(&error) => Ok(false),
        Err(error) => Err(error),
    }
}
/// See `stops` in `exceptions`.
fn ends(result: &mut Done) -> bool {
    let outcome = std::mem::replace(result, Ok(())).map_err(|stop| *stop);
    let ends = super::exceptions::stops(&outcome);
    *result = outcome.map_err(Box::new);
    ends
}

/// The solutions of one pattern for one value.
struct Match {
    state: MatchState,
    /// The variables of the solution that `next` found.
    bound: Option<Bound>,
}
enum MatchState {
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
    const fn new() -> Self {
        Self::of(MatchState::Single(None))
    }
    const fn of(state: MatchState) -> Self {
        Self { state, bound: None }
    }
    /// Find the next solution. False: there is none.
    fn next(&mut self, e: &mut Evaluator) -> Test {
        self.bound = match &mut self.state {
            MatchState::Single(bound) => bound.take(),
            MatchState::Failed(_) => None,
            MatchState::Search(matcher) => e.matcher_next(matcher)?.map(Bound::Shared),
            MatchState::Regex(found) => {
                let next = found.cursor.next_with_range(e.interrupt, found.span);
                let next = next.map_err(|m| e.error(m.span, m.kind, m.message))?;
                next.map(|(bindings, range)| {
                    found.range = Some(range);
                    Bound::Shared(bindings)
                })
            }
        };
        Ok(self.bound.is_some())
    }
    /// The value of a variable of the solution.
    fn take(&mut self, k: &Ready, name: usize) -> TypedValue {
        let value = self.bound.as_mut().and_then(|b| b.find(k.name(name)));
        value.expect("The pattern sets this variable.")
    }
    /// Set the variables of the next solution in the current scope. False: there is none.
    fn set_next(&mut self, e: &mut Evaluator) -> Result<bool, ExecutionError> {
        let MatchState::Search(matcher) = &mut self.state else {
            unreachable!("The steps of a condition use the matcher.")
        };
        let next = e.matcher_next(matcher)?;
        e.install_matches(next.as_ref().unwrap_or_else(|| matcher.last_bindings()));
        Ok(next.is_some())
    }
    /// After the last solution, use the variables that the evaluator keeps.
    fn last(&mut self) {
        if self.bound.is_none() {
            self.bound = match std::mem::replace(&mut self.state, MatchState::Single(None)) {
                MatchState::Failed(bound) => Some(bound),
                MatchState::Search(matcher) => Some(Bound::Shared(matcher.last_bindings().clone())),
                MatchState::Single(_) | MatchState::Regex(_) => None,
            };
        }
    }
    /// Use the type parameters that the last solution of a formal parameter binds.
    fn bind_type_parameters(&self, e: &mut Evaluator) {
        if let MatchState::Search(matcher) = &self.state {
            e.dynamic_type_bindings.clone_from(matcher.dynamic_types());
        }
    }
    /// See `Matcher::steps`. Only a search counts its steps.
    fn steps(&self) -> u64 {
        match &self.state {
            MatchState::Search(matcher) => matcher.steps(),
            _ => 0,
        }
    }
    fn range(&self) -> Option<Range<usize>> {
        match &self.state {
            MatchState::Regex(found) => found.range.clone(),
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
fn is_leaving(result: &Done) -> bool {
    matches!(result, Err(stop)
        if matches!(&**stop, ExecutionError::Transfer(flow) if matches!(**flow, Flow::Leave)))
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
/// The elements of a generator.
struct Generator {
    source: Option<Enumeration>,
    next: usize,
    span: Span,
    /// See `is_single`.
    single: bool,
    /// The pattern accepts the last element.
    accepted: bool,
}
impl Generator {
    const fn new() -> Self {
        Self {
            source: None,
            next: 0,
            span: s(0, 0),
            single: false,
            accepted: false,
        }
    }
}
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
    fn add(&mut self, e: &Evaluator, value: Arg, span: Span) -> Done {
        let value = e.required_value(value.get(), span)?;
        self.widen(&value.ty);
        Ok(self.push(e, value.value, span)?)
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
    fn splice(&mut self, e: &Evaluator, value: Arg, span: Span) -> Done {
        let value = value.get();
        let (Type::List(element) | Type::Set(element)) = value.ty.unlabel() else {
            if matches!(value.value, Value::Void | Value::Uninitialized) {
                return Err(e
                    .error(
                        span,
                        "NonVoidTypeRequired",
                        "A splice must produce a value.",
                    )
                    .into());
            }
            self.widen(&value.ty);
            return Ok(self.push(e, value.value, span)?);
        };
        self.widen(element);
        let (Value::List(items) | Value::Set(items)) = value.value else {
            return Err(e
                .error(
                    span,
                    "UnexpectedType",
                    "The splice value does not match its declared collection type.",
                )
                .into());
        };
        for item in items {
            self.push(e, item, span)?;
        }
        Ok(())
    }
    fn finish(&mut self, place: &mut TypedValue) {
        let ty = Shared::from(std::mem::replace(&mut self.ty, Type::Void));
        let items = std::mem::take(&mut self.items).into();
        let (value, ty) = if self.set {
            (Value::Set(items), Type::Set(ty))
        } else {
            (Value::List(items), Type::List(ty))
        };
        *place = TypedValue { value, ty };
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
        (key, key_span): (&mut TypedValue, Span),
        value: &mut TypedValue,
        span: Span,
        unique: bool,
    ) -> Done {
        let (key, value) = (Take(key).get(), Take(value).get());
        self.key = self.key.lub(&key.ty);
        self.value = self.value.lub(&value.ty);
        let at = self
            .entries
            .find(&key.value)
            .map_err(|m| e.semantic(m, span))?;
        match at {
            Some(_) if unique => {
                return Err(e
                    .error(
                        key_span,
                        "MultipleKey",
                        "A map literal contains the same key more than once.",
                    )
                    .into())
            }
            Some(at) => *self.entries.value_mut(at) = value.value,
            None => self.entries.push_new((key.value, value.value)),
        }
        Ok(())
    }
    fn finish(&mut self, place: &mut TypedValue) {
        let MapCollector {
            entries,
            key,
            value,
        } = std::mem::replace(self, Self::new());
        let value = TypedValue {
            value: Value::Map(entries.into()),
            ty: Type::Map(Shared::from(key), Shared::from(value)),
        };
        *place = value;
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
    fn load(&self, place: &mut TypedValue, k: &Ready, name: usize, span: Span) -> Done {
        self.resolved(k.name(name), span, |value, ty| {
            let (value, ty) = (value.clone(), ty.clone());
            *place = TypedValue { value, ty };
        })
    }
    fn resolved(&self, name: Ident, span: Span, read: impl FnOnce(&Value, &Type)) -> Done {
        let scopes = &self.session.scopes;
        let Some(root) = scopes.root_without(self.scope, &[name]) else {
            if let Some(binding) = self.local_binding(name) {
                read(&binding.value, &binding.ty);
                return Ok(());
            }
            let value = self.resolve_name(name, span)?;
            read(&value.value, &value.ty);
            return Ok(());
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
                read(&value.value, &value.ty);
                return Ok(());
            }
        }
        // An assignment to a variable does not change `declarations`.
        if let Some(binding) = self.variable(name) {
            if !matches!(binding.value, Value::Uninitialized) {
                read(&binding.value, &binding.ty);
                return Ok(());
            }
        }
        let value = self.resolve_name(name, span)?;
        read(&value.value, &value.ty);
        if crate::scopes::split_qualified(&name).is_none() {
            let imports = match self.lookup(name) {
                None => Some(Some(imports.downgrade())),
                Some(declared) if declared.callable_declaration => Some(None),
                Some(_) => None,
            };
            if let Some(imports) = imports {
                let mut resolved = scopes.resolved.borrow_mut();
                resolved.names.insert(key, (imports, value));
            }
        }
        Ok(())
    }
    /// The binding of a name in a scope of a function, if no other scope adds a part to its
    /// value. The value of a nested function also contains the alternatives of the outer
    /// scopes and of the module. None: `resolve_name` finds the value or the error.
    fn local_binding(&self, name: Ident) -> Option<&Binding> {
        let scopes = &self.session.scopes;
        let mut found = None;
        let mut id = self.scope;
        loop {
            let scope = scopes.get(id);
            if scope.root == Some(id) {
                break;
            }
            if scope.has_imports() {
                return None;
            }
            if let Some(binding) = scope.bindings.get(name) {
                let variable = !binding.callable_declaration;
                let read = match binding.value {
                    Value::Uninitialized | Value::Constructor(_) => false,
                    Value::Function(_) => true,
                    _ => variable,
                };
                if found.is_some() || !read || crate::scopes::split_qualified(&name).is_some() {
                    return None;
                }
                found = Some(binding);
                if variable {
                    return found;
                }
            }
            id = scope.parent?;
        }
        let module = scopes.get(id);
        let alone = module.module_name.is_some()
            && !module.bindings.contains_key(name)
            && (!module.has_imports() || scopes.exporters(id, name).scopes.is_empty())
            && self.native_alternatives(name) == (false, false);
        found.filter(|_| alone)
    }
    /// The callee for a name that is not a local variable.
    fn callee(&self, place: &mut TypedValue, k: &Ready, name: usize, span: Span) -> Done {
        self.named_callee(place, k.name(name), span)
    }
    #[inline(always)]
    fn named_callee(&self, place: &mut TypedValue, name: Ident, span: Span) -> Done {
        self.resolved(name, span, |value, ty| *place = callable(value, ty))?;
        Ok(self.check_callee(place, span)?)
    }
    fn value_callee(&self, place: &mut TypedValue, value: &TypedValue, span: Span) -> Done {
        self.check_callee(value, span)?;
        *place = callable(&value.value, &value.ty);
        Ok(())
    }
    /// Call the first value with the other values.
    fn invoke(&mut self, place: &mut TypedValue, values: &mut [TypedValue], span: Span) -> Done {
        let mut keywords = crate::VecMap::new();
        self.invoke_with(place, values, &mut keywords, None, span, span.end)
    }
    fn invoke_with(
        &mut self,
        place: &mut TypedValue,
        values: &mut [TypedValue],
        keywords: &mut crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
        end: usize,
    ) -> Done {
        let (callee, args) = values.split_first_mut().expect("A call has a function.");
        self.at(span.start, end);
        let result = match &callee.value {
            Value::Function(alternatives)
                if matches!(callee.ty, Type::Void)
                    && matches!(&alternatives[..], [f] if self.is_direct(f, args)) =>
            {
                self.call_direct(alternatives, args, keywords, qualified, span)
            }
            _ => {
                let keywords = std::mem::take(keywords);
                let callee = Take(callee).get();
                self.call_with_keywords(callee, take_all(args), keywords, qualified, span)
            }
        };
        self.at(span.start, end);
        match result {
            Ok(value) => {
                *place = value;
                Ok(())
            }
            Err(mut error) => {
                if let ExecutionError::Thrown(error) = &mut error {
                    error.dispatch_mismatch = false;
                }
                Err(error.into())
            }
        }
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
    #[inline(always)]
    fn call_direct(
        &mut self,
        alternatives: &[FunctionCandidate],
        args: &mut [TypedValue],
        keywords: &mut crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check_stack(span)?;
        let f = &alternatives[0];
        match self.call_alternative(f, args, keywords, f.type_bindings.clone(), span) {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(ExecutionError::Transfer(flow)) if matches!(&*flow, Flow::Fail(n) if n.is_none() || *n == f.name) =>
                {}
            Err(error) => return Err(error),
        }
        let keywords = std::mem::take(keywords);
        self.no_alternative(alternatives, take_all(args), keywords, qualified, span)
    }
    pub(super) fn run_compiled(
        &mut self,
        compiled: &CompiledFunction,
        f: &Function,
        args: &[TypedValue],
        call: &Call,
    ) -> CompiledResult {
        let mut out = void();
        match (compiled.run)(self, f, args, call, &mut out) {
            Ok(()) if matches!(out.value, Value::Uninitialized) => Ok(None),
            Ok(()) => Ok(Some(out)),
            Err(stop) => Err(*stop),
        }
    }
    #[inline(always)]
    fn at(&mut self, start: usize, end: usize) {
        self.current_span = s(start, end);
    }
    /// `check`, with a small result.
    fn step(&self, span: Span) -> Done {
        Ok(self.check(span)?)
    }
    fn initialized(&self, value: &TypedValue, name: &str, span: Span) -> Done {
        if matches!(value.value, Value::Uninitialized) {
            return Err(self
                .error(
                    self.trim_span(span),
                    "UninitializedVariable",
                    format!("Variable {name:?} is not initialized."),
                )
                .into());
        }
        Ok(())
    }
    fn argument(&self, value: &TypedValue, span: Span) -> Done {
        if matches!(value.ty.unlabel(), Type::Void) {
            return Err(self
                .error(
                    span,
                    "UninitializedPatternMatch",
                    "A positional argument has type void.",
                )
                .into());
        }
        Ok(())
    }
    /// Store an argument of a call.
    #[inline(never)]
    fn pass(&self, place: &mut TypedValue, value: Arg, span: Span) -> Done {
        store(place, value);
        self.argument(place, span)
    }
    /// See `required_value`.
    fn required(&self, value: &TypedValue, span: Span) -> Done {
        if matches!(value.value, Value::Void | Value::Uninitialized) {
            self.required_value(void(), span)?;
        }
        Ok(())
    }
    /// The value of a declaration with an initializer.
    fn declared(&self, value: &mut TypedValue, ty: Type, span: Span) -> Done {
        if matches!(value.ty.unlabel(), Type::Void) || !value.matches(&ty) {
            let message = format!("The initializer must have type {}.", ty.name());
            return Err(self.error(span, "UnexpectedType", message).into());
        }
        value.ty = ty;
        Ok(())
    }
    fn declared_type(&mut self, place: &mut Type, k: &Ready, node: usize) -> Done {
        let statement = k.stmt(node);
        let StmtKind::Declare(ty, _) = &statement.kind else {
            unreachable!()
        };
        *place = self.resolve_type(ty, statement.span)?;
        Ok(())
    }
    /// Fill the holes of a concrete syntax tree with the variables in the scope.
    fn concrete(&mut self, place: &mut TypedValue, k: &Ready, node: usize) -> Done {
        let expression = k.expr(node);
        let ExprKind::Concrete(ty, parts, start) = &expression.kind else {
            unreachable!()
        };
        *place = self.concrete_expression(ty, parts, *start, expression.span)?;
        Ok(())
    }
    /// `assign` for a syntax node.
    fn assign_target(
        &mut self,
        place: &mut TypedValue,
        k: &Ready,
        node: usize,
        op: &str,
        rhs: Arg,
    ) -> Done {
        *place = self.assign(k.target(node), op, rhs.get(), self.current_span)?;
        Ok(())
    }
    /// Assign to a Rust variable. This is `assign` for a name, without the scope. After an
    /// error, the variable has its value only if `keep` is true.
    fn assign_local(
        &mut self,
        slot: &mut TypedValue,
        (inferred, keep): (bool, bool),
        op: &str,
        rhs: Arg,
        target: Span,
    ) -> Done {
        let rhs = rhs.get();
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
                let message = format!("The assignment must have type {}.", ty.name());
                return Err(self.error(span, "UnexpectedType", message).into());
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
        key: Arg,
        op: &str,
        rhs: Arg,
        spans: (Span, Span, Span),
    ) -> Done {
        let old = std::mem::replace(slot, void());
        let ty = old.ty.clone();
        let mut fits = inferred;
        let mut next = self.assign_element(
            (old, inferred),
            key.get(),
            op,
            rhs.get(),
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
                let message = format!("The assignment must have type {}.", ty.name());
                return Err(self.error(spans.2, "UnexpectedType", message).into());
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
        self.check(span)?;
        if grow_list(&mut held.value, &held.ty, inferred, rhs) {
            return Ok(true);
        }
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
    fn introduced(&self, value: &TypedValue, target: Span) -> Done {
        if matches!(value.value, Value::Void | Value::Uninitialized) {
            return Err(self
                .error(
                    self.trim_span(target),
                    "NonVoidTypeRequired",
                    "The assignment requires a value.",
                )
                .into());
        }
        Ok(())
    }
    /// The parts of a tuple for the assignment `<a, b> = value`.
    fn tuple_parts(&self, parts: &mut [&mut TypedValue], value: Arg, target: Span) -> Done {
        let value = value.get();
        let message = |kind, text: &str| Stop::from(self.error(target, kind, text));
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
        if values.len() != parts.len() {
            return Err(message(
                "UnexpectedType",
                "The tuple assignment arities do not match.",
            ));
        }
        for ((part, value), ty) in parts.iter_mut().zip(values).zip(types) {
            **part = TypedValue {
                value,
                ty: ty.unlabel().clone(),
            };
        }
        Ok(())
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
        Ok(Match::of(MatchState::Search(Box::new(Matcher::new(
            pattern.clone(),
            subject,
        )))))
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
            Match::of(if matched {
                MatchState::Single(Some(bound))
            } else {
                MatchState::Failed(bound)
            })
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
    fn match_value(&mut self, found: &mut Match, k: &Ready, pattern: usize, subject: Arg) -> Done {
        let (pattern, subject) = (k.pattern(pattern), subject.get());
        let (resolved, subject) = self.prepare_subject(pattern, subject, self.current_span)?;
        *found = self.matching(&resolved.pattern, resolved.single, subject)?;
        Ok(())
    }
    /// `pattern := subject` for a pattern that sets a variable in a runtime scope.
    fn match_shared(&mut self, found: &mut Match, k: &Ready, pattern: usize, subject: Arg) -> Done {
        let (pattern, subject) = (k.pattern(pattern), subject.get());
        let (resolved, subject) = self.prepare_subject(pattern, subject, self.current_span)?;
        *found = self.matching(&resolved.pattern, false, subject)?;
        Ok(())
    }
    /// A `switch` case.
    fn match_case(
        &mut self,
        found: &mut Match,
        k: &Ready,
        pattern: usize,
        subject: &TypedValue,
    ) -> Done {
        let resolved = self.resolved_pattern(k.pattern(pattern))?;
        *found = self.matching(&resolved.pattern, resolved.single, subject.clone())?;
        Ok(())
    }
    /// `enumeration` for a syntax node.
    fn enumerate(
        &mut self,
        k: &Ready,
        pattern: usize,
        subject: Arg,
        iterable: Span,
        span: Span,
    ) -> Result<Enumeration, ExecutionError> {
        self.enumeration(k.pattern(pattern), subject.get(), iterable, span)
    }
    fn generate(
        &mut self,
        items: &mut Generator,
        k: &Ready,
        pattern: usize,
        subject: Arg,
        iterable: Span,
        span: Span,
    ) -> Done {
        let (pattern, subject) = (k.pattern(pattern), subject.get());
        items.source = Some(self.enumeration(pattern, subject, iterable, span)?);
        items.span = span;
        Ok(())
    }
    /// Put the parts of the next element that the pattern accepts in variables. False: there
    /// is none. The pattern is a variable, or a tuple of variables and wildcards.
    fn next_item(&self, items: &mut Generator, parts: &mut [&mut TypedValue]) -> Test {
        let (values, ty, pattern) = items.source.as_ref().expect("The generator has a value.");
        while let Some(value) = values.get(items.next) {
            items.next += 1;
            items.accepted = false;
            self.check(items.span)?;
            if self.element(pattern, value, ty, parts)? {
                items.accepted = true;
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Match the next element. `shares`: the pattern sets a variable in a runtime scope.
    /// `steps`: the code needs the steps of the matcher.
    fn next_match(
        &mut self,
        items: &mut Generator,
        found: &mut Match,
        shares: bool,
        steps: bool,
    ) -> Test {
        let (values, ty, pattern) = items.source.as_ref().expect("The generator has a value.");
        let Some(value) = values.get(items.next) else {
            return Ok(false);
        };
        if items.next == 0 && (shares || !steps) {
            items.single = is_single(pattern, &mut Vec::new());
        }
        items.next += 1;
        self.check(items.span)?;
        *found = if shares {
            self.match_shared_element(pattern, items.single, value, ty)?
        } else {
            self.match_element(pattern, items.single, value, ty)?
        };
        Ok(true)
    }
    /// A formal parameter that is a pattern.
    fn match_formal(
        &mut self,
        found: &mut Match,
        f: &Function,
        args: &[TypedValue],
        at: usize,
    ) -> Done {
        let (pattern, actual) = (&f.parameters[at].pattern, &args[at]);
        let resolved = self.resolved_pattern(pattern)?;
        *found = self.matching(&resolved.pattern, resolved.single, actual.clone())?;
        if let MatchState::Search(matcher) = &mut found.state {
            matcher.bind_formal_types(self.dynamic_type_bindings.clone());
        }
        Ok(())
    }
    /// Select a case of a visit. False: the visit never tries the case for this value.
    fn visit_case(&mut self, found: &mut Match, visited: &mut Visited, index: usize) -> Test {
        let case = &visited.cases[index];
        self.check(case.span)?;
        self.current_span = case.span;
        visited.case = index;
        let Some(pattern) = &case.pattern else {
            return Ok(true);
        };
        if super::functions::skips_case(pattern, visited.value) {
            return Ok(false);
        }
        let resolved = self.resolved_pattern(pattern)?;
        let resolved = &*visited.pattern.insert(resolved);
        if let (true, R::Regex(program), Value::String(text)) =
            (visited.string, &*resolved.pattern.kind, visited.value)
        {
            let cursor = program
                .cursor(text.clone(), case.span)
                .map_err(|m| self.error(m.span, m.kind, m.message))?;
            *found = Match::of(MatchState::Regex(Box::new(RegexMatch {
                cursor,
                span: case.span,
                range: None,
            })));
            return Ok(true);
        }
        if resolved.single {
            if let Some(once) = self.match_once(&resolved.pattern, visited.value, None)? {
                *found = once;
                return Ok(true);
            }
        }
        let subject = TypedValue::plain(visited.value.clone());
        *found = self.matching(&resolved.pattern, false, subject)?;
        Ok(true)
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
    fn element(
        &self,
        pattern: &ResolvedPattern,
        value: &Value,
        ty: &Type,
        parts: &mut [&mut TypedValue],
    ) -> Result<bool, ExecutionError> {
        let part = |pattern: &ResolvedPattern, value: &Value, ty: Option<&Type>, place: &mut _| {
            let R::Bind { name, ty: expected } = &*pattern.kind else {
                unreachable!("The compiler selects this operation only for variables.")
            };
            if let Some(expected) = expected {
                if !dynamic_matches(value, expected, self.interrupt, pattern.span)
                    .map_err(|e| self.error(e.span, e.kind, e.message))?
                {
                    return Ok(false);
                }
            }
            if name.is_some() {
                let ty = match expected.as_ref().or(ty) {
                    Some(ty) => ty.clone(),
                    None => value.ty(),
                };
                let value = value.clone();
                *place = TypedValue { value, ty };
            }
            Ok(true)
        };
        let R::Tuple(fields) = &*pattern.kind else {
            return part(pattern, value, Some(ty), parts[0]);
        };
        let Value::Tuple(items) = value else {
            return Ok(false);
        };
        if items.len() != parts.len() {
            return Ok(false);
        }
        for ((field, item), place) in fields.iter().zip(items.iter()).zip(parts) {
            if !part(field, item, None, place)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // Operations
    /// The element of a map, or of a list or a tuple with an index from 0. This is the usual
    /// result of `subscript`, without copies. Some(None): the map does not have the key.
    /// None: `subscript` finds the value or the error.
    fn element_of<'a>(
        receiver: &'a TypedValue,
        key: &TypedValue,
    ) -> Option<Option<(&'a Value, &'a Type)>> {
        if let (Value::Map(entries), Type::Map(expected, element)) =
            (&receiver.value, receiver.ty.unlabel())
        {
            if !expected.is_subtype_of(&key.ty) && !key.ty.is_subtype_of(expected) {
                return None;
            }
            let at = entries.find(&key.value).ok()?;
            return Some(at.map(|at| (&entries[at].1, &**element)));
        }
        let (Value::Integer(Integer::Small(at)), Type::Int) = (&key.value, key.ty.unlabel()) else {
            return None;
        };
        let at = usize::try_from(*at).ok()?;
        match (&receiver.value, receiver.ty.unlabel()) {
            (Value::List(items), Type::List(element)) => Some(Some((items.get(at)?, element))),
            (Value::Tuple(items), Type::Tuple(types)) => {
                Some(Some((items.get(at)?, types.get(at)?.unlabel())))
            }
            _ => None,
        }
    }
    /// `receiver[key] ? otherwise`. False selects the other value.
    fn optional_element(
        &mut self,
        place: &mut TypedValue,
        receiver: &TypedValue,
        key: Arg,
        span: Span,
    ) -> Test {
        // A list relation of arity 1 has an error here.
        let relation = self.relation_keys_defined(receiver, 1, span).is_some();
        if let Some(element) = Self::element_of(receiver, key.view()).filter(|_| !relation) {
            if let Some((value, ty)) = element {
                let (value, ty) = (value.clone(), ty.clone());
                *place = TypedValue { value, ty };
            }
            return Ok(element.is_some());
        }
        let keys = [Some(key.get())];
        if !self.subscript_defined(receiver, &keys, span)? {
            return Ok(false);
        }
        computed(put(place, self.subscript(receiver, &keys, span)))
    }
    /// `receiver.name ? otherwise`. False selects the other value.
    fn optional_field(
        &mut self,
        place: &mut TypedValue,
        receiver: &TypedValue,
        name: &str,
        span: Span,
    ) -> Test {
        if !self.field_defined(receiver, name, span)? {
            return Ok(false);
        }
        computed(put(place, self.field_result(receiver, name, span)))
    }
    fn has_value(&mut self, value: &TypedValue, name: &str, span: Span) -> Test {
        Ok(self.field_defined(value, name, span)?)
    }
    /// `receiver[key]`
    fn select(&self, place: &mut TypedValue, receiver: &TypedValue, key: Arg, span: Span) -> Done {
        if let Some(Some((value, ty))) = Self::element_of(receiver, key.view()) {
            let (value, ty) = (value.clone(), ty.clone());
            *place = TypedValue { value, ty };
            return Ok(());
        }
        *place = self.subscript(receiver, &[Some(key.get())], span)?;
        Ok(())
    }
    fn field(
        &mut self,
        place: &mut TypedValue,
        receiver: &TypedValue,
        name: &str,
        span: Span,
    ) -> Done {
        *place = self.field_result(receiver, name, span)?;
        Ok(())
    }
    fn operate(&self, place: &mut TypedValue, op: &str, a: Arg, b: Arg, span: Span) -> Done {
        *place = self.binary_typed(op, a.get(), b.get(), span)?;
        Ok(())
    }
    /// An operator with a Boolean result.
    fn compare(&self, op: &str, a: Arg, b: Arg, span: Span) -> Test {
        // `binary_typed` has other rules for these values. The other values need no copies.
        let special = |value: &TypedValue| {
            matches!(
                value.value,
                Value::Function(_)
                    | Value::Composed(_)
                    | Value::Constructor(_)
                    | Value::Location(_)
                    | Value::DateTime(_)
                    | Value::Real(_)
                    | Value::Rational(_)
            ) || matches!(value.ty.unlabel(), Type::Syntax(_))
        };
        let (x, y) = (a.view(), b.view());
        if matches!(op, "==" | "!=") && !special(x) && !special(y) {
            let same = x.value.language_equal(&y.value);
            return Ok(same.map_err(|m| self.semantic(m, span))? == (op == "=="));
        }
        if matches!(op, "in" | "notin")
            && !matches!(x.ty.unlabel(), Type::Function(..) | Type::Overloaded(_))
        {
            let found = match (&y.value, y.ty.unlabel()) {
                (Value::List(items), Type::List(_)) | (Value::Set(items), Type::Set(_)) => {
                    Some(items.holds(&x.value))
                }
                (Value::Map(entries), Type::Map(..)) => {
                    Some(entries.find(&x.value).map(|at| at.is_some()))
                }
                _ => None,
            };
            if let Some(found) = found {
                return Ok(found.map_err(|m| self.semantic(m, span))? == (op == "in"));
            }
        }
        Ok(to_bool(&mut self.binary_typed(
            op,
            a.get(),
            b.get(),
            span,
        )?))
    }
    fn unary(&self, place: &mut TypedValue, op: &str, operand: Arg, span: Span) -> Done {
        *place = self.unary_value(op, operand.get(), span)?;
        Ok(())
    }
    /// See `truth`.
    fn is_true(&self, value: &TypedValue, span: Span) -> Test {
        Ok(self.truth(value, span)?)
    }
    fn is_defined(&self, k: &Ready, name: usize, span: Span) -> Test {
        Ok(self.name_defined(k.name(name), span)?)
    }
    fn asserts(&self, value: Arg, span: Span) -> Test {
        Ok(self.asserted(value.get(), span)?)
    }
    /// The error of a `throw` statement.
    fn throw(&self, value: Arg, span: Span) -> ExecutionError {
        match self.required_value(value.get(), span) {
            Ok(value) => self.thrown(value.value, span),
            Err(error) => error,
        }
    }
    /// See `caught`.
    fn catch(&self, result: &mut Done, body: Span) -> Option<TypedValue> {
        let mut outcome = std::mem::replace(result, Ok(())).map_err(|stop| *stop);
        let caught = self.caught(&mut outcome, body);
        *result = outcome.map_err(Box::new);
        caught
    }
    /// See `insert_text`.
    fn add_text(&self, value: Arg, text: &mut RenderedString, span: Span) -> Done {
        Ok(self.insert_text(value.get(), text, span)?)
    }
    fn has_field(&self, value: &TypedValue, name: &str, span: Span) -> Test {
        crate::fields::has(&value.value, &value.ty, name, &self.session.datatypes)
            .map_err(|error| self.error(self.trim_span(span), error.kind, error.message))
            .map_err(Box::new)
    }
    fn is_constructor(&self, value: &TypedValue, name: &str, span: Span) -> Test {
        has_constructor(&value.value, &value.ty, name).ok_or_else(|| {
            self.error(
                self.trim_span(span),
                "UnsupportedOperation",
                "The is operator requires a node or constructor value.",
            )
            .into()
        })
    }
    fn project(&self, place: &mut TypedValue, value: &TypedValue, k: &Ready, node: usize) -> Done {
        let node = k.expr(node);
        let ExprKind::Project(receiver, selectors) = &node.kind else {
            unreachable!()
        };
        *place = self.project_fields(value, receiver.span, selectors, node.span)?;
        Ok(())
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
        value: Arg,
        span: Span,
        statement: Span,
    ) -> Done {
        let closed = "$closed".into();
        let scope = self.session.scopes.get(frame.scope);
        if scope.bindings.contains_key(closed) {
            return Err(self
                .error(
                    statement,
                    "UnsupportedOperation",
                    "A finalized nonempty accumulation target cannot receive values.",
                )
                .into());
        }
        let value = self.appended(value.get(), span)?;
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
    fn append(&self, values: &mut Elements, value: Arg, span: Span) -> Done {
        values.push(self.appended(value.get(), span)?);
        Ok(())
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
        place: &mut TypedValue,
        k: &Ready,
        node: usize,
        subject: Arg,
        rules: &mut dyn FnMut(&mut Evaluator, &mut Visited) -> Result<Rule, Stop>,
    ) -> Done {
        let node = k.expr(node);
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
            let rule = rules(e, &mut visited).map_err(ExecutionError::from);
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
        let (label, subject) = (label.as_deref(), subject.get());
        *place = self.visit_value(label, *strategy, subject, cases, node.span, &mut run)?;
        Ok(())
    }
    /// Add a computed part to the text of a location.
    fn location_part(&self, uri: &mut String, value: Arg, span: Span) -> Done {
        match self.required_value(value.get(), span)?.value {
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
        let mut values = slots::<2>();
        self.named_callee(&mut values[0], name.into(), s(0, open))?;
        let count = 1 + arguments.iter().len();
        if let Some(texts) = arguments {
            let items = texts.iter().map(|text| Value::String(text.clone()));
            let ty = if texts.is_empty() {
                Type::Void
            } else {
                Type::Str
            };
            values[1] = TypedValue {
                value: Value::List(items.collect::<Elements>().into()),
                ty: Type::List(ty.into()),
            };
        }
        let mut result = void();
        self.invoke_with(
            &mut result,
            &mut values[..count],
            &mut crate::VecMap::new(),
            Some(name),
            s(0, end),
            end,
        )?;
        Ok(result)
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
            let mut out = void();
            (value.run)(self, e, &mut out)?;
            return match out.value {
                Value::Uninitialized => no_evaluator(),
                _ => Ok(out),
            };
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
    /// Check the result of the function.
    fn finish(&self, f: &Function, out: &mut TypedValue) -> Done {
        // `check_function_result` gives this result for a type without type parameters.
        if crate::generics::is_plain(&f.result)
            && !matches!(out.ty.unlabel(), Type::Void)
            && out.ty.is_subtype_of(&f.result)
            && out.value.matches(&f.result)
        {
            out.ty = f.result.clone();
            return Ok(());
        }
        let value = self.check_function_result(f, Take(out).get())?;
        *out = value;
        Ok(())
    }
    fn missing_return(&self, f: &Function) -> Done {
        Err(self
            .error(
                f.body.span(),
                "MissingReturn",
                "The function requires a return value.",
            )
            .into())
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
    fn give(&mut self, k: &Ready, name: usize, value: Arg, inferred: bool) {
        self.set(k.name(name), value.get(), inferred);
    }
    fn set(&mut self, name: Ident, value: TypedValue, inferred: bool) {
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
    fn take(&mut self, frame: &Frame, k: &Ready, name: usize) -> TypedValue {
        let scope = self.session.scopes.get_mut(frame.scope);
        let binding = scope
            .bindings
            .get_mut(k.name(name))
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
    fn bind(&mut self, found: &mut Match, name: Ident) {
        if let Some(value) = found.bound.as_mut().and_then(|bound| bound.find(name)) {
            self.set(name, value, true);
        }
    }
    /// Set the variables that the evaluator keeps after the last solution.
    fn bind_last(&mut self, found: &mut Match, names: &[Ident]) {
        found.last();
        names.iter().for_each(|name| self.bind(found, *name));
    }
    /// Copy the variables of the enclosing scope, for one solution of a reducer.
    fn copy_bindings(&mut self) {
        let scopes = &mut self.session.scopes;
        let parent = scopes.get(self.scope).parent.expect("A block is open.");
        let bindings = scopes.get(parent).bindings.clone();
        scopes.get_mut(self.scope).bindings = bindings;
    }
    /// The function value of a closure in the current scope.
    fn closure(&mut self, place: &mut TypedValue, k: &Ready, node: usize) -> Done {
        *place = self.lambda_expression(k.expr(node))?;
        Ok(())
    }
    /// Declare a nested function in the current scope.
    fn nested_function(&mut self, place: &mut TypedValue, k: &Ready, node: usize) -> Done {
        let Flow::Value(function) = self.function_statement(k.stmt(node))? else {
            unreachable!("A declaration has no control flow.")
        };
        *place = function;
        Ok(())
    }
    /// The value of `name?` for a keyword parameter of an enclosing function.
    fn is_present(&self, k: &Ready, presence: usize) -> Option<bool> {
        match self.lookup_variable(k.name(presence))?.value {
            Value::Boolean(present) => Some(present),
            _ => None,
        }
    }
    /// The check of a declaration.
    fn check_undeclared(&self, k: &Ready, name: usize, span: Span) -> Done {
        let name = k.name(name);
        if self.exists_here(&name) {
            let name = name.as_str();
            let message = format!("Variable {name:?} is already declared in this scope.");
            return Err(self.error(span, "RedeclaredVariable", message).into());
        }
        Ok(())
    }
    /// Set the nearest variable with this name, or a new variable in the current scope. A
    /// reducer does this for `it`.
    fn set_nearest(&mut self, k: &Ready, name: usize, value: TypedValue) {
        let name = k.name(name);
        let nearest = self.session.scopes.find(self.scope, name);
        let current = self.scope;
        self.scope = nearest.unwrap_or(current);
        self.set(name, value, true);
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
