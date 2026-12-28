//! Match evaluation through the existing AST evaluator and session scopes.
use super::patterns::{
    dynamic_matches, MatchBindings, Matcher, ResolvedPattern, ResolvedPatternKind as R,
};
use super::*;
use crate::command::{Pattern, PatternKind};
use crate::name::Ident;

type BooleanVisitor<'a, 'e> = dyn FnMut(&mut Evaluator<'e>) -> Result<bool, ExecutionError> + 'a;
// Equivalence must pause each operand independently, including on failure.
type BooleanStep<'a, 'e> =
    Box<dyn FnMut(&mut Evaluator<'e>) -> Result<Option<bool>, ExecutionError> + 'a>;

/// A pattern whose type names, constructors, and literals are resolved.
#[derive(Debug)]
pub(crate) struct Resolved {
    pub pattern: ResolvedPattern,
    pub ty: Type,
    /// The evaluation of a literal changes the current span.
    literal_span: Option<Span>,
    /// The pattern has at most one solution, and compiled code can match it directly.
    pub single: bool,
    /// The hash of the production of a concrete pattern.
    production: Option<u64>,
}
fn production_hash(pattern: &ResolvedPattern) -> Option<u64> {
    match &*pattern.kind {
        R::Becomes(_, inner) => production_hash(inner),
        R::Concrete { production, .. } => Some(crate::entries::hash_of(production)),
        _ => None,
    }
}
const RESOLUTIONS_PER_PATTERN: usize = 16;
/// A resolved pattern and the declarations that it depends on.
#[derive(Default)]
pub(crate) struct PatternResolution {
    /// The names that a local variable can change. None: resolve at each match.
    names: std::sync::OnceLock<Option<Box<[Ident]>>>,
    constructor: std::sync::OnceLock<Option<crate::name::Name>>,
    /// One entry for each module that extends the module of the pattern.
    known: std::sync::Mutex<Vec<(Context, Arc<Resolved>)>>,
}
impl Pattern {
    /// The constructor that a data value must have to match this pattern.
    pub(super) fn constructor(&self) -> Option<crate::name::Name> {
        *self
            .resolution
            .constructor
            .get_or_init(|| match &self.kind {
                PatternKind::Becomes(_, _, inner) => inner.constructor(),
                PatternKind::Constructor(name, ..) => Some(
                    crate::scopes::split_qualified(name)
                        .map_or(name.as_str(), |(_, member)| member)
                        .into(),
                ),
                _ => None,
            })
    }
}
impl Clone for PatternResolution {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl std::fmt::Debug for PatternResolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("_")
    }
}
struct Context {
    tables: super::concrete::TypeTables,
    declarations: u64,
    root: usize,
}
impl Context {
    fn of(session: &Session, root: usize) -> Self {
        Self {
            tables: super::concrete::TypeTables::of(session),
            declarations: session.scopes.declarations(),
            root,
        }
    }
    fn is_current(&self, session: &Session) -> bool {
        self.declarations == session.scopes.declarations() && self.tables.are_current(session)
    }
}
/// Collect the names of a pattern. False: the pattern reads a variable at each match.
fn fixed_names(pattern: &Pattern, names: &mut Vec<Ident>) -> bool {
    use crate::command::ConcretePart;
    let mut add = |name: &Ident| {
        if name != "_" && !names.contains(name) {
            names.push(*name);
        }
    };
    match &pattern.kind {
        PatternKind::Wildcard | PatternKind::Typed(..) | PatternKind::Map(_) => true,
        PatternKind::Name(name) => {
            add(name);
            true
        }
        PatternKind::Literal(expression) => !matches!(expression.kind, ExprKind::Interpolated(_)),
        // A regular expression can contain variables.
        PatternKind::Regex(raw) => !raw.contains('<'),
        PatternKind::Concrete(_, parts) => {
            for part in parts {
                if let ConcretePart::Hole(_, name, _) = part {
                    add(name);
                }
            }
            true
        }
        PatternKind::Guarded(_, inner)
        | PatternKind::Splice(inner)
        | PatternKind::Descendant(inner)
        | PatternKind::Anti(inner) => fixed_names(inner, names),
        PatternKind::Becomes(_, name, inner) => {
            add(name);
            fixed_names(inner, names)
        }
        PatternKind::Tuple(children) | PatternKind::List(children) | PatternKind::Set(children) => {
            children.iter().all(|child| fixed_names(child, names))
        }
        PatternKind::Constructor(name, children, keywords) => {
            add(&name.into());
            children
                .iter()
                .chain(keywords.iter().map(|(_, child)| child))
                .all(|child| fixed_names(child, names))
        }
        PatternKind::Node(name, children, keywords) => std::iter::once(&**name)
            .chain(children)
            .chain(keywords.iter().map(|(_, child)| child))
            .all(|child| fixed_names(child, names)),
    }
}
/// A variable, or a tuple of variables and wildcards. It matches a value at most
/// once, so it needs no matcher.
struct DirectPattern<'a> {
    /// The number of fields, if the pattern is a tuple.
    arity: Option<usize>,
    parts: Vec<(Option<Ident>, &'a Option<Type>, Span)>,
}
impl<'a> DirectPattern<'a> {
    fn of(pattern: &'a ResolvedPattern) -> Option<Self> {
        let part = |pattern: &'a ResolvedPattern| match &*pattern.kind {
            R::Bind { name, ty } if !ty.as_ref().is_some_and(crate::generics::has_parameters) => {
                Some((*name, ty, pattern.span))
            }
            _ => None,
        };
        if let R::Tuple(fields) = &*pattern.kind {
            let parts: Vec<_> = fields.iter().map(part).collect::<Option<_>>()?;
            // The second use of a name compares the values.
            let repeated = parts.iter().enumerate().any(|(at, (name, ..))| {
                name.is_some() && parts[..at].iter().any(|(other, ..)| other == name)
            });
            return (!repeated).then_some(Self {
                arity: Some(fields.len()),
                parts,
            });
        }
        Some(Self {
            arity: None,
            parts: vec![part(pattern)?],
        })
    }
    /// Collect the variables. False: the value does not match.
    fn bind(
        &self,
        value: &Value,
        element: &Type,
        interrupt: &dyn Fn() -> bool,
        bindings: &mut Vec<(Ident, Binding)>,
    ) -> Result<bool, super::patterns::MatchError> {
        let fields = match (self.arity, value) {
            (None, value) => std::slice::from_ref(value),
            (Some(arity), Value::Tuple(fields)) if fields.len() == arity => &fields[..],
            _ => return Ok(false),
        };
        for ((name, ty, span), value) in self.parts.iter().zip(fields) {
            if let Some(ty) = ty {
                if !dynamic_matches(value, ty, interrupt, *span)? {
                    return Ok(false);
                }
            }
            if let Some(name) = name {
                let ty = match (ty, self.arity) {
                    (Some(ty), _) => ty.clone(),
                    (None, None) => element.clone(),
                    // TuplePattern uses the dynamic type of each field.
                    (None, Some(_)) => value.ty(),
                };
                let binding = Binding {
                    value: value.clone(),
                    ty,
                    inferred: true,
                    callable_declaration: false,
                };
                bindings.push((*name, binding));
            }
        }
        Ok(true)
    }
}

impl<'e> Evaluator<'e> {
    pub(super) fn resolved_pattern(
        &mut self,
        pattern: &Pattern,
    ) -> Result<Arc<Resolved>, ExecutionError> {
        let names = pattern.resolution.names.get_or_init(|| {
            let mut names = Vec::new();
            fixed_names(pattern, &mut names).then(|| names.into())
        });
        let root = names.as_ref().and_then(|names| self.scope_root(names));
        if let Some(root) = root {
            let known = pattern
                .resolution
                .known
                .lock()
                .unwrap()
                .iter()
                .find(|(context, _)| context.root == root)
                .filter(|(context, _)| context.is_current(self.session))
                .map(|(_, resolved)| resolved.clone());
            if let Some(resolved) = known {
                self.check(pattern.span)?;
                if let Some(span) = resolved.literal_span {
                    self.current_span = span;
                }
                return Ok(resolved);
            }
        }
        self.literal_span = None;
        let (resolved, ty) = self.resolve_pattern_inner(pattern, &mut BTreeSet::new(), None)?;
        let resolved = Arc::new(Resolved {
            single: super::compiled::is_single(&resolved, &mut Vec::new()),
            production: production_hash(&resolved),
            pattern: resolved,
            ty,
            literal_span: self.literal_span,
        });
        if let (Some(root), Some(names)) = (root, names) {
            if names
                .iter()
                .all(|name| self.lookup_variable(*name).is_none())
            {
                let mut known = pattern.resolution.known.lock().unwrap();
                known.retain(|(context, _)| context.root != root);
                if known.len() == RESOLUTIONS_PER_PATTERN {
                    known.remove(0);
                }
                known.push((Context::of(self.session, root), resolved.clone()));
            }
        }
        Ok(resolved)
    }
    /// The hash of the production of a concrete pattern, if a call in this module already
    /// resolved the pattern with the current declarations.
    /// `caller` is the module of the current scope. None: the REPL scope.
    pub(super) fn known_production(
        &self,
        pattern: &Pattern,
        module: usize,
        caller: Option<usize>,
    ) -> Option<u64> {
        if self.session.scopes.get(module).root != Some(module) || module == 0 {
            return None;
        }
        let known = pattern.resolution.known.lock().unwrap();
        let (context, resolved) = known.iter().find(|(context, _)| context.root == module)?;
        let current = context.declarations == self.session.scopes.declarations()
            && if caller == Some(module) {
                context.tables.are_current(self.session)
            } else {
                let scope = self.session.scopes.get(module);
                scope
                    .environment
                    .as_ref()
                    .is_some_and(|environment| context.tables.belong_to(environment))
            };
        resolved.production.filter(|_| current)
    }
    /// The module or REPL scope that encloses the current scope. No local scope
    /// can declare one of the names or have imports.
    fn scope_root(&self, names: &[Ident]) -> Option<usize> {
        let mut id = self.scope;
        loop {
            let scope = self.session.scopes.get(id);
            if scope.root == Some(id) {
                return Some(id);
            }
            if scope.has_imports()
                || !scope.bindings.is_empty()
                    && names.iter().any(|name| scope.bindings.get(*name).is_some())
            {
                return None;
            }
            id = scope.parent?;
        }
    }
    pub(super) fn constructor_pattern_types(&self, name: &str, arity: usize) -> Vec<Type> {
        let qualified = crate::scopes::split_qualified(name)
            .filter(|(qualifier, _)| self.session.datatypes.contains_key(*qualifier));
        let (datatype, member) = if let Some((datatype, member)) = qualified {
            (Some(datatype), member)
        } else {
            let datatype = self
                .lookup(name.into())
                .and_then(|binding| match &binding.value {
                    Value::Constructor(constructor) => Some(constructor.datatype.as_str()),
                    _ => None,
                });
            (datatype, name)
        };
        let declaring = self
            .session
            .constructor_index
            .declaring(&self.session.datatypes);
        declaring
            .get(member)
            .into_iter()
            .flatten()
            .filter_map(|name| self.session.datatypes.get_key_value(name))
            .filter(|(name, schema)| {
                datatype.is_none_or(|expected| expected == name.as_str())
                    && schema
                        .variants(member)
                        .any(|fields| fields.positional.len() == arity)
            })
            .map(|(name, schema)| {
                if schema.parameters.is_empty() {
                    Type::Named(name.clone().into())
                } else {
                    Type::Applied(name.clone().into(), schema.parameters.clone().into())
                }
            })
            .collect()
    }
    // CallOrTree.computeConstructorType leaves the pattern at node when none
    // of the constructor signatures accepts its statically untyped children.
    fn untyped_overloaded_node_pattern(&self, name: &str, children: &[Pattern]) -> bool {
        if crate::scopes::split_qualified(name).is_some()
            || children.is_empty()
            || !children.iter().all(|child| match &child.kind {
                PatternKind::Wildcard => true,
                PatternKind::Name(name) => self.lookup_variable(*name).is_none(),
                _ => false,
            })
        {
            return false;
        }
        let mut datatypes = 0;
        let declaring = self
            .session
            .constructor_index
            .declaring(&self.session.datatypes);
        for (datatype, schema) in declaring
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|name| self.session.datatypes.get_key_value(name))
        {
            if self
                .session
                .visible_types
                .as_ref()
                .is_some_and(|names| !names.contains(datatype.as_str()))
            {
                continue;
            }
            let mut found = false;
            for fields in schema.variants(name) {
                if fields.positional.len() == children.len() {
                    if fields
                        .positional
                        .iter()
                        .all(|(ty, _)| Type::Value.is_subtype_of(ty))
                    {
                        return false;
                    }
                    found = true;
                }
            }
            datatypes += usize::from(found);
        }
        datatypes > 1
    }
    fn resolve_node_pattern(
        &mut self,
        name: &Pattern,
        children: &[Pattern],
        keywords: &[(String, Pattern)],
        introduced: &mut BTreeSet<Ident>,
        raw_tree: bool,
    ) -> Result<(R, Type), ExecutionError> {
        let name = self.resolve_pattern_inner(name, introduced, None)?.0;
        let mut resolved_children = Vec::new();
        for child in children {
            let child = if let PatternKind::Splice(inner) = &child.kind {
                if matches!(inner.kind, PatternKind::Typed(..)) {
                    return Err(self.error(
                        child.span,
                        "UnsupportedOperation",
                        "A typed splice in a node pattern is not supported by the pinned matcher.",
                    ));
                }
                inner.as_ref()
            } else {
                child
            };
            resolved_children.push(self.resolve_pattern_inner(child, introduced, None)?.0);
        }
        let mut resolved_keywords = Vec::new();
        let mut seen = BTreeSet::new();
        for (name, child) in keywords {
            if !seen.insert(name) {
                return Err(self.error(
                    child.span,
                    "RedeclaredField",
                    "A keyword pattern is specified twice.",
                ));
            }
            resolved_keywords.push((
                name.clone(),
                self.resolve_pattern_inner(child, introduced, None)?.0,
            ));
        }
        Ok((
            R::Node {
                name: Box::new(name),
                children: resolved_children,
                keywords: resolved_keywords,
                raw_tree,
            },
            Type::Node,
        ))
    }
    fn resolve_pattern_inner(
        &mut self,
        pattern: &Pattern,
        introduced: &mut BTreeSet<Ident>,
        container: Option<bool>,
    ) -> Result<(ResolvedPattern, Type), ExecutionError> {
        self.check(pattern.span)?;
        if let PatternKind::Name(name) = &pattern.kind {
            self.check_import_collision(*name, pattern.span, false)?;
        }
        let (kind, ty) = match &pattern.kind {
            // Expression.Map.buildMatcher in the pinned interpreter.
            PatternKind::Map(_) => {
                return Err(self.error(
                    pattern.span,
                    "ImplementationError",
                    "Map in pattern not yet implemented",
                ))
            }
            PatternKind::Guarded(ty, inner) => {
                let ty = self.resolve_type(ty, pattern.span)?;
                let (inner, inner_type) =
                    self.resolve_pattern_inner(inner, introduced, container)?;
                let use_yield =
                    matches!(ty, Type::Syntax(_)) && inner_type.is_subtype_of(&Type::Str);
                (R::Guarded(ty.clone(), use_yield, Box::new(inner)), ty)
            }
            PatternKind::Descendant(child) => {
                let (child, ty) = self.resolve_pattern_inner(child, introduced, None)?;
                (
                    R::Descendant(Box::new(child), matches!(ty.unlabel(), Type::Syntax(_))),
                    Type::Value,
                )
            }
            PatternKind::Anti(child) => {
                let (child, ty) =
                    self.resolve_pattern_inner(child, &mut introduced.clone(), container)?;
                (R::Anti(Box::new(child)), ty)
            }
            PatternKind::Concrete(ty, parts) => {
                let (resolved, ty) = self.concrete_pattern(ty, parts, pattern.span)?;
                for part in parts {
                    if let crate::command::ConcretePart::Hole(_, name, _) = part {
                        if name != "_" {
                            introduced.insert(*name);
                        }
                    }
                }
                return Ok((resolved, ty));
            }
            PatternKind::Regex(raw) => {
                let program = super::regex::Program::compile(
                    raw,
                    &|name| {
                        self.lookup_variable(name.into()).map(|b| TypedValue {
                            value: b.value.clone(),
                            ty: b.ty.clone(),
                        })
                    },
                    self.interrupt,
                    Span {
                        start: pattern.span.start,
                        end: pattern.span.start + raw.chars().count(),
                    },
                    &self.session.regexes,
                )
                .map_err(|e| {
                    let span = if matches!(
                        e.kind,
                        "SyntaxError" | "UndeclaredVariable" | "UninitializedVariable"
                    ) {
                        self.current_span
                    } else {
                        e.span
                    };
                    self.error(span, e.kind, e.message)
                })?;
                introduced.extend(program.names.iter().map(Ident::from));
                (R::Regex(program), Type::Str)
            }
            PatternKind::Wildcard => (
                R::Bind {
                    name: None,
                    ty: None,
                },
                Type::Value,
            ),
            PatternKind::Name(name) => {
                if introduced.contains(name) {
                    (
                        R::Bind {
                            name: Some(*name),
                            ty: None,
                        },
                        Type::Value,
                    )
                } else if let Some(binding) = self.lookup_variable(*name).cloned() {
                    if matches!(binding.value, Value::Uninitialized) {
                        introduced.insert(*name);
                        (
                            R::Bind {
                                name: Some(*name),
                                ty: None,
                            },
                            binding.ty,
                        )
                    } else {
                        let ty = binding.ty.clone();
                        (
                            R::LivePin {
                                name: *name,
                                initial: TypedValue {
                                    value: binding.value,
                                    ty: binding.ty,
                                },
                            },
                            ty,
                        )
                    }
                } else {
                    introduced.insert(*name);
                    (
                        R::Bind {
                            name: Some(*name),
                            ty: None,
                        },
                        Type::Value,
                    )
                }
            }
            PatternKind::Typed(ty, name) => {
                let mut ty = self.resolve_type(ty, pattern.span)?;
                if let Some(set) = container {
                    ty = if set {
                        Type::Set(Shared::from(ty))
                    } else {
                        Type::List(Shared::from(ty))
                    };
                }
                let name = if name == "_" {
                    None
                } else {
                    introduced.insert(*name);
                    Some(*name)
                };
                (
                    R::Bind {
                        name,
                        ty: Some(ty.clone()),
                    },
                    ty,
                )
            }
            PatternKind::Literal(expression) => {
                if matches!(expression.kind, ExprKind::Location(_)) {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedPattern",
                        "Location literal patterns are not supported by the reference interpreter.",
                    ));
                }
                let supported = matches!(
                    expression.kind,
                    ExprKind::Integer(_)
                        | ExprKind::Rational(_)
                        | ExprKind::Real(_)
                        | ExprKind::Boolean(_)
                        | ExprKind::String(_)
                        | ExprKind::Interpolated(_)
                ) || matches!(
                    &expression.kind,
                    ExprKind::Unary(op, operand)
                        if op == "-" && matches!(
                            operand.kind,
                            ExprKind::Integer(_) | ExprKind::Rational(_) | ExprKind::Real(_)
                        )
                );
                if !supported {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedOperation",
                        "This pattern requires a supported literal.",
                    ));
                }
                let value = self.expr(expression)?;
                self.literal_span = Some(self.current_span);
                if let ExprKind::Interpolated(parts) = &expression.kind {
                    if let Some(StringPart::Text { span, .. }) = parts.last() {
                        self.current_span = *span;
                    }
                }
                let ty = value.ty.clone();
                (R::Literal(value.value), ty)
            }
            PatternKind::Tuple(children) => {
                let mut result = Vec::new();
                let mut types = Vec::new();
                for child in children {
                    let (p, t) = self.resolve_pattern_inner(child, introduced, None)?;
                    result.push(p);
                    types.push(t);
                }
                (R::Tuple(result), Type::Tuple(types.into()))
            }
            PatternKind::List(children) | PatternKind::Set(children) => {
                let set = matches!(pattern.kind, PatternKind::Set(_));
                if set {
                    let mut names = BTreeSet::new();
                    for child in children {
                        let child = if let PatternKind::Splice(inner) = &child.kind {
                            inner.as_ref()
                        } else {
                            child
                        };
                        if let PatternKind::Typed(_, name) = &child.kind {
                            if name != "_" && !names.insert(name) {
                                return Err(self.error(
                                    self.trim_span(pattern.span),
                                    "RedeclaredVariable",
                                    format!(
                                        "Pattern variable {name:?} is declared twice in this set."
                                    ),
                                ));
                            }
                        }
                    }
                }
                let mut result = Vec::new();
                let mut element = Type::Void;
                for child in children {
                    let (mut p, t) = self.resolve_pattern_inner(
                        child,
                        introduced,
                        if matches!(child.kind, PatternKind::Splice(_)) {
                            Some(set)
                        } else {
                            None
                        },
                    )?;
                    if set {
                        if let R::LivePin { initial, .. } = &*p.kind {
                            p.kind = R::Pin(initial.clone()).into();
                        }
                    }
                    let t = if matches!(child.kind, PatternKind::Splice(_)) {
                        match t.unlabel() {
                            Type::List(t) | Type::Set(t) => (**t).clone(),
                            Type::Map(key, _) => (**key).clone(),
                            _ => Type::Value,
                        }
                    } else {
                        t
                    };
                    element = element.lub(&t);
                    result.push(p);
                }
                if set {
                    (R::Set(result), Type::Set(Shared::from(element)))
                } else {
                    (R::List(result.into()), Type::List(Shared::from(element)))
                }
            }
            PatternKind::Splice(child) => {
                let Some(set) = container else {
                    return Err(self.error(
                        pattern.span,
                        "UnsupportedOperation",
                        "A splice pattern requires a list or set pattern.",
                    ));
                };
                let (p, t) = self.resolve_pattern_inner(child, introduced, Some(set))?;
                (R::Splice(Box::new(p)), t)
            }
            PatternKind::Becomes(ty, name, child) => {
                // Expression.buildMatcher constructs the inner matcher first.
                let (child, expected) = self.resolve_pattern_inner(child, introduced, container)?;
                let capture = Pattern {
                    kind: match ty {
                        Some(ty) => PatternKind::Typed(ty.clone(), *name),
                        None if name == "_" => PatternKind::Wildcard,
                        None => PatternKind::Name(*name),
                    },
                    span: pattern.span,
                    resolution: Default::default(),
                };
                let (capture, _) = self.resolve_pattern_inner(&capture, introduced, container)?;
                (R::Becomes(Box::new(capture), Box::new(child)), expected)
            }
            PatternKind::Node(name, children, keywords) => {
                self.resolve_node_pattern(name, children, keywords, introduced, false)?
            }
            PatternKind::Constructor(name, children, keywords) => {
                let types = if self.untyped_overloaded_node_pattern(name, children) {
                    Vec::new()
                } else {
                    self.check_import_collision(name.into(), pattern.span, keywords.is_empty())?;
                    self.constructor_pattern_types(name, children.len())
                };
                if types.is_empty() {
                    let raw_tree = matches!(
                        name.as_str(),
                        "appl"
                            | "amb"
                            | "char"
                            | "cycle"
                            | "Tree::appl"
                            | "Tree::amb"
                            | "Tree::char"
                            | "Tree::cycle"
                    );
                    let name = Pattern {
                        kind: PatternKind::Literal(Box::new(Expr {
                            kind: ExprKind::String(name.rsplit("::").next().unwrap().into()),
                            span: pattern.span,
                        })),
                        span: pattern.span,
                        resolution: Default::default(),
                    };
                    let (kind, ty) =
                        self.resolve_node_pattern(&name, children, keywords, introduced, raw_tree)?;
                    return Ok((
                        ResolvedPattern {
                            kind: kind.into(),
                            span: pattern.span,
                        },
                        ty,
                    ));
                };
                let mut result = Vec::new();
                for child in children {
                    result.push(self.resolve_pattern_inner(child, introduced, None)?.0);
                }
                let mut resolved_keywords = Vec::new();
                let mut seen = BTreeSet::new();
                for (name, child) in keywords {
                    if !seen.insert(name) {
                        return Err(self.error(
                            child.span,
                            "RedeclaredField",
                            "A keyword pattern is specified twice.",
                        ));
                    }
                    let (child, _) = self.resolve_pattern_inner(child, introduced, None)?;
                    resolved_keywords.push((name.clone(), child));
                }
                let ty = types
                    .iter()
                    .fold(Type::Void, |ty, candidate| ty.lub(candidate));
                let datatypes = types
                    .into_iter()
                    .map(|ty| match ty {
                        Type::Named(name) | Type::Applied(name, _) => name.into(),
                        _ => unreachable!("The pattern types are datatypes."),
                    })
                    .collect();
                (
                    R::Constructor {
                        datatypes,
                        name: name.rsplit("::").next().unwrap().into(),
                        fields: result,
                        keywords: resolved_keywords,
                    },
                    ty,
                )
            }
        };
        Ok((
            ResolvedPattern {
                kind: kind.into(),
                span: pattern.span,
            },
            ty,
        ))
    }
    fn prepare_match(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
        span: Span,
    ) -> Result<Matcher, ExecutionError> {
        let (resolved, subject) = self.prepare_subject(pattern, subject, span)?;
        Ok(Matcher::new(resolved.pattern.clone(), subject))
    }
    /// Resolve the pattern, and check that it can match the type of the subject.
    pub(super) fn prepare_subject(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
        span: Span,
    ) -> Result<(Arc<Resolved>, TypedValue), ExecutionError> {
        let saved = self.current_span;
        let resolved = self.resolved_pattern(pattern)?;
        let error_span = if has_interpolated_string(pattern) {
            self.current_span
        } else {
            span
        };
        self.current_span = saved;
        if (matches!(pattern.kind, PatternKind::Regex(_))
            && !matches!(subject.ty.unlabel(), Type::Str))
            || !pattern_may_match(&resolved.ty, &subject.ty)
        {
            return Err(self.error(
                error_span,
                "UnexpectedType",
                format!(
                    "Pattern type {} cannot match {}.",
                    resolved.ty.name(),
                    subject.ty.name()
                ),
            ));
        }
        Ok((resolved, subject))
    }
    pub(super) fn install_matches(&mut self, bindings: &MatchBindings) {
        for (name, value) in bindings {
            self.insert(
                name,
                Binding {
                    ty: value.ty.clone(),
                    value: value.value.clone(),
                    inferred: true,
                    callable_declaration: false,
                },
            );
        }
    }
    pub(super) fn matcher_next(
        &mut self,
        matcher: &mut Matcher,
    ) -> Result<Option<MatchBindings>, ExecutionError> {
        matcher.use_dynamic_types(&self.dynamic_type_bindings);
        let interrupt = self.interrupt;
        let span = self.current_span;
        let evaluator = std::cell::RefCell::new(&mut *self);
        let mut field_error = None;
        let result = matcher.next(
            interrupt,
            &|name| {
                evaluator
                    .borrow()
                    .lookup_variable(name.into())
                    .map(|b| TypedValue {
                        value: b.value.clone(),
                        ty: b.ty.clone(),
                    })
            },
            &mut |value, name| {
                let mut e = evaluator.borrow_mut();
                let result = if let Value::Data {
                    declaration: Some(c),
                    ..
                } = &value.value
                {
                    if !c.keywords.iter().any(|k| k.name == name) && !c.keywords.is_empty() {
                        let span = c.keywords.last().unwrap().default.span;
                        e.keyword_default(value, name, span)
                    } else {
                        e.field_result(value, name, span)
                    }
                } else {
                    e.field_result(value, name, span)
                };
                result.map_err(|error| {
                    field_error = Some(error);
                    super::patterns::MatchError {
                        span,
                        kind: "UnsupportedOperation",
                        message: "The keyword field could not be evaluated.".into(),
                    }
                })
            },
        );
        if let Some(error) = field_error {
            return Err(error);
        }
        result.map_err(|e| self.error(e.span, e.kind, e.message))
    }
    fn walk_match(
        &mut self,
        pattern: &Pattern,
        subject: &Expr,
        negative: bool,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        let value = self.expr(subject)?;
        let error_span = self.current_span;
        let mut matcher = self.prepare_match(pattern, value, error_span)?;
        let scope = self.scope;
        let mut outcome = WalkResult::default();
        if negative {
            let matched = self.matcher_next(&mut matcher)?;
            self.install_matches(matched.as_ref().unwrap_or_else(|| matcher.last_bindings()));
            if matched.is_none() {
                outcome.matched = true;
                outcome.stopped = visit(self)?;
            } else {
                outcome.rejected = true;
            }
            return Ok(outcome);
        }
        loop {
            self.scope = scope;
            let previous_steps = matcher.steps();
            let Some(bindings) = self.matcher_next(&mut matcher)? else {
                self.install_matches(matcher.last_bindings());
                // ListPattern.next retains a final failed continuation after success.
                // Universal conditions observe that continuation in the reference.
                outcome.rejected = !outcome.matched
                    || pattern_has_list(pattern)
                    || matcher.steps() != previous_steps;
                return Ok(outcome);
            };
            self.install_matches(&bindings);
            outcome.matched = true;
            if visit(self)? {
                outcome.stopped = true;
                return Ok(outcome);
            }
        }
    }
    fn prepare_enumerator(
        &mut self,
        pattern: &Pattern,
        iterable: &Expr,
        span: Span,
    ) -> Result<
        (
            crate::shared::Shared<crate::entries::Elements>,
            Type,
            ResolvedPattern,
        ),
        ExecutionError,
    > {
        self.check(span)?;
        let subject = self.expr(iterable)?;
        self.enumeration(pattern, subject, iterable.span, span)
    }
    pub(super) fn enumeration(
        &mut self,
        pattern: &Pattern,
        subject: TypedValue,
        iterable: Span,
        span: Span,
    ) -> Result<
        (
            crate::shared::Shared<crate::entries::Elements>,
            Type,
            ResolvedPattern,
        ),
        ExecutionError,
    > {
        let error_span = self.current_span;
        let syntax_elements = if matches!(subject.ty.unlabel(), Type::Syntax(_)) {
            Some(
                super::concrete::list_elements(&subject.value).ok_or_else(|| {
                    self.error(
                        iterable,
                        "NotEnumerable",
                        "This syntax tree cannot be enumerated.",
                    )
                })?,
            )
        } else {
            None
        };
        let element = match subject.ty.unlabel() {
            Type::Syntax(_) => {
                let mut element = Type::Void;
                for value in syntax_elements.as_ref().unwrap() {
                    element = element.lub(&value.ty());
                }
                element
            }
            Type::List(t) | Type::Set(t) => (**t).clone(),
            Type::Map(key, _) => (**key).clone(),
            // IteratorFactory.elementType: value for nodes, constructors, and tuples.
            // EnumeratorResult iterates shallowly: NodeChildIterator visits the positional
            // children and TupleElementIterator visits the tuple fields. A descendant pattern
            // then searches inside each child.
            Type::Tuple(_) | Type::Node | Type::Named(_) | Type::Applied(_, _) => Type::Value,
            Type::Value => {
                return Err(self.error(
                    iterable,
                    "NotEnumerable",
                    "The declared value type cannot be enumerated.",
                ));
            }
            _ => {
                return Err(self.error(
                    iterable,
                    "NotEnumerable",
                    "This generator requires a list, set, or map.",
                ));
            }
        };
        let resolved = self.resolved_pattern(pattern)?;
        self.current_span = error_span;
        if !matches!(element.unlabel(), Type::Void) && !pattern_may_match(&resolved.ty, &element) {
            return Err(self.error(
                error_span,
                "UnexpectedType",
                "The pattern cannot match the collection element type.",
            ));
        }
        let values = if let Some(elements) = syntax_elements {
            elements.into()
        } else {
            match subject.value {
                Value::List(xs) => xs,
                Value::Set(xs) => self.integer_collection_order(xs, span)?,
                Value::Map(entries) => {
                    let keys = entries.iter().map(|(key, _)| key.clone()).collect();
                    self.integer_collection_order(keys, span)?
                }
                Value::Tuple(xs) => {
                    // IteratorFactory.make: the lub of the field types must be comparable
                    // with the pattern type.
                    if let Type::Tuple(fields) = subject.ty.unlabel() {
                        let lub = fields.iter().fold(Type::Void, |lub, field| lub.lub(field));
                        if !pattern_may_match(&resolved.ty, &lub) {
                            return Err(self.error(
                                error_span,
                                "UnexpectedType",
                                "The pattern cannot match the tuple field types.",
                            ));
                        }
                    }
                    xs
                }
                Value::Node { children, .. } => children,
                Value::Data { fields, .. } => fields,
                _ => {
                    return Err(self.error(
                        iterable,
                        "NotEnumerable",
                        "This generator requires a list, set, or map.",
                    ));
                }
            }
        };
        Ok((values, element, resolved.pattern.clone()))
    }

    fn walk_enumerator(
        &mut self,
        pattern: &Pattern,
        iterable: &Expr,
        span: Span,
        mode: ClauseMode,
        fresh: bool,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        let (values, element, resolved) = self.prepare_enumerator(pattern, iterable, span)?;
        let parent = self.scope;
        let mark = self.session.scopes.captures.get();
        let shared = if mode == ClauseMode::Any {
            parent
        } else {
            self.session.scopes.allocate(parent)
        };
        let result = (|| {
            let mut outcome = WalkResult::default();
            let mut last_accepted = false;
            let mut trailing_failure = false;
            let direct = DirectPattern::of(&resolved);
            let mut bindings = Vec::new();
            let subject_type = if resolved.kind.reads_type() {
                element.clone()
            } else {
                Type::Value
            };
            // The loop can stop early. Copy only the values that it reads.
            for value in values.iter() {
                self.check(span)?;
                if let Some(direct) = &direct {
                    self.scope = shared;
                    bindings.clear();
                    last_accepted = direct
                        .bind(value, &element, self.interrupt, &mut bindings)
                        .map_err(|e| self.error(e.span, e.kind, e.message))?;
                    trailing_failure = !last_accepted;
                    if last_accepted {
                        if fresh {
                            self.scope = self.session.scopes.allocate(parent);
                            let scope = self.session.scopes.get_mut(self.scope);
                            scope.bindings.reserve(bindings.len());
                        }
                        for (name, binding) in bindings.drain(..) {
                            self.insert(name, binding);
                        }
                        outcome.matched = true;
                        if visit(self)? {
                            outcome.stopped = true;
                            return Ok(outcome);
                        }
                        self.scope = shared;
                    }
                    // A failed match keeps the variables before the failure. A match does
                    // not set them again: QualifiedNamePattern.next clears `hasNext`.
                    for (name, binding) in bindings.drain(..) {
                        self.insert(name, binding);
                    }
                    continue;
                }
                let value = value.clone();
                let mut matcher = Matcher::new(
                    resolved.clone(),
                    TypedValue {
                        value,
                        ty: subject_type.clone(),
                    },
                );
                last_accepted = false;
                loop {
                    self.scope = shared;
                    let previous_steps = matcher.steps();
                    let Some(bindings) = self.matcher_next(&mut matcher)? else {
                        // EnumeratorResult skips failures until its final continuation.
                        trailing_failure =
                            pattern_has_list(pattern) || matcher.steps() != previous_steps;
                        self.install_matches(matcher.last_bindings());
                        break;
                    };
                    last_accepted = true;
                    self.scope = if fresh {
                        self.session.scopes.allocate(parent)
                    } else {
                        shared
                    };
                    self.install_matches(&bindings);
                    outcome.matched = true;
                    if visit(self)? {
                        outcome.stopped = true;
                        return Ok(outcome);
                    }
                }
            }
            outcome.rejected = !last_accepted || trailing_failure;
            Ok(outcome)
        })();
        if mode != ClauseMode::Any {
            self.scope = parent;
            self.session.scopes.release(shared, mark);
        }
        result
    }
    pub(super) fn boolean_value(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        let parent = self.scope;
        // Enumerator.interpret isolates bindings. Boolean backtracking shares them.
        if matches!(expression.kind, ExprKind::Enumerate(_, _)) {
            self.scope = self.session.scopes.allocate(parent);
        }
        let mut found = false;
        let result = self.walk_boolean(expression, &mut |_| {
            found = true;
            Ok(true)
        });
        if matches!(expression.kind, ExprKind::Enumerate(_, _)) {
            self.scope = parent;
        }
        result?;
        Ok(found)
    }
    fn isolated_boolean(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = self.boolean_value(expression);
        self.scope = parent;
        result
    }
    fn isolated_step(
        &mut self,
        step: &mut BooleanStep<'_, 'e>,
    ) -> Result<Option<bool>, ExecutionError> {
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = step(self);
        self.scope = parent;
        result
    }

    fn equivalence_steps<'a>(
        &mut self,
        left: &'a Expr,
        right: &'a Expr,
    ) -> Result<BooleanStep<'a, 'e>, ExecutionError>
    where
        'e: 'a,
    {
        let mut left_step = self.boolean_steps(left)?;
        let mut right_step = self.boolean_steps(right)?;
        let mut left_result = None;
        Ok(Box::new(move |e: &mut Self| {
            if left_result.is_none() {
                left_result = e.isolated_step(&mut left_step)?;
            }
            let Some(mut left_value) = left_result else {
                return Ok(None);
            };
            let right_value = if let Some(value) = e.isolated_step(&mut right_step)? {
                value
            } else {
                left_result = e.isolated_step(&mut left_step)?;
                let Some(next) = left_result else {
                    return Ok(None);
                };
                left_value = next;
                let parent = e.scope;
                let result = (|| {
                    right_step = e.boolean_steps(right)?;
                    let result = right_step(e);
                    // EquivalenceResult calls next directly after init. An
                    // exhausted EnumeratorResult needs hasNext to resume.
                    if matches!(right.kind, ExprKind::Enumerate(..)) {
                        right_step = Box::new(|_| Ok(None));
                    }
                    result
                })();
                e.scope = parent;
                result?.unwrap_or(false)
            };
            Ok(Some(left_value == right_value))
        }))
    }

    fn boolean_steps<'a>(
        &mut self,
        expression: &'a Expr,
    ) -> Result<BooleanStep<'a, 'e>, ExecutionError>
    where
        'e: 'a,
    {
        self.check(expression.span)?;
        match &expression.kind {
            ExprKind::Match(pattern, subject, negative) => {
                let value = self.expr(subject)?;
                let mut matcher = self.prepare_match(pattern, value, self.current_span)?;
                let mut first = true;
                let mut finished = false;
                Ok(Box::new(move |e: &mut Self| {
                    if finished {
                        return Ok(None);
                    }
                    let previous_steps = matcher.steps();
                    let bindings = e.matcher_next(&mut matcher)?;
                    e.install_matches(bindings.as_ref().unwrap_or_else(|| matcher.last_bindings()));
                    let rejected =
                        first || pattern_has_list(pattern) || matcher.steps() != previous_steps;
                    first = false;
                    if bindings.is_some() {
                        return Ok(Some(!*negative));
                    }
                    finished = true;
                    Ok(rejected.then_some(*negative))
                }))
            }
            ExprKind::Enumerate(pattern, iterable) => {
                let mut enumeration = None;
                let mut matcher: Option<Matcher> = None;
                let mut pending = true;
                let mut accepted = false;
                Ok(Box::new(move |e: &mut Self| {
                    if !pending {
                        return Ok(None);
                    }
                    if enumeration.is_none() {
                        let (values, element, resolved) =
                            e.prepare_enumerator(pattern, iterable, expression.span)?;
                        enumeration = Some((values.into_iter(), element, resolved));
                    }
                    let (values, element, resolved) = enumeration.as_mut().unwrap();
                    loop {
                        let mut trailing_failure = false;
                        if let Some(active) = &mut matcher {
                            let previous_steps = active.steps();
                            if let Some(bindings) = e.matcher_next(active)? {
                                e.install_matches(&bindings);
                                accepted = true;
                                return Ok(Some(true));
                            }
                            trailing_failure =
                                pattern_has_list(pattern) || active.steps() != previous_steps;
                            e.install_matches(active.last_bindings());
                        }
                        let Some(value) = values.next() else {
                            pending = false;
                            return Ok((!accepted || trailing_failure).then_some(false));
                        };
                        e.check(expression.span)?;
                        accepted = false;
                        matcher = Some(Matcher::new(
                            resolved.clone(),
                            TypedValue {
                                value,
                                ty: element.clone(),
                            },
                        ));
                    }
                }))
            }
            ExprKind::Binary(op, left, right) if op == "<==>" => {
                self.equivalence_steps(left, right)
            }
            ExprKind::Binary(op, left, right) if op == "&&" => {
                let mut left = self.boolean_steps(left)?;
                let mut previous_right: Option<BooleanStep<'a, 'e>> = None;
                Ok(Box::new(move |e: &mut Self| {
                    let mut rejected = false;
                    loop {
                        if let Some(step) = &mut previous_right {
                            match step(e)? {
                                Some(true) => return Ok(Some(true)),
                                Some(false) => rejected = true,
                                None => {}
                            }
                        }
                        match left(e)? {
                            Some(true) => previous_right = Some(e.boolean_steps(right)?),
                            Some(false) => {
                                previous_right = None;
                                return Ok(Some(false));
                            }
                            None => {
                                previous_right = None;
                                return Ok(rejected.then_some(false));
                            }
                        }
                    }
                }))
            }
            ExprKind::Binary(op, left, right) if matches!(op.as_str(), "||" | "==>") => {
                let implication = op == "==>";
                let mut left = Some(self.boolean_steps(left)?);
                let mut right_step: Option<BooleanStep<'a, 'e>> = None;
                Ok(Box::new(move |e: &mut Self| {
                    if let Some(step) = &mut left {
                        let accepted = if implication {
                            !e.isolated_step(step)?.unwrap_or(false)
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
                    if right_step.is_none() {
                        right_step = Some(e.boolean_steps(right)?);
                    }
                    right_step.as_mut().unwrap()(e)
                }))
            }
            ExprKind::Unary(op, inner) if op == "!" => {
                let mut inner = Some(self.boolean_steps(inner)?);
                Ok(Box::new(move |e: &mut Self| {
                    if let Some(mut step) = inner.take() {
                        return Ok(Some(!e.isolated_step(&mut step)?.unwrap_or(false)));
                    }
                    Ok(None)
                }))
            }
            _ => {
                let mut pending = Some(expression);
                Ok(Box::new(move |e: &mut Self| {
                    pending
                        .take()
                        .map(|expression| e.boolean_result(expression))
                        .transpose()
                }))
            }
        }
    }

    fn boolean_result(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        let value = self.expr(expression)?;
        self.truth(&value, expression.span)
    }
    pub(super) fn truth(&self, value: &TypedValue, span: Span) -> Result<bool, ExecutionError> {
        match (&value.value, value.ty.unlabel()) {
            (Value::Boolean(value), Type::Bool) => Ok(*value),
            _ => Err(self.error(span, "UnexpectedType", "The condition must have type bool.")),
        }
    }
    fn walk_boolean(
        &mut self,
        expression: &Expr,
        visit: &mut BooleanVisitor<'_, 'e>,
    ) -> Result<WalkResult, ExecutionError> {
        self.check(expression.span)?;
        match &expression.kind {
            ExprKind::Match(pattern, subject, negative) => {
                self.walk_match(pattern, subject, *negative, visit)
            }
            ExprKind::Enumerate(pattern, iterable) => self.walk_enumerator(
                pattern,
                iterable,
                expression.span,
                ClauseMode::Any,
                false,
                visit,
            ),
            ExprKind::Binary(op, left, right) if op == "&&" => {
                let mut outcome = WalkResult::default();
                let left_result = self.walk_boolean(left, &mut |e| {
                    let right_result = e.walk_boolean(right, visit)?;
                    outcome.matched |= right_result.matched;
                    outcome.rejected = right_result.rejected;
                    outcome.stopped |= right_result.stopped;
                    Ok(right_result.stopped)
                })?;
                outcome.rejected |= left_result.rejected || !left_result.matched;
                Ok(outcome)
            }
            ExprKind::Binary(op, left, right) if op == "||" => {
                let parent = self.scope;
                self.scope = self.session.scopes.allocate(parent);
                let left_result = self.walk_boolean(left, visit);
                let left_result = match left_result {
                    Ok(r) => r,
                    Err(e) => {
                        self.scope = parent;
                        return Err(e);
                    }
                };
                if left_result.stopped {
                    return Ok(left_result);
                }
                self.scope = parent;
                let right_result = self.walk_boolean(right, visit)?;
                Ok(WalkResult {
                    matched: left_result.matched || right_result.matched,
                    rejected: left_result.rejected || right_result.rejected,
                    stopped: right_result.stopped,
                })
            }
            ExprKind::Unary(op, inner) if op == "!" => {
                if !self.isolated_boolean(inner)? {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    Ok(WalkResult {
                        matched: false,
                        rejected: true,
                        stopped: false,
                    })
                }
            }
            ExprKind::Binary(op, left, right) if op == "==>" => {
                if !self.isolated_boolean(left)? {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    self.walk_boolean(right, visit)
                }
            }
            ExprKind::Binary(op, left, right) if op == "<==>" => {
                let mut steps = self.equivalence_steps(left, right)?;
                let mut outcome = WalkResult::default();
                while let Some(accepted) = steps(self)? {
                    self.check(expression.span)?;
                    if !accepted {
                        outcome.rejected = true;
                        break;
                    }
                    outcome.matched = true;
                    if visit(self)? {
                        outcome.stopped = true;
                        break;
                    }
                }
                Ok(outcome)
            }
            _ => {
                let value = self.boolean_result(expression)?;
                if value {
                    Ok(WalkResult {
                        matched: true,
                        rejected: false,
                        stopped: visit(self)?,
                    })
                } else {
                    Ok(WalkResult {
                        matched: false,
                        rejected: true,
                        stopped: false,
                    })
                }
            }
        }
    }
    pub(super) fn walk_condition_clauses(
        &mut self,
        clauses: &[Clause],
        index: usize,
        mode: ClauseMode,
        visit: &mut dyn FnMut(&mut Self) -> Result<bool, ExecutionError>,
    ) -> Result<WalkResult, ExecutionError> {
        if STANDALONE {
            no_evaluator()
        }
        if index == clauses.len() {
            return Ok(WalkResult {
                matched: true,
                rejected: false,
                stopped: visit(self)?,
            });
        }
        match &clauses[index] {
            Clause::Filter(expression) => {
                // This test cannot set a variable. If it fails, it needs no scope.
                let tested = matches!(&expression.kind, ExprKind::Is(value, _) | ExprKind::Has(value, _)
                    if matches!(value.kind, ExprKind::Name(_)));
                if tested {
                    self.check(expression.span)?;
                    if !self.boolean_result(expression)? {
                        return Ok(WalkResult {
                            matched: false,
                            rejected: true,
                            stopped: mode == ClauseMode::Universal,
                        });
                    }
                }
                let parent = self.scope;
                let mark = self.session.scopes.captures.get();
                if mode != ClauseMode::Any {
                    self.scope = self.session.scopes.allocate(parent);
                }
                let scope = self.scope;
                let mut aggregate = WalkResult::default();
                let mut accept = |e: &mut Self| {
                    let previous = e.scope;
                    if matches!(mode, ClauseMode::Fresh | ClauseMode::Universal)
                        && index + 1 == clauses.len()
                    {
                        e.scope = e.snapshot_binding_scope(parent, previous);
                    }
                    let result = e.walk_condition_clauses(clauses, index + 1, mode, visit);
                    e.scope = previous;
                    let result = result?;
                    aggregate.matched |= result.matched;
                    aggregate.rejected |= result.rejected;
                    aggregate.stopped |= result.stopped;
                    Ok(result.stopped)
                };
                let result = if tested {
                    accept(self).map(|stopped| WalkResult {
                        matched: true,
                        rejected: false,
                        stopped,
                    })
                } else {
                    self.walk_boolean(expression, &mut accept)
                };
                self.scope = parent;
                if mode != ClauseMode::Any {
                    self.session.scopes.release(scope, mark);
                }
                let result = result?;
                if !result.matched || (mode == ClauseMode::Universal && result.rejected) {
                    aggregate.rejected = true;
                    aggregate.stopped = mode == ClauseMode::Universal;
                }
                Ok(aggregate)
            }
            Clause::Bind {
                pattern,
                iterable,
                span,
            } => {
                let mut aggregate = WalkResult::default();
                let result = self.walk_enumerator(
                    pattern,
                    iterable,
                    *span,
                    mode,
                    matches!(mode, ClauseMode::Fresh | ClauseMode::Universal)
                        && index + 1 == clauses.len(),
                    &mut |e| {
                        let result = e.walk_condition_clauses(clauses, index + 1, mode, visit)?;
                        aggregate.matched |= result.matched;
                        aggregate.rejected |= result.rejected;
                        aggregate.stopped |= result.stopped;
                        Ok(result.stopped)
                    },
                )?;
                if !result.stopped
                    && (!result.matched || (mode == ClauseMode::Universal && result.rejected))
                {
                    aggregate.rejected = true;
                    aggregate.stopped = mode == ClauseMode::Universal;
                }
                Ok(aggregate)
            }
        }
    }
    fn snapshot_binding_scope(&mut self, parent: usize, mut scope: usize) -> usize {
        let mut bindings = BTreeMap::new();
        while scope != parent {
            let s = self.session.scopes.get(scope);
            for (name, value) in &s.bindings {
                bindings.entry(name).or_insert_with(|| value.clone());
            }
            let Some(next) = s.parent else {
                break;
            };
            scope = next;
        }
        let result = self.session.scopes.allocate(parent);
        self.session.scopes.get_mut(result).bindings = bindings.into_iter().collect();
        result
    }
    pub(super) fn condition_statement(
        &mut self,
        clauses: &[Clause],
        yes: &Stmt,
        no: Option<&Stmt>,
        label: Option<&str>,
    ) -> Result<Flow, ExecutionError> {
        let parent = self.scope;
        let mut value = None;
        let result = self.walk_condition_clauses(clauses, 0, ClauseMode::Shared, &mut |e| {
            let flow = e.control_stmt(yes)?;
            if matches!(&flow,Flow::Fail(target) if target.is_none()||target.as_deref()==label) {
                return Ok(false);
            }
            value = Some(flow);
            Ok(true)
        });
        self.scope = parent;
        result?;
        if let Some(value) = value {
            Ok(value)
        } else if let Some(no) = no {
            self.control_stmt(no)
        } else {
            Ok(Flow::Value(TypedValue::plain(Value::Void)))
        }
    }
}
fn pattern_may_match(a: &Type, b: &Type) -> bool {
    let (below, above) = (a.is_subtype_of(b), b.is_subtype_of(a));
    if below && above {
        return true;
    }
    if matches!(a.unlabel(), Type::Void) || matches!(b.unlabel(), Type::Void) {
        return false;
    }
    if below || above {
        return true;
    }
    match (a.unlabel(), b.unlabel()) {
        (Type::List(a), Type::List(b)) | (Type::Set(a), Type::Set(b)) => pattern_may_match(a, b),
        (Type::Map(ak, av), Type::Map(bk, bv)) => {
            pattern_may_match(ak, bk) && pattern_may_match(av, bv)
        }
        (Type::Tuple(a), Type::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).any(|(a, b)| pattern_may_match(a, b))
        }
        _ => false,
    }
}
fn pattern_has_list(pattern: &Pattern) -> bool {
    match &pattern.kind {
        PatternKind::List(_) => true,
        PatternKind::Tuple(xs) | PatternKind::Set(xs) => xs.iter().any(pattern_has_list),
        PatternKind::Constructor(_, xs, keywords) | PatternKind::Node(_, xs, keywords) => {
            xs.iter().any(pattern_has_list) || keywords.iter().any(|(_, p)| pattern_has_list(p))
        }
        PatternKind::Splice(p) | PatternKind::Becomes(_, _, p) | PatternKind::Guarded(_, p) => {
            pattern_has_list(p)
        }
        _ => false,
    }
}

pub(crate) fn has_interpolated_string(pattern: &Pattern) -> bool {
    let mut pending = vec![pattern];
    while let Some(pattern) = pending.pop() {
        match &pattern.kind {
            PatternKind::Literal(expression)
                if matches!(expression.kind, ExprKind::Interpolated(_)) =>
            {
                return true;
            }
            PatternKind::Tuple(children)
            | PatternKind::List(children)
            | PatternKind::Set(children) => pending.extend(children),
            PatternKind::Splice(child)
            | PatternKind::Becomes(_, _, child)
            | PatternKind::Anti(child)
            | PatternKind::Guarded(_, child) => pending.push(child),
            PatternKind::Node(name, children, keywords) => {
                pending.push(name);
                pending.extend(children);
                pending.extend(keywords.iter().map(|(_, p)| p));
            }
            PatternKind::Constructor(_, children, keywords) => {
                pending.extend(children);
                pending.extend(keywords.iter().map(|(_, p)| p));
            }
            _ => {}
        }
    }
    false
}
