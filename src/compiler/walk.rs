//! Visit the syntax tree of a function, and collect the names that a part of it uses.
use crate::command::*;
use crate::name::Ident;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(crate) enum Node<'a> {
    Expr(&'a Expr),
    Stmt(&'a Stmt),
    Pattern(&'a Pattern),
    Target(&'a Assignable),
}

pub(crate) fn clauses<'a>(clauses: &'a [Clause], visit: &mut dyn FnMut(Node<'a>)) {
    for clause in clauses {
        match clause {
            Clause::Bind {
                pattern, iterable, ..
            } => {
                visit(Node::Expr(iterable));
                visit(Node::Pattern(pattern));
            }
            Clause::Filter(e) => visit(Node::Expr(e)),
        }
    }
}
pub(crate) fn template_body<'a>(body: &'a TemplateBody, visit: &mut dyn FnMut(Node<'a>)) {
    body.before.iter().for_each(|s| visit(Node::Stmt(s)));
    parts(&body.parts, visit);
    body.after.iter().for_each(|s| visit(Node::Stmt(s)));
}
pub(crate) fn parts<'a>(parts: &'a [StringPart], visit: &mut dyn FnMut(Node<'a>)) {
    for part in parts {
        match part {
            StringPart::Text { .. } => {}
            StringPart::Expression(e) => visit(Node::Expr(e)),
            StringPart::Template(StringTemplate::If {
                clauses,
                then_body,
                else_body,
            }) => {
                self::clauses(clauses, visit);
                template_body(then_body, visit);
                if let Some(b) = else_body {
                    template_body(b, visit);
                }
            }
            StringPart::Template(StringTemplate::For { clauses, body: b }) => {
                self::clauses(clauses, visit);
                template_body(b, visit);
            }
            StringPart::Template(
                StringTemplate::While { condition, body: b }
                | StringTemplate::DoWhile { body: b, condition },
            ) => {
                visit(Node::Expr(condition));
                template_body(b, visit);
            }
        }
    }
}
fn function<'a>(
    parameters: &'a [Parameter],
    keywords: &'a [KeywordParameter],
    guard: &'a [Clause],
    visit: &mut dyn FnMut(Node<'a>),
) {
    parameters
        .iter()
        .for_each(|p| visit(Node::Pattern(&p.pattern)));
    keywords.iter().for_each(|k| visit(Node::Expr(&k.default)));
    clauses(guard, visit);
}
pub(crate) fn body<'a>(body: &'a FunctionBody, visit: &mut dyn FnMut(Node<'a>)) {
    match body {
        FunctionBody::Memoized {
            configuration,
            body: b,
        } => {
            if let Some(e) = configuration {
                visit(Node::Expr(e));
            }
            body_(b, visit);
        }
        FunctionBody::Expression(e) => visit(Node::Expr(e)),
        FunctionBody::Block(s) => visit(Node::Stmt(s)),
        FunctionBody::Constructor(_) | FunctionBody::Native { .. } => {}
    }
}
use body as body_;

/// Visit the direct parts of a node in evaluation order.
pub(crate) fn children<'a>(node: Node<'a>, visit: &mut dyn FnMut(Node<'a>)) {
    match node {
        Node::Expr(e) => expr(e, visit),
        Node::Stmt(s) => stmt(s, visit),
        Node::Pattern(p) => pattern(p, visit),
        Node::Target(t) => match &t.kind {
            AssignableKind::Name(_) => {}
            AssignableKind::Index(t, e) | AssignableKind::Default(t, e) => {
                visit(Node::Target(t));
                visit(Node::Expr(e));
            }
            AssignableKind::Field(t, _) => visit(Node::Target(t)),
            AssignableKind::Tuple(ts) | AssignableKind::Constructor(_, ts) => {
                ts.iter().for_each(|t| visit(Node::Target(t)));
            }
            AssignableKind::Slice {
                target,
                start,
                second,
                end,
            } => {
                visit(Node::Target(target));
                [start, second, end]
                    .into_iter()
                    .flatten()
                    .for_each(|e| visit(Node::Expr(e)));
            }
        },
    }
}
fn pattern<'a>(p: &'a Pattern, visit: &mut dyn FnMut(Node<'a>)) {
    match &p.kind {
        PatternKind::Wildcard
        | PatternKind::Name(_)
        | PatternKind::Typed(..)
        | PatternKind::Regex(_)
        | PatternKind::Concrete(..) => {}
        PatternKind::Literal(e) => visit(Node::Expr(e)),
        PatternKind::Tuple(ps) | PatternKind::List(ps) | PatternKind::Set(ps) => {
            ps.iter().for_each(|p| visit(Node::Pattern(p)));
        }
        PatternKind::Map(ps) => ps.iter().for_each(|(k, v)| {
            visit(Node::Pattern(k));
            visit(Node::Pattern(v));
        }),
        PatternKind::Splice(p)
        | PatternKind::Guarded(_, p)
        | PatternKind::Becomes(_, _, p)
        | PatternKind::Descendant(p)
        | PatternKind::Anti(p) => visit(Node::Pattern(p)),
        PatternKind::Constructor(_, ps, ks) => {
            ps.iter().for_each(|p| visit(Node::Pattern(p)));
            ks.iter().for_each(|(_, p)| visit(Node::Pattern(p)));
        }
        PatternKind::Node(n, ps, ks) => {
            visit(Node::Pattern(n));
            ps.iter().for_each(|p| visit(Node::Pattern(p)));
            ks.iter().for_each(|(_, p)| visit(Node::Pattern(p)));
        }
    }
}
fn expr<'a>(e: &'a Expr, visit: &mut dyn FnMut(Node<'a>)) {
    use ExprKind::*;
    match &e.kind {
        DateTime(_) | Integer(_) | Real(_) | Rational(_) | Boolean(_) | String(_) | Name(_)
        | Reify(_) | Concrete(..) => {}
        Interpolated(ps) => parts(ps, visit),
        Location(ps) => ps.iter().for_each(|p| {
            if let LocationPart::Expression(e) = p {
                visit(Node::Expr(e));
            }
        }),
        Comprehension {
            results,
            map_value,
            clauses: cs,
            ..
        } => {
            clauses(cs, visit);
            results.iter().for_each(|e| visit(Node::Expr(e)));
            if let Some(e) = map_value {
                visit(Node::Expr(e));
            }
        }
        Quantifier { clauses: cs, .. } => clauses(cs, visit),
        Reducer {
            initial,
            result,
            clauses: cs,
        } => {
            visit(Node::Expr(initial));
            clauses(cs, visit);
            visit(Node::Expr(result));
        }
        Visit { subject, cases, .. } => {
            visit(Node::Expr(subject));
            for case in cases {
                case.pattern.iter().for_each(|p| visit(Node::Pattern(p)));
                clauses(&case.guard, visit);
                match &case.body {
                    VisitCaseBody::Rewrite(e) => visit(Node::Expr(e)),
                    VisitCaseBody::Action(ss) => ss.iter().for_each(|s| visit(Node::Stmt(s))),
                }
            }
        }
        InlineParse(_, e)
        | Unary(_, e)
        | Defined(e)
        | Field(e, _)
        | Has(e, _)
        | Is(e, _)
        | Project(e, _)
        | Splice(e) => visit(Node::Expr(e)),
        Binary(_, a, b) | Otherwise(a, b) | FieldUpdate(a, _, b) | Range(a, b) => {
            visit(Node::Expr(a));
            visit(Node::Expr(b));
        }
        Conditional(a, b, c) | RangeStep(a, b, c) => {
            [a, b, c].into_iter().for_each(|e| visit(Node::Expr(e)));
        }
        Call(f, args) => {
            visit(Node::Expr(f));
            for arg in args {
                match arg {
                    CallArgument::Positional(e) | CallArgument::Keyword(_, e) => {
                        visit(Node::Expr(e))
                    }
                }
            }
        }
        List(es) | Set(es) | Tuple(es) => es.iter().for_each(|e| visit(Node::Expr(e))),
        Map(es) => es.iter().for_each(|(k, v)| {
            visit(Node::Expr(k));
            visit(Node::Expr(v));
        }),
        Index(e, es) => {
            visit(Node::Expr(e));
            es.iter().for_each(|e| visit(Node::Expr(e)));
        }
        Slice {
            value,
            start,
            second,
            end,
        } => {
            visit(Node::Expr(value));
            [start, second, end]
                .into_iter()
                .flatten()
                .for_each(|e| visit(Node::Expr(e)));
        }
        Statement(s) => visit(Node::Stmt(s)),
        Match(p, e, _) | Enumerate(p, e) => {
            visit(Node::Expr(e));
            visit(Node::Pattern(p));
        }
        Lambda {
            parameters,
            keywords,
            guard,
            body,
            ..
        } => {
            function(parameters, keywords, guard, visit);
            visit(Node::Stmt(body));
        }
    }
}
fn stmt<'a>(s: &'a Stmt, visit: &mut dyn FnMut(Node<'a>)) {
    use StmtKind::*;
    match &s.kind {
        Empty | LocalJavaDeclaration | Break(_) | Continue(_) | Fail(_) => {}
        Expr(e) | Throw(e) => visit(Node::Expr(e)),
        Declare(_, ds) => ds
            .iter()
            .filter_map(|(_, e)| e.as_ref())
            .for_each(|e| visit(Node::Expr(e))),
        Assign(t, _, e) => {
            visit(Node::Expr(e));
            visit(Node::Target(t));
        }
        Block(ss) => ss.iter().for_each(|s| visit(Node::Stmt(s))),
        While(cs, b) => {
            clauses(cs, visit);
            visit(Node::Stmt(b));
        }
        Solve(_, bound, b) => {
            bound.iter().for_each(|e| visit(Node::Expr(e)));
            visit(Node::Stmt(b));
        }
        DoWhile(b, e) => {
            visit(Node::Stmt(b));
            visit(Node::Expr(e));
        }
        If(cs, yes, no) => {
            clauses(cs, visit);
            visit(Node::Stmt(yes));
            no.iter().for_each(|s| visit(Node::Stmt(s)));
        }
        For { clauses: cs, body } => {
            clauses(cs, visit);
            visit(Node::Stmt(body));
        }
        Return(e) => e.iter().for_each(|e| visit(Node::Expr(e))),
        Try {
            body,
            handlers,
            finally,
        } => {
            visit(Node::Stmt(body));
            for h in handlers {
                h.pattern.iter().for_each(|p| visit(Node::Pattern(p)));
                visit(Node::Stmt(&h.body));
            }
            finally.iter().for_each(|s| visit(Node::Stmt(s)));
        }
        Assert(e, m) => {
            visit(Node::Expr(e));
            m.iter().for_each(|e| visit(Node::Expr(e)));
        }
        Labeled(_, s) | Append(_, s) | Insert(_, s) => visit(Node::Stmt(s)),
        Switch(e, cases) => {
            visit(Node::Expr(e));
            for case in cases {
                case.pattern.iter().for_each(|p| visit(Node::Pattern(p)));
                clauses(&case.guard, visit);
                case.body.iter().for_each(|s| visit(Node::Stmt(s)));
            }
        }
        Function {
            parameters,
            keywords,
            guard,
            body,
            ..
        } => {
            function(parameters, keywords, guard, visit);
            body_(body, visit);
        }
    }
}

/// Visit all nodes of a function. A node comes before its parts.
pub(crate) fn function_nodes<'a>(
    guard: &'a [Clause],
    body: &'a FunctionBody,
    visit: &mut dyn FnMut(Node<'a>),
) {
    clauses(guard, &mut |node| nodes(node, visit));
    self::body(body, &mut |node| nodes(node, visit));
}
/// Visit a node and all its parts.
pub(crate) fn nodes<'a>(node: Node<'a>, visit: &mut dyn FnMut(Node<'a>)) {
    visit(node);
    children(node, &mut |child| nodes(child, visit));
}

/// The names in a regular expression. True: the pattern sets the variable. The rules are
/// the rules of `regex::Expansion`.
pub(crate) fn regex_names(raw: &str) -> Vec<(Ident, bool)> {
    let mut names = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find(['\\', '<']) {
        let special = rest[..at].ends_with("(?");
        let text = &rest[at + 1..];
        if rest.as_bytes()[at] == b'\\' {
            rest = text
                .get(text.chars().next().map_or(0, char::len_utf8)..)
                .unwrap_or("");
            continue;
        }
        rest = text;
        let end = text.find(|c: char| !c.is_ascii_alphanumeric());
        let end = end.unwrap_or(text.len());
        let binds = text[end..].starts_with(':');
        if !special && end > 0 && (binds || text[end..].starts_with('>')) {
            names.push((text[..end].into(), binds));
        }
    }
    names
}

#[derive(Clone, Copy, PartialEq)]
enum Encloser {
    For,
    While,
    DoWhile,
    If,
    Switch,
    Visit,
}
const LOOPS: &[Encloser] = &[Encloser::For, Encloser::While, Encloser::DoWhile];
/// The statement or the visit catches a jump in this child.
fn catches(node: Node, child: Node) -> bool {
    match (node, child) {
        (Node::Stmt(s), Node::Stmt(child)) => match &s.kind {
            StmtKind::If(_, yes, _) => std::ptr::eq(&**yes, child),
            _ => true,
        },
        // The actions of a visit.
        (Node::Expr(_), Node::Stmt(_)) => true,
        _ => false,
    }
}
/// The names in a part of a function. A nested function counts as part of its parent.
#[derive(Default)]
pub(crate) struct Uses {
    pub read: BTreeSet<Ident>,
    /// Assignment targets.
    pub assigned: BTreeSet<Ident>,
    /// Declarations and pattern variables.
    pub bound: BTreeSet<Ident>,
    /// The names that the part itself binds or assigns, without its nested functions.
    pub own: BTreeSet<Ident>,
    /// The names in nested functions, and the names of the nested functions.
    pub captured: BTreeSet<Ident>,
    /// The part contains a nested function.
    pub nests: bool,
    /// A nested function gives a value to a loop outside it.
    pub appends: bool,
    pub returns: bool,
    /// A `break`, `continue`, `fail`, `append`, or `insert` leaves the part.
    pub transfers: bool,
    /// The statements around the current node. True: the node is in a part that catches jumps.
    enclosers: Vec<(Encloser, Option<Ident>, bool)>,
    label: Option<Ident>,
    closures: usize,
}
impl Uses {
    pub fn of(node: Node) -> Self {
        let mut uses = Self::default();
        uses.add(node);
        uses
    }
    pub fn add(&mut self, node: Node) {
        let label = self.label.take();
        let mut encloser = None;
        let mut nested = false;
        match node {
            Node::Expr(e) => match &e.kind {
                ExprKind::Name(n) => self.name(*n),
                ExprKind::Concrete(_, parts, _) => self.holes(parts, false),
                ExprKind::Lambda { keywords, .. } => {
                    nested = true;
                    self.bound.extend(keywords.iter().map(|k| k.name));
                }
                ExprKind::Visit { label, .. } => {
                    encloser = Some((Encloser::Visit, label.as_ref().map(|l| l.as_str().into())));
                }
                _ => {}
            },
            Node::Pattern(p) => match &p.kind {
                PatternKind::Name(n) => {
                    self.name(*n);
                    self.bind(*n);
                }
                PatternKind::Typed(_, n) => {
                    self.bind(*n);
                }
                PatternKind::Becomes(ty, n, _) => {
                    if ty.is_none() {
                        self.name(*n);
                    }
                    self.bind(*n);
                }
                PatternKind::Regex(raw) => {
                    for (name, binds) in regex_names(raw) {
                        if binds {
                            self.bind(name);
                        } else {
                            self.name(name);
                        }
                    }
                }
                PatternKind::Concrete(_, parts) => self.holes(parts, true),
                _ => {}
            },
            Node::Target(t) => {
                if let AssignableKind::Name(n) = &t.kind {
                    self.name(*n);
                    self.assigned.insert(*n);
                    if self.closures == 0 {
                        self.own.insert(*n);
                    }
                }
                // An assignment to a part changes the variable.
                let mut inner = t;
                while let AssignableKind::Index(t, _)
                | AssignableKind::Field(t, _)
                | AssignableKind::Default(t, _)
                | AssignableKind::Slice { target: t, .. } = &inner.kind
                {
                    inner = t;
                }
                if let AssignableKind::Name(n) = &inner.kind {
                    self.assigned.insert(*n);
                }
            }
            Node::Stmt(s) => match &s.kind {
                StmtKind::Declare(_, ds) => ds.iter().for_each(|(n, _)| self.bind(*n)),
                StmtKind::Solve(ns, ..) => ns.iter().for_each(|(n, _)| self.name(*n)),
                StmtKind::Function { name, keywords, .. } => {
                    self.bind(*name);
                    self.captured.insert(*name);
                    self.bound.extend(keywords.iter().map(|k| k.name));
                    nested = true;
                }
                StmtKind::Labeled(label, _) => self.label = Some(*label),
                StmtKind::For { .. } => encloser = Some((Encloser::For, label)),
                StmtKind::While(..) => encloser = Some((Encloser::While, label)),
                StmtKind::DoWhile(..) => encloser = Some((Encloser::DoWhile, label)),
                StmtKind::If(..) => encloser = Some((Encloser::If, label)),
                StmtKind::Switch(..) => encloser = Some((Encloser::Switch, None)),
                StmtKind::Return(_) => self.returns |= self.closures == 0,
                StmtKind::Break(target) | StmtKind::Continue(target) => {
                    self.transfers |= !self.enclosed(LOOPS, *target);
                }
                StmtKind::Append(target, _) => {
                    // The condition of a loop also gives values to the loop.
                    let outside = !self.enclosers.iter().any(|(kind, label, _)| {
                        LOOPS.contains(kind) && (target.is_none() || label == target)
                    });
                    self.transfers |= outside;
                    self.appends |= outside && self.closures > 0;
                }
                StmtKind::Insert(..) => {
                    self.transfers |= !self.enclosed(&[Encloser::Visit], None);
                }
                StmtKind::Fail(target) => {
                    use Encloser::*;
                    // A do-while loop does not catch a `fail`. A while loop catches it only
                    // if the labels are equal.
                    self.transfers |= self.closures == 0
                        && !self.enclosers.contains(&(While, *target, true))
                        && !self.enclosed(&[For, If, Switch, Visit], *target)
                        && !self.enclosed(&[Switch], None);
                }
                _ => {}
            },
        }
        let outside = if nested {
            self.nests = true;
            self.closures += 1;
            std::mem::take(&mut self.enclosers)
        } else {
            Vec::new()
        };
        children(node, &mut |child| {
            let entered = catches(node, child);
            let before = self.enclosers.len();
            self.enclosers
                .extend(encloser.map(|(kind, label)| (kind, label, entered)));
            self.add(child);
            self.enclosers.truncate(before);
        });
        if nested {
            self.closures -= 1;
            self.enclosers = outside;
        }
    }
    fn enclosed(&self, kinds: &[Encloser], target: Option<Ident>) -> bool {
        self.enclosers.iter().any(|(kind, label, entered)| {
            *entered && kinds.contains(kind) && (target.is_none() || *label == target)
        })
    }
    fn bind(&mut self, name: Ident) {
        self.bound.insert(name);
        if self.closures == 0 {
            self.own.insert(name);
        }
    }
    fn name(&mut self, name: Ident) {
        self.read.insert(name);
        if self.closures > 0 {
            self.captured.insert(name);
        }
    }
    fn holes(&mut self, parts: &[ConcretePart], bind: bool) {
        for part in parts {
            if let ConcretePart::Hole(_, n, _) = part {
                self.name(*n);
                if bind {
                    self.bind(*n);
                }
            }
        }
    }
}
