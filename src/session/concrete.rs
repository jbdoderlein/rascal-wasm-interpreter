//! Concrete fragments use ordinary UPTR productions and the shared parser.
//! Reference: ConcreteApplicationPattern and TreeAdapter.getNonLayoutArgs.
use super::patterns::{ResolvedPattern, ResolvedPatternKind as R};
use super::*;
use crate::command::ConcretePart;
use crate::grammar_values::SyntaxType;
use crate::standard_library::require;

pub(super) fn data(datatype: &'static str, constructor: &'static str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: crate::name::Name::fixed(datatype),
        constructor: crate::name::Name::fixed(constructor),
        fields: fields.into(),
        arguments: Default::default(),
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
        Some(context_free_arguments(arguments).cloned().collect())
    } else {
        Some(arguments.to_vec())
    }
}
fn context_free_arguments(arguments: &[Value]) -> impl Iterator<Item = &Value> {
    arguments.iter().step_by(2).filter(|value| {
        !tree_symbol(value).is_some_and(|symbol| {
            parts(symbol, "Symbol", "lit").is_some() || parts(symbol, "Symbol", "cilit").is_some()
        })
    })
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

pub(super) fn list_capture(symbol: &SyntaxType, args: Vec<Value>) -> Value {
    data(
        "Tree",
        "appl",
        vec![
            data("Production", "regular", vec![symbol.symbol()]),
            Value::List(args.into()),
        ],
    )
}

/// Return the elements of a syntax list or optional symbol.
pub(super) fn list_elements(value: &Value) -> Option<Vec<Value>> {
    let (_, args) = tree_application(value)?;
    let symbol = tree_symbol(value)?;
    if parts(symbol, "Symbol", "opt").is_some() {
        return Some(args.to_vec());
    }
    let (_, step) = iterative(symbol)?;
    Some(args.iter().step_by(step).cloned().collect())
}

// ConcreteSyntaxResult.subscript uses TreeAdapter.getListASTArgs or getASTArgs.
pub(super) fn subscript_elements(value: &Value) -> Option<Vec<&Value>> {
    let (_, args) = tree_application(value)?;
    let symbol = tree_symbol(value)?;
    if let Some((_, step)) = iterative(symbol) {
        return Some(args.iter().step_by(step.max(2)).collect());
    }
    if parts(symbol, "Symbol", "start").is_some() {
        return Some(args.get(1).into_iter().chain(args.iter().skip(3)).collect());
    }
    if parts(symbol, "Symbol", "lex").is_some() {
        return None;
    }
    Some(context_free_arguments(args).collect())
}

// Entries contain structural patterns only. Match values remain per invocation.
// The pinned checker has more than 256 concrete pattern sites. A smaller limit
// removes each entry before the next module uses it.
const PATTERN_CACHE_CAPACITY: usize = 4096;
#[derive(Default)]
pub(super) struct PatternCache {
    // Entries by source and position. Each entry keeps its source address valid.
    entries: crate::hash::FastMap<(usize, usize), Vec<PatternEntry>>,
    length: usize,
    // Fixed bundled grammar data is separate from visible user grammar data.
    pub(super) bootstrap: Option<Shared<super::runtime_grammar::GrammarEnvironment>>,
    grammars: GrammarCache,
    parsers: Vec<KnownParser>,
}
/// The compiled grammar of a start symbol and definitions. It depends on nothing else. The
/// weak reference keeps the address of the definitions, and a writer moves them.
struct KnownParser {
    definitions: std::sync::Weak<crate::entries::Entries>,
    symbol: Value,
    grammar: Arc<crate::grammar_values::PreparedGrammar>,
}
const PARSERS: usize = 16;
type Definitions = Shared<crate::entries::Entries>;
/// The compiled grammars of one grammar and of its extensions for syntax holes.
#[derive(Default)]
struct GrammarCache {
    base: Definitions,
    /// Definitions, the parameterized symbol of a hole, and the extended definitions.
    extensions: Vec<(Definitions, Value, Definitions)>,
    compiled: Vec<CompiledGrammars>,
}
impl GrammarCache {
    fn select(&mut self, base: &Definitions) {
        if !self.base.ptr_eq(base) {
            *self = Self {
                base: base.clone(),
                ..Default::default()
            };
        }
    }
    fn extension(&self, definitions: &Definitions, target: &Value) -> Option<Definitions> {
        self.extensions
            .iter()
            .find(|(from, symbol, _)| {
                from.ptr_eq(definitions) && symbol.equal(target).unwrap_or(false)
            })
            .map(|(_, _, extended)| extended.clone())
    }
    fn compiled(&mut self, definitions: &Definitions) -> &mut CompiledGrammars {
        let position = self
            .compiled
            .iter()
            .position(|grammars| grammars.definitions.ptr_eq(definitions))
            .unwrap_or_else(|| {
                self.compiled.push(CompiledGrammars {
                    definitions: definitions.clone(),
                    ..Default::default()
                });
                self.compiled.len() - 1
            });
        &mut self.compiled[position]
    }
}
#[derive(Default)]
struct CompiledGrammars {
    definitions: Definitions,
    prepared: Vec<crate::grammar_values::PreparedGrammar>,
    /// The grammar and the nonterminal of each start symbol.
    starts: Vec<(Value, usize, crate::Nonterminal)>,
}
/// The tables that decide what a type name means. Equal addresses are the same
/// tables: a weak reference keeps the address, and a writer moves the payload.
#[derive(Debug)]
pub(super) struct TypeTables {
    grammar: std::sync::Weak<super::runtime_grammar::GrammarEnvironment>,
    datatypes: std::sync::Weak<crate::fields::Datatypes>,
    aliases: std::sync::Weak<BTreeMap<crate::name::Name, Shared<super::Alias>>>,
    visible: Option<std::sync::Weak<std::collections::BTreeSet<crate::name::Name>>>,
}
impl TypeTables {
    pub(super) fn of(session: &Session) -> Self {
        Self {
            grammar: session.grammar_environment.downgrade(),
            datatypes: session.datatypes.downgrade(),
            aliases: session.aliases.downgrade(),
            visible: session.visible_types.as_ref().map(Shared::downgrade),
        }
    }
    /// The addresses of the current tables. They identify the tables as long as a
    /// `TypeTables` value for them exists.
    pub(super) fn addresses(session: &Session) -> [usize; 4] {
        fn address<T>(table: &Shared<T>) -> usize {
            std::ptr::from_ref::<T>(table).addr()
        }
        [
            address(&session.grammar_environment),
            address(&session.datatypes),
            address(&session.aliases),
            session.visible_types.as_ref().map_or(0, address),
        ]
    }
    pub(super) fn are_live(&self) -> bool {
        self.grammar.strong_count() > 0
            && self.datatypes.strong_count() > 0
            && self.aliases.strong_count() > 0
            && self.visible.as_ref().is_none_or(|v| v.strong_count() > 0)
    }
    pub(super) fn are_current(&self, session: &Session) -> bool {
        self.are(
            &session.grammar_environment,
            &session.datatypes,
            &session.aliases,
            &session.visible_types,
        )
    }
    pub(super) fn belong_to(&self, environment: &super::modules::ModuleEnvironment) -> bool {
        let (grammar, datatypes, aliases, visible) = environment.type_tables();
        self.are(grammar, datatypes, aliases, visible)
    }
    #[inline]
    fn are(
        &self,
        grammar: &Shared<super::runtime_grammar::GrammarEnvironment>,
        datatypes: &Shared<crate::fields::Datatypes>,
        aliases: &Shared<BTreeMap<crate::name::Name, Shared<super::Alias>>>,
        visible: &Option<Shared<std::collections::BTreeSet<crate::name::Name>>>,
    ) -> bool {
        grammar.is(&self.grammar)
            && datatypes.is(&self.datatypes)
            && aliases.is(&self.aliases)
            && match (visible, &self.visible) {
                (Some(names), Some(known)) => names.is(known),
                (None, None) => true,
                _ => false,
            }
    }
}
struct PatternEntry {
    tables: TypeTables,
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
        self.length = 0;
        self.bootstrap = None;
        self.grammars = GrammarCache::default();
        self.parsers.clear();
    }
    pub(super) fn parser(
        &self,
        symbol: &Value,
        definitions: &Definitions,
    ) -> Option<Arc<crate::grammar_values::PreparedGrammar>> {
        self.parsers
            .iter()
            .find(|known| {
                definitions.is(&known.definitions) && known.symbol.equal(symbol) == Ok(true)
            })
            .map(|known| known.grammar.clone())
    }
    pub(super) fn keep_parser(
        &mut self,
        symbol: &Value,
        definitions: &Definitions,
        grammar: Arc<crate::grammar_values::PreparedGrammar>,
    ) {
        self.parsers
            .retain(|known| known.definitions.strong_count() > 0);
        if self.parsers.len() == PARSERS {
            self.parsers.remove(0);
        }
        self.parsers.push(KnownParser {
            definitions: definitions.downgrade(),
            symbol: symbol.clone(),
            grammar,
        });
    }
    fn key(source: &Arc<Source>, span: Span) -> (usize, usize) {
        (Arc::as_ptr(source) as usize, span.start)
    }
    fn insert(&mut self, entry: PatternEntry) {
        if self.length == PATTERN_CACHE_CAPACITY {
            self.entries.clear();
            self.length = 0;
        }
        self.length += 1;
        self.entries
            .entry(Self::key(&entry.source, entry.span))
            .or_default()
            .push(entry);
    }
}

struct Hole {
    ty: Type,
    name: crate::name::Ident,
    production: Value,
}
impl Hole {
    fn syntax(&self) -> &SyntaxType {
        let Type::Syntax(syntax) = &self.ty else {
            unreachable!()
        };
        syntax
    }

    fn is_list(&self) -> bool {
        matches!(
            self.syntax(),
            SyntaxType::Iter(..) | SyntaxType::Separated(..)
        )
    }

    fn needs_wrapper(&self) -> bool {
        self.is_list() || matches!(self.syntax(), SyntaxType::Optional(_))
    }
}
struct Template {
    ty: Type,
    tree: Value,
    holes: Vec<Hole>,
}

/// Tree.MetaVariable takes the list element symbol from the grammar. A type
/// annotation contains `sort` for each syntax name.
fn declared_symbol(symbol: SyntaxType, types: &BTreeMap<String, SyntaxType>) -> SyntaxType {
    match &symbol {
        SyntaxType::Sort(name) => types.get(name).cloned().unwrap_or(symbol),
        _ => symbol,
    }
}

// SymbolFactory spells hole symbols without lexical names or implicit layout.
fn hole_marker_symbol(ty: &SyntaxType) -> SyntaxType {
    use SyntaxType::*;
    match ty {
        Lex(name) | Layouts(name) | Keywords(name) => Sort(name.clone()),
        Parameterized(name, args, _) => Parameterized(
            name.clone(),
            args.iter().map(hole_marker_symbol).collect(),
            false,
        ),
        Start(inner) => Start(Box::new(hole_marker_symbol(inner))),
        Optional(inner) => Optional(Box::new(hole_marker_symbol(inner))),
        Iter(inner, plus) => Iter(Box::new(hole_marker_symbol(inner)), *plus),
        Separated(inner, separators, plus) => {
            let inner = Box::new(hole_marker_symbol(inner));
            let separators: Vec<_> = separators
                .iter()
                .filter(|separator| !matches!(separator, Layouts(_)))
                .map(hole_marker_symbol)
                .collect();
            if separators.is_empty() {
                Iter(inner, *plus)
            } else {
                Separated(inner, separators, *plus)
            }
        }
        _ => ty.clone(),
    }
}

/// The module that defines the grammar of Rascal.
pub(super) const RASCAL_GRAMMAR: &str = "lang::rascal::syntax::Rascal";

impl PatternCache {
    /// A loaded module with the pinned text supplies the fixed Rascal grammar.
    pub(super) fn loaded_module(
        &mut self,
        name: &str,
        code: &str,
        grammar: &Shared<super::runtime_grammar::GrammarEnvironment>,
    ) {
        if name == RASCAL_GRAMMAR && crate::standard_library::source(name) == Some(code) {
            self.bootstrap = Some(grammar.clone());
        }
    }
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
                let inner = declared_symbol(inner.into_owned(), &environment.types);
                let separator = declared_symbol(separator.into_owned(), &environment.types);
                return Ok(Type::Syntax(
                    SyntaxType::Separated(
                        Box::new(inner),
                        vec![layout.clone(), separator, layout],
                        op == "$syntax-seps+",
                    )
                    .into(),
                ));
            }
            if let Some(suffix) = op.strip_prefix("$syntax") {
                if let [inner] = args.as_slice() {
                    let Type::Syntax(inner) = self.concrete_type(inner, span)? else {
                        unreachable!()
                    };
                    return Ok(Type::Syntax(match suffix {
                        "*" | "+" => {
                            let environment = self.concrete_grammar(span)?;
                            let inner = declared_symbol(inner.into_owned(), &environment.types);
                            if matches!(inner, SyntaxType::Sort(_)) {
                                let layout = environment
                                    .types
                                    .values()
                                    .find(|s| matches!(s, SyntaxType::Layouts(_)))
                                    .cloned()
                                    .unwrap_or(SyntaxType::Layouts("$default$".into()));
                                SyntaxType::Separated(Box::new(inner), vec![layout], suffix == "+")
                                    .into()
                            } else {
                                SyntaxType::Iter(Box::new(inner), suffix == "+").into()
                            }
                        }
                        "?" => SyntaxType::Optional(Box::new(inner.into_owned())).into(),
                        _ => {
                            return Err(self.error(
                                span,
                                "UnsupportedOperation",
                                "This syntax hole type is not supported.",
                            ));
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
                        Ok(symbol.into_owned())
                    })
                    .collect::<Result<Vec<_>, ExecutionError>>()?;
                return Ok(Type::Syntax(
                    SyntaxType::Parameterized(base, arguments, lexical).into(),
                ));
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
        start: Option<usize>,
        span: Span,
    ) -> Result<Template, ExecutionError> {
        require!(self, "runtime", "parser", span);
        let ty = self.concrete_type(ty, span)?;
        let Type::Syntax(syntax) = &ty else {
            unreachable!()
        };
        let environment = self.concrete_grammar(span)?;
        let mut definitions = environment.definitions.clone();
        self.session
            .concrete_patterns
            .borrow_mut()
            .grammars
            .select(&definitions);
        let mut text = String::new();
        let mut holes = Vec::new();
        let mut grammar_holes = Vec::new();
        let mut offsets = Vec::new();
        let mut parsed_offset = 0;
        let mut source_offset = start.unwrap_or(0);
        if start.is_some() {
            offsets.push((parsed_offset, source_offset));
        }
        for fragment in fragments {
            self.check(span)?;
            match fragment {
                ConcretePart::Text(raw) => {
                    let mut chars = raw.chars();
                    while let Some(ch) = chars.next() {
                        parsed_offset += 1;
                        source_offset += 1;
                        if ch == '\\' {
                            text.push(chars.next().expect("concrete escape"));
                            source_offset += 1;
                            if start.is_some() {
                                offsets.push((parsed_offset, source_offset));
                            }
                        } else {
                            text.push(ch);
                        }
                    }
                }
                ConcretePart::Hole(hole_type, name, hole_span) => {
                    let hole_type = self.concrete_type(hole_type, span)?;
                    let Type::Syntax(s) = &hole_type else {
                        unreachable!()
                    };
                    let symbol = s.symbol();
                    // Parse a regular hole as an element. The enclosing tree
                    // identifies the list or optional capture.
                    let target = iterative(&symbol)
                        .map(|(inner, _)| inner)
                        .or_else(|| {
                            parts(&symbol, "Symbol", "opt").and_then(|fields| fields.first())
                        })
                        .cloned()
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
                        let cached = self
                            .session
                            .concrete_patterns
                            .borrow()
                            .grammars
                            .extension(&definitions, &target);
                        if let Some(extended) = cached {
                            definitions = extended;
                        } else {
                            let from = definitions.clone();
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
                            self.session
                                .concrete_patterns
                                .borrow_mut()
                                .grammars
                                .extensions
                                .push((from, target.clone(), definitions.clone()));
                        }
                    }
                    // The JVM surrounds holes with NUL. Complemented classes exclude it.
                    // The marker width is visible in the parser's source ranges.
                    let symbol =
                        self.format_text_value(&hole_marker_symbol(s).symbol(), false, span)?;
                    let mut marker = format!("\0{symbol}:{}\0", holes.len());
                    while fragments
                        .iter()
                        .any(|p| matches!(p, ConcretePart::Text(t) if t.contains(&marker)))
                    {
                        marker.push('\0');
                    }
                    text.push_str(&marker);
                    parsed_offset += marker.chars().count();
                    source_offset = hole_span.end;
                    if start.is_some() {
                        offsets.push((parsed_offset, source_offset));
                    }
                    let literal = data("Symbol", "lit", vec![Value::String(marker.clone())]);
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
                        .iter()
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
                    if !matches!(fields.get(1), Some(Value::Set(_))) {
                        return Err(self.error(
                            span,
                            "UnsupportedGrammar",
                            "A syntax hole requires an ordinary choice definition.",
                        ));
                    }
                    if constructor != "choice" {
                        return Err(self.error(
                            span,
                            "UnsupportedGrammar",
                            "A syntax hole requires an ordinary choice definition.",
                        ));
                    }
                    grammar_holes.push(crate::grammar_values::GrammarHole {
                        target: target.clone(),
                        marker: marker.clone(),
                        production: production.clone(),
                    });
                    holes.push(Hole {
                        ty: hole_type,
                        name: name.to_string().into(),
                        production,
                    });
                }
            }
        }
        let symbol = syntax.symbol();
        let mut patterns = self.session.concrete_patterns.borrow_mut();
        let cache = patterns.grammars.compiled(&definitions);
        let cached = cache
            .starts
            .iter()
            .find(|(start, _, _)| start.equal(&symbol).unwrap_or(false))
            .map(|(_, position, start)| (*position, *start))
            .or_else(|| {
                // A grammar that contains the symbol has all its rules.
                cache
                    .prepared
                    .iter()
                    .enumerate()
                    .find_map(|(position, grammar)| Some((position, grammar.entry(&symbol)?)))
            });
        let (position, start_symbol) = match cached {
            Some(found) => found,
            None => {
                let grammar = crate::grammar_values::prepare(
                    &symbol,
                    &Value::Map(definitions),
                    self.interrupt,
                )
                .map_err(|m| {
                    self.error(
                        span,
                        if m == "Interrupted" || (self.interrupt)() {
                            "Interrupted"
                        } else if m == crate::grammar_values::MISSING_REGULAR_ENTRY {
                            "SyntaxError"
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
                let found = (cache.prepared.len(), grammar.start());
                cache.prepared.push(grammar);
                cache.starts.push((symbol, found.0, found.1));
                found
            }
        };
        let mut tree = cache.prepared[position]
            .parse_fragment(
                start_symbol,
                self.source.name(),
                &text,
                grammar_holes,
                self.interrupt,
            )
            .map_err(|f| self.error(span, &f.diagnostic.kind, f.diagnostic.message))?;
        if start.is_some() {
            self.locate_concrete_fragment(&mut tree, &offsets, span, 0)?;
        }
        Ok(Template { ty, tree, holes })
    }
    fn locate_concrete_fragment(
        &self,
        tree: &mut Value,
        offsets: &[(usize, usize)],
        span: Span,
        depth: usize,
    ) -> Result<(), ExecutionError> {
        self.concrete_check(depth, span)?;
        if is_layout(tree) {
            return Ok(());
        }
        let Value::Data {
            datatype,
            constructor,
            fields,
            keywords,
            ..
        } = tree
        else {
            return Ok(());
        };
        if datatype != "Tree" || constructor != "appl" {
            return Ok(());
        }
        let Some(Value::Location(location)) = keywords.get_mut("src") else {
            return Ok(());
        };
        if let Some((offset, length)) = location.offset_and_length() {
            // Import.AdjustLocations maps each start and retains the parser's length.
            let offset = offset as usize;
            let index = offsets.partition_point(|(parsed, _)| *parsed <= offset);
            let (parsed, source) = offsets[index - 1];
            let offset = i32::try_from(source + (offset - parsed)).map_err(|_| {
                self.error(span, "IllegalArgument", "The location offset is too large.")
            })?;
            **location = location
                .as_ref()
                .clone()
                .with_binary_region(offset, length, None)
                .map_err(|error| self.error(span, error.kind, error.message))?;
        }
        if let Value::List(args) = &mut fields[1] {
            for arg in args {
                self.locate_concrete_fragment(arg, offsets, span, depth + 1)?;
            }
        }
        Ok(())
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
        require!(self, "runtime", "parser", span);
        if let Some(grammar) = &self.session.concrete_patterns.borrow().bootstrap {
            self.check(span)?;
            return Ok(grammar.clone());
        }
        if STANDALONE {
            // The compiler puts this grammar in each program that can use it.
            no_evaluator();
        }
        let source = "stdlib:///lang/rascal/syntax/Rascal.rsc";
        let code = crate::standard_library::source(RASCAL_GRAMMAR)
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
        start: usize,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let template = self.concrete_template(ty, fragments, Some(start), span)?;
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
        if let Some(hole) = self.concrete_hole(tree, holes, span)? {
            return self.concrete_binding(hole, span);
        }
        let symbol = tree_symbol(tree);
        let stride = symbol.and_then(iterative).map(|(_, stride)| stride);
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
                    if let Some(stride) = stride {
                        let mut result = Vec::new();
                        let mut previous_empty = false;
                        for index in (0..args.len()).step_by(stride) {
                            self.check(span)?;
                            let element = &args[index];
                            let nested;
                            let replacements = if let Some(hole) = self
                                .marker_hole(element, holes, span)?
                                .filter(|hole| hole.is_list())
                            {
                                self.check_enclosing_symbol(symbol, hole, span)?;
                                nested = self.concrete_binding(hole, span)?;
                                let Some((_, captured)) = tree_application(&nested) else {
                                    return Err(self.error(
                                        span,
                                        "UnexpectedType",
                                        "Expected a syntax list.",
                                    ));
                                };
                                captured
                            } else {
                                nested = self.fill_concrete(element, holes, span, depth + 1)?;
                                std::slice::from_ref(&nested)
                            };
                            // Tree.List.flatten omits separators next to an empty splice.
                            if !previous_empty && !replacements.is_empty() && index > 0 {
                                for separator in &args[index + 1 - stride..index] {
                                    result.push(self.fill_concrete(
                                        separator,
                                        holes,
                                        span,
                                        depth + 1,
                                    )?);
                                }
                            }
                            for replacement in replacements {
                                self.check(span)?;
                                result.push(replacement.clone());
                            }
                            previous_empty = replacements.is_empty();
                        }
                        *args = result.into();
                    } else {
                        for arg in args {
                            *arg = self.fill_concrete(arg, holes, span, depth + 1)?;
                        }
                    }
                }
            }
        }
        Ok(tree)
    }
    fn concrete_binding(&self, hole: &Hole, span: Span) -> Result<Value, ExecutionError> {
        let binding = self.lookup(hole.name).ok_or_else(|| {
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
        Ok(binding.value.clone())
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
    fn marker_hole<'h>(
        &self,
        tree: &Value,
        holes: &'h [Hole],
        span: Span,
    ) -> Result<Option<&'h Hole>, ExecutionError> {
        if let Some((production, _)) = tree_application(tree) {
            for hole in holes {
                self.check(span)?;
                if production.equal(&hole.production).unwrap_or(false) {
                    return Ok(Some(hole));
                }
            }
        }
        Ok(None)
    }
    fn check_enclosing_symbol(
        &self,
        symbol: Option<&Value>,
        hole: &Hole,
        span: Span,
    ) -> Result<(), ExecutionError> {
        let actual = symbol.and_then(|symbol| SyntaxType::from_symbol(symbol).ok());
        if !actual.is_some_and(|actual| {
            actual.is_subtype_of(hole.syntax()) || hole.syntax().is_subtype_of(&actual)
        }) {
            return Err(self.error(
                self.trim_span(span),
                "SyntaxError",
                "The syntax hole does not match the enclosing regular symbol.",
            ));
        }
        Ok(())
    }
    fn concrete_hole<'h>(
        &self,
        tree: &Value,
        holes: &'h [Hole],
        span: Span,
    ) -> Result<Option<&'h Hole>, ExecutionError> {
        if let Some(hole) = self.marker_hole(tree, holes, span)? {
            if hole.needs_wrapper() {
                return Err(self.error(
                    self.trim_span(span),
                    "SyntaxError",
                    "This syntax hole requires an enclosing regular symbol.",
                ));
            }
            return Ok(Some(hole));
        }
        if let (Some(symbol), Some((_, [element]))) = (tree_symbol(tree), tree_application(tree)) {
            if iterative(symbol).is_some() || parts(symbol, "Symbol", "opt").is_some() {
                if let Some(hole) = self
                    .marker_hole(element, holes, span)?
                    .filter(|hole| hole.needs_wrapper())
                {
                    self.check_enclosing_symbol(Some(symbol), hole, span)?;
                    return Ok(Some(hole));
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
        let environment = self.concrete_grammar(span)?;
        let known = self
            .session
            .concrete_patterns
            .borrow()
            .entries
            .get(&PatternCache::key(&self.source, span))
            .into_iter()
            .flatten()
            .rev()
            .find(|entry| {
                Arc::ptr_eq(&entry.source, &self.source)
                    && entry.span == span
                    && entry.grammar.ptr_eq(&environment)
                    && entry.tables.are_current(self.session)
            })
            .map(|entry| (entry.pattern.clone(), entry.ty.clone()));
        if let Some(known) = known {
            return Ok(known);
        }
        let ty = self.concrete_type(ty, span)?;
        let mut same = None;
        {
            let cache = self.session.concrete_patterns.borrow();
            let site = cache.entries.get(&PatternCache::key(&self.source, span));
            let entries = site.map_or(&[][..], Vec::as_slice);
            for (index, entry) in entries.iter().enumerate().rev().filter(|(_, entry)| {
                Arc::ptr_eq(&entry.source, &self.source)
                    && entry.span == span
                    && entry.grammar.ptr_eq(&environment)
                    && entry.ty == ty
                    && entry.fragments.len() == fragments.len()
            }) {
                let matches = fragments.iter().zip(&entry.fragments).try_fold(
                    true,
                    |matches, (raw, cached)| {
                        if !matches {
                            return Ok(false);
                        }
                        self.check(span)?;
                        match (raw, cached) {
                            (ConcretePart::Text(raw), ConcretePart::Text(cached)) => {
                                Ok(raw == cached)
                            }
                            (
                                ConcretePart::Hole(raw, name, _),
                                ConcretePart::Hole(cached, old_name, _),
                            ) if name == old_name => self
                                .concrete_type(raw, span)
                                .map(|resolved| &resolved == cached),
                            _ => Ok(false),
                        }
                    },
                );
                match matches {
                    Ok(true) => {
                        self.check(span)?;
                        same = Some((index, entry.pattern.clone()));
                        break;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        if matches!(&error, ExecutionError::Diagnostic(d) if d.kind == "Interrupted")
                        {
                            return Err(error);
                        }
                        // The miss path preserves validation order.
                        break;
                    }
                }
            }
        }
        if let Some((index, pattern)) = same {
            // The next match finds the entry without the comparison.
            let mut cache = self.session.concrete_patterns.borrow_mut();
            let site = cache
                .entries
                .get_mut(&PatternCache::key(&self.source, span));
            site.unwrap()[index].tables = TypeTables::of(self.session);
            return Ok((pattern, ty));
        }
        let resolved_fragments: Result<Vec<_>, ExecutionError> = fragments
            .iter()
            .map(|part| {
                self.check(span)?;
                Ok(match part {
                    ConcretePart::Text(text) => ConcretePart::Text(text.clone()),
                    ConcretePart::Hole(ty, name, hole_span) => {
                        ConcretePart::Hole(self.concrete_type(ty, span)?, *name, *hole_span)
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
                let template = self.concrete_template(&ty, fragments, None, span)?;
                let pattern =
                    self.resolve_concrete_tree(&template.tree, &template.holes, span, 0)?;
                return Ok((pattern, template.ty));
            }
        };
        let template = self.concrete_template(&ty, &fragments, None, span)?;
        let pattern = self.resolve_concrete_tree(&template.tree, &template.holes, span, 0)?;
        self.check(span)?;
        self.session
            .concrete_patterns
            .borrow_mut()
            .insert(PatternEntry {
                tables: TypeTables::of(self.session),
                source: self.source.clone(),
                span,
                grammar: environment,
                ty: template.ty.clone(),
                fragments,
                pattern: pattern.clone(),
            });
        Ok((pattern, template.ty))
    }
    fn resolve_concrete_tree(
        &self,
        tree: &Value,
        holes: &[Hole],
        span: Span,
        depth: usize,
    ) -> Result<ResolvedPattern, ExecutionError> {
        self.concrete_check(depth, span)?;
        let kind = if let Some(hole) = self.concrete_hole(tree, holes, span)? {
            let name = (hole.name != "_").then_some(hole.name);
            if hole.is_list() {
                R::ConcreteListBind {
                    name,
                    symbol: hole.syntax().clone(),
                }
            } else {
                R::Bind {
                    name,
                    ty: Some(hole.ty.clone()),
                }
            }
        } else if let Some((production, args)) = tree_application(tree) {
            let symbol = tree_symbol(tree);
            let mut children = Vec::new();
            let list_stride = symbol.and_then(iterative).map(|(_, stride)| stride);
            if let Some(stride) = list_stride {
                for arg in args.iter().step_by(stride) {
                    if let Some(hole) = self
                        .marker_hole(arg, holes, span)?
                        .filter(|hole| hole.is_list())
                    {
                        self.check_enclosing_symbol(symbol, hole, span)?;
                        children.push(ResolvedPattern {
                            span,
                            kind: R::ConcreteListBind {
                                name: (hole.name != "_").then_some(hole.name),
                                symbol: hole.syntax().clone(),
                            }
                            .into(),
                        });
                    } else {
                        children.push(self.resolve_concrete_tree(arg, holes, span, depth + 1)?);
                    }
                }
            } else {
                for arg in args.iter().filter(|a| !is_layout(a)) {
                    children.push(self.resolve_concrete_tree(arg, holes, span, depth + 1)?);
                }
            }
            R::Concrete {
                production: production.clone(),
                children: children.into(),
                list_stride,
            }
        } else {
            R::Pin(TypedValue::plain(tree.clone()))
        };
        Ok(ResolvedPattern {
            kind: kind.into(),
            span,
        })
    }
}
