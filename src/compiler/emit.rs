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
    /// Convert the code of a `TypedValue` to this kind.
    fn unwrap_any(self, code: &str) -> String {
        match self {
            Self::Int => format!("to_int({code})"),
            Self::Bool => format!("to_bool({code})"),
            Self::Str => format!("to_str({code})"),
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
struct Operand {
    code: String,
    kind: Kind,
    /// The code names a Rascal variable, so a use of the value copies it.
    variable: bool,
}
impl Operand {
    fn new(code: impl Into<String>, kind: Kind) -> Self {
        Self {
            code: code.into(),
            kind,
            variable: false,
        }
    }
    fn owned(&self) -> String {
        if self.variable && self.kind != Kind::Bool {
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
}
#[derive(Clone, Copy, PartialEq)]
enum ContextKind {
    Loop,
    If,
    /// A case of a `switch` or a `visit`, or a handler of a `try`. It catches each `fail`.
    Case,
}
/// A statement that can be the target of a control statement.
#[derive(Clone)]
struct Context {
    kind: ContextKind,
    label: Option<Ident>,
    leave: String,
    next: String,
    /// Each of these is code that ends with `break` and a label, or with `return`.
    /// `fail` selects the next solution. None: `fail` is not supported here.
    fail: Option<String>,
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

type Solution<'s, 'a> = dyn FnMut(&mut Emitter<'a>) -> Res<()> + 's;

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
    /// The names that the evaluator compares in a second match in the same scope.
    compared: BTreeSet<Ident>,
    /// The nested functions.
    functions: BTreeSet<Ident>,
    /// The function can have runtime scopes.
    framing: bool,
    /// The names that a part of an expression assigns.
    changing: BTreeSet<Ident>,
    /// The evaluator can keep these names in a scope where compiled code does not have them.
    leaked: BTreeSet<Ident>,
    no_variable: BTreeSet<Ident>,
    no_name: BTreeSet<Ident>,
    variable: BTreeSet<Ident>,
    /// The declarations of variables that get values of different types.
    general: BTreeSet<usize>,
    restart: bool,
    /// The current statement is the direct body of a loop.
    loose: bool,
    /// The code can run again in the same scope of the evaluator.
    repeating: bool,
    fail_function: String,
    parts: Vec<(usize, String)>,
    strict: bool,
    values: Vec<&'a Expr>,
}

/// `strict`: a part without a direct translation is an error, and `Compiled::parts` lists it.
/// Then the code is not usable.
pub(crate) fn function<'a>(
    source: &'a Source,
    job: &'a Job<'a>,
    name: &str,
    strict: bool,
) -> Res<Compiled<'a>> {
    if matches!(job.body, Body::Other(_)) {
        return no("native body");
    }
    let (mut general, mut compared) = (BTreeSet::new(), BTreeSet::new());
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
            compared: std::mem::take(&mut compared),
            functions: BTreeSet::new(),
            framing: false,
            changing: BTreeSet::new(),
            leaked: BTreeSet::new(),
            no_variable: BTreeSet::new(),
            no_name: BTreeSet::new(),
            variable: BTreeSet::new(),
            general: std::mem::take(&mut general),
            restart: false,
            loose: false,
            repeating: false,
            fail_function: "return Ok(None);".into(),
            parts: Vec::new(),
            strict,
            values: Vec::new(),
        };
        let result = e.function();
        if e.restart {
            (general, compared) = (e.general, e.compared);
            continue;
        }
        result?;
        return Ok(e.finish(name));
    }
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
        let mut code = self.out;
        for (sorted, at) in order.iter().enumerate() {
            code = code.replace(&format!("(NODE{at})"), &format!("({sorted})"));
        }
        let nodes = order.iter().map(|at| self.nodes[*at]).collect();
        let span = self.job.body.span();
        let head = if self.job.initial {
            format!(
                "{name}(e: &mut Evaluator, x: &Expr) -> CompiledResult {{\nlet k = K{name}.of(x);"
            )
        } else {
            format!("{name}(e: &mut Evaluator, f: &Function, args: &[TypedValue], call: &Call) -> CompiledResult {{\nlet k = K{name}.of(f);")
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
                 no_variable: {}, no_name: {}, variable: {}, names: OnceLock::new() }}, run: {name} }},\n",
                span.start,
                span.end,
                list(self.no_variable.difference(&self.no_name).collect()),
                list(self.no_name.iter().collect()),
                list(self.variable.iter().collect()),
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
    fn name(&mut self, name: Ident) -> String {
        let at = self
            .names
            .iter()
            .position(|n| *n == name)
            .unwrap_or_else(|| {
                self.names.push(name);
                self.names.len() - 1
            });
        format!("k.name({at})")
    }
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
        let kind = match node {
            Node::Expr(_) => "expr",
            Node::Stmt(_) => "stmt",
            Node::Pattern(_) => "pattern",
            Node::Target(_) => "target",
        };
        format!("k.{kind}(NODE{at})")
    }

    // Variables
    fn find(&self, name: Ident) -> Option<&Variable> {
        let mut scopes = self.scopes.iter().rev();
        scopes.find_map(|scope| scope.variables.get(&name))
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
        let text: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let code = self.fresh(&format!("v_{text}_"));
        let variable = Variable {
            code: code.clone(),
            kind,
            inferred,
            unset,
            key,
            shared: false,
        };
        self.add(name, variable);
        code
    }
    fn add(&mut self, name: Ident, variable: Variable) {
        let scope = self.scopes.last_mut().unwrap();
        scope.variables.insert(name, variable);
    }
    /// Declare a variable that lives in the runtime scope of the current block.
    fn share(&mut self, name: Ident, kind: Kind) {
        self.need_frame();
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
        scopes.any(|scope| scope.variables.contains_key(&name))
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
    /// The evaluator compares this name in a second match. Write the function again with
    /// the name in a runtime scope.
    fn compare<T>(&mut self, name: Ident) -> Res<T> {
        self.compared.insert(name);
        self.restart = true;
        no("restart")
    }
    /// Run `write`, and undo its output if there is no translation.
    fn attempt<T>(&mut self, write: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let length = self.out.len();
        let scopes = self.scopes.clone();
        let (contexts, closures) = (self.contexts.len(), self.closures.len());
        let (names, nodes, parts) = (self.names.len(), self.nodes.len(), self.parts.len());
        let assumptions = (
            self.no_variable.clone(),
            self.no_name.clone(),
            self.variable.clone(),
        );
        let (loose, repeating) = (self.loose, self.repeating);
        let result = write(self);
        if result.is_err() {
            self.out.truncate(length);
            self.scopes = scopes;
            self.contexts.truncate(contexts);
            self.closures.truncate(closures);
            self.names.truncate(names);
            self.nodes.truncate(nodes);
            self.parts.truncate(parts);
            (self.no_variable, self.no_name, self.variable) = assumptions;
            (self.loose, self.repeating) = (loose, repeating);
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
        self.close_scope(start);
        self.repeating = before;
        result
    }
    fn open_scope(&mut self, real: bool) {
        self.blocks += 1;
        self.scopes.push(Scope {
            variables: BTreeMap::new(),
            real,
            frame: false,
            id: self.blocks,
        });
    }
    /// End the block that starts at `start`. The code knows only now if the block needs a
    /// runtime scope.
    fn close_scope(&mut self, start: usize) {
        let scope = self.scopes.pop().unwrap();
        if !self.framing || !scope.real {
            return;
        }
        let id = scope.id;
        let (mark, leave) = (leave_mark(id), format!("e.leave(frame{id});\n"));
        let code = self.out.split_off(start.min(self.out.len()));
        if scope.frame {
            self.line(format!("let frame{id} = e.enter();"));
            self.out.push_str(&code.replace(&mark, &leave));
            self.out.push_str(&leave);
        } else {
            self.out.push_str(&code.replace(&mark, ""));
        }
    }
    /// Write the end of the runtime scopes from the position `outside`, before a jump.
    fn leave_scopes(&mut self, outside: usize) {
        if self.framing {
            let scopes = self.scopes[outside..].iter().rev();
            let marks: String = scopes
                .filter(|scope| scope.real)
                .map(|scope| leave_mark(scope.id))
                .collect();
            self.out.push_str(&marks);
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
        self.leave_scopes(outside);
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
                if let ExprKind::Visit { .. } | ExprKind::Statement(_) = e.kind {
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
        self.positions = positions;
        self.changing = changing;
        self.framing = uses.nests || !defaults.is_empty() || !self.compared.is_empty();
        self.shared = uses.captured;
        self.shared.extend(defaults);
        self.shared.extend(self.compared.iter().copied());
        for keyword in self.job.keywords {
            if self.shared.contains(&keyword.name) {
                let presence = crate::session::keyword_presence_name(&keyword.name);
                self.shared.insert(presence.into());
            }
        }
        self.line(format!("e.check({})?;", span_code(self.job.body.span())));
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
                self.line(format!(
                    "if !args[{at}].value.matches(&f.parameter_types[{at}]) {{ return Ok(None); }}"
                ));
                if has_parameter(ty) {
                    self.line(format!(
                        "if !e.bind_type_parameters(&f.parameter_types[{at}], &args[{at}]) {{ return Ok(None); }}"
                    ));
                }
                if name == "_" {
                    continue;
                }
                let kind = if parameter.varargs {
                    Kind::Any
                } else {
                    Kind::of(ty)
                };
                let value = format!(
                    "TypedValue {{ value: args[{at}].value.clone(), ty: f.parameter_types[{at}].clone() }}"
                );
                if self.shared.contains(name) {
                    shared.push((*name, kind, value));
                    continue;
                }
                let code = self.declare(*name, kind, false, false, parameter.span.start);
                let value = kind.unwrap_any(&value);
                self.line(format!("let mut {code} = {value};"));
            }
            // A rejected call makes no runtime scope.
            start = self.out.len();
            for (name, kind, value) in shared {
                self.give(name, kind, &value, false);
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
        self.line("Ok(None)");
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
    /// Declare a variable in the runtime scope, with the value of `code`.
    fn give(&mut self, name: Ident, kind: Kind, code: &str, inferred: bool) {
        self.share(name, if inferred { Kind::Any } else { kind });
        let key = self.name(name);
        self.line(format!("e.give({key}, {code}, {inferred});"));
    }
    /// Match the parameters from left to right. Each solution runs the body.
    fn formals(&mut self, at: usize) -> Res<()> {
        let job = self.job;
        let Some(parameter) = job.parameters.get(at) else {
            return self.guarded();
        };
        if parameter.varargs {
            return no("a variable number of arguments with a pattern");
        }
        let pattern = format!("&f.parameters[{at}].pattern");
        let found = self.fresh("m");
        self.pattern_names(&parameter.pattern, false)?;
        self.line(format!(
            "let mut {found} = e.match_formal({pattern}, &args[{at}])?;"
        ));
        // The bindings of type parameters belong to one solution.
        let generic = binds_type_parameters(&parameter.pattern);
        // The evaluator removes the variables of the last solution.
        let mut later = Uses::default();
        for parameter in &job.parameters[at..] {
            later.add(Node::Pattern(&parameter.pattern));
        }
        later.bound.extend(job.keywords.iter().map(|k| k.name));
        let restores = can_repeat(&parameter.pattern) && !later.bound.is_disjoint(&self.shared);
        let place = if restores {
            Place::Formal
        } else {
            Place::Current
        };
        self.solutions(&found, &parameter.pattern, place, &mut |e| {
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
            self.leaked.extend(unknown);
            return Ok(());
        }
        self.line("let frame = e.enter();");
        for name in self.locals(&uses.read) {
            let variable = self.find(name).unwrap().clone();
            let key = self.name(name);
            let value = variable.kind.to_any(&format!("{}.clone()", variable.code));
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
                    self.line(format!("let {value} = e.take(&frame, {key});"));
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
            self.give(name, kind, &value, false);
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
            Body::Expr(expression) => {
                let value = self.expr(expression)?;
                if self
                    .parts
                    .iter()
                    .any(|(at, _)| *at == expression.span.start)
                    && self
                        .nodes
                        .contains(&self.positions[&node_address(Node::Expr(expression))])
                    && !matches!(expression.kind, ExprKind::Project(..))
                {
                    return no("the whole body is one interpreted part");
                }
                self.result(&value);
            }
            Body::Block(statement) => {
                let StmtKind::Block(statements) = &statement.kind else {
                    return no("a body without a block");
                };
                self.scoped(|e| e.block(statements))?;
                if *self.job.result == Type::Void {
                    self.leave_scopes(0);
                    self.line("return Ok(Some(void()));");
                } else {
                    self.line("return e.missing_return(f);");
                }
            }
            Body::Other(_) => unreachable!(),
        }
        Ok(())
    }
    fn result(&mut self, value: &Operand) {
        if !self.closures.is_empty() {
            self.leave_closure(Exit::Return, Some(value.any()));
            return;
        }
        self.leave_scopes(0);
        let checked = value.kind != Kind::Any && value.kind == Kind::of(self.job.result);
        if self.job.initial || checked {
            self.line(format!("return Ok(Some({}));", value.any()));
        } else {
            self.line(format!("return e.finish(f, {});", value.any()));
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
        self.end_closure("return Err(leaving());");
    }
    /// Write a `return` from the closure.
    fn end_closure(&mut self, code: &str) {
        self.leave_scopes(self.closures.last().unwrap().scopes);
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
    fn block(&mut self, statements: &'a [Stmt]) -> Res<()> {
        self.loose = false;
        for statement in statements {
            self.stmt(statement, None)?;
        }
        Ok(())
    }
    /// The body of a loop or a condition. `loose`: only a block has its own scope.
    fn nested(&mut self, statement: &'a Stmt, loose: bool) -> Res<()> {
        self.line("{");
        let loose = std::mem::replace(&mut self.loose, loose);
        self.scope(false, false, |e| e.stmt(statement, None))?;
        self.loose = loose;
        self.line("}");
        Ok(())
    }
    fn stmt(&mut self, statement: &'a Stmt, label: Option<Ident>) -> Res<()> {
        match self.attempt(|e| e.direct_stmt(statement, label)) {
            Err(reason) if self.strict && !self.restart => {
                self.parts.push((statement.span.start, reason));
                Ok(())
            }
            Err(reason) if !self.restart => self.interpreted_stmt(statement, reason),
            result => result,
        }
    }
    fn direct_stmt(&mut self, statement: &'a Stmt, label: Option<Ident>) -> Res<()> {
        match &statement.kind {
            StmtKind::Empty => {}
            StmtKind::Block(statements) => {
                self.line("{");
                let loose = self.loose;
                self.scoped(|e| e.block(statements))?;
                self.loose = loose;
                self.line("}");
            }
            StmtKind::Expr(expression) => {
                self.line("{");
                self.scoped(|e| {
                    let leaked = e.leaked.clone();
                    e.expr(expression)?;
                    e.leaked = leaked;
                    Ok(())
                })?;
                self.line("}");
            }
            StmtKind::Declare(ty, declarations) => {
                for (name, value) in declarations {
                    self.declaration(statement, ty, *name, value.as_ref())?;
                }
            }
            StmtKind::Assign(target, op, value) => self.assignment(target, op, value)?,
            StmtKind::Return(_) if self.job.initial => return no("a return outside a function"),
            StmtKind::Return(value) => {
                self.line("{");
                match value {
                    Some(value) => {
                        let value = self.expr(value)?;
                        self.result(&value);
                    }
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
                        let next = e.fresh("'then");
                        e.contexts.push(Context {
                            kind: ContextKind::If,
                            label,
                            leave: String::new(),
                            next: String::new(),
                            fail: Some(format!("break {next};")),
                            values: None,
                        });
                        e.open(&next);
                        e.nested(yes, false)?;
                        e.go(&format!("break {done};"));
                        e.line("}");
                        e.contexts.pop();
                        Ok(())
                    })
                })?;
                if let Some(no) = no {
                    self.nested(no, true)?;
                }
                self.line("}");
            }
            StmtKind::For { .. } | StmtKind::While(..) | StmtKind::DoWhile(..) => {
                self.line("{");
                self.looping(statement, label)?;
                self.line("}");
            }
            StmtKind::Switch(subject, cases) => self.switch(subject, cases)?,
            StmtKind::Labeled(label, inner) => {
                if !matches!(
                    inner.kind,
                    StmtKind::If(..)
                        | StmtKind::For { .. }
                        | StmtKind::While(..)
                        | StmtKind::DoWhile(..)
                ) {
                    return no("a label on this statement");
                }
                self.direct_stmt(inner, Some(*label))?;
            }
            StmtKind::Append(target, inner) => {
                let StmtKind::Expr(value) = &inner.kind else {
                    return no("append of a statement");
                };
                let context = self
                    .contexts
                    .iter()
                    .rev()
                    .find(|c| c.values.is_some() && (target.is_none() || c.label == *target));
                let Some(values) = context.and_then(|c| c.values.clone()) else {
                    return no("append to an outer target");
                };
                self.line("{");
                self.scoped(|e| {
                    let value = e.expr(value)?;
                    e.line(format!(
                        "{values}.push(e.appended({}, {})?);",
                        value.any(),
                        span_code(inner.span)
                    ));
                    Ok(())
                })?;
                self.line("}");
            }
            StmtKind::Break(target) | StmtKind::Continue(target) => {
                let Some(at) = self.contexts.iter().rposition(|c| {
                    c.kind == ContextKind::Loop
                        && (target.is_none() || c.label == *target || c.fail.is_none())
                }) else {
                    return no("loop control without a loop");
                };
                let context = &self.contexts[at];
                // A do-while loop does not look at the label.
                if context.label != *target && context.fail.is_some() {
                    return no("unlabeled control in a labeled loop");
                }
                let code = if matches!(statement.kind, StmtKind::Break(_)) {
                    &context.leave
                } else {
                    &context.next
                };
                self.jump(code.clone(), Some(at));
            }
            StmtKind::Fail(target) => {
                let at = self.contexts.iter().rposition(|c| {
                    c.kind == ContextKind::Case
                        || c.kind != ContextKind::Loop && target.is_none()
                        || c.kind == ContextKind::Loop && (target.is_none() || c.label == *target)
                        || target.is_some() && c.label == *target
                });
                match at.map(|at| &self.contexts[at]) {
                    Some(context) => match context.fail.clone() {
                        Some(code)
                            if target.is_some()
                                || context.kind != ContextKind::Loop
                                || context.label.is_none() =>
                        {
                            self.jump(code, at)
                        }
                        _ => return no("fail in this loop"),
                    },
                    None if target.is_none() || *target == self.job.name => {
                        self.jump(self.fail_function.clone(), None);
                    }
                    None => return no("fail with an unknown label"),
                }
            }
            StmtKind::Throw(value) => {
                self.line("{");
                let operand = self.expr(value)?;
                let span = span_code(value.span);
                self.line(format!(
                    "let v = e.required_value({}, {span})?;\nreturn Err(e.thrown(v.value, {span}));\n}}",
                    operand.any()
                ));
            }
            StmtKind::Function { name, .. } => {
                self.nested_function(&Uses::of(Node::Stmt(statement)))?;
                let node = self.node(Node::Stmt(statement));
                self.line(format!("e.nested_function({node})?;"));
                self.share(*name, Kind::Any);
                self.functions.insert(*name);
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => self.try_statement(body, handlers, finally.as_deref())?,
            StmtKind::Solve(names, bound, body) => {
                self.solve(names, bound.as_ref(), body, statement.span)?
            }
            StmtKind::Insert(_, inner) => {
                let StmtKind::Expr(value) = &inner.kind else {
                    return no("insert of a statement");
                };
                if !self.closures.iter().any(|closure| closure.visit) {
                    return no("insert outside a visit");
                }
                self.line("{");
                self.scoped(|e| {
                    let value = e.expr(value)?;
                    let span = span_code(inner.span);
                    e.insert(format!("e.inserted({}, {span})?", value.any()));
                    Ok(())
                })?;
                self.line("}");
            }
            StmtKind::Assert(condition, message) => {
                self.line("{");
                let passed = self.expr(condition)?;
                let passed = match passed.kind {
                    Kind::Bool => passed.code,
                    _ => format!(
                        "e.asserted({}, {})?",
                        passed.any(),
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
                    "return Err(e.failed_assertion({value}, {span}));\n}}\n}}"
                ));
            }
            StmtKind::LocalJavaDeclaration => return no("Java declaration"),
        }
        Ok(())
    }
    fn declaration(
        &mut self,
        statement: &'a Stmt,
        ty: &Type,
        name: Ident,
        value: Option<&'a Expr>,
    ) -> Res<()> {
        if self.loose {
            return no("a new variable in the direct body of a loop");
        }
        if self.declared_here(name) || self.leaked.contains(&name) {
            return no("second declaration in one scope");
        }
        let key = value.map_or(statement.span.start, |v| v.span.start);
        let Some(value) = value else {
            let node = self.node(Node::Stmt(statement));
            if self.shared.contains(&name) {
                let value = self.fresh("d");
                self.line(format!("let {value} = unset(e.declared_type({node})?);"));
                self.give(name, Kind::of(ty), &value, false);
                return Ok(());
            }
            let code = self.declare(name, Kind::Any, false, true, key);
            self.line(format!("let mut {code} = unset(e.declared_type({node})?);"));
            return Ok(());
        };
        let kind = Kind::of(ty);
        let result = self.fresh("d");
        self.line(format!("let {result} = {{"));
        if kind == Kind::Any {
            let node = self.node(Node::Stmt(statement));
            self.line(format!("let ty = e.declared_type({node})?;"));
        }
        let operand = self.expr(value)?;
        if kind != Kind::Any && operand.kind == kind {
            self.line(operand.owned());
        } else {
            let ty = match kind {
                Kind::Int => "Type::Int",
                Kind::Bool => "Type::Bool",
                Kind::Str => "Type::Str",
                Kind::Any => "ty",
            };
            let code = format!(
                "e.declared({}, {ty}, {})?",
                operand.any(),
                span_code(value.span)
            );
            self.line(kind.unwrap_any(&code));
        }
        self.line("};");
        if self.shared.contains(&name) {
            self.give(name, kind, &kind.to_any(&result), false);
            return Ok(());
        }
        let code = self.declare(name, kind, false, false, key);
        self.line(format!("let mut {code} = {result};"));
        Ok(())
    }
    fn assignment(&mut self, target: &'a Assignable, op: &str, value: &'a Expr) -> Res<()> {
        match &target.kind {
            AssignableKind::Name(name) if self.functions.contains(name) => {
                return no("an assignment to the name of a nested function");
            }
            AssignableKind::Name(name) if self.find(*name).is_some_and(|v| v.shared) => {
                self.assign_node(target, op, value)?;
            }
            AssignableKind::Name(name) if self.find(*name).is_some() => {
                self.line("{");
                let operand = self.expr(value)?;
                self.assign_local(*name, target.span, op, &operand)?;
                self.line("}");
            }
            AssignableKind::Name(name) if self.job.outer.contains(name) => {
                self.captured(*name)?;
                self.assign_node(target, op, value)?;
            }
            AssignableKind::Name(name) => {
                if op != "=" && op != "?=" {
                    return no("an operation on a variable without a declaration");
                }
                let result = self.fresh("d");
                self.line(format!("let {result} = {{"));
                let operand = self.expr(value)?;
                let kind = self.introduced_kind(target.span.start, operand.kind);
                if operand.kind == Kind::Any {
                    self.line(format!(
                        "e.introduced({}, {})?",
                        operand.owned(),
                        span_code(target.span)
                    ));
                } else {
                    self.line(if kind == Kind::Any {
                        operand.any()
                    } else {
                        operand.owned()
                    });
                }
                self.line("};");
                self.introduce(*name, target.span, kind, &result)?;
            }
            AssignableKind::Tuple(targets)
                if op == "="
                    && targets
                        .iter()
                        .all(|t| matches!(t.kind, AssignableKind::Name(_))) =>
            {
                self.tuple_assignment(target, targets, value)?;
            }
            _ => match self.element(target) {
                Some(element) => self.assign_element(element, op, value)?,
                None => self.assign_node(target, op, value)?,
            },
        }
        Ok(())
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
        let operand = self.expr(value)?;
        self.line(format!(
            "let rhs = {};\nlet span = e.current_span;",
            operand.any()
        ));
        let Some(default) = element.default else {
            self.line(check);
            let key = self.expr(element.key)?.any();
            self.line(assign(&key, op, "rhs"));
            self.line("}");
            return Ok(());
        };
        let key = self.expr(element.key)?.any();
        self.line(format!(
            "let key = {key};\n{check}if e.key_defined(&{slot}, &key, {index})? {{"
        ));
        // The evaluator computes the key again for each access.
        let again = |e: &mut Self| {
            if is_repeatable(element.key) {
                Ok("key".into())
            } else {
                e.expr(element.key).map(|key| key.any())
            }
        };
        let key = again(self)?;
        self.line(assign(&key, op, "rhs"));
        self.line("} else {");
        let initial = self.expr(default)?.any();
        self.line(format!(
            "let next = e.assignment_value(Some({initial}), {op:?}, rhs, span)?;"
        ));
        let key = again(self)?;
        self.line(assign(&key, "=", "next"));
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
    fn introduce(&mut self, name: Ident, target: Span, kind: Kind, value: &str) -> Res<()> {
        if self.loose {
            return no("a new variable in the direct body of a loop");
        }
        if self.leaked.contains(&name) {
            return no("a name that another part of the scope sets");
        }
        self.no_name.insert(name);
        if self.shared.contains(&name) {
            let given = self.fresh("g");
            self.line(format!("let {given} = {};", kind.to_any(value)));
            self.give(name, Kind::Any, &given, true);
            return Ok(());
        }
        let code = self.declare(name, kind, true, false, target.start);
        self.line(format!("let mut {code} = {value};"));
        Ok(())
    }
    /// Assign an operand to a Rust variable.
    fn assign_local(&mut self, name: Ident, target: Span, op: &str, operand: &Operand) -> Res<()> {
        let variable = self.find(name).unwrap().clone();
        let code = &variable.code;
        let same = operand.kind == variable.kind;
        match (variable.kind, op) {
            // The operand can be a copy of the variable itself.
            (Kind::Any, _) => self.line(format!(
                "let value = {};\ne.assign_local(&mut {code}, ({}, {}), {op:?}, value, {})?;",
                operand.any(),
                variable.inferred,
                self.keeps_variables(),
                span_code(target)
            )),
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
                    operand.any(),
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
        self.line(format!("let [{}] = {{", parts.join(", ")));
        let operand = self.expr(value)?;
        self.line(format!(
            "e.tuple_parts::<{}>({}, {})?\n}};",
            parts.len(),
            operand.any(),
            span_code(target.span)
        ));
        for (target, part) in targets.iter().zip(parts) {
            let AssignableKind::Name(name) = &target.kind else {
                unreachable!()
            };
            let shared = self.find(*name).map(|variable| variable.shared);
            if self.functions.contains(name) {
                return no("an assignment to the name of a nested function");
            } else if shared == Some(false) {
                self.assign_local(*name, target.span, "=", &Operand::new(part, Kind::Any))?;
            } else if shared.is_some() || self.job.outer.contains(name) {
                if shared.is_none() {
                    self.captured(*name)?;
                }
                let node = self.node(Node::Target(target));
                self.line(format!("e.assign({node}, \"=\", {part}, e.current_span)?;"));
            } else {
                let code = format!("e.introduced({part}, {})?", span_code(target.span));
                self.introduce(*name, target.span, Kind::Any, &code)?;
            }
        }
        Ok(())
    }
    fn captured(&mut self, name: Ident) -> Res<()> {
        if self.leaked.contains(&name) {
            return no("a name that another part of the scope sets");
        }
        self.variable.insert(name);
        Ok(())
    }
    /// Compute the value here, and let the evaluator assign it.
    fn assign_node(&mut self, target: &'a Assignable, op: &str, value: &'a Expr) -> Res<()> {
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
        for name in &uses.assigned {
            if self.find(*name).is_none() {
                if !self.job.outer.contains(name) {
                    return no("a variable without a declaration in a target");
                }
                self.captured(*name)?;
            }
        }
        let node = self.node(Node::Target(target));
        self.line("{");
        let operand = self.expr(value)?;
        self.line(format!("let rhs = {};", operand.any()));
        let call = format!("e.assign({node}, {op:?}, rhs, span).map(|_| ())");
        self.line("let span = e.current_span;");
        self.interpreted(&uses, &call, "()")?;
        self.line("}");
        Ok(())
    }
    /// Write a call that reads the local variables from a scope.
    /// The call has type `Result<_, _>`.
    fn interpreted(&mut self, uses: &Uses, call: &str, result: &str) -> Res<()> {
        let mut names: BTreeSet<_> = uses.read.union(&uses.assigned).copied().collect();
        // `name?` reads the presence of a keyword parameter.
        for name in &uses.read {
            names.insert(crate::session::keyword_presence_name(name).into());
        }
        let locals = self.locals(&names);
        let unknown = |name: &&Ident| {
            self.find(**name).is_none()
                && self.leaked.contains(*name)
                && !self.shared.contains(*name)
        };
        if let Some(name) = names.iter().find(unknown) {
            return no(format!("the name {name} from another part of the scope"));
        }
        // The runtime scopes have these variables, so the call does not set a new one.
        let known = |name: &Ident| self.find(*name).is_some() || self.variable.contains(name);
        if locals.is_empty() && uses.own.iter().all(known) {
            self.line(format!("let {result} = {call}?;"));
            return Ok(());
        }
        self.line("let frame = e.enter();");
        let mut changed = Vec::new();
        for name in &locals {
            let variable = self.find(*name).unwrap().clone();
            let key = self.name(*name);
            let value = if uses.assigned.contains(name) {
                if variable.inferred && variable.kind != Kind::Any {
                    return self.generalize(variable.key);
                }
                changed.push((variable.clone(), key.clone()));
                match variable.kind {
                    Kind::Any => format!("std::mem::replace(&mut {}, void())", variable.code),
                    kind => kind.to_any(&format!("{}.clone()", variable.code)),
                }
            } else {
                variable.kind.to_any(&format!("{}.clone()", variable.code))
            };
            self.line(format!("e.give({key}, {value}, {});", variable.inferred));
        }
        self.line(format!("let result = {call};"));
        for (variable, key) in changed {
            let value = variable.kind.unwrap_any(&format!("e.take(&frame, {key})"));
            self.line(format!("{} = {value};", variable.code));
        }
        self.line(format!("e.leave(frame);\nlet {result} = result?;"));
        Ok(())
    }
    fn interpreted_stmt(&mut self, statement: &'a Stmt, reason: String) -> Res<()> {
        if !matches!(
            statement.kind,
            StmtKind::Block(_)
                | StmtKind::Expr(_)
                | StmtKind::If(..)
                | StmtKind::For { .. }
                | StmtKind::While(..)
                | StmtKind::DoWhile(..)
                | StmtKind::Switch(..)
                | StmtKind::Try { .. }
                | StmtKind::Assert(..)
                | StmtKind::Throw(_)
                | StmtKind::Solve(..)
                | StmtKind::Labeled(..)
        ) {
            return Err(reason);
        }
        let uses = Uses::of(Node::Stmt(statement));
        // A temporary scope cannot keep a new variable for the next statements.
        if uses.transfers || self.introduces(statement) {
            return Err(reason);
        }
        self.attempt(|e| {
            let node = e.node(Node::Stmt(statement));
            e.line("{");
            e.interpreted(&uses, &format!("e.run_statement({node})"), "returned")?;
            if uses.returns {
                e.line("if let Some(value) = returned {");
                e.result(&Operand::new("value", Kind::Any));
                e.line("}");
            }
            e.line("}");
            e.parts.push((statement.span.start, reason));
            Ok(())
        })
    }
    fn labels(&mut self) -> (String, String) {
        (self.fresh("'loop"), self.fresh("'step"))
    }
    /// Write a loop. The result is the variable with the values of `append`.
    fn looping(&mut self, statement: &'a Stmt, label: Option<Ident>) -> Res<String> {
        let values = self.fresh("values");
        self.line(format!("let mut {values} = Elements::default();"));
        let (leave, step) = self.labels();
        let context = |next: String, fail: Option<String>| Context {
            kind: ContextKind::Loop,
            label,
            leave: format!("break {leave};"),
            next,
            fail,
            values: Some(values.clone()),
        };
        self.open(&leave);
        match &statement.kind {
            StmtKind::For { clauses, body } => {
                let next = format!("break {step};");
                self.contexts.push(context(next.clone(), Some(next)));
                self.scoped(|e| {
                    e.clauses(clauses, false, Mode::Shared, &mut |e| {
                        e.open(&step);
                        e.nested(body, true)?;
                        e.line("}");
                        Ok(())
                    })
                })?;
            }
            StmtKind::While(clauses, body) => {
                let ran = self.fresh("ran");
                let round = self.fresh("'round");
                let done = format!("{ran} = true; break {round};");
                self.contexts
                    .push(context(done.clone(), Some(format!("break {step};"))));
                self.line(format!("loop {{\nlet mut {ran} = false;"));
                self.open(&round);
                self.clauses(clauses, false, Mode::Shared, &mut |e| {
                    e.line(format!("e.check({})?;", span_code(statement.span)));
                    e.open(&step);
                    e.nested(body, true)?;
                    e.go(&done);
                    e.line("}");
                    Ok(())
                })?;
                self.line(format!("}}\nif !{ran} {{ break; }}\n}}"));
            }
            StmtKind::DoWhile(body, condition) => {
                self.contexts.push(context(format!("break {step};"), None));
                self.line(format!("loop {{\ne.check({})?;", span_code(statement.span)));
                let condition = self.scope(false, true, |e| {
                    e.open(&step);
                    e.nested(body, true)?;
                    e.line("}");
                    e.boolean(condition)
                })?;
                self.line(format!("if !{condition} {{ break; }}\n}}"));
            }
            _ => unreachable!(),
        }
        self.contexts.pop();
        self.line("}");
        Ok(values)
    }
    fn switch(&mut self, subject: &'a Expr, cases: &'a [SwitchCase]) -> Res<()> {
        let interpolated = |case: &SwitchCase| {
            case.pattern
                .as_ref()
                .is_some_and(crate::session::has_interpolated_string)
        };
        if cases.iter().any(interpolated) {
            return no("interpolated pattern in a switch");
        }
        let done = self.fresh("'switch");
        self.open(&done);
        let value = self.expr(subject)?;
        let value = self.keep(value.any(), Kind::Any).code;
        for case in cases {
            let once = !case.body.iter().any(|s| Uses::of(Node::Stmt(s)).transfers);
            let pattern = case.pattern.as_ref();
            // The evaluator keeps the scope of the case for the next solution.
            if !once
                && (!case.guard.is_empty() || pattern.is_some_and(can_repeat))
                && case.body.iter().any(|s| self.introduces(s))
            {
                return no("a new variable in a case with more solutions");
            }
            let mut run = |e: &mut Self| {
                e.clauses(&case.guard, once, Mode::Shared, &mut |e| {
                    let next = e.case();
                    e.open(&next);
                    e.scope(false, false, |e| e.block(&case.body))?;
                    e.go(&format!("break {done};"));
                    e.line("}");
                    e.contexts.pop();
                    Ok(())
                })
            };
            let Some(pattern) = &case.pattern else {
                self.scoped(run)?;
                continue;
            };
            self.pattern_names(pattern, false)?;
            let node = self.node(Node::Pattern(pattern));
            self.line(format!("if !skips_case({node}, &{value}.value) {{"));
            let found = self.fresh("m");
            self.scoped(|e| {
                e.line(format!(
                    "let mut {found} = e.match_case({node}, &{value})?;"
                ));
                e.solutions(&found, pattern, Place::Current, &mut run)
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
    ) -> Res<Operand> {
        let interpolated = |case: &VisitCase| {
            let pattern = case.pattern.as_ref();
            pattern.is_some_and(crate::session::has_interpolated_string)
        };
        if cases.iter().any(interpolated) {
            return no("interpolated pattern in a visit");
        }
        let node = self.node(Node::Expr(expression));
        let subject = self.expr(subject)?;
        let (result, visited) = (self.fresh("w"), self.fresh("visited"));
        let loose = self.loose;
        let leaked = self.leaked.clone();
        self.closure(true, &result, |e| {
            e.line(format!(
                "let {result} = e.run_visit({node}, {}, \
                 &mut |e: &mut Evaluator, {visited}: &mut Visited| \
                 -> Result<Rule, ExecutionError> {{",
                subject.any()
            ));
            for (at, case) in cases.iter().enumerate() {
                e.visit_case(at, case, &visited)?;
                e.leaked = leaked.clone();
            }
            e.line("Ok(Rule::Skip)\n});");
            Ok(())
        })?;
        self.loose = loose;
        Ok(self.keep(format!("{result}?"), Kind::Any))
    }
    fn visit_case(&mut self, at: usize, case: &'a VisitCase, visited: &str) -> Res<()> {
        let once = match &case.body {
            VisitCaseBody::Rewrite(value) => !Uses::of(Node::Expr(value)).transfers,
            VisitCaseBody::Action(body) => !body.iter().any(|s| Uses::of(Node::Stmt(s)).transfers),
        };
        let repeats =
            !once && (!case.guard.is_empty() || case.pattern.as_ref().is_some_and(can_repeat));
        let found = self.fresh("m");
        if let Some(pattern) = &case.pattern {
            self.pattern_names(pattern, false)?;
        }
        self.line(format!(
            "if let Some(mut {found}) = e.visit_case({visited}, {at})? {{"
        ));
        let mut run = |e: &mut Self| {
            e.clauses(&case.guard, once, Mode::Shared, &mut |e| {
                let next = e.case();
                e.open(&next);
                e.line(format!("{visited}.enter({found}.range());"));
                match &case.body {
                    VisitCaseBody::Rewrite(value) => {
                        let value = e.expr(value)?;
                        e.insert(value.any());
                    }
                    VisitCaseBody::Action(body) => {
                        // The evaluator keeps the scope of the case for the next solution.
                        if repeats && body.iter().any(|s| e.introduces(s)) {
                            return no("a new variable in a case with more solutions");
                        }
                        e.block(body)?;
                        e.end_closure("return Ok(Rule::Keep);");
                    }
                }
                e.line(format!("}}\n{visited}.active = false;"));
                e.contexts.pop();
                Ok(())
            })
        };
        self.scoped(|e| match &case.pattern {
            Some(pattern) => e.solutions(&found, pattern, Place::Current, &mut run),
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
    ) -> Res<()> {
        let default = handlers.iter().filter(|h| h.pattern.is_none());
        let mut parts = default.map(|h| &h.body).chain(finally).chain([body]);
        if parts.any(|part| self.introduces(part)) {
            return no("a new variable in the direct body of a try");
        }
        const CALL: &str = "(|e: &mut Evaluator| -> Result<_, ExecutionError> {";
        const END: &str = "})(&mut *e);";
        let (result, thrown) = (self.fresh("w"), self.fresh("thrown"));
        let span = span_code(body.span);
        self.line("{");
        // An error leaves the runtime scopes of the body open.
        let restore = if self.framing {
            let scope = self.fresh("scope");
            self.line(format!("let {scope} = e.scope;"));
            format!("e.scope = {scope};\n")
        } else {
            String::new()
        };
        self.closure(false, &result, |e| {
            e.line(format!(
                "e.check_stack({span})?;\nlet mut {result} = {CALL}"
            ));
            e.nested(body, false)?;
            e.line(format!(
                "Ok(())\n{END}\n{restore}if let Some({thrown}) = e.caught(&mut {result}, {span}) {{\n\
                 let handled = {CALL}"
            ));
            for handler in handlers {
                e.line(format!("e.check({})?;", span_code(handler.body.span)));
                let Some(pattern) = &handler.pattern else {
                    e.nested(&handler.body, false)?;
                    e.end_closure("return Ok(true);");
                    continue;
                };
                e.pattern_names(pattern, false)?;
                let node = e.node(Node::Pattern(pattern));
                let found = e.fresh("m");
                e.line(format!(
                    "let mut {found} = e.match_case({node}, &{thrown})?;"
                ));
                e.solutions(&found, pattern, Place::Fresh, &mut |e| {
                    let next = e.case();
                    e.open(&next);
                    e.nested(&handler.body, false)?;
                    e.end_closure("return Ok(true);");
                    e.line("}");
                    e.contexts.pop();
                    Ok(())
                })?;
            }
            e.line(format!(
                "Ok(false)\n{END}\n{restore}match handled {{\nOk(true) => {result} = Ok(()),\n\
                 Ok(false) => {{}}\nErr(error) => {result} = Err(error),\n}}\n}}"
            ));
            if let Some(finally) = finally {
                e.line(format!("let cleanup = {CALL}"));
                e.nested(finally, false)?;
                e.line(format!(
                    "Ok(())\n{END}\n{restore}\
                     if cleanup.is_err() && !stops(&{result}) {{ {result} = cleanup; }}"
                ));
            }
            Ok(())
        })?;
        self.line(format!("{result}?;\n}}"));
        Ok(())
    }
    fn solve(
        &mut self,
        names: &[(Ident, Span)],
        bound: Option<&'a Expr>,
        body: &'a Stmt,
        span: Span,
    ) -> Res<()> {
        if self.introduces(body) {
            return no("a new variable in the direct body of a solve");
        }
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
                "}};\nlet mut {rounds} = 0usize;\nloop {{\ne.check({span})?;"
            ));
            let values = e.scope(false, true, |e| {
                e.nested(body, true)?;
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
            values.push(format!("{}.value", self.read(*name, *span)?.any()));
        }
        Ok(format!("vec![{}]", values.join(", ")))
    }
    /// Start a case that catches each `fail`. The result is the label of its block.
    fn case(&mut self) -> String {
        let next = self.fresh("'case");
        self.contexts.push(Context {
            kind: ContextKind::Case,
            label: None,
            leave: String::new(),
            next: String::new(),
            fail: Some(format!("break {next};")),
            values: None,
        });
        next
    }
    /// The statement adds a variable to the current scope.
    fn introduces(&self, statement: &Stmt) -> bool {
        match &statement.kind {
            StmtKind::Declare(..) | StmtKind::Function { .. } => true,
            StmtKind::Assign(target, ..) => {
                let assigned = Uses::of(Node::Target(target)).assigned;
                assigned
                    .iter()
                    .any(|name| self.find(*name).is_none() && !self.job.outer.contains(name))
            }
            StmtKind::Assert(condition, _) => searches(condition),
            StmtKind::Labeled(_, inner)
            | StmtKind::DoWhile(inner, _)
            | StmtKind::If(_, _, Some(inner)) => self.introduces(inner),
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => {
                self.introduces(body)
                    || handlers.iter().any(|h| self.introduces(&h.body))
                    || finally.as_deref().is_some_and(|s| self.introduces(s))
            }
            _ => false,
        }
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
            return solution(self);
        };
        let fresh = mode == Mode::Fresh && rest.is_empty();
        self.scope(mode != Mode::Any, false, |e| match first {
            // A later test can need the next solution of this one.
            Clause::Filter(condition) => {
                // The new scope has copies of the variables of the test.
                let copies = searches(condition)
                    && !Uses::of(Node::Expr(condition)).own.is_disjoint(&e.shared);
                e.condition(condition, once && rest.is_empty(), false, &mut |e| {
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
            }
            Clause::Bind {
                pattern,
                iterable,
                span,
            } => {
                let place = if fresh { Place::Fresh } else { Place::Last };
                e.enumerate(pattern, iterable, *span, place, &mut |e| {
                    e.clauses(rest, once, mode, solution)
                })
            }
        })
    }
    /// `shared`: the evaluator keeps the pattern variables in the scope of the expression.
    fn condition(
        &mut self,
        condition: &'a Expr,
        once: bool,
        shared: bool,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        match &condition.kind {
            ExprKind::Match(pattern, subject, negative) => {
                let names = self.pattern_names(pattern, shared)?;
                let node = self.node(Node::Pattern(pattern));
                let found = self.fresh("m");
                self.line(format!("let mut {found} = {{"));
                let subject = self.expr(subject)?;
                let shares = self.is_shared(pattern);
                let operation = if shares {
                    "match_shared"
                } else {
                    "match_value"
                };
                self.line(format!("e.{operation}({node}, {})?\n}};", subject.any()));
                if *negative {
                    let keys = self.shared_keys(&names);
                    self.leaked.extend(names.into_iter().map(|(name, ..)| name));
                    if shares {
                        // The evaluator also sets the variables of a pattern that fails.
                        self.need_frame();
                        let (bound, refuted) = (self.fresh("bound"), self.fresh("refuted"));
                        self.line(format!(
                            "let {bound} = {found}.next(e)?;\nlet {refuted} = {bound}.is_none();\n\
                             if let Some(mut bound) = {bound}.or_else(|| {found}.last()) {{"
                        ));
                        for key in keys {
                            self.line(format!("e.bind(&mut bound, {key});"));
                        }
                        self.line(format!("}}\nif {refuted} {{"));
                        solution(self)?;
                        self.line("}");
                        return Ok(());
                    }
                    self.line(format!("if {found}.next(e)?.is_none() {{"));
                    solution(self)?;
                    self.line("}");
                    return Ok(());
                }
                self.solutions(&found, pattern, Place::Last, solution)
            }
            ExprKind::Enumerate(pattern, iterable) => {
                if shared {
                    return no("a generator in a shared scope");
                }
                self.enumerate(pattern, iterable, condition.span, Place::Last, solution)
            }
            ExprKind::Binary(op, left, right) if op == "&&" => {
                self.condition(left, false, shared, &mut |e| {
                    e.condition(right, once, shared, solution)
                })
            }
            ExprKind::Binary(op, ..) if op == "||" && !once => {
                // Each operand that is true is a solution.
                let mut operands = Vec::new();
                disjuncts(condition, &mut operands);
                if operands.iter().any(|e| searches(e) || has_alternatives(e)) {
                    return no("a disjunction with more solutions of an operand");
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
            ExprKind::Binary(op, _, right)
                if op == "==>" && !once && (searches(right) || has_alternatives(right)) =>
            {
                no("an implication with more solutions")
            }
            ExprKind::Binary(op, left, right)
                if op == "<==>" && !once && (has_alternatives(left) || has_alternatives(right)) =>
            {
                no("an equivalence with more solutions")
            }
            _ => {
                let value = self.boolean(condition)?;
                self.line(format!("if {value} {{"));
                solution(self)?;
                self.line("}");
                Ok(())
            }
        }
    }
    /// The first result of a condition, as a Rust Boolean.
    fn boolean(&mut self, condition: &'a Expr) -> Res<String> {
        match &condition.kind {
            ExprKind::Match(..) | ExprKind::Enumerate(..) => {}
            ExprKind::Binary(op, ..) if op == "&&" => {}
            ExprKind::Binary(op, left, right) if matches!(op.as_str(), "||" | "==>") => {
                let value = self.fresh("b");
                let before = self.leaked.clone();
                let left = self.scoped(|e| e.boolean(left))?;
                let left_names = std::mem::replace(&mut self.leaked, before);
                self.line(format!("let {value} = if {left} {{"));
                // The right operand does not see the variables of the left operand.
                if op == "||" {
                    self.line("true\n} else {");
                    let right = self.boolean(right)?;
                    self.line(format!("{right}\n}};"));
                    self.leaked.extend(left_names);
                } else {
                    let right = self.boolean(right)?;
                    self.line(format!("{right}\n}} else {{ true }};"));
                }
                return Ok(value);
            }
            ExprKind::Binary(op, left, right) if op == "<==>" => {
                if searches(left) || searches(right) {
                    return no("an equivalence with a pattern");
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
                    "e.truth({}, {})?",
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
        let shared = !matches!(condition.kind, ExprKind::Enumerate(..));
        self.scope(!shared, false, |e| {
            e.condition(condition, true, shared, &mut |e| {
                e.line(format!("{value} = true;"));
                e.go(&format!("break {done};"));
                Ok(())
            })
        })?;
        self.line("}");
        Ok(value)
    }
    /// A condition whose variables are not visible in another part.
    fn isolated(&mut self, condition: &'a Expr) -> Res<String> {
        let leaked = self.leaked.clone();
        let value = self.scoped(|e| e.boolean(condition));
        self.leaked = leaked;
        value
    }
    /// Check the names of a pattern, and give the variables that it sets.
    fn pattern_names(&mut self, pattern: &Pattern, shared: bool) -> Res<Vec<(Ident, Kind)>> {
        let uses = Uses::of(Node::Pattern(pattern));
        if let Some(name) = uses.read.iter().find(|name| self.find(**name).is_some()) {
            return no(format!("a pattern that reads the variable {name}"));
        }
        if let Some(name) = uses.read.iter().find(|name| self.leaked.contains(*name)) {
            return no(format!("the name {name} from another part of the scope"));
        }
        let mut names = Vec::new();
        collect_names(pattern, &mut names)?;
        for (name, _) in &names {
            if shared && self.find(*name).is_some() {
                return no("a pattern variable that hides a variable in one scope");
            }
        }
        if self.repeating {
            let mut compared = uses.read.intersection(&uses.bound);
            if let Some(name) = compared.find(|name| !self.shared.contains(*name)) {
                return self.compare(*name);
            }
        }
        if shared {
            self.leaked.extend(names.iter().map(|(name, _)| *name));
        }
        self.no_variable
            .extend(uses.read.intersection(&uses.bound).copied());
        Ok(names)
    }
    /// Write the code for each solution of a `Match`.
    fn solutions(
        &mut self,
        found: &str,
        pattern: &Pattern,
        place: Place,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let mut names = Vec::new();
        collect_names(pattern, &mut names)?;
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
        self.line(format!("{test} let Some(mut bound) = {found}.next(e)? {{"));
        self.scope(place == Place::Fresh, repeats, |e| {
            if let Some(before) = before {
                e.line(format!("e.restore(&{before});"));
            }
            for (name, kind) in names {
                let key = e.name(name);
                if e.shared.contains(&name) {
                    e.share(name, Kind::Any);
                    e.line(format!("e.bind(&mut bound, {key});"));
                    continue;
                }
                let leaked = e.leaked.contains(&name);
                let code = e.declare(name, kind, true, false, pattern.span.start);
                debug_assert!(!leaked || e.find(name).is_some());
                e.pattern_variable(name, pattern.span.start, kind);
                let kind = e.find(name).unwrap().kind;
                e.line(format!(
                    "let mut {code} = {};",
                    kind.unwrap_any(&format!("bound.take({key})"))
                ));
            }
            solution(e)
        })?;
        self.line("}");
        if !last.is_empty() {
            self.line(format!("e.bind_last({found}, &[{}]);", last.join(", ")));
        }
        Ok(())
    }
    /// The code for the names that live in runtime scopes.
    fn shared_keys(&mut self, names: &[(Ident, Kind)]) -> Vec<String> {
        let names = names.iter().map(|(name, _)| *name);
        let shared: Vec<_> = names.filter(|name| self.shared.contains(name)).collect();
        shared.into_iter().map(|name| self.name(name)).collect()
    }
    /// A pattern variable with a general type keeps the general Rust type.
    fn pattern_variable(&mut self, name: Ident, key: usize, kind: Kind) {
        if self.general.contains(&key) {
            let variables = &mut self.scopes.last_mut().unwrap().variables;
            variables.get_mut(&name).unwrap().kind = Kind::Any;
        } else {
            debug_assert_eq!(self.find(name).unwrap().kind, kind);
        }
    }
    fn enumerate(
        &mut self,
        pattern: &'a Pattern,
        iterable: &'a Expr,
        span: Span,
        place: Place,
        solution: &mut Solution<'_, 'a>,
    ) -> Res<()> {
        let fresh = place == Place::Fresh;
        let shares = self.is_shared(pattern);
        let check = format!("e.check({})?;", span_code(span));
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
                    self.line(format!(
                        "let mut {at} = {first};\nlet {end} = {last};\n\
                         let {step} = Integer::Small(if {at} <= {end} {{ 1 }} else {{ -1 }});\n\
                         while {at} != {end} {{\n{check}"
                    ));
                    let names = self.pattern_names(pattern, false)?;
                    let value = self.fresh("i");
                    self.line(format!(
                        "let {value} = {at}.clone();\n{at} = &{at} + &{step};"
                    ));
                    self.scope(fresh, true, |e| {
                        for (name, _) in names {
                            let key = pattern.span.start;
                            let code = e.declare(name, Kind::Int, true, false, key);
                            e.pattern_variable(name, key, Kind::Int);
                            let kind = e.find(name).unwrap().kind;
                            let value = if kind == Kind::Any {
                                Kind::Int.to_any(&value)
                            } else {
                                value.clone()
                            };
                            e.line(format!("let mut {code} = {value};"));
                        }
                        solution(e)
                    })?;
                    self.line("}");
                    return Ok(());
                }
                Err(_) if !self.restart => {}
                Err(reason) => return Err(reason),
            }
        }
        let subject = self.expr(iterable)?;
        self.pattern_names(pattern, false)?;
        let node = self.node(Node::Pattern(pattern));
        let (items, ty, resolved, item) = (
            self.fresh("items"),
            self.fresh("ty"),
            self.fresh("p"),
            self.fresh("x"),
        );
        self.line(format!(
            "let ({items}, {ty}, {resolved}) = e.enumeration({node}, {}, {}, {})?;",
            subject.any(),
            span_code(iterable.span),
            span_code(span)
        ));
        let fields = match &pattern.kind {
            PatternKind::Tuple(fields) if !fields.is_empty() && fields.iter().all(is_direct) => {
                Some(&fields[..])
            }
            _ if is_direct(pattern) => Some(std::slice::from_ref(pattern)),
            _ => None,
        };
        let mut distinct = BTreeSet::new();
        // A second use of a name is a test.
        let mut repeats = |field: &Pattern| match &field.kind {
            PatternKind::Name(name) | PatternKind::Typed(_, name) => {
                name != "_" && !distinct.insert(*name)
            }
            _ => false,
        };
        let Some(fields) = fields.filter(|fields| !shares && !fields.iter().any(&mut repeats))
        else {
            let (single, found) = (self.fresh("single"), self.fresh("m"));
            let operation = if shares {
                "match_shared_element"
            } else {
                "match_element"
            };
            self.line(format!(
                "let {single} = is_single(&{resolved}, &mut Vec::new());\n\
                 for {item} in {items}.iter() {{\n{check}\n\
                 let mut {found} = e.{operation}(&{resolved}, {single}, {item}, &{ty})?;"
            ));
            self.scope(false, true, |e| {
                e.solutions(&found, pattern, place, solution)
            })?;
            self.line("}");
            return Ok(());
        };
        let parts: Vec<_> = fields.iter().map(|_| self.fresh("q")).collect();
        self.line(format!(
            "for {item} in {items}.iter() {{\n{check}\n\
             let Some([{}]) = e.element::<{}>(&{resolved}, {item}, &{ty})? else {{ continue }};",
            parts.join(", "),
            parts.len()
        ));
        self.scope(fresh, true, |e| {
            for (field, part) in fields.iter().zip(&parts) {
                let mut names = Vec::new();
                collect_names(field, &mut names)?;
                for (name, kind) in names {
                    let key = field.span.start;
                    let code = e.declare(name, kind, true, false, key);
                    e.pattern_variable(name, key, kind);
                    let kind = e.find(name).unwrap().kind;
                    e.line(format!("let mut {code} = {};", kind.unwrap_any(part)));
                }
            }
            solution(e)
        })?;
        self.line("}");
        Ok(())
    }

    // Expressions
    fn expr(&mut self, expression: &'a Expr) -> Res<Operand> {
        match self.attempt(|e| e.block_expr(expression)) {
            Err(reason) if self.strict && !self.restart => {
                self.parts.push((expression.span.start, reason));
                Ok(Operand::new("void()", Kind::Any))
            }
            Err(reason) if !self.restart => self.interpreted_expr(expression, reason),
            result => result,
        }
    }
    /// An expression in its own Rust block. The temporary values end with the expression.
    /// A later assignment then owns its collection and does not copy it.
    fn block_expr(&mut self, expression: &'a Expr) -> Res<Operand> {
        if let ExprKind::Name(_)
        | ExprKind::Boolean(_)
        | ExprKind::Integer(_)
        | ExprKind::String(_) = expression.kind
        {
            return self.direct_expr(expression);
        }
        let start = self.out.len();
        let operand = self.direct_expr(expression)?;
        if operand.variable {
            return Ok(operand);
        }
        let result = self.fresh("r");
        self.out.insert_str(start, &format!("let {result} = {{\n"));
        self.line(format!("{}\n}};", operand.code));
        Ok(Operand::new(result, operand.kind))
    }
    fn interpreted_expr(&mut self, expression: &'a Expr, reason: String) -> Res<Operand> {
        let uses = Uses::of(Node::Expr(expression));
        if uses.transfers || uses.returns {
            return Err(reason);
        }
        if matches!(expression.kind, ExprKind::Splice(_)) {
            return Err(reason);
        }
        let hidden = uses.bound.iter().any(|name| self.find(*name).is_some());
        if searches(expression) && hidden {
            return no("a pattern variable that hides a variable in one scope");
        }
        // A temporary scope cannot set the variables of a runtime scope.
        if searches(expression) && !uses.bound.is_disjoint(&self.shared) {
            return Err(reason);
        }
        // The evaluator can create these names in the enclosing scope.
        for name in &uses.assigned {
            if self.find(*name).is_none() && !uses.bound.contains(name) {
                if self.shared.contains(name) && !self.job.outer.contains(name) {
                    return Err(reason);
                }
                if !self.job.outer.contains(name) {
                    self.leaked.insert(*name);
                } else {
                    self.captured(*name)?;
                }
            }
        }
        let result = self.attempt(|e| {
            let node = e.node(Node::Expr(expression));
            let result = e.fresh("t");
            e.line(format!("let {result} = {{"));
            e.interpreted(&uses, &format!("e.expr({node})"), "value")?;
            e.line("value\n};");
            e.parts.push((expression.span.start, reason));
            Ok(Operand::new(result, Kind::Any))
        })?;
        if searches(expression) {
            self.leaked.extend(uses.bound);
        }
        Ok(result)
    }
    fn direct_expr(&mut self, expression: &'a Expr) -> Res<Operand> {
        let span = span_code(expression.span);
        self.at(expression.span);
        Ok(match &expression.kind {
            ExprKind::Integer(raw) => match crate::session::parse_integer(raw) {
                crate::integer::Integer::Small(n) => {
                    self.keep(format!("Integer::Small({n})"), Kind::Int)
                }
                _ => return no("a large integer"),
            },
            ExprKind::Boolean(value) => Operand::new(value.to_string(), Kind::Bool),
            ExprKind::String(value) => self.keep(format!("String::from({value:?})"), Kind::Str),
            ExprKind::Name(name) => self.read(*name, expression.span)?,
            ExprKind::Interpolated(parts) => self.interpolated(parts)?,
            ExprKind::Call(callee, arguments) => self.call(callee, arguments, expression.span)?,
            ExprKind::Binary(op, ..) if matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") => {
                Operand::new(self.boolean(expression)?, Kind::Bool)
            }
            ExprKind::Unary(op, _) if op == "!" => {
                Operand::new(self.boolean(expression)?, Kind::Bool)
            }
            ExprKind::Match(..) | ExprKind::Enumerate(..) => {
                Operand::new(self.boolean(expression)?, Kind::Bool)
            }
            ExprKind::Binary(op, ..) if matches!(op.as_str(), "<<" | ">>") => {
                return no("an unsupported operator")
            }
            ExprKind::Binary(op, left, right) => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                self.binary(op, &a, &b, right.span)
            }
            ExprKind::Unary(op, operand) => {
                let operand = self.expr(operand)?;
                if op == "-" && operand.kind == Kind::Int {
                    return Ok(self.keep(format!("-&{}", operand.code), Kind::Int));
                }
                self.keep(
                    format!("e.unary_value({op:?}, {}, {span})?", operand.any()),
                    Kind::Any,
                )
            }
            ExprKind::Conditional(condition, yes, no) => {
                let condition = self.boolean(condition)?;
                self.choice(&format!("if {condition}"), yes, "else", no)?
            }
            ExprKind::Otherwise(value, otherwise) => {
                let found = self.fresh("o");
                match &value.kind {
                    ExprKind::Index(receiver, keys) if keys.len() == 1 => {
                        let key = &keys[0];
                        if !is_simple(receiver) || !is_simple(key) || is_wildcard(key) {
                            return no("a computed value with a default");
                        }
                        let receiver = self.expr(receiver)?;
                        let index = self.expr(key)?;
                        let span = span_code(key.span);
                        self.line(format!(
                            "let value = {};\nlet keys = [Some({})];\n\
                             let defined = e.subscript_defined(value, &keys, {span});\n\
                             let {found} = e.optional(defined, |e| e.subscript(value, &keys, {span}))?;",
                            receiver.any_ref(),
                            index.any(),
                        ));
                    }
                    ExprKind::Field(receiver, name) if is_simple(receiver) => {
                        let span = span_code(receiver.span);
                        let receiver = self.expr(receiver)?;
                        self.line(format!(
                            "let value = {};\n\
                             let defined = e.field_defined(value, {name:?}, {span});\n\
                             let {found} = e.optional(defined, |e| e.field_result(value, {name:?}, {span}))?;",
                            receiver.any_ref(),
                        ));
                    }
                    _ => return no("this value with a default"),
                }
                let result = self.fresh("t");
                self.line(format!(
                    "let {result} = if let Some(value) = {found} {{ value }} else {{"
                ));
                let other = self.expr(otherwise)?;
                self.line(format!("{}\n}};", other.any()));
                Operand::new(result, Kind::Any)
            }
            ExprKind::Defined(value) => match &value.kind {
                ExprKind::Name(name) => {
                    let presence = crate::session::keyword_presence_name(name).into();
                    let variable = self.find(*name).filter(|variable| !variable.shared);
                    match (self.find(presence).filter(|p| !p.shared), variable) {
                        (Some(presence), _) => Operand::new(presence.code.clone(), Kind::Bool),
                        (None, Some(variable)) if variable.unset => {
                            return no("a definedness test")
                        }
                        (None, Some(_)) => {
                            let outer = self.shared.contains(&presence)
                                || self.job.outer.contains(&presence);
                            if !outer {
                                return Ok(Operand::new("true", Kind::Bool));
                            }
                            // An enclosing function can have a keyword parameter with this name.
                            let key = self.name(presence);
                            self.keep(format!("e.local_defined({key})"), Kind::Bool)
                        }
                        (None, None)
                            if self.leaked.contains(name) && !self.shared.contains(name) =>
                        {
                            return no("a definedness test")
                        }
                        (None, None) => {
                            let key = self.name(*name);
                            let span = span_code(value.span);
                            self.keep(format!("e.name_defined({key}, {span})?"), Kind::Bool)
                        }
                    }
                }
                ExprKind::Index(receiver, keys) => {
                    self.at(value.span);
                    let receiver = self.expr(receiver)?;
                    let keys_code = self.keys(keys)?;
                    let code = format!(
                        "e.subscript_defined({}, &[{keys_code}], {})?",
                        receiver.any_ref(),
                        span_code(keys[0].span)
                    );
                    self.keep(code, Kind::Bool)
                }
                ExprKind::Field(receiver, name) => {
                    let span = span_code(receiver.span);
                    let receiver = self.expr(receiver)?;
                    let code =
                        format!("e.field_defined({}, {name:?}, {span})?", receiver.any_ref());
                    self.keep(code, Kind::Bool)
                }
                _ => return no("a definedness test"),
            },
            ExprKind::Statement(statement) => match &statement.kind {
                StmtKind::Expr(inner) => self.scoped(|e| e.expr(inner))?,
                StmtKind::For { .. } | StmtKind::While(..) | StmtKind::DoWhile(..) => {
                    let result = self.fresh("t");
                    self.line(format!("let {result} = {{"));
                    let values = self.looping(statement, None)?;
                    self.line(format!(
                        "TypedValue::plain(Value::List({values}.into()))\n}};"
                    ));
                    Operand::new(result, Kind::Any)
                }
                _ => return no("a statement as an expression"),
            },
            ExprKind::Index(receiver, keys) => {
                let receiver = self.expr(receiver)?;
                let codes = self.keys(keys)?;
                let code = format!(
                    "e.subscript({}, &[{codes}], {})?",
                    receiver.any_ref(),
                    span_code(keys[0].span)
                );
                self.keep(code, Kind::Any)
            }
            ExprKind::Field(receiver, name) => {
                let value = self.expr(receiver)?;
                let code = format!(
                    "e.field_result({}, {name:?}, {})?",
                    value.any_ref(),
                    span_code(receiver.span)
                );
                self.keep(code, Kind::Any)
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
                    "e.field_update({}, {name:?}, {}, {})?",
                    receiver.any(),
                    update.any(),
                    span_code(value.span)
                );
                self.keep(code, Kind::Any)
            }
            ExprKind::Project(receiver, _) => {
                let node = self.node(Node::Expr(expression));
                let value = self.expr(receiver)?;
                self.keep(
                    format!("e.project({}, {node})?", value.any_ref()),
                    Kind::Any,
                )
            }
            ExprKind::Range(first, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                let code = format!(
                    "e.numeric_range({}, None, {}, {span})?",
                    first.any(),
                    last.any()
                );
                self.keep(code, Kind::Any)
            }
            ExprKind::RangeStep(first, second, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                let second = self.expr(second)?;
                let code = format!(
                    "e.numeric_range({}, Some({}), {}, {span})?",
                    first.any(),
                    second.any(),
                    last.any()
                );
                self.keep(code, Kind::Any)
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
                    "e.slice_value({}, [{}], {}, {span})?",
                    receiver.any(),
                    bounds.join(", "),
                    span_code(last.map_or(expression.span, |bound| bound.span))
                );
                self.keep(code, Kind::Any)
            }
            ExprKind::Tuple(items) => {
                let mut codes = Vec::new();
                for item in items {
                    codes.push(self.required(item)?);
                }
                self.keep(
                    format!("TypedValue::tuple(vec![{}])", codes.join(", ")),
                    Kind::Any,
                )
            }
            ExprKind::List(items) | ExprKind::Set(items) => {
                let set = matches!(expression.kind, ExprKind::Set(_));
                self.collection(set, |e, collector| {
                    e.elements(items, collector, expression.span)
                })?
            }
            ExprKind::Map(items) => self.mapping(|e, collector| {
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
                    (CollectionKind::Map, Some(value)) => self.mapping(|e, collector| {
                        e.clauses(clauses, false, Mode::Shared, &mut |e| {
                            e.entry(&results[0], value, collector, span, false)
                        })
                    })?,
                    (CollectionKind::List | CollectionKind::Set, None) => {
                        let set = matches!(kind, CollectionKind::Set);
                        self.collection(set, |e, collector| {
                            e.clauses(clauses, false, Mode::Shared, &mut |e| {
                                e.elements(results, collector, span)
                            })
                        })?
                    }
                    _ => return no("this comprehension"),
                }
            }
            ExprKind::Quantifier { all, clauses } => self.quantifier(*all, clauses)?,
            ExprKind::Reducer {
                initial,
                result,
                clauses,
            } => {
                let it: Ident = "it".into();
                if self.find(it).is_some() || self.job.outer.contains(&it) {
                    return no("a reducer in a reducer");
                }
                let mut uses = Uses::default();
                walk::clauses(clauses, &mut |node| uses.add(node));
                if uses.read.contains(&it) {
                    return no("a reducer with a clause that reads its value");
                }
                let first = self.required(initial)?;
                let value = self.fresh("t");
                self.line(format!("let {value} = {{\nlet mut accumulator = {first};"));
                self.no_name.insert(it);
                self.scoped(|e| {
                    let shared = e.shared.contains(&it);
                    if !shared {
                        let variable = Variable {
                            code: "accumulator".into(),
                            kind: Kind::Any,
                            inferred: true,
                            unset: false,
                            key: expression.span.start,
                            shared: false,
                        };
                        e.add(it, variable);
                    }
                    e.clauses(clauses, false, Mode::Fresh, &mut |e| {
                        if shared {
                            e.give(it, Kind::Any, "accumulator.clone()", true);
                        }
                        let next = e.required(result)?;
                        e.line(format!("accumulator = {next};"));
                        Ok(())
                    })
                })?;
                self.line("accumulator\n};");
                Operand::new(value, Kind::Any)
            }
            ExprKind::Real(raw) => {
                self.keep(format!("e.real_literal({raw:?}, {span})?"), Kind::Any)
            }
            ExprKind::Rational(raw) => {
                self.keep(format!("e.rational_literal({raw:?}, {span})?"), Kind::Any)
            }
            ExprKind::DateTime(raw) => {
                self.keep(format!("e.datetime_literal({raw:?}, {span})?"), Kind::Any)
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
                                operand.any(),
                                span_code(value.span)
                            ));
                        }
                    }
                }
                self.keep(
                    format!("e.location_literal(&[LocationPart::Text({uri})], {span})?"),
                    Kind::Any,
                )
            }
            ExprKind::Lambda { .. } => {
                self.nested_function(&Uses::of(Node::Expr(expression)))?;
                let node = self.node(Node::Expr(expression));
                self.keep(format!("e.closure({node})?"), Kind::Any)
            }
            ExprKind::Visit { subject, cases, .. } => self.visit(expression, subject, cases)?,
            ExprKind::Reify(ty) => {
                if has_parameter(ty) {
                    return no("a reified type with type parameters");
                }
                let node = self.node(Node::Expr(expression));
                let code = format!("e.reified_type(Evaluator::type_operand({node}), {span})?");
                self.keep(code, Kind::Any)
            }
            ExprKind::Concrete(..) => {
                let node = self.node(Node::Expr(expression));
                let result = self.fresh("t");
                self.line(format!("let {result} = {{"));
                let uses = Uses::of(Node::Expr(expression));
                self.interpreted(&uses, &format!("e.concrete({node})"), "value")?;
                self.line("value\n};");
                Operand::new(result, Kind::Any)
            }
            ExprKind::InlineParse(ty, input) => {
                if has_parameter(ty) {
                    return no("inline parse with type parameters");
                }
                let node = self.node(Node::Expr(expression));
                let input = self.expr(input)?;
                let ty = format!("Evaluator::type_operand({node})");
                let code = format!("e.inline_parse({ty}, {}, {span})?", input.any());
                self.keep(code, Kind::Any)
            }
            ExprKind::Splice(_) => return no("a splice"),
        })
    }
    /// The code makes a nested function in the current scope.
    fn nested_function(&mut self, uses: &Uses) -> Res<()> {
        if uses.appends {
            return no("an append in a nested function to a loop outside it");
        }
        self.need_frame();
        Ok(())
    }
    /// The value of a name.
    fn read(&mut self, name: Ident, span: Span) -> Res<Operand> {
        let span = span_code(span);
        Ok(match self.find(name).cloned() {
            Some(variable) if variable.shared => {
                let key = self.name(name);
                let value = variable
                    .kind
                    .unwrap_any(&format!("e.global({key}, {span})?"));
                self.keep(value, variable.kind)
            }
            Some(variable) => {
                if variable.unset {
                    self.line(format!(
                        "e.initialized(&{}, {:?}, {span})?;",
                        variable.code,
                        name.as_str()
                    ));
                }
                let operand = Operand {
                    code: variable.code,
                    kind: variable.kind,
                    variable: true,
                };
                // Another part of the expression can change the variable before the use.
                if self.changing.contains(&name) {
                    return Ok(self.keep(operand.owned(), operand.kind));
                }
                operand
            }
            None if self.leaked.contains(&name) && !self.shared.contains(&name) => {
                return no(format!("the name {name} from another part of the scope"));
            }
            None => {
                let key = self.name(name);
                self.keep(format!("e.global({key}, {span})?"), Kind::Any)
            }
        })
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
    fn choice(&mut self, test: &str, yes: &'a Expr, other: &str, no: &'a Expr) -> Res<Operand> {
        let result = self.fresh("t");
        let start = self.out.len();
        self.line(format!("let {result} = {test} {{"));
        let a = self.expr(yes)?;
        let middle = self.out.len();
        self.line(format!("}} {other} {{"));
        let b = self.expr(no)?;
        let kind = if a.kind == b.kind { a.kind } else { Kind::Any };
        let code = |operand: &Operand| {
            if kind == Kind::Any {
                operand.any()
            } else {
                operand.owned()
            }
        };
        self.line(format!("{}\n}};", code(&b)));
        self.out.insert_str(middle, &format!("{}\n", code(&a)));
        debug_assert!(start < middle);
        Ok(Operand::new(result, kind))
    }
    /// The code of a value that is not void.
    fn required(&mut self, expression: &'a Expr) -> Res<String> {
        let value = self.expr(expression)?;
        if value.kind != Kind::Any {
            return Ok(value.any());
        }
        let code = format!(
            "e.required_value({}, {})?",
            value.owned(),
            span_code(expression.span)
        );
        Ok(self.keep(code, Kind::Any).code)
    }
    fn binary(&mut self, op: &str, a: &Operand, b: &Operand, span: Span) -> Operand {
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
        let code = format!(
            "e.binary_typed({op:?}, {}, {}, {})?",
            a.any(),
            b.any(),
            span_code(span)
        );
        if matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "notin") {
            return self.keep(format!("to_bool({code})"), Kind::Bool);
        }
        self.keep(code, Kind::Any)
    }
    fn call(
        &mut self,
        callee: &'a Expr,
        arguments: &'a [CallArgument],
        span: Span,
    ) -> Res<Operand> {
        let place = span_code(callee.span);
        let function = self.fresh("f");
        match &callee.kind {
            ExprKind::Name(name)
                if self.shared.contains(name)
                    || self.find(*name).is_none() && !self.leaked.contains(name) =>
            {
                self.at(callee.span);
                let key = self.name(*name);
                self.line(format!("let {function} = e.callee({key}, {place})?;"));
            }
            _ => {
                let value = self.expr(callee)?;
                self.line(format!(
                    "let {function} = {};\ne.check_callee(&{function}, {place})?;\n\
                     let {function} = Callee::from(&{function});",
                    value.any()
                ));
            }
        }
        let mut positional = Vec::new();
        let mut keywords = Vec::new();
        for argument in arguments {
            match argument {
                CallArgument::Positional(value) => {
                    let operand = self.expr(value)?;
                    positional.push(if operand.kind == Kind::Any {
                        let code = format!(
                            "e.argument({}, {})?",
                            operand.owned(),
                            span_code(value.span)
                        );
                        self.keep(code, Kind::Any).code
                    } else {
                        operand.any()
                    });
                }
                CallArgument::Keyword(name, value) => {
                    let operand = self.expr(value)?;
                    let value = self.keep(operand.any(), Kind::Any).code;
                    keywords.push(format!("w.insert({name:?}.into(), {value});"));
                }
            }
        }
        let keywords = if keywords.is_empty() {
            "crate::VecMap::new()".into()
        } else {
            format!(
                "{{ let mut w = crate::VecMap::new(); {} w }}",
                keywords.join(" ")
            )
        };
        let qualified = match &callee.kind {
            ExprKind::Name(name) if crate::scopes::split_qualified(name).is_some() => {
                format!("Some({:?})", name.as_str())
            }
            _ => "None".into(),
        };
        let code = format!(
            "e.invoke({function}, vec![{}], {keywords}, {qualified}, {}, {})?",
            positional.join(", "),
            span_code(span),
            self.source.trim_end(span).end
        );
        Ok(self.keep(code, Kind::Any))
    }
    fn interpolated(&mut self, parts: &'a [StringPart]) -> Res<Operand> {
        let text = self.fresh("text");
        self.line(format!("let mut {text} = RenderedString::default();"));
        let leaked = self.leaked.clone();
        self.scoped(|e| e.string_parts(parts, &text))?;
        self.leaked = leaked;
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
                        "e.insert_text({}, &mut {text}, {})?;",
                        operand.any(),
                        span_code(value.span)
                    ));
                }
                StringPart::Template(template) => {
                    let leaked = self.leaked.clone();
                    self.scoped(|e| e.template(template, text))?;
                    self.leaked = leaked;
                }
            }
        }
        Ok(())
    }
    fn template(&mut self, template: &'a StringTemplate, text: &str) -> Res<()> {
        let leave = self.fresh("'text");
        self.open(&leave);
        match template {
            StringTemplate::If {
                clauses,
                then_body,
                else_body,
            } => {
                self.clauses(clauses, true, Mode::Shared, &mut |e| {
                    e.template_body(then_body, text)?;
                    e.go(&format!("break {leave};"));
                    Ok(())
                })?;
                if let Some(body) = else_body {
                    self.template_body(body, text)?;
                }
            }
            StringTemplate::For { clauses, body } => {
                self.clauses(clauses, false, Mode::Shared, &mut |e| {
                    e.template_body(body, text)
                })?;
            }
            StringTemplate::While { condition, body } => {
                let round = self.fresh("'round");
                self.line(format!("loop {{\ne.check({})?;", span_code(body.span)));
                self.open(&round);
                self.scoped(|e| {
                    e.condition(condition, true, false, &mut |e| {
                        e.template_body(body, text)?;
                        e.go(&format!("break {round};"));
                        Ok(())
                    })
                })?;
                self.line(format!("break {leave};\n}}\n}}"));
            }
            StringTemplate::DoWhile { condition, body } => {
                self.line(format!("loop {{\ne.check({})?;", span_code(body.span)));
                self.template_body(body, text)?;
                let condition = self.scope(false, true, |e| e.boolean(condition))?;
                self.line(format!("if !{condition} {{ break; }}\n}}"));
            }
        }
        self.line("}");
        Ok(())
    }
    fn template_body(&mut self, body: &'a TemplateBody, text: &str) -> Res<()> {
        for statement in body.before.iter().chain(&body.after) {
            let uses = Uses::of(Node::Stmt(statement));
            if uses.transfers || uses.returns {
                return no("a jump out of a string template");
            }
        }
        self.line("{");
        self.scoped(|e| {
            let loose = e.loose;
            e.block(&body.before)?;
            e.string_parts(&body.parts, text)?;
            e.block(&body.after)?;
            e.loose = loose;
            Ok(())
        })?;
        self.line("}");
        Ok(())
    }
    fn collection(
        &mut self,
        set: bool,
        write: impl FnOnce(&mut Self, &str) -> Res<()>,
    ) -> Res<Operand> {
        let collector = self.fresh("c");
        self.line(format!("let mut {collector} = Collector::new({set});"));
        write(self, &collector)?;
        Ok(self.keep(format!("{collector}.finish()"), Kind::Any))
    }
    fn mapping(&mut self, write: impl FnOnce(&mut Self, &str) -> Res<()>) -> Res<Operand> {
        let collector = self.fresh("c");
        self.line(format!("let mut {collector} = MapCollector::new();"));
        write(self, &collector)?;
        Ok(self.keep(format!("{collector}.finish()"), Kind::Any))
    }
    fn elements(&mut self, items: &'a [Expr], collector: &str, _span: Span) -> Res<()> {
        for item in items {
            let span = span_code(item.span);
            self.line("{");
            if let ExprKind::Splice(inner) = &item.kind {
                let value = self.expr(inner)?;
                self.line(format!("{collector}.splice(e, {}, {span})?;", value.any()));
            } else {
                let value = self.expr(item)?;
                self.line(format!("{collector}.add(e, {}, {span})?;", value.any()));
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
        let first = self.required(key)?;
        let second = self.required(value)?;
        self.line(format!(
            "{collector}.add(e, ({first}, {}), {second}, {}, {unique})?;\n}}",
            span_code(key.span),
            span_code(span)
        ));
        Ok(())
    }
    fn quantifier(&mut self, all: bool, clauses: &'a [Clause]) -> Res<Operand> {
        if all {
            // Only a generator with one following test has a simple meaning. The
            // evaluator also looks at the last failure of each generator.
            let [Clause::Bind { pattern, .. }, tests @ ..] = clauses else {
                return no("this form of all");
            };
            let simple = |clause: &Clause| matches!(clause, Clause::Filter(e) if !searches(e) && !has_alternatives(e));
            if !is_direct(pattern) || !tests.iter().all(simple) || tests.len() != 1 {
                return no("this form of all");
            }
            if matches!(pattern.kind, PatternKind::Typed(..)) {
                return no("all with a typed pattern");
            }
            let (matched, rejected) = (self.fresh("matched"), self.fresh("rejected"));
            let done = self.fresh("'all");
            self.line(format!(
                "let mut {matched} = false;\nlet mut {rejected} = false;"
            ));
            self.open(&done);
            let Clause::Filter(test) = &tests[0] else {
                unreachable!()
            };
            self.clauses(&clauses[..1], false, Mode::Shared, &mut |e| {
                let value = e.isolated(test)?;
                e.line(format!(
                    "if {value} {{ {matched} = true; }} else {{ {rejected} = true;"
                ));
                e.go(&format!("break {done};"));
                e.line("}");
                Ok(())
            })?;
            self.line("}");
            return Ok(self.keep(format!("{matched} && !{rejected}"), Kind::Bool));
        }
        for clause in clauses {
            if let Clause::Bind { pattern, .. } = clause {
                self.pattern_names(pattern, true)?;
            }
        }
        // `any` keeps its variables in the scope of the expression.
        let shared: Vec<_> = clauses
            .iter()
            .flat_map(|clause| match clause {
                Clause::Bind { pattern, .. } => Uses::of(Node::Pattern(pattern)).bound,
                Clause::Filter(e) => Uses::of(Node::Expr(e)).bound,
            })
            .collect();
        if shared.iter().any(|name| self.find(*name).is_some()) {
            return no("a pattern variable that hides a variable in one scope");
        }
        for name in &shared {
            self.leaked.remove(name);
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
        self.leaked.extend(shared);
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
/// The variables that a pattern sets, in the order of the pattern.
fn collect_names(pattern: &Pattern, names: &mut Vec<(Ident, Kind)>) -> Res<()> {
    let mut add = |name: Ident, kind| {
        if name != "_" && !names.iter().any(|(known, _)| *known == name) {
            names.push((name, kind));
        }
    };
    let mut kinds = Ok(());
    match &pattern.kind {
        PatternKind::Wildcard | PatternKind::Literal(_) => {}
        PatternKind::Name(name) => add(*name, Kind::Any),
        PatternKind::Typed(ty, name) => {
            add(*name, Kind::of(ty));
        }
        PatternKind::Becomes(ty, name, inner) => {
            collect_names(inner, names)?;
            let mut add = |name: Ident, kind| {
                if name != "_" && !names.iter().any(|(known, _)| *known == name) {
                    names.push((name, kind));
                }
            };
            add(*name, ty.as_ref().map_or(Kind::Any, Kind::of));
        }
        PatternKind::Tuple(fields) | PatternKind::List(fields) | PatternKind::Set(fields) => {
            kinds = fields
                .iter()
                .try_for_each(|field| collect_names(field, names));
        }
        PatternKind::Constructor(_, fields, keywords) => {
            fields
                .iter()
                .try_for_each(|field| collect_names(field, names))?;
            kinds = keywords
                .iter()
                .try_for_each(|(_, field)| collect_names(field, names));
        }
        // The type of a variable in a splice is the type of the collection.
        PatternKind::Splice(inner) => {
            let mut inside = Vec::new();
            collect_names(inner, &mut inside)?;
            inside
                .into_iter()
                .for_each(|(name, _)| add(name, Kind::Any));
        }
        PatternKind::Descendant(inner) | PatternKind::Guarded(_, inner) => {
            kinds = collect_names(inner, names);
        }
        PatternKind::Anti(inner) => {
            let mut inside = Vec::new();
            collect_names(inner, &mut inside)?;
            if !inside.is_empty() {
                return no("a negative pattern with variables");
            }
        }
        PatternKind::Node(name, fields, keywords) => {
            collect_names(name, names)?;
            fields
                .iter()
                .try_for_each(|field| collect_names(field, names))?;
            kinds = keywords
                .iter()
                .try_for_each(|(_, field)| collect_names(field, names));
        }
        PatternKind::Concrete(_, parts) => {
            for part in parts {
                if let ConcretePart::Hole(_, name, _) = part {
                    add(*name, Kind::Any);
                }
            }
        }
        PatternKind::Regex(raw) if !raw.contains('<') => {}
        PatternKind::Map(_) | PatternKind::Regex(_) => return no("this kind of pattern"),
    }
    kinds
}
