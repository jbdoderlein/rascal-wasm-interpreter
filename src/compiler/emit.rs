//! Write the Rust code of one function.
//!
//! The code follows the evaluation order of the evaluator. Each intermediate value gets a
//! Rust variable. A condition writes its own code around the code for a solution, so a
//! pattern with more solutions becomes a loop.
use super::walk::{self, Node, Uses};
use crate::command::*;
use crate::name::Ident;
use crate::session::compiled::Ready;
use crate::{Source, Span};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

#[derive(Clone, Copy)]
pub(crate) enum Body<'a> {
    Expr(&'a Expr),
    Block(&'a Stmt),
    Other(Span),
}
impl<'a> From<&'a FunctionBody> for Body<'a> {
    fn from(body: &'a FunctionBody) -> Self {
        match body {
            FunctionBody::Memoized { body, .. } => (&**body).into(),
            FunctionBody::Expression(e) => Self::Expr(e),
            FunctionBody::Block(s) => Self::Block(s),
            other => Self::Other(other.span()),
        }
    }
}
impl Body<'_> {
    pub fn span(&self) -> Span {
        match self {
            Self::Expr(e) => e.span,
            Self::Block(s) => s.span,
            Self::Other(span) => *span,
        }
    }
}
pub(crate) struct Job<'a> {
    pub name: Option<Ident>,
    pub result: &'a Type,
    pub parameters: &'a [Parameter],
    pub keywords: &'a [KeywordParameter],
    pub guard: &'a [Clause],
    pub body: Body<'a>,
    /// The variables of the enclosing functions and of the module.
    pub outer: BTreeSet<Ident>,
    /// The body is the initial value of a variable or of a keyword, not a function.
    pub initial: bool,
    /// The initial value is a part of an assignment target or of a string pattern. It runs in
    /// the current scope of the function around it.
    pub part: bool,
}
pub(crate) struct Compiled<'a> {
    pub code: String,
    /// The table entry.
    pub entry: String,
    /// The offset and the reason for each part that the evaluator interprets.
    pub parts: Vec<(usize, String)>,
    /// The names that the environment must not have as a variable, and must not have at all.
    pub absent: [Vec<Ident>; 2],
    /// The expressions in assignment targets. Each one needs the code of an initial value.
    pub values: Vec<&'a Expr>,
    /// The names and the syntax nodes that the code uses.
    pub names: Vec<Ident>,
    pub nodes: Vec<usize>,
}

impl<'a> Job<'a> {
    /// Visit the parameters, the conditions, and the body.
    pub fn nodes(&self, visit: &mut dyn FnMut(Node<'a>)) {
        for parameter in self.parameters {
            visit(Node::Pattern(&parameter.pattern));
        }
        walk::clauses(self.guard, visit);
        match self.body {
            Body::Expr(e) => visit(Node::Expr(e)),
            Body::Block(s) => visit(Node::Stmt(s)),
            Body::Other(_) => {}
        }
    }
    /// Copy the syntax nodes that the code uses.
    pub fn constants(&self, names: Vec<Ident>, positions: &[usize]) -> Ready {
        Ready::new(names, positions, &|visit| {
            walk::clauses(self.guard, &mut |node| walk::nodes(node, visit));
            match self.body {
                Body::Expr(e) => walk::nodes(Node::Expr(e), visit),
                Body::Block(s) => walk::nodes(Node::Stmt(s), visit),
                Body::Other(_) => {}
            }
        })
    }
}

/// The reason why a part has no direct translation.
type Res<T> = Result<T, String>;
fn no<T>(reason: impl Into<String>) -> Res<T> {
    Err(reason.into())
}

/// The Rust type of a value. The first three also fix the Rascal type.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Int,
    Bool,
    Str,
    Any,
}
impl Kind {
    fn of(ty: &Type) -> Self {
        match ty {
            Type::Int => Self::Int,
            Type::Bool => Self::Bool,
            Type::Str => Self::Str,
            _ => Self::Any,
        }
    }
    /// Convert the code of a `TypedValue` to this kind. The code can be a variable.
    fn unwrap_any(self, code: &str) -> String {
        match self {
            Self::Int => format!("to_int(&mut {code})"),
            Self::Bool => format!("to_bool(&mut {code})"),
            Self::Str => format!("to_str(&mut {code})"),
            Self::Any => code.into(),
        }
    }
    fn to_any(self, code: &str) -> String {
        match self {
            Self::Int => format!("int({code})"),
            Self::Bool => format!("boolean({code})"),
            Self::Str => format!("string({code})"),
            Self::Any => code.into(),
        }
    }
}
#[derive(Clone)]
struct Variable {
    code: String,
    kind: Kind,
    /// The type follows the assigned values.
    inferred: bool,
    /// The declaration has no initializer.
    unset: bool,
    /// The declaration in the source.
    key: usize,
    /// The variable lives in a runtime scope, because a nested function can use it.
    /// `code` is then not used.
    shared: bool,
}
/// A block of the function. A runtime scope exists only if the block needs one.
#[derive(Clone)]
struct Scope {
    variables: BTreeMap<Ident, Variable>,
    /// The evaluator has a scope for the block. If not, the variables belong to the
    /// scope around it.
    real: bool,
    /// The block has a runtime scope.
    frame: bool,
    /// The evaluator has these names in the scope, but the code has no variable for them.
    leaked: BTreeSet<Ident>,
    /// The code that ends the accumulation of values in a runtime scope.
    accumulation: Option<String>,
    /// The scope belongs to a left operand of `||`.
    operand: bool,
    id: usize,
}
/// The scopes that the evaluator makes for the clauses of a condition.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// One scope for each clause.
    Shared,
    /// A reducer: also a new scope for each solution of the last clause.
    Fresh,
    /// `any`: no scopes.
    Any,
}
impl Scope {
    fn has(&self, name: Ident) -> bool {
        self.variables.contains_key(&name) || self.leaked.contains(&name)
    }
}
/// The place of the variables of a pattern.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// The current scope.
    Current,
    /// The current scope. After the last solution, the evaluator sets them again.
    Last,
    /// A new scope for each solution.
    Fresh,
    /// The scope of the call. A new solution removes the variables of the last one.
    Formal,
}
#[derive(Clone)]
struct Operand {
    code: String,
    kind: Kind,
    /// The code names a Rascal variable, so a use of the value copies it.
    variable: bool,
    /// The code is a Rust string literal.
    literal: bool,
}
impl Operand {
    fn new(code: impl Into<String>, kind: Kind) -> Self {
        Self {
            code: code.into(),
            kind,
            variable: false,
            literal: false,
        }
    }
    fn variable(code: impl Into<String>, kind: Kind) -> Self {
        Self {
            variable: true,
            ..Self::new(code, kind)
        }
    }
    fn owned(&self) -> String {
        if self.literal {
            format!("text({})", self.code)
        } else if self.kind == Kind::Any && !self.variable {
            format!("Take(&mut {}).get()", self.code)
        } else if self.variable && self.kind != Kind::Bool {
            format!("{}.clone()", self.code)
        } else {
            self.code.clone()
        }
    }
    fn any(&self) -> String {
        self.kind.to_any(&self.owned())
    }
    fn any_ref(&self) -> String {
        match self.kind {
            Kind::Any => format!("&{}", self.code),
            _ => format!("&{}", self.any()),
        }
    }
    /// The code of an `Arg`.
    fn arg(&self) -> String {
        match (self.kind, self.variable) {
            (Kind::Any, true) => format!("Copy(&{})", self.code),
            (Kind::Any, false) => format!("Take(&mut {})", self.code),
            _ => format!("Take(&mut {})", self.any()),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum ContextKind {
    For,
    While,
    DoWhile,
    If,
    /// A case of a `switch` or a `visit`, or a handler of a `try`. It catches each `fail`.
    Case,
    /// A string template. It is only a target of `append`.
    Text,
}
impl ContextKind {
    fn is_loop(self) -> bool {
        matches!(self, Self::For | Self::While | Self::DoWhile)
    }
}
/// A statement that can be the target of a control statement.
#[derive(Clone)]
struct Context {
    kind: ContextKind,
    /// The code is in the body. A jump in the condition of a loop has a target outside the
    /// loop, but an `append` there belongs to the loop.
    entered: bool,
    label: Option<Ident>,
    /// Each of these is code that ends with `break` and a label, or with `return`.
    leave: String,
    next: String,
    /// `fail` selects the next solution.
    fail: String,
    /// The error for a `break` or a `continue` without the label of the loop.
    unlabeled: String,
    /// The variable for the values of `append`.
    values: Option<String>,
}

struct Loop {
    label: Option<Ident>,
    span: Span,
    /// The variable for the values of `append`.
    values: Option<String>,
}

/// A Rust closure around a part of the function.
struct Closure {
    /// The closure contains the cases of a visit.
    visit: bool,
    /// The contexts before this position are outside the closure.
    depth: usize,
    /// The scopes before this position are outside the closure.
    scopes: usize,
    /// The variable that selects a target outside the closure.
    exit: String,
    exits: Vec<Exit>,
}
/// A target outside a closure.
#[derive(Clone, PartialEq)]
enum Exit {
    Return,
    /// The value of an `insert` for the visit around the closure.
    Insert,
    /// The code of a jump, and the position of its context. None: the complete function.
    Jump(String, Option<usize>),
}

/// The target `name[key]` or `name[key] ? default`.
struct Element<'a> {
    target: Span,
    name: Ident,
    receiver: Span,
    key: &'a Expr,
    default: Option<&'a Expr>,
}

const INTERPOLATED: &str = "Interpolated patterns in switch and visit require persistent \
     matcher state and are not supported.";

/// Code that runs in a Rust closure.
const CALL: &str = "(|e: &mut Evaluator| -> Result<_, Stop> {";
/// The place for the result of the function.
const OUT: &str = "(*out)";
/// Reject the call.
const REJECT: &str = "return reject(out);";
const END: &str = "})(&mut *e);";

type Solution<'s, 'a> = dyn FnMut(&mut Emitter<'a>) -> Res<()> + 's;
/// Write the code for one solution of a condition in `all`. The result is the code of a
/// Boolean that tells if the condition stops.
type Visitor<'s, 'a> = dyn FnMut(&mut Emitter<'a>) -> Res<String> + 's;

struct Emitter<'a> {
    source: &'a Source,
    job: &'a Job<'a>,
    out: String,
    next: usize,
    /// The number of scopes that the code opened.
    blocks: usize,
    scopes: Vec<Scope>,
    /// The number of scopes around the block of each label.
    labels: HashMap<String, usize>,
    contexts: Vec<Context>,
    closures: Vec<Closure>,
    names: Vec<Ident>,
    /// The position of each syntax node.
    positions: HashMap<*const (), usize>,
    nodes: Vec<usize>,
    /// The names that live in runtime scopes.
    shared: BTreeSet<Ident>,
    /// The names whose meaning depends on the state of the scopes. The code finds them with
    /// the rules of the evaluator.
    dynamic: BTreeSet<Ident>,
    /// The nested functions.
    functions: BTreeSet<Ident>,
    /// The function can have runtime scopes.
    framing: bool,
    /// The names that a part of an expression assigns.
    changing: BTreeSet<Ident>,
    no_variable: BTreeSet<Ident>,
    /// The names that the function assigns.
    assigned: BTreeSet<Ident>,
    /// An operand of `<==>` contains `append`, so the values are in runtime scopes.
    appending: bool,
    no_name: BTreeSet<Ident>,
    /// The declarations of variables that get values of different types.
    general: BTreeSet<usize>,
    restart: bool,
    /// The code can run again in the same scope of the evaluator.
    repeating: bool,
    /// The labels around the current statement.
    targets: Vec<Ident>,
    /// A nested function appends to a loop of this function, so the loops have runtime
    /// scopes for the values of `append`.
    accumulates: bool,
    /// The steps of a condition can borrow the local variables until the end of a block.
    lent: bool,
    fail_function: String,
    parts: Vec<(usize, String)>,
    strict: bool,
    values: Vec<&'a Expr>,
}

/// `strict`: a part without a direct translation is an error, and `Compiled::parts` lists it.
/// Then the code is not usable. `searched`: the names that the function finds at run time.
pub(crate) fn function<'a>(
    source: &'a Source,
    job: &'a Job<'a>,
    name: &str,
    strict: bool,
    searched: BTreeSet<Ident>,
) -> Res<Compiled<'a>> {
    if matches!(job.body, Body::Other(_)) {
        return no("native body");
    }
    let (mut general, mut dynamic) = (BTreeSet::new(), searched);
    if job.part {
        // The function around the part can also use its variables.
        job.nodes(&mut |node| dynamic.extend(Uses::of(node).own));
    }
    let mut appending = false;
    loop {
        let mut e = Emitter {
            source,
            job,
            out: String::new(),
            next: 0,
            blocks: 0,
            scopes: Vec::new(),
            labels: HashMap::new(),
            contexts: Vec::new(),
            closures: Vec::new(),
            names: Vec::new(),
            positions: HashMap::new(),
            nodes: Vec::new(),
            shared: BTreeSet::new(),
            dynamic: std::mem::take(&mut dynamic),
            functions: BTreeSet::new(),
            framing: false,
            changing: BTreeSet::new(),
            assigned: BTreeSet::new(),
            appending,
            no_variable: BTreeSet::new(),
            no_name: BTreeSet::new(),
            general: std::mem::take(&mut general),
            restart: false,
            repeating: false,
            targets: Vec::new(),
            accumulates: false,
            lent: false,
            fail_function: REJECT.into(),
            parts: Vec::new(),
            strict,
            values: Vec::new(),
        };
        let result = e.function();
        if e.restart {
            (general, dynamic, appending) = (e.general, e.dynamic, e.appending);
            continue;
        }
        result?;
        return Ok(e.finish(name));
    }
}
/// Leave the function with a control flow that has no target in it.
fn leave_code(flow: &str) -> String {
    format!("return Err(transfer({flow}).into());")
}
fn error_code(span: Span, kind: &str, message: &str) -> String {
    format!(
        "return Err(e.error({}, {kind:?}, {message:?}).into());",
        span_code(span)
    )
}
/// The place of a node number. A string literal in the code cannot contain this character.
fn node_mark(at: usize) -> String {
    format!("\u{1}{at}\u{1}")
}
/// The place where a jump can leave the runtime scope of a block.
fn leave_mark(id: usize) -> String {
    format!("LEAVE{id};\n")
}
fn has_parameter(ty: &Type) -> bool {
    crate::generics::has_parameters(ty)
}
/// The pattern can bind a type parameter of the function.
fn binds_type_parameters(pattern: &Pattern) -> bool {
    if let PatternKind::Typed(ty, _) | PatternKind::Becomes(Some(ty), ..) = &pattern.kind {
        if has_parameter(ty) {
            return true;
        }
    }
    let mut found = false;
    walk::children(Node::Pattern(pattern), &mut |child| {
        found |= matches!(child, Node::Pattern(p) if binds_type_parameters(p));
    });
    found
}
/// The evaluator can match the pattern without a search.
fn is_direct(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Wildcard | PatternKind::Name(_) => true,
        PatternKind::Typed(ty, _) => !has_parameter(ty),
        _ => false,
    }
}
fn node_address(node: Node) -> *const () {
    match node {
        Node::Expr(e) => e as *const Expr as *const (),
        Node::Stmt(s) => &s.kind as *const StmtKind as *const (),
        Node::Pattern(p) => &p.kind as *const PatternKind as *const (),
        Node::Target(t) => &t.kind as *const AssignableKind as *const (),
    }
}

impl<'a> Emitter<'a> {
    fn finish(mut self, name: &str) -> Compiled<'a> {
        self.parts.sort();
        let list = |names: Vec<&Ident>| {
            let names: Vec<_> = names.iter().map(|n| format!("{:?}", n.as_str())).collect();
            format!("&[{}]", names.join(", "))
        };
        // `Constants::of` visits the nodes in order.
        let mut order: Vec<_> = (0..self.nodes.len()).collect();
        order.sort_by_key(|at| self.nodes[*at]);
        let mut code = without_unread_spans(&self.out);
        for (sorted, at) in order.iter().enumerate() {
            code = code.replace(&node_mark(*at), &sorted.to_string());
        }
        let nodes = order.iter().map(|at| self.nodes[*at]).collect();
        let span = self.job.body.span();
        let head = if self.job.initial {
            format!(
                "{name}(e: &mut Evaluator, x: &Expr, out: &mut TypedValue) -> Done {{\nlet k = K{name}.of(x);"
            )
        } else {
            format!("{name}(e: &mut Evaluator, f: &Function, args: &[TypedValue], call: &Call, out: &mut TypedValue) -> Done {{\nlet k = K{name}.of(f);")
        };
        Compiled {
            code: format!("fn {head}\n{code}}}\n"),
            entry: if self.job.initial {
                format!(
                    "CompiledValue {{ start: {}, end: {}, run: {name} }},\n",
                    span.start, span.end
                )
            } else {
                format!(
                    "CompiledFunction {{ start: {}, end: {}, assumptions: Assumptions {{ \
                 no_variable: {}, no_name: {}, names: OnceLock::new() }}, run: {name} }},\n",
                    span.start,
                    span.end,
                    list(self.no_variable.difference(&self.no_name).collect()),
                    list(self.no_name.iter().collect()),
                )
            },
            values: self.values,
            absent: [&self.no_variable, &self.no_name].map(|n| n.iter().copied().collect()),
            parts: self.parts,
            names: self.names,
            nodes,
        }
    }

    // Output
    fn line(&mut self, code: impl AsRef<str>) {
        self.out.push_str(code.as_ref());
        self.out.push('\n');
    }
    fn fresh(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}{}", self.next)
    }
    /// Keep a value in a new Rust variable.
    fn keep(&mut self, code: impl AsRef<str>, kind: Kind) -> Operand {
        let name = self.fresh("t");
        self.line(format!("let {name} = {};", code.as_ref()));
        Operand::new(name, kind)
    }
    fn at(&mut self, span: Span) {
        let span = self.source.trim_end(span);
        self.line(format!("e.at({}, {});", span.start, span.end));
    }
    /// The arguments for a name: the constants of the function, and the position in them.
    fn name(&mut self, name: Ident) -> String {
        let at = self
            .names
            .iter()
            .position(|n| *n == name)
            .unwrap_or_else(|| {
                self.names.push(name);
                self.names.len() - 1
            });
        format!("k, {at}")
    }
    /// The code of an `Ident`.
    fn ident(&mut self, name: Ident) -> String {
        format!("name({})", self.name(name))
    }
    /// The arguments for a syntax node: the constants of the function, and the position in them.
    fn node(&mut self, node: Node) -> String {
        let position = self.positions[&node_address(node)];
        let at = self
            .nodes
            .iter()
            .position(|n| *n == position)
            .unwrap_or_else(|| {
                self.nodes.push(position);
                self.nodes.len() - 1
            });
        format!("k, {}", node_mark(at))
    }

    // Values
    /// A new variable for a value of kind `Any`.
    fn slot(&mut self) -> String {
        let name = self.fresh("r");
        self.line(format!("let mut {name} = Slot::new();"));
        name
    }
    /// Write an operation that puts a value in `place`.
    fn put(&mut self, place: &str, operation: &str, arguments: impl AsRef<str>) -> Operand {
        let arguments = arguments.as_ref();
        self.line(format!("e.{operation}(&mut {place}, {arguments})?;"));
        Operand::new(place, Kind::Any)
    }
    /// Put the result of an operation of the evaluator in `place`.
    fn put_result(&mut self, place: &str, code: impl AsRef<str>) -> Operand {
        self.line(format!("put(&mut {place}, {})?;", code.as_ref()));
        Operand::new(place, Kind::Any)
    }
    /// Put the value of an operand in `place`.
    fn store(&mut self, place: &str, operand: &Operand) {
        if operand.literal {
            self.line(format!("set_text(&mut {place}, {});", operand.code));
        } else if operand.kind != Kind::Any {
            self.line(format!("fill(&mut {place}, {});", operand.any()));
        } else if operand.code != place {
            self.line(format!("store(&mut {place}, {});", operand.arg()));
        }
    }

    // Variables
    /// The variable with this name. None: the code has no variable, or cannot know it.
    fn find(&self, name: Ident) -> Option<&Variable> {
        let known = |scope: &&Scope| scope.has(name);
        self.scopes.iter().rev().find(known)?.variables.get(&name)
    }
    /// The nearest scope with this name has it only in the evaluator.
    fn is_leaked(&self, name: Ident) -> bool {
        let scope = self.scopes.iter().rev().find(|scope| scope.has(name));
        scope.is_some_and(|scope| !scope.variables.contains_key(&name))
    }
    /// The variable with this name. If the code cannot know it, the name becomes dynamic.
    fn known(&mut self, name: Ident) -> Res<Option<Variable>> {
        if self.is_leaked(name) {
            self.search(name)?;
        }
        Ok(self.find(name).cloned())
    }
    /// The names stay in the scope of the evaluator, but the code has no variable for them.
    fn leak(&mut self, names: impl IntoIterator<Item = Ident>) {
        self.scopes.last_mut().unwrap().leaked.extend(names);
    }
    /// The names that are Rust variables.
    fn locals<'n>(&self, names: impl IntoIterator<Item = &'n Ident>) -> Vec<Ident> {
        let known = names
            .into_iter()
            .filter(|name| self.find(**name).is_some_and(|variable| !variable.shared));
        known.copied().collect()
    }
    fn declare(
        &mut self,
        name: Ident,
        kind: Kind,
        inferred: bool,
        unset: bool,
        key: usize,
    ) -> String {
        let code = self.variable(name);
        self.declare_as(name, &code, kind, inferred, unset, key);
        code
    }
    /// The Rust name of a new variable.
    fn variable(&mut self, name: Ident) -> String {
        let text: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        self.fresh(&format!("v_{text}_"))
    }
    /// The Rust variable `code` has the value of the new variable.
    fn declare_as(
        &mut self,
        name: Ident,
        code: &str,
        kind: Kind,
        inferred: bool,
        unset: bool,
        key: usize,
    ) {
        let variable = Variable {
            code: code.into(),
            kind,
            inferred,
            unset,
            key,
            shared: false,
        };
        self.add(name, variable);
    }
    fn add(&mut self, name: Ident, variable: Variable) {
        let scope = self.scopes.last_mut().unwrap();
        scope.variables.insert(name, variable);
    }
    /// Declare a variable that lives in the runtime scope of the current block.
    fn share(&mut self, name: Ident, mut kind: Kind) {
        self.need_frame();
        if self.dynamic.contains(&name) {
            kind = Kind::Any;
        }
        let variable = Variable {
            code: String::new(),
            kind,
            inferred: false,
            unset: false,
            key: 0,
            shared: true,
        };
        self.add(name, variable);
    }
    /// The current block needs a runtime scope.
    fn need_frame(&mut self) {
        let scope = self.scopes.iter_mut().rev().find(|scope| scope.real);
        scope.expect("A function has a scope.").frame = true;
    }
    /// The scope of the evaluator has a declaration of this name.
    fn declared_here(&self, name: Ident) -> bool {
        let real = self.scopes.iter().rposition(|scope| scope.real).unwrap();
        let mut scopes = self.scopes[real..].iter();
        scopes.any(|scope| scope.has(name))
    }
    fn is_shared(&self, pattern: &Pattern) -> bool {
        let names = Uses::of(Node::Pattern(pattern)).bound;
        !names.is_disjoint(&self.shared)
    }
    /// The variable needs a general Rust type. Write the function again with that type.
    fn generalize<T>(&mut self, key: usize) -> Res<T> {
        self.general.insert(key);
        self.restart = true;
        no("restart")
    }
    /// Find this name at run time. If the code does not yet do that, write the function
    /// again.
    fn search(&mut self, name: Ident) -> Res<()> {
        if self.dynamic.insert(name) {
            self.restart = true;
            return no("restart");
        }
        Ok(())
    }
    /// Run `write`, and undo its output if there is no translation.
    fn attempt<T>(&mut self, write: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let length = self.out.len();
        let scopes = self.scopes.clone();
        let (contexts, closures) = (self.contexts.len(), self.closures.len());
        let (names, nodes, parts) = (self.names.len(), self.nodes.len(), self.parts.len());
        let assumptions = (self.no_variable.clone(), self.no_name.clone());
        let repeating = self.repeating;
        let result = write(self);
        if result.is_err() {
            self.out.truncate(length);
            self.scopes = scopes;
            self.contexts.truncate(contexts);
            self.closures.truncate(closures);
            self.names.truncate(names);
            self.nodes.truncate(nodes);
            self.parts.truncate(parts);
            (self.no_variable, self.no_name) = assumptions;
            self.repeating = repeating;
        }
        result
    }
    /// Write code in a new scope of the evaluator.
    fn scoped<T>(&mut self, write: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        self.scope(true, false, write)
    }
    /// Write a block. `real`: the evaluator has a scope for it. `repeats`: the block can run
    /// more than one time in the scope around it.
    fn scope<T>(
        &mut self,
        real: bool,
        repeats: bool,
        write: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        let start = self.out.len();
        let repeating = !real && (repeats || self.repeating);
        let before = std::mem::replace(&mut self.repeating, repeating);
        self.open_scope(real);
        let result = write(self);
        let scope = self.close_scope(start);
        // The variables of a block without a scope stay in the scope around it.
        if let (false, Some(outer)) = (real, self.scopes.last_mut()) {
            outer.leaked.extend(scope.variables.into_keys());
            outer.leaked.extend(scope.leaked);
        }
        self.repeating = before;
        result
    }
    fn open_scope(&mut self, real: bool) {
        self.blocks += 1;
        self.scopes.push(Scope {
            variables: BTreeMap::new(),
            real,
            frame: false,
            leaked: BTreeSet::new(),
            accumulation: None,
            operand: false,
            id: self.blocks,
        });
    }
    /// End the block that starts at `start`. The code knows only now if the block needs a
    /// runtime scope.
    fn close_scope(&mut self, start: usize) -> Scope {
        let scope = self.scopes.pop().unwrap();
        if !self.framing || !scope.real {
            return scope;
        }
        let id = scope.id;
        let (mark, leave) = (leave_mark(id), format!("e.leave(frame{id});\n"));
        let code = self.out.split_off(start.min(self.out.len()));
        let part = self.job.part && self.scopes.is_empty();
        if scope.frame && !part {
            self.line(format!("let frame{id} = e.enter();"));
            self.out.push_str(&code.replace(&mark, &leave));
            self.out.push_str(&leave);
        } else {
            self.out.push_str(&code.replace(&mark, ""));
        }
        scope
    }
    /// Write the end of the runtime scopes from the position `outside`, before a jump.
    /// `tested`: the jump gives the value of a condition. The evaluator then does not leave
    /// the scope of a left operand of `||`.
    fn leave_scopes(&mut self, outside: usize, tested: bool) {
        if self.framing {
            for scope in self.scopes[outside..].iter().rev() {
                if scope.real && !(tested && scope.operand) {
                    self.out.push_str(&leave_mark(scope.id));
                }
                if let Some(end) = &scope.accumulation {
                    self.out.push_str(end);
                }
            }
        }
    }
    /// Write the start of a block with a label.
    fn open(&mut self, label: &str) {
        self.labels.insert(label.into(), self.scopes.len());
        self.line(format!("{label}: {{"));
    }
    /// Write code that ends with `break` and a label, or with `return`.
    fn go(&mut self, code: &str) {
        let label = code.rsplit_once("break ").map(|(_, label)| label);
        let outside = label.map_or(0, |label| self.labels[label.trim_end_matches(';')]);
        self.leave_scopes(outside, false);
        self.line(code);
    }

    // Function
    fn function(&mut self) -> Res<()> {
        let mut positions = HashMap::new();
        let mut at = 0;
        let mut changing = BTreeSet::new();
        let mut count = |node: Node| {
            positions.insert(node_address(node), at);
            at += 1;
            if let Node::Expr(e) = node {
                if let ExprKind::Visit { .. } | ExprKind::Statement(_) | ExprKind::Interpolated(_) =
                    e.kind
                {
                    changing.extend(Uses::of(node).assigned);
                }
            }
        };
        fn all<'n>(node: Node<'n>, count: &mut dyn FnMut(Node<'n>)) {
            count(node);
            walk::children(node, &mut |child| all(child, count));
        }
        let mut uses = Uses::default();
        for keyword in self.job.keywords {
            uses.add(Node::Expr(&keyword.default));
        }
        let defaults = self.effects(&uses);
        walk::clauses(self.job.guard, &mut |node| {
            all(node, &mut count);
            uses.add(node);
        });
        let body = match self.job.body {
            Body::Expr(e) => Node::Expr(e),
            Body::Block(s) => Node::Stmt(s),
            Body::Other(_) => unreachable!(),
        };
        all(body, &mut count);
        uses.add(body);
        if self.job.part && (uses.transfers || uses.returns) {
            let reason = "a jump in the target of an assignment or in a string pattern";
            return self.refuse(self.job.body.span(), reason);
        }
        self.positions = positions;
        self.changing = changing;
        self.framing =
            uses.nests || self.appending || !defaults.is_empty() || !self.dynamic.is_empty();
        self.accumulates = uses.appends || self.appending;
        self.assigned = uses.assigned;
        self.shared = uses.captured;
        self.shared.extend(defaults);
        self.shared.extend(self.dynamic.iter().copied());
        for keyword in self.job.keywords {
            if self.shared.contains(&keyword.name) {
                let presence = crate::session::keyword_presence_name(&keyword.name);
                self.shared.insert(presence.into());
            }
        }
        self.line(format!("e.step({})?;", span_code(self.job.body.span())));
        self.open_scope(true);
        let mut start = self.out.len();
        let job = self.job;
        if job.parameters.iter().all(|p| {
            matches!(
                p.pattern.kind,
                PatternKind::Typed(..) | PatternKind::Wildcard
            )
        }) {
            let mut shared = Vec::new();
            for (at, parameter) in job.parameters.iter().enumerate() {
                let PatternKind::Typed(ty, name) = &parameter.pattern.kind else {
                    continue;
                };
                let kind = if parameter.varargs {
                    Kind::Any
                } else {
                    Kind::of(ty)
                };
                let reject = format!("{{ {REJECT} }}");
                if name == "_" {
                    self.line(format!("if !accepts(f, args, {at}) {reject}"));
                } else if self.shared.contains(name) {
                    let value = self.slot();
                    self.line(format!("if !formal(&mut {value}, f, args, {at}) {reject}"));
                    shared.push((*name, kind, value));
                } else {
                    let code = self.declare(*name, kind, false, false, parameter.span.start);
                    let read = match kind {
                        Kind::Any => {
                            self.line(format!(
                                "let mut {code} = Slot::new();\n\
                                 if !formal(&mut {code}, f, args, {at}) {reject}"
                            ));
                            ""
                        }
                        Kind::Int => "int_formal",
                        Kind::Bool => "bool_formal",
                        Kind::Str => "str_formal",
                    };
                    if kind != Kind::Any {
                        self.line(format!(
                            "let Some(mut {code}) = {read}(args, {at}) else {reject};"
                        ));
                    }
                }
                if has_parameter(ty) {
                    self.line(format!(
                        "if !e.bind_type_parameters(&f.parameter_types[{at}], &args[{at}]) {reject}"
                    ));
                }
            }
            // A rejected call makes no runtime scope.
            start = self.out.len();
            for (name, kind, value) in shared {
                self.give(name, kind, &format!("Take(&mut {value})"), false);
            }
            if job.guard.is_empty() {
                self.keywords()?;
                self.body()?;
                self.close_scope(start);
                return Ok(());
            }
            self.guarded()?;
        } else {
            self.formals(0)?;
        }
        self.close_scope(start);
        self.line("reject(out)");
        Ok(())
    }
    /// The names that must live in the scope of the call, because a keyword default
    /// contains a nested function, or changes or sets a variable.
    fn effects(&self, uses: &Uses) -> BTreeSet<Ident> {
        let job = self.job;
        if !uses.nests
            && uses.assigned.is_empty()
            && !job.keywords.iter().any(|k| searches(&k.default))
        {
            return BTreeSet::new();
        }
        let names = [&uses.read, &uses.assigned, &uses.bound];
        let names = names.into_iter().flatten().copied();
        names.chain(job.keywords.iter().map(|k| k.name)).collect()
    }
    /// Declare a variable in the runtime scope, with the value of the argument `arg`.
    fn give(&mut self, name: Ident, kind: Kind, arg: &str, inferred: bool) {
        self.share(name, if inferred { Kind::Any } else { kind });
        let key = self.name(name);
        self.line(format!("e.give({key}, {arg}, {inferred});"));
    }
    /// Match the parameters from left to right. Each solution runs the body.
    fn formals(&mut self, at: usize) -> Res<()> {
        let job = self.job;
        let Some(parameter) = job.parameters.get(at) else {
            return self.guarded();
        };
        let found = self.fresh("m");
        self.pattern_names(&parameter.pattern)?;
        self.line(format!(
            "let mut {found} = Match::new();\ne.match_formal(&mut {found}, f, args, {at})?;"
        ));
        // The bindings of type parameters belong to one solution.
        let generic = binds_type_parameters(&parameter.pattern);
        // The evaluator removes the variables of the last solution.
        let mut later = Uses::default();
        for parameter in &job.parameters[at..] {
            later.add(Node::Pattern(&parameter.pattern));
        }
        later.bound.extend(job.keywords.iter().map(|k| k.name));
        match job.body {
            Body::Expr(e) => later.add(Node::Expr(e)),
            Body::Block(s) => later.add(Node::Stmt(s)),
            Body::Other(_) => {}
        }
        let restores = can_repeat(&parameter.pattern) && !later.bound.is_disjoint(&self.shared);
        let place = if restores {
            Place::Formal
        } else {
            Place::Current
        };
        let mut names = Vec::new();
        collect_names(&parameter.pattern, &mut names);
        if parameter.varargs {
            names.iter_mut().for_each(|(_, kind)| *kind = Kind::Any);
        }
        self.solutions_with(names, &found, &parameter.pattern, place, false, &mut |e| {
            if generic {
                e.line(format!("{found}.bind_type_parameters(e);"));
            }
            e.formals(at + 1)
        })
    }
    /// The evaluator computes the defaults of the keyword parameters.
    fn keywords(&mut self) -> Res<()> {
        let job = self.job;
        if job.keywords.is_empty() {
            return Ok(());
        }
        let mut uses = Uses::default();
        for keyword in job.keywords {
            uses.add(Node::Expr(&keyword.default));
        }
        const BIND: &str = "e.bind_keywords(&f.keywords, call.keywords, call.source, call.span)?;";
        if !self.effects(&uses).is_empty() {
            for keyword in job.keywords {
                let presence = crate::session::keyword_presence_name(&keyword.name);
                self.share(keyword.name, Kind::of(&keyword.ty));
                self.share(presence.into(), Kind::Bool);
            }
            self.line(BIND);
            let unknown = uses.own.iter().filter(|name| self.find(**name).is_none());
            let unknown: Vec<_> = unknown.copied().collect();
            self.leak(unknown);
            return Ok(());
        }
        self.line("let frame = e.enter();");
        for name in self.locals(&uses.read) {
            let variable = self.find(name).unwrap().clone();
            let key = self.name(name);
            let value = Operand::variable(&*variable.code, variable.kind).arg();
            self.line(format!("e.give({key}, {value}, false);"));
        }
        self.line(BIND);
        let mut shared = Vec::new();
        for keyword in job.keywords {
            let presence = crate::session::keyword_presence_name(&keyword.name).into();
            for (name, kind) in [
                (keyword.name, Kind::of(&keyword.ty)),
                (presence, Kind::Bool),
            ] {
                let key = self.name(name);
                if self.shared.contains(&name) {
                    let value = self.fresh("g");
                    self.line(format!("let mut {value} = e.take(&frame, {key});"));
                    shared.push((name, kind, value));
                    continue;
                }
                let code = self.declare(name, kind, false, false, keyword.span.start);
                let value = kind.unwrap_any(&format!("e.take(&frame, {key})"));
                self.line(format!("let mut {code} = {value};"));
            }
        }
        self.line("e.leave(frame);");
        for (name, kind, value) in shared {
            self.give(name, kind, &format!("Take(&mut {value})"), false);
        }
        Ok(())
    }
    fn guarded(&mut self) -> Res<()> {
        self.keywords()?;
        let job = self.job;
        let once = !matches!(job.body, Body::Block(s) if Uses::of(Node::Stmt(s)).transfers);
        self.clauses(job.guard, once, Mode::Shared, &mut |e| {
            let label = e.fresh("'body");
            let fail = format!("break {label};");
            let outer = std::mem::replace(&mut e.fail_function, fail);
            e.open(&label);
            e.body()?;
            e.line("}");
            e.fail_function = outer;
            Ok(())
        })
    }
    fn body(&mut self) -> Res<()> {
        match self.job.body {
            Body::Expr(expression) => self.return_expr(expression)?,
            Body::Block(statement) => {
                self.scope(false, false, |e| e.stmt(statement, None, None))?;
                if *self.job.result == Type::Void {
                    self.leave_scopes(0, false);
                    self.line("*out = void();\nreturn Ok(());");
                } else {
                    self.line("return e.missing_return(f);");
                }
            }
            Body::Other(_) => unreachable!(),
        }
        Ok(())
    }
    /// Return the value of an expression.
    fn return_expr(&mut self, expression: &'a Expr) -> Res<()> {
        let place = self.closures.is_empty().then_some(OUT);
        let value = self.expr_in(expression, place)?;
        self.result(&value);
        Ok(())
    }
    fn result(&mut self, value: &Operand) {
        if !self.closures.is_empty() {
            self.leave_closure(Exit::Return, Some(value.any()));
            return;
        }
        // The function does not use a local variable again.
        self.store(
            OUT,
            &Operand {
                variable: value.variable && self.lent,
                ..value.clone()
            },
        );
        self.leave_scopes(0, false);
        let checked = value.kind != Kind::Any && value.kind == Kind::of(self.job.result);
        if self.job.initial || checked {
            self.line("return Ok(());");
        } else {
            self.line("return e.finish(f, out);");
        }
    }

    // Closures
    /// `write` gives Rust closures, and sets the variable `result`. A jump from a closure to
    /// a target outside it becomes a special error in `result`. The code here continues
    /// the jump.
    fn closure(
        &mut self,
        visit: bool,
        result: &str,
        write: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        let exit = self.fresh("exit");
        let start = self.out.len();
        self.closures.push(Closure {
            visit,
            depth: self.contexts.len(),
            scopes: self.scopes.len(),
            exit: exit.clone(),
            exits: Vec::new(),
        });
        write(self)?;
        let exits = self.closures.pop().unwrap().exits;
        if exits.is_empty() {
            return Ok(());
        }
        let variables =
            format!("let (mut {exit}, mut {exit}_value) = (0usize, None::<TypedValue>);\n");
        self.out.insert_str(start, &variables);
        self.line(format!("if is_leaving(&{result}) {{\nmatch {exit} {{"));
        let value = format!("{exit}_value.take().unwrap()");
        for (at, target) in exits.into_iter().enumerate() {
            self.line(format!("{at} => {{"));
            match target {
                Exit::Return => self.result(&Operand::new(value.clone(), Kind::Any)),
                Exit::Insert => self.insert(value.clone()),
                Exit::Jump(code, target) => self.jump(code, target),
            }
            self.line("}");
        }
        self.line("_ => unreachable!(),\n}\n}");
        Ok(())
    }
    fn leave_closure(&mut self, target: Exit, value: Option<String>) {
        let closure = self.closures.last_mut().unwrap();
        let known = closure.exits.iter().position(|exit| *exit == target);
        let at = known.unwrap_or_else(|| {
            closure.exits.push(target);
            closure.exits.len() - 1
        });
        let exit = closure.exit.clone();
        if let Some(value) = value {
            self.line(format!("{exit}_value = Some({value});"));
        }
        self.line(format!("{exit} = {at};"));
        self.end_closure("return Err(leaving().into());");
    }
    /// Write a `return` from the closure.
    fn end_closure(&mut self, code: &str) {
        self.leave_scopes(self.closures.last().unwrap().scopes, false);
        self.line(code);
    }
    /// Write a jump to the context at `target`. None: the target is the complete function.
    fn jump(&mut self, code: String, target: Option<usize>) {
        let outside = |closure: &Closure| target.is_none_or(|target| target < closure.depth);
        if self.closures.last().is_some_and(outside) {
            self.leave_closure(Exit::Jump(code, target), None);
        } else {
            self.go(&code);
        }
    }
    /// Write the end of a visit case that replaces the value.
    fn insert(&mut self, value: String) {
        if self.closures.last().unwrap().visit {
            self.end_closure(&format!("return Ok(Rule::Insert({value}));"));
        } else {
            self.leave_closure(Exit::Insert, Some(value));
        }
    }

    // Statements
    /// Write a statement, and give its value to `sink`.
    fn block(&mut self, statements: &'a [Stmt], sink: Option<String>) -> Res<()> {
        let Some((last, first)) = statements.split_last() else {
            self.deliver(&sink, || "void()".into());
            return Ok(());
        };
        for statement in first {
            self.stmt(statement, None, None)?;
        }
        self.stmt(last, None, sink)
    }
    /// The body of a loop or a condition. Only a block has its own scope.
    fn nested(&mut self, statement: &'a Stmt, sink: Option<String>) -> Res<()> {
        self.line("{");
        self.scope(false, false, |e| e.stmt(statement, None, sink))?;
        self.line("}");
        Ok(())
    }
    /// Report a construct without a translation at its position. In linked mode, the evaluator
    /// interprets the complete function.
    fn refuse(&mut self, at: Span, reason: &str) -> Res<()> {
        if !self.strict {
            return no(reason);
        }
        self.parts.push((at.start, reason.into()));
        Ok(())
    }
    /// Set the variable for the value of the current statement.
    fn deliver(&mut self, sink: &Option<String>, value: impl FnOnce() -> String) {
        if let Some(sink) = sink {
            self.line(format!("fill(&mut {sink}, {});", value()));
        }
    }
    /// The value of a statement.
    fn value(&mut self, statement: &'a Stmt, place: Option<&str>) -> Res<Operand> {
        if let StmtKind::Expr(expression) = &statement.kind {
            return self.scoped(|e| e.expr_in(expression, place));
        }
        let sink = self.place(place);
        self.nested(statement, Some(sink.clone()))?;
        Ok(Operand::new(sink, Kind::Any))
    }
    /// Write an error that the evaluator gives for a statement.
    fn fail_with(&mut self, span: Span, kind: &str, message: &str) {
        self.line(error_code(span, kind, message));
    }
    fn stmt(&mut self, statement: &'a Stmt, label: Option<Ident>, sink: Option<String>) -> Res<()> {
        match &statement.kind {
            StmtKind::Empty => self.deliver(&sink, || "void()".into()),
            StmtKind::Block(statements) => {
                self.line("{");
                self.scoped(|e| e.block(statements, sink))?;
                self.line("}");
            }
            StmtKind::Expr(expression) => {
                self.line("{");
                self.scoped(|e| match &sink {
                    Some(sink) => e.expr_to(expression, sink),
                    None => e.expr(expression).map(|_| ()),
                })?;
                self.line("}");
            }
            StmtKind::Declare(ty, declarations) => {
                for (name, value) in declarations {
                    self.declaration(statement, ty, *name, value.as_ref(), &sink)?;
                }
            }
            StmtKind::Assign(target, op, value) => self.assignment(target, op, value, &sink)?,
            StmtKind::Return(_) if self.job.initial => {
                self.refuse(statement.span, "a return outside a function")?;
            }
            StmtKind::Return(value) => {
                self.line("{");
                match value {
                    Some(value) => self.return_expr(value)?,
                    None => self.result(&Operand::new("void()", Kind::Any)),
                }
                self.line("}");
            }
            StmtKind::If(clauses, yes, no) => {
                let done = self.fresh("'if");
                self.open(&done);
                let once = !Uses::of(Node::Stmt(yes)).transfers;
                self.scoped(|e| {
                    e.clauses(clauses, once, Mode::Shared, &mut |e| {
                        e.solution(ContextKind::If, label);
                        e.nested(yes, sink.clone())?;
                        e.go(&format!("break {done};"));
                        e.end_solution();
                        Ok(())
                    })
                })?;
                match no {
                    Some(no) => self.nested(no, sink)?,
                    None => self.deliver(&sink, || "void()".into()),
                }
                self.line("}");
            }
            StmtKind::For { .. } | StmtKind::While(..) | StmtKind::DoWhile(..) => {
                self.line("{");
                let value = self.looping(statement, label)?;
                self.deliver(&sink, || value);
                self.line("}");
            }
            StmtKind::Switch(subject, cases) => {
                self.switch(subject, cases)?;
                self.deliver(&sink, || "void()".into());
            }
            StmtKind::Labeled(label, inner) => {
                self.targets.push(*label);
                self.stmt(inner, Some(*label), sink)?;
                self.targets.pop();
            }
            StmtKind::Append(target, inner) => {
                self.append(*target, inner, statement.span, sink)?;
            }
            StmtKind::Break(target) | StmtKind::Continue(target) => {
                self.loop_control(statement, *target);
            }
            StmtKind::Fail(target) => self.failing(statement.span, *target)?,
            StmtKind::Throw(value) => {
                self.line("{");
                let operand = self.expr(value)?;
                let span = span_code(value.span);
                self.line(format!(
                    "return Err(e.throw({}, {span}).into());\n}}",
                    operand.arg()
                ));
            }
            StmtKind::Function { name, .. } => {
                self.need_frame();
                let node = self.node(Node::Stmt(statement));
                self.line("{");
                let place = sink.as_deref().unwrap_or("void()");
                self.line(format!("e.nested_function(&mut {place}, {node})?;"));
                self.line("}");
                self.share(*name, Kind::Any);
                self.functions.insert(*name);
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => self.try_statement(body, handlers, finally.as_deref(), sink)?,
            StmtKind::Solve(names, bound, body) => {
                self.solve(names, bound.as_ref(), body, statement.span, sink)?
            }
            StmtKind::Insert(_, inner) => {
                let visits = self.closures.iter().any(|closure| closure.visit);
                self.line("{");
                if !visits {
                    self.line("if e.visits.is_empty() {");
                    self.fail_with(
                        statement.span,
                        "UnguardedInsert",
                        "Insert requires an enclosing visit.",
                    );
                    self.line("}");
                }
                let value = self.value(inner, None)?;
                let value = format!("e.inserted({}, {})?", value.any(), span_code(inner.span));
                if visits {
                    self.insert(value);
                } else {
                    // A visit in the caller gets the value.
                    self.line(leave_code(&format!("Flow::Insert({value})")));
                }
                self.line("}");
            }
            StmtKind::Assert(condition, message) => {
                self.line("{");
                let passed = self.expr(condition)?;
                let passed = match passed.kind {
                    Kind::Bool => passed.code,
                    _ => format!(
                        "e.asserts({}, {})?",
                        passed.arg(),
                        span_code(statement.span)
                    ),
                };
                self.line(format!("if !{passed} {{"));
                let (value, span) = match message {
                    Some(message) => {
                        let value = self.expr(message)?.any();
                        (format!("Some({value})"), message.span)
                    }
                    None => ("None".into(), statement.span),
                };
                let span = span_code(span);
                self.line(format!(
                    "return Err(e.failed_assertion({value}, {span}).into());\n}}\n}}"
                ));
                self.deliver(&sink, || "boolean(true)".into());
            }
            StmtKind::LocalJavaDeclaration => self.fail_with(
                statement.span,
                "UnsupportedOperation",
                "Local Java declarations require Java interoperability.",
            ),
        }
        Ok(())
    }
    /// Start the code for one solution. A `fail` in it selects the next solution.
    fn solution(&mut self, kind: ContextKind, label: Option<Ident>) {
        let next = self.fresh("'next");
        self.contexts.push(Context {
            kind,
            entered: true,
            label,
            leave: String::new(),
            next: String::new(),
            fail: format!("break {next};"),
            unlabeled: String::new(),
            values: None,
        });
        self.open(&next);
    }
    fn end_solution(&mut self) {
        self.line("}");
        self.contexts.pop();
    }
    fn append(
        &mut self,
        target: Option<Ident>,
        inner: &'a Stmt,
        statement: Span,
        sink: Option<String>,
    ) -> Res<()> {
        let mut contexts = self.contexts.iter().rev();
        let context = contexts
            .find(|c| c.values.is_some() && (target.is_none() || c.label == target))
            .and_then(|c| c.values.clone());
        let span = span_code(inner.span);
        self.line("{");
        if let Some(values) = context {
            let value = self.value(inner, None)?;
            if let Some(sink) = &sink {
                self.copy_to(sink, &value);
            }
            self.line(format!(
                "e.append(&mut {values}, {}, {span})?;\n}}",
                value.arg()
            ));
            return Ok(());
        }
        // The target is outside the function, or a nested function also uses it.
        let target = match target {
            Some(target) => format!("Some({})", self.ident(target)),
            None => "None".into(),
        };
        let statement = span_code(self.source.trim_end(statement));
        let accumulator = self.fresh("accumulator");
        self.line(format!(
            "let {accumulator} = e.accumulator({target}, {statement})?;"
        ));
        let value = self.value(inner, None)?;
        if let Some(sink) = &sink {
            self.copy_to(sink, &value);
        }
        self.line(format!(
            "e.accumulate(&{accumulator}, {}, {span}, {statement})?;\n}}",
            value.arg()
        ));
        Ok(())
    }
    fn loop_control(&mut self, statement: &Stmt, target: Option<Ident>) {
        let is_break = matches!(statement.kind, StmtKind::Break(_));
        // A do-while loop does not look at the label.
        let catches = |c: &Context| match c.kind {
            ContextKind::DoWhile => c.entered,
            ContextKind::For | ContextKind::While => {
                c.entered && (target.is_none() || c.label == target)
            }
            _ => false,
        };
        let Some(at) = self.contexts.iter().rposition(catches) else {
            if self.contexts.iter().any(|c| c.kind.is_loop()) {
                let flow = if is_break { "Break" } else { "Continue" };
                let target = match target {
                    Some(target) => format!("Some({})", self.ident(target)),
                    None => "None".into(),
                };
                self.line(leave_code(&format!("Flow::{flow}({target})")));
            } else {
                self.fail_with(
                    statement.span,
                    "UnexpectedControlFlow",
                    "Loop control requires an enclosing loop.",
                );
            }
            return;
        };
        let context = &self.contexts[at];
        let code = if context.kind != ContextKind::DoWhile && context.label != target {
            context.unlabeled.clone()
        } else if is_break {
            context.leave.clone()
        } else {
            context.next.clone()
        };
        self.jump(code, Some(at));
    }
    fn failing(&mut self, span: Span, target: Option<Ident>) -> Res<()> {
        // The evaluator tests the label before it looks for the target.
        let labeled = target.is_some_and(|t| target != self.job.name && !self.targets.contains(&t));
        if labeled && !self.contexts.iter().any(|c| c.kind.is_loop()) {
            self.line("if e.visits.is_empty() {");
            self.fail_with(
                span,
                "UnguardedFail",
                "The fail label has no enclosing target.",
            );
            self.line("}");
        }
        let at = self.contexts.iter().rposition(|c| match c.kind {
            _ if !c.entered => false,
            ContextKind::Case => true,
            ContextKind::If | ContextKind::For => target.is_none() || c.label == target,
            ContextKind::While => c.label == target,
            ContextKind::DoWhile | ContextKind::Text => false,
        });
        if let Some(at) = at {
            self.jump(self.contexts[at].fail.clone(), Some(at));
            return Ok(());
        }
        if self.job.initial {
            return self.refuse(span, "a fail outside a function");
        }
        let Some(target) = target.filter(|_| target != self.job.name) else {
            self.jump(self.fail_function.clone(), None);
            return Ok(());
        };
        let target = self.ident(target);
        self.line(leave_code(&format!("Flow::Fail(Some({target}))")));
        Ok(())
    }
    fn declaration(
        &mut self,
        statement: &'a Stmt,
        ty: &Type,
        name: Ident,
        value: Option<&'a Expr>,
        sink: &Option<String>,
    ) -> Res<()> {
        if self.repeating || self.declared_here(name) {
            self.search(name)?;
        }
        let kind = Kind::of(ty);
        let dynamic = self.dynamic.contains(&name);
        let key = value.map_or(statement.span.start, |v| v.span.start);
        let typed = kind == Kind::Any || value.is_none() || dynamic;
        let result = self.variable(name);
        let start = self.out.len();
        self.line("{");
        if typed {
            let node = self.node(Node::Stmt(statement));
            self.line(format!(
                "let mut ty = Type::Void;\ne.declared_type(&mut ty, {node})?;"
            ));
        }
        if dynamic {
            self.need_frame();
            let name = self.name(name);
            let span = span_code(statement.span);
            self.line(format!("e.check_undeclared({name}, {span})?;"));
        }
        let Some(value) = value else {
            self.line(format!("fill(&mut {result}, unset(ty));\n}}"));
            self.out
                .insert_str(start, &format!("let mut {result} = Slot::new();\n"));
            self.deliver(sink, || "void()".into());
            if self.shared.contains(&name) {
                self.give(name, kind, &format!("Take(&mut {result})"), false);
            } else {
                self.declare_as(name, &result, Kind::Any, false, true, key);
            }
            return Ok(());
        };
        let span = span_code(value.span);
        let operand = self.expr_in(value, (kind == Kind::Any).then_some(&result))?;
        let head = if kind == Kind::Any {
            self.store(&result, &operand);
            self.line(format!("e.declared(&mut {result}, ty, {span})?;\n}}"));
            "Slot::new();\n"
        } else {
            if operand.kind == kind {
                self.line(operand.owned());
            } else {
                let slot = self.slot();
                self.store(&slot, &operand);
                self.line(format!(
                    "e.declared(&mut {slot}, Type::{kind:?}, {span})?;\n{}",
                    kind.unwrap_any(&slot)
                ));
            }
            self.line("};");
            ""
        };
        self.out
            .insert_str(start, &format!("let mut {result} = {head}"));
        if let Some(sink) = sink {
            self.store(sink, &Operand::variable(&*result, kind));
        }
        if self.shared.contains(&name) {
            let value = Operand::new(result, kind).arg();
            self.give(name, kind, &value, false);
        } else {
            self.declare_as(name, &result, kind, false, false, key);
        }
        Ok(())
    }
    /// Copy the value of an operand to `sink`.
    fn copy_to(&mut self, sink: &str, operand: &Operand) {
        let operand = Operand {
            variable: true,
            ..operand.clone()
        };
        self.store(sink, &operand);
    }
    fn assignment(
        &mut self,
        target: &'a Assignable,
        op: &str,
        value: &'a Expr,
        sink: &Option<String>,
    ) -> Res<()> {
        match &target.kind {
            AssignableKind::Name(name) => {
                let variable = self.known(*name)?;
                let known = matches!(op, "=" | "?=") && !self.repeating && !self.is_outer(*name);
                if self.functions.contains(name) || variable.is_none() && !known {
                    // The evaluator finds a variable outside the function, adds one to the
                    // current scope, or gives an error.
                    self.search(*name)?;
                }
                match variable {
                    Some(variable) if !variable.shared => {
                        self.line("{");
                        let operand = self.expr(value)?;
                        self.assign_local(*name, target.span, op, &operand)?;
                        if let Some(sink) = sink {
                            self.store(sink, &Operand::variable(&*variable.code, variable.kind));
                        }
                        self.line("}");
                    }
                    None if !self.dynamic.contains(name) => {
                        let result = self.variable(*name);
                        let start = self.out.len();
                        let operand = self.expr_in(value, Some(&result))?;
                        let head = format!(
                            "let mut {result} = Slot::new();
"
                        );
                        self.out.insert_str(start, &head);
                        let kind = self.introduced_kind(target.span.start, operand.kind);
                        if kind == Kind::Any {
                            self.store(&result, &operand);
                        } else {
                            self.line(format!("let mut {result} = {};", operand.owned()));
                        }
                        if operand.kind == Kind::Any {
                            let span = span_code(target.span);
                            self.line(format!("e.introduced(&{result}, {span})?;"));
                        }
                        if let Some(sink) = sink {
                            self.store(sink, &Operand::variable(&*result, kind));
                        }
                        self.introduce(*name, target.span, kind, &result);
                    }
                    _ => self.assign_node(target, op, value, sink)?,
                }
            }
            AssignableKind::Tuple(targets)
                if op == "=" && sink.is_none() && self.are_simple(targets) =>
            {
                self.tuple_assignment(target, targets, value)?;
            }
            _ => match self.element(target).filter(|_| sink.is_none()) {
                Some(element) => self.assign_element(element, op, value)?,
                None => self.assign_node(target, op, value, sink)?,
            },
        }
        Ok(())
    }
    /// The enclosing functions or the module have a variable with this name.
    fn is_outer(&self, name: Ident) -> bool {
        self.job.outer.contains(&name)
    }
    /// Each target is a variable that the code knows, or a new variable.
    fn are_simple(&self, targets: &[Assignable]) -> bool {
        targets.iter().all(|target| match &target.kind {
            AssignableKind::Name(name) => {
                !self.functions.contains(name)
                    && !self.is_leaked(*name)
                    && (self.find(*name).is_some() || !self.repeating && !self.is_outer(*name))
            }
            _ => false,
        })
    }
    /// The target is an element of a Rust variable, and the code can own the collection.
    fn element(&self, target: &'a Assignable) -> Option<Element<'a>> {
        let (target, default) = match &target.kind {
            AssignableKind::Default(target, default) => (&**target, Some(default)),
            _ => (target, None),
        };
        let AssignableKind::Index(receiver, key) = &target.kind else {
            return None;
        };
        let AssignableKind::Name(name) = receiver.kind else {
            return None;
        };
        let changes = |e: &Expr| Uses::of(Node::Expr(e)).assigned.contains(&name);
        // A handler can read the variable after an error.
        let variable = self.find(name)?;
        if variable.shared
            || variable.kind != Kind::Any
            || self.keeps_variables()
            || is_wildcard(key)
            || changes(key)
            || default.is_some_and(changes)
        {
            return None;
        }
        Some(Element {
            target: target.span,
            name,
            receiver: receiver.span,
            key,
            default,
        })
    }
    fn assign_element(&mut self, element: Element<'a>, op: &str, value: &'a Expr) -> Res<()> {
        let variable = self.find(element.name).unwrap().clone();
        let slot = &variable.code;
        let check = if variable.unset {
            let (name, span) = (element.name, span_code(element.receiver));
            format!("e.initialized(&{slot}, {:?}, {span})?;\n", name.as_str())
        } else {
            String::new()
        };
        let index = span_code(element.key.span);
        let assign = |key: &str, op: &str, value: &str| {
            format!(
                "e.assign_local_element(&mut {slot}, {}, {key}, {op:?}, {value}, ({}, {index}, span))?;",
                variable.inferred,
                span_code(element.target)
            )
        };
        self.line("{");
        let rhs = self.expr(value)?;
        let rhs = Operand::new(self.hold(&rhs), Kind::Any);
        self.line("let span = e.current_span;");
        let Some(default) = element.default else {
            self.line(check);
            let key = self.expr(element.key)?;
            let key = self.arg_beside(&key, slot);
            self.line(assign(&key, op, &rhs.arg()));
            self.line("}");
            return Ok(());
        };
        let key = self.expr(element.key)?;
        let key = Operand::new(self.hold(&key), Kind::Any);
        self.line(format!(
            "{check}if e.key_defined(&{slot}, &{}, {index})? {{",
            key.code
        ));
        // The evaluator computes the key again for each access.
        let again = |e: &mut Self| -> Res<String> {
            if is_repeatable(element.key) {
                Ok(key.arg())
            } else {
                let key = e.expr(element.key)?;
                Ok(e.arg_beside(&key, slot))
            }
        };
        let first = again(self)?;
        self.line(assign(&first, op, &rhs.arg()));
        self.line("} else {");
        let next = self.slot();
        let initial = self.expr(default)?.any();
        self.put_result(
            &next,
            format!(
                "e.assignment_value(Some({initial}), {op:?}, {}, span)",
                rhs.any()
            ),
        );
        let second = again(self)?;
        self.line(assign(&second, "=", &format!("Take(&mut {next})")));
        self.line("}\n}");
        Ok(())
    }
    /// The code is in a `try` statement, so an error does not always leave the function.
    fn keeps_variables(&self) -> bool {
        self.closures.iter().any(|closure| !closure.visit)
    }
    fn introduced_kind(&self, key: usize, kind: Kind) -> Kind {
        if self.general.contains(&key) {
            Kind::Any
        } else {
            kind
        }
    }
    /// The Rust variable `code` has the first value of a new variable.
    fn introduce(&mut self, name: Ident, target: Span, kind: Kind, code: &str) {
        self.no_name.insert(name);
        if self.shared.contains(&name) {
            let value = Operand::new(code, kind).arg();
            self.give(name, Kind::Any, &value, true);
        } else {
            self.declare_as(name, code, kind, true, false, target.start);
        }
    }
    /// Assign an operand to a Rust variable.
    fn assign_local(&mut self, name: Ident, target: Span, op: &str, operand: &Operand) -> Res<()> {
        let variable = self.find(name).unwrap().clone();
        let code = &variable.code;
        let same = operand.kind == variable.kind;
        match (variable.kind, op) {
            // The operand can be a copy of the variable itself.
            (Kind::Any, _) => {
                let value = self.arg_beside(operand, code);
                self.line(format!(
                    "e.assign_local(&mut {code}, ({}, {}), {op:?}, {value}, {})?;",
                    variable.inferred,
                    self.keeps_variables(),
                    span_code(target)
                ));
            }
            (_, "=") if same => self.line(format!("{code} = {};", operand.owned())),
            (_, "?=") if same => {}
            (Kind::Int, "+=" | "-=" | "*=") if same => {
                self.line(format!("{code} = &{code} {} &{};", &op[..1], operand.code))
            }
            _ if variable.inferred => return self.generalize(variable.key),
            (kind, _) => {
                let old = kind.to_any(&format!("{code}.clone()"));
                self.line(format!(
                    "let mut v = {old};\ne.assign_local(&mut v, (false, false), {op:?}, {}, {})?;\n{code} = {};",
                    operand.arg(),
                    span_code(target),
                    kind.unwrap_any("v")
                ));
            }
        }
        Ok(())
    }
    fn tuple_assignment(
        &mut self,
        target: &Assignable,
        targets: &'a [Assignable],
        value: &'a Expr,
    ) -> Res<()> {
        let parts: Vec<_> = targets.iter().map(|_| self.fresh("p")).collect();
        for part in &parts {
            self.line(format!("let mut {part} = Slot::new();"));
        }
        self.line("{");
        let operand = self.expr(value)?;
        self.line(format!(
            "e.tuple_parts(&mut [&mut {}], {}, {})?;\n}}",
            parts.join(", &mut "),
            operand.arg(),
            span_code(target.span)
        ));
        for (target, part) in targets.iter().zip(parts) {
            let AssignableKind::Name(name) = &target.kind else {
                unreachable!()
            };
            match self.find(*name).map(|variable| variable.shared) {
                Some(false) => {
                    self.assign_local(*name, target.span, "=", &Operand::new(part, Kind::Any))?;
                }
                Some(true) => {
                    let node = self.node(Node::Target(target));
                    self.line(format!(
                        "e.assign_target(&mut void(), {node}, \"=\", Take(&mut {part}))?;"
                    ));
                }
                None if self.dynamic.contains(name) => {
                    self.need_frame();
                    let node = self.node(Node::Target(target));
                    self.line(format!(
                        "e.assign_target(&mut void(), {node}, \"=\", Take(&mut {part}))?;"
                    ));
                }
                None => {
                    let span = span_code(target.span);
                    self.line(format!("e.introduced(&{part}, {span})?;"));
                    self.introduce(*name, target.span, Kind::Any, &part);
                }
            }
        }
        Ok(())
    }
    /// Compute the value here, and let the evaluator assign it.
    fn assign_node(
        &mut self,
        target: &'a Assignable,
        op: &str,
        value: &'a Expr,
        sink: &Option<String>,
    ) -> Res<()> {
        if self.strict {
            fn values<'a>(node: Node<'a>, found: &mut Vec<&'a Expr>) {
                match node {
                    Node::Expr(e) => found.push(e),
                    node => walk::children(node, &mut |child| values(child, found)),
                }
            }
            values(Node::Target(target), &mut self.values);
        }
        let uses = Uses::of(Node::Target(target));
        // `function` reports a jump in a standalone program.
        if !self.strict && (uses.transfers || uses.returns) {
            return no("a jump in the target of an assignment");
        }
        let mut adds = false;
        // An index can also set a variable, for example with `:=`.
        for name in uses.assigned.union(&uses.bound) {
            let unknown = self.known(*name)?.is_none() || self.functions.contains(name);
            if unknown || self.dynamic.contains(name) {
                self.search(*name)?;
                adds = true;
            }
        }
        if adds {
            // The assignment can add a variable to the current scope, so a temporary scope
            // is not possible.
            self.need_frame();
            for name in self.locals(uses.read.union(&uses.assigned)) {
                self.search(name)?;
            }
        }
        let node = self.node(Node::Target(target));
        self.line("{");
        let operand = self.expr(value)?;
        // The temporary scope takes the values of the variables.
        let rhs = Operand::new(self.hold(&operand), Kind::Any).arg();
        let place = sink.as_deref().unwrap_or("void()");
        let call = format!("e.assign_target(&mut {place}, {node}, {op:?}, {rhs})");
        self.with_locals(&uses, &call)?;
        self.line("}");
        Ok(())
    }
    /// Write a call that reads the local variables from a temporary scope.
    /// The call has type `Done`.
    fn with_locals(&mut self, uses: &Uses, call: &str) -> Res<()> {
        let mut names: BTreeSet<_> = uses.read.union(&uses.assigned).copied().collect();
        // `name?` reads the presence of a keyword parameter.
        for name in &uses.read {
            names.insert(crate::session::keyword_presence_name(name).into());
        }
        for name in &names {
            self.known(*name)?;
        }
        let locals = self.locals(&names);
        if locals.is_empty() {
            self.line(format!("{call}?;"));
            return Ok(());
        }
        self.line("let frame = e.enter();");
        let mut changed = Vec::new();
        for name in &locals {
            let variable = self.find(*name).unwrap().clone();
            let key = self.name(*name);
            let mut value = Operand::variable(&*variable.code, variable.kind);
            if uses.assigned.contains(name) {
                if variable.inferred && variable.kind != Kind::Any {
                    return self.generalize(variable.key);
                }
                changed.push((variable.clone(), key.clone()));
                value.variable = variable.kind != Kind::Any;
            }
            let (value, inferred) = (value.arg(), variable.inferred);
            self.line(format!("e.give({key}, {value}, {inferred});"));
        }
        self.line(format!("let result = {call};"));
        for (variable, key) in changed {
            let value = variable.kind.unwrap_any(&format!("e.take(&frame, {key})"));
            self.line(format!("{} = {value};", variable.code));
        }
        self.line("e.leave(frame);\nresult?;");
        Ok(())
    }
    /// Start a target of `append`. The result is the variable with the values.
    fn begin_values(&mut self, label: Option<Ident>) -> String {
        let values = self.fresh("values");
        if self.accumulates {
            let label = match label {
                Some(label) => format!("Some({:?})", label.as_str()),
                None => "None".into(),
            };
            self.line(format!("let {values} = e.begin_accumulation({label});"));
            let scope = self.scopes.last_mut().unwrap();
            scope.accumulation = Some(format!("e.end_accumulation(&{values});\n"));
        } else {
            self.line(format!("let mut {values} = Elements::default();"));
        }
        values
    }
    /// Write a loop. The result is the code of its value.
    fn looping(&mut self, statement: &'a Stmt, label: Option<Ident>) -> Res<String> {
        self.scope(false, false, |e| {
            let values = e.begin_values(label);
            let lines = Loop {
                label,
                span: statement.span,
                values: (!e.accumulates).then(|| values.clone()),
            };
            match &statement.kind {
                StmtKind::For { clauses, body } => {
                    e.for_loop(&lines, clauses, &mut |e| e.nested(body, None))?;
                }
                StmtKind::While(clauses, body) => e.while_loop(
                    &lines,
                    &mut |e, solution| e.clauses(clauses, false, Mode::Shared, solution),
                    &mut |e| e.nested(body, None),
                )?,
                StmtKind::DoWhile(body, condition) => {
                    e.do_while_loop(&lines, condition, &mut |e| e.nested(body, None))?;
                }
                _ => unreachable!(),
            }
            Ok(if e.accumulates {
                format!("e.end_accumulation(&{values})")
            } else {
                format!("TypedValue::plain(Value::List({values}.into()))")
            })
        })
    }
    fn begin_loop(&mut self, kind: ContextKind, lines: &Loop, [leave, next, fail]: [String; 3]) {
        const UNLABELED: &str =
            "Unlabeled control in this labeled loop exposes an upstream error. \
             Use the explicit loop label.";
        self.contexts.push(Context {
            kind,
            entered: false,
            label: lines.label,
            leave,
            next,
            fail,
            unlabeled: error_code(lines.span, "UnsupportedOperation", UNLABELED),
            values: lines.values.clone(),
        });
    }
    /// Write the body of the loop with the context at this position.
    fn loop_body(&mut self, at: usize, body: &mut Solution<'_, 'a>) -> Res<()> {
        self.contexts[at].entered = true;
        body(self)?;
        self.contexts[at].entered = false;
        Ok(())
    }
    fn for_loop(
        &mut self,
        lines: &Loop,
        clauses: &'a [Clause],
        body: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let (leave, step) = (self.fresh("'loop"), self.fresh("'step"));
        let next = format!("break {step};");
        let codes = [format!("break {leave};"), next.clone(), next];
        let at = self.contexts.len();
        self.begin_loop(ContextKind::For, lines, codes);
        self.open(&leave);
        self.scoped(|e| {
            e.clauses(clauses, false, Mode::Shared, &mut |e| {
                e.open(&step);
                e.loop_body(at, body)?;
                e.line("}");
                Ok(())
            })
        })?;
        self.line("}");
        self.contexts.pop();
        Ok(())
    }
    /// `test` writes the code around a solution of the condition.
    fn while_loop(
        &mut self,
        lines: &Loop,
        test: &mut dyn FnMut(&mut Self, &mut Solution<'_, 'a>) -> Res<()>,
        body: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let (leave, step) = (self.fresh("'loop"), self.fresh("'step"));
        let (ran, round) = (self.fresh("ran"), self.fresh("'round"));
        let done = format!("{ran} = true; break {round};");
        let codes = [
            format!("break {leave};"),
            done.clone(),
            format!("break {step};"),
        ];
        let at = self.contexts.len();
        self.begin_loop(ContextKind::While, lines, codes);
        self.open(&leave);
        self.line(format!("loop {{\nlet mut {ran} = false;"));
        self.open(&round);
        test(self, &mut |e| {
            e.line(format!("e.step({})?;", span_code(lines.span)));
            e.open(&step);
            e.loop_body(at, body)?;
            e.go(&done);
            e.line("}");
            Ok(())
        })?;
        self.line(format!("}}\nif !{ran} {{ break; }}\n}}\n}}"));
        self.contexts.pop();
        Ok(())
    }
    fn do_while_loop(
        &mut self,
        lines: &Loop,
        condition: &'a Expr,
        body: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let (leave, step) = (self.fresh("'loop"), self.fresh("'step"));
        let codes = [
            format!("break {leave};"),
            format!("break {step};"),
            String::new(),
        ];
        let at = self.contexts.len();
        self.begin_loop(ContextKind::DoWhile, lines, codes);
        self.open(&leave);
        self.line(format!("loop {{\ne.step({})?;", span_code(lines.span)));
        let condition = self.scope(false, true, |e| {
            e.open(&step);
            e.loop_body(at, body)?;
            e.line("}");
            e.boolean(condition, true)
        })?;
        self.line(format!("if !{condition} {{ break; }}\n}}\n}}"));
        self.contexts.pop();
        Ok(())
    }
    fn switch(&mut self, subject: &'a Expr, cases: &'a [SwitchCase]) -> Res<()> {
        let mut patterns = cases.iter().filter_map(|case| case.pattern.as_ref());
        let interpolated = |pattern: &&Pattern| crate::session::has_interpolated_string(pattern);
        let done = self.fresh("'switch");
        self.open(&done);
        let value = self.expr(subject)?;
        if let Some(pattern) = patterns.find(interpolated) {
            self.fail_with(pattern.span, "UnsupportedOperation", INTERPOLATED);
            self.line("}");
            return Ok(());
        }
        let value = self.hold(&value);
        for case in cases {
            let once = !case.body.iter().any(|s| Uses::of(Node::Stmt(s)).transfers);
            let mut run = |e: &mut Self| {
                e.clauses(&case.guard, once, Mode::Shared, &mut |e| {
                    e.solution(ContextKind::Case, None);
                    e.scope(false, false, |e| e.block(&case.body, None))?;
                    e.go(&format!("break {done};"));
                    e.end_solution();
                    Ok(())
                })
            };
            let Some(pattern) = &case.pattern else {
                self.scoped(run)?;
                continue;
            };
            let node = self.node(Node::Pattern(pattern));
            self.line(format!("if !skips({node}, &{value}) {{"));
            let found = self.fresh("m");
            self.scoped(|e| {
                e.pattern_names(pattern)?;
                e.line(format!(
                    "let mut {found} = Match::new();\n\
                     e.match_case(&mut {found}, {node}, &{value})?;"
                ));
                e.solutions(&found, pattern, Place::Current, once, &mut run)
            })?;
            self.line("}");
        }
        self.line("}");
        Ok(())
    }

    fn visit(
        &mut self,
        expression: &'a Expr,
        subject: &'a Expr,
        cases: &'a [VisitCase],
        place: &str,
    ) -> Res<Operand> {
        let node = self.node(Node::Expr(expression));
        let subject = self.expr(subject)?;
        let mut patterns = cases.iter().filter_map(|case| case.pattern.as_ref());
        let interpolated = |pattern: &&Pattern| crate::session::has_interpolated_string(pattern);
        if let Some(pattern) = patterns.find(interpolated) {
            return Ok(self.failed(pattern.span, "UnsupportedOperation", INTERPOLATED));
        }
        let (result, visited) = (self.fresh("w"), self.fresh("visited"));
        self.closure(true, &result, |e| {
            e.line(format!(
                "let {result} = e.run_visit(&mut {place}, {node}, {}, \
                 &mut |e: &mut Evaluator, {visited}: &mut Visited| \
                 -> Result<Rule, Stop> {{",
                subject.arg()
            ));
            for (at, case) in cases.iter().enumerate() {
                e.visit_case(at, case, &visited)?;
            }
            e.line("Ok(Rule::Skip)\n});");
            Ok(())
        })?;
        self.line(format!("{result}?;"));
        Ok(Operand::new(place, Kind::Any))
    }
    fn visit_case(&mut self, at: usize, case: &'a VisitCase, visited: &str) -> Res<()> {
        let once = match &case.body {
            VisitCaseBody::Rewrite(value) => !Uses::of(Node::Expr(value)).transfers,
            VisitCaseBody::Action(body) => !body.iter().any(|s| Uses::of(Node::Stmt(s)).transfers),
        };
        let found = self.fresh("m");
        self.line(format!(
            "let mut {found} = Match::new();\n\
             if e.visit_case(&mut {found}, {visited}, {at})? {{"
        ));
        let mut run = |e: &mut Self| {
            e.clauses(&case.guard, once, Mode::Shared, &mut |e| {
                e.solution(ContextKind::Case, None);
                e.line(format!("{visited}.enter({found}.range());"));
                match &case.body {
                    VisitCaseBody::Rewrite(value) => {
                        let value = e.expr(value)?;
                        e.insert(value.any());
                    }
                    VisitCaseBody::Action(body) => {
                        e.scope(false, false, |e| e.block(body, None))?;
                        e.end_closure("return Ok(Rule::Keep);");
                    }
                }
                e.end_solution();
                e.line(format!("{visited}.active = false;"));
                Ok(())
            })
        };
        self.scoped(|e| match &case.pattern {
            Some(pattern) => {
                e.pattern_names(pattern)?;
                e.solutions(&found, pattern, Place::Current, once, &mut run)
            }
            None => run(e),
        })?;
        self.line("}");
        Ok(())
    }
    fn try_statement(
        &mut self,
        body: &'a Stmt,
        handlers: &'a [CatchHandler],
        finally: Option<&'a Stmt>,
        sink: Option<String>,
    ) -> Res<()> {
        let (result, thrown) = (self.fresh("w"), self.fresh("thrown"));
        let span = span_code(body.span);
        self.line("{");
        let restore = self.restore();
        self.closure(false, &result, |e| {
            e.line(format!(
                "e.check_stack({span})?;\nlet mut {result} = {CALL}"
            ));
            e.nested(body, sink.clone())?;
            e.line(format!(
                "Ok(())\n{END}\n{restore}if let Some({thrown}) = e.catch(&mut {result}, {span}) {{\n\
                 let handled = {CALL}"
            ));
            for handler in handlers {
                e.line(format!("e.step({})?;", span_code(handler.body.span)));
                let Some(pattern) = &handler.pattern else {
                    e.nested(&handler.body, sink.clone())?;
                    e.end_closure("return Ok(true);");
                    continue;
                };
                e.pattern_names(pattern)?;
                let node = e.node(Node::Pattern(pattern));
                let found = e.fresh("m");
                e.line(format!(
                    "let mut {found} = Match::new();\n\
                     e.match_case(&mut {found}, {node}, &{thrown})?;"
                ));
                e.solutions(&found, pattern, Place::Fresh, false, &mut |e| {
                    e.solution(ContextKind::Case, None);
                    e.nested(&handler.body, None)?;
                    e.deliver(&sink, || "void()".into());
                    e.end_closure("return Ok(true);");
                    e.end_solution();
                    Ok(())
                })?;
            }
            e.line(format!(
                "Ok(false)\n{END}\n{restore}match handled {{\nOk(true) => {result} = Ok(()),\n\
                 Ok(false) => {{}}\nErr(error) => {result} = Err(error),\n}}\n}}"
            ));
            if let Some(finally) = finally {
                e.line(format!("let cleanup = {CALL}"));
                e.nested(finally, None)?;
                e.line(format!(
                    "Ok(())\n{END}\n{restore}\
                     if cleanup.is_err() && !ends(&mut {result}) {{ {result} = cleanup; }}"
                ));
            }
            Ok(())
        })?;
        self.line(format!("{result}?;\n}}"));
        Ok(())
    }
    /// Write the code that keeps the state of the evaluator before a Rust closure. The
    /// result is the code that restores it. An error leaves the runtime scopes of the
    /// closure open.
    fn restore(&mut self) -> String {
        let mut code = String::new();
        if self.framing {
            let scope = self.fresh("scope");
            self.line(format!("let {scope} = e.scope;"));
            let _ = writeln!(code, "e.scope = {scope};");
        }
        if self.accumulates {
            let open = self.fresh("open");
            self.line(format!("let {open} = e.accumulators.len();"));
            let _ = writeln!(code, "e.end_accumulations({open});");
        }
        code
    }
    fn solve(
        &mut self,
        names: &[(Ident, Span)],
        bound: Option<&'a Expr>,
        body: &'a Stmt,
        span: Span,
        sink: Option<String>,
    ) -> Res<()> {
        let (previous, limit, rounds) = (
            self.fresh("previous"),
            self.fresh("limit"),
            self.fresh("rounds"),
        );
        self.line("{");
        let values = self.solve_values(names)?;
        self.line(format!("let mut {previous} = {values};"));
        self.scoped(|e| {
            e.line(format!("let {limit} = {{"));
            match bound {
                Some(bound) => {
                    let bound = e.expr(bound)?;
                    e.line(format!("Some(e.solve_limit({})?)", bound.any()));
                }
                None => e.line("None"),
            }
            let span = span_code(span);
            e.line(format!(
                "}};\nlet mut {rounds} = 0usize;\nloop {{\ne.step({span})?;"
            ));
            let values = e.scope(false, true, |e| {
                e.nested(body, sink)?;
                e.solve_values(names)
            })?;
            e.line(format!(
                "{rounds} += 1;\nif !e.solve_changed(&mut {previous}, {values}, {span})? \
                 || {limit} == Some({rounds}) {{ break; }}\n}}"
            ));
            Ok(())
        })?;
        self.line("}");
        Ok(())
    }
    /// The values of the variables of a `solve` statement.
    fn solve_values(&mut self, names: &[(Ident, Span)]) -> Res<String> {
        let mut values = Vec::new();
        for (name, span) in names {
            values.push(format!("{}.value", self.read(*name, *span, None)?.any()));
        }
        Ok(format!("vec![{}]", values.join(", ")))
    }

    // Conditions
    /// Write the code for each solution of the clauses. `once`: the solution always leaves
    /// the condition, so the code for another solution is not necessary.
    fn clauses(
        &mut self,
        clauses: &'a [Clause],
        once: bool,
        mode: Mode,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let Some((first, rest)) = clauses.split_first() else {
            let repeating = self.repeating;
            self.repeating &= !once;
            solution(self)?;
            self.repeating = repeating;
            return Ok(());
        };
        let fresh = mode == Mode::Fresh && rest.is_empty();
        let real = mode != Mode::Any;
        match first {
            // A later test can need the next solution of this one.
            Clause::Filter(condition) => self.scope(real, false, |e| {
                // The new scope has copies of the variables of the test.
                let copies = searches(condition)
                    && !Uses::of(Node::Expr(condition)).own.is_disjoint(&e.shared);
                e.condition(condition, once && rest.is_empty(), &mut |e| {
                    if !fresh {
                        return e.clauses(rest, once, mode, solution);
                    }
                    if copies {
                        e.need_frame();
                    }
                    e.scoped(|e| {
                        if copies {
                            e.need_frame();
                            e.line("e.copy_bindings();");
                        }
                        solution(e)
                    })
                })
            }),
            Clause::Bind {
                pattern,
                iterable,
                span,
            } => {
                let place = if fresh { Place::Fresh } else { Place::Last };
                let once = once && rest.is_empty();
                self.enumerate(
                    pattern,
                    (iterable, *span),
                    place,
                    once,
                    Some(real),
                    &mut |e| e.clauses(rest, once, mode, solution),
                )
            }
        }
    }
    /// Write the code for each solution of a condition. The variables stay in the current
    /// scope.
    fn condition(
        &mut self,
        condition: &'a Expr,
        once: bool,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        match &condition.kind {
            ExprKind::Match(pattern, subject, negative) => {
                let found = self.matcher(pattern, subject, false)?;
                if *negative {
                    let refuted = self.refuted(&found, pattern)?;
                    self.line(format!("if {refuted} {{"));
                    solution(self)?;
                    self.line("}");
                    return Ok(());
                }
                self.solutions(&found, pattern, Place::Last, once, solution)
            }
            ExprKind::Enumerate(pattern, iterable) => self.enumerate(
                pattern,
                (iterable, condition.span),
                Place::Last,
                once,
                None,
                solution,
            ),
            ExprKind::Binary(op, left, right) if op == "&&" => {
                self.condition(left, false, &mut |e| e.condition(right, once, solution))
            }
            ExprKind::Binary(op, left, right) if op == "||" && !once => {
                // Each operand that is true is a solution.
                let mut operands = Vec::new();
                disjuncts(condition, &mut operands);
                let simple = |e: &&Expr| {
                    let uses = Uses::of(Node::Expr(e));
                    let names = uses.bound.len() + uses.assigned.len();
                    names == 0 && !searches(e) && !has_alternatives(e)
                };
                // A dynamic name can have a second declaration in the open scope.
                let frame = !self.dynamic.is_empty();
                if frame || !operands.iter().all(simple) {
                    if frame {
                        self.need_frame();
                    }
                    let names = self.scoped(|e| {
                        e.scopes.last_mut().unwrap().operand = true;
                        if frame {
                            e.need_frame();
                        }
                        e.condition(left, false, solution)?;
                        let scope = e.scopes.last().unwrap();
                        let names = scope.variables.keys().chain(&scope.leaked);
                        Ok(names.copied().collect::<Vec<_>>())
                    })?;
                    self.condition(right, false, solution)?;
                    self.leak(names);
                    return Ok(());
                }
                let side = self.fresh("side");
                self.line(format!(
                    "for {side} in 0..{} {{\nlet accepted = match {side} {{",
                    operands.len()
                ));
                for (at, operand) in operands.iter().enumerate() {
                    let at = if at + 1 == operands.len() {
                        "_".into()
                    } else {
                        at.to_string()
                    };
                    self.line(format!("{at} => {{"));
                    let value = self.isolated(operand)?;
                    self.line(format!("{value}\n}}"));
                }
                self.line("};\nif accepted {");
                self.scope(false, true, solution)?;
                self.line("}\n}");
                Ok(())
            }
            ExprKind::Binary(op, left, right)
                if op == "==>" && !once && (searches(right) || has_alternatives(right)) =>
            {
                let left = self.isolated(left)?;
                self.line(format!("if !{left} {{"));
                solution(self)?;
                self.line("} else {");
                self.condition(right, false, solution)?;
                self.line("}");
                Ok(())
            }
            ExprKind::Binary(op, left, right)
                if op == "<==>" && !once && !is_plain_equivalence(left, right) =>
            {
                let step = self.steps(condition)?;
                let accepted = self.fresh("accepted");
                self.line(format!(
                    "while let Some({accepted}) = {step}(e)? {{\ne.step({})?;\n\
                     if !{accepted} {{ break; }}",
                    span_code(condition.span)
                ));
                self.scope(false, true, solution)?;
                self.line("}");
                Ok(())
            }
            _ => {
                let value = self.boolean(condition, false)?;
                self.line(format!("if {value} {{"));
                solution(self)?;
                self.line("}");
                Ok(())
            }
        }
    }
    /// Start a match. The result is the variable for its `Match`. `search`: the code needs
    /// the steps of the matcher.
    fn matcher(&mut self, pattern: &'a Pattern, subject: &'a Expr, search: bool) -> Res<String> {
        let found = self.fresh("m");
        self.line(format!("let mut {found} = Match::new();\n{{"));
        let subject = self.expr(subject)?;
        self.pattern_names(pattern)?;
        let node = self.node(Node::Pattern(pattern));
        let operation = if search || self.is_shared(pattern) {
            "match_shared"
        } else {
            "match_value"
        };
        self.line(format!(
            "e.{operation}(&mut {found}, {node}, {})?;\n}}",
            subject.arg()
        ));
        Ok(found)
    }
    /// The code of a Boolean that tells if a negative match is true.
    fn refuted(&mut self, found: &str, pattern: &Pattern) -> Res<String> {
        let mut names = Vec::new();
        collect_names(pattern, &mut names);
        let keys = self.shared_keys(&names);
        self.leak(names.into_iter().map(|(name, _)| name));
        let refuted = self.fresh("refuted");
        self.line(format!("let {refuted} = !{found}.next(e)?;"));
        if !keys.is_empty() {
            // The evaluator also sets the variables of a pattern that fails.
            self.need_frame();
            let keys = keys.join(", ");
            self.line(format!("e.bind_last(&mut {found}, &[{keys}]);"));
        }
        Ok(refuted)
    }
    /// The first result of a condition, as a Rust Boolean. `own`: a generator has its own
    /// scope.
    fn boolean(&mut self, condition: &'a Expr, own: bool) -> Res<String> {
        match &condition.kind {
            ExprKind::Match(..) | ExprKind::Enumerate(..) => {}
            ExprKind::Binary(op, ..) if op == "&&" => {}
            ExprKind::Binary(op, left, right) if op == "||" => {
                let value = self.fresh("b");
                self.line(format!("let {value} = {{"));
                let (left, leave) = self.first_operand(left)?;
                self.line(format!("if {left} {{\ntrue\n}} else {{\n{leave}"));
                let right = self.boolean(right, false)?;
                self.line(format!("{right}\n}}\n}};"));
                return Ok(value);
            }
            ExprKind::Binary(op, left, right) if op == "==>" => {
                let value = self.fresh("b");
                let left = self.isolated(left)?;
                self.line(format!("let {value} = if {left} {{"));
                let right = self.boolean(right, false)?;
                self.line(format!("{right}\n}} else {{ true }};"));
                return Ok(value);
            }
            ExprKind::Binary(op, left, right) if op == "<==>" => {
                if searches(left) || searches(right) {
                    let step = self.steps(condition)?;
                    let code = format!("{step}(e)?.unwrap_or(false)");
                    return Ok(self.keep(code, Kind::Bool).code);
                }
                let left = self.isolated(left)?;
                let right = self.isolated(right)?;
                return Ok(self.keep(format!("{left} == {right}"), Kind::Bool).code);
            }
            ExprKind::Unary(op, operand) if op == "!" => {
                let operand = self.isolated(operand)?;
                return Ok(self.keep(format!("!{operand}"), Kind::Bool).code);
            }
            _ => {
                let value = self.expr(condition)?;
                if value.kind == Kind::Bool {
                    return Ok(value.code);
                }
                let code = format!(
                    "e.is_true({}, {})?",
                    value.any_ref(),
                    span_code(condition.span)
                );
                return Ok(self.keep(code, Kind::Bool).code);
            }
        }
        let value = self.fresh("b");
        let done = self.fresh("'test");
        self.line(format!("let mut {value} = false;"));
        self.open(&done);
        let real = own && matches!(condition.kind, ExprKind::Enumerate(..));
        self.scope(real, false, |e| {
            e.condition(condition, true, &mut |e| {
                e.line(format!("{value} = true;"));
                e.leave_scopes(e.labels[&done], true);
                e.line(format!("break {done};"));
                Ok(())
            })
        })?;
        self.line("}");
        Ok(value)
    }
    /// The left operand of `||`, and the code that ends its scope. If the operand is true,
    /// the evaluator does not leave the scope of the operand before the end of the block.
    fn first_operand(&mut self, left: &'a Expr) -> Res<(String, String)> {
        let start = self.out.len();
        let (value, names) = self.scoped(|e| {
            let value = e.boolean(left, false)?;
            let scope = e.scopes.last().unwrap();
            let names = scope.variables.keys().chain(&scope.leaked);
            Ok((value, names.copied().collect::<Vec<_>>()))
        })?;
        // A dynamic name can have a second declaration in the open scope.
        if self.dynamic.is_empty() {
            self.leak(names);
            return Ok((value, String::new()));
        }
        // Another part uses the variables of the operand.
        self.out.truncate(start);
        for name in names {
            self.search(name)?;
        }
        self.need_frame();
        let frame = self.fresh("operand");
        self.line(format!("let {frame} = e.enter();"));
        let value = self.scope(false, false, |e| e.boolean(left, false))?;
        Ok((value, format!("e.leave({frame});\n")))
    }
    /// A condition whose variables are not visible in another part.
    fn isolated(&mut self, condition: &'a Expr) -> Res<String> {
        self.scoped(|e| e.boolean(condition, true))
    }
    /// Prepare the names of a pattern.
    fn pattern_names(&mut self, pattern: &Pattern) -> Res<()> {
        let uses = Uses::of(Node::Pattern(pattern));
        for name in &uses.read {
            // The pattern reads a variable with this name.
            if self.known(*name)?.is_some_and(|v| !v.shared) || self.is_outer(*name) {
                self.search(*name)?;
            }
        }
        let mut names = Vec::new();
        collect_names(pattern, &mut names);
        for (name, _) in names {
            let compares = self.repeating && uses.read.contains(&name);
            if self.declared_here(name) || compares && !self.shared.contains(&name) {
                self.search(name)?;
            }
        }
        let tested = uses.read.intersection(&uses.bound);
        let assumed = tested.filter(|name| !self.shared.contains(*name));
        self.no_variable.extend(assumed.copied());
        Ok(())
    }
    /// Write the code for each solution of a `Match`.
    fn solutions(
        &mut self,
        found: &str,
        pattern: &Pattern,
        place: Place,
        once: bool,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let mut names = Vec::new();
        collect_names(pattern, &mut names);
        self.solutions_with(names, found, pattern, place, once, solution)
    }
    fn solutions_with(
        &mut self,
        names: Vec<(Ident, Kind)>,
        found: &str,
        pattern: &Pattern,
        place: Place,
        once: bool,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let last = if place == Place::Last {
            self.shared_keys(&names)
        } else {
            Vec::new()
        };
        let before = (place == Place::Formal).then(|| self.fresh("before"));
        if let Some(before) = &before {
            self.need_frame();
            self.line(format!("let {before} = e.bindings();"));
        }
        let repeats = can_repeat(pattern);
        let test = if repeats || !last.is_empty() {
            "while"
        } else {
            "if"
        };
        self.line(format!("{test} {found}.next(e)? {{"));
        self.scope(place == Place::Fresh, repeats && !once, |e| {
            if let Some(before) = before {
                e.line(format!("e.restore(&{before});"));
            }
            e.bind_names(found, &names, pattern.span.start);
            solution(e)
        })?;
        self.line("}");
        if !last.is_empty() {
            self.line(format!(
                "e.bind_last(&mut {found}, &[{}]);",
                last.join(", ")
            ));
        }
        Ok(())
    }
    /// Declare the variables of the solution of a `Match`.
    fn bind_names(&mut self, found: &str, names: &[(Ident, Kind)], start: usize) {
        for (name, kind) in names {
            let key = self.name(*name);
            if self.shared.contains(name) {
                self.share(*name, Kind::Any);
                let key = self.ident(*name);
                self.line(format!("e.bind(&mut {found}, {key});"));
                continue;
            }
            let kind = self.introduced_kind(start, *kind);
            let code = self.declare(*name, kind, true, false, start);
            self.line(format!(
                "let mut {code} = {};",
                kind.unwrap_any(&format!("{found}.take({key})"))
            ));
        }
    }

    // The quantifier `all`
    /// Write the code for `all`. The evaluator also looks at the last failure of each
    /// generator and pattern. The result is the variable for the `Walk`.
    fn every(&mut self, clauses: &'a [Clause]) -> Res<String> {
        let all = self.fresh("w");
        let Some((first, rest)) = clauses.split_first() else {
            self.line(format!("let {all} = Walk::of(true);"));
            return Ok(all);
        };
        self.line(format!("let mut {all} = Walk::default();"));
        let mut next = |e: &mut Self| {
            let inner = e.every(rest)?;
            e.line(format!("{all}.add({inner});"));
            Ok(format!("{inner}.stopped"))
        };
        let walk = match first {
            Clause::Filter(condition) => self.scoped(|e| e.walk(condition, &mut next)),
            Clause::Bind {
                pattern,
                iterable,
                span,
            } => self.walk_generator(pattern, iterable, *span, true, &mut next),
        }?;
        let running = match first {
            Clause::Filter(_) => String::new(),
            Clause::Bind { .. } => format!("!{walk}.stopped && "),
        };
        self.line(format!(
            "if {running}(!{walk}.matched || {walk}.rejected) {{ {all}.reject(); }}"
        ));
        Ok(all)
    }
    /// Write the code for a condition of `all`. The result is the variable for the `Walk`.
    fn walk(&mut self, condition: &'a Expr, visit: &mut Visitor<'_, 'a>) -> Res<String> {
        let walk = self.fresh("w");
        match &condition.kind {
            ExprKind::Match(pattern, subject, negative) => {
                let found = self.matcher(pattern, subject, !negative)?;
                if *negative {
                    let refuted = self.refuted(&found, pattern)?;
                    self.accepted(&walk, &refuted, visit)?;
                    return Ok(walk);
                }
                self.line(format!(
                    "let mut {walk} = Walk::default();\nlet mut trailing = false;\nloop {{"
                ));
                self.walk_step(&walk, &found, pattern, visit)?;
                self.line(format!(
                    "}}\n{walk}.rejected = !{walk}.stopped && (!{walk}.matched || trailing);"
                ));
            }
            ExprKind::Enumerate(pattern, iterable) => {
                return self.walk_generator(pattern, iterable, condition.span, false, visit);
            }
            ExprKind::Binary(op, left, right) if op == "&&" => {
                self.line(format!("let mut {walk} = Walk::default();"));
                let first = self.walk(left, &mut |e| {
                    let second = e.walk(right, visit)?;
                    e.line(format!("{walk}.and({second});"));
                    Ok(format!("{second}.stopped"))
                })?;
                self.line(format!(
                    "{walk}.rejected |= {first}.rejected || !{first}.matched;"
                ));
            }
            ExprKind::Binary(op, left, right) if op == "||" => {
                let first = self.scoped(|e| e.walk(left, visit))?;
                self.line(format!("let mut {walk} = {first};\nif !{first}.stopped {{"));
                let second = self.walk(right, visit)?;
                self.line(format!("{walk}.add({second});\n}}"));
            }
            ExprKind::Binary(op, left, right) if op == "==>" => {
                let left = self.isolated(left)?;
                self.line(format!("let mut {walk} = Walk::default();\nif {left} {{"));
                let second = self.walk(right, visit)?;
                self.line(format!("{walk} = {second};\n}} else {{"));
                let first = self.fresh("w");
                self.accepted(&first, "true", visit)?;
                self.line(format!("{walk} = {first};\n}}"));
            }
            ExprKind::Binary(op, left, right)
                if op == "<==>" && !is_plain_equivalence(left, right) =>
            {
                let step = self.steps(condition)?;
                let accepted = self.fresh("accepted");
                self.line(format!(
                    "let mut {walk} = Walk::default();\n\
                     while let Some({accepted}) = {step}(e)? {{\ne.step({})?;\n\
                     if !{accepted} {{ {walk}.rejected = true; break; }}\n{walk}.matched = true;",
                    span_code(condition.span)
                ));
                let stopped = self.scope(false, true, visit)?;
                self.line(format!(
                    "if {stopped} {{ {walk}.stopped = true; break; }}\n}}"
                ));
            }
            _ => {
                let value = self.boolean(condition, false)?;
                self.accepted(&walk, &value, visit)?;
            }
        }
        Ok(walk)
    }
    /// Write the `Walk` of a condition with one result.
    fn accepted(&mut self, walk: &str, value: &str, visit: &mut Visitor<'_, 'a>) -> Res<()> {
        self.line(format!(
            "let mut {walk} = Walk::of({value});\nif {value} {{"
        ));
        let stopped = visit(self)?;
        self.line(format!("{walk}.stopped = {stopped};\n}}"));
        Ok(())
    }
    /// Write one round of a loop over the solutions of a match.
    fn walk_step(
        &mut self,
        walk: &str,
        found: &str,
        pattern: &Pattern,
        visit: &mut Visitor<'_, 'a>,
    ) -> Res<()> {
        let mut names = Vec::new();
        collect_names(pattern, &mut names);
        let last = self.shared_keys(&names).join(", ");
        self.line(format!(
            "let steps = {found}.steps();\nif !{found}.next(e)? {{\n\
             trailing = {} || {found}.steps() != steps;",
            has_list(pattern)
        ));
        if !last.is_empty() {
            self.line(format!("e.bind_last(&mut {found}, &[{last}]);"));
        }
        self.line(format!("break;\n}}\n{walk}.matched = true;"));
        let stopped = self.scope(false, true, |e| {
            e.bind_names(found, &names, pattern.span.start);
            visit(e)
        })?;
        self.line(format!("if {stopped} {{ {walk}.stopped = true; break; }}"));
        Ok(())
    }
    fn walk_generator(
        &mut self,
        pattern: &'a Pattern,
        iterable: &'a Expr,
        span: Span,
        scoped: bool,
        visit: &mut Visitor<'_, 'a>,
    ) -> Res<String> {
        let walk = self.fresh("w");
        let check = format!("e.step({})?;", span_code(span));
        self.line(&check);
        let subject = self.expr(iterable)?;
        let node = self.node(Node::Pattern(pattern));
        let items = self.generator(&node, &subject, iterable.span, span);
        self.item_scope(scoped.then_some(true), |e| {
            e.pattern_names(pattern)?;
            e.line(format!("let mut {walk} = Walk::default();"));
            let shares = e.is_shared(pattern);
            if let Some(fields) = variables(pattern).filter(|_| !shares) {
                let parts = e.next_item(&items, fields);
                e.line(format!("{walk}.matched = true;"));
                let stopped = e.scope(false, true, |e| {
                    e.bind_parts(fields, &parts);
                    visit(e)
                })?;
                e.line(format!(
                    "if {stopped} {{ {walk}.stopped = true; break; }}\n}}\n\
                     {walk}.rejected = !{walk}.stopped && !{items}.accepted;"
                ));
                return Ok(());
            }
            let (found, accepted, failed) = (e.fresh("m"), e.fresh("accepted"), e.fresh("failed"));
            e.line(format!(
                "let (mut {accepted}, mut {failed}) = (false, false);"
            ));
            e.next_match(&items, &found, shares, true);
            e.line(format!(
                "let before = {walk}.matched;\n{walk}.matched = false;\n\
                 let mut trailing = false;\nloop {{"
            ));
            e.walk_step(&walk, &found, pattern, visit)?;
            e.line(format!(
                "}}\n{accepted} = {walk}.matched;\n{failed} = trailing;\n\
                 {walk}.matched |= before;\nif {walk}.stopped {{ break; }}\n}}\n\
                 {walk}.rejected = !{walk}.stopped && (!{accepted} || {failed});"
            ));
            Ok(())
        })?;
        Ok(walk)
    }
    /// Write the code that starts a generator. The result is the variable for its `Generator`.
    fn generator(&mut self, node: &str, subject: &Operand, iterable: Span, span: Span) -> String {
        let items = self.fresh("g");
        self.line(format!(
            "let mut {items} = Generator::new();\ne.generate(&mut {items}, {node}, {}, {}, {})?;",
            subject.arg(),
            span_code(iterable),
            span_code(span)
        ));
        items
    }
    /// Start a loop over the elements that a pattern of variables accepts. The result is the
    /// variables for the parts of the element.
    fn next_item(&mut self, items: &str, fields: &[Pattern]) -> Vec<String> {
        self.line("loop {");
        let parts: Vec<_> = fields.iter().map(|_| self.slot()).collect();
        let places: Vec<_> = parts.iter().map(|part| format!("&mut {part}")).collect();
        self.line(format!(
            "if !e.next_item(&mut {items}, &mut [{}])? {{ break; }}",
            places.join(", ")
        ));
        parts
    }
    /// Start a loop over the elements, with a `Match` for each element.
    fn next_match(&mut self, items: &str, found: &str, shares: bool, steps: bool) {
        self.line(format!(
            "loop {{\nlet mut {found} = Match::new();\n\
             if !e.next_match(&mut {items}, &mut {found}, {shares}, {steps})? {{ break; }}"
        ));
    }

    // The operator `<==>`
    /// Write the variable for the steps of a condition. Each step gives the next result.
    fn steps(&mut self, condition: &'a Expr) -> Res<String> {
        // The Rust closures do not own variables, so all names are in runtime scopes.
        let uses = Uses::of(Node::Expr(condition));
        for name in uses.bound.union(&uses.assigned) {
            self.search(*name)?;
        }
        for name in self.locals(&uses.read) {
            if self.assigned.contains(&name) {
                self.search(name)?;
            }
        }
        if !self.accumulates && contains_append(Node::Expr(condition)) {
            self.appending = true;
            self.restart = true;
            return no("restart");
        }
        self.need_frame();
        self.lent = true;
        let step = self.fresh("step");
        let result = self.fresh("w");
        self.closure(false, &result, |e| {
            let start = e.scope(false, true, |e| e.start(condition))?;
            if !e.closures.last().unwrap().exits.is_empty() {
                e.refuse(condition.span, "a jump in an equivalence with a pattern")?;
            }
            e.line(format!("let mut {step} = {start}(e)?;"));
            Ok(())
        })?;
        Ok(step)
    }
    /// Write a Rust closure that starts the steps of a condition.
    fn start(&mut self, condition: &'a Expr) -> Res<String> {
        const START: &str = "|e: &mut Evaluator| -> Result<Steps, ExecutionError> {";
        let start = self.fresh("start");
        let span = span_code(condition.span);
        match &condition.kind {
            ExprKind::Match(pattern, subject, negative) => {
                self.line(format!("let {start} = {START}\ne.step({span})?;"));
                let found = self.matcher(pattern, subject, true)?;
                self.line(format!(
                    "Ok(match_steps({found}, {negative}, {}))\n}};",
                    has_list(pattern)
                ));
            }
            ExprKind::Enumerate(pattern, iterable) => {
                let items = self.fresh("items");
                self.line(format!(
                    "let {items} = |e: &mut Evaluator| -> Result<Enumeration, ExecutionError> {{"
                ));
                self.line(format!("e.step({span})?;"));
                let subject = self.expr(iterable)?;
                self.pattern_names(pattern)?;
                let node = self.node(Node::Pattern(pattern));
                self.line(format!(
                    "e.enumerate({node}, {}, {}, {span})\n}};",
                    subject.arg(),
                    span_code(iterable.span)
                ));
                self.line(format!(
                    "let {start} = {START}\ne.step({span})?;\n\
                     Ok(generator_steps(&{items}, {}, {span}))\n}};",
                    has_list(pattern)
                ));
            }
            ExprKind::Binary(op, left, right)
                if matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") =>
            {
                let left = self.start(left)?;
                let restarts = !matches!(right.kind, ExprKind::Enumerate(..));
                let right = self.start(right)?;
                let code = match op.as_str() {
                    "&&" => format!("and_steps({left}(e)?, &{right})"),
                    "||" => format!("or_steps({left}(e)?, &{right}, false)"),
                    "==>" => format!("or_steps({left}(e)?, &{right}, true)"),
                    _ => format!("equal_steps({left}(e)?, {right}(e)?, &{right}, {restarts})"),
                };
                self.line(format!(
                    "let {start} = {START}\ne.step({span})?;\nOk({code})\n}};"
                ));
            }
            ExprKind::Unary(op, operand) if op == "!" => {
                let operand = self.start(operand)?;
                self.line(format!(
                    "let {start} = {START}\ne.step({span})?;\nOk(not_steps({operand}(e)?))\n}};"
                ));
            }
            _ => {
                let value = self.fresh("value");
                self.line(format!(
                    "let {value} = |e: &mut Evaluator| -> Result<bool, ExecutionError> {{"
                ));
                let code = self.boolean(condition, false)?;
                self.line(format!(
                    "Ok({code})\n}};\nlet {start} = {START}\ne.step({span})?;\n\
                     Ok(value_steps(&{value}))\n}};"
                ));
            }
        }
        Ok(start)
    }
    /// The code for the names that live in runtime scopes.
    fn shared_keys(&mut self, names: &[(Ident, Kind)]) -> Vec<String> {
        let names = names.iter().map(|(name, _)| *name);
        let shared: Vec<_> = names.filter(|name| self.shared.contains(name)).collect();
        shared.into_iter().map(|name| self.ident(name)).collect()
    }
    /// Write the code for the items of a generator. The evaluator computes the collection
    /// before it opens the scope of the clause. `scope`: see `scope`. None: the current scope.
    fn item_scope(
        &mut self,
        scope: Option<bool>,
        write: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        match scope {
            Some(real) => self.scope(real, false, write),
            None => write(self),
        }
    }
    fn enumerate(
        &mut self,
        pattern: &'a Pattern,
        (iterable, span): (&'a Expr, Span),
        place: Place,
        once: bool,
        scope: Option<bool>,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let fresh = place == Place::Fresh;
        let shares = self.is_shared(pattern);
        let check = format!("e.step({})?;", span_code(span));
        self.line(&check);
        if let (ExprKind::Range(first, last), true) =
            (&iterable.kind, is_direct(pattern) && !shares)
        {
            let ranged = self.attempt(|e| {
                e.at(iterable.span);
                let first = e.expr(first)?;
                let last = e.expr(last)?;
                let int = match &pattern.kind {
                    PatternKind::Typed(ty, _) => *ty == Type::Int,
                    _ => true,
                };
                if first.kind != Kind::Int || last.kind != Kind::Int || !int {
                    return no("a range of other values");
                }
                Ok((first.owned(), last.owned()))
            });
            match ranged {
                Ok((first, last)) => {
                    let (at, end, step) = (self.fresh("at"), self.fresh("end"), self.fresh("step"));
                    return self.item_scope(scope, |e| {
                        e.line(format!(
                            "let mut {at} = {first};\nlet {end} = {last};\n\
                         let {step} = Integer::Small(if {at} <= {end} {{ 1 }} else {{ -1 }});\n\
                         while {at} != {end} {{\n{check}"
                        ));
                        e.pattern_names(pattern)?;
                        let value = e.fresh("i");
                        e.line(format!(
                            "let {value} = {at}.clone();\n{at} = &{at} + &{step};"
                        ));
                        e.scope(fresh, !once, |e| {
                            let mut names = Vec::new();
                            collect_names(pattern, &mut names);
                            for (name, _) in names {
                                let key = pattern.span.start;
                                let kind = e.introduced_kind(key, Kind::Int);
                                let code = e.declare(name, kind, true, false, key);
                                let value = if kind == Kind::Any {
                                    Kind::Int.to_any(&value)
                                } else {
                                    value.clone()
                                };
                                e.line(format!("let mut {code} = {value};"));
                            }
                            solution(e)
                        })?;
                        e.line("}");
                        Ok(())
                    });
                }
                Err(_) if !self.restart => {}
                Err(reason) => return Err(reason),
            }
        }
        let subject = self.expr(iterable)?;
        let node = self.node(Node::Pattern(pattern));
        let items = self.generator(&node, &subject, iterable.span, span);
        self.item_scope(scope, |e| {
            e.pattern_names(pattern)?;
            let fields = variables(pattern);
            let Some(fields) = fields.filter(|_| !shares) else {
                let found = e.fresh("m");
                e.next_match(&items, &found, shares, false);
                e.scope(false, !once, |e| {
                    e.solutions(&found, pattern, place, once, solution)
                })?;
                e.line("}");
                return Ok(());
            };
            let parts = e.next_item(&items, fields);
            e.scope(fresh, !once, |e| {
                e.bind_parts(fields, &parts);
                solution(e)
            })?;
            e.line("}");
            Ok(())
        })
    }
    /// Declare the variables of a pattern for which `variables` gives the parts.
    fn bind_parts(&mut self, fields: &[Pattern], parts: &[String]) {
        for (field, part) in fields.iter().zip(parts) {
            let mut names = Vec::new();
            collect_names(field, &mut names);
            for (name, kind) in names {
                let key = field.span.start;
                let kind = self.introduced_kind(key, kind);
                if kind == Kind::Any {
                    self.declare_as(name, part, kind, true, false, key);
                    continue;
                }
                let code = self.declare(name, kind, true, false, key);
                self.line(format!("let mut {code} = {};", kind.unwrap_any(part)));
            }
        }
    }

    // Expressions
    /// An expression in its own Rust block. The temporary values end with the expression.
    /// A later assignment then owns its collection and does not copy it.
    fn expr(&mut self, expression: &'a Expr) -> Res<Operand> {
        self.expr_in(expression, None)
    }
    /// Put the value of an expression in `place`.
    fn expr_to(&mut self, expression: &'a Expr, place: &str) -> Res<()> {
        let operand = self.expr_in(expression, Some(place))?;
        self.store(place, &operand);
        Ok(())
    }
    /// The code puts a new value of kind `Any` in `place`. None: a new variable. The value of a
    /// Rust variable, or of another kind, stays where it is.
    fn expr_in(&mut self, expression: &'a Expr, place: Option<&str>) -> Res<Operand> {
        if is_simple(expression) {
            return self.direct_expr(expression, place);
        }
        let start = self.out.len();
        let result = self.fresh("r");
        let operand = self.direct_expr(expression, Some(place.unwrap_or(&result)))?;
        if operand.variable {
            // The operand is an operand of the last part.
            return Ok(operand);
        }
        if operand.kind == Kind::Any {
            let head = match place {
                Some(_) => "{\n".into(),
                None => format!("let mut {result} = Slot::new();\n{{\n"),
            };
            self.out.insert_str(start, &head);
            let place = place.unwrap_or(&result);
            self.store(place, &operand);
            self.line("}");
            return Ok(Operand::new(place, Kind::Any));
        }
        self.out.insert_str(start, &format!("let {result} = {{\n"));
        self.line(format!("{}\n}};", operand.owned()));
        Ok(Operand::new(result, operand.kind))
    }
    /// The variable for a new value.
    fn place(&mut self, place: Option<&str>) -> String {
        match place {
            Some(place) => place.into(),
            None => self.slot(),
        }
    }
    /// The Rust variable that owns the value of the operand.
    fn hold(&mut self, operand: &Operand) -> String {
        if operand.kind == Kind::Any && !operand.variable {
            return operand.code.clone();
        }
        let slot = self.slot();
        self.store(&slot, operand);
        slot
    }
    /// The code of an `Arg` for an operation that also changes the variable `changed`.
    fn arg_beside(&mut self, operand: &Operand, changed: &str) -> String {
        if operand.variable && operand.code == changed {
            format!("Take(&mut {})", self.hold(operand))
        } else {
            operand.arg()
        }
    }
    fn direct_expr(&mut self, expression: &'a Expr, place: Option<&str>) -> Res<Operand> {
        let span = span_code(expression.span);
        self.at(expression.span);
        let result = place.unwrap_or_default();
        Ok(match &expression.kind {
            ExprKind::Integer(raw) => match crate::session::parse_integer(raw) {
                crate::integer::Integer::Small(n) => {
                    self.keep(format!("Integer::Small({n})"), Kind::Int)
                }
                _ => self.keep(format!("crate::session::parse_integer({raw:?})"), Kind::Int),
            },
            ExprKind::Boolean(value) => Operand::new(value.to_string(), Kind::Bool),
            ExprKind::String(value) => Operand {
                literal: true,
                ..Operand::new(format!("{value:?}"), Kind::Str)
            },
            ExprKind::Name(name) => self.read(*name, expression.span, place)?,
            ExprKind::Interpolated(parts) => self.interpolated(parts)?,
            ExprKind::Call(callee, arguments) => {
                self.call(callee, arguments, expression.span, result)?
            }
            ExprKind::Binary(op, ..) if matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") => {
                Operand::new(self.boolean(expression, true)?, Kind::Bool)
            }
            ExprKind::Unary(op, _) if op == "!" => {
                Operand::new(self.boolean(expression, true)?, Kind::Bool)
            }
            ExprKind::Match(..) | ExprKind::Enumerate(..) => {
                Operand::new(self.boolean(expression, true)?, Kind::Bool)
            }
            ExprKind::Binary(op, ..) if matches!(op.as_str(), "<<" | ">>") => self.failed(
                expression.span,
                "UnsupportedOperation",
                "The expression append and insert operators have no interpreter implementation.",
            ),
            ExprKind::Binary(op, left, right) => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                self.binary(op, &a, &b, right.span, result)
            }
            ExprKind::Unary(op, operand) => {
                let operand = self.expr(operand)?;
                if op == "-" && operand.kind == Kind::Int {
                    return Ok(self.keep(format!("-&{}", operand.code), Kind::Int));
                }
                self.put(
                    result,
                    "unary",
                    format!("{op:?}, {}, {span}", operand.arg()),
                )
            }
            ExprKind::Conditional(condition, yes, no) => {
                let condition = self.boolean(condition, true)?;
                self.choice(&condition, yes, no, result)?
            }
            ExprKind::Otherwise(value, otherwise) => {
                let found = self.optional(value, result)?;
                self.line(format!("if !{found} {{"));
                self.expr_to(otherwise, result)?;
                self.line("}");
                Operand::new(result, Kind::Any)
            }
            ExprKind::Defined(value) => Operand::new(self.defined(value)?, Kind::Bool),
            ExprKind::Statement(statement) => self.value(statement, place)?,
            ExprKind::Index(receiver, keys) => {
                let receiver = self.expr(receiver)?;
                let span = span_code(keys[0].span);
                if let [key] = &keys[..] {
                    if !is_wildcard(key) {
                        let key = self.expr(key)?.arg();
                        let arguments = format!("{}, {key}, {span}", receiver.any_ref());
                        return Ok(self.put(result, "select", arguments));
                    }
                }
                let codes = self.keys(keys)?;
                let receiver = receiver.any_ref();
                self.put_result(
                    result,
                    format!("e.subscript({receiver}, &[{codes}], {span})"),
                )
            }
            ExprKind::Field(receiver, name) => {
                let value = self.expr(receiver)?;
                let span = span_code(receiver.span);
                self.put(
                    result,
                    "field",
                    format!("{}, {name:?}, {span}", value.any_ref()),
                )
            }
            ExprKind::Has(receiver, name) => {
                let value = self.expr(receiver)?;
                let span = span_code(receiver.span);
                self.keep(
                    format!("e.has_field({}, {name:?}, {span})?", value.any_ref()),
                    Kind::Bool,
                )
            }
            ExprKind::Is(receiver, name) => {
                let value = self.expr(receiver)?;
                if value.variable {
                    self.at(expression.span);
                }
                let code = format!(
                    "e.is_constructor({}, {name:?}, {})?",
                    value.any_ref(),
                    span_code(receiver.span)
                );
                self.keep(code, Kind::Bool)
            }
            ExprKind::FieldUpdate(receiver, name, value) => {
                let receiver = self.expr(receiver)?;
                let update = self.expr(value)?;
                let code = format!(
                    "e.field_update({}, {name:?}, {}, {})",
                    receiver.any(),
                    update.any(),
                    span_code(value.span)
                );
                self.put_result(result, code)
            }
            ExprKind::Project(receiver, _) => {
                let node = self.node(Node::Expr(expression));
                let value = self.expr(receiver)?;
                self.put(result, "project", format!("{}, {node}", value.any_ref()))
            }
            ExprKind::Range(first, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                let code = format!(
                    "e.numeric_range({}, None, {}, {span})",
                    first.any(),
                    last.any()
                );
                self.put_result(result, code)
            }
            ExprKind::RangeStep(first, second, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                let second = self.expr(second)?;
                let code = format!(
                    "e.numeric_range({}, Some({}), {}, {span})",
                    first.any(),
                    second.any(),
                    last.any()
                );
                self.put_result(result, code)
            }
            ExprKind::Slice {
                value,
                start,
                second,
                end,
            } => {
                let receiver = self.expr(value)?;
                let mut bounds = Vec::new();
                for bound in [start, second, end] {
                    bounds.push(match bound {
                        Some(bound) => format!("Some({})", self.expr(bound)?.any()),
                        None => "None".into(),
                    });
                }
                let last = end.as_ref().or(second.as_ref()).or(start.as_ref());
                let code = format!(
                    "e.slice_value({}, [{}], {}, {span})",
                    receiver.any(),
                    bounds.join(", "),
                    span_code(last.map_or(expression.span, |bound| bound.span))
                );
                self.put_result(result, code)
            }
            ExprKind::Tuple(items) => {
                let parts = self.fresh("a");
                self.line(format!("let mut {parts} = slots::<{}>();", items.len()));
                for (at, item) in items.iter().enumerate() {
                    self.required_to(item, &format!("{parts}[{at}]"))?;
                }
                self.line(format!("tuple(&mut {result}, &mut {parts});"));
                Operand::new(result, Kind::Any)
            }
            ExprKind::List(items) | ExprKind::Set(items) => {
                let set = matches!(expression.kind, ExprKind::Set(_));
                self.collection(set, result, |e, collector| {
                    e.elements(items, collector, expression.span)
                })?
            }
            ExprKind::Map(items) => self.mapping(result, |e, collector| {
                for (key, value) in items {
                    e.entry(key, value, collector, expression.span, true)?;
                }
                Ok(())
            })?,
            ExprKind::Comprehension {
                kind,
                results,
                map_value,
                clauses,
            } => {
                let span = expression.span;
                match (kind, map_value) {
                    (CollectionKind::Map, Some(value)) => {
                        self.mapping(result, |e, collector| {
                            e.clauses(clauses, false, Mode::Shared, &mut |e| {
                                e.entry(&results[0], value, collector, span, false)
                            })
                        })?
                    }
                    (CollectionKind::List | CollectionKind::Set, None) => {
                        let set = matches!(kind, CollectionKind::Set);
                        self.collection(set, result, |e, collector| {
                            e.clauses(clauses, false, Mode::Shared, &mut |e| {
                                e.elements(results, collector, span)
                            })
                        })?
                    }
                    _ => unreachable!("Only a map comprehension has two results."),
                }
            }
            ExprKind::Quantifier { all, clauses } => self.quantifier(*all, clauses)?,
            ExprKind::Reducer {
                initial,
                result: value,
                clauses,
            } => {
                let it: Ident = "it".into();
                let mut uses = Uses::default();
                walk::clauses(clauses, &mut |node| uses.add(node));
                if self.known(it)?.is_some() || self.is_outer(it) || uses.read.contains(&it) {
                    self.search(it)?;
                }
                let dynamic = self.dynamic.contains(&it);
                let accumulator = self.fresh("accumulator");
                self.line(format!("let mut {accumulator} = Slot::new();"));
                self.required_to(initial, &accumulator)?;
                self.scoped(|e| {
                    let shared = e.shared.contains(&it);
                    if !dynamic {
                        e.no_name.insert(it);
                    }
                    if !shared {
                        let variable = Variable {
                            code: accumulator.clone(),
                            kind: Kind::Any,
                            inferred: true,
                            unset: false,
                            key: expression.span.start,
                            shared: false,
                        };
                        e.add(it, variable);
                    }
                    e.clauses(clauses, false, Mode::Fresh, &mut |e| {
                        if dynamic {
                            e.need_frame();
                            let key = e.name(it);
                            e.line(format!("e.set_nearest({key}, {accumulator}.clone());"));
                        } else if shared {
                            e.give(it, Kind::Any, &format!("Copy(&{accumulator})"), true);
                        }
                        let next = e.slot();
                        e.required_to(value, &next)?;
                        e.store(&accumulator, &Operand::new(next, Kind::Any));
                        Ok(())
                    })
                })?;
                Operand::new(accumulator, Kind::Any)
            }
            ExprKind::Real(raw) => {
                self.put_result(result, format!("e.real_literal({raw:?}, {span})"))
            }
            ExprKind::Rational(raw) => {
                self.put_result(result, format!("e.rational_literal({raw:?}, {span})"))
            }
            ExprKind::DateTime(raw) => {
                self.put_result(result, format!("e.datetime_literal({raw:?}, {span})"))
            }
            ExprKind::Location(parts) => {
                let uri = self.fresh("uri");
                self.line(format!("let mut {uri} = String::new();"));
                for part in parts {
                    match part {
                        LocationPart::Text(text) => {
                            self.line(format!("{uri}.push_str({text:?});"));
                        }
                        LocationPart::Expression(value) => {
                            let operand = self.expr(value)?;
                            self.line(format!(
                                "e.location_part(&mut {uri}, {}, {})?;",
                                operand.arg(),
                                span_code(value.span)
                            ));
                        }
                    }
                }
                self.put_result(
                    result,
                    format!("e.location_literal(&[LocationPart::Text({uri})], {span})"),
                )
            }
            ExprKind::Lambda { .. } => {
                self.need_frame();
                let node = self.node(Node::Expr(expression));
                self.put(result, "closure", node)
            }
            ExprKind::Visit { subject, cases, .. } => {
                self.visit(expression, subject, cases, result)?
            }
            ExprKind::Reify(_) => {
                let node = self.node(Node::Expr(expression));
                let code = format!("e.reified_type(type_operand({node}), {span})");
                self.put_result(result, code)
            }
            ExprKind::Concrete(..) => {
                let node = self.node(Node::Expr(expression));
                let uses = Uses::of(Node::Expr(expression));
                self.with_locals(&uses, &format!("e.concrete(&mut {result}, {node})"))?;
                Operand::new(result, Kind::Any)
            }
            ExprKind::InlineParse(_, input) => {
                let node = self.node(Node::Expr(expression));
                let input = self.expr(input)?;
                let ty = format!("type_operand({node})");
                let code = format!("e.inline_parse({ty}, {}, {span})", input.any());
                self.put_result(result, code)
            }
            ExprKind::Splice(_) => self.failed(
                expression.span,
                "UnsupportedOperation",
                "Splicing requires a list or set literal.",
            ),
        })
    }
    /// An expression that is always an error.
    fn failed(&mut self, span: Span, kind: &str, message: &str) -> Operand {
        let result = self.fresh("t");
        let code = error_code(span, kind, message);
        self.line(format!("let mut {result}: TypedValue = {code}"));
        Operand::new(result, Kind::Any)
    }
    /// Put the value of the left operand of `?` in `place`. The result is the code of a Boolean
    /// that is false if there is no value.
    fn optional(&mut self, value: &'a Expr, place: &str) -> Res<String> {
        let found = self.fresh("o");
        match &value.kind {
            ExprKind::Index(receiver, keys)
                if keys.len() == 1
                    && is_simple(receiver)
                    && is_simple(&keys[0])
                    && !is_wildcard(&keys[0]) =>
            {
                let receiver = self.expr(receiver)?;
                let index = self.expr(&keys[0])?;
                self.line(format!(
                    "let {found} = e.optional_element(&mut {place}, {}, {}, {})?;",
                    receiver.any_ref(),
                    index.arg(),
                    span_code(keys[0].span)
                ));
            }
            ExprKind::Field(receiver, name) if is_simple(receiver) => {
                let span = span_code(receiver.span);
                let receiver = self.expr(receiver)?;
                self.line(format!(
                    "let {found} = e.optional_field(&mut {place}, {}, {name:?}, {span})?;",
                    receiver.any_ref(),
                ));
            }
            _ => {
                // The evaluator computes the value again after the test.
                let defined = self.defined(value)?;
                self.line(format!("let mut {found} = false;\nif {defined} {{"));
                let result = self.catching(value, place)?;
                self.line(format!("{found} = {result};\n}}"));
            }
        }
        Ok(found)
    }
    /// Compute a value in a Rust closure, and put it in `place`. The result is the code of a
    /// Boolean. False: the evaluation gives a runtime error.
    fn catching(&mut self, value: &'a Expr, place: &str) -> Res<String> {
        let result = self.fresh("w");
        let restore = self.restore();
        self.closure(false, &result, |e| {
            e.line(format!("let mut {result} = {CALL}"));
            e.expr_to(value, place)?;
            e.line(format!("Ok(())\n{END}\n{restore}"));
            Ok(())
        })?;
        Ok(self.keep(format!("computed({result})?"), Kind::Bool).code)
    }
    /// The test if an expression has a value, as a Rust Boolean.
    fn defined(&mut self, value: &'a Expr) -> Res<String> {
        let code = match &value.kind {
            ExprKind::Name(name) => {
                let presence = crate::session::keyword_presence_name(name).into();
                let variable = self.known(*name)?.filter(|variable| !variable.shared);
                let present = self.known(presence)?.filter(|variable| !variable.shared);
                match (present, variable) {
                    (Some(present), _) => return Ok(present.code),
                    (None, Some(variable)) => {
                        let outer = self.shared.contains(&presence) || self.is_outer(presence);
                        let test = if variable.unset {
                            format!("!matches!({}.value, Value::Uninitialized)", variable.code)
                        } else {
                            "true".into()
                        };
                        if !outer {
                            return Ok(test);
                        }
                        // An enclosing function can have a keyword parameter with this name.
                        let key = self.name(presence);
                        format!("e.is_present({key}).unwrap_or({test})")
                    }
                    (None, None) => {
                        let key = self.name(*name);
                        format!("e.is_defined({key}, {})?", span_code(value.span))
                    }
                }
            }
            ExprKind::Index(receiver, keys) => {
                self.at(value.span);
                let receiver = self.expr(receiver)?;
                let keys_code = self.keys(keys)?;
                format!(
                    "e.subscript_defined({}, &[{keys_code}], {})?",
                    receiver.any_ref(),
                    span_code(keys[0].span)
                )
            }
            ExprKind::Field(receiver, name) => {
                let span = span_code(receiver.span);
                let receiver = self.expr(receiver)?;
                format!("e.has_value({}, {name:?}, {span})?", receiver.any_ref())
            }
            _ => {
                let slot = self.slot();
                return self.catching(value, &slot);
            }
        };
        Ok(self.keep(code, Kind::Bool).code)
    }
    /// The value of a name.
    fn read(&mut self, name: Ident, span: Span, place: Option<&str>) -> Res<Operand> {
        let span = span_code(span);
        let variable = match self.known(name)? {
            Some(variable) if !variable.shared => variable,
            variable => {
                let kind = variable.map_or(Kind::Any, |variable| variable.kind);
                // The place of the expression is only for a value of kind `Any`.
                let place = self.place(place.filter(|_| kind == Kind::Any));
                let key = self.name(name);
                let value = self.put(&place, "load", format!("{key}, {span}"));
                return Ok(match kind {
                    Kind::Any => value,
                    kind => self.keep(kind.unwrap_any(&place), kind),
                });
            }
        };
        if variable.unset {
            self.line(format!(
                "e.initialized(&{}, {:?}, {span})?;",
                variable.code,
                name.as_str()
            ));
        }
        let operand = Operand::variable(variable.code, variable.kind);
        // Another part of the expression can change the variable before the use.
        if !self.changing.contains(&name) {
            return Ok(operand);
        }
        if operand.kind != Kind::Any {
            return Ok(self.keep(operand.owned(), operand.kind));
        }
        let place = self.place(place);
        self.store(&place, &operand);
        Ok(Operand::new(place, Kind::Any))
    }
    /// The keys of a subscript. A wildcard is `None`.
    fn keys(&mut self, keys: &'a [Expr]) -> Res<String> {
        let mut codes = Vec::new();
        for key in keys {
            codes.push(if is_wildcard(key) {
                "None".into()
            } else {
                format!("Some({})", self.expr(key)?.any())
            });
        }
        Ok(codes.join(", "))
    }
    fn choice(
        &mut self,
        condition: &str,
        yes: &'a Expr,
        no: &'a Expr,
        place: &str,
    ) -> Res<Operand> {
        let start = self.out.len();
        let first = self.expr_in(yes, Some(place))?;
        let first_code = self.out.split_off(start);
        let second = self.expr_in(no, Some(place))?;
        let second_code = self.out.split_off(start);
        if first.kind == second.kind && first.kind != Kind::Any {
            let code = format!(
                "if {condition} {{\n{first_code}{}\n}} else {{\n{second_code}{}\n}}",
                first.owned(),
                second.owned()
            );
            return Ok(self.keep(code, first.kind));
        }
        self.line(format!("if {condition} {{\n{first_code}"));
        self.store(place, &first);
        self.line(format!("}} else {{\n{second_code}"));
        self.store(place, &second);
        self.line("}");
        Ok(Operand::new(place, Kind::Any))
    }
    /// Put a value that is not void in `place`.
    fn required_to(&mut self, expression: &'a Expr, place: &str) -> Res<()> {
        let value = self.expr_in(expression, Some(place))?;
        if value.kind == Kind::Any && !has_value(expression) {
            let span = span_code(expression.span);
            self.line(format!("e.required(&{}, {span})?;", value.code));
        }
        self.store(place, &value);
        Ok(())
    }
    fn binary(&mut self, op: &str, a: &Operand, b: &Operand, span: Span, place: &str) -> Operand {
        let same = a.kind == b.kind;
        match (a.kind, op) {
            (Kind::Int, "+" | "-" | "*") if same => {
                return self.keep(format!("&{} {op} &{}", a.code, b.code), Kind::Int);
            }
            (Kind::Int, "<" | "<=" | ">" | ">=")
            | (Kind::Int | Kind::Str | Kind::Bool, "==" | "!=")
                if same =>
            {
                return self.keep(format!("{} {op} {}", a.code, b.code), Kind::Bool);
            }
            _ => {}
        }
        let arguments = format!("{op:?}, {}, {}, {}", a.arg(), b.arg(), span_code(span));
        if matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "notin") {
            return self.keep(format!("e.compare({arguments})?"), Kind::Bool);
        }
        self.put(place, "operate", arguments)
    }
    fn call(
        &mut self,
        callee: &'a Expr,
        arguments: &'a [CallArgument],
        span: Span,
        place: &str,
    ) -> Res<Operand> {
        let at = span_code(callee.span);
        let is_global = match &callee.kind {
            ExprKind::Name(name) => self.known(*name)?.is_none_or(|variable| variable.shared),
            _ => false,
        };
        let positional = arguments
            .iter()
            .filter(|argument| matches!(argument, CallArgument::Positional(_)))
            .count();
        // The function comes before the arguments.
        let (values, keywords) = (self.fresh("a"), self.fresh("w"));
        self.line(format!("let mut {values} = slots::<{}>();", positional + 1));
        match &callee.kind {
            ExprKind::Name(name) if is_global => {
                self.at(callee.span);
                let key = self.name(*name);
                self.line(format!("e.callee(&mut {values}[0], {key}, {at})?;"));
            }
            _ => {
                let value = self.expr(callee)?;
                self.line(format!(
                    "e.value_callee(&mut {values}[0], {}, {at})?;",
                    value.any_ref()
                ));
            }
        }
        if positional < arguments.len() {
            self.line(format!("let mut {keywords} = crate::VecMap::new();"));
        }
        let mut next = 0;
        for argument in arguments {
            match argument {
                CallArgument::Positional(value) => {
                    next += 1;
                    let place = format!("{values}[{next}]");
                    let operand = self.expr_in(value, Some(&place))?;
                    if operand.kind == Kind::Any && !has_value(value) {
                        let span = span_code(value.span);
                        if operand.code != place {
                            let value = operand.arg();
                            self.line(format!("e.pass(&mut {place}, {value}, {span})?;"));
                            continue;
                        }
                        self.line(format!("e.argument(&{place}, {span})?;"));
                    }
                    self.store(&place, &operand);
                }
                CallArgument::Keyword(name, value) => {
                    let value = self.expr(value)?.arg();
                    self.line(format!("keyword(&mut {keywords}, {name:?}, {value});"));
                }
            }
        }
        let qualified = match &callee.kind {
            ExprKind::Name(name) if crate::scopes::split_qualified(name).is_some() => {
                Some(name.as_str())
            }
            _ => None,
        };
        let (end, whole, span) = (self.source.trim_end(span).end, span, span_code(span));
        let (count, operands) = (arguments.len(), format!("&mut {values}"));
        if positional == count && qualified.is_none() && end == whole.end {
            return Ok(self.put(place, "invoke", format!("{operands}, {span}")));
        }
        let keywords = if positional < count {
            keywords
        } else {
            "crate::VecMap::new()".into()
        };
        Ok(self.put(
            place,
            "invoke_with",
            format!("{operands}, &mut {keywords}, {qualified:?}, {span}, {end}"),
        ))
    }
    fn interpolated(&mut self, parts: &'a [StringPart]) -> Res<Operand> {
        let text = self.fresh("text");
        self.line(format!("let mut {text} = RenderedString::default();"));
        self.scope(false, false, |e| {
            let values = appends(parts).then(|| e.begin_values(None));
            e.contexts.push(Context {
                kind: ContextKind::Text,
                entered: true,
                label: None,
                leave: String::new(),
                next: String::new(),
                fail: String::new(),
                unlabeled: String::new(),
                values: values.clone().filter(|_| !e.accumulates),
            });
            e.scoped(|e| e.string_parts(parts, &text))?;
            e.contexts.pop();
            if let (Some(values), true) = (values, e.accumulates) {
                e.line(format!("e.finish_string_accumulation({values});"));
            }
            Ok(())
        })?;
        Ok(Operand::new(format!("{text}.text"), Kind::Str))
    }
    /// Append the parts of a string to the variable `text`.
    fn string_parts(&mut self, parts: &'a [StringPart], text: &str) -> Res<()> {
        for part in parts {
            match part {
                StringPart::Text {
                    value,
                    indent,
                    kind,
                    ..
                } => {
                    let indent = match kind {
                        StringTextKind::Pre | StringTextKind::Middle => indent,
                        StringTextKind::Post => "",
                    };
                    self.line(format!("{text}.push({value:?}, {indent:?});"));
                }
                StringPart::Expression(value) => {
                    let operand = self.expr(value)?;
                    self.line(format!(
                        "e.add_text({}, &mut {text}, {})?;",
                        operand.arg(),
                        span_code(value.span)
                    ));
                }
                StringPart::Template(template) => {
                    self.template(template, text)?;
                }
            }
        }
        Ok(())
    }
    fn template(&mut self, template: &'a StringTemplate, text: &str) -> Res<()> {
        let body = match template {
            StringTemplate::If {
                clauses,
                then_body,
                else_body,
            } => {
                let leave = self.fresh("'text");
                self.open(&leave);
                self.scoped(|e| {
                    let once = !transfers(then_body);
                    e.clauses(clauses, once, Mode::Shared, &mut |e| {
                        e.solution(ContextKind::If, None);
                        e.template_body(then_body, text)?;
                        e.go(&format!("break {leave};"));
                        e.end_solution();
                        Ok(())
                    })?;
                    match else_body {
                        Some(body) => e.template_body(body, text),
                        None => Ok(()),
                    }
                })?;
                self.line("}");
                return Ok(());
            }
            StringTemplate::For { body, .. }
            | StringTemplate::While { body, .. }
            | StringTemplate::DoWhile { body, .. } => body,
        };
        self.line("{");
        self.scope(false, false, |e| {
            let values = e.accumulates.then(|| e.begin_values(None));
            let lines = Loop {
                label: None,
                span: body.span,
                values: None,
            };
            let write = &mut |e: &mut Self| e.template_body(body, text);
            e.scoped(|e| match template {
                StringTemplate::If { .. } => unreachable!(),
                StringTemplate::For { clauses, .. } => e.for_loop(&lines, clauses, write),
                StringTemplate::While { condition, .. } => e.while_loop(
                    &lines,
                    &mut |e, solution| e.scoped(|e| e.condition(condition, false, solution)),
                    write,
                ),
                StringTemplate::DoWhile { condition, .. } => {
                    e.do_while_loop(&lines, condition, write)
                }
            })?;
            if let Some(values) = values {
                e.line(format!("e.end_accumulation(&{values});"));
            }
            Ok(())
        })?;
        self.line("}");
        Ok(())
    }
    fn template_body(&mut self, body: &'a TemplateBody, text: &str) -> Res<()> {
        self.line("{");
        self.scoped(|e| {
            e.block(&body.before, None)?;
            e.string_parts(&body.parts, text)?;
            e.block(&body.after, None)
        })?;
        self.line("}");
        Ok(())
    }
    fn collection(
        &mut self,
        set: bool,
        place: &str,
        write: impl FnOnce(&mut Self, &str) -> Res<()>,
    ) -> Res<Operand> {
        let collector = self.fresh("c");
        self.line(format!("let mut {collector} = Collector::new({set});"));
        write(self, &collector)?;
        self.line(format!("{collector}.finish(&mut {place});"));
        Ok(Operand::new(place, Kind::Any))
    }
    fn mapping(
        &mut self,
        place: &str,
        write: impl FnOnce(&mut Self, &str) -> Res<()>,
    ) -> Res<Operand> {
        let collector = self.fresh("c");
        self.line(format!("let mut {collector} = MapCollector::new();"));
        write(self, &collector)?;
        self.line(format!("{collector}.finish(&mut {place});"));
        Ok(Operand::new(place, Kind::Any))
    }
    fn elements(&mut self, items: &'a [Expr], collector: &str, _span: Span) -> Res<()> {
        for item in items {
            let span = span_code(item.span);
            self.line("{");
            if let ExprKind::Splice(inner) = &item.kind {
                let value = self.expr(inner)?;
                self.line(format!("{collector}.splice(e, {}, {span})?;", value.arg()));
            } else {
                let value = self.expr(item)?;
                self.line(format!("{collector}.add(e, {}, {span})?;", value.arg()));
            }
            self.line("}");
        }
        Ok(())
    }
    fn entry(
        &mut self,
        key: &'a Expr,
        value: &'a Expr,
        collector: &str,
        span: Span,
        unique: bool,
    ) -> Res<()> {
        self.line("{");
        let (first, second) = (self.slot(), self.slot());
        self.required_to(key, &first)?;
        self.required_to(value, &second)?;
        self.line(format!(
            "{collector}.add(e, (&mut {first}, {}), &mut {second}, {}, {unique})?;\n}}",
            span_code(key.span),
            span_code(span)
        ));
        Ok(())
    }
    fn quantifier(&mut self, all: bool, clauses: &'a [Clause]) -> Res<Operand> {
        if all {
            let walk = self.scoped(|e| e.every(clauses))?;
            return Ok(self.keep(format!("{walk}.matched && !{walk}.rejected"), Kind::Bool));
        }
        let value = self.fresh("b");
        let done = self.fresh("'any");
        self.line(format!("let mut {value} = false;"));
        self.open(&done);
        self.clauses(clauses, true, Mode::Any, &mut |e| {
            e.line(format!("{value} = true;"));
            e.go(&format!("break {done};"));
            Ok(())
        })?;
        self.line("}");
        Ok(Operand::new(value, Kind::Bool))
    }
}

fn is_wildcard(expression: &Expr) -> bool {
    matches!(&expression.kind, ExprKind::Name(name) if name == "_")
}
fn span_code(span: Span) -> String {
    let mut code = String::new();
    let _ = write!(code, "s({}, {})", span.start, span.end);
    code
}
/// A second evaluation gives the same value and has no effect.
fn is_repeatable(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Binary(op, a, b) if !matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") => {
            is_repeatable(a) && is_repeatable(b)
        }
        _ => is_simple(expression),
    }
}
/// The evaluation has no effect and does not fail for an initialized variable.
fn is_simple(expression: &Expr) -> bool {
    matches!(
        expression.kind,
        ExprKind::Name(_) | ExprKind::Integer(_) | ExprKind::String(_) | ExprKind::Boolean(_)
    )
}
/// The value cannot be void.
fn has_value(expression: &Expr) -> bool {
    matches!(
        expression.kind,
        ExprKind::Real(_)
            | ExprKind::Rational(_)
            | ExprKind::DateTime(_)
            | ExprKind::Location(_)
            | ExprKind::Tuple(_)
            | ExprKind::List(_)
            | ExprKind::Set(_)
            | ExprKind::Map(_)
            | ExprKind::Comprehension { .. }
            | ExprKind::Lambda { .. }
    )
}
/// Remove each `e.at` whose span another `e.at` or a call replaces before an operation reads it.
fn without_unread_spans(code: &str) -> String {
    /// These operations do not read the current span. After an error in one of them, the
    /// function ends, and its caller sets the span.
    const SILENT: &[&str] = &[
        "argument(",
        "callee(",
        "compare(\"<",
        "compare(\"==",
        "compare(\">",
        "field(",
        "has_field(",
        "initialized(",
        "introduced(",
        "is_constructor(",
        "is_true(",
        "load(",
        "operate(\"+",
        "operate(\"-",
        "pass(",
        "required(",
        "step(",
        "value_callee(",
    ];
    // This code continues after an error.
    if ["computed(", "e.catch(", "ends("]
        .iter()
        .any(|call| code.contains(call))
    {
        return code.into();
    }
    let is_silent = |line: &str| {
        let operation = line.split_once("e.").filter(|(before, _)| {
            before.is_empty() || before.starts_with("let ") && before.ends_with(" = ")
        });
        let collects = line.contains(".add(e, ") || line.contains(".splice(e, ");
        collects
            || operation.is_some_and(|(_, call)| SILENT.iter().any(|name| call.starts_with(name)))
            || !["e.", "(e", "break", "continue", "return"]
                .iter()
                .any(|part| line.contains(part))
    };
    let mut lines: Vec<_> = code.lines().map(Some).collect();
    let mut last = None;
    // True: the code after the block follows only the end of the block.
    let mut blocks = Vec::new();
    for at in 0..lines.len() {
        let line = lines[at].unwrap();
        let closes = line.starts_with('}');
        let plain = closes && blocks.pop().expect("The code closes an open block.");
        let silent = if line.ends_with('{') {
            let block = line == "{" || line.starts_with("let ") && line.ends_with(" = {");
            blocks.push(block);
            block || line.starts_with('\'') && line.ends_with(": {")
        } else if closes {
            plain && matches!(line, "}" | "};")
        } else {
            is_silent(line)
        };
        let sets = line.starts_with("e.at(");
        if sets || line.starts_with("e.invoke") {
            if let Some(last) = last.take() {
                lines[last] = None;
            }
        }
        if sets {
            last = Some(at);
        } else if !silent {
            last = None;
        }
    }
    assert!(blocks.is_empty(), "The code closes each block.");
    let lines = lines.into_iter().flatten();
    lines.flat_map(|line| [line, "\n"]).collect()
}
/// The expression can have more solutions, or sets variables in the current scope.
fn searches(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Match(..) | ExprKind::Enumerate(..) => true,
        ExprKind::Quantifier { all, .. } => !all,
        ExprKind::Comprehension { .. }
        | ExprKind::Lambda { .. }
        | ExprKind::Visit { .. }
        | ExprKind::Reducer { .. } => false,
        _ => {
            let mut found = false;
            walk::children(Node::Expr(expression), &mut |child| {
                found |= matches!(child, Node::Expr(e) if searches(e));
            });
            found
        }
    }
}
/// A logical operator gives one solution for each true operand.
fn has_alternatives(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Binary(op, a, b) if op == "&&" => has_alternatives(a) || has_alternatives(b),
        ExprKind::Binary(op, ..) => matches!(op.as_str(), "||" | "==>" | "<==>"),
        _ => false,
    }
}
/// Each operand of `<==>` has exactly one result.
fn is_plain_equivalence(left: &Expr, right: &Expr) -> bool {
    ![left, right]
        .iter()
        .any(|e| searches(e) || has_alternatives(e))
}
/// A string contains an `append` statement.
fn appends(parts: &[StringPart]) -> bool {
    let mut found = false;
    walk::parts(parts, &mut |node| found = found || contains_append(node));
    found
}
fn contains_append(node: Node) -> bool {
    let mut found = matches!(node, Node::Stmt(s) if matches!(s.kind, StmtKind::Append(..)));
    walk::children(node, &mut |child| found = found || contains_append(child));
    found
}
fn transfers(body: &TemplateBody) -> bool {
    let mut uses = Uses::default();
    walk::template_body(body, &mut |node| uses.add(node));
    uses.transfers
}
fn disjuncts<'e>(expression: &'e Expr, operands: &mut Vec<&'e Expr>) {
    match &expression.kind {
        ExprKind::Binary(op, a, b) if op == "||" => {
            disjuncts(a, operands);
            disjuncts(b, operands);
        }
        _ => operands.push(expression),
    }
}
/// A match of the pattern can give more than one solution.
fn can_repeat(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::Wildcard
        | PatternKind::Name(_)
        | PatternKind::Typed(..)
        | PatternKind::Literal(_) => false,
        PatternKind::Tuple(fields) => fields.iter().any(can_repeat),
        PatternKind::Constructor(_, fields, keywords) => {
            fields.iter().any(can_repeat) || keywords.iter().any(|(_, p)| can_repeat(p))
        }
        PatternKind::Becomes(_, _, inner) => can_repeat(inner),
        _ => true,
    }
}
/// The parts of a pattern that is a variable, or a tuple of variables and wildcards.
fn variables(pattern: &Pattern) -> Option<&[Pattern]> {
    let fields = match &pattern.kind {
        PatternKind::Tuple(fields) if !fields.is_empty() && fields.iter().all(is_direct) => {
            &fields[..]
        }
        _ if is_direct(pattern) => std::slice::from_ref(pattern),
        _ => return None,
    };
    // A second use of a name is a test.
    let mut distinct = BTreeSet::new();
    let fresh = fields.iter().all(|field| match &field.kind {
        PatternKind::Name(name) | PatternKind::Typed(_, name) => {
            name == "_" || distinct.insert(*name)
        }
        _ => true,
    });
    fresh.then_some(fields)
}
/// See `pattern_has_list` of the evaluator.
fn has_list(pattern: &Pattern) -> bool {
    if matches!(
        pattern.kind,
        PatternKind::Map(_) | PatternKind::Descendant(_) | PatternKind::Anti(_)
    ) {
        return false;
    }
    let mut found = matches!(pattern.kind, PatternKind::List(_));
    walk::children(Node::Pattern(pattern), &mut |child| {
        found |= matches!(child, Node::Pattern(p) if has_list(p));
    });
    found
}
/// The variables that a pattern sets, in the order of the pattern.
fn collect_names(pattern: &Pattern, names: &mut Vec<(Ident, Kind)>) {
    let mut add = |name: Ident, kind| {
        if name != "_" && !names.iter().any(|(known, _)| *known == name) {
            names.push((name, kind));
        }
    };
    match &pattern.kind {
        PatternKind::Name(name) => add(*name, Kind::Any),
        PatternKind::Typed(ty, name) => add(*name, Kind::of(ty)),
        PatternKind::Becomes(ty, name, inner) => {
            collect_names(inner, names);
            if name != "_" && !names.iter().any(|(known, _)| known == name) {
                names.push((*name, ty.as_ref().map_or(Kind::Any, Kind::of)));
            }
        }
        // The type of a variable in a splice is the type of the collection.
        PatternKind::Splice(inner) => {
            let mut inside = Vec::new();
            collect_names(inner, &mut inside);
            inside
                .into_iter()
                .for_each(|(name, _)| add(name, Kind::Any));
        }
        PatternKind::Concrete(_, parts) => {
            for part in parts {
                if let ConcretePart::Hole(_, name, _) = part {
                    add(*name, Kind::Any);
                }
            }
        }
        PatternKind::Regex(raw) => {
            for (name, binds) in walk::regex_names(raw) {
                if binds {
                    add(name, Kind::Any);
                }
            }
        }
        // A negative pattern does not set variables. A map pattern is always an error.
        PatternKind::Anti(_) | PatternKind::Map(_) => {}
        _ => walk::children(Node::Pattern(pattern), &mut |child| {
            if let Node::Pattern(child) = child {
                collect_names(child, names);
            }
        }),
    }
}
