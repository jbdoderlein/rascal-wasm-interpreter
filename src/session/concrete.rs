//! Concrete fragments use ordinary UPTR productions and the shared parser.
//! Reference: ConcreteApplicationPattern and TreeAdapter.getNonLayoutArgs.
use super::patterns::{ResolvedPattern, ResolvedPatternKind as R};
use super::*;
use crate::command::ConcretePart;
use crate::grammar_values::SyntaxType;

pub(super) fn data(datatype: &str, constructor: &str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: datatype.into(),
        constructor: constructor.into(),
        fields: fields.into(),
        arguments: vec![],
        keywords: BTreeMap::new().into(),
        declaration: None,
    }
}
pub(super) fn parts<'a>(value: &'a Value, datatype: &str, name: &str) -> Option<&'a [Value]> {
    match value {
        Value::Data {
            datatype: d,
            constructor,
            fields,
            ..
        } if d == datatype && constructor == name => Some(fields),
        _ => None,
    }
}
fn unlabel(symbol: &Value) -> &Value {
    if let Some([_, inner]) = parts(symbol, "Symbol", "label") {
        unlabel(inner)
    } else {
        symbol
    }
}
pub(super) fn tree_application(value: &Value) -> Option<(&Value, &[Value])> {
    let [production, Value::List(args)] = parts(value, "Tree", "appl")? else {
        return None;
    };
    Some((production, args))
}
pub(super) fn tree_symbol(value: &Value) -> Option<&Value> {
    let (production, _) = tree_application(value)?;
    match production {
        Value::Data {
            datatype, fields, ..
        } if datatype == "Production" => fields.first().map(unlabel),
        _ => None,
    }
}
pub(super) fn is_layout(value: &Value) -> bool {
    tree_symbol(value).is_some_and(|s| parts(s, "Symbol", "layouts").is_some())
}
/// RascalValueFactory.AbstractAppl.isMatchIgnorable: layout, literal and case-insensitive literal trees.
pub(super) fn is_match_ignorable(value: &Value) -> bool {
    tree_symbol(value).is_some_and(|s| {
        ["layouts", "lit", "cilit"]
            .iter()
            .any(|name| parts(s, "Symbol", name).is_some())
    })
}
pub(super) fn constructor_name(value: &Value) -> Option<&str> {
    let (Value::Data { fields, .. }, _) = tree_application(value)? else {
        return None;
    };
    let [Value::String(name), _] = parts(fields.first()?, "Symbol", "label")? else {
        return None;
    };
    Some(name)
}

// TreeAsNode exposes production children without intervening layout or literals.
pub(super) fn constructor_arguments(value: &Value) -> Option<Vec<Value>> {
    let (_, arguments) = tree_application(value)?;
    let symbol = tree_symbol(value)?;
    if parts(symbol, "Symbol", "sort").is_some()
        || parts(symbol, "Symbol", "parameterized-sort").is_some()
    {
        Some(
            arguments
                .iter()
                .step_by(2)
                .filter(|value| {
                    !tree_symbol(value).is_some_and(|symbol| {
                        parts(symbol, "Symbol", "lit").is_some()
                            || parts(symbol, "Symbol", "cilit").is_some()
                    })
                })
                .cloned()
                .collect(),
        )
    } else {
        Some(arguments.to_vec())
    }
}
pub(super) fn iterative(symbol: &Value) -> Option<(&Value, usize)> {
    for name in ["iter", "iter-star", "iter-seps", "iter-star-seps"] {
        if let Some(fields) = parts(unlabel(symbol), "Symbol", name) {
            return match fields {
                [inner] => Some((inner, 1)),
                [inner, Value::List(seps)] => Some((inner, seps.len() + 1)),
                _ => None,
            };
        }
    }
    None
}
// ConcreteListVariablePattern wraps captured arguments with the declared list production.
pub(super) fn capture_list(value: &Value, expected: &SyntaxType) -> Option<Value> {
    let (plus, relaxed) = match expected {
        SyntaxType::Iter(inner, plus) => (*plus, SyntaxType::Iter(inner.clone(), false)),
        SyntaxType::Separated(inner, separators, plus) => (
            *plus,
            SyntaxType::Separated(inner.clone(), separators.clone(), false),
        ),
        _ => return None,
    };
    let (_, args) = tree_application(value)?;
    let actual = SyntaxType::from_symbol(tree_symbol(value)?).ok()?;
    if (plus && args.is_empty()) || !actual.is_subtype_of(&relaxed) {
        return None;
    }
    let fields = parts(value, "Tree", "appl")?;
    Some(data(
        "Tree",
        "appl",
        vec![
            data("Production", "regular", vec![expected.symbol()]),
            fields[1].clone(),
        ],
    ))
}

/// Return syntax-list elements. Separators and layout remain in the source tree.
pub(super) fn list_elements(value: &Value) -> Option<Vec<Value>> {
    let (_, args) = tree_application(value)?;
    let (_, step) = iterative(tree_symbol(value)?)?;
    Some(args.iter().step_by(step).cloned().collect())
}

// ConcreteSyntaxResult.subscript uses TreeAdapter.getListASTArgs.
pub(super) fn subscript_list_elements(value: &Value) -> Option<Vec<Value>> {
    let (_, args) = tree_application(value)?;
    let symbol = tree_symbol(value)?;
    let (_, step) = iterative(symbol)?;
    let step = if parts(unlabel(symbol), "Symbol", "iter").is_some()
        || parts(unlabel(symbol), "Symbol", "iter-star").is_some()
    {
        2
    } else {
        step
    };
    Some(args.iter().step_by(step).cloned().collect())
}

// Entries contain structural patterns only. Match values remain per invocation.
#[derive(Default)]
pub(super) struct PatternCache {
    entries: std::collections::VecDeque<PatternEntry>,
    // Fixed bundled grammar data is separate from visible user grammar data.
    bootstrap: Option<Shared<super::runtime_grammar::GrammarEnvironment>>,
}
struct PatternEntry {
    source: Arc<Source>,
    span: Span,
    grammar: Shared<super::runtime_grammar::GrammarEnvironment>,
    ty: Type,
    fragments: Vec<ConcretePart>,
    pattern: ResolvedPattern,
}
impl PatternCache {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.bootstrap = None;
    }
    fn insert(&mut self, entry: PatternEntry) {
        if self.entries.len() == 256 {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }
}

struct Hole {
    ty: Type,
    name: String,
    production: Value,
}
struct Template {
    ty: Type,
    tree: Value,
    holes: Vec<Hole>,
}
impl Evaluator<'_> {
    pub(super) fn concrete_equal(
        &self,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        let mut pending = vec![(left, right)];
        while let Some((left, right)) = pending.pop() {
            self.check(span)?;
            let (
                Value::Data {
                    datatype: a,
                    constructor: ac,
                    fields: af,
                    keywords: ak,
                    ..
                },
                Value::Data {
                    datatype: b,
                    constructor: bc,
                    fields: bf,
                    keywords: bk,
                    ..
                },
            ) = (left, right)
            else {
                if !left.equal(right).map_err(|m| self.semantic(m, span))? {
                    return Ok(false);
                }
                continue;
            };
            if a != "Tree" || b != "Tree" || ac != bc {
                return Ok(false);
            }
            if ak.len() != bk.len() {
                return Ok(false);
            }
            for (name, value) in ak {
                if !bk
                    .get(name)
                    .is_some_and(|other| value.equal(other).unwrap_or(false))
                {
                    return Ok(false);
                }
            }
            if is_layout(left) && is_layout(right) {
                continue;
            }
            if let (Some((lp, la)), Some((rp, ra))) =
                (tree_application(left), tree_application(right))
            {
                if !lp.equal(rp).map_err(|m| self.semantic(m, span))? || la.len() != ra.len() {
                    return Ok(false);
                }
                let context_free =
                    tree_symbol(left).is_some_and(|s| parts(s, "Symbol", "sort").is_some());
                for (index, (a, b)) in la.iter().zip(ra).enumerate() {
                    if !(context_free && index % 2 == 1) {
                        pending.push((a, b));
                    }
                }
            } else if !af.iter().zip(bf).all(|(a, b)| a.equal(b).unwrap_or(false))
                || af.len() != bf.len()
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub(super) fn concrete_type(&self, ty: &Type, span: Span) -> Result<Type, ExecutionError> {
        if let Type::Applied(op, args) = ty {
            if let ("$syntax-seps*" | "$syntax-seps+", [inner, separator]) =
                (op.as_str(), args.as_slice())
            {
                let Type::Syntax(inner) = self.concrete_type(inner, span)? else {
                    unreachable!()
                };
                let Type::Syntax(separator) = self.concrete_type(separator, span)? else {
                    unreachable!()
                };
                // SymbolFactory expands concrete separators with the defining module's layout.
                let environment = self.concrete_grammar(span)?;
                let layout = environment
                    .types
                    .values()
                    .find(|ty| matches!(ty, SyntaxType::Layouts(_)))
                    .cloned()
                    .unwrap_or(SyntaxType::Layouts("$default$".into()));
                return Ok(Type::Syntax(SyntaxType::Separated(
                    Box::new(inner),
                    vec![layout.clone(), separator, layout],
                    op == "$syntax-seps+",
                )));
            }
            if let Some(suffix) = op.strip_prefix("$syntax") {
                if let [inner] = args.as_slice() {
                    let Type::Syntax(inner) = self.concrete_type(inner, span)? else {
                        unreachable!()
                    };
                    return Ok(Type::Syntax(match suffix {
                        "*" | "+" => {
                            if matches!(&inner,SyntaxType::Sort(name) if matches!(self.session.grammar_environment.types.get(name),Some(SyntaxType::Sort(_))))
                            {
                                let layout = if self.uses_bootstrap_grammar() {
                                    SyntaxType::Layouts("LAYOUTLIST".into())
                                } else {
                                    self.session
                                        .grammar_environment
                                        .types
                                        .values()
                                        .find(|s| matches!(s, SyntaxType::Layouts(_)))
                                        .cloned()
                                        .unwrap_or(SyntaxType::Layouts("$default$".into()))
                                };
                                SyntaxType::Separated(Box::new(inner), vec![layout], suffix == "+")
                            } else {
                                SyntaxType::Iter(Box::new(inner), suffix == "+")
                            }
                        }
                        "?" => SyntaxType::Optional(Box::new(inner)),
                        _ => {
                            return Err(self.error(
                                span,
                                "UnsupportedOperation",
                                "This syntax hole type is not supported.",
                            ))
                        }
                    }));
                }
            }
        }
        if let Type::Applied(name, args) = ty {
            let environment = self.concrete_grammar(span)?;
            let template = environment
                .definitions
                .iter()
                .filter_map(|(symbol, _)| SyntaxType::from_symbol(symbol).ok())
                .find(|symbol| {
                    matches!(symbol, SyntaxType::Parameterized(base, parameters, _)
                        if base == name && parameters.iter().all(|parameter| matches!(parameter, SyntaxType::Parameter(_))))
                });
            if let Some(SyntaxType::Parameterized(base, parameters, lexical)) = template {
                if args.len() != parameters.len() {
                    return Err(self.error(
                        span,
                        "TypeArgumentMismatch",
                        "The number of syntax arguments does not match the declaration.",
                    ));
                }
                let arguments = args
                    .iter()
                    .map(|arg| {
                        let Type::Syntax(symbol) = self.concrete_type(arg, span)? else {
                            unreachable!()
                        };
                        Ok(symbol)
                    })
                    .collect::<Result<Vec<_>, ExecutionError>>()?;
                return Ok(Type::Syntax(SyntaxType::Parameterized(
                    base, arguments, lexical,
                )));
            }
        }
        let ty = self.resolve_type(ty, span)?;
        if !matches!(ty, Type::Syntax(_)) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "A concrete fragment requires a syntax type.",
            ));
        }
        Ok(ty)
    }
    fn concrete_template(
        &self,
        ty: &Type,
        fragments: &[ConcretePart],
        span: Span,
    ) -> Result<Template, ExecutionError> {
        let ty = self.concrete_type(ty, span)?;
        let Type::Syntax(syntax) = &ty else {
            unreachable!()
        };
        let environment = self.concrete_grammar(span)?;
        let mut definitions = environment.definitions.clone();
        let mut text = String::new();
        let mut holes = Vec::new();
        for fragment in fragments {
            self.check(span)?;
            match fragment {
                ConcretePart::Text(raw) => text.push_str(raw),
                ConcretePart::Hole(hole_type, name) => {
                    let hole_type = self.concrete_type(hole_type, span)?;
                    let Type::Syntax(s) = &hole_type else {
                        unreachable!()
                    };
                    let symbol = s.symbol();
                    // A list hole enters through one element. The enclosing regular tree
                    // identifies the complete list capture after parsing.
                    let target = iterative(&symbol)
                        .map(|(inner, _)| inner.clone())
                        .unwrap_or(symbol);
                    let target = definitions
                        .iter()
                        .find(|(candidate, _)| {
                            if candidate.equal(&target).unwrap_or(false) {
                                return true;
                            }
                            match (
                                SyntaxType::from_symbol(candidate),
                                SyntaxType::from_symbol(&target),
                            ) {
                                (Ok(a), Ok(b)) => a.is_subtype_of(&b),
                                _ => false,
                            }
                        })
                        .map(|(key, _)| key.clone())
                        .unwrap_or(target);
                    if matches!(
                        SyntaxType::from_symbol(&target),
                        Ok(SyntaxType::Parameterized(..))
                    ) && !definitions
                        .iter()
                        .any(|(key, _)| key.equal(&target).unwrap_or(false))
                    {
                        let expanded = crate::grammar_values::expand_parameters(
                            &definitions,
                            std::slice::from_ref(&target),
                            self.interrupt,
                        )
                        .map_err(|message| self.grammar_error(message, span))?;
                        for (key, production) in expanded {
                            if !definitions
                                .iter()
                                .any(|(existing, _)| existing.equal(&key).unwrap_or(false))
                            {
                                definitions.push((key, production));
                            }
                        }
                    }
                    // The JVM surrounds holes with NUL. Complemented classes exclude it.
                    let mut marker = format!("\0rascalHole{}\0", holes.len());
                    while fragments
                        .iter()
                        .any(|p| matches!(p, ConcretePart::Text(t) if t.contains(&marker)))
                    {
                        marker.push('\0');
                    }
                    text.push_str(&marker);
                    let literal = data("Symbol", "lit", vec![Value::String(marker)]);
                    let production = data(
                        "Production",
                        "prod",
                        vec![
                            target.clone(),
                            Value::List(vec![literal].into()),
                            Value::Set(vec![].into()),
                        ],
                    );
                    let Some((_, definition)) = definitions
                        .iter_mut()
                        .find(|(key, _)| key.equal(&target).unwrap_or(false))
                    else {
                        return Err(self.error(
                            span,
                            "UnsupportedGrammar",
                            "The syntax hole has no grammar definition.",
                        ));
                    };
                    let Value::Data {
                        constructor,
                        fields,
                        ..
                    } = definition
                    else {
                        unreachable!()
                    };
                    let Some(Value::Set(alternatives)) = fields.get_mut(1) else {
                        return Err(self.error(
                            span,
                            "UnsupportedGrammar",
                            "A syntax hole requires an ordinary choice definition.",
                        ));
                    };
                    if constructor != "choice" {
                        return Err(self.error(
                            span,
                            "UnsupportedGrammar",
                            "A syntax hole requires an ordinary choice definition.",
                        ));
                    }
                    alternatives.push(production.clone());
                    holes.push(Hole {
                        ty: hole_type,
                        name: name.clone(),
                        production,
                    });
                }
            }
        }
        let grammar = crate::grammar_values::prepare(
            &syntax.symbol(),
            &Value::Map(definitions),
            self.interrupt,
        )
        .map_err(|m| {
            self.error(
                span,
                if m == "Interrupted" || (self.interrupt)() {
                    "Interrupted"
                } else {
                    "UnsupportedGrammar"
                },
                if self.uses_bootstrap_grammar() && m != "Interrupted" {
                    format!("The fixed Rascal grammar could not prepare this fragment: {m}")
                } else {
                    m
                },
            )
        })?;
        let tree = grammar
            .parse(
                self.source.name(),
                &text,
                Default::default(),
                self.interrupt,
            )
            .map_err(|f| self.error(span, &f.diagnostic.kind, f.diagnostic.message))?;
        Ok(Template { ty, tree, holes })
    }
    fn uses_bootstrap_grammar(&self) -> bool {
        !self.repl_scope()
            && self
                .module_scope()
                .is_some_and(|scope| self.session.scopes.get(scope).bootstrap_parser)
    }
    pub(super) fn concrete_grammar(
        &self,
        span: Span,
    ) -> Result<Shared<super::runtime_grammar::GrammarEnvironment>, ExecutionError> {
        if !self.uses_bootstrap_grammar() {
            return Ok(self.session.grammar_environment.clone());
        }
        self.fixed_rascal_grammar(span)
    }
    pub(super) fn fixed_rascal_grammar(
        &self,
        span: Span,
    ) -> Result<Shared<super::runtime_grammar::GrammarEnvironment>, ExecutionError> {
        if let Some(grammar) = &self.session.concrete_patterns.borrow().bootstrap {
            self.check(span)?;
            return Ok(grammar.clone());
        }
        let source = "stdlib:///lang/rascal/syntax/Rascal.rsc";
        let code = crate::standard_library::source("lang::rascal::syntax::Rascal")
            .expect("The pinned standard library includes the Rascal grammar.");
        let module = self
            .session
            .parser
            .parse_module(source, code, self.interrupt)
            .map_err(|d| self.error(span, &d.kind, d.message))?;
        let declarations: Vec<_> = module
            .declarations
            .into_iter()
            .filter_map(|(command, _)| {
                if let Command::Grammar { code, .. } = command {
                    Some(super::runtime_grammar::GrammarEntry {
                        code,
                        module: module.name.clone(),
                        dependencies: vec![],
                    })
                } else {
                    None
                }
            })
            .collect();
        let (code, contexts) = super::runtime_grammar::grammar_source(&declarations);
        let (types, definitions) = crate::grammar_values::declarations_with_contexts(
            source,
            &code,
            &contexts,
            self.interrupt,
        )
        .map_err(|d| self.error(span, &d.kind, d.message))?;
        let Value::Map(definitions) = definitions else {
            unreachable!()
        };
        let grammar: Shared<_> = super::runtime_grammar::GrammarEnvironment {
            types,
            declarations,
            definitions,
        }
        .into();
        self.check(span)?;
        self.session.concrete_patterns.borrow_mut().bootstrap = Some(grammar.clone());
        Ok(grammar)
    }
    pub(super) fn concrete_expression(
        &mut self,
        ty: &Type,
        fragments: &[ConcretePart],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let template = self.concrete_template(ty, fragments, span)?;
        let value = self.fill_concrete(&template.tree, &template.holes, span, 0)?;
        Ok(TypedValue {
            value,
            ty: template.ty,
        })
    }
    fn fill_concrete(
        &self,
        tree: &Value,
        holes: &[Hole],
        span: Span,
        depth: usize,
    ) -> Result<Value, ExecutionError> {
        self.concrete_check(depth, span)?;
        if let Some(index) = self.concrete_hole(tree, holes, span)? {
            let hole = &holes[index];
            let binding = self.lookup(&hole.name).ok_or_else(|| {
                self.error(
                    span,
                    "UndeclaredVariable",
                    format!("Variable {} is not declared.", hole.name),
                )
            })?;
            if !binding.value.matches(&hole.ty) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "The concrete hole value has an incompatible syntax type.",
                ));
            }
            return Ok(binding.value.clone());
        }
        let mut tree = tree.clone();
        if let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = &mut tree
        {
            if datatype == "Tree" && constructor == "appl" {
                if let Value::List(args) = &mut fields[1] {
                    for arg in args {
                        *arg = self.fill_concrete(arg, holes, span, depth + 1)?;
                    }
                }
            }
        }
        Ok(tree)
    }
    fn concrete_check(&self, depth: usize, span: Span) -> Result<(), ExecutionError> {
        self.check(span)?;
        if depth > 256 {
            return Err(self.error(
                span,
                "ResourceLimit",
                "The concrete tree depth limit was exceeded.",
            ));
        }
        Ok(())
    }
    fn concrete_hole(
        &self,
        tree: &Value,
        holes: &[Hole],
        span: Span,
    ) -> Result<Option<usize>, ExecutionError> {
        let Some((production, args)) = tree_application(tree) else {
            return Ok(None);
        };
        for (index, hole) in holes.iter().enumerate() {
            self.check(span)?;
            if production.equal(&hole.production).unwrap_or(false) {
                if matches!(&hole.ty,Type::Syntax(s) if iterative(&s.symbol()).is_some()) {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "This syntax list hole requires a complete list capture.",
                    ));
                }
                return Ok(Some(index));
            }
        }
        if tree_symbol(tree).is_some_and(|s| iterative(s).is_some()) {
            for (index, hole) in holes.iter().enumerate() {
                if !matches!(&hole.ty,Type::Syntax(s) if iterative(&s.symbol()).is_some()) {
                    continue;
                }
                let elements: Vec<_> = args.iter().filter(|a| !is_layout(a)).collect();
                if elements.len() == 1
                    && tree_application(elements[0])
                        .is_some_and(|(p, _)| p.equal(&hole.production).unwrap_or(false))
                {
                    let actual =
                        tree_symbol(tree).and_then(|symbol| SyntaxType::from_symbol(symbol).ok());
                    let Type::Syntax(expected) = &hole.ty else {
                        unreachable!()
                    };
                    if !actual.is_some_and(|actual| {
                        actual.is_subtype_of(expected) || expected.is_subtype_of(&actual)
                    }) {
                        return Err(self.error(
                            self.trim_span(span),
                            "SyntaxError",
                            "The syntax list hole does not match the enclosing list symbol.",
                        ));
                    }
                    return Ok(Some(index));
                }
            }
        }
        Ok(None)
    }
    pub(super) fn concrete_pattern(
        &self,
        ty: &Type,
        fragments: &[ConcretePart],
        span: Span,
    ) -> Result<(ResolvedPattern, Type), ExecutionError> {
        self.check(span)?;
        // Resolve aliases and generic bindings before selecting a cached pattern.
        let ty = self.concrete_type(ty, span)?;
        let environment = self.concrete_grammar(span)?;
        let resolved_fragments: Result<Vec<_>, ExecutionError> = fragments
            .iter()
            .map(|part| {
                self.check(span)?;
                Ok(match part {
                    ConcretePart::Text(text) => ConcretePart::Text(text.clone()),
                    ConcretePart::Hole(ty, name) => {
                        ConcretePart::Hole(self.concrete_type(ty, span)?, name.clone())
                    }
                })
            })
            .collect();
        let fragments = match resolved_fragments {
            Ok(fragments) => fragments,
            Err(error) => {
                if matches!(&error, ExecutionError::Diagnostic(d) if d.kind == "Interrupted") {
                    return Err(error);
                }
                // Preserve the original validation order for invalid templates.
                let template = self.concrete_template(&ty, fragments, span)?;
                let pattern =
                    self.resolve_concrete_tree(&template.tree, &template.holes, span, 0)?;
                return Ok((pattern, template.ty));
            }
        };
        let cached = self
            .session
            .concrete_patterns
            .borrow()
            .entries
            .iter()
            .find(|entry| {
                Arc::ptr_eq(&entry.source, &self.source)
                    && entry.span == span
                    && entry.grammar.ptr_eq(&environment)
                    && entry.ty == ty
                    && entry.fragments == fragments
            })
            .map(|entry| entry.pattern.clone());
        if let Some(pattern) = cached {
            self.check(span)?;
            return Ok((pattern, ty));
        }
        let template = self.concrete_template(&ty, &fragments, span)?;
        let pattern = self.resolve_concrete_tree(&template.tree, &template.holes, span, 0)?;
        self.check(span)?;
        self.session
            .concrete_patterns
            .borrow_mut()
            .insert(PatternEntry {
                source: self.source.clone(),
                span,
                grammar: environment,
                ty: template.ty.clone(),
                fragments,
                pattern: pattern.clone(),
            });
        Ok((pattern, template.ty))
    }
    /// The list hole whose single-element placeholder is `element`.
    fn list_hole<'h>(&self, element: &Value, holes: &'h [Hole]) -> Option<&'h Hole> {
        let (production, _) = tree_application(element)?;
        holes.iter().find(|hole| {
            matches!(&hole.ty, Type::Syntax(s) if iterative(&s.symbol()).is_some())
                && production.equal(&hole.production).unwrap_or(false)
        })
    }
    /// A syntax list with more than one element and at least one list hole.
    /// ConcreteListPattern matches the other elements and gives each list hole a segment.
    fn concrete_list(
        &self,
        tree: &Value,
        holes: &[Hole],
        span: Span,
        depth: usize,
    ) -> Result<Option<R>, ExecutionError> {
        let (Some((production, args)), Some((_, step))) =
            (tree_application(tree), tree_symbol(tree).and_then(iterative))
        else {
            return Ok(None);
        };
        let elements: Vec<_> = args.iter().step_by(step).collect();
        if elements.len() < 2 || !elements.iter().any(|e| self.list_hole(e, holes).is_some()) {
            return Ok(None);
        }
        let mut children = Vec::new();
        for element in elements {
            let child = match self.list_hole(element, holes) {
                Some(hole) => {
                    let Type::Syntax(symbol) = &hole.ty else {
                        unreachable!()
                    };
                    let bind = ResolvedPattern {
                        kind: R::ConcreteListBind {
                            name: (hole.name != "_").then(|| hole.name.clone()),
                            symbol: symbol.clone(),
                        },
                        span,
                    };
                    R::Splice(Box::new(bind))
                }
                None => self.resolve_concrete_tree(element, holes, span, depth + 1)?.kind,
            };
            children.push(ResolvedPattern { kind: child, span });
        }
        Ok(Some(R::ConcreteList {
            production: production.clone(),
            children,
        }))
    }
    fn resolve_concrete_tree(
        &self,
        tree: &Value,
        holes: &[Hole],
        span: Span,
        depth: usize,
    ) -> Result<ResolvedPattern, ExecutionError> {
        self.concrete_check(depth, span)?;
        if let Some(kind) = self.concrete_list(tree, holes, span, depth)? {
            return Ok(ResolvedPattern { kind, span });
        }
        let kind = if let Some(index) = self.concrete_hole(tree, holes, span)? {
            let hole = &holes[index];
            if let Type::Syntax(symbol) = &hole.ty {
                if iterative(&symbol.symbol()).is_some() {
                    R::ConcreteListBind {
                        name: (hole.name != "_").then(|| hole.name.clone()),
                        symbol: symbol.clone(),
                    }
                } else {
                    R::Bind {
                        name: (hole.name != "_").then(|| hole.name.clone()),
                        ty: Some(hole.ty.clone()),
                    }
                }
            } else {
                unreachable!()
            }
        } else if let Some((production, args)) = tree_application(tree) {
            let mut children = Vec::new();
            for arg in args.iter().filter(|a| !is_layout(a)) {
                children.push(self.resolve_concrete_tree(arg, holes, span, depth + 1)?);
            }
            R::Concrete {
                production: production.clone(),
                children,
            }
        } else {
            R::Pin(TypedValue::plain(tree.clone()))
        };
        Ok(ResolvedPattern { kind, span })
    }
}
