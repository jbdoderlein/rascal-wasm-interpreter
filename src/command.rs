//! Parse the supported command syntax with the shared generalized engine.

use crate::name::Ident;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};

use crate::name::Name;
use crate::shared::Shared;
use crate::{
    Associativity, Condition, Diagnostic, Grammar, GrammarBuilder, NodeId, ParseForest, Span,
    Symbol,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Type {
    Int,
    Rat,
    Real,
    DateTime,
    Loc,
    Num,
    Bool,
    Str,
    Void,
    Value,
    Node,
    List(Shared<Type>),
    Set(Shared<Type>),
    Map(Shared<Type>, Shared<Type>),
    Tuple(Shared<Vec<Type>>),
    Function(Shared<Type>, Shared<Vec<Type>>),
    Named(Name),
    Syntax(Shared<crate::grammar_values::SyntaxType>),
    Parameter(String, Shared<Type>),
    Applied(Name, Shared<Vec<Type>>),
    /// Only evaluation makes this type. A lookup shares it with each caller.
    #[serde(skip)]
    Overloaded(crate::shared::Shared<Vec<Type>>),
    Label(Shared<Type>, Name),
}
impl Type {
    pub fn name(&self) -> String {
        match self {
            Self::Int => "int".into(),
            Self::Rat => "rat".into(),
            Self::Real => "real".into(),
            Self::DateTime => "datetime".into(),
            Self::Loc => "loc".into(),
            Self::Num => "num".into(),
            Self::Bool => "bool".into(),
            Self::Str => "str".into(),
            Self::Void => "void".into(),
            Self::Value => "value".into(),
            Self::Node => "node".into(),
            Self::List(element) => match element.unlabel() {
                Self::Tuple(fields) => format!("lrel[{}]", Self::names(fields)),
                _ => format!("list[{}]", element.name()),
            },
            Self::Set(element) => match element.unlabel() {
                Self::Tuple(fields) => format!("rel[{}]", Self::names(fields)),
                _ => format!("set[{}]", element.name()),
            },
            Self::Map(key, value) => format!("map[{},{}]", key.name(), value.name()),
            Self::Tuple(fields) => format!("tuple[{}]", Self::names(fields)),
            Self::Function(result, parameters) => {
                format!("{}({})", result.name(), Self::names(parameters))
            }
            Self::Named(name) => name.to_string(),
            Self::Syntax(symbol) => symbol.name(),
            Self::Parameter(name, bound) => {
                if **bound == Self::Value {
                    format!("&{name}")
                } else {
                    format!("&{name}<:{}", bound.name())
                }
            }
            Self::Applied(name, arguments) => format!("{name}[{}]", Self::names(arguments)),
            Self::Overloaded(alternatives) => Self::names(alternatives),
            Self::Label(ty, label) => format!("{} {label}", ty.name()),
        }
    }

    fn names(types: &[Type]) -> String {
        types.iter().map(Type::name).collect::<Vec<_>>().join(",")
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
    /// The evaluator keeps the resolved form of this pattern here.
    #[serde(skip)]
    pub resolution: crate::session::PatternResolution,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum PatternKind {
    Wildcard,
    Name(Ident),
    Typed(Type, Ident),
    Guarded(Type, Box<Pattern>),
    Literal(Box<Expr>),
    Regex(String),
    Tuple(Vec<Pattern>),
    List(Vec<Pattern>),
    Set(Vec<Pattern>),
    /// Rascal.rsc Pattern.map. The pinned interpreter parses it but cannot match it.
    Map(Vec<(Pattern, Pattern)>),
    Splice(Box<Pattern>),
    Constructor(String, Vec<Pattern>, Vec<(String, Pattern)>),
    Node(Box<Pattern>, Vec<Pattern>, Vec<(String, Pattern)>),
    Becomes(Option<Type>, Ident, Box<Pattern>),
    Concrete(Type, Vec<ConcretePart>),
    Descendant(Box<Pattern>),
    Anti(Box<Pattern>),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum ConcretePart {
    Text(String),
    Hole(Type, Ident, Span),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum ExprKind {
    DateTime(String),
    Integer(String),
    Real(String),
    Rational(String),
    Boolean(bool),
    String(String),
    Interpolated(Vec<StringPart>),
    Location(Vec<LocationPart>),
    Comprehension {
        kind: CollectionKind,
        results: Vec<Expr>,
        map_value: Option<Box<Expr>>,
        clauses: Vec<Clause>,
    },
    Quantifier {
        all: bool,
        clauses: Vec<Clause>,
    },
    Reducer {
        initial: Box<Expr>,
        result: Box<Expr>,
        clauses: Vec<Clause>,
    },
    Visit {
        label: Option<Ident>,
        strategy: VisitStrategy,
        subject: Box<Expr>,
        cases: Vec<VisitCase>,
    },
    Name(Ident),
    Reify(Type),
    InlineParse(Type, Box<Expr>),
    Concrete(Type, Vec<ConcretePart>, usize),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Defined(Box<Expr>),
    Otherwise(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<CallArgument>),
    List(Vec<Expr>),
    Set(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Tuple(Vec<Expr>),
    Index(Box<Expr>, Vec<Expr>),
    Field(Box<Expr>, String),
    Has(Box<Expr>, String),
    Is(Box<Expr>, String),
    FieldUpdate(Box<Expr>, String, Box<Expr>),
    Project(Box<Expr>, Vec<FieldSelector>),
    Range(Box<Expr>, Box<Expr>),
    RangeStep(Box<Expr>, Box<Expr>, Box<Expr>),
    Splice(Box<Expr>),
    Slice {
        value: Box<Expr>,
        start: Option<Box<Expr>>,
        second: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    Statement(Box<Stmt>),
    Match(Box<Pattern>, Box<Expr>, bool),
    Enumerate(Box<Pattern>, Box<Expr>),
    Lambda {
        syntax: SyntaxHash,
        result: Type,
        parameters: Vec<Parameter>,
        keywords: Vec<KeywordParameter>,
        guard: Vec<Clause>,
        is_default: bool,
        body: Shared<Stmt>,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Parameter {
    pub pattern: Pattern,
    pub varargs: bool,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeywordParameter {
    pub ty: Type,
    pub name: Ident,
    pub default: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum CallArgument {
    Positional(Expr),
    Keyword(String, Expr),
}

#[derive(Clone, Debug, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum VisitStrategy {
    Default,
    BottomUp,
    TopDown,
    BottomUpBreak,
    TopDownBreak,
    Innermost,
    Outermost,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct VisitCase {
    pub pattern: Option<Pattern>,
    pub guard: Vec<Clause>,
    pub body: VisitCaseBody,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum VisitCaseBody {
    Rewrite(Expr),
    Action(Vec<Stmt>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SwitchCase {
    pub pattern: Option<Pattern>,
    pub guard: Vec<Clause>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum FieldSelector {
    Index(String),
    Name(String),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Clause {
    Bind {
        pattern: Pattern,
        iterable: Expr,
        span: Span,
    },
    Filter(Expr),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum CollectionKind {
    List,
    Set,
    Map,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum StringTextKind {
    Pre,
    Middle,
    Post,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum LocationPart {
    Text(String),
    Expression(Expr),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum StringPart {
    Text {
        value: String,
        indent: String,
        kind: StringTextKind,
        span: Span,
    },
    Expression(Expr),
    Template(StringTemplate),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct TemplateBody {
    pub before: Vec<Stmt>,
    pub parts: Vec<StringPart>,
    pub after: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum StringTemplate {
    If {
        clauses: Vec<Clause>,
        then_body: TemplateBody,
        else_body: Option<TemplateBody>,
    },
    For {
        clauses: Vec<Clause>,
        body: TemplateBody,
    },
    While {
        condition: Expr,
        body: TemplateBody,
    },
    DoWhile {
        body: TemplateBody,
        condition: Expr,
    },
}

/// The identity of the syntax of a function, without layout. The evaluator only
/// compares it, so the MD5 hash replaces a text that is longer than the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SyntaxHash(pub u128);

impl<T: AsRef<str>> From<T> for SyntaxHash {
    fn from(syntax: T) -> Self {
        use md5::{Digest, Md5};
        Self(u128::from_be_bytes(Md5::digest(syntax.as_ref()).into()))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum FunctionBody {
    Memoized {
        configuration: Option<Box<Expr>>,
        body: Box<FunctionBody>,
    },
    Expression(Shared<Expr>),
    #[serde(skip)]
    Constructor(std::sync::Arc<crate::value::Constructor>),
    Block(Shared<Stmt>),
    Native {
        binding: crate::standard_native::NativeBinding,
        span: Span,
    },
}
impl FunctionBody {
    pub(crate) fn span(&self) -> Span {
        match self {
            Self::Memoized { body, .. } => body.span(),
            Self::Expression(e) => e.span,
            Self::Constructor(_) => Span { start: 0, end: 0 },
            Self::Block(s) => s.span,
            Self::Native { span, .. } => *span,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Assignable {
    pub kind: AssignableKind,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum AssignableKind {
    Name(Ident),
    Index(Box<Assignable>, Expr),
    Field(Box<Assignable>, String),
    Tuple(Vec<Assignable>),
    Constructor(String, Vec<Assignable>),
    Slice {
        target: Box<Assignable>,
        start: Option<Box<Expr>>,
        second: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    Default(Box<Assignable>, Expr),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum StmtKind {
    Empty,
    Expr(Expr),
    Declare(Type, Vec<(Ident, Option<Expr>)>),
    Assign(Assignable, String, Expr),
    Block(Vec<Stmt>),
    While(Vec<Clause>, Box<Stmt>),
    Solve(Vec<(Ident, Span)>, Option<Expr>, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    If(Vec<Clause>, Box<Stmt>, Option<Box<Stmt>>),
    For {
        clauses: Vec<Clause>,
        body: Box<Stmt>,
    },
    Return(Option<Expr>),
    Throw(Expr),
    Try {
        body: Box<Stmt>,
        handlers: Vec<CatchHandler>,
        finally: Option<Box<Stmt>>,
    },
    Assert(Expr, Option<Expr>),
    Labeled(Ident, Box<Stmt>),
    Append(Option<Ident>, Box<Stmt>),
    Insert(Option<Ident>, Box<Stmt>),
    Break(Option<Ident>),
    Continue(Option<Ident>),
    Switch(Expr, Vec<SwitchCase>),
    Fail(Option<Ident>),
    LocalJavaDeclaration,
    Function {
        syntax: SyntaxHash,
        result: Type,
        name: Ident,
        parameters: Vec<Parameter>,
        keywords: Vec<KeywordParameter>,
        guard: Vec<Clause>,
        is_default: bool,
        body: FunctionBody,
        is_test: bool,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct CatchHandler {
    pub pattern: Option<Pattern>,
    pub body: Stmt,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct ConstructorField {
    pub default: Option<Expr>,
    pub ty: Type,
    pub name: String,
    pub span: Span,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Command {
    Statement(Stmt),
    Expression(Expr),
    /// Run the test function that the expression names with random arguments.
    /// Only `Session::run_property_test` makes this command.
    PropertyTest(Expr, u64),
    Import(String, Span),
    Extend(String, Span),
    Grammar {
        name: String,
        code: String,
        span: Span,
        is_start: bool,
    },
    Alias {
        parameters: Vec<Type>,
        name: String,
        ty: Type,
        span: Span,
    },
    Data {
        parameters: Vec<Type>,
        keywords: Vec<KeywordParameter>,
        name: String,
        constructors: Vec<(String, Vec<ConstructorField>)>,
        span: Span,
    },
    Function {
        syntax: SyntaxHash,
        result: Type,
        name: String,
        parameters: Vec<Parameter>,
        keywords: Vec<KeywordParameter>,
        guard: Vec<Clause>,
        is_default: bool,
        body: FunctionBody,
        property: PropertyTags,
        span: Span,
    },
}

/// The test modifier and QuickCheck tags of a function.
/// Reference: `TestEvaluator.runTests` and `QuickCheck` in the pinned Rascal source.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PropertyTags {
    pub is_test: bool,
    pub tries: Option<String>,
    pub max_depth: Option<String>,
    pub max_width: Option<String>,
    pub expected: Option<String>,
}

pub(crate) struct CommandParser {
    grammar: RascalGrammar,
    module_grammar: RascalGrammar,
    header_grammar: RascalGrammar,
    module_cache: RefCell<ModuleParseCache>,
    pub(crate) prepared: RefCell<crate::prepared::PreparedSources>,
}

// Retain one text version per URI and at most 64 sources per parser.
const MODULE_CACHE_CAPACITY: usize = 64;

#[derive(Default)]
struct ModuleParseCache {
    entries: VecDeque<ModuleCacheEntry>,
}

struct ModuleCacheEntry {
    source: String,
    text: String,
    header: Option<String>,
    module: Option<Module>,
}

impl ModuleParseCache {
    fn get(&mut self, source: &str, text: &str) -> Option<&mut ModuleCacheEntry> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.source == source)?;
        if self.entries[index].text != text {
            self.entries.remove(index);
            return None;
        }
        self.entries.get_mut(index)
    }

    fn insert(&mut self, source: &str, text: &str) -> &mut ModuleCacheEntry {
        if self.get(source, text).is_none() {
            if self.entries.len() == MODULE_CACHE_CAPACITY {
                self.entries.pop_front();
            }
            self.entries.push_back(ModuleCacheEntry {
                source: source.into(),
                text: text.into(),
                header: None,
                module: None,
            });
        }
        self.get(source, text).unwrap()
    }
}

impl CommandParser {
    pub fn new() -> Self {
        Self {
            grammar: RascalGrammar::new("Command"),
            module_grammar: RascalGrammar::new("Module"),
            header_grammar: RascalGrammar::new("ModuleHeader"),
            module_cache: RefCell::default(),
            prepared: RefCell::default(),
        }
    }
    pub fn parse(
        &self,
        source: &str,
        text: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Command, Diagnostic> {
        let forest = self
            .grammar
            .parse_with_interrupt(source, text, interrupt)
            .map_err(|error| Diagnostic {
                kind: if error.kind == crate::ParseErrorKind::Interrupted {
                    "Interrupted"
                } else if error.location.offset == text.chars().count() {
                    "IncompleteInput"
                } else {
                    "UnsupportedSyntax"
                }
                .into(),
                message: if error.kind == crate::ParseErrorKind::Interrupted {
                    "Parsing was interrupted."
                } else {
                    "The input is incomplete, invalid, or outside the supported command syntax."
                }
                .into(),
                location: error.location,
            })?;
        let reader = Reader {
            grammar: &self.grammar,
            forest: &forest,
            interrupt,
        };
        reader.check_interrupt(forest.root())?;
        let ambiguous = forest.has_ambiguity();
        reader.check_interrupt(forest.root())?;
        if ambiguous {
            return Err(Diagnostic::at(
                forest.source(),
                forest.node(forest.root()).span,
                "Ambiguity",
                "The command has more than one parse.",
            ));
        }
        let command = reader.command(forest.root())?;
        reader.check_interrupt(forest.root())?;
        Ok(command)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Module {
    pub name: String,
    pub bootstrap_parser: bool,
    pub declarations: Vec<(Command, ModuleVisibility)>,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum ModuleVisibility {
    Default,
    Public,
    Private,
}

impl CommandParser {
    /// Read the declared module name without checking the module body.
    /// Return None if the header is invalid or parsing is interrupted.
    pub(crate) fn module_header(
        &self,
        source: &str,
        code: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Option<String> {
        if interrupt() {
            return None;
        }
        if let Some(module) = self.prepared.borrow().get(source, code) {
            return Some(module.name.clone());
        }
        let cached = self
            .module_cache
            .borrow_mut()
            .get(source, code)
            .and_then(|entry| entry.header.clone());
        if let Some(name) = cached {
            return if interrupt() { None } else { Some(name) };
        }
        let grammar = &*self.header_grammar;
        let forest = grammar.parse_prefix(source, code, interrupt).ok()?;
        let reader = Reader {
            grammar,
            forest: &forest,
            interrupt,
        };
        reader.check_interrupt(forest.root()).ok()?;
        let name = reader.children(forest.root())[4];
        // A trailing colon indicates an incomplete qualified name.
        if forest.source().characters().get(reader.span(name).end) == Some(&':') {
            return None;
        }
        let result = reader.module_name(name);
        reader.check_interrupt(forest.root()).ok()?;
        self.module_cache.borrow_mut().insert(source, code).header = Some(result.clone());
        Some(result)
    }

    pub fn parse_module(
        &self,
        source: &str,
        text: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Module, Diagnostic> {
        let check_interrupt = || {
            if interrupt() {
                Err(Diagnostic::at(
                    &crate::Source::new(source, text),
                    Span { start: 0, end: 0 },
                    "Interrupted",
                    "The module is incomplete, invalid, or outside the supported module syntax.",
                ))
            } else {
                Ok(())
            }
        };
        check_interrupt()?;
        if let Some(module) = self.prepared.borrow().get(source, text) {
            return Ok(module.clone());
        }
        let cached = self
            .module_cache
            .borrow_mut()
            .get(source, text)
            .and_then(|entry| entry.module.clone());
        if let Some(module) = cached {
            check_interrupt()?;
            return Ok(module);
        }
        let grammar = &*self.module_grammar;
        let forest = grammar
            .parse_with_interrupt(source, text, interrupt)
            .map_err(|e| Diagnostic {
                kind: if e.kind == crate::ParseErrorKind::Interrupted {
                    "Interrupted"
                } else {
                    "UnsupportedSyntax"
                }
                .into(),
                message:
                    "The module is incomplete, invalid, or outside the supported module syntax."
                        .into(),
                location: e.location,
            })?;
        let r = Reader {
            grammar,
            forest: &forest,
            interrupt,
        };
        r.check_interrupt(forest.root())?;
        if forest.has_ambiguity() {
            return Err(Diagnostic::at(
                forest.source(),
                r.span(forest.root()),
                "Ambiguity",
                "The module has more than one parse.",
            ));
        }
        let c = r.children(forest.root());
        r.validate_header_tags(c[1])?;
        let name = r.module_name(c[4]);
        let items = r.items(c[5]);
        let mut declarations = Vec::new();
        let mut body = false;
        for item in items {
            r.check_interrupt(item)?;
            let children = r.children(item);
            let visibility = match r.label(item) {
                "public" => ModuleVisibility::Public,
                "private" => ModuleVisibility::Private,
                _ => ModuleVisibility::Default,
            };
            let declaration_node = *children.last().unwrap();
            let native = r.label(declaration_node) == "module_native";
            r.validate_tags_with_native(children[0], native)?;
            let mut declaration = if native {
                r.native_function(&name, declaration_node, children[0])?
            } else {
                r.command(declaration_node)?
            };
            if let Command::Function { syntax, .. } = &mut declaration {
                if r.label(children[0]) != "empty" {
                    let tags = r.callable_syntax(children[0])?;
                    *syntax = format!("tags:{tags:?}{syntax:?}").into();
                }
            }
            if let Command::Function { body, property, .. } = &mut declaration {
                r.apply_function_tags(children[0], body)?;
                let is_test = property.is_test;
                *property = r.property_tags(children[0]);
                property.is_test = is_test;
            }
            if matches!(declaration, Command::Import(..) | Command::Extend(..)) {
                if body
                    || !matches!(visibility, ModuleVisibility::Default)
                    || r.label(children[0]) != "empty"
                {
                    return Err(Diagnostic::at(
                        forest.source(),
                        r.span(item),
                        "UnsupportedSyntax",
                        "Imports require an unmodified declaration in the module header.",
                    ));
                }
            } else if !matches!(declaration, Command::Grammar { .. }) {
                // Rascal's header permits syntax definitions between imports.
                body = true;
            }
            declarations.push((declaration, visibility));
        }
        r.check_interrupt(forest.root())?;
        let module = Module {
            name,
            // Import.needBootstrapParser checks the full source, including comments.
            bootstrap_parser: text.contains("@bootstrapParser"),
            declarations,
        };
        self.module_cache.borrow_mut().insert(source, text).module = Some(module.clone());
        Ok(module)
    }
}

/// The blank class of the `newline` concrete part in Rascal.rsc.
fn is_margin_blank(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

/// `None` in a standalone program.
struct RascalGrammar(Option<Grammar>);
impl RascalGrammar {
    fn new(start: &str) -> Self {
        Self((!crate::STANDALONE).then(|| command_grammar(start)))
    }
}
impl std::ops::Deref for RascalGrammar {
    type Target = Grammar;
    fn deref(&self) -> &Grammar {
        match &self.0 {
            Some(grammar) if !crate::STANDALONE => grammar,
            _ => crate::no_evaluator(),
        }
    }
}
fn command_grammar(start: &str) -> Grammar {
    let mut b = GrammarBuilder::new();
    let names = [
        "Module",
        "ModuleHeader",
        "ModuleItems",
        "Tags",
        "LocalFunctionTags",
        "Tag",
        "TagString",
        "TagCharacters",
        "ModuleItem",
        "ModuleDeclaration",
        "ModuleStatement",
        "ModuleName",
        "BlockCommentBody",
        "Command",
        "ConcreteParts",
        "ConcretePart",
        "BindingType",
        "DeclarationType",
        "SeparatedSyntaxType",
        "TypeAlternatives",
        "SyntaxSeparator",
        "Stmt",
        "CatchesAny",
        "CatchesClosed",
        "CatchesOpen",
        "CatchAny",
        "CatchClosed",
        "CatchOpen",
        "ClosedStmt",
        "ClosedStatementOperand",
        "OpenStmt",
        "SimpleStmt",
        "ClosedIf",
        "OpenIf",
        "TerminatedExpr",
        "Block",
        "VoidBlock",
        "Stmts",
        "Expr",
        "Name",
        "Word",
        "Tail",
        "EscapedWord",
        "EscapedTail",
        "Integer",
        "Digits",
        "DigitsTail",
        "UriText",
        "UriChunks",
        "RealLiteral",
        "RationalLiteral",
        "DateTimeLiteral",
        "DatePart",
        "TimePart",
        "TimeFraction",
        "TimeFractionTail",
        "TimeZonePart",
        "OptionalTimeZone",
        "RealDigits",
        "RealDigitsTail",
        "RealFraction",
        "RealExponent",
        "RealSign",
        "RealSuffix",
        "HexDigits",
        "HexTail",
        "OctalDigits",
        "OctalTail",
        "String",
        "RawString",
        "StringLiteral",
        "RegExpLiteral",
        "RegExpChars",
        "RegExp",
        "RegExpName",
        "RegExpModifiers",
        "NamedRegExpChars",
        "NamedRegExp",
        "PreStringChars",
        "MidStringChars",
        "PostStringChars",
        "StringTail",
        "StringMiddle",
        "StringTemplate",
        "TemplateBody",
        "TemplateStats",
        "HorizontalSpace",
        "Chars",
        "W",
        "Layout",
        "Line",
        "Comment",
        "Type",
        "Types",
        "TypeList",
        "FieldType",
        "FieldTypes",
        "Params",
        "ParamList",
        "Param",
        "Args",
        "ArgList",
        "Elements",
        "ElementList",
        "Element",
        "OptionalExpr",
        "Mappings",
        "MappingList",
        "Mapping",
        "Function",
        "FunctionBody",
        "Assignable",
        "Assignables",
        "FieldSelector",
        "FieldSelectors",
        "Variables",
        "SolveNames",
        "SolveBound",
        "Variable",
        "Pattern",
        "Patterns",
        "PatternList",
        "PatternName",
        "Clauses",
        "Clause",
        "Constructors",
        "Constructor",
        "UserType",
        "CommonKeywords",
        "KeywordList",
        "KeywordParam",
        "CtorFields",
        "CtorFieldList",
        "CtorField",
        "CallArgs",
        "CallArgList",
        "CallArg",
        "PatternArgs",
        "PatternArgList",
        "PatternArg",
        "PatternMappings",
        "PatternMappingList",
        "PatternMapping",
        "Guard",
        "Cases",
        "Case",
        "Label",
        "Target",
        "LabeledBlock",
        "ClosedLoop",
        "OpenLoop",
        "Visit",
        "Strategy",
        "VisitCases",
        "VisitCase",
    ];
    let nt: BTreeMap<_, _> = names
        .iter()
        .map(|name| (*name, b.nonterminal(*name)))
        .collect();
    let n = |name| Symbol::Nonterminal(nt[name]);
    let l = |text: &str| Symbol::literal(text);
    let name_chars = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    b.production(
        nt["Word"],
        "word",
        vec![
            Symbol::CharClass(vec![('a', 'z'), ('A', 'Z'), ('_', '_')]),
            n("Tail"),
        ],
    );
    b.production(nt["Tail"], "empty", vec![]);
    b.production(
        nt["Tail"],
        "tail",
        vec![n("Tail"), Symbol::CharClass(name_chars.clone())],
    );
    let name = b.production(nt["Name"], "name", vec![n("Word"), n("W")]);
    b.condition(name, 0, Condition::NotFollow(name_chars.clone()));
    for keyword in crate::grammar_module::RASCAL_KEYWORDS.iter().copied() {
        b.condition(name, 0, Condition::Exclude(keyword.into()));
    }
    // Rascal.rsc: Name permits keywords and hyphens after an escape.
    let mut escaped_chars = name_chars.clone();
    escaped_chars.push(('-', '-'));
    b.production(
        nt["EscapedWord"],
        "escaped",
        vec![
            l("\\"),
            Symbol::CharClass(vec![('a', 'z'), ('A', 'Z'), ('_', '_')]),
            n("EscapedTail"),
        ],
    );
    b.production(nt["EscapedTail"], "empty", vec![]);
    b.production(
        nt["EscapedTail"],
        "tail",
        vec![n("EscapedTail"), Symbol::CharClass(escaped_chars.clone())],
    );
    let escaped = b.production(nt["Name"], "escaped", vec![n("EscapedWord"), n("W")]);
    b.condition(escaped, 0, Condition::NotFollow(escaped_chars));
    b.production(nt["Digits"], "zero", vec![l("0")]);
    b.production(
        nt["Digits"],
        "digits",
        vec![Symbol::CharClass(vec![('1', '9')]), n("DigitsTail")],
    );
    b.production(nt["DigitsTail"], "empty", vec![]);
    b.production(
        nt["DigitsTail"],
        "tail",
        vec![n("DigitsTail"), Symbol::CharClass(vec![('0', '9')])],
    );
    let integer = b.production(nt["Integer"], "integer", vec![n("Digits"), n("W")]);
    b.condition(integer, 0, Condition::NotFollow(vec![('0', '9')]));
    for (digits, tail, ranges) in [
        (
            "HexDigits",
            "HexTail",
            vec![('0', '9'), ('A', 'F'), ('a', 'f')],
        ),
        ("OctalDigits", "OctalTail", vec![('0', '7')]),
    ] {
        b.production(
            nt[digits],
            "digits",
            vec![Symbol::CharClass(ranges.clone()), n(tail)],
        );
        b.production(nt[tail], "empty", vec![]);
        b.production(nt[tail], "tail", vec![n(tail), Symbol::CharClass(ranges)]);
    }
    for (label, prefix, digits) in [
        ("hex", "0x", "HexDigits"),
        ("hex", "0X", "HexDigits"),
        ("octal", "0", "OctalDigits"),
    ] {
        let id = b.production(nt["Integer"], label, vec![l(prefix), n(digits), n("W")]);
        b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
    }
    b.production(
        nt["RealDigits"],
        "digits",
        vec![Symbol::CharClass(vec![('0', '9')]), n("RealDigitsTail")],
    );
    b.production(nt["RealDigitsTail"], "empty", vec![]);
    b.production(
        nt["RealDigitsTail"],
        "more",
        vec![n("RealDigitsTail"), Symbol::CharClass(vec![('0', '9')])],
    );
    b.production(nt["RealFraction"], "empty", vec![]);
    b.production(
        nt["RationalLiteral"],
        "whole",
        vec![n("RealDigits"), l("r")],
    );
    let ratio = b.production(
        nt["RationalLiteral"],
        "ratio",
        vec![
            Symbol::CharClass(vec![('1', '9')]),
            n("DigitsTail"),
            l("r"),
            n("RealDigits"),
        ],
    );
    b.condition(ratio, 3, Condition::NotFollow(name_chars.clone()));
    b.production(nt["RealFraction"], "digits", vec![n("RealDigits")]);
    b.production(nt["RealSign"], "empty", vec![]);
    for sign in ["+", "-"] {
        b.production(nt["RealSign"], "sign", vec![l(sign)]);
    }
    for e in ["e", "E"] {
        b.production(
            nt["RealExponent"],
            "exp",
            vec![l(e), n("RealSign"), n("RealDigits")],
        );
    }
    b.production(nt["RealSuffix"], "empty", vec![]);
    for suffix in ["d", "D", "f", "F"] {
        b.production(nt["RealSuffix"], "suffix", vec![l(suffix)]);
    }
    for suffix in ["d", "D", "f", "F"] {
        b.production(
            nt["RealLiteral"],
            "suffix",
            vec![n("RealDigits"), l(suffix)],
        );
    }
    b.production(
        nt["RealLiteral"],
        "exp",
        vec![n("RealDigits"), n("RealExponent"), n("RealSuffix")],
    );
    let decimal = b.production(
        nt["RealLiteral"],
        "decimal",
        vec![n("RealDigits"), l("."), n("RealFraction"), n("RealSuffix")],
    );
    b.condition(decimal, 1, Condition::NotFollow(vec![('.', '.')]));
    let exponent = b.production(
        nt["RealLiteral"],
        "decimal_exp",
        vec![
            n("RealDigits"),
            l("."),
            n("RealFraction"),
            n("RealExponent"),
            n("RealSuffix"),
        ],
    );
    b.condition(exponent, 1, Condition::NotFollow(vec![('.', '.')]));
    for (label, symbols) in [
        ("fraction", vec![l("."), n("RealDigits"), n("RealSuffix")]),
        (
            "fraction_exp",
            vec![l("."), n("RealDigits"), n("RealExponent"), n("RealSuffix")],
        ),
    ] {
        let rule = b.production(nt["RealLiteral"], label, symbols);
        b.condition(rule, 0, Condition::NotPrecede(vec![('.', '.')]));
    }
    // Rascal.rsc: ProtocolPart always ends in ://, including interpolated protocols.
    b.production(
        nt["UriText"],
        "uri",
        vec![n("UriChunks"), l("://"), n("UriChunks")],
    );
    b.production(nt["UriChunks"], "empty", vec![]);
    b.production(
        nt["UriChunks"],
        "raw",
        vec![
            n("UriChunks"),
            Symbol::CharClass(vec![
                ('\0', '\u{8}'),
                ('\u{b}', '\u{c}'),
                ('\u{e}', '\u{1f}'),
                ('!', ';'),
                ('=', '{'),
                ('}', '\u{10ffff}'),
            ]),
        ],
    );
    b.production(
        nt["UriChunks"],
        "expression",
        vec![n("UriChunks"), l("<"), n("W"), n("Expr"), l(">")],
    );
    for target in ["Expr", "Pattern"] {
        b.production(
            nt[target],
            "location",
            vec![l("|"), n("UriText"), l("|"), n("W")],
        );
    }
    // Rascal.rsc: RegExpLiteral, RegExp, NamedRegExp, and RegExpModifier.
    // Keep layout outside the literal and its names.
    let regex_literal = b.production(
        nt["RegExpLiteral"],
        "regex",
        vec![l("/"), n("RegExpChars"), l("/"), n("RegExpModifiers")],
    );
    // A comment opener belongs to layout, not to a regex literal.
    b.condition(
        regex_literal,
        0,
        Condition::NotFollow(vec![('/', '/'), ('*', '*')]),
    );
    b.production(nt["RegExpModifiers"], "empty", vec![]);
    b.production(
        nt["RegExpModifiers"],
        "more",
        vec![
            n("RegExpModifiers"),
            Symbol::CharClass(vec![('d', 'd'), ('i', 'i'), ('m', 'm'), ('s', 's')]),
        ],
    );
    let regex_name = b.production(nt["RegExpName"], "name", vec![n("Word")]);
    b.condition(regex_name, 0, Condition::NotFollow(name_chars.clone()));
    for keyword in crate::grammar_module::RASCAL_KEYWORDS.iter().copied() {
        b.condition(regex_name, 0, Condition::Exclude(keyword.into()));
    }
    let regex_escaped_name = b.production(nt["RegExpName"], "escaped", vec![n("EscapedWord")]);
    let mut regex_escaped_chars = name_chars.clone();
    regex_escaped_chars.push(('-', '-'));
    b.condition(
        regex_escaped_name,
        0,
        Condition::NotFollow(regex_escaped_chars),
    );
    for (sequence, item) in [
        ("RegExpChars", "RegExp"),
        ("NamedRegExpChars", "NamedRegExp"),
    ] {
        b.production(nt[sequence], "empty", vec![]);
        b.production(nt[sequence], "more", vec![n(sequence), n(item)]);
        b.production(
            nt[item],
            "raw",
            vec![Symbol::CharClass(vec![
                ('\0', '.'),
                ('0', ';'),
                ('=', '='),
                ('?', '['),
                (']', '\u{10ffff}'),
            ])],
        );
        b.production(
            nt[item],
            "interpolation",
            vec![l("<"), n("RegExpName"), l(">")],
        );
        b.production(
            nt[item],
            "escape",
            vec![
                l("\\"),
                Symbol::CharClass(vec![('/', '/'), ('<', '<'), ('>', '>'), ('\\', '\\')]),
            ],
        );
        let backslash = b.production(nt[item], "backslash", vec![l("\\")]);
        let mut excluded = vec![('<', '<'), ('>', '>'), ('\\', '\\')];
        if item == "RegExp" {
            excluded.push(('/', '/'));
        }
        b.condition(backslash, 0, Condition::NotFollow(excluded));
    }
    b.production(
        nt["RegExp"],
        "capture",
        vec![
            l("<"),
            n("RegExpName"),
            l(":"),
            n("NamedRegExpChars"),
            l(">"),
        ],
    );
    for target in ["Expr", "Pattern"] {
        b.production(nt[target], "regex", vec![n("RegExpLiteral"), n("W")]);
    }
    // Rascal.rsc: StringLiteral, StringTail, StringMiddle, and StringCharacter.
    b.production(nt["String"], "string", vec![n("StringLiteral"), n("W")]);
    b.production(nt["RawString"], "raw", vec![l("\""), n("Chars"), l("\"")]);
    for (name, open, close) in [
        ("PreStringChars", "\"", "<"),
        ("MidStringChars", ">", "<"),
        ("PostStringChars", ">", "\""),
    ] {
        b.production(nt[name], "chunk", vec![l(open), n("Chars"), l(close)]);
    }
    b.production(nt["StringLiteral"], "plain", vec![n("RawString")]);
    b.production(nt["StringTail"], "post", vec![n("PostStringChars")]);
    b.production(
        nt["StringMiddle"],
        "middle",
        vec![n("MidStringChars"), n("W")],
    );
    for (head, chunk, tail) in [
        ("StringLiteral", "PreStringChars", "StringTail"),
        ("StringTail", "MidStringChars", "StringTail"),
        ("StringMiddle", "MidStringChars", "StringMiddle"),
    ] {
        for (label, content) in [("expression", "Expr"), ("template", "StringTemplate")] {
            b.production(nt[head], label, vec![n(chunk), n("W"), n(content), n(tail)]);
        }
    }
    // Read content by source span. Left recursion avoids a result for every suffix.
    b.production(nt["Chars"], "empty", vec![]);
    b.production(
        nt["Chars"],
        "plain",
        vec![
            n("Chars"),
            Symbol::CharClass(vec![
                ('\0', '!'),
                ('#', '&'),
                ('(', ';'),
                ('=', '='),
                ('?', '['),
                (']', '\u{10ffff}'),
            ]),
        ],
    );
    b.production(
        nt["Chars"],
        "escape",
        vec![
            n("Chars"),
            l("\\"),
            Symbol::CharClass(vec![
                ('"', '"'),
                ('\'', '\''),
                ('<', '<'),
                ('>', '>'),
                ('\\', '\\'),
                ('b', 'b'),
                ('f', 'f'),
                ('n', 'n'),
                ('r', 'r'),
                ('t', 't'),
            ]),
        ],
    );
    let hex = || Symbol::CharClass(vec![('0', '9'), ('a', 'f'), ('A', 'F')]);
    // Rascal.rsc: UnicodeEscape restricts ASCII and UTF-32 prefixes.
    for (prefix, leading, count) in [
        ("a", vec![Symbol::CharClass(vec![('0', '7')])], 1),
        ("u", vec![], 4),
        ("U", vec![l("0"), hex()], 4),
        ("U", vec![l("10")], 4),
    ] {
        let mut symbols = vec![l("\\"), l(prefix)];
        symbols.extend(leading);
        for _ in 0..count {
            symbols.push(hex());
        }
        symbols.insert(0, n("Chars"));
        b.production(nt["Chars"], "unicode", symbols);
    }
    let horizontal = vec![
        (' ', ' '),
        ('\t', '\t'),
        ('\u{a0}', '\u{a0}'),
        ('\u{1680}', '\u{1680}'),
        ('\u{2000}', '\u{200a}'),
        ('\u{202f}', '\u{202f}'),
        ('\u{205f}', '\u{205f}'),
        ('\u{3000}', '\u{3000}'),
    ];
    b.production(nt["HorizontalSpace"], "empty", vec![]);
    b.production(
        nt["HorizontalSpace"],
        "space",
        vec![n("HorizontalSpace"), Symbol::CharClass(horizontal)],
    );
    b.production(
        nt["Chars"],
        "continuation",
        vec![n("Chars"), l("\n"), n("HorizontalSpace"), l("'")],
    );
    b.production(nt["TemplateStats"], "empty", vec![]);
    b.production(
        nt["TemplateStats"],
        "more",
        vec![n("TemplateStats"), n("Stmt")],
    );
    b.production(
        nt["TemplateBody"],
        "body",
        vec![
            l("{"),
            n("W"),
            n("TemplateStats"),
            n("StringMiddle"),
            n("TemplateStats"),
            l("}"),
            n("W"),
        ],
    );
    for (keyword, condition) in [("if", "Clauses"), ("for", "Clauses"), ("while", "Expr")] {
        let id = b.production(
            nt["StringTemplate"],
            keyword,
            vec![
                l(keyword),
                n("W"),
                l("("),
                n("W"),
                n(condition),
                l(")"),
                n("W"),
                n("TemplateBody"),
            ],
        );
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    let ifelse = b.production(
        nt["StringTemplate"],
        "ifelse",
        vec![
            l("if"),
            n("W"),
            l("("),
            n("W"),
            n("Clauses"),
            l(")"),
            n("W"),
            n("TemplateBody"),
            l("else"),
            n("W"),
            n("TemplateBody"),
        ],
    );
    b.condition(ifelse, 0, Condition::NotFollow(name_chars.clone()));
    b.condition(ifelse, 8, Condition::NotFollow(name_chars.clone()));
    let do_while = b.production(
        nt["StringTemplate"],
        "do",
        vec![
            l("do"),
            n("W"),
            n("TemplateBody"),
            l("while"),
            n("W"),
            l("("),
            n("W"),
            n("Expr"),
            l(")"),
            n("W"),
        ],
    );
    b.condition(do_while, 0, Condition::NotFollow(name_chars.clone()));
    b.condition(do_while, 3, Condition::NotFollow(name_chars.clone()));
    let end_layout = b.production(nt["W"], "layout", vec![n("Layout")]);
    let layout_whitespace = vec![(' ', ' '), ('\t', '\n'), ('\r', '\r')];
    // Rascal.rsc: layout consumes following whitespace and comment openers.
    // Header discovery can stop before an unfinished body.
    if start != "ModuleHeader" {
        b.condition(
            end_layout,
            0,
            Condition::NotFollow(layout_whitespace.clone()),
        );
    }
    b.condition(end_layout, 0, Condition::NotFollowText("//".into()));
    b.condition(end_layout, 0, Condition::NotFollowText("/*".into()));
    // Lists use left recursion, so that the parser makes one result for each
    // item and not one for each suffix.
    b.production(nt["Layout"], "empty", vec![]);
    b.production(
        nt["Layout"],
        "space",
        vec![n("Layout"), Symbol::CharClass(layout_whitespace)],
    );
    b.production(nt["Layout"], "comment", vec![n("Layout"), n("Comment")]);
    let line_chars = vec![('\0', '\t'), ('\u{b}', '\u{c}'), ('\u{e}', '\u{10ffff}')];
    b.production(nt["Line"], "empty", vec![]);
    b.production(
        nt["Line"],
        "tail",
        vec![n("Line"), Symbol::CharClass(line_chars.clone())],
    );
    let comment = b.production(nt["Comment"], "comment", vec![l("//"), n("Line")]);
    b.condition(comment, 1, Condition::NotFollow(line_chars));
    b.production(
        nt["Comment"],
        "block",
        vec![l("/*"), n("BlockCommentBody"), l("*/")],
    );
    b.production(nt["BlockCommentBody"], "empty", vec![]);
    b.production(
        nt["BlockCommentBody"],
        "char",
        vec![
            n("BlockCommentBody"),
            Symbol::CharClass(vec![('\0', ')'), ('+', '\u{10ffff}')]),
        ],
    );
    let star = b.production(
        nt["BlockCommentBody"],
        "star",
        vec![n("BlockCommentBody"), l("*")],
    );
    b.condition(star, 1, Condition::NotFollow(vec![('/', '/')]));

    let digit = Symbol::CharClass(vec![('0', '9')]);
    for dash in [false, true] {
        let mut symbols = vec![digit.clone(); 4];
        if dash {
            symbols.push(l("-"));
        }
        symbols.extend([Symbol::CharClass(vec![('0', '1')]), digit.clone()]);
        if dash {
            symbols.push(l("-"));
        }
        symbols.extend([Symbol::CharClass(vec![('0', '3')]), digit.clone()]);
        b.production(nt["DatePart"], "date", symbols);
    }
    b.production(nt["TimeFraction"], "empty", vec![]);
    b.production(
        nt["TimeFraction"],
        "fraction",
        vec![
            Symbol::CharClass(vec![('.', '.'), (',', ',')]),
            digit.clone(),
            n("TimeFractionTail"),
        ],
    );
    b.production(nt["TimeFractionTail"], "empty", vec![]);
    b.production(nt["TimeFractionTail"], "one", vec![digit.clone()]);
    b.production(
        nt["TimeFractionTail"],
        "two",
        vec![digit.clone(), digit.clone()],
    );
    for colon in [false, true] {
        let mut symbols = vec![Symbol::CharClass(vec![('0', '2')]), digit.clone()];
        if colon {
            symbols.push(l(":"));
        }
        symbols.extend([Symbol::CharClass(vec![('0', '5')]), digit.clone()]);
        if colon {
            symbols.push(l(":"));
        }
        symbols.extend([
            Symbol::CharClass(vec![('0', '5')]),
            digit.clone(),
            n("TimeFraction"),
        ]);
        b.production(nt["TimePart"], "time", symbols);
    }
    for minutes in ["none", "colon", "compact"] {
        let mut symbols = vec![
            Symbol::CharClass(vec![('+', '+'), ('-', '-')]),
            Symbol::CharClass(vec![('0', '1')]),
            digit.clone(),
        ];
        if minutes == "colon" {
            symbols.push(l(":"));
        }
        if minutes != "none" {
            symbols.extend([Symbol::CharClass(vec![('0', '5')]), digit.clone()]);
        }
        b.production(nt["TimeZonePart"], "offset", symbols);
    }
    b.production(nt["TimeZonePart"], "utc", vec![l("Z")]);
    b.production(nt["OptionalTimeZone"], "empty", vec![]);
    b.production(nt["OptionalTimeZone"], "offset", vec![n("TimeZonePart")]);
    b.production(
        nt["DateTimeLiteral"],
        "date",
        vec![l("$"), n("DatePart"), l("$")],
    );
    b.production(
        nt["DateTimeLiteral"],
        "datetime",
        vec![
            l("$"),
            n("DatePart"),
            l("T"),
            n("TimePart"),
            n("OptionalTimeZone"),
            l("$"),
        ],
    );
    b.production(
        nt["DateTimeLiteral"],
        "time",
        vec![l("$T"), n("TimePart"), n("OptionalTimeZone"), l("$")],
    );
    for kind in [
        "int", "rat", "real", "loc", "num", "bool", "str", "void", "value", "node", "datetime",
    ] {
        let id = b.production(nt["Type"], kind, vec![l(kind), n("W")]);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    // Rascal.rsc Type.bracket does not change the enclosed type.
    b.production(
        nt["Type"],
        "bracket",
        vec![l("("), n("W"), n("Type"), l(")"), n("W")],
    );
    b.production(
        nt["Type"],
        "empty_symbol",
        vec![l("("), n("W"), l(")"), n("W")],
    );
    for (op, label) in [
        ("*", "symbol_star"),
        ("+", "symbol_plus"),
        ("?", "symbol_optional"),
    ] {
        b.production(
            nt["Type"],
            label,
            vec![l("("), n("W"), n("Type"), l(op), n("W"), l(")"), n("W")],
        );
    }
    b.production(nt["TypeAlternatives"], "one", vec![n("Type")]);
    b.production(
        nt["TypeAlternatives"],
        "more",
        vec![n("Type"), l("|"), n("W"), n("TypeAlternatives")],
    );
    b.production(
        nt["Type"],
        "symbol_alternative",
        vec![
            l("("),
            n("W"),
            n("Type"),
            l("|"),
            n("W"),
            n("TypeAlternatives"),
            l(")"),
            n("W"),
        ],
    );
    b.production(nt["Type"], "named", vec![n("ModuleName")]);
    b.production(
        nt["Type"],
        "applied",
        vec![
            n("ModuleName"),
            l("["),
            n("W"),
            n("TypeList"),
            l("]"),
            n("W"),
        ],
    );
    let reified = b.production(
        nt["Type"],
        "reified",
        vec![l("type"), n("W"), l("["), n("W"), n("Type"), l("]"), n("W")],
    );
    b.condition(reified, 0, Condition::NotFollow(name_chars.clone()));
    let start_type = b.production(
        nt["Type"],
        "start_type",
        vec![
            l("start"),
            n("W"),
            l("["),
            n("W"),
            n("Type"),
            l("]"),
            n("W"),
        ],
    );
    b.condition(start_type, 0, Condition::NotFollow(name_chars.clone()));
    b.production(nt["Type"], "parameter", vec![l("&"), n("W"), n("Name")]);
    b.production(
        nt["Type"],
        "bounded",
        vec![l("&"), n("W"), n("Name"), l("<:"), n("W"), n("Type")],
    );
    b.production(nt["UserType"], "named", vec![n("Name")]);
    b.production(
        nt["UserType"],
        "applied",
        vec![n("Name"), l("["), n("W"), n("TypeList"), l("]"), n("W")],
    );
    b.production(nt["CommonKeywords"], "empty", vec![]);
    b.production(
        nt["CommonKeywords"],
        "present",
        vec![l("("), n("W"), n("KeywordList"), l(")"), n("W")],
    );
    b.production(nt["Guard"], "empty", vec![]);
    let guard = b.production(nt["Guard"], "when", vec![l("when"), n("W"), n("Clauses")]);
    b.condition(guard, 0, Condition::NotFollow(name_chars.clone()));
    for kind in ["list", "set", "map", "tuple", "rel", "lrel", "bag"] {
        let mut symbols = vec![l(kind), n("W"), l("["), n("W"), n("Type")];
        if kind == "map" {
            symbols[4] = n("FieldType");
            symbols.extend([l(","), n("W"), n("FieldType")]);
        } else if matches!(kind, "tuple" | "rel" | "lrel") {
            symbols[4] = n("FieldTypes");
        }
        symbols.extend([l("]"), n("W")]);
        let id = b.production(nt["Type"], kind, symbols);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    b.production(
        nt["Type"],
        "function",
        vec![n("Type"), l("("), n("W"), n("Types"), l(")"), n("W")],
    );
    b.production(nt["Types"], "empty", vec![]);
    b.production(nt["Types"], "types", vec![n("FieldTypes")]);
    b.production(nt["TypeList"], "one", vec![n("Type")]);
    b.production(
        nt["TypeList"],
        "more",
        vec![n("TypeList"), l(","), n("W"), n("Type")],
    );
    b.production(nt["FieldType"], "field", vec![n("Type")]);
    b.production(nt["FieldType"], "label", vec![n("Type"), n("Name")]);
    b.production(nt["FieldTypes"], "one", vec![n("FieldType")]);
    b.production(
        nt["FieldTypes"],
        "more",
        vec![n("FieldTypes"), l(","), n("W"), n("FieldType")],
    );
    let alias = b.production(
        nt["ModuleDeclaration"],
        "module_alias",
        vec![
            l("alias"),
            n("W"),
            n("UserType"),
            l("="),
            n("W"),
            n("Type"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(alias, 0, Condition::NotFollow(name_chars.clone()));
    let import = b.production(
        nt["ModuleDeclaration"],
        "module_import",
        vec![l("import"), n("W"), n("ModuleName"), l(";"), n("W")],
    );
    b.condition(import, 0, Condition::NotFollow(name_chars.clone()));
    let extend = b.production(
        nt["ModuleDeclaration"],
        "module_extend",
        vec![l("extend"), n("W"), n("ModuleName"), l(";"), n("W")],
    );
    b.condition(extend, 0, Condition::NotFollow(name_chars.clone()));
    let data = b.production(
        nt["ModuleDeclaration"],
        "module_data",
        vec![
            l("data"),
            n("W"),
            n("UserType"),
            n("CommonKeywords"),
            l("="),
            n("W"),
            n("Constructors"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(data, 0, Condition::NotFollow(name_chars.clone()));
    let data_abstract = b.production(
        nt["ModuleDeclaration"],
        "module_data_abstract",
        vec![
            l("data"),
            n("W"),
            n("UserType"),
            n("CommonKeywords"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(data_abstract, 0, Condition::NotFollow(name_chars.clone()));
    let (grammar_declaration, _) = crate::grammar_module::add_declaration_syntax(&mut b);
    let character_class = Symbol::Nonterminal(b.nonterminal("$grammarModuleClass"));
    b.production(
        nt["Type"],
        "character_class",
        vec![character_class.clone(), n("W")],
    );
    b.production(
        nt["Type"],
        "complemented_class",
        vec![l("!"), n("W"), character_class, n("W")],
    );
    let grammar_name = Symbol::Nonterminal(b.nonterminal("$grammarModuleNonterminalToken"));
    b.production(
        nt["Command"],
        "grammar",
        vec![n("W"), grammar_declaration.into()],
    );
    b.production(
        nt["ModuleDeclaration"],
        "module_grammar",
        vec![grammar_declaration.into()],
    );
    let command_expr = b.production(nt["Command"], "expr", vec![n("W"), n("Expr")]);
    let alias = b.production(
        nt["Command"],
        "alias",
        vec![
            n("W"),
            l("alias"),
            n("W"),
            n("UserType"),
            l("="),
            n("W"),
            n("Type"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(alias, 1, Condition::NotFollow(name_chars.clone()));
    b.production(nt["Command"], "stmt", vec![n("W"), n("Stmt")]);
    let import = b.production(
        nt["Command"],
        "import",
        vec![n("W"), l("import"), n("W"), n("ModuleName"), l(";"), n("W")],
    );
    b.condition(import, 1, Condition::NotFollow(name_chars.clone()));
    let data = b.production(
        nt["Command"],
        "data",
        vec![
            n("W"),
            l("data"),
            n("W"),
            n("UserType"),
            n("CommonKeywords"),
            l("="),
            n("W"),
            n("Constructors"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(data, 1, Condition::NotFollow(name_chars.clone()));
    let data_abstract = b.production(
        nt["Command"],
        "data_abstract",
        vec![
            n("W"),
            l("data"),
            n("W"),
            n("UserType"),
            n("CommonKeywords"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(data_abstract, 1, Condition::NotFollow(name_chars.clone()));
    b.production(nt["Constructors"], "one", vec![n("Constructor")]);
    b.production(
        nt["Constructors"],
        "more",
        vec![n("Constructors"), l("|"), n("W"), n("Constructor")],
    );
    b.production(
        nt["Constructor"],
        "constructor",
        vec![n("Name"), l("("), n("W"), n("CtorFields"), l(")"), n("W")],
    );
    b.production(
        nt["Function"],
        "function",
        vec![
            n("Type"),
            n("Name"),
            l("("),
            n("W"),
            n("Params"),
            l(")"),
            n("W"),
            n("FunctionBody"),
        ],
    );
    let throws = b.production(
        nt["Function"],
        "function_throws",
        vec![
            n("Type"),
            n("Name"),
            l("("),
            n("W"),
            n("Params"),
            l(")"),
            n("W"),
            l("throws"),
            n("W"),
            n("TypeList"),
            n("FunctionBody"),
        ],
    );
    b.condition(throws, 7, Condition::NotFollow(name_chars.clone()));
    b.production(
        nt["FunctionBody"],
        "expression",
        vec![l("="), n("W"), n("Expr"), n("Guard"), l(";"), n("W")],
    );
    b.production(nt["FunctionBody"], "block", vec![n("VoidBlock")]);
    // Rascal.rsc: Parameters, KeywordFormal, and Variant.
    b.production(nt["Params"], "empty", vec![]);
    b.production(nt["Params"], "params", vec![n("ParamList")]);
    b.production(nt["Params"], "keywords", vec![n("KeywordList")]);
    b.production(
        nt["Params"],
        "mixed",
        vec![n("ParamList"), l(","), n("W"), n("KeywordList")],
    );
    b.production(nt["ParamList"], "one", vec![n("Param")]);
    b.production(
        nt["ParamList"],
        "more",
        vec![n("ParamList"), l(","), n("W"), n("Param")],
    );
    b.production(nt["Param"], "param", vec![n("Pattern")]);
    b.production(nt["Param"], "varargs", vec![n("Pattern"), l("..."), n("W")]);
    b.production(nt["KeywordList"], "one", vec![n("KeywordParam")]);
    b.production(
        nt["KeywordList"],
        "more",
        vec![n("KeywordList"), l(","), n("W"), n("KeywordParam")],
    );
    b.production(
        nt["KeywordParam"],
        "keyword",
        vec![n("Type"), n("Name"), l("="), n("W"), n("Expr")],
    );
    b.production(nt["CtorFields"], "empty", vec![]);
    b.production(nt["CtorFields"], "fields", vec![n("CtorFieldList")]);
    b.production(nt["CtorFieldList"], "one", vec![n("CtorField")]);
    b.production(
        nt["CtorFieldList"],
        "more",
        vec![n("CtorFieldList"), l(","), n("W"), n("CtorField")],
    );
    b.production(nt["CtorField"], "positional", vec![n("FieldType")]);
    b.production(nt["CtorField"], "keyword", vec![n("KeywordParam")]);
    let default_function = b.production(
        nt["Function"],
        "default_function",
        vec![l("default"), n("W"), n("Function")],
    );
    b.condition(
        default_function,
        0,
        Condition::NotFollow(name_chars.clone()),
    );
    let test_function = b.production(
        nt["Function"],
        "test_function",
        vec![l("test"), n("W"), n("Function")],
    );
    b.condition(test_function, 0, Condition::NotFollow(name_chars.clone()));
    let local_function = b.production(nt["SimpleStmt"], "function", vec![n("Function")]);
    let tagged_function = b.production(
        nt["SimpleStmt"],
        "tagged_function",
        vec![n("LocalFunctionTags"), n("Function")],
    );
    let mut declarations = vec![local_function, tagged_function];
    for visibility in ["public", "private"] {
        let rule = b.production(
            nt["SimpleStmt"],
            "tagged_function",
            vec![n("Tags"), l(visibility), n("W"), n("Function")],
        );
        b.condition(rule, 1, Condition::NotFollow(name_chars.clone()));
        declarations.push(rule);
    }
    let statement_expr = b.production(nt["SimpleStmt"], "expr", vec![n("Expr"), l(";"), n("W")]);
    // Rascal.rsc: Declarator and Variable retain declaration order.
    declarations.push(b.production(
        nt["SimpleStmt"],
        "declare",
        vec![n("DeclarationType"), n("Variables"), l(";"), n("W")],
    ));
    b.production(nt["Variables"], "one", vec![n("Variable")]);
    b.production(
        nt["Variables"],
        "more",
        vec![n("Variables"), l(","), n("W"), n("Variable")],
    );
    b.production(nt["Variable"], "uninitialized", vec![n("Name")]);
    b.production(
        nt["Variable"],
        "initialized",
        vec![n("Name"), l("="), n("W"), n("Expr")],
    );
    // Rascal Statement.Assignment accepts another assignment as its statement operand.
    // The recursive right side owns the single final terminator.
    for op in ["=", "?=", "+=", "-=", "*=", "/=", "&="] {
        for target in ["SimpleStmt", "TerminatedExpr"] {
            b.production(
                nt[target],
                op,
                vec![n("Assignable"), l(op), n("W"), n("TerminatedExpr")],
            );
        }
    }
    // Rascal.rsc: Assignable requires nonempty tuple and constructor targets.
    b.production(nt["Assignable"], "name", vec![n("Name")]);
    b.production(
        nt["Assignable"],
        "field",
        vec![n("Assignable"), l("."), n("W"), n("Name")],
    );
    b.production(
        nt["Assignable"],
        "tuple",
        vec![l("<"), n("W"), n("Assignables"), l(">"), n("W")],
    );
    b.production(
        nt["Assignable"],
        "constructor",
        vec![n("Name"), l("("), n("W"), n("Assignables"), l(")"), n("W")],
    );
    b.production(nt["Assignables"], "one", vec![n("Assignable")]);
    b.production(
        nt["Assignables"],
        "more",
        vec![n("Assignables"), l(","), n("W"), n("Assignable")],
    );
    b.production(
        nt["Assignable"],
        "index",
        vec![n("Assignable"), l("["), n("W"), n("Expr"), l("]"), n("W")],
    );
    b.production(
        nt["Assignable"],
        "slice",
        vec![
            n("Assignable"),
            l("["),
            n("W"),
            n("OptionalExpr"),
            l(".."),
            n("W"),
            n("OptionalExpr"),
            l("]"),
            n("W"),
        ],
    );
    b.production(
        nt["Assignable"],
        "slice_step",
        vec![
            n("Assignable"),
            l("["),
            n("W"),
            n("OptionalExpr"),
            l(","),
            n("W"),
            n("Expr"),
            l(".."),
            n("W"),
            n("OptionalExpr"),
            l("]"),
            n("W"),
        ],
    );
    b.production(
        nt["Assignable"],
        "default",
        vec![n("Assignable"), l("?"), n("W"), n("Expr")],
    );
    b.production(nt["SimpleStmt"], "block", vec![n("Block")]);
    b.production(
        nt["Block"],
        "block",
        vec![l("{"), n("W"), n("Stmts"), l("}"), n("W")],
    );
    // Rascal.rsc: Statement.nonEmptyBlock permits a label. Expression.nonEmptyBlock does not.
    b.production(
        nt["LabeledBlock"],
        "labeled",
        vec![n("Name"), l(":"), n("W"), n("Block")],
    );
    b.production(nt["SimpleStmt"], "statement", vec![n("LabeledBlock")]);
    b.production(nt["Stmts"], "one", vec![n("Stmt")]);
    b.production(nt["SimpleStmt"], "empty", vec![l(";"), n("W")]);
    b.production(nt["Stmts"], "more", vec![n("Stmts"), n("Stmt")]);
    // Closed statements have no unmatched `if` at the end. This binds `else` to the nearest `if`.
    b.production(nt["Stmt"], "statement", vec![n("ClosedStmt")]);
    b.production(nt["Stmt"], "statement", vec![n("OpenStmt")]);
    let closed_simple = b.production(nt["ClosedStmt"], "statement", vec![n("SimpleStmt")]);
    // Rascal.rsc excludes direct declarations from return, append, and insert operands.
    let compound_operand = b.production(
        nt["ClosedStatementOperand"],
        "statement",
        vec![n("ClosedStmt")],
    );
    b.disallow_child(compound_operand, 0, closed_simple);
    let simple_operand = b.production(
        nt["ClosedStatementOperand"],
        "statement",
        vec![n("SimpleStmt")],
    );
    for declaration in declarations {
        b.disallow_child(simple_operand, 0, declaration);
    }
    b.production(nt["ClosedStmt"], "statement", vec![n("ClosedIf")]);
    b.production(nt["OpenStmt"], "statement", vec![n("OpenIf")]);
    for (catch, body) in [
        ("CatchAny", "Stmt"),
        ("CatchClosed", "ClosedStmt"),
        ("CatchOpen", "OpenStmt"),
    ] {
        for (label, pattern) in [("default", false), ("binding", true)] {
            let mut symbols = vec![l("catch"), n("W")];
            if pattern {
                symbols.push(n("Pattern"));
            }
            symbols.extend([l(":"), n("W"), n(body)]);
            let rule = b.production(nt[catch], label, symbols);
            b.condition(rule, 0, Condition::NotFollow(name_chars.clone()));
        }
    }
    for (list, last) in [
        ("CatchesAny", "CatchAny"),
        ("CatchesClosed", "CatchClosed"),
        ("CatchesOpen", "CatchOpen"),
    ] {
        b.production(nt[list], "one", vec![n(last)]);
        b.production(nt[list], "more", vec![n("CatchesAny"), n(last)]);
    }
    for (head, catches, body) in [
        ("ClosedStmt", "CatchesClosed", "ClosedStmt"),
        ("OpenStmt", "CatchesOpen", "OpenStmt"),
    ] {
        let rule = b.production(
            nt[head],
            "try",
            vec![l("try"), n("W"), n("Stmt"), n(catches)],
        );
        b.condition(rule, 0, Condition::NotFollow(name_chars.clone()));
        let rule = b.production(
            nt[head],
            "try_finally",
            vec![
                l("try"),
                n("W"),
                n("Stmt"),
                n("CatchesAny"),
                l("finally"),
                n("W"),
                n(body),
            ],
        );
        b.condition(rule, 0, Condition::NotFollow(name_chars.clone()));
        b.condition(rule, 4, Condition::NotFollow(name_chars.clone()));
    }
    let if_only = b.production(
        nt["OpenIf"],
        "if",
        vec![
            n("Label"),
            l("if"),
            n("W"),
            l("("),
            n("W"),
            n("Clauses"),
            l(")"),
            n("W"),
            n("Stmt"),
        ],
    );
    b.condition(if_only, 1, Condition::NotFollow(name_chars.clone()));
    // Rascal.rsc ifThen ends with `() !>> "else"`.
    b.condition(if_only, 8, Condition::NotFollowText("else".into()));
    for (head, alternative) in [("ClosedIf", "ClosedStmt"), ("OpenIf", "OpenStmt")] {
        let id = b.production(
            nt[head],
            "ifelse",
            vec![
                n("Label"),
                l("if"),
                n("W"),
                l("("),
                n("W"),
                n("Clauses"),
                l(")"),
                n("W"),
                n("ClosedStmt"),
                l("else"),
                n("W"),
                n(alternative),
            ],
        );
        // Rascal.rsc ifThenElse has no follow restriction on "else", so `elseif (c) s`
        // is `else if (c) s`. lang/rascal/format/Escape.rsc uses this form.
        b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
    }
    b.production(nt["Label"], "empty", vec![]);
    b.production(nt["Label"], "label", vec![n("Name"), l(":"), n("W")]);
    b.production(nt["Target"], "empty", vec![]);
    b.production(nt["Target"], "target", vec![n("Name")]);
    b.production(nt["ClosedStmt"], "statement", vec![n("ClosedLoop")]);
    b.production(nt["OpenStmt"], "statement", vec![n("OpenLoop")]);
    for (head, body) in [("ClosedLoop", "ClosedStmt"), ("OpenLoop", "OpenStmt")] {
        let solve = b.production(
            nt[head],
            "solve",
            vec![
                l("solve"),
                n("W"),
                l("("),
                n("W"),
                n("SolveNames"),
                n("SolveBound"),
                l(")"),
                n("W"),
                n(body),
            ],
        );
        b.condition(solve, 0, Condition::NotFollow(name_chars.clone()));
        for keyword in ["while", "for"] {
            let id = b.production(
                nt[head],
                keyword,
                vec![
                    n("Label"),
                    l(keyword),
                    n("W"),
                    l("("),
                    n("W"),
                    n("Clauses"),
                    l(")"),
                    n("W"),
                    n(body),
                ],
            );
            b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
        }
    }
    b.production(nt["SolveNames"], "one", vec![n("ModuleName")]);
    b.production(
        nt["SolveNames"],
        "more",
        vec![n("SolveNames"), l(","), n("W"), n("ModuleName")],
    );
    b.production(nt["SolveBound"], "empty", vec![]);
    b.production(nt["SolveBound"], "bound", vec![l(";"), n("W"), n("Expr")]);
    // The trailing while clause closes the body, including an unmatched if.
    let do_while = b.production(
        nt["ClosedLoop"],
        "do",
        vec![
            n("Label"),
            l("do"),
            n("W"),
            n("Stmt"),
            l("while"),
            n("W"),
            l("("),
            n("W"),
            n("Expr"),
            l(")"),
            n("W"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(do_while, 1, Condition::NotFollow(name_chars.clone()));
    b.condition(do_while, 4, Condition::NotFollow(name_chars.clone()));
    b.production(nt["PatternName"], "name", vec![n("Name")]);
    // Rascal.rsc: Pattern.reifiedType uses the unescaped type keyword.
    let type_pattern = b.production(
        nt["PatternName"],
        "type_constructor",
        vec![l("type"), n("W")],
    );
    b.condition(type_pattern, 0, Condition::NotFollow(name_chars.clone()));
    b.production(
        nt["PatternName"],
        "qualified_name",
        vec![n("PatternName"), l("::"), n("W"), n("Name")],
    );
    b.production(nt["Pattern"], "name", vec![n("PatternName")]);
    b.production(nt["Pattern"], "typed", vec![n("BindingType"), n("Name")]);
    b.production(
        nt["Pattern"],
        "guarded",
        vec![l("["), n("W"), n("Type"), l("]"), n("W"), n("Pattern")],
    );
    b.production(
        nt["Pattern"],
        "descendant",
        vec![l("/"), n("W"), n("Pattern")],
    );
    b.production(nt["Pattern"], "anti", vec![l("!"), n("W"), n("Pattern")]);
    b.production(nt["Pattern"], "integer", vec![n("Integer")]);
    b.production(nt["Pattern"], "real", vec![n("RealLiteral"), n("W")]);
    b.production(
        nt["Pattern"],
        "rational",
        vec![n("RationalLiteral"), n("W")],
    );
    b.production(
        nt["Pattern"],
        "negative_rational",
        vec![l("-"), n("W"), n("RationalLiteral"), n("W")],
    );
    b.production(
        nt["Pattern"],
        "datetime",
        vec![n("DateTimeLiteral"), n("W")],
    );
    b.production(
        nt["Pattern"],
        "negative_real",
        vec![l("-"), n("W"), n("RealLiteral"), n("W")],
    );
    b.production(
        nt["Pattern"],
        "negative_integer",
        vec![l("-"), n("W"), n("Integer")],
    );
    b.production(nt["Pattern"], "string", vec![n("String")]);
    for value in ["true", "false"] {
        let id = b.production(nt["Pattern"], value, vec![l(value), n("W")]);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    for (label, open, close, contents) in [
        ("list", "[", "]", "Patterns"),
        ("set", "{", "}", "Patterns"),
        ("tuple", "<", ">", "PatternList"),
    ] {
        b.production(
            nt["Pattern"],
            label,
            vec![l(open), n("W"), n(contents), l(close), n("W")],
        );
    }
    // Rascal.rsc: Pattern.map, "(" {Mapping[Pattern] ","}* ")".
    b.production(
        nt["Pattern"],
        "map",
        vec![l("("), n("W"), n("PatternMappings"), l(")"), n("W")],
    );
    b.production(nt["PatternMappings"], "empty", vec![]);
    b.production(
        nt["PatternMappings"],
        "mappings",
        vec![n("PatternMappingList")],
    );
    b.production(nt["PatternMappingList"], "one", vec![n("PatternMapping")]);
    b.production(
        nt["PatternMappingList"],
        "more",
        vec![n("PatternMappingList"), l(","), n("W"), n("PatternMapping")],
    );
    b.production(
        nt["PatternMapping"],
        "mapping",
        vec![n("Pattern"), l(":"), n("W"), n("Pattern")],
    );
    b.production(
        nt["Pattern"],
        "constructor",
        vec![
            n("PatternName"),
            l("("),
            n("W"),
            n("PatternArgs"),
            l(")"),
            n("W"),
        ],
    );
    b.production(
        nt["Pattern"],
        "node",
        vec![
            n("String"),
            l("("),
            n("W"),
            n("PatternArgs"),
            l(")"),
            n("W"),
        ],
    );
    b.production(
        nt["Pattern"],
        "named_node",
        vec![
            n("Type"),
            n("Name"),
            l("("),
            n("W"),
            n("PatternArgs"),
            l(")"),
            n("W"),
        ],
    );
    // Rascal.rsc: Pattern.variableBecomes and typedVariableBecomes.
    b.production(
        nt["Pattern"],
        "becomes",
        vec![n("Name"), l(":"), n("W"), n("Pattern")],
    );
    b.production(
        nt["Pattern"],
        "typed_becomes",
        vec![n("Type"), n("Name"), l(":"), n("W"), n("Pattern")],
    );
    b.production(nt["PatternArgs"], "empty", vec![]);
    b.production(nt["PatternArgs"], "args", vec![n("PatternArgList")]);
    b.production(nt["PatternArgList"], "one", vec![n("PatternArg")]);
    b.production(
        nt["PatternArgList"],
        "more",
        vec![n("PatternArgList"), l(","), n("W"), n("PatternArg")],
    );
    b.production(nt["PatternArg"], "positional", vec![n("Pattern")]);
    b.production(
        nt["PatternArg"],
        "keyword",
        vec![n("Name"), l("="), n("W"), n("Pattern")],
    );
    let splice = b.production(nt["Pattern"], "splice", vec![l("*"), n("W"), n("Pattern")]);
    b.disallow_child(splice, 2, splice);
    let suffix = b.production(
        nt["Pattern"],
        "suffix_splice",
        vec![n("PatternName"), l("*"), n("W")],
    );
    b.disallow_child(splice, 2, suffix);
    b.production(nt["Patterns"], "empty", vec![]);
    b.production(nt["Patterns"], "patterns", vec![n("PatternList")]);
    b.production(nt["PatternList"], "one", vec![n("Pattern")]);
    b.production(
        nt["PatternList"],
        "more",
        vec![n("PatternList"), l(","), n("W"), n("Pattern")],
    );
    b.production(nt["Clauses"], "one", vec![n("Clause")]);
    b.production(
        nt["Clauses"],
        "more",
        vec![n("Clauses"), l(","), n("W"), n("Clause")],
    );
    b.production(nt["Clause"], "filter", vec![n("Expr")]);
    // Rascal.rsc: Statement.switch, Statement.fail, and Case.
    let switch = b.production(
        nt["SimpleStmt"],
        "switch",
        vec![
            n("Label"),
            l("switch"),
            n("W"),
            l("("),
            n("W"),
            n("Expr"),
            l(")"),
            n("W"),
            l("{"),
            n("W"),
            n("Cases"),
            l("}"),
            n("W"),
        ],
    );
    b.condition(switch, 1, Condition::NotFollow(name_chars.clone()));
    b.production(nt["Cases"], "one", vec![n("Case")]);
    b.production(nt["Cases"], "more", vec![n("Cases"), n("Case")]);
    let case = b.production(
        nt["Case"],
        "case",
        vec![l("case"), n("W"), n("Pattern"), l(":"), n("W"), n("Stmt")],
    );
    b.condition(case, 0, Condition::NotFollow(name_chars.clone()));
    let default_case = b.production(
        nt["Case"],
        "default",
        vec![l("default"), n("W"), l(":"), n("W"), n("Stmt")],
    );
    b.condition(default_case, 0, Condition::NotFollow(name_chars.clone()));
    let fail = b.production(
        nt["SimpleStmt"],
        "fail",
        vec![l("fail"), n("W"), l(";"), n("W")],
    );
    b.condition(fail, 0, Condition::NotFollow(name_chars.clone()));
    let fail_label = b.production(
        nt["SimpleStmt"],
        "fail_label",
        vec![l("fail"), n("W"), n("Name"), l(";"), n("W")],
    );
    b.condition(fail_label, 0, Condition::NotFollow(name_chars.clone()));
    let throw = b.production(
        nt["SimpleStmt"],
        "throw",
        vec![l("throw"), n("W"), n("TerminatedExpr")],
    );
    b.condition(throw, 0, Condition::NotFollow(name_chars.clone()));
    for keyword in ["break", "continue"] {
        let id = b.production(
            nt["SimpleStmt"],
            keyword,
            vec![l(keyword), n("W"), n("Target"), l(";"), n("W")],
        );
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    // Rascal.rsc: DataTarget uses a colon. Its operand is one statement.
    for (head, body) in [
        ("ClosedStmt", "ClosedStatementOperand"),
        ("OpenStmt", "OpenStmt"),
    ] {
        let return_stmt = b.production(nt[head], "return", vec![l("return"), n("W"), n(body)]);
        b.condition(return_stmt, 0, Condition::NotFollow(name_chars.clone()));
        for keyword in ["append", "insert"] {
            let id = b.production(
                nt[head],
                keyword,
                vec![l(keyword), n("W"), n("Label"), n(body)],
            );
            b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
        }
    }
    for (label, message) in [("assert", false), ("assert_message", true)] {
        let mut symbols = vec![l("assert"), n("W"), n("Expr")];
        if message {
            symbols.extend([l(":"), n("W"), n("Expr")]);
        }
        symbols.extend([l(";"), n("W")]);
        let id = b.production(nt["SimpleStmt"], label, symbols);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    // Rascal.rsc: Visit, Strategy, PatternWithAction, Replacement, and Case.
    b.production(nt["Strategy"], "default", vec![]);
    for strategy in [
        "bottom-up",
        "top-down",
        "bottom-up-break",
        "top-down-break",
        "innermost",
        "outermost",
    ] {
        let id = b.production(nt["Strategy"], strategy, vec![l(strategy), n("W")]);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    let visit = b.production(
        nt["Visit"],
        "visit",
        vec![
            n("Label"),
            n("Strategy"),
            l("visit"),
            n("W"),
            l("("),
            n("W"),
            n("Expr"),
            l(")"),
            n("W"),
            l("{"),
            n("W"),
            n("VisitCases"),
            l("}"),
            n("W"),
        ],
    );
    b.condition(visit, 2, Condition::NotFollow(name_chars.clone()));
    b.production(nt["VisitCases"], "one", vec![n("VisitCase")]);
    b.production(
        nt["VisitCases"],
        "more",
        vec![n("VisitCases"), n("VisitCase")],
    );
    for (label, separator, body) in [("rewrite", "=>", "Expr"), ("action", ":", "Stmt")] {
        let mut symbols = vec![
            l("case"),
            n("W"),
            n("Pattern"),
            l(separator),
            n("W"),
            n(body),
        ];
        if label == "rewrite" {
            symbols.push(n("Guard"));
        }
        let id = b.production(nt["VisitCase"], label, symbols);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    let default = b.production(
        nt["VisitCase"],
        "default",
        vec![l("default"), n("W"), l(":"), n("W"), n("Stmt")],
    );
    b.condition(default, 0, Condition::NotFollow(name_chars.clone()));
    let visit_expr = b.production(nt["Expr"], "visit", vec![n("Visit")]);
    b.production(nt["SimpleStmt"], "visit", vec![n("Visit")]);
    b.disallow_child(command_expr, 1, visit_expr);
    b.disallow_child(statement_expr, 0, visit_expr);
    let block_expr = b.production(nt["Expr"], "statement", vec![n("Block")]);
    b.disallow_child(command_expr, 1, block_expr);
    b.disallow_child(statement_expr, 0, block_expr);
    // A statement on the assignment right side contains its own terminator.
    let terminated = b.production(
        nt["TerminatedExpr"],
        "value",
        vec![n("Expr"), l(";"), n("W")],
    );
    b.disallow_child(terminated, 0, block_expr);
    b.disallow_child(terminated, 0, visit_expr);
    b.production(nt["TerminatedExpr"], "visit", vec![n("Visit")]);
    b.production(nt["TerminatedExpr"], "statement", vec![n("ClosedLoop")]);
    b.production(nt["TerminatedExpr"], "statement", vec![n("LabeledBlock")]);
    b.production(nt["TerminatedExpr"], "statement", vec![n("Block")]);
    b.production(nt["TerminatedExpr"], "statement", vec![n("ClosedIf")]);
    for (label, symbol) in [
        ("integer", "Integer"),
        ("string", "String"),
        ("name", "Name"),
    ] {
        b.production(nt["Expr"], label, vec![n(symbol)]);
    }
    b.production(nt["Expr"], "real", vec![n("RealLiteral"), n("W")]);
    b.production(nt["Expr"], "rational", vec![n("RationalLiteral"), n("W")]);
    b.production(nt["Expr"], "datetime", vec![n("DateTimeLiteral"), n("W")]);
    b.production(nt["ConcreteParts"], "empty", vec![]);
    b.production(
        nt["ConcreteParts"],
        "more",
        vec![n("ConcreteParts"), n("ConcretePart")],
    );
    b.production(
        nt["ConcretePart"],
        "text",
        vec![Symbol::CharClass(vec![
            ('\0', ';'),
            ('=', '['),
            (']', '_'),
            ('a', '\u{10ffff}'),
        ])],
    );
    for escaped in ["<", ">", "`", "\\"] {
        b.production(nt["ConcretePart"], "escape", vec![l("\\"), l(escaped)]);
    }
    b.production(
        nt["ConcretePart"],
        "hole",
        vec![l("<"), n("W"), n("BindingType"), n("Name"), l(">")],
    );
    for target in ["BindingType", "DeclarationType"] {
        b.production(nt[target], "plain", vec![n("Type")]);
        b.production(nt[target], "separated", vec![n("SeparatedSyntaxType")]);
    }
    for (op, declaration) in [
        ("*", "decl_star"),
        ("+", "decl_plus"),
        ("?", "decl_optional"),
    ] {
        b.production(nt["BindingType"], op, vec![n("Type"), l(op), n("W")]);
        b.production(
            nt["DeclarationType"],
            declaration,
            vec![grammar_name.clone(), l(op), n("W")],
        );
    }
    b.production(nt["SyntaxSeparator"], "type", vec![n("Type")]);
    b.production(
        nt["SyntaxSeparator"],
        "literal",
        vec![n("RawString"), n("W")],
    );
    for op in ["*", "+"] {
        b.production(
            nt["SeparatedSyntaxType"],
            if op == "*" {
                "separated_star"
            } else {
                "separated_plus"
            },
            vec![
                l("{"),
                n("W"),
                n("Type"),
                n("SyntaxSeparator"),
                l("}"),
                n("W"),
                l(op),
                n("W"),
            ],
        );
    }
    for target in ["Expr", "Pattern"] {
        b.production(
            nt[target],
            "concrete",
            vec![
                l("("),
                n("W"),
                n("BindingType"),
                l(")"),
                n("W"),
                l("`"),
                n("ConcreteParts"),
                l("`"),
                n("W"),
            ],
        );
    }

    // Rascal.rsc: reifyType consumes a complete type before an expression selector.
    let reify = b.production(nt["Expr"], "reify", vec![l("#"), n("W"), n("Type")]);
    b.condition(reify, 2, Condition::NotFollow(vec![('[', '[')]));
    let type_constructor = b.production(nt["Expr"], "type_constructor", vec![l("type"), n("W")]);
    b.condition(
        type_constructor,
        0,
        Condition::NotFollow(name_chars.clone()),
    );
    b.production(
        nt["Expr"],
        "qualified_name",
        vec![n("ModuleName"), l("::"), n("W"), n("Name")],
    );
    for value in ["true", "false"] {
        let id = b.production(nt["Expr"], value, vec![l(value), n("W")]);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    b.production(
        nt["Expr"],
        "bracket",
        vec![l("("), n("W"), n("Expr"), l(")"), n("W")],
    );
    for (label, open, close, contents) in [
        ("list", "[", "]", "Elements"),
        ("set", "{", "}", "Elements"),
        ("map", "(", ")", "Mappings"),
        ("tuple", "<", ">", "ArgList"),
    ] {
        b.production(
            nt["Expr"],
            label,
            vec![l(open), n("W"), n(contents), l(close), n("W")],
        );
    }
    for (label, open, close) in [
        ("list_comprehension", "[", "]"),
        ("set_comprehension", "{", "}"),
    ] {
        b.production(
            nt["Expr"],
            label,
            vec![
                l(open),
                n("W"),
                n("ElementList"),
                l("|"),
                n("W"),
                n("Clauses"),
                l(close),
                n("W"),
            ],
        );
    }
    b.production(
        nt["Expr"],
        "map_comprehension",
        vec![
            l("("),
            n("W"),
            n("Expr"),
            l(":"),
            n("W"),
            n("Expr"),
            l("|"),
            n("W"),
            n("Clauses"),
            l(")"),
            n("W"),
        ],
    );
    b.production(
        nt["Expr"],
        "reducer",
        vec![
            l("("),
            n("W"),
            n("Expr"),
            l("|"),
            n("W"),
            n("Expr"),
            l("|"),
            n("W"),
            n("Clauses"),
            l(")"),
            n("W"),
        ],
    );
    for keyword in ["any", "all"] {
        let id = b.production(
            nt["Expr"],
            keyword,
            vec![
                l(keyword),
                n("W"),
                l("("),
                n("W"),
                n("Clauses"),
                l(")"),
                n("W"),
            ],
        );
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    let it = b.production(nt["Expr"], "it", vec![l("it"), n("W")]);
    b.condition(it, 0, Condition::NotFollow(name_chars.clone()));
    b.production(
        nt["Expr"],
        "range",
        vec![
            l("["),
            n("W"),
            n("Expr"),
            l(".."),
            n("W"),
            n("Expr"),
            l("]"),
            n("W"),
        ],
    );
    b.production(
        nt["Expr"],
        "range_step",
        vec![
            l("["),
            n("W"),
            n("Expr"),
            l(","),
            n("W"),
            n("Expr"),
            l(".."),
            n("W"),
            n("Expr"),
            l("]"),
            n("W"),
        ],
    );
    b.production(
        nt["Expr"],
        "void_lambda",
        vec![l("("), n("W"), l(")"), n("W"), n("VoidBlock")],
    );
    b.production(nt["VoidBlock"], "statement", vec![n("Block")]);
    b.production(
        nt["VoidBlock"],
        "empty_block",
        vec![l("{"), n("W"), l("}"), n("W")],
    );
    b.production(nt["Elements"], "empty", vec![]);
    b.production(nt["Elements"], "elements", vec![n("ElementList")]);
    b.production(nt["ElementList"], "one", vec![n("Element")]);
    b.production(
        nt["ElementList"],
        "more",
        vec![n("ElementList"), l(","), n("W"), n("Element")],
    );
    b.production(nt["Element"], "element", vec![n("Expr")]);
    b.production(nt["Element"], "splice", vec![l("*"), n("W"), n("Expr")]);
    b.production(
        nt["Expr"],
        "lambda",
        vec![
            n("Type"),
            l("("),
            n("W"),
            n("Params"),
            l(")"),
            n("W"),
            n("Block"),
        ],
    );
    b.production(nt["CallArgs"], "empty", vec![]);
    b.production(nt["CallArgs"], "args", vec![n("CallArgList")]);
    b.production(nt["CallArgList"], "one", vec![n("CallArg")]);
    b.production(
        nt["CallArgList"],
        "more",
        vec![n("CallArgList"), l(","), n("W"), n("CallArg")],
    );
    // Rascal.rsc KeywordArguments: OptionalComma [,\ (\t\n] << {KeywordArgument ","}+.
    // The comma before the first keyword argument is optional after a separator character.
    let keyword_without_comma = b.production(
        nt["CallArgList"],
        "more_keyword",
        vec![n("CallArgList"), n("W"), n("CallArg")],
    );
    b.condition(
        keyword_without_comma,
        2,
        Condition::Precede(vec![
            (',', ','),
            (' ', ' '),
            ('(', '('),
            ('\t', '\t'),
            ('\n', '\n'),
        ]),
    );
    b.condition(
        keyword_without_comma,
        2,
        Condition::Except("positional".into()),
    );
    b.production(nt["CallArg"], "positional", vec![n("Expr")]);
    b.production(
        nt["CallArg"],
        "keyword",
        vec![n("Name"), l("="), n("W"), n("Expr")],
    );
    b.production(nt["Args"], "empty", vec![]);
    b.production(nt["Args"], "args", vec![n("ArgList")]);
    b.production(nt["ArgList"], "one", vec![n("Expr")]);
    b.production(
        nt["ArgList"],
        "more",
        vec![n("ArgList"), l(","), n("W"), n("Expr")],
    );
    b.production(nt["Mappings"], "empty", vec![]);
    b.production(nt["Mappings"], "mappings", vec![n("MappingList")]);
    b.production(nt["MappingList"], "one", vec![n("Mapping")]);
    b.production(
        nt["MappingList"],
        "more",
        vec![n("MappingList"), l(","), n("W"), n("Mapping")],
    );
    let mapping = b.production(
        nt["Mapping"],
        "mapping",
        vec![n("Expr"), l(":"), n("W"), n("Expr")],
    );
    let call = b.production(
        nt["Expr"],
        "call",
        vec![n("Expr"), l("("), n("W"), n("CallArgs"), l(")"), n("W")],
    );
    let index = b.production(
        nt["Expr"],
        "index",
        vec![n("Expr"), l("["), n("W"), n("ArgList"), l("]"), n("W")],
    );
    let field = b.production(
        nt["Expr"],
        "field",
        vec![n("Expr"), l("."), n("W"), n("Name")],
    );
    let field_update = b.production(
        nt["Expr"],
        "field_update",
        vec![
            n("Expr"),
            l("["),
            n("W"),
            n("Name"),
            l("="),
            n("W"),
            n("Expr"),
            l("]"),
            n("W"),
        ],
    );
    let project = b.production(
        nt["Expr"],
        "project",
        vec![
            n("Expr"),
            l("<"),
            n("W"),
            n("FieldSelectors"),
            l(">"),
            n("W"),
        ],
    );
    b.production(nt["FieldSelector"], "index", vec![n("Integer")]);
    b.production(nt["FieldSelector"], "name", vec![n("Name")]);
    b.production(nt["FieldSelectors"], "one", vec![n("FieldSelector")]);
    b.production(
        nt["FieldSelectors"],
        "more",
        vec![n("FieldSelectors"), l(","), n("W"), n("FieldSelector")],
    );
    let mut selectors = vec![call, index, field, field_update, project];
    for keyword in ["has", "is"] {
        let id = b.production(
            nt["Expr"],
            keyword,
            vec![n("Expr"), l(keyword), n("W"), n("Name")],
        );
        b.condition(id, 1, Condition::NotPrecede(name_chars.clone()));
        b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
        selectors.push(id);
    }
    b.production(nt["OptionalExpr"], "empty", vec![]);
    b.production(nt["OptionalExpr"], "value", vec![n("Expr")]);
    let slice = b.production(
        nt["Expr"],
        "slice",
        vec![
            n("Expr"),
            l("["),
            n("W"),
            n("OptionalExpr"),
            l(".."),
            n("W"),
            n("OptionalExpr"),
            l("]"),
            n("W"),
        ],
    );
    let slice_step = b.production(
        nt["Expr"],
        "slice_step",
        vec![
            n("Expr"),
            l("["),
            n("W"),
            n("OptionalExpr"),
            l(","),
            n("W"),
            n("Expr"),
            l(".."),
            n("W"),
            n("OptionalExpr"),
            l("]"),
            n("W"),
        ],
    );
    // Rascal.rsc: isDefined binds below calls and selectors, above unary operators.
    let defined = b.production(nt["Expr"], "defined", vec![n("Expr"), l("?"), n("W")]);
    let mut closures = Vec::new();
    for (label, operator) in [("transitive_closure", "+"), ("reflexive_closure", "*")] {
        let id = b.production(nt["Expr"], label, vec![n("Expr"), l(operator), n("W")]);
        b.condition(id, 1, Condition::NotFollow(vec![('=', '=')]));
        closures.push(id);
    }
    for postfix in [call, index, slice, slice_step, project] {
        b.disallow_child(postfix, 0, defined);
        for &closure in &closures {
            b.disallow_child(postfix, 0, closure);
        }
    }
    let otherwise = b.production(
        nt["Expr"],
        "otherwise",
        vec![n("Expr"), l("?"), n("W"), n("Expr")],
    );
    b.associativity(Associativity::NonAssoc, &[otherwise]);
    // Rascal.rsc: Mapping excludes ifDefinedOtherwise from its key.
    b.disallow_child(mapping, 0, otherwise);
    let matches: Vec<_> = [":=", "!:=", "<-"]
        .iter()
        .map(|op| {
            b.production(
                nt["Expr"],
                *op,
                vec![n("Pattern"), l(op), n("W"), n("Expr")],
            )
        })
        .collect();
    b.associativity(Associativity::NonAssoc, &matches);
    // Match starts with Pattern. Add the right-side restrictions explicitly.
    for &parent in &matches {
        for &child in &matches {
            b.disallow_child(parent, 3, child);
        }
    }
    for &child in &matches {
        b.disallow_child(otherwise, 3, child);
    }
    selectors.extend([slice, slice_step]);
    selectors.extend(closures.iter().copied());
    let mut levels = vec![selectors];
    let mut unary = Vec::new();
    for (label, op) in [("negative", "-"), ("not", "!")] {
        let id = b.production(nt["Expr"], label, vec![l(op), n("W"), n("Expr")]);
        for &child in &matches {
            b.disallow_child(id, 2, child);
        }
        unary.push(id);
    }
    let inline = b.production(
        nt["Expr"],
        "inline_parse",
        vec![l("["), n("W"), n("Type"), l("]"), n("W"), n("Expr")],
    );
    for &child in &matches {
        b.disallow_child(inline, 5, child);
    }
    unary.push(inline);
    levels.push(vec![defined]);
    levels.push(unary);
    for (operators, assoc) in [
        (&["o"][..], Associativity::Left),
        (&["*", "join", "/", "%"][..], Associativity::Left),
        (&["&"][..], Associativity::Left),
        (&["+", "-", "<<", ">>"][..], Associativity::Left),
        (&["mod"][..], Associativity::Left),
        (&["in", "notin"][..], Associativity::NonAssoc),
        (&["<", "<=", ">", ">="][..], Associativity::NonAssoc),
        (&["==", "!="][..], Associativity::NonAssoc),
        (&["==>", "<==>"][..], Associativity::NonAssoc),
        (&["&&"][..], Associativity::Left),
        (&["||"][..], Associativity::Left),
    ] {
        if operators[0] == "==>" {
            levels.push(vec![otherwise]);
            levels.push(matches.clone());
        }
        let group: Vec<_> = operators
            .iter()
            .map(|op| {
                let id = b.production(nt["Expr"], *op, vec![n("Expr"), l(op), n("W"), n("Expr")]);
                if !matches!(*op, "==>" | "<==>" | "&&" | "||") {
                    for &child in &matches {
                        b.disallow_child(id, 3, child);
                    }
                }
                // Rascal.rsc: lessThan is "<" !>> "-".
                if *op == "<" {
                    b.condition(id, 1, Condition::NotFollow(vec![('-', '-')]));
                }
                if *op == "<<" {
                    b.condition(id, 1, Condition::NotFollow(vec![('=', '=')]));
                }
                if *op == "-" {
                    for &closure in &closures {
                        b.disallow_child(id, 0, closure);
                    }
                }
                if matches!(*op, "in" | "notin" | "mod" | "o" | "join") {
                    b.condition(id, 1, Condition::NotPrecede(name_chars.clone()));
                    b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
                }
                id
            })
            .collect();
        b.associativity(assoc, &group);
        levels.push(group);
    }
    let conditional = b.production(
        nt["Expr"],
        "conditional",
        vec![
            n("Expr"),
            l("?"),
            n("W"),
            n("Expr"),
            l(":"),
            n("W"),
            n("Expr"),
        ],
    );
    b.associativity(Associativity::Right, &[conditional]);
    levels.push(vec![conditional]);
    for (index, high) in levels.iter().enumerate() {
        for low in &levels[index + 1..] {
            for &high in high {
                for &low in low {
                    b.priority(high, low);
                }
            }
        }
    }
    b.production(
        nt["ModuleStatement"],
        "declare",
        vec![n("DeclarationType"), n("Variables"), l(";"), n("W")],
    );
    b.production(nt["ModuleStatement"], "function", vec![n("Function")]);
    let native_signature = vec![
        l("java"),
        n("W"),
        n("Type"),
        n("Name"),
        l("("),
        n("W"),
        n("Params"),
        l(")"),
        n("W"),
        l(";"),
        n("W"),
    ];
    let native = b.production(
        nt["ModuleDeclaration"],
        "module_native",
        native_signature.clone(),
    );
    b.condition(native, 0, Condition::NotFollow(name_chars.clone()));
    let mut local_signature = vec![n("Tags")];
    local_signature.extend(native_signature);
    let local = b.production(nt["SimpleStmt"], "local_java", local_signature);
    b.condition(local, 1, Condition::NotFollow(name_chars.clone()));
    b.disallow_child(simple_operand, 0, local);
    b.production(
        nt["ModuleDeclaration"],
        "module_stmt",
        vec![n("ModuleStatement")],
    );
    b.production(nt["Tags"], "empty", vec![]);
    b.production(nt["Tags"], "more", vec![n("Tag"), n("Tags")]);
    b.production(nt["LocalFunctionTags"], "more", vec![n("Tag"), n("Tags")]);
    b.production(
        nt["Tag"],
        "contents",
        vec![l("@"), n("W"), n("Name"), n("TagString"), n("W")],
    );
    let bare = b.production(nt["Tag"], "bare", vec![l("@"), n("W"), n("Name")]);
    b.condition(bare, 2, Condition::NotFollow(vec![('{', '{'), ('=', '=')]));
    b.production(
        nt["Tag"],
        "expression",
        vec![l("@"), n("W"), n("Name"), l("="), n("W"), n("Expr")],
    );
    let tag_string = b.production(
        nt["TagString"],
        "contents",
        vec![l("{"), n("TagCharacters"), l("}")],
    );
    b.condition(tag_string, 0, Condition::NotPrecede(vec![('\\', '\\')]));
    b.condition(tag_string, 2, Condition::NotPrecede(vec![('\\', '\\')]));
    b.production(nt["TagCharacters"], "empty", vec![]);
    b.production(
        nt["TagCharacters"],
        "char",
        vec![
            n("TagCharacters"),
            Symbol::CharClass(vec![('\0', 'z'), ('|', '|'), ('~', '\u{10ffff}')]),
        ],
    );
    b.production(
        nt["TagCharacters"],
        "escaped",
        vec![
            n("TagCharacters"),
            l("\\"),
            Symbol::CharClass(vec![('{', '{'), ('}', '}')]),
        ],
    );
    b.production(
        nt["TagCharacters"],
        "nested",
        vec![n("TagCharacters"), n("TagString")],
    );
    b.production(
        nt["ModuleItem"],
        "default",
        vec![n("Tags"), n("ModuleDeclaration")],
    );
    for visibility in ["public", "private"] {
        let id = b.production(
            nt["ModuleItem"],
            visibility,
            vec![n("Tags"), l(visibility), n("W"), n("ModuleDeclaration")],
        );
        b.condition(id, 1, Condition::NotFollow(name_chars.clone()));
    }
    b.production(nt["ModuleItems"], "empty", vec![]);
    b.production(
        nt["ModuleItems"],
        "more",
        vec![n("ModuleItems"), n("ModuleItem")],
    );
    b.production(nt["ModuleName"], "one", vec![n("Name")]);
    b.production(
        nt["ModuleName"],
        "more",
        vec![n("ModuleName"), l("::"), n("W"), n("Name")],
    );
    let header = b.production(
        nt["Module"],
        "module",
        vec![
            n("W"),
            n("Tags"),
            l("module"),
            n("W"),
            n("ModuleName"),
            n("ModuleItems"),
        ],
    );
    b.condition(header, 2, Condition::NotFollow(name_chars.clone()));
    let header = b.production(
        nt["ModuleHeader"],
        "header",
        vec![n("W"), n("Tags"), l("module"), n("W"), n("ModuleName")],
    );
    b.condition(header, 2, Condition::NotFollow(name_chars.clone()));
    b.build(nt[start]).expect("The command grammar is valid.")
}

struct Reader<'a> {
    grammar: &'a Grammar,
    forest: &'a ParseForest,
    interrupt: &'a dyn Fn() -> bool,
}
impl Reader<'_> {
    fn check_interrupt(&self, node: NodeId) -> Result<(), Diagnostic> {
        if (self.interrupt)() {
            Err(Diagnostic::at(
                self.forest.source(),
                self.span(node),
                "Interrupted",
                "Parsing was interrupted.",
            ))
        } else {
            Ok(())
        }
    }
    /// Retain declaration syntax for callable equality. Exclude layout and positions.
    /// Preserve literal spellings and brackets, as the reference AST does.
    fn callable_syntax(&self, root: NodeId) -> Result<SyntaxHash, Diagnostic> {
        use crate::NodeKind;
        use std::fmt::Write;
        let mut result = String::new();
        let mut pending = vec![Some(root)];
        while let Some(entry) = pending.pop() {
            let Some(node) = entry else {
                result.push(')');
                continue;
            };
            self.check_interrupt(node)?;
            match &self.forest.node(node).kind {
                NodeKind::Nonterminal {
                    symbol,
                    alternatives,
                } => {
                    let name = self.grammar.name(*symbol);
                    if name == "W" {
                        continue;
                    }
                    if name == "Name" {
                        write!(result, "N{:?}", self.name(node)).unwrap();
                        continue;
                    }
                    write!(result, "({:?}:{:?}", name, self.label(node)).unwrap();
                    pending.push(None);
                    pending.extend(alternatives[0].children.iter().rev().copied().map(Some));
                }
                NodeKind::Literal(text) => write!(result, "L{text:?}").unwrap(),
                NodeKind::Character(character) => write!(result, "C{character:?}").unwrap(),
                NodeKind::Skipped { .. } => unreachable!("Command parsing does not recover."),
            }
        }
        Ok(result.into())
    }
    fn validate_header_tags(&self, tags: NodeId) -> Result<(), Diagnostic> {
        self.validate_tags(tags, false, true)
    }
    fn validate_tags_with_native(&self, tags: NodeId, native: bool) -> Result<(), Diagnostic> {
        self.validate_tags(tags, native, false)
    }
    fn validate_tags(
        &self,
        mut tags: NodeId,
        native: bool,
        header: bool,
    ) -> Result<(), Diagnostic> {
        while self.label(tags) != "empty" {
            self.check_interrupt(tags)?;
            let children = self.children(tags);
            let tag = children[0];
            let nodes = self.children(tag);
            let name = self.name(nodes[2]);
            let expression_allowed = if header {
                name == "contributor"
                    && nodes
                        .get(5)
                        .is_some_and(|node| self.label(*node) == "location")
            } else {
                name == "memo"
            };
            let native_tag = native
                && (name == "javaClass" || name == "function")
                && self.label(tag) == "contents";
            let known = [
                "doc",
                "license",
                "contributor",
                "synopsis",
                "description",
                "benefits",
                "pitfalls",
                "exercise",
                "examples",
                "example",
                "deprecated",
                "experimental",
                "memo",
                // The test runner uses these tags. Direct calls still run the body.
                "expected",
                "issue",
                "ignore",
                "Ignore",
                "ignoreInterpreter",
                "IgnoreInterpreter",
                "ignoreCompiler",
                "IgnoreCompiler",
                "expect",
                "ignoreAnnotations",
                "tries",
                "maxDepth",
                "maxWidth",
            ]
            .contains(&name.as_str())
                || native_tag
                || (header && name == "bootstrapParser");
            if (self.label(tag) == "expression" && !expression_allowed) || !known {
                return Err(Diagnostic::at(
                    self.forest.source(),
                    self.span(tag),
                    "UnsupportedOperation",
                    format!("Tag {name:?} is outside the supported source tag subset."),
                ));
            }
            tags = children[1];
        }
        Ok(())
    }
    fn apply_function_tags(
        &self,
        mut tags: NodeId,
        body: &mut FunctionBody,
    ) -> Result<(), Diagnostic> {
        let mut memo = None;
        while self.label(tags) != "empty" {
            self.check_interrupt(tags)?;
            let items = self.children(tags);
            let tag = items[0];
            let fields = self.children(tag);
            if self.name(fields[2]) == "memo" {
                memo = Some(if self.label(tag) == "expression" {
                    Some(Box::new(self.expr(fields[5])?))
                } else {
                    None
                });
            }
            tags = items[1];
        }
        if let Some(configuration) = memo {
            *body = FunctionBody::Memoized {
                configuration,
                body: Box::new(body.clone()),
            };
        }
        Ok(())
    }
    /// Read the QuickCheck tags. `AbstractFunction.getTag` gives the text between the braces.
    fn property_tags(&self, mut tags: NodeId) -> PropertyTags {
        let mut result = PropertyTags::default();
        while self.label(tags) != "empty" {
            let items = self.children(tags);
            let tag = items[0];
            if self.label(tag) == "contents" {
                let fields = self.children(tag);
                let text = self.text(fields[3]);
                let text = Some(text[1..text.len() - 1].to_string());
                match self.name(fields[2]).as_str() {
                    "tries" => result.tries = text,
                    "maxDepth" => result.max_depth = text,
                    "maxWidth" => result.max_width = text,
                    "expected" => result.expected = text,
                    _ => {}
                }
            }
            tags = items[1];
        }
        result
    }
    fn native_function(
        &self,
        module: &str,
        node: NodeId,
        mut tags: NodeId,
    ) -> Result<Command, Diagnostic> {
        let c = self.children(node);
        let name = self.name(c[3]);
        let result = self.ty(c[2]);
        let parameters = self.parameters(c[6])?;
        let keywords = self.parameter_keywords(c[6])?;
        let mut class = None;
        while self.label(tags) != "empty" {
            self.check_interrupt(tags)?;
            let nodes = self.children(tags);
            let tag = self.children(nodes[0]);
            if self.name(tag[2]) == "javaClass" {
                if class.is_some() {
                    return Err(Diagnostic::at(
                        self.forest.source(),
                        self.span(nodes[0]),
                        "UnsupportedOperation",
                        "Repeated javaClass tags are not supported.",
                    ));
                }
                let text = self.text(tag[3]);
                class = Some(&text[1..text.len() - 1]);
            }
            tags = nodes[1];
        }
        let binding = crate::standard_native::NativeBinding::lookup(module, &name, class)
            .ok_or_else(|| {
                Diagnostic::at(
                    self.forest.source(),
                    self.span(node),
                    "UnsupportedOperation",
                    format!(
                        "No Rust binding is registered for native declaration {module}::{name}."
                    ),
                )
            })?;
        let mut names = std::collections::BTreeSet::new();
        if !binding.accepts_keywords(&keywords) || parameters.iter().any(|p|p.varargs || !matches!(&p.pattern.kind,PatternKind::Typed(_,name) if name!="_" && names.insert(*name))) {
            return Err(Diagnostic::at(self.forest.source(),self.span(node),"UnsupportedOperation","This native binding requires fixed positional parameters and its registered keyword signature."));
        }
        Ok(Command::Function {
            syntax: self.callable_syntax(node)?,
            result,
            name,
            parameters,
            keywords,
            guard: vec![],
            is_default: false,
            body: FunctionBody::Native {
                binding,
                span: self.span(node),
            },
            property: PropertyTags::default(),
            span: self.span(node),
        })
    }
    fn label(&self, node: NodeId) -> &str {
        &self
            .grammar
            .production(self.forest.node(node).alternatives()[0].production)
            .label
    }
    fn children(&self, node: NodeId) -> &[NodeId] {
        &self.forest.node(node).alternatives()[0].children
    }
    fn span(&self, node: NodeId) -> Span {
        self.forest.node(node).span
    }
    fn text(&self, node: NodeId) -> &str {
        self.forest.source().slice(self.span(node)).unwrap()
    }
    fn name(&self, node: NodeId) -> String {
        let text = self.text(self.children(node)[0]);
        text.strip_prefix('\\').unwrap_or(text).into()
    }
    fn module_name(&self, node: NodeId) -> String {
        let c = self.children(node);
        if self.label(node) == "one" {
            self.name(c[0])
        } else {
            format!("{}::{}", self.module_name(c[0]), self.name(c[3]))
        }
    }
    fn integer(&self, node: NodeId) -> String {
        let end = self.span(*self.children(node).last().unwrap()).start;
        self.forest
            .source()
            .slice(Span {
                start: self.span(node).start,
                end,
            })
            .unwrap()
            .into()
    }
    fn ty(&self, node: NodeId) -> Type {
        let c = self.children(node);
        match self.label(node) {
            "int" => Type::Int,
            "rat" => Type::Rat,
            "real" => Type::Real,
            "datetime" => Type::DateTime,
            "loc" => Type::Loc,
            "num" => Type::Num,
            "bool" => Type::Bool,
            "str" => Type::Str,
            "void" => Type::Void,
            "value" => Type::Value,
            "node" => Type::Node,
            "bracket" => self.ty(c[2]),
            "empty_symbol" => Type::Syntax(crate::grammar_values::SyntaxType::Empty.into()),
            form @ ("character_class" | "complemented_class") => {
                let (name, index) = if form == "complemented_class" {
                    ("$complemented-class", 2)
                } else {
                    ("$character-class", 0)
                };
                Type::Applied(
                    name.into(),
                    vec![Type::Named(self.text(c[index]).into())].into(),
                )
            }
            "symbol_star" | "symbol_plus" | "symbol_optional" => Type::Applied(
                match self.label(node) {
                    "symbol_star" => "$syntax*",
                    "symbol_plus" => "$syntax+",
                    _ => "$syntax?",
                }
                .into(),
                vec![self.ty(c[2])].into(),
            ),
            "symbol_alternative" => {
                let mut types = vec![self.ty(c[2])];
                let mut cursor = c[5];
                loop {
                    let parts = self.children(cursor);
                    types.push(self.ty(parts[0]));
                    if self.label(cursor) == "one" {
                        break;
                    }
                    cursor = parts[3];
                }
                Type::Applied("$syntax-alt".into(), types.into())
            }
            "named" => Type::Named(self.module_name(c[0]).into()),
            "parameter" => Type::Parameter(self.name(c[2]).into(), Shared::from(Type::Value)),
            "bounded" => Type::Parameter(self.name(c[2]).into(), Shared::from(self.ty(c[5]))),
            "applied" => {
                let mut arguments = Vec::new();
                self.types(c[3], &mut arguments);
                Type::Applied(self.module_name(c[0]).into(), arguments.into())
            }
            "reified" => Type::Applied("type".into(), vec![self.ty(c[4])].into()),
            "start_type" => Type::Applied("start".into(), vec![self.ty(c[4])].into()),
            "list" => Type::List(Shared::from(self.ty(c[4]))),
            "bag" => Type::Applied("$bag".into(), vec![self.ty(c[4])].into()),
            "set" => Type::Set(Shared::from(self.ty(c[4]))),
            "field" => self.ty(c[0]),
            "label" => Type::Label(Shared::from(self.ty(c[0])), self.name(c[1]).into()),
            "map" => Type::Map(Shared::from(self.ty(c[4])), Shared::from(self.ty(c[7]))),
            "tuple" | "rel" | "lrel" => {
                let mut fields = Vec::new();
                self.types(c[4], &mut fields);
                let tuple = Type::Tuple(fields.into());
                match self.label(node) {
                    "rel" => Type::Set(Shared::from(tuple)),
                    "lrel" => Type::List(Shared::from(tuple)),
                    _ => tuple,
                }
            }
            "function" => {
                let mut parameters = Vec::new();
                if self.label(c[3]) != "empty" {
                    self.types(self.children(c[3])[0], &mut parameters);
                }
                Type::Function(Shared::from(self.ty(c[0])), parameters.into())
            }
            _ => unreachable!(),
        }
    }
    fn binding_type(&self, node: NodeId) -> Result<Type, Diagnostic> {
        let children = self.children(node);
        match self.label(node) {
            "plain" => return Ok(self.ty(children[0])),
            "separated" => return self.binding_type(children[0]),
            kind @ ("decl_star" | "decl_plus" | "decl_optional") => {
                let name = self.text(self.children(children[0])[0]);
                let operator = match kind {
                    "decl_star" => "$syntax*",
                    "decl_plus" => "$syntax+",
                    _ => "$syntax?",
                };
                return Ok(Type::Applied(
                    operator.into(),
                    vec![Type::Named(name.into())].into(),
                ));
            }
            op @ ("*" | "+" | "?") => {
                return Ok(Type::Applied(
                    format!("$syntax{op}").into(),
                    vec![self.ty(children[0])].into(),
                ));
            }
            _ => {}
        }
        let separator_node = children[3];
        let separator_parts = self.children(separator_node);
        let separator = if self.label(separator_node) == "literal" {
            let raw = separator_parts[0];
            let base = self.decode_string_base(raw)?;
            Type::Syntax(
                crate::grammar_values::SyntaxType::Literal(self.remove_string_margins(raw, &base)?)
                    .into(),
            )
        } else {
            self.ty(separator_parts[0])
        };
        let operator = if self.label(node) == "separated_star" {
            "$syntax-seps*"
        } else {
            "$syntax-seps+"
        };
        Ok(Type::Applied(
            operator.into(),
            vec![self.ty(children[2]), separator].into(),
        ))
    }
    fn concrete_parts(&self, node: NodeId) -> Result<Vec<ConcretePart>, Diagnostic> {
        let mut pending = Vec::new();
        let mut cursor = node;
        while self.label(cursor) != "empty" {
            self.check_interrupt(cursor)?;
            let children = self.children(cursor);
            pending.push(children[1]);
            cursor = children[0];
        }
        let mut parts = Vec::new();
        for node in pending.into_iter().rev() {
            self.check_interrupt(node)?;
            let children = self.children(node);
            if self.label(node) == "hole" {
                let ty = self.binding_type(children[2])?;
                parts.push(ConcretePart::Hole(
                    ty,
                    self.name(children[3]).into(),
                    self.span(node),
                ));
            } else {
                let text = self.text(node);
                if let Some(ConcretePart::Text(previous)) = parts.last_mut() {
                    previous.push_str(text);
                } else {
                    parts.push(ConcretePart::Text(text.into()));
                }
            }
        }
        // Rascal.rsc ConcretePart: a line break is `newline`, "\n" then blanks then "'".
        // Import.java (`newline`) keeps only the "\n".
        for part in &mut parts {
            let ConcretePart::Text(text) = part else {
                continue;
            };
            let mut result = String::with_capacity(text.len());
            let mut chars = text.chars().peekable();
            while let Some(ch) = chars.next() {
                result.push(ch);
                if ch != '\n' {
                    continue;
                }
                while chars.next_if(|c| is_margin_blank(*c)).is_some() {}
                if chars.next() != Some('\'') {
                    return Err(self.syntax_error(
                        node,
                        "A line break in a concrete fragment requires a margin quote.",
                    ));
                }
            }
            *text = result;
        }
        Ok(parts)
    }
    fn types(&self, node: NodeId, result: &mut Vec<Type>) {
        let c = self.children(node);
        if self.label(node) == "more" {
            self.types(c[0], result);
            result.push(self.ty(c[3]));
        } else {
            result.push(self.ty(c[0]));
        }
    }
    fn command(&self, node: NodeId) -> Result<Command, Diagnostic> {
        self.check_interrupt(node)?;
        let mut c = self.children(node).to_vec();
        let label = self.label(node);
        if label.starts_with("module_") {
            c.insert(0, node);
        }
        Ok(match label.strip_prefix("module_").unwrap_or(label) {
            "expr" => Command::Expression(self.expr(c[1])?),
            "stmt" => {
                let statement = self.stmt(c[1])?;
                match statement.kind {
                    StmtKind::Function {
                        syntax,
                        result,
                        name,
                        parameters,
                        keywords,
                        guard,
                        is_default,
                        body,
                        is_test,
                    } => Command::Function {
                        syntax,
                        result,
                        name: name.to_string(),
                        parameters,
                        keywords,
                        guard,
                        is_default,
                        body,
                        property: PropertyTags {
                            is_test,
                            ..PropertyTags::default()
                        },
                        span: self.span(node),
                    },
                    _ => Command::Statement(statement),
                }
            }
            "grammar" => {
                let declaration = c[1];
                let children = self.children(declaration);
                let is_start = self.label(declaration) == "start";
                let name = if is_start { children[4] } else { children[2] };
                let raw_name = if self.label(name) == "plain" {
                    self.children(self.children(name)[0])[0]
                } else {
                    self.children(name)[0]
                };
                Command::Grammar {
                    name: self.text(raw_name).trim_start_matches('\\').into(),
                    code: self.text(node).into(),
                    span: self.span(node),
                    is_start,
                }
            }
            "import" => Command::Import(self.module_name(c[3]), self.span(node)),
            "extend" => Command::Extend(self.module_name(c[3]), self.span(node)),
            "alias" => Command::Alias {
                name: self.user_type(c[3]).0,
                parameters: self.user_type(c[3]).1,
                ty: self.ty(c[6]),
                span: self.span(node),
            },
            "data" => {
                let mut constructors = Vec::new();
                self.constructors(c[7], &mut constructors)?;
                Command::Data {
                    name: self.user_type(c[3]).0,
                    parameters: self.user_type(c[3]).1,
                    keywords: self.common_keywords(c[4])?,
                    constructors,
                    span: self.span(node),
                }
            }
            "data_abstract" => Command::Data {
                name: self.user_type(c[3]).0,
                parameters: self.user_type(c[3]).1,
                keywords: self.common_keywords(c[4])?,
                constructors: Vec::new(),
                span: self.span(node),
            },
            _ => unreachable!(),
        })
    }
    fn user_type(&self, node: NodeId) -> (String, Vec<Type>) {
        let c = self.children(node);
        let mut parameters = Vec::new();
        if self.label(node) == "applied" {
            self.types(c[3], &mut parameters);
        }
        (self.name(c[0]), parameters)
    }

    fn list_nodes(&self, node: NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut cursor = node;
        loop {
            let c = self.children(cursor);
            if self.label(cursor) == "more" {
                result.push(c[3]);
                cursor = c[0];
            } else if self.label(cursor) == "more_keyword" {
                result.push(c[2]);
                cursor = c[0];
            } else {
                result.push(c[0]);
                break;
            }
        }
        result.reverse();
        result
    }

    fn keywords(&self, node: NodeId) -> Result<Vec<KeywordParameter>, Diagnostic> {
        self.list_nodes(node)
            .into_iter()
            .map(|node| {
                let c = self.children(node);
                Ok(KeywordParameter {
                    ty: self.ty(c[0]),
                    name: self.name(c[1]).into(),
                    default: self.expr(c[4])?,
                    span: self.span(node),
                })
            })
            .collect()
    }

    fn common_keywords(&self, node: NodeId) -> Result<Vec<KeywordParameter>, Diagnostic> {
        if self.label(node) == "empty" {
            Ok(Vec::new())
        } else {
            self.keywords(self.children(node)[2])
        }
    }

    fn constructors(
        &self,
        node: NodeId,
        result: &mut Vec<(String, Vec<ConstructorField>)>,
    ) -> Result<(), Diagnostic> {
        for constructor in self.list_nodes(node) {
            let c = self.children(constructor);
            let mut fields = Vec::new();
            let params = c[3];
            if self.label(params) != "empty" {
                let mut has_keywords = false;
                for field in self.list_nodes(self.children(params)[0]) {
                    let f = self.children(field)[0];
                    let (ty, name, default, type_node) = if self.label(field) == "keyword" {
                        has_keywords = true;
                        let k = self.children(f);
                        (self.ty(k[0]), self.name(k[1]), Some(self.expr(k[4])?), k[0])
                    } else {
                        if has_keywords {
                            return Err(self.syntax_error(
                                field,
                                "A positional field cannot follow a keyword field.",
                            ));
                        }
                        let ty = self.ty(f);
                        let type_node = self.children(f)[0];
                        match ty {
                            Type::Label(ty, name) => {
                                (ty.into_owned(), name.into(), None, type_node)
                            }
                            ty => (ty, String::new(), None, type_node),
                        }
                    };
                    let original = self.span(type_node);
                    fields.push(ConstructorField {
                        ty,
                        name,
                        default,
                        span: Span {
                            start: original.start,
                            end: original.start + self.text(type_node).trim_end().chars().count(),
                        },
                    });
                }
            }
            result.push((self.name(c[0]), fields));
        }
        Ok(())
    }

    /// `type` is a keyword. Rascal.rsc has only `reifiedType: "type" "(" symbol "," definitions ")"`
    /// for expressions and patterns. Other uses need the escaped name `\type`.
    fn check_type_keyword(&self, callee: NodeId, reified: bool) -> Result<(), Diagnostic> {
        if !reified && self.text(callee).trim() == "type" {
            return Err(self.syntax_error(
                callee,
                "The keyword type needs two arguments: type(symbol, definitions). Use \\type as a name.",
            ));
        }
        Ok(())
    }
    fn syntax_error(&self, node: NodeId, message: &str) -> Diagnostic {
        Diagnostic::at(
            self.forest.source(),
            self.span(node),
            "SyntaxError",
            message,
        )
    }

    fn parameters(&self, node: NodeId) -> Result<Vec<Parameter>, Diagnostic> {
        if matches!(self.label(node), "empty" | "keywords") {
            return Ok(Vec::new());
        }
        let nodes = self.list_nodes(self.children(node)[0]);
        let mut parameters = Vec::new();
        for (index, param) in nodes.iter().copied().enumerate() {
            let varargs = self.label(param) == "varargs";
            if varargs && index + 1 != nodes.len() {
                return Err(self.syntax_error(
                    param,
                    "The variable argument parameter must be the last positional parameter.",
                ));
            }
            parameters.push(Parameter {
                pattern: self.pattern(self.children(param)[0])?,
                varargs,
                span: self.span(param),
            });
        }
        Ok(parameters)
    }

    fn parameter_keywords(&self, node: NodeId) -> Result<Vec<KeywordParameter>, Diagnostic> {
        let c = self.children(node);
        match self.label(node) {
            "keywords" => self.keywords(c[0]),
            "mixed" => self.keywords(c[3]),
            _ => Ok(Vec::new()),
        }
    }

    fn guard(&self, node: NodeId) -> Result<Vec<Clause>, Diagnostic> {
        if self.label(node) == "empty" {
            Ok(Vec::new())
        } else {
            self.clauses(self.children(node)[2])
        }
    }

    fn function_body(&self, node: NodeId) -> Result<FunctionBody, Diagnostic> {
        let c = self.children(node);
        Ok(match self.label(node) {
            "expression" => FunctionBody::Expression(self.expr(c[2])?.into()),
            "block" => FunctionBody::Block(self.stmt(c[0])?.into()),
            _ => unreachable!(),
        })
    }
    fn args(&self, node: NodeId, result: &mut Vec<Expr>) -> Result<(), Diagnostic> {
        let c = self.children(node);
        if self.label(node) == "more" {
            self.args(c[0], result)?;
            result.push(self.expr(c[3])?);
        } else {
            result.push(self.expr(c[0])?);
        }
        Ok(())
    }
    fn arguments(&self, node: NodeId) -> Result<Vec<CallArgument>, Diagnostic> {
        if self.label(node) == "empty" {
            return Ok(Vec::new());
        }
        let mut result = Vec::new();
        let mut has_keywords = false;
        for arg in self.list_nodes(self.children(node)[0]) {
            let c = self.children(arg);
            if self.label(arg) == "keyword" {
                has_keywords = true;
                result.push(CallArgument::Keyword(self.name(c[0]), self.expr(c[3])?));
            } else {
                if has_keywords {
                    return Err(self.syntax_error(
                        arg,
                        "A positional argument cannot follow a keyword argument.",
                    ));
                }
                result.push(CallArgument::Positional(self.expr(c[0])?));
            }
        }
        Ok(result)
    }
    fn mappings(&self, node: NodeId, result: &mut Vec<(Expr, Expr)>) -> Result<(), Diagnostic> {
        let c = self.children(node);
        let mapping = if self.label(node) == "more" {
            self.mappings(c[0], result)?;
            c[3]
        } else {
            c[0]
        };
        let c = self.children(mapping);
        result.push((self.expr(c[0])?, self.expr(c[3])?));
        Ok(())
    }
    fn elements(&self, node: NodeId, result: &mut Vec<Expr>) -> Result<(), Diagnostic> {
        let c = self.children(node);
        let element = if self.label(node) == "more" {
            self.elements(c[0], result)?;
            c[3]
        } else {
            c[0]
        };
        let c = self.children(element);
        result.push(if self.label(element) == "splice" {
            Expr {
                kind: ExprKind::Splice(Box::new(self.expr(c[2])?)),
                span: self.span(element),
            }
        } else {
            self.expr(c[0])?
        });
        Ok(())
    }
    fn collection_elements(&self, node: NodeId) -> Result<Vec<Expr>, Diagnostic> {
        let mut result = Vec::new();
        if self.label(node) != "empty" {
            self.elements(self.children(node)[0], &mut result)?;
        }
        Ok(result)
    }
    fn optional_expr(&self, node: NodeId) -> Result<Option<Box<Expr>>, Diagnostic> {
        if self.label(node) == "empty" {
            Ok(None)
        } else {
            Ok(Some(Box::new(self.expr(self.children(node)[0])?)))
        }
    }
    fn terminated_expr(&self, node: NodeId) -> Result<Expr, Diagnostic> {
        match self.label(node) {
            "value" => self.expr(self.children(node)[0]),
            "statement" | "visit" => self.expr(node),
            _ => Ok(Expr {
                kind: ExprKind::Statement(Box::new(self.stmt(node)?)),
                span: self.span(node),
            }),
        }
    }
    fn clauses(&self, node: NodeId) -> Result<Vec<Clause>, Diagnostic> {
        let c = self.children(node);
        let (mut clauses, clause) = if self.label(node) == "more" {
            (self.clauses(c[0])?, c[3])
        } else {
            (Vec::new(), c[0])
        };
        let content = self.children(clause)[0];
        let expression = self.expr(content)?;
        clauses.push(
            if let ExprKind::Enumerate(pattern, iterable) = expression.kind {
                Clause::Bind {
                    pattern: *pattern,
                    iterable: *iterable,
                    span: expression.span,
                }
            } else {
                Clause::Filter(expression)
            },
        );
        Ok(clauses)
    }
    fn pattern_name(&self, node: NodeId) -> String {
        let c = self.children(node);
        if self.label(node) == "type_constructor" {
            "type".into()
        } else if self.label(node) == "qualified_name" {
            format!("{}::{}", self.pattern_name(c[0]), self.name(c[3]))
        } else {
            self.name(c[0])
        }
    }
    fn patterns(&self, node: NodeId) -> Result<Vec<Pattern>, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        match self.label(node) {
            "empty" => Ok(Vec::new()),
            "patterns" => self.patterns(c[0]),
            "one" => Ok(vec![self.pattern(c[0])?]),
            "more" => {
                let mut patterns = self.patterns(c[0])?;
                patterns.push(self.pattern(c[3])?);
                Ok(patterns)
            }
            _ => unreachable!(),
        }
    }
    fn pattern_mappings(&self, node: NodeId) -> Result<Vec<(Pattern, Pattern)>, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        match self.label(node) {
            "empty" => Ok(Vec::new()),
            "mappings" => self.pattern_mappings(c[0]),
            "one" => {
                let m = self.children(c[0]);
                Ok(vec![(self.pattern(m[0])?, self.pattern(m[3])?)])
            }
            "more" => {
                let mut mappings = self.pattern_mappings(c[0])?;
                let m = self.children(c[3]);
                mappings.push((self.pattern(m[0])?, self.pattern(m[3])?));
                Ok(mappings)
            }
            _ => unreachable!(),
        }
    }
    fn pattern(&self, node: NodeId) -> Result<Pattern, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        let span = self.span(node);
        let name_kind = |name: String| {
            if name == "_" {
                PatternKind::Wildcard
            } else {
                PatternKind::Name(name.into())
            }
        };
        let kind = match self.label(node) {
            "concrete" => {
                PatternKind::Concrete(self.binding_type(c[2])?, self.concrete_parts(c[6])?)
            }
            "descendant" => PatternKind::Descendant(Box::new(self.pattern(c[2])?)),
            "anti" => PatternKind::Anti(Box::new(self.pattern(c[2])?)),
            "name" => name_kind(self.pattern_name(c[0])),
            "regex" => PatternKind::Regex(self.text(c[0]).into()),
            "typed" => PatternKind::Typed(self.binding_type(c[0])?, self.name(c[1]).into()),
            "guarded" => PatternKind::Guarded(self.ty(c[2]), Box::new(self.pattern(c[5])?)),
            "integer" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Integer(self.integer(c[0])),
                span,
            })),
            "location" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Location(self.location_parts(c[1])?),
                span,
            })),
            "datetime" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::DateTime(self.text(c[0]).into()),
                span: self.span(node),
            })),
            "real" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Real(self.text(c[0]).into()),
                span,
            })),
            "rational" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Rational(self.text(c[0]).into()),
                span,
            })),
            "negative_rational" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Unary(
                    "-".into(),
                    Box::new(Expr {
                        kind: ExprKind::Rational(self.text(c[2]).into()),
                        span: self.span(c[2]),
                    }),
                ),
                span,
            })),
            "negative_real" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Unary(
                    "-".into(),
                    Box::new(Expr {
                        kind: ExprKind::Real(self.text(c[2]).into()),
                        span: self.span(c[2]),
                    }),
                ),
                span,
            })),
            "negative_integer" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Unary(
                    "-".into(),
                    Box::new(Expr {
                        kind: ExprKind::Integer(self.integer(c[2])),
                        span: self.span(c[2]),
                    }),
                ),
                span,
            })),
            "true" | "false" => PatternKind::Literal(Box::new(Expr {
                kind: ExprKind::Boolean(self.label(node) == "true"),
                span,
            })),
            "string" => PatternKind::Literal(Box::new(Expr {
                kind: self.string_literal_kind(c[0])?,
                span,
            })),
            "tuple" => PatternKind::Tuple(self.patterns(c[2])?),
            "list" => PatternKind::List(self.patterns(c[2])?),
            "set" => PatternKind::Set(self.patterns(c[2])?),
            "map" => PatternKind::Map(self.pattern_mappings(c[2])?),
            "constructor" | "node" | "named_node" => {
                let mut positional = Vec::new();
                let mut keywords = Vec::new();
                let args = if self.label(node) == "named_node" {
                    c[4]
                } else {
                    c[3]
                };
                if self.label(args) != "empty" {
                    for arg in self.list_nodes(self.children(args)[0]) {
                        let a = self.children(arg);
                        if self.label(arg) == "keyword" {
                            keywords.push((self.name(a[0]), self.pattern(a[3])?));
                        } else {
                            if !keywords.is_empty() {
                                return Err(self.syntax_error(
                                    arg,
                                    "A positional pattern cannot follow a keyword pattern.",
                                ));
                            }
                            positional.push(self.pattern(a[0])?);
                        }
                    }
                }
                if self.label(node) == "constructor" {
                    self.check_type_keyword(c[0], positional.len() == 2 && keywords.is_empty())?;
                }
                if self.label(node) == "node" {
                    let name = Pattern {
                        kind: PatternKind::Literal(Box::new(Expr {
                            kind: self.string_literal_kind(c[0])?,
                            span: self.span(c[0]),
                        })),
                        span: self.span(c[0]),
                        resolution: Default::default(),
                    };
                    PatternKind::Node(Box::new(name), positional, keywords)
                } else if self.label(node) == "named_node" {
                    PatternKind::Node(
                        Box::new(Pattern {
                            kind: PatternKind::Typed(self.ty(c[0]), self.name(c[1]).into()),
                            span: Span {
                                start: self.span(c[0]).start,
                                end: self.span(c[1]).end,
                            },
                            resolution: Default::default(),
                        }),
                        positional,
                        keywords,
                    )
                } else {
                    PatternKind::Constructor(self.pattern_name(c[0]), positional, keywords)
                }
            }
            "becomes" => {
                PatternKind::Becomes(None, self.name(c[0]).into(), Box::new(self.pattern(c[3])?))
            }
            "typed_becomes" => PatternKind::Becomes(
                Some(self.ty(c[0])),
                self.name(c[1]).into(),
                Box::new(self.pattern(c[4])?),
            ),
            "splice" => PatternKind::Splice(Box::new(self.pattern(c[2])?)),
            "suffix_splice" => PatternKind::Splice(Box::new(Pattern {
                kind: name_kind(self.pattern_name(c[0])),
                span: self.span(c[0]),
                resolution: Default::default(),
            })),
            _ => unreachable!(),
        };
        Ok(Pattern {
            kind,
            span,
            resolution: Default::default(),
        })
    }
    fn location_parts(&self, node: NodeId) -> Result<Vec<LocationPart>, Diagnostic> {
        let c = self.children(node);
        let mut reversed = Vec::new();
        for (index, mut node) in [c[2], c[0]].into_iter().enumerate() {
            if index == 1 {
                reversed.push(LocationPart::Text("://".into()));
            }
            while self.label(node) != "empty" {
                self.check_interrupt(node)?;
                let c = self.children(node);
                reversed.push(if self.label(node) == "raw" {
                    LocationPart::Text(self.text(c[1]).into())
                } else {
                    LocationPart::Expression(self.expr(c[3])?)
                });
                node = c[0];
            }
        }
        reversed.reverse();
        let mut parts = Vec::new();
        for part in reversed {
            if let LocationPart::Text(text) = &part {
                if let Some(LocationPart::Text(previous)) = parts.last_mut() {
                    previous.push_str(text);
                    continue;
                }
            }
            parts.push(part);
        }
        Ok(parts)
    }
    fn string_text(&self, node: NodeId, kind: StringTextKind) -> Result<StringPart, Diagnostic> {
        self.check_interrupt(node)?;
        let base = self.decode_string_base(node)?;
        let indent = if matches!(kind, StringTextKind::Post) {
            String::new()
        } else {
            self.string_indent(node, &base)?
        };
        Ok(StringPart::Text {
            value: self.remove_string_margins(node, &base)?,
            indent,
            kind,
            span: self.span(node),
        })
    }
    fn string_parts(&self, mut node: NodeId, mut pre: bool) -> Result<Vec<StringPart>, Diagnostic> {
        let mut parts = Vec::new();
        loop {
            self.check_interrupt(node)?;
            let c = self.children(node);
            let label = self.label(node);
            let kind = if label == "post" {
                StringTextKind::Post
            } else if pre {
                StringTextKind::Pre
            } else {
                StringTextKind::Middle
            };
            parts.push(self.string_text(c[0], kind)?);
            match label {
                "middle" | "post" => break,
                "expression" => parts.push(StringPart::Expression(self.expr(c[2])?)),
                "template" => parts.push(StringPart::Template(self.string_template(c[2])?)),
                _ => unreachable!(),
            }
            node = c[3];
            pre = false;
        }
        Ok(parts)
    }
    /// Read a left-recursive list in source order.
    fn items(&self, mut node: NodeId) -> Vec<NodeId> {
        let mut items = Vec::new();
        while let [rest, item] = *self.children(node) {
            items.push(item);
            node = rest;
        }
        items.extend(self.children(node));
        items.reverse();
        items
    }
    fn statements(&self, node: NodeId) -> Result<Vec<Stmt>, Diagnostic> {
        self.items(node)
            .into_iter()
            .map(|node| self.stmt(node))
            .collect()
    }
    fn template_body(&self, node: NodeId) -> Result<TemplateBody, Diagnostic> {
        let c = self.children(node);
        Ok(TemplateBody {
            before: self.statements(c[2])?,
            parts: self.string_parts(c[3], false)?,
            after: self.statements(c[4])?,
            span: self.span(node),
        })
    }
    fn string_template(&self, node: NodeId) -> Result<StringTemplate, Diagnostic> {
        let c = self.children(node);
        Ok(match self.label(node) {
            "if" | "ifelse" => StringTemplate::If {
                clauses: self.clauses(c[4])?,
                then_body: self.template_body(c[7])?,
                else_body: if self.label(node) == "ifelse" {
                    Some(self.template_body(c[10])?)
                } else {
                    None
                },
            },
            "for" => StringTemplate::For {
                clauses: self.clauses(c[4])?,
                body: self.template_body(c[7])?,
            },
            "while" => StringTemplate::While {
                condition: self.expr(c[4])?,
                body: self.template_body(c[7])?,
            },
            "do" => StringTemplate::DoWhile {
                body: self.template_body(c[2])?,
                condition: self.expr(c[7])?,
            },
            _ => unreachable!(),
        })
    }
    fn target(&self, node: NodeId) -> Option<Ident> {
        (self.label(node) != "empty").then(|| self.name(self.children(node)[0]).into())
    }

    fn visit(&self, node: NodeId) -> Result<ExprKind, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        let strategy = match self.label(c[1]) {
            "default" => VisitStrategy::Default,
            "bottom-up" => VisitStrategy::BottomUp,
            "top-down" => VisitStrategy::TopDown,
            "bottom-up-break" => VisitStrategy::BottomUpBreak,
            "top-down-break" => VisitStrategy::TopDownBreak,
            "innermost" => VisitStrategy::Innermost,
            "outermost" => VisitStrategy::Outermost,
            _ => unreachable!(),
        };
        let mut cases = Vec::new();
        for case in self.items(c[11]) {
            self.check_interrupt(case)?;
            let children = self.children(case);
            let default = self.label(case) == "default";
            let rewrite = self.label(case) == "rewrite";
            cases.push(VisitCase {
                pattern: if default {
                    None
                } else {
                    Some(self.pattern(children[2])?)
                },
                guard: if rewrite {
                    self.guard(children[6])?
                } else {
                    Vec::new()
                },
                body: if rewrite {
                    VisitCaseBody::Rewrite(self.expr(children[5])?)
                } else {
                    VisitCaseBody::Action(vec![self.stmt(children[if default { 4 } else { 5 }])?])
                },
                span: self.span(case),
            });
        }
        Ok(ExprKind::Visit {
            label: self.target(c[0]),
            strategy,
            subject: Box::new(self.expr(c[6])?),
            cases,
        })
    }

    fn string_literal_kind(&self, string: NodeId) -> Result<ExprKind, Diagnostic> {
        let literal = self.children(string)[0];
        if self.label(literal) == "plain" {
            let raw = self.children(literal)[0];
            let base = self.decode_string_base(raw)?;
            Ok(ExprKind::String(self.remove_string_margins(raw, &base)?))
        } else {
            Ok(ExprKind::Interpolated(self.string_parts(literal, true)?))
        }
    }

    fn expr(&self, node: NodeId) -> Result<Expr, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        let kind = match self.label(node) {
            "visit" => self.visit(c[0])?,
            "regex" => {
                return Err(self.syntax_error(c[0], "A regex literal requires a pattern context."));
            }
            "integer" => ExprKind::Integer(self.integer(c[0])),
            "real" => ExprKind::Real(self.text(c[0]).into()),
            "rational" => ExprKind::Rational(self.text(c[0]).into()),
            "datetime" => ExprKind::DateTime(self.text(c[0]).into()),
            "inline_parse" => ExprKind::InlineParse(self.ty(c[2]), Box::new(self.expr(c[5])?)),
            "statement" => ExprKind::Statement(Box::new(self.stmt(c[0])?)),
            "string" => self.string_literal_kind(c[0])?,
            "location" => ExprKind::Location(self.location_parts(c[1])?),
            "reify" => ExprKind::Reify(self.ty(c[2])),
            "concrete" => ExprKind::Concrete(
                self.binding_type(c[2])?,
                self.concrete_parts(c[6])?,
                self.span(c[6]).start,
            ),
            "type_constructor" => ExprKind::Name("type".into()),
            "it" => ExprKind::Name("it".into()),
            "list_comprehension" | "set_comprehension" => {
                let mut results = Vec::new();
                self.elements(c[2], &mut results)?;
                ExprKind::Comprehension {
                    kind: if self.label(node) == "list_comprehension" {
                        CollectionKind::List
                    } else {
                        CollectionKind::Set
                    },
                    results,
                    map_value: None,
                    clauses: self.clauses(c[5])?,
                }
            }
            "map_comprehension" => ExprKind::Comprehension {
                kind: CollectionKind::Map,
                results: vec![self.expr(c[2])?],
                map_value: Some(Box::new(self.expr(c[5])?)),
                clauses: self.clauses(c[8])?,
            },
            "any" | "all" => ExprKind::Quantifier {
                all: self.label(node) == "all",
                clauses: self.clauses(c[4])?,
            },
            "reducer" => ExprKind::Reducer {
                initial: Box::new(self.expr(c[2])?),
                result: Box::new(self.expr(c[5])?),
                clauses: self.clauses(c[8])?,
            },
            "name" => ExprKind::Name(self.name(c[0]).into()),
            "qualified_name" => {
                ExprKind::Name(format!("{}::{}", self.module_name(c[0]), self.name(c[3])).into())
            }
            "true" => ExprKind::Boolean(true),
            "false" => ExprKind::Boolean(false),
            "bracket" => return self.expr(c[2]),
            "negative" | "not" => ExprKind::Unary(
                if self.label(node) == "negative" {
                    "-"
                } else {
                    "!"
                }
                .into(),
                Box::new(self.expr(c[2])?),
            ),
            "defined" => ExprKind::Defined(Box::new(self.expr(c[0])?)),
            "transitive_closure" | "reflexive_closure" => ExprKind::Unary(
                if self.label(node) == "transitive_closure" {
                    "+"
                } else {
                    "*"
                }
                .into(),
                Box::new(self.expr(c[0])?),
            ),
            "otherwise" => {
                ExprKind::Otherwise(Box::new(self.expr(c[0])?), Box::new(self.expr(c[3])?))
            }
            "conditional" => ExprKind::Conditional(
                Box::new(self.expr(c[0])?),
                Box::new(self.expr(c[3])?),
                Box::new(self.expr(c[6])?),
            ),
            "call" => {
                let arguments = self.arguments(c[3])?;
                let reified = arguments.len() == 2
                    && arguments
                        .iter()
                        .all(|a| matches!(a, CallArgument::Positional(_)));
                self.check_type_keyword(c[0], reified)?;
                ExprKind::Call(Box::new(self.expr(c[0])?), arguments)
            }
            "index" => ExprKind::Index(
                Box::new(self.expr(c[0])?),
                self.list_nodes(c[3])
                    .into_iter()
                    .map(|node| self.expr(node))
                    .collect::<Result<_, _>>()?,
            ),
            "field" => ExprKind::Field(Box::new(self.expr(c[0])?), self.name(c[3])),
            "has" => ExprKind::Has(Box::new(self.expr(c[0])?), self.name(c[3])),
            "is" => ExprKind::Is(Box::new(self.expr(c[0])?), self.name(c[3])),
            "field_update" => ExprKind::FieldUpdate(
                Box::new(self.expr(c[0])?),
                self.name(c[3]),
                Box::new(self.expr(c[6])?),
            ),
            "project" => ExprKind::Project(Box::new(self.expr(c[0])?), self.field_selectors(c[3])?),
            "list" => ExprKind::List(self.collection_elements(c[2])?),
            "set" => ExprKind::Set(self.collection_elements(c[2])?),
            "tuple" => {
                let mut fields = Vec::new();
                self.args(c[2], &mut fields)?;
                ExprKind::Tuple(fields)
            }
            "map" => {
                let mut mappings = Vec::new();
                if self.label(c[2]) != "empty" {
                    self.mappings(self.children(c[2])[0], &mut mappings)?;
                }
                ExprKind::Map(mappings)
            }
            "range" => ExprKind::Range(Box::new(self.expr(c[2])?), Box::new(self.expr(c[5])?)),
            "range_step" => ExprKind::RangeStep(
                Box::new(self.expr(c[2])?),
                Box::new(self.expr(c[5])?),
                Box::new(self.expr(c[8])?),
            ),
            "slice" => ExprKind::Slice {
                value: Box::new(self.expr(c[0])?),
                start: self.optional_expr(c[3])?,
                second: None,
                end: self.optional_expr(c[6])?,
            },
            "slice_step" => ExprKind::Slice {
                value: Box::new(self.expr(c[0])?),
                start: self.optional_expr(c[3])?,
                second: Some(Box::new(self.expr(c[6])?)),
                end: self.optional_expr(c[9])?,
            },
            "void_lambda" => ExprKind::Lambda {
                syntax: self.callable_syntax(node)?,
                result: Type::Void,
                parameters: vec![],
                keywords: vec![],
                guard: vec![],
                is_default: false,
                body: self.stmt(c[4])?.into(),
            },
            "<-" => ExprKind::Enumerate(Box::new(self.pattern(c[0])?), Box::new(self.expr(c[3])?)),
            ":=" | "!:=" => ExprKind::Match(
                Box::new(self.pattern(c[0])?),
                Box::new(self.expr(c[3])?),
                self.label(node) == "!:=",
            ),
            "lambda" => ExprKind::Lambda {
                syntax: self.callable_syntax(node)?,
                result: self.ty(c[0]),
                parameters: self.parameters(c[3])?,
                keywords: self.parameter_keywords(c[3])?,
                guard: vec![],
                is_default: false,
                body: self.stmt(c[6])?.into(),
            },
            operator => ExprKind::Binary(
                operator.into(),
                Box::new(self.expr(c[0])?),
                Box::new(self.expr(c[3])?),
            ),
        };
        Ok(Expr {
            kind,
            span: self.span(node),
        })
    }
    fn assignable(&self, node: NodeId) -> Result<Assignable, Diagnostic> {
        self.check_interrupt(node)?;
        let c = self.children(node);
        let kind = match self.label(node) {
            "name" => AssignableKind::Name(self.name(c[0]).into()),
            "index" => AssignableKind::Index(Box::new(self.assignable(c[0])?), self.expr(c[3])?),
            "field" => AssignableKind::Field(Box::new(self.assignable(c[0])?), self.name(c[3])),
            "tuple" => AssignableKind::Tuple(self.assignables(c[2])?),
            "constructor" => AssignableKind::Constructor(self.name(c[0]), self.assignables(c[3])?),
            "slice" => AssignableKind::Slice {
                target: Box::new(self.assignable(c[0])?),
                start: self.optional_expr(c[3])?,
                second: None,
                end: self.optional_expr(c[6])?,
            },
            "slice_step" => AssignableKind::Slice {
                target: Box::new(self.assignable(c[0])?),
                start: self.optional_expr(c[3])?,
                second: Some(Box::new(self.expr(c[6])?)),
                end: self.optional_expr(c[9])?,
            },
            "default" => {
                AssignableKind::Default(Box::new(self.assignable(c[0])?), self.expr(c[3])?)
            }
            _ => unreachable!(),
        };
        Ok(Assignable {
            kind,
            span: self.span(node),
        })
    }
    fn assignables(&self, mut node: NodeId) -> Result<Vec<Assignable>, Diagnostic> {
        let mut result = Vec::new();
        loop {
            self.check_interrupt(node)?;
            let c = self.children(node);
            let more = self.label(node) == "more";
            result.push(self.assignable(if more { c[3] } else { c[0] })?);
            if !more {
                break;
            }
            node = c[0];
        }
        result.reverse();
        Ok(result)
    }
    fn field_selectors(&self, mut node: NodeId) -> Result<Vec<FieldSelector>, Diagnostic> {
        let mut result = Vec::new();
        loop {
            self.check_interrupt(node)?;
            let c = self.children(node);
            let more = self.label(node) == "more";
            let field = if more { c[3] } else { c[0] };
            let content = self.children(field)[0];
            result.push(if self.label(field) == "index" {
                FieldSelector::Index(self.integer(content))
            } else {
                FieldSelector::Name(self.name(content))
            });
            if !more {
                break;
            }
            node = c[0];
        }
        result.reverse();
        Ok(result)
    }
    fn variables(&self, node: NodeId) -> Result<Vec<(Ident, Option<Expr>)>, Diagnostic> {
        let mut result = Vec::new();
        let mut cursor = node;
        loop {
            self.check_interrupt(cursor)?;
            let c = self.children(cursor);
            let more = self.label(cursor) == "more";
            let variable = if more { c[3] } else { c[0] };
            let v = self.children(variable);
            let initial = if self.label(variable) == "initialized" {
                Some(self.expr(v[3])?)
            } else {
                None
            };
            result.push((self.name(v[0]).into(), initial));
            if !more {
                break;
            }
            cursor = c[0];
        }
        result.reverse();
        Ok(result)
    }
    fn catches(&self, mut node: NodeId, result: &mut Vec<CatchHandler>) -> Result<(), Diagnostic> {
        let mut handlers = Vec::new();
        loop {
            self.check_interrupt(node)?;
            let c = self.children(node);
            if self.label(node) == "more" {
                handlers.push(c[1]);
                node = c[0];
            } else {
                handlers.push(c[0]);
                break;
            }
        }
        for handler in handlers.into_iter().rev() {
            self.check_interrupt(handler)?;
            let c = self.children(handler);
            let binding = self.label(handler) == "binding";
            result.push(CatchHandler {
                pattern: if binding {
                    Some(self.pattern(c[2])?)
                } else {
                    None
                },
                body: self.stmt(c[if binding { 5 } else { 4 }])?,
            });
        }
        Ok(())
    }
    fn stmt(&self, node: NodeId) -> Result<Stmt, Diagnostic> {
        self.check_interrupt(node)?;
        let children = self.children(node);
        let labeled_statement = matches!(
            self.label(node),
            "while" | "for" | "do" | "if" | "ifelse" | "switch"
        );
        let c = if labeled_statement {
            &children[1..]
        } else {
            children
        };
        let kind = match self.label(node) {
            "labeled" => StmtKind::Labeled(self.name(c[0]).into(), Box::new(self.stmt(c[3])?)),
            "visit" => StmtKind::Expr(self.expr(node)?),
            "append" => StmtKind::Append(self.target(c[2]), Box::new(self.stmt(c[3])?)),
            "insert" => StmtKind::Insert(self.target(c[2]), Box::new(self.stmt(c[3])?)),
            "statement" => return self.stmt(c[0]),
            "empty_block" => StmtKind::Block(vec![]),
            "empty" => StmtKind::Empty,
            "expr" => StmtKind::Expr(self.expr(c[0])?),
            "declare" => StmtKind::Declare(self.binding_type(c[0])?, self.variables(c[1])?),
            "local_java" => {
                self.validate_tags_with_native(c[0], true)?;
                StmtKind::LocalJavaDeclaration
            }
            "function" | "tagged_function" => {
                let tags = (self.label(node) == "tagged_function").then_some(c[0]);
                let function_node = *c.last().expect("A function statement contains a function.");
                let mut function = function_node;
                let mut is_default = false;
                let mut is_test = false;
                while matches!(self.label(function), "default_function" | "test_function") {
                    is_default |= self.label(function) == "default_function";
                    is_test |= self.label(function) == "test_function";
                    function = self.children(function)[2];
                }
                let c = self.children(function);
                let body = *c.last().unwrap();
                let mut function_body = self.function_body(body)?;
                if let Some(tags) = tags {
                    self.validate_tags_with_native(tags, false)?;
                    self.apply_function_tags(tags, &mut function_body)?;
                }
                StmtKind::Function {
                    syntax: self.callable_syntax(function_node)?,
                    result: self.ty(c[0]),
                    name: self.name(c[1]).into(),
                    parameters: self.parameters(c[4])?,
                    keywords: self.parameter_keywords(c[4])?,
                    guard: if self.label(body) == "expression" {
                        self.guard(self.children(body)[3])?
                    } else {
                        Vec::new()
                    },
                    is_default,
                    body: function_body,
                    is_test,
                }
            }
            "switch" => {
                let mut cases = Vec::new();
                for case in self.items(c[9]) {
                    self.check_interrupt(case)?;
                    let children = self.children(case);
                    let is_default = self.label(case) == "default";
                    cases.push(SwitchCase {
                        pattern: if is_default {
                            None
                        } else {
                            Some(self.pattern(children[2])?)
                        },
                        guard: Vec::new(),
                        body: vec![self.stmt(children[if is_default { 4 } else { 5 }])?],
                        span: self.span(case),
                    });
                }
                StmtKind::Switch(self.expr(c[4])?, cases)
            }
            "fail" => StmtKind::Fail(None),
            "fail_label" => StmtKind::Fail(Some(self.name(c[2]).into())),
            "return" => {
                let operand = Box::new(self.stmt(c[2])?);
                StmtKind::Return(match operand.kind {
                    StmtKind::Empty => None,
                    StmtKind::Expr(value) => Some(value),
                    _ => Some(Expr {
                        span: operand.span,
                        kind: ExprKind::Statement(operand),
                    }),
                })
            }
            "throw" => StmtKind::Throw(self.terminated_expr(c[2])?),
            "try" | "try_finally" => {
                let mut handlers = Vec::new();
                self.catches(c[3], &mut handlers)?;
                let finally = if self.label(node) == "try_finally" {
                    let body = self.stmt(c[6])?;
                    if matches!(body.kind, StmtKind::Declare(..) | StmtKind::Function { .. }) {
                        return Err(Diagnostic::at(
                            self.forest.source(),
                            body.span,
                            "UnsupportedSyntax",
                            "A finally body cannot be a bare variable or function declaration.",
                        ));
                    }
                    Some(Box::new(body))
                } else {
                    None
                };
                StmtKind::Try {
                    body: Box::new(self.stmt(c[2])?),
                    handlers,
                    finally,
                }
            }
            "assert" | "assert_message" => StmtKind::Assert(
                self.expr(c[2])?,
                if self.label(node) == "assert_message" {
                    Some(self.expr(c[5])?)
                } else {
                    None
                },
            ),
            "break" => StmtKind::Break(self.target(c[2])),
            "continue" => StmtKind::Continue(self.target(c[2])),
            "block" => {
                if c.len() == 1 {
                    return self.stmt(c[0]);
                }
                StmtKind::Block(self.statements(c[2])?)
            }
            "while" => StmtKind::While(self.clauses(c[4])?, Box::new(self.stmt(c[7])?)),
            "solve" => {
                let mut cursor = c[4];
                let mut names = Vec::new();
                loop {
                    let nodes = self.children(cursor);
                    let more = self.label(cursor) == "more";
                    let name = if more { nodes[3] } else { nodes[0] };
                    names.push((self.module_name(name).into(), self.span(name)));
                    if !more {
                        break;
                    }
                    cursor = nodes[0];
                }
                names.reverse();
                let bound = if self.label(c[5]) == "empty" {
                    None
                } else {
                    Some(self.expr(self.children(c[5])[2])?)
                };
                let body = self.stmt(c[8])?;
                if matches!(body.kind, StmtKind::Declare(..) | StmtKind::Function { .. }) {
                    return Err(Diagnostic::at(
                        self.forest.source(),
                        body.span,
                        "UnsupportedSyntax",
                        "A solve body cannot be a bare declaration.",
                    ));
                }
                StmtKind::Solve(names, bound, Box::new(body))
            }
            "do" => StmtKind::DoWhile(Box::new(self.stmt(c[2])?), self.expr(c[7])?),
            "if" | "ifelse" => StmtKind::If(
                self.clauses(c[4])?,
                Box::new(self.stmt(c[7])?),
                if self.label(node) == "ifelse" {
                    Some(Box::new(self.stmt(c[10])?))
                } else {
                    None
                },
            ),
            "for" => StmtKind::For {
                clauses: self.clauses(c[4])?,
                body: Box::new(self.stmt(c[7])?),
            },
            operator => StmtKind::Assign(
                self.assignable(c[0])?,
                operator.into(),
                self.terminated_expr(c[3])?,
            ),
        };
        let statement = Stmt {
            kind,
            span: self.span(node),
        };
        if labeled_statement {
            if let Some(label) = self.target(children[0]) {
                let mut body = statement;
                body.span = Span {
                    start: self.span(children[1]).start,
                    end: body.span.end,
                };
                return Ok(Stmt {
                    kind: StmtKind::Labeled(label, Box::new(body)),
                    span: self.span(node),
                });
            }
        }
        Ok(statement)
    }
    // StringUtils.unescapeBase retains escaped apostrophes and backslashes.
    fn decode_string_base(&self, node: NodeId) -> Result<String, Diagnostic> {
        let raw = self.text(node);
        let invalid = |message: &str| {
            Diagnostic::at(
                self.forest.source(),
                self.span(node),
                "UnsupportedLiteral",
                message,
            )
        };
        let mut chars = raw[1..raw.len() - 1].chars();
        let mut result = String::new();
        while let Some(character) = chars.next() {
            self.check_interrupt(node)?;
            if character != '\\' {
                result.push(character);
                continue;
            }
            let escape = chars
                .next()
                .ok_or_else(|| invalid("Incomplete string escape."))?;
            let decoded = match escape {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{c}',
                '\\' | '\'' => {
                    result.push('\\');
                    escape
                }
                '"' | '<' | '>' => escape,
                'a' | 'u' | 'U' => {
                    let count = match escape {
                        'a' => 2,
                        'u' => 4,
                        _ => 6,
                    };
                    let digits: String = chars.by_ref().take(count).collect();
                    if digits.len() != count || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Err(invalid("Invalid Unicode escape."));
                    }
                    let mut code = u32::from_str_radix(&digits, 16).unwrap();
                    if escape == 'u' && (0xd800..=0xdbff).contains(&code) {
                        if chars.next() != Some('\\') || chars.next() != Some('u') {
                            return Err(invalid(
                                "A high surrogate requires a low surrogate escape.",
                            ));
                        }
                        let low: String = chars.by_ref().take(4).collect();
                        let low = u32::from_str_radix(&low, 16)
                            .ok()
                            .filter(|low| (0xdc00..=0xdfff).contains(low))
                            .ok_or_else(|| invalid("Invalid low surrogate escape."))?;
                        code = 0x10000 + ((code - 0xd800) << 10) + low - 0xdc00;
                    }
                    if escape == 'a' && code > 127 {
                        return Err(invalid("ASCII escape exceeds 127."));
                    }
                    char::from_u32(code)
                        .ok_or_else(|| invalid("The escape is not a Unicode scalar value."))?
                }
                _ => return Err(invalid(&format!("Unsupported escape \\{escape}."))),
            };
            result.push(decoded);
        }
        Ok(result)
    }

    // StringTemplateConverter computes indentation before it removes margins.
    fn string_indent(&self, node: NodeId, base: &str) -> Result<String, Diagnostic> {
        let mut last_apostrophe = None;
        let mut previous = None;
        for (offset, c) in base.char_indices() {
            self.check_interrupt(node)?;
            if c == '\'' {
                last_apostrophe = Some((offset, previous == Some('\\')));
            }
            previous = Some(c);
        }
        let Some((last, false)) = last_apostrophe else {
            return Ok(String::new());
        };
        let mut indent = String::new();
        for c in base[last + 1..].chars() {
            self.check_interrupt(node)?;
            indent.push(if matches!(c, ' ' | '\t') { c } else { ' ' });
        }
        Ok(indent)
    }

    fn remove_string_margins(&self, node: NodeId, base: &str) -> Result<String, Diagnostic> {
        let mut result = String::new();
        let mut whitespace = String::new();
        let mut beginning = false;
        for c in base.chars() {
            self.check_interrupt(node)?;
            if beginning && matches!(c, ' ' | '\t') {
                whitespace.push(c);
                continue;
            }
            if beginning && c == '\'' {
                whitespace.clear();
                beginning = false;
                continue;
            }
            result.push_str(&whitespace);
            whitespace.clear();
            result.push(c);
            beginning = c == '\n';
        }
        result.push_str(&whitespace);
        // StringUtils.unescapeSingleQuoteAndBackslash runs after margin removal.
        let mut decoded = String::new();
        let mut chars = result.chars();
        while let Some(c) = chars.next() {
            self.check_interrupt(node)?;
            if c == '\\' {
                decoded.push(chars.next().unwrap_or('\\'));
            } else {
                decoded.push(c);
            }
        }
        Ok(decoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Position, Source};

    fn parse(parser: &CommandParser, text: &str) -> Command {
        parser
            .parse("test:///command", text, &|| false)
            .unwrap_or_else(|error| panic!("{text}: {error:?}"))
    }

    fn expression(parser: &CommandParser, text: &str) -> Expr {
        match parse(parser, text) {
            Command::Expression(expression) => expression,
            command => panic!("Expected an expression: {command:?}"),
        }
    }

    fn statement(parser: &CommandParser, text: &str) -> Stmt {
        match parse(parser, text) {
            Command::Statement(statement) => statement,
            command => panic!("Expected a statement: {command:?}"),
        }
    }

    #[test]
    fn module_parse_cache_reuses_work_and_polls_interrupts() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let code = "module Cached\n int answer() = 42;";
        let polls = Cell::new(0);
        let count = || {
            polls.set(polls.get() + 1);
            false
        };
        let first = parser.parse_module("test:///cache", code, &count).unwrap();
        let cold = polls.replace(0);
        let second = parser.parse_module("test:///cache", code, &count).unwrap();
        let warm = polls.replace(0);
        assert_eq!(format!("{first:?}"), format!("{second:?}"));
        assert!(warm > 0 && cold > warm * 10, "cold={cold}, warm={warm}");
        assert_eq!(
            parser.module_header("test:///cache", code, &count),
            Some("Cached".into())
        );
        let cold_header = polls.replace(0);
        assert_eq!(
            parser.module_header("test:///cache", code, &count),
            Some("Cached".into())
        );
        let warm_header = polls.replace(0);
        assert!(warm_header > 0 && cold_header > warm_header * 10);
        eprintln!("module polls: {cold} -> {warm}; header polls: {cold_header} -> {warm_header}");

        for after in [1, 2] {
            polls.set(0);
            let cancel = || {
                polls.set(polls.get() + 1);
                polls.get() >= after
            };
            let error = parser
                .parse_module("test:///cache", code, &cancel)
                .unwrap_err();
            assert_eq!(error.kind, "Interrupted");
            assert_eq!(error.location.source, "test:///cache");
            polls.set(0);
            assert_eq!(parser.module_header("test:///cache", code, &cancel), None);
        }
        assert_eq!(
            parser
                .parse_module("test:///cache", code, &|| false)
                .unwrap()
                .name,
            "Cached"
        );
    }

    #[test]
    fn module_parse_cache_rechecks_changed_text_and_source_identity() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let source = "test:///cache";
        let code = "module Original\n int answer() = 42;";
        parser.parse_module(source, code, &|| false).unwrap();
        parser.module_header(source, code, &|| false).unwrap();
        let changed = "module Replacement\n int answer() = 43;";
        assert_eq!(
            parser.module_header(source, changed, &|| false),
            Some("Replacement".into())
        );
        assert_eq!(
            parser
                .parse_module(source, changed, &|| false)
                .unwrap()
                .name,
            "Replacement"
        );
        for (uri, text) in [(source, code), ("test:///other", code)] {
            let polls = Cell::new(0);
            let module = parser
                .parse_module(uri, text, &|| {
                    polls.set(polls.get() + 1);
                    false
                })
                .unwrap();
            assert_eq!(module.name, "Original");
            assert!(polls.get() > 10);
        }
        let invalid = "module Broken\n // é😀\n int answer() = @;";
        for uri in [source, "test:///other"] {
            for _ in 0..2 {
                let actual = parser.parse_module(uri, invalid, &|| false).unwrap_err();
                let expected = CommandParser::new()
                    .parse_module(uri, invalid, &|| false)
                    .unwrap_err();
                assert_eq!(actual.kind, expected.kind);
                assert_eq!(actual.location, expected.location);
                assert_eq!(
                    actual.location.offset,
                    invalid[..invalid.find('@').unwrap()].chars().count()
                );
            }
        }
    }

    #[test]
    fn module_parse_cache_retries_failed_and_interrupted_parses() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let source = "test:///retry";
        let valid = "module Retry int answer() = 42;";
        let polls = Cell::new(0);
        let error = parser
            .parse_module(source, valid, &|| {
                polls.set(polls.get() + 1);
                polls.get() >= 10
            })
            .unwrap_err();
        assert_eq!(error.kind, "Interrupted");
        polls.set(0);
        parser
            .parse_module(source, valid, &|| {
                polls.set(polls.get() + 1);
                false
            })
            .unwrap();
        assert!(polls.get() > 10);

        let invalid = "module Retry int answer() = @;";
        assert_eq!(
            parser.module_header(source, invalid, &|| false),
            Some("Retry".into())
        );
        for _ in 0..2 {
            polls.set(0);
            assert_eq!(
                parser
                    .parse_module(source, invalid, &|| {
                        polls.set(polls.get() + 1);
                        false
                    })
                    .unwrap_err()
                    .kind,
                "UnsupportedSyntax"
            );
            assert!(polls.get() > 10);
        }
        for _ in 0..2 {
            polls.set(0);
            assert_eq!(
                parser.module_header(source, "module 42", &|| {
                    polls.set(polls.get() + 1);
                    false
                }),
                None
            );
            assert!(polls.get() > 10);
        }
    }

    #[test]
    fn module_parse_cache_eviction_reparses_without_changing_results() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let code = "module Cached int answer() = 42;";
        for index in 0..=MODULE_CACHE_CAPACITY {
            parser
                .parse_module(&format!("test:///cache/{index}"), code, &|| false)
                .unwrap();
        }
        let polls = Cell::new(0);
        let module = parser
            .parse_module("test:///cache/0", code, &|| {
                polls.set(polls.get() + 1);
                false
            })
            .unwrap();
        assert_eq!(module.name, "Cached");
        assert!(polls.get() > 10);
    }

    #[test]
    fn module_header_does_not_parse_the_body() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let mut work = vec![];
        for count in [1024, 4096] {
            let code = format!("module Actual::Name\n{}", "?".repeat(count));
            let polls = Cell::new(0);
            assert_eq!(
                parser.module_header("test:///header", &code, &|| {
                    polls.set(polls.get() + 1);
                    polls.get() > 500_000
                }),
                Some("Actual::Name".into())
            );
            work.push(polls.get());
        }
        assert_eq!(work[0], work[1], "{work:?}");
    }

    #[test]
    fn long_string_work_scales_and_keeps_the_text() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let mut work = vec![];
        for count in [256, 1024] {
            let text = "x".repeat(count);
            let code = serde_json::to_string(&text).unwrap();
            let polls = Cell::new(0);
            let command = parser
                .parse("test:///string", &code, &|| {
                    polls.set(polls.get() + 1);
                    polls.get() > 500_000
                })
                .unwrap();
            assert!(
                matches!(command,Command::Expression(Expr{kind:ExprKind::String(ref s),..}) if s==&text)
            );
            work.push(polls.get());
        }
        assert!(work[1] < work[0] * 5, "{work:?}");
    }

    #[test]
    fn long_tags_and_comments_have_linear_parse_work() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        for template in [
            "@doc{{{body}}}\nmodule Long\n",
            "// {body}\nmodule Long\n",
            "/* {body} **/\nmodule Long\n",
        ] {
            let mut work = vec![];
            for count in [256, 1024] {
                let code = template
                    .replace("{body}", &"x".repeat(count))
                    .replace("{{", "{")
                    .replace("}}", "}");
                let polls = Cell::new(0);
                let module = parser
                    .parse_module("test:///tag", &code, &|| {
                        polls.set(polls.get() + 1);
                        polls.get() > 500_000
                    })
                    .unwrap();
                assert_eq!(module.name, "Long");
                work.push(polls.get());
            }
            assert!(work[1] < work[0] * 5, "{template}: {work:?}");
        }
    }

    #[test]
    fn module_headers_ignore_invalid_bodies_and_source_names() {
        let parser = CommandParser::new();
        for (code, expected) in [
            ("module Actual", "Actual"),
            ("module A::B::Actual", "A::B::Actual"),
            (
                "module A :: B :: Actual \n @@@ invalid body",
                "A::B::Actual",
            ),
            (
                "// header\n module A /* comment */ :: B\n int broken = ;",
                "A::B",
            ),
            (
                "module \\module::\\type-name\n \"unterminated",
                "module::type-name",
            ),
            ("module Actual\n /* unterminated comment", "Actual"),
            ("module Actual\n module Other", "Actual"),
            ("module Actual\n 😀 invalid body", "Actual"),
        ] {
            assert_eq!(
                parser.module_header("test:///Wrong.rsc", code, &|| false),
                Some(expected.into()),
                "{code}"
            );
        }
        assert!(parser
            .parse_module(
                "test:///Wrong.rsc",
                "module Actual\n int broken = ;",
                &|| false
            )
            .is_err());
    }

    #[test]
    fn module_headers_reject_invalid_headers_and_interruption() {
        let parser = CommandParser::new();
        for code in [
            "",
            "module",
            "module ",
            "module 42",
            "module int",
            "modulex A",
            "import A; module B",
            "/* unterminated module A",
            "module A::",
            "module A :: ",
            "module A::int",
        ] {
            assert_eq!(
                parser.module_header("test:///A.rsc", code, &|| false),
                None,
                "{code}"
            );
        }
        assert_eq!(
            parser.module_header("test:///A.rsc", "module A\n invalid body", &|| true),
            None
        );
        let module = parser
            .parse_module("test:///A.rsc", "module A\n int x = 1;", &|| false)
            .unwrap();
        assert_eq!(module.clone().name, "A");
        assert!(matches!(
            module.declarations[0].0.clone(),
            Command::Statement(_)
        ));
    }

    #[test]
    fn reification_preserves_supported_types_and_spans() {
        // Reification.rsc: reifyInt, reifyFunction, reifyList, and reifyReified1.
        let parser = CommandParser::new();
        for (text, expected) in [
            ("#int", Type::Int),
            ("#((int))", Type::Int),
            (
                "#(int(int))",
                Type::Function(Shared::from(Type::Int), vec![Type::Int].into()),
            ),
            (
                "#type[(int)]",
                Type::Applied("type".into(), vec![Type::Int].into()),
            ),
            (
                "#int(int)",
                Type::Function(Shared::from(Type::Int), vec![Type::Int].into()),
            ),
            ("#list[int]", Type::List(Shared::from(Type::Int))),
            (
                "#Box[int]",
                Type::Applied("Box".into(), vec![Type::Int].into()),
            ),
            (
                "#type[int]",
                Type::Applied("type".into(), vec![Type::Int].into()),
            ),
            ("#Module::T", Type::Named("Module::T".into())),
            (
                "#A::B::Box[int]",
                Type::Applied("A::B::Box".into(), vec![Type::Int].into()),
            ),
            (
                "#type[Box[int]]",
                Type::Applied(
                    "type".into(),
                    vec![Type::Applied("Box".into(), vec![Type::Int].into())].into(),
                ),
            ),
            (
                "#&T",
                Type::Parameter("T".into(), Shared::from(Type::Value)),
            ),
        ] {
            let expr = expression(&parser, text);
            assert!(
                matches!(expr.kind, ExprKind::Reify(ty) if ty == expected),
                "{text}"
            );
            assert_eq!(
                expr.span,
                Span {
                    start: 0,
                    end: text.chars().count()
                }
            );
        }
        let text = "  # /* type */ list[Module::T]";
        let expr = expression(&parser, text);
        assert!(matches!(expr.kind, ExprKind::Reify(Type::List(ty))
            if *ty == Type::Named("Module::T".into())));
        assert_eq!(
            expr.span,
            Span {
                start: 2,
                end: text.len()
            }
        );
    }

    #[test]
    fn reification_uses_type_and_expression_precedence() {
        let parser = CommandParser::new();
        let ExprKind::Field(base, field) = expression(&parser, "#int(int).symbol").kind else {
            panic!("Expected a field access.");
        };
        assert_eq!(field, "symbol");
        assert!(
            matches!(base.kind, ExprKind::Reify(Type::Function(result, args))
            if *result == Type::Int && args == vec![Type::Int].into())
        );
        let ExprKind::Call(base, arguments) = expression(&parser, "#int(1)").kind else {
            panic!("Expected a call on a type value.");
        };
        assert!(matches!(base.kind, ExprKind::Reify(Type::Int)));
        assert!(
            matches!(&arguments[..], [CallArgument::Positional(Expr { kind: ExprKind::Integer(n), .. })] if n == "1")
        );
        assert!(matches!(expression(&parser, "#int == #int").kind,
            ExprKind::Binary(op, left, right) if op == "=="
                && matches!(left.kind, ExprKind::Reify(Type::Int))
                && matches!(right.kind, ExprKind::Reify(Type::Int))));
        assert!(matches!(expression(&parser, "(#Box)[0]").kind,
            ExprKind::Index(base, _) if matches!(base.kind, ExprKind::Reify(Type::Named(_)))));
        // Rascal.rsc: reifyType forbids a following unconsumed '['.
        assert!(parser
            .parse("test:///reification", "#Box[0]", &|| false)
            .is_err());
    }

    #[test]
    fn reified_declarations_and_type_constructor_use_existing_variants() {
        let parser = CommandParser::new();
        for (text, expected) in [
            (
                "type[int] t;",
                Type::Applied("type".into(), vec![Type::Int].into()),
            ),
            ("Module::T t;", Type::Named("Module::T".into())),
            (
                "A::B::Box[int] t;",
                Type::Applied("A::B::Box".into(), vec![Type::Int].into()),
            ),
        ] {
            assert!(
                matches!(statement(&parser, text).kind,
                StmtKind::Declare(ty, _) if ty == expected),
                "{text}"
            );
        }
        assert!(matches!(expression(&parser, "type").kind, ExprKind::Name(name) if name == "type"));
        let ExprKind::Call(base, args) = expression(&parser, "type(symbol, definitions)").kind
        else {
            panic!("Expected the type constructor call.");
        };
        assert!(matches!(base.kind, ExprKind::Name(name) if name == "type"));
        assert_eq!(args.len(), 2);
        assert!(
            matches!(expression(&parser, "typeName").kind, ExprKind::Name(name) if name == "typeName")
        );
        assert!(matches!(expression(&parser, "type[int] t := #int").kind,
            ExprKind::Match(pattern, _, false)
                if matches!(&pattern.kind, PatternKind::Typed(Type::Applied(name, args), _)
                    if name == "type" && **args == vec![Type::Int])));
    }

    #[test]
    fn reified_constructor_patterns_use_the_type_keyword() {
        let parser = CommandParser::new();
        let code = "type(s,d) := #Box[int] && s == #Box[int].symbol && d == #Box[int].definitions;";
        let StmtKind::Expr(expr) = statement(&parser, code).kind else {
            panic!("Expected an expression statement.");
        };
        let ExprKind::Binary(op, left, _) = expr.kind else {
            panic!("Expected conjunctions.");
        };
        assert_eq!(op, "&&");
        let ExprKind::Binary(op, first, _) = left.kind else {
            panic!("Expected the first conjunction.");
        };
        assert_eq!(op, "&&");
        let ExprKind::Match(pattern, value, false) = first.kind else {
            panic!("Expected a constructor match.");
        };
        assert!(
            matches!(value.kind, ExprKind::Reify(Type::Applied(name, args))
            if name == "Box" && args == vec![Type::Int].into())
        );
        let PatternKind::Constructor(name, args, keywords) = pattern.kind else {
            panic!("Expected the type constructor pattern.");
        };
        assert_eq!(name, "type");
        assert!(keywords.is_empty());
        assert!(
            matches!(&args[..], [Pattern { kind: PatternKind::Name(s), .. }, Pattern { kind: PatternKind::Name(d), .. }]
            if s == "s" && d == "d")
        );
        assert_eq!(pattern.span, Span { start: 0, end: 10 });
        assert!(matches!(expression(&parser, "typeName(s,d) := #int").kind,
            ExprKind::Match(pattern, _, false)
                if matches!(&pattern.kind, PatternKind::Constructor(name, _, _) if name == "typeName")));
    }

    #[test]
    fn reification_rejects_invalid_types_and_literal_patterns() {
        // Rascal.rsc: Pattern has no reifyType alternative.
        let parser = CommandParser::new();
        for text in [
            "#",
            "#type[]",
            "#type[int,str]",
            "#list[]",
            "#Box[",
            "#Module::",
            "#int := #int",
            "#int !:= #str",
            "bool f(#int) = true;",
        ] {
            let error = parser
                .parse("test:///reification", text, &|| false)
                .unwrap_err();
            assert!(
                matches!(error.kind.as_str(), "UnsupportedSyntax" | "IncompleteInput"),
                "{text}: {error:?}"
            );
            assert_eq!(error.location.source, "test:///reification");
            assert!(error.location.offset <= text.chars().count());
        }
    }

    #[test]
    fn generic_aliases_adts_and_callback_types() {
        // Rascal.rsc: UserType, TypeVar, and FunctionType.
        let parser = CommandParser::new();
        let Command::Alias {
            name,
            parameters,
            ty,
            ..
        } = parse(&parser, "alias Subs[&T] = list[&T()];")
        else {
            panic!("Expected an alias.");
        };
        assert_eq!(name, "Subs");
        assert_eq!(
            parameters,
            vec![Type::Parameter("T".into(), Shared::from(Type::Value))]
        );
        assert_eq!(
            ty,
            Type::List(Shared::from(Type::Function(
                Shared::from(parameters[0].clone()),
                vec![].into()
            )))
        );
        let Command::Data {
            parameters,
            constructors,
            keywords,
            ..
        } = parse(&parser, "data Maybe[&T] = nothing() | just(&T item);")
        else {
            panic!("Expected data.");
        };
        assert_eq!(parameters.len(), 1);
        assert!(keywords.is_empty());
        assert_eq!(constructors[1].1[0].ty, parameters[0]);
        let Command::Function {
            result, parameters, ..
        } = parse(&parser, "&T <: num maximum(&T <: num x, &T y) = x;")
        else {
            panic!("Expected a function.");
        };
        assert_eq!(result, Type::Parameter("T".into(), Shared::from(Type::Num)));
        assert!(matches!(&parameters[0].pattern.kind, PatternKind::Typed(ty, _) if ty == &result));
        let ExprKind::Lambda {
            result, parameters, ..
        } = expression(&parser, "&T(&V v){return convert(v);}").kind
        else {
            panic!("Expected a generic closure.");
        };
        assert_eq!(
            result,
            Type::Parameter("T".into(), Shared::from(Type::Value))
        );
        assert!(
            matches!(&parameters[0].pattern.kind, PatternKind::Typed(Type::Parameter(name, _), v) if name == "V" && v == "v")
        );
        let StmtKind::Declare(ty, _) = statement(&parser, "&T(&V item) callback;").kind else {
            panic!("Expected a function type.");
        };
        assert_eq!(ty.name(), "&T(&V item)");
        let StmtKind::Declare(ty, _) = statement(&parser, "SalixApp[Maybe[&T]] app;").kind else {
            panic!("Expected an applied type.");
        };
        assert_eq!(ty.name(), "SalixApp[Maybe[&T]]");
        assert_eq!(
            Type::Overloaded(vec![Type::Int, Type::Str].into()).name(),
            "int,str"
        );
    }

    #[test]
    fn keyword_defaults_varargs_and_named_calls() {
        // Salix App.makeApp and HTML helpers use callback defaults and varargs.
        let parser = CommandParser::new();
        let text = "&T make(&T initial, value vals..., &T(&V) callback = &T(&V v){return initial;}, int limit = 3) = initial;";
        let Command::Function {
            parameters,
            keywords,
            guard,
            is_default,
            ..
        } = parse(&parser, text)
        else {
            panic!("Expected a function.");
        };
        assert_eq!(parameters.len(), 2);
        assert!(!parameters[0].varargs);
        assert!(parameters[1].varargs);
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0].name, "callback");
        assert!(matches!(keywords[0].ty, Type::Function(_, _)));
        assert!(matches!(keywords[0].default.kind, ExprKind::Lambda { .. }));
        assert_eq!(keywords[1].span.start, text.find("int limit").unwrap());
        assert_eq!(parameters[1].span.start, text.find("value vals").unwrap());
        assert!(guard.is_empty());
        assert!(!is_default);
        let ExprKind::Call(_, args) = expression(
            &parser,
            "make(1, 2, limit=4, callback=int(int n){return n;})",
        )
        .kind
        else {
            panic!("Expected a call.");
        };
        assert_eq!(args.len(), 4);
        assert!(
            matches!(&args[0], CallArgument::Positional(Expr { kind: ExprKind::Integer(raw), .. }) if raw == "1")
        );
        assert!(
            matches!(&args[2], CallArgument::Keyword(name, Expr { kind: ExprKind::Integer(raw), .. }) if name == "limit" && raw == "4")
        );
        assert!(
            matches!(&args[3], CallArgument::Keyword(name, Expr { kind: ExprKind::Lambda { .. }, .. }) if name == "callback")
        );
        parse(&parser, "int f(int x=1) = x;");
        let ExprKind::Lambda {
            keywords,
            parameters,
            ..
        } = expression(&parser, "int(int x=1){return x;}").kind
        else {
            panic!("Expected a closure.");
        };
        assert!(parameters.is_empty());
        assert_eq!(keywords.len(), 1);
        for text in [
            "f(x=1, 2)",
            "int f(int x..., int y)=y;",
            "int f(int x=1, int y)=y;",
            "<x=1>",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn constructor_common_keywords_and_keyword_patterns() {
        // Rascal.rsc: CommonKeywordParameters and Variant. Salix Node.hnode.
        let parser = CommandParser::new();
        let Command::Data {
            parameters,
            keywords,
            constructors,
            ..
        } = parse(
            &parser,
            "data Tree[&T](str id=\"\", bool visible=true) = leaf(&T item, int size=1) | branch(list[Tree[&T]] kids);",
        )
        else {
            panic!("Expected data.");
        };
        assert_eq!(parameters.len(), 1);
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0].name, "id");
        assert_eq!(keywords[0].ty, Type::Str);
        assert!(matches!(&keywords[0].default.kind, ExprKind::String(s) if s.is_empty()));
        assert!(constructors[0].1[0].default.is_none());
        assert!(
            matches!(&constructors[0].1[1].default, Some(Expr { kind: ExprKind::Integer(raw), .. }) if raw == "1")
        );
        parse(&parser, "data Empty[&T](int count=0);");
        parse(&parser, "data Unnamed = unnamed(int, list[str]);");
        let ExprKind::Match(pattern, _, _) =
            expression(&parser, "leaf(int x, id=str name, visible=true) := tree").kind
        else {
            panic!("Expected a match.");
        };
        let PatternKind::Constructor(name, positional, keywords) = pattern.kind else {
            panic!("Expected a constructor pattern.");
        };
        assert_eq!(name, "leaf");
        assert_eq!(positional.len(), 1);
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0].0, "id");
        assert!(
            matches!(&keywords[0].1.kind, PatternKind::Typed(Type::Str, name) if name == "name")
        );
        let source = include_str!("../libraries/salix/src/salix/Node.rsc");
        let start = source.find("data Node\n").unwrap();
        let end = start + source[start..].find(';').unwrap() + 1;
        let Command::Data { constructors, .. } = parse(&parser, &source[start..end]) else {
            panic!("Expected Node data.");
        };
        assert_eq!(constructors[0].1.len(), 10);
        assert_eq!(
            constructors[0]
                .1
                .iter()
                .filter(|field| field.default.is_some())
                .count(),
            9
        );
    }

    #[test]
    fn formal_patterns_guards_default_switch_and_failure() {
        // Salix Node.toHtml uses a becomes pattern in a formal parameter.
        let parser = CommandParser::new();
        let text = "str toHtml(h:hnode(element(), tagName=str label)) = h.tagName;";
        let Command::Function { parameters, .. } = parse(&parser, text) else {
            panic!("Expected a function.");
        };
        assert!(
            matches!(&parameters[0].pattern.kind, PatternKind::Becomes(None, name, pattern)
            if name == "h" && matches!(&pattern.kind, PatternKind::Constructor(name, _, keywords) if name == "hnode" && keywords.len() == 1))
        );
        let Command::Function { parameters, .. } = parse(&parser, "int get(Node n:leaf(int x))=x;")
        else {
            panic!("Expected a function.");
        };
        assert!(
            matches!(&parameters[0].pattern.kind, PatternKind::Becomes(Some(Type::Named(ty)), name, _) if ty == "Node" && name == "n")
        );
        let Command::Function {
            guard, is_default, ..
        } = parse(&parser, "int select(int x) = y when int y <- [x], y > 0;")
        else {
            panic!("Expected a guarded function.");
        };
        assert_eq!(guard.len(), 2);
        assert!(matches!(&guard[0], Clause::Bind { .. }));
        assert!(matches!(&guard[1], Clause::Filter(_)));
        assert!(!is_default);
        let Command::Function {
            is_default,
            body: FunctionBody::Block(body),
            ..
        } = parse(&parser, "default int select(value x) {fail select;}")
        else {
            panic!("Expected a default function.");
        };
        assert!(is_default);
        assert!(
            matches!(&body.kind, StmtKind::Block(stmts) if matches!(&stmts[0].kind, StmtKind::Fail(Some(name)) if name == "select"))
        );
        let StmtKind::Switch(subject, cases) = statement(
            &parser,
            "switch(msg) {case inc(): return n+1; case n:dec(): {fail;} default: return n;}",
        )
        .kind
        else {
            panic!("Expected switch.");
        };
        assert!(matches!(&subject.kind, ExprKind::Name(name) if name == "msg"));
        assert_eq!(cases.len(), 3);
        assert!(
            matches!(&cases[0].pattern, Some(Pattern { kind: PatternKind::Constructor(name, _, _), .. }) if name == "inc")
        );
        assert!(
            matches!(&cases[1].pattern, Some(Pattern { kind: PatternKind::Becomes(_, name, _), .. }) if name == "n")
        );
        assert!(cases[2].pattern.is_none());
        assert!(cases
            .iter()
            .all(|case| case.guard.is_empty() && case.body.len() == 1));
        assert_eq!(cases[0].span.start, 13);
        assert!(matches!(
            statement(&parser, "fail;").kind,
            StmtKind::Fail(None)
        ));
        let source = include_str!("../libraries/salix/src/salix/Node.rsc");
        let start = source.find("str toHtml(h:hnode(element()))").unwrap();
        let end = start + source[start..].find(';').unwrap() + 1;
        parse(&parser, &source[start..end]);
    }

    #[test]
    fn selected_salix_declarations_parse_without_source_changes() {
        let parser = CommandParser::new();
        let core = include_str!("../libraries/salix/src/salix/Core.rsc");
        let html = include_str!("../libraries/salix/src/salix/HTML.rsc");
        let app = include_str!("../libraries/salix/src/salix/App.rsc");
        let counter = include_str!("../libraries/salix/src/salix/demo/basic/Counter.rsc");
        for (source, prefix) in [
            (core, "alias Subs[&T]"),
            (core, "alias DropXY"),
            (core, "alias Resize"),
            (app, "alias SalixApp[&T]"),
            (html, "void button(value vals...)"),
            (html, "Attr classes(str classList...)"),
        ] {
            let line = source
                .lines()
                .find(|line| line.starts_with(prefix))
                .unwrap();
            parse(&parser, line);
        }
        let start = core.find("&T(&V) partial(").unwrap();
        let end = start + core[start..].find("});").unwrap() + 3;
        let Command::Function { result, body, .. } = parse(&parser, &core[start..end]) else {
            panic!("Expected partial.");
        };
        assert!(matches!(result, Type::Function(_, _)));
        assert!(matches!(
            body,
            FunctionBody::Expression(expression)
                if matches!(expression.kind, ExprKind::Call(_, _))
        ));
        let start = counter.find("Model update(").unwrap();
        let end = start + counter[start..].find("\n}").unwrap() + 2;
        parse(&parser, &counter[start..end]);
        // Keep the makeApp signature unchanged. Its full body needs other language work.
        let start = app.find("SalixApp[&T] makeApp(").unwrap();
        let end = start
            + app[start..].find("bool debug = false) {").unwrap()
            + "bool debug = false)".len();
        let declaration = format!("{} {{return <appId, init>;}}", &app[start..end]);
        let Command::Function {
            parameters,
            keywords,
            ..
        } = parse(&parser, &declaration)
        else {
            panic!("Expected makeApp.");
        };
        assert_eq!(parameters.len(), 4);
        assert_eq!(keywords.len(), 3);
        assert!(
            matches!(&keywords[0].default.kind, ExprKind::Lambda { parameters, .. }
            if matches!(&parameters[0].pattern.kind, PatternKind::Typed(Type::Parameter(name, _), wildcard) if name == "T" && wildcard == "_"))
        );
    }

    #[test]
    fn prerequisite_errors_keep_source_locations() {
        let parser = CommandParser::new();
        for (text, offset) in [
            ("int f(str é..., int x)=x;", 6),
            ("f(name=1, 2)", 10),
            ("data T = t(str id=\"\", int n);", 22),
            ("leaf(id=1, x) := node", 11),
        ] {
            // The first input is invalid before AST conversion because names are ASCII.
            let error = parser
                .parse("test:///prerequisites", text, &|| false)
                .unwrap_err();
            assert_eq!(error.location.source, "test:///prerequisites");
            assert!(error.location.offset >= offset, "{text}: {error:?}");
        }
        for text in [
            "switch(x) {}",
            "Maybe[int item] x;",
            "alias Pair[&T item]=&T;",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn module_header_accepts_a_contributor_location() {
        let parser = CommandParser::new();
        let module = parser
            .parse_module(
                "test:///M.rsc",
                "@contributor=|mailto://owner@example.org| module M",
                &|| false,
            )
            .unwrap();
        assert_eq!(module.name, "M");
    }

    #[test]
    fn module_imports_can_follow_header_grammar_declarations() {
        let parser = CommandParser::new();
        let module = parser.parse_module(
            "test:///M.rsc",
            r#"module M syntax A = "a"; import ParseTree; @issue{1868} test bool supported() = true;"#,
            &|| false,
        ).unwrap();
        assert!(matches!(module.declarations[0].0, Command::Grammar { .. }));
        assert!(matches!(module.declarations[1].0, Command::Import(..)));
        let diagnostic = parser
            .parse_module(
                "test:///M.rsc",
                "module M int x = 1; import ParseTree;",
                &|| false,
            )
            .unwrap_err();
        assert_eq!(diagnostic.kind, "UnsupportedSyntax");
    }

    #[test]
    fn module_declarations_keep_the_shared_schema() {
        let parser = CommandParser::new();
        let module = parser
            .parse_module(
                "test:///module",
                r#"module Generic
            alias Items[&T] = list[&T];
            public data Box[&T](str id="") = box(&T item, int size=0);
            private default &T choose(&T x, &T() callback=&T(){return x;}) = x when true;
        "#,
                &|| false,
            )
            .unwrap();
        assert_eq!(module.declarations.len(), 3);
        assert!(
            matches!(&module.declarations[0].0, Command::Alias { parameters, .. } if parameters.len() == 1)
        );
        assert!(
            matches!(&module.declarations[1], (Command::Data { parameters, keywords, constructors, .. }, ModuleVisibility::Public)
            if parameters.len() == 1 && keywords.len() == 1 && constructors[0].1.len() == 2)
        );
        assert!(
            matches!(&module.declarations[2], (Command::Function { is_default: true, keywords, guard, .. }, ModuleVisibility::Private)
            if keywords.len() == 1 && guard.len() == 1)
        );
    }

    #[test]
    fn clauses_bind_patterns_and_preserve_guards() {
        let parser = CommandParser::new();
        let StmtKind::For { clauses, body } = statement(
            &parser,
            "for (int x <- [1], _ <- [2], str _ <- [3], x > 0, int _ := x) if(true); else;",
        )
        .kind
        else {
            panic!("Expected a for statement.");
        };
        assert_eq!(clauses.len(), 5);
        assert!(
            matches!(&clauses[0], Clause::Bind { pattern: Pattern { kind: PatternKind::Typed(Type::Int, name), .. }, .. } if name == "x")
        );
        assert!(matches!(
            &clauses[1],
            Clause::Bind {
                pattern: Pattern {
                    kind: PatternKind::Wildcard,
                    ..
                },
                ..
            }
        ));
        assert!(matches!(
            &clauses[2],
            Clause::Bind {
                pattern: Pattern {
                    kind: PatternKind::Typed(Type::Str, _),
                    ..
                },
                ..
            }
        ));
        assert!(
            matches!(&clauses[3], Clause::Filter(Expr {kind: ExprKind::Binary(op, _, _), ..}) if op == ">")
        );
        assert!(matches!(
            &clauses[4],
            Clause::Filter(Expr {
                kind: ExprKind::Match(_, _, false),
                ..
            })
        ));
        assert!(matches!(body.kind, StmtKind::If(_, _, Some(_))));
        let StmtKind::If(_, body, None) =
            statement(&parser, "if(true) for(x <- [1], true) if(false); else;").kind
        else {
            panic!("Expected the outer if without else.");
        };
        assert!(matches!(body.kind, StmtKind::For { .. }));
        assert!(parser
            .parse("test:///invalid", "for();", &|| false)
            .is_err());
    }

    #[test]
    fn regex_literals_preserve_raw_text_without_layout() {
        let parser = CommandParser::new();
        // Rascal.rsc: regex escapes, interpolation, captures, and outer modifiers.
        for literal in [
            r"/^\/salix\/<rest:.*?>\.<ext:[^.]*>$/",
            r"/\/<x:a<previous>\>\<\\\d*>/dimss",
            r"/<name><\if><\with-hyphen:>/",
            "/é😀\ntext/",
            r"/<x:\/>/",
        ] {
            let text = format!("{literal} /* layout */ := subject");
            let ExprKind::Match(pattern, _, false) = expression(&parser, &text).kind else {
                panic!("Expected a match.");
            };
            assert!(matches!(&pattern.kind, PatternKind::Regex(raw) if raw == literal));
            assert_eq!(pattern.span.start, 0);
            assert_eq!(
                pattern.span.end,
                text[..text.find(":=").unwrap()].chars().count()
            );
        }
    }

    #[test]
    fn regex_patterns_use_existing_pattern_contexts() {
        let parser = CommandParser::new();
        let ExprKind::Match(pattern, _, false) =
            expression(&parser, r"get(p:/\.<ext:[^.]*>$/) := req").kind
        else {
            panic!("Expected a match.");
        };
        let PatternKind::Constructor(_, arguments, _) = pattern.kind else {
            panic!("Expected a constructor pattern.");
        };
        assert!(
            matches!(&arguments[0].kind, PatternKind::Becomes(None, name, inner)
            if name == "p" && matches!(&inner.kind, PatternKind::Regex(raw) if raw == r"/\.<ext:[^.]*>$/"))
        );
        let Command::Function { parameters, .. } = parse(&parser, "str f(/<x:a>/) = x;") else {
            panic!("Expected a function.");
        };
        assert!(matches!(&parameters[0].pattern.kind, PatternKind::Regex(raw) if raw == "/<x:a>/"));
        let StmtKind::Try { handlers, .. } =
            statement(&parser, "try throw s; catch /a/ : return;").kind
        else {
            panic!("Expected a try statement.");
        };
        assert!(
            matches!(&handlers[0].pattern, Some(Pattern { kind: PatternKind::Regex(raw), .. }) if raw == "/a/")
        );
        let StmtKind::Switch(_, cases) = statement(&parser, "switch(s) {case /a/: return;}").kind
        else {
            panic!("Expected a switch statement.");
        };
        assert!(
            matches!(&cases[0].pattern, Some(Pattern { kind: PatternKind::Regex(raw), .. }) if raw == "/a/")
        );
        parse(&parser, "str f(str p:/a/) = p;");
        parse(&parser, r"get(/^\/salix\/<rest:.*?>\.<ext:[^.]*>$/) := req");
        parser
            .parse_module(
                "test:///module",
                "module Regex\nstr f(/a/) = \"a\";",
                &|| false,
            )
            .unwrap();
    }

    #[test]
    fn regex_lexical_rules_and_expression_restriction() {
        let parser = CommandParser::new();
        let grammar = command_grammar("RegExpLiteral");
        assert!(grammar
            .parse_with_interrupt("test:///regex", "/abc/", &|| false)
            .is_ok());
        let error = parser
            .parse("test:///regex", "  /é😀/im", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "SyntaxError");
        assert_eq!(error.location.offset, 2);
        assert_eq!(error.location.length, 6);
        assert_eq!(
            parser
                .parse("test:///regex", "// := \"a\";", &|| false)
                .unwrap_err()
                .kind,
            "IncompleteInput"
        );
        let descendant = parser.parse("test:///regex", "/x := 1", &|| false).unwrap();
        assert!(
            matches!(descendant,Command::Expression(Expr {kind:ExprKind::Match(pattern,_,_),..}) if matches!(pattern.kind,PatternKind::Descendant(_)))
        );
        for literal in [
            "/a>b/",
            "/a<b/",
            "/<if>/",
            "/<x :a>/",
            "/<x: a<y:b>>/",
            "/<x>/i m",
            "/a/x",
            "/<x:a/b>/",
            "/<x /",
            "/abc",
        ] {
            assert!(
                grammar
                    .parse_with_interrupt("test:///invalid", literal, &|| false)
                    .is_err(),
                "{literal}"
            );
        }
        for text in [
            "6 / 2",
            "6/* comment */ / 2",
            "6 / /* comment */ 2",
            "6 / 2 // comment",
            "// comment\n6 / 2",
        ] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Binary(op, _, _) if op == "/")
            );
        }
        parse(&parser, "/a/ := s // comment");
    }

    #[test]
    fn long_regex_sequences_keep_raw_text_without_recursive_readers() {
        let parser = CommandParser::new();
        for body in [
            "a".repeat(4096),
            "<x>".repeat(1024),
            format!("<capture:{}>", "a<x>".repeat(1024)),
        ] {
            let literal = format!("/{body}/{}", "i".repeat(1024));
            let ExprKind::Match(pattern, _, _) =
                expression(&parser, &format!("{literal} := subject")).kind
            else {
                panic!("Expected a match.");
            };
            assert!(matches!(&pattern.kind, PatternKind::Regex(raw) if raw == &literal));
        }
    }

    #[test]
    fn core_patterns_preserve_kinds_and_spans() {
        let parser = CommandParser::new();
        let pattern = |text: &str| {
            let ExprKind::Match(pattern, _, false) = expression(&parser, text).kind else {
                panic!("Expected a match.");
            };
            *pattern
        };
        assert!(matches!(pattern("_ := 1").kind, PatternKind::Wildcard));
        assert!(matches!(pattern("x := 1").kind, PatternKind::Name(name) if name == "x"));
        assert!(matches!(pattern("int _ := 1").kind,
            PatternKind::Typed(Type::Int, name) if name == "_"));
        assert!(matches!(pattern("map[str,int] m := ()").kind,
            PatternKind::Typed(Type::Map(_, _), name) if name == "m"));
        let PatternKind::Typed(Type::Tuple(fields), name) =
            pattern("tuple[int count, str label] t := <1, \"x\">").kind
        else {
            panic!("Expected a typed tuple pattern.");
        };
        assert_eq!(name, "t");
        assert_eq!(
            fields,
            vec![
                Type::Label(Shared::from(Type::Int), "count".into()),
                Type::Label(Shared::from(Type::Str), "label".into())
            ]
            .into()
        );
        assert!(matches!(pattern("1 := 1").kind,
            PatternKind::Literal(value) if matches!(&value.kind, ExprKind::Integer(raw) if raw == "1")));
        for (text, expected) in [("-1 := -1", "1"), ("-0xff := -255", "0xff")] {
            let PatternKind::Literal(value) = pattern(text).kind else {
                panic!("Expected an integer pattern.");
            };
            assert!(matches!(value.kind, ExprKind::Unary(op, value)
                if op == "-" && matches!(&value.kind, ExprKind::Integer(raw) if raw == expected)));
        }
        assert!(matches!(pattern("true := true").kind,
            PatternKind::Literal(value) if matches!(value.kind, ExprKind::Boolean(true))));
        assert!(matches!(pattern("\"é\" := \"é\"").kind,
            PatternKind::Literal(value) if matches!(&value.kind, ExprKind::String(value) if value == "é")));
        let text = "<int x, [_, *str rest], {true, tail*}, A::B::leaf(-2)> := subject";
        let parsed = pattern(text);
        assert_eq!(parsed.span.start, 0);
        assert_eq!(parsed.span.end, text.find(":=").unwrap());
        let PatternKind::Tuple(fields) = parsed.kind else {
            panic!("Expected a tuple pattern.");
        };
        assert_eq!(fields.len(), 4);
        assert!(matches!(&fields[0].kind, PatternKind::Typed(Type::Int, name) if name == "x"));
        assert!(matches!(&fields[1].kind, PatternKind::List(items) if items.len() == 2));
        assert!(matches!(&fields[2].kind, PatternKind::Set(items) if items.len() == 2));
        assert!(
            matches!(&fields[3].kind, PatternKind::Constructor(name, items, _)
            if name == "A::B::leaf" && items.len() == 1)
        );
        assert!(matches!(pattern("empty() := empty()").kind,
            PatternKind::Constructor(name, items, _) if name == "empty" && items.is_empty()));
        for text in ["[] := []", "{} := {}", "[x] := [1]", "{x} := {1}"] {
            pattern(text);
        }
    }

    #[test]
    fn pattern_splices_are_distinct_from_expression_products() {
        let parser = CommandParser::new();
        let ExprKind::Match(pattern, _, false) =
            expression(&parser, "[*int xs, *ys, *_, zs*, _*] := [1,2,3]").kind
        else {
            panic!("Expected a match.");
        };
        let PatternKind::List(items) = pattern.kind else {
            panic!("Expected a list pattern.");
        };
        assert_eq!(items.len(), 5);
        for item in &items {
            assert!(matches!(item.kind, PatternKind::Splice(_)));
        }
        assert!(matches!(&items[0].kind, PatternKind::Splice(inner)
            if matches!(&inner.kind, PatternKind::Typed(Type::Int, name) if name == "xs")));
        assert!(matches!(&items[2].kind, PatternKind::Splice(inner)
            if matches!(inner.kind, PatternKind::Wildcard)));
        assert!(matches!(&items[4].kind, PatternKind::Splice(inner)
            if matches!(inner.kind, PatternKind::Wildcard)));
        assert!(matches!(expression(&parser, "xs * ys").kind,
            ExprKind::Binary(op, _, _) if op == "*"));
        assert!(matches!(expression(&parser, "x < y").kind,
            ExprKind::Binary(op, _, _) if op == "<"));
        for text in ["*xs := []", "xs* := []"] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Match(pattern, _, false)
                if matches!(pattern.kind, PatternKind::Splice(_)))
            );
        }
    }

    #[test]
    fn pattern_generators_and_if_conditions_use_clauses() {
        let parser = CommandParser::new();
        for text in [
            "for([x] <- [[1]]);",
            "for({x, *rest} <- [{1}]);",
            "for(<int x, y> <- [<1,2>]);",
            "for(leaf(x) <- [leaf(1)]);",
        ] {
            let StmtKind::For { clauses, .. } = statement(&parser, text).kind else {
                panic!("Expected a for statement.");
            };
            assert!(matches!(&clauses[..], [Clause::Bind { .. }]));
        }
        parse(&parser, "[x | <x,y> <- []]");
        parse(&parser, "any(leaf(x) <- [])");
        let StmtKind::If(clauses, _, Some(_)) =
            statement(&parser, "if(int x := 3, x > 2, <y,z> <- [<1,2>]) ; else ;").kind
        else {
            panic!("Expected an if statement.");
        };
        assert_eq!(clauses.len(), 3);
        assert!(
            matches!(&clauses[0], Clause::Filter(Expr { kind: ExprKind::Match(pattern, _, false), .. })
            if matches!(&pattern.kind, PatternKind::Typed(Type::Int, name) if name == "x"))
        );
        assert!(
            matches!(&clauses[1], Clause::Filter(Expr { kind: ExprKind::Binary(op, _, _), .. }) if op == ">")
        );
        assert!(matches!(
            &clauses[2],
            Clause::Bind {
                pattern: Pattern {
                    kind: PatternKind::Tuple(_),
                    ..
                },
                ..
            }
        ));
        let StmtKind::While(clauses, _) = statement(&parser, "while(x <- [1,2], x > 1);").kind
        else {
            panic!("Expected a while statement.");
        };
        assert!(matches!(
            &clauses[..],
            [Clause::Bind { .. }, Clause::Filter(_)]
        ));
    }

    #[test]
    fn matches_use_non_associative_priority_and_explicit_rejections() {
        let parser = CommandParser::new();
        assert!(matches!(
            expression(&parser, "x !:= 3").kind,
            ExprKind::Match(_, _, true)
        ));
        let ExprKind::Binary(op, left, _) = expression(&parser, "x := a ? b && true").kind else {
            panic!("Expected a conjunction.");
        };
        assert_eq!(op, "&&");
        assert!(matches!(left.kind, ExprKind::Match(_, value, false)
            if matches!(value.kind, ExprKind::Otherwise(_, _))));
        parse(&parser, "!(x := 3)");
        parse(&parser, "<x,y> := <1,2> && x < y");
        assert!(matches!(
            expression(&parser, "!x := 1").kind,
            ExprKind::Match(pattern, _, false) if matches!(pattern.kind, PatternKind::Anti(_))
        ));
        // Rascal.rsc Pattern.map: the pinned interpreter parses `(x:y)` as a map pattern.
        assert!(matches!(
            expression(&parser, "(x:y) := ()").kind,
            ExprKind::Match(pattern, _, false) if matches!(&pattern.kind, PatternKind::Map(m) if m.len() == 1)
        ));
        for text in [
            "x := y := 1",
            "x !:= y := 1",
            "1 + 2 := 3",
            "f(x)(y) := f(1)",
        ] {
            let error = parser
                .parse("test:///unsupported", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "UnsupportedSyntax", "{text}: {error:?}");
            assert_eq!(error.location.source, "test:///unsupported");
        }
        for text in [r#""a<x>" := "a1""#, r#""é<x>" := "é1""#] {
            let ExprKind::Match(pattern, _, false) = expression(&parser, text).kind else {
                panic!("Expected a string match.")
            };
            assert!(
                matches!(&pattern.kind,PatternKind::Literal(expression) if matches!(expression.kind,ExprKind::Interpolated(_)))
            );
        }
    }

    #[test]
    fn comprehensions_quantifiers_and_reducers() {
        let parser = CommandParser::new();
        let ExprKind::Comprehension {
            kind,
            results,
            map_value,
            clauses,
        } = expression(&parser, "[x, -x, *[x] | x <- [1,2], y <- [3], x < -y]").kind
        else {
            panic!("Expected a list comprehension.");
        };
        assert!(matches!(kind, CollectionKind::List));
        assert_eq!(results.len(), 3);
        assert!(matches!(&results[2].kind, ExprKind::Splice(_)));
        assert!(map_value.is_none());
        assert_eq!(clauses.len(), 3);
        assert!(
            matches!(&clauses[2], Clause::Filter(Expr { kind: ExprKind::Binary(op, _, _), .. }) if op == "<")
        );
        assert!(matches!(expression(&parser, "{x,y | x <- [], true}").kind,
            ExprKind::Comprehension {kind: CollectionKind::Set, results, ..} if results.len() == 2));
        assert!(
            matches!(expression(&parser, "(x:x*x | int x <- [1..3])").kind,
            ExprKind::Comprehension {kind: CollectionKind::Map, results, map_value: Some(_), ..} if results.len() == 1)
        );
        for (text, expected) in [
            ("any(x <- [], false)", false),
            ("all(true, int _ := 1)", true),
        ] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Quantifier {all, clauses} if all == expected && clauses.len() == 2)
            );
        }
        let ExprKind::Reducer {
            initial,
            result,
            clauses,
        } = expression(&parser, "(0 | it + x | x <- [1..5], true)").kind
        else {
            panic!("Expected a reducer.");
        };
        assert!(matches!(initial.kind, ExprKind::Integer(_)));
        assert!(
            matches!(result.kind, ExprKind::Binary(_, left, _) if matches!(&left.kind, ExprKind::Name(name) if name == "it"))
        );
        assert_eq!(clauses.len(), 2);
        for name in ["it", "item", "it1", "anywhere", "alligator"] {
            assert!(
                matches!(expression(&parser, name).kind, ExprKind::Name(actual) if actual == name)
            );
        }
        assert!(matches!(
            expression(&parser, "x<-1").kind,
            ExprKind::Enumerate(_, _)
        ));
        for text in [
            "[x |]",
            "[|true]",
            "(x:y,z:1 | true)",
            "any()",
            "all()",
            "(0 | it |)",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn nested_interpolation_uses_expression_grammar_and_source_spans() {
        let parser = CommandParser::new();
        let text = r#""λ<"a<1+2>b">/<[x | x <- [1], true]>""#;
        let ExprKind::Interpolated(parts) = expression(&parser, text).kind else {
            panic!("Expected interpolation.");
        };
        assert_eq!(parts.len(), 5);
        assert!(
            matches!(&parts[0], StringPart::Text {value, indent, kind: StringTextKind::Pre, ..} if value == "λ" && indent.is_empty())
        );
        let StringPart::Expression(nested) = &parts[1] else {
            panic!("Expected a nested string.");
        };
        assert!(matches!(nested.kind, ExprKind::Interpolated(_)));
        assert_eq!(
            text.chars()
                .skip(nested.span.start)
                .take(nested.span.end - nested.span.start)
                .collect::<String>(),
            r#""a<1+2>b""#
        );
        assert!(matches!(
            &parts[3],
            StringPart::Expression(Expr {
                kind: ExprKind::Comprehension { .. },
                ..
            })
        ));
        assert!(
            matches!(&parts[4], StringPart::Text {value, kind: StringTextKind::Post, ..} if value.is_empty())
        );
        assert!(parser
            .parse("test:///invalid", r#""<>""#, &|| false)
            .is_err());
    }

    #[test]
    fn template_forms_preserve_statement_sequences_and_recursion() {
        let parser = CommandParser::new();
        for (text, expected) in [
            (r#""<if(true){>yes<}>""#, "if"),
            (r#""<if(false){>yes<}else{>no<}>""#, "ifelse"),
            (r#""<for(x <- [1,2], true){>v<x><}>""#, "for"),
            (r#""<while(n>0){>x< n-=1; }>""#, "while"),
            (r#""<do{ n-=1;>x<n><}while(n>0)>""#, "do"),
        ] {
            let ExprKind::Interpolated(parts) = expression(&parser, text).kind else {
                panic!("Expected interpolation.");
            };
            assert!(
                matches!(&parts[0], StringPart::Text { value, kind: StringTextKind::Pre, .. } if value.is_empty())
            );
            let StringPart::Template(template) = &parts[1] else {
                panic!("Expected a template.");
            };
            let actual = match template {
                StringTemplate::If {
                    else_body: None, ..
                } => "if",
                StringTemplate::If {
                    else_body: Some(_), ..
                } => "ifelse",
                StringTemplate::For { clauses, .. } => {
                    assert_eq!(clauses.len(), 2);
                    "for"
                }
                StringTemplate::While { body, .. } => {
                    assert_eq!(body.after.len(), 1);
                    "while"
                }
                StringTemplate::DoWhile { body, .. } => {
                    assert_eq!(body.before.len(), 1);
                    "do"
                }
            };
            assert_eq!(actual, expected);
        }
        let text = r#""<for(x <- [1]){int n=1; n+=1;>a<if(n>0){>b<}>c< n-=1; n-=1;}>""#;
        let ExprKind::Interpolated(parts) = expression(&parser, text).kind else {
            panic!();
        };
        let StringPart::Template(StringTemplate::For { body, .. }) = &parts[1] else {
            panic!();
        };
        assert_eq!(body.before.len(), 2);
        assert_eq!(body.after.len(), 2);
        assert!(matches!(
            &body.parts[1],
            StringPart::Template(StringTemplate::If { .. })
        ));
        assert!(matches!(
            &body.parts[0],
            StringPart::Text {
                kind: StringTextKind::Middle,
                ..
            }
        ));
        assert_eq!(text.chars().nth(body.before[0].span.start), Some('i'));
        assert_eq!(text.chars().nth(body.after[0].span.start), Some('n'));
    }

    #[test]
    fn string_decoding_preserves_escapes_margins_indentation_and_whitespace() {
        let parser = CommandParser::new();
        for (text, expected) in [
            ("\"first\n  'second\"", "first\nsecond"),
            ("\"first\n  \\'second  \"", "first\n  'second  "),
            ("\"first\n  \"", "first\n  "),
            (r#""\u0041\U000042\a43""#, "ABC"),
            (r#""\uD83D\uDE00\U01F600""#, "😀😀"),
            (r#""\u005c""#, "\\"),
            (r#""\"\'\\\<\>\b\f\n\r\t""#, "\"'\\<>\u{8}\u{c}\n\r\t"),
            ("\"α😀\n\"", "α😀\n"),
        ] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::String(actual) if actual == expected),
                "{text}"
            );
        }
        let text = "\"a\n  '\tλ<1>\n 'next<2>end\"";
        let ExprKind::Interpolated(parts) = expression(&parser, text).kind else {
            panic!();
        };
        assert!(
            matches!(&parts[0], StringPart::Text {value, indent, kind: StringTextKind::Pre, ..} if value == "a\n\tλ" && indent == "\t ")
        );
        assert!(
            matches!(&parts[2], StringPart::Text {value, indent, kind: StringTextKind::Middle, ..} if value == "\nnext" && indent == "    ")
        );
        assert!(
            matches!(&parts[4], StringPart::Text {value, indent, kind: StringTextKind::Post, ..} if value == "end" && indent.is_empty())
        );
        let ExprKind::Interpolated(parts) = expression(&parser, "\"\n  \\'x<1>\"").kind else {
            panic!();
        };
        assert!(
            matches!(&parts[0], StringPart::Text {value, indent, ..} if value == "\n  'x" && indent.is_empty())
        );
        assert!(parser
            .parse("test:///invalid", r#""literal>""#, &|| false)
            .is_err());
        assert!(parser
            .parse("test:///invalid", r#""literal'""#, &|| false)
            .is_err());
    }

    #[test]
    fn visit_strategies_cases_and_precedence() {
        let parser = CommandParser::new();
        for (prefix, strategy) in [
            ("", VisitStrategy::Default),
            ("bottom-up ", VisitStrategy::BottomUp),
            ("top-down ", VisitStrategy::TopDown),
            ("bottom-up-break ", VisitStrategy::BottomUpBreak),
            ("top-down-break ", VisitStrategy::TopDownBreak),
            ("innermost ", VisitStrategy::Innermost),
            ("outermost ", VisitStrategy::Outermost),
        ] {
            let text = format!(
                "({prefix}visit([1]) {{ case int n => n + 1 when n > 0, n < 5 case 0 => 1 }}) == [2]"
            );
            let ExprKind::Binary(op, left, _) = expression(&parser, &text).kind else {
                panic!("Expected a comparison.");
            };
            assert_eq!(op, "==");
            let ExprKind::Visit {
                label,
                strategy: actual,
                subject,
                cases,
            } = left.kind
            else {
                panic!("Expected a visit.");
            };
            assert_eq!(label, None);
            assert_eq!(actual, strategy);
            assert!(matches!(subject.kind, ExprKind::List(_)));
            assert_eq!(cases.len(), 2);
            assert!(
                matches!(&cases[0].pattern, Some(Pattern { kind: PatternKind::Typed(Type::Int, name), .. }) if name == "n")
            );
            assert!(matches!(
                &cases[0].guard[..],
                [Clause::Filter(_), Clause::Filter(_)]
            ));
            assert!(matches!(
                cases[0].body,
                VisitCaseBody::Rewrite(Expr {
                    kind: ExprKind::Binary(..),
                    ..
                })
            ));
            assert!(cases[1].guard.is_empty());
        }
        parse(&parser, "f(visit(1){case 1 => 2})");
        parse(&parser, "visit(1){case 1 => visit(2){case 2 => 3}} == 3");
        parse(&parser, "visit(1){case 1 => 2}[0]");
    }

    #[test]
    fn visit_actions_labels_and_spans() {
        let parser = CommandParser::new();
        let text = "rewrite: top-down visit([1]) { case int n: { insert rewrite: n * 2; } default: insert 0; }";
        let StmtKind::Expr(expr) = statement(&parser, text).kind else {
            panic!("Expected a visit statement.");
        };
        assert_eq!(
            expr.span,
            Span {
                start: 0,
                end: text.len()
            }
        );
        let ExprKind::Visit {
            label,
            strategy,
            subject,
            cases,
        } = expr.kind
        else {
            panic!("Expected a visit expression.");
        };
        assert_eq!(label.as_deref(), Some("rewrite"));
        assert_eq!(strategy, VisitStrategy::TopDown);
        assert_eq!(&text[subject.span.start..subject.span.end], "[1]");
        assert!(cases.iter().all(|case| case.guard.is_empty()));
        let VisitCaseBody::Action(body) = &cases[0].body else {
            panic!("Expected an action.");
        };
        let StmtKind::Block(items) = &body[0].kind else {
            panic!("Expected a block.");
        };
        assert!(
            matches!(&items[0].kind, StmtKind::Insert(Some(target), value)
            if target == "rewrite" && matches!(value.kind, StmtKind::Expr(_)))
        );
        assert_eq!(
            &text[cases[0].span.start..cases[0].span.end],
            "case int n: { insert rewrite: n * 2; } "
        );
        assert!(cases[1].pattern.is_none());
        assert!(matches!(&cases[1].body, VisitCaseBody::Action(body)
            if matches!(&body[..], [Stmt { kind: StmtKind::Insert(None, _), .. }])));
        parse(
            &parser,
            "list[int] result = rewrite: visit([1]){case int n: insert rewrite: n;};",
        );
        parse(&parser, "{ x = visit(1){case 1 => 2} return x; }");
        parse(&parser, "{ visit(1){default: ;}; }");
        parse(
            &parser,
            r"\visit-label: visit(1){case 1: insert \visit-label: 2;}",
        );
    }

    #[test]
    fn statement_operands_exclude_direct_declarations() {
        let parser = CommandParser::new();
        for keyword in ["return", "append", "insert"] {
            parse(&parser, &format!("{{ {keyword} N + D; }}"));
            assert!(parser
                .parse(
                    "test:///invalid",
                    &format!("{{ {keyword} int n = 1; }}"),
                    &|| false,
                )
                .is_err());
            parse(&parser, &format!("{{ {keyword} {{ int n = 1; n; }} }}"));
        }
    }

    #[test]
    fn accumulating_operands_targets_and_terminators() {
        let parser = CommandParser::new();
        for operand in [
            "for(x <- [1,2]) append x;",
            "while(false) append 1;",
            "do append 1; while(false);",
        ] {
            let text = format!("{{ xs = result: {operand} return xs; }}");
            let StmtKind::Block(items) = statement(&parser, &text).kind else {
                panic!("Expected a block.");
            };
            assert_eq!(items.len(), 2);
            let StmtKind::Assign(
                _,
                _,
                Expr {
                    kind: ExprKind::Statement(body),
                    ..
                },
            ) = &items[0].kind
            else {
                panic!("Expected a statement operand.");
            };
            let StmtKind::Labeled(label, body) = &body.kind else {
                panic!("Expected a labeled loop.");
            };
            assert_eq!(label, "result");
            assert_eq!(text[body.span.start..body.span.end].trim_end(), operand);
            assert!(matches!(items[1].kind, StmtKind::Return(_)));
            parse(&parser, &format!("{{ xs = {operand}; return xs; }}"));
            parse(&parser, &format!("append {operand}"));
            parse(&parser, &format!("return {operand}"));
        }
        let StmtKind::Append(target, body) = statement(&parser, "append result: 1;").kind else {
            panic!("Expected append.");
        };
        assert_eq!(target.as_deref(), Some("result"));
        assert!(matches!(body.kind, StmtKind::Expr(_)));
        assert!(matches!(
            statement(&parser, "append 1;").kind,
            StmtKind::Append(None, _)
        ));
        assert!(matches!(
            statement(&parser, "insert 1;").kind,
            StmtKind::Insert(None, _)
        ));
        assert!(
            matches!(statement(&parser, "break result;").kind, StmtKind::Break(Some(name)) if name == "result")
        );
        assert!(
            matches!(statement(&parser, "continue result;").kind, StmtKind::Continue(Some(name)) if name == "result")
        );
        parse(&parser, "append append 1;");
        parse(&parser, "insert return 1;");
        parse(&parser, "for(x <- [1]) append if(true) 1; else 2;");
        parse(&parser, "for(x <- [1]) if(true) append x; else append 0;");
        parse(&parser, "{ xs = { for(x <- [1]) append x; }; }");
    }

    #[test]
    fn labeled_conditions_switches_and_blocks_use_the_shared_wrapper() {
        let parser = CommandParser::new();
        for (text, expected) in [
            (
                "choice: if(x <- [1,2,3]) { if(x<3) fail choice; result=x; }",
                "if",
            ),
            ("choice: if(true) 1; else 2;", "if"),
            (
                "choice: switch(1){case 1: fail choice; default: ;}",
                "switch",
            ),
            ("choice: { fail choice; }", "block"),
        ] {
            let statement = statement(&parser, text);
            assert_eq!(
                statement.span,
                Span {
                    start: 0,
                    end: text.len()
                }
            );
            let StmtKind::Labeled(label, body) = statement.kind else {
                panic!("Expected a labeled statement.");
            };
            assert_eq!(label, "choice");
            assert_eq!(body.span.start, "choice: ".len());
            assert!(match expected {
                "if" => matches!(body.kind, StmtKind::If(..)),
                "switch" => matches!(body.kind, StmtKind::Switch(..)),
                "block" => matches!(body.kind, StmtKind::Block(..)),
                _ => unreachable!(),
            });
        }
        let StmtKind::Labeled(_, outer) =
            statement(&parser, "outer: if(true) inner: if(false) 1; else 2;").kind
        else {
            panic!("Expected a labeled if.");
        };
        let StmtKind::If(_, inner, None) = outer.kind else {
            panic!("Expected an unmatched outer if.");
        };
        let StmtKind::Labeled(_, inner) = inner.kind else {
            panic!("Expected a labeled inner if.");
        };
        assert!(matches!(inner.kind, StmtKind::If(_, _, Some(_))));
        parse(
            &parser,
            "(int(){int result=0;choice: if(x<-[1,2,3]){if(x<3) fail choice;result=x;}return result;})();",
        );
        parse(&parser, "{ result = choice: { 1; } return result; }");
        parse(
            &parser,
            "{ result = choice: if(true) 1; else 2; return result; }",
        );
        for text in [
            "choice: {}",
            "choice: 1;",
            "choice: return 1;",
            "choice: switch(1){case int n when n>0: ;}",
        ] {
            assert!(
                parser
                    .parse("test:///invalid-label", text, &|| false)
                    .is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn map_generators_keep_the_existing_clause_interface() {
        let parser = CommandParser::new();
        let StmtKind::For { clauses, .. } = statement(
            &parser,
            r#"for(str key <- ("a":1,"b":2), true) append key;"#,
        )
        .kind
        else {
            panic!("Expected a loop.");
        };
        assert!(matches!(&clauses[..], [Clause::Bind {
            pattern: Pattern { kind: PatternKind::Typed(Type::Str, name), .. },
            iterable: Expr { kind: ExprKind::Map(entries), .. }, ..
        }, Clause::Filter(_)] if name == "key" && entries.len() == 2));
        parse(&parser, r#"[key | key <- ("a":1)]"#);
        parse(&parser, r#"{key | key <- ("a":1)}"#);
        parse(&parser, r#"(key:1 | key <- ("a":1))"#);
        parse(&parser, r#"(0 | it + 1 | key <- ("a":1))"#);
        parse(&parser, r#"any(key <- ("a":1), key == "a")"#);
    }

    #[test]
    fn traversal_invalid_syntax_and_incomplete_input() {
        let parser = CommandParser::new();
        for text in [
            "visit(1){}",
            "visit(1){case int n when n>0: ;}",
            "visit(1){case int n when n>0 => n}",
            "visit(1){case int n => n;}",
            "visit(1){default => 1}",
            "visit(1){default: 1}",
            "visit(1){case int n => n when}",
            "switch(1){case int n when n>0: ;}",
            "append result 1;",
            "insert result 1;",
            "break result:;",
            "continue result:;",
            "append int x;",
            "insert int f() = 1;",
            "{ xs = for(x <- [1]) append x }",
        ] {
            let error = parser
                .parse("test:///traversal-invalid", text, &|| false)
                .unwrap_err();
            assert!(
                matches!(
                    error.kind.as_str(),
                    "UnsupportedSyntax" | "IncompleteInput" | "SyntaxError"
                ),
                "{text}: {error:?}"
            );
            assert_eq!(error.location.source, "test:///traversal-invalid");
            assert!(error.location.offset <= text.chars().count());
        }
        for text in [
            "visit(1){case int n =>",
            "outermost visit(1){case int n => n when",
            "append result:",
            "xs = result: for(x <- [1]) append",
        ] {
            let error = parser
                .parse("test:///traversal-incomplete", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "IncompleteInput", "{text}: {error:?}");
            assert_eq!(error.location.offset, text.chars().count());
        }
        let text = r#"{ str s = "é"; visit([1]){case int n => @} }"#;
        let error = parser
            .parse("test:///unicode-traversal", text, &|| false)
            .unwrap_err();
        assert_eq!(
            error.location.offset,
            text[..text.find('@').unwrap()].chars().count()
        );
        assert_eq!(error.location.source, "test:///unicode-traversal");
    }

    #[test]
    fn selected_upstream_accumulation_and_visit_functions_parse() {
        let parser = CommandParser::new();
        let accumulating =
            include_str!("../stdlib/lang/rascal/tests/functionality/Accumulating.rsc");
        let mut count = 0;
        for part in accumulating.split("test bool ").skip(1) {
            // The selected upstream functions have block bodies and no trailing declarations.
            let end = part.rfind('}').unwrap();
            parse(&parser, &format!("bool {}", &part[..=end]));
            count += 1;
        }
        assert_eq!(count, 12);
        let visits = include_str!("../stdlib/lang/rascal/tests/functionality/Visit1.rsc");
        for name in [
            "visit1a", "visit1b", "visit2a", "visit2b", "visit3a", "visit3b", "visit4a", "visit4b",
        ] {
            let start = visits.find(&format!("test bool {name}(")).unwrap();
            let rest = &visits[start + "test ".len()..];
            let end = rest.find("\ntest ").unwrap_or(rest.len());
            parse(&parser, rest[..end].trim());
        }
    }

    #[test]
    fn data_targets_do_not_select_an_ambiguous_label_assignment() {
        let parser = CommandParser::new();
        // DataTarget and the operand Label both accept this name and colon.
        for text in [
            "append target: for(x <- [1]) append x;",
            "insert target: visit(1){case 1 => 2}",
        ] {
            assert_eq!(
                parser
                    .parse("test:///target-label", text, &|| false)
                    .unwrap_err()
                    .kind,
                "Ambiguity"
            );
        }
    }

    #[test]
    fn traversal_conversion_can_be_interrupted() {
        use std::cell::Cell;
        let parser = CommandParser::new();
        let text = "visit([1]){case int n => n when n>0 case 0: insert 1; default: ;}";
        let forest = parser
            .grammar
            .parse("test:///traversal-interrupt", text)
            .unwrap();
        for limit in [0, 3, 8, 12] {
            let polls = Cell::new(0);
            let interrupt = || {
                polls.set(polls.get() + 1);
                polls.get() > limit
            };
            let reader = Reader {
                grammar: &parser.grammar,
                forest: &forest,
                interrupt: &interrupt,
            };
            assert_eq!(
                reader.command(forest.root()).unwrap_err().kind,
                "Interrupted"
            );
        }
        assert_eq!(
            parser
                .parse("test:///traversal-interrupt", text, &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
    }

    #[test]
    fn selected_unchanged_language_exercise_functions_parse() {
        let parser = CommandParser::new();
        let fixture = include_str!(
            "../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc"
        );
        for name in [
            "stringEscapes",
            "stringMargin",
            "interpolation",
            "templateIf",
            "templateIfElse",
            "templateFor",
            "templateWhile",
            "templateDoWhile",
            "comprehensions",
            "quantifiers",
            "reducers",
            "nestedGenerators",
            "loopsAndLabels",
            "failAndBacktracking",
            "accumulatingStatements",
            "visitDefault",
            "visitTopDown",
            "visitBottomUp",
            "visitTopDownBreak",
            "visitBottomUpBreak",
            "visitInnermost",
            "visitOutermost",
            "visitActions",
        ] {
            let prefix = format!("test bool {name}()");
            let start = fixture.find(&prefix).unwrap();
            let rest = &fixture[start + "test ".len()..];
            let end = rest.find("\ntest ").unwrap_or(rest.len());
            let function = rest[..end].split("\n//").next().unwrap().trim();
            assert!(
                matches!(parse(&parser, function), Command::Function { .. }),
                "{name}"
            );
        }
    }

    #[test]
    fn cancellation_after_recognition_stops_before_ast_conversion() {
        use std::cell::Cell;

        let parser = CommandParser::new();
        let source = "test:///late-interrupt";
        let text = "\"<for(x <- [1,2]){>value=<x><}>\"";
        let recognition_polls = Cell::new(0);
        parser
            .grammar
            .parse_with_interrupt(source, text, &|| {
                recognition_polls.set(recognition_polls.get() + 1);
                false
            })
            .unwrap();

        // Request cancellation at the last recognition poll, then after the next poll.
        // These requests stop before and after ambiguity inspection, respectively.
        for extra_polls in [0, 1] {
            let polls = Cell::new(0);
            let requested = Cell::new(false);
            let diagnostic = parser
                .parse(source, text, &|| {
                    if requested.get() {
                        return true;
                    }
                    polls.set(polls.get() + 1);
                    if polls.get() == recognition_polls.get() + extra_polls {
                        requested.set(true);
                    }
                    false
                })
                .unwrap_err();
            assert!(requested.get());
            assert_eq!(diagnostic.kind, "Interrupted");
            assert_eq!(diagnostic.location.source, source);
            assert_eq!(diagnostic.location.offset, 0);
            assert_eq!(diagnostic.location.length, text.chars().count());
        }
        assert!(matches!(parse(&parser, text), Command::Expression(_)));
    }

    #[test]
    fn cancellation_stops_each_string_scan() {
        use std::cell::Cell;

        let parser = CommandParser::new();
        let content = "x".repeat(128);
        let text = format!("\"{content}\"");
        let forest = parser.grammar.parse("test:///string-scan", text).unwrap();
        for scan in 0..3 {
            let polls = Cell::new(0);
            let interrupt = || {
                polls.set(polls.get() + 1);
                polls.get() > 32
            };
            let reader = Reader {
                grammar: &parser.grammar,
                forest: &forest,
                interrupt: &interrupt,
            };
            let diagnostic = match scan {
                0 => reader.decode_string_base(forest.root()),
                1 => reader.string_indent(forest.root(), &content),
                2 => reader.remove_string_margins(forest.root(), &content),
                _ => unreachable!(),
            }
            .unwrap_err();
            assert_eq!(polls.get(), 33);
            assert_eq!(diagnostic.kind, "Interrupted");
            assert_eq!(diagnostic.location.source, "test:///string-scan");
            assert_eq!(diagnostic.location.offset, 0);
            assert_eq!(diagnostic.location.length, content.len() + 2);
        }
    }

    #[test]
    fn new_syntax_keeps_diagnostics_and_interruption() {
        let parser = CommandParser::new();
        for text in [
            "[x | x <-",
            "any(x <- []",
            "(0 | it | x <-",
            "\"a<1",
            "\"<if(true){>x<}",
        ] {
            let diagnostic = parser
                .parse("test:///partial", text, &|| false)
                .unwrap_err();
            assert_eq!(diagnostic.kind, "IncompleteInput", "{text}: {diagnostic:?}");
            assert_eq!(diagnostic.location.offset, text.chars().count());
        }
        let diagnostic = parser
            .parse("test:///invalid", "[x | x <- [] @]", &|| false)
            .unwrap_err();
        assert_eq!(diagnostic.kind, "UnsupportedSyntax");
        assert_eq!(diagnostic.location.offset, 13);
        assert_eq!(
            parser
                .parse("test:///interrupt", "\"<for(x <- []){>x<}>\"", &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
    }

    #[test]
    fn collection_literals_and_ranges() {
        let parser = CommandParser::new();
        assert!(matches!(expression(&parser, "[]").kind, ExprKind::List(v) if v.is_empty()));
        assert!(matches!(expression(&parser, "{}").kind, ExprKind::Set(v) if v.is_empty()));
        assert!(matches!(expression(&parser, "()").kind, ExprKind::Map(v) if v.is_empty()));
        assert!(
            matches!(expression(&parser, "[1, [2], 3]").kind, ExprKind::List(v) if v.len() == 3)
        );
        assert!(matches!(expression(&parser, "{1, 2}").kind, ExprKind::Set(v) if v.len() == 2));
        assert!(
            matches!(expression(&parser, "(1:2, 3:[4])").kind, ExprKind::Map(v) if v.len() == 2)
        );
        assert!(
            matches!(expression(&parser, "<1, [2], (3:4)>").kind, ExprKind::Tuple(v) if v.len() == 3)
        );
        assert!(matches!(
            expression(&parser, "[lo + 1..hi - 1]").kind,
            ExprKind::Range(_, _)
        ));
        assert!(matches!(
            expression(&parser, "(1)").kind,
            ExprKind::Integer(_)
        ));
        for text in ["[1,]", "{1,}", "(1:)", "<>", "[1..]", "[..2]"] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn structured_and_function_types() {
        let parser = CommandParser::new();
        for (text, expected) in [
            ("list[int] xs;", Type::List(Shared::from(Type::Int))),
            ("set[str] xs;", Type::Set(Shared::from(Type::Str))),
            (
                "map[str,list[Nat]] xs;",
                Type::Map(
                    Shared::from(Type::Str),
                    Shared::from(Type::List(Shared::from(Type::Named("Nat".into())))),
                ),
            ),
            (
                "tuple[int,bool] xs;",
                Type::Tuple(vec![Type::Int, Type::Bool].into()),
            ),
            (
                "int(int,str) xs;",
                Type::Function(Shared::from(Type::Int), vec![Type::Int, Type::Str].into()),
            ),
            (
                "void() xs;",
                Type::Function(Shared::from(Type::Void), vec![].into()),
            ),
            ("value xs;", Type::Value),
            ("Nat xs;", Type::Named("Nat".into())),
        ] {
            let StmtKind::Declare(ty, variables) = statement(&parser, text).kind else {
                panic!("Expected an uninitialized declaration: {text}");
            };
            assert_eq!(ty, expected);
            assert!(matches!(&variables[..], [(name, None)] if name == "xs"));
            let source = format!("{} xs;", ty.name());
            assert!(
                matches!(statement(&parser, &source).kind, StmtKind::Declare(actual, _) if actual == ty)
            );
        }
        assert!(matches!(
            statement(&parser, "int(int) b = int(int x){return x+1;};").kind,
            StmtKind::Declare(Type::Function(_, _), variables)
                if matches!(&variables[..], [(_, Some(Expr { kind: ExprKind::Lambda { .. }, .. }))])
        ));
        assert!(matches!(
            statement(&parser, "list[int] xs = [];").kind,
            StmtKind::Declare(_, _)
        ));
        for text in [
            "integer x;",
            "map[int] x;",
            "list[int,str] x;",
            "tuple[] x;",
        ] {
            if text == "integer x;" {
                assert!(
                    matches!(statement(&parser, text).kind, StmtKind::Declare(Type::Named(n), _) if n == "integer")
                );
            } else {
                assert!(
                    parser.parse("test:///invalid", text, &|| false).is_err(),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn anonymous_named_and_nested_functions() {
        let parser = CommandParser::new();
        let ExprKind::Lambda {
            result,
            parameters,
            body,
            ..
        } = expression(&parser, "int(int x){return x+1;}").kind
        else {
            panic!("Expected a lambda.");
        };
        assert_eq!(result, Type::Int);
        assert!(
            matches!(&parameters[..], [Parameter { pattern: Pattern { kind: PatternKind::Typed(Type::Int, name), .. }, varargs: false, .. }] if name == "x")
        );
        assert!(matches!(body.kind, StmtKind::Block(_)));
        assert!(matches!(
            parse(&parser, "int add(int x, int y) = x+y;"),
            Command::Function {
                body: FunctionBody::Expression(_),
                ..
            }
        ));
        let Command::Function {
            body: FunctionBody::Block(block),
            ..
        } = parse(
            &parser,
            "int outer(int x){int inner(int y){return x+y;} return inner(1);}",
        )
        else {
            panic!("Expected a block function.");
        };
        let StmtKind::Block(statements) = &block.kind else {
            panic!("Expected a block.");
        };
        assert!(matches!(statements[0].kind, StmtKind::Function { .. }));
        assert!(matches!(statements[1].kind, StmtKind::Return(Some(_))));
        parse(&parser, "void f(){return;}");
        parse(&parser, "Nat(Nat) f = Nat(Nat x){return x;};");
        parse(&parser, "int(int) make() { return int(int x){return x;}; }");
        parse(&parser, "{ int f(int x) = x+1; f(2); }");
        for text in ["int(){}", "while(true){}", "if(true){}"] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn postfix_binds_before_unary_and_binary() {
        let parser = CommandParser::new();
        let ExprKind::Unary(op, operand) = expression(&parser, "-f(1)[0](2)").kind else {
            panic!("Expected a unary expression.");
        };
        assert_eq!(op, "-");
        let ExprKind::Call(callee, args) = operand.kind else {
            panic!("Expected a call.");
        };
        assert_eq!(args.len(), 1);
        assert!(matches!(callee.kind, ExprKind::Index(_, _)));
        assert!(matches!(
            expression(&parser, "(int(int x){return x;})(2)").kind,
            ExprKind::Call(_, _)
        ));
        let ExprKind::Binary(op, left, right) = expression(&parser, "1 + f(2)[0] * (-3)").kind
        else {
            panic!("Expected addition.");
        };
        assert_eq!(op, "+");
        assert!(matches!(left.kind, ExprKind::Integer(_)));
        assert!(matches!(right.kind, ExprKind::Binary(op, _, _) if op == "*"));
        let ExprKind::Binary(op, left, _) = expression(&parser, "1+2 in [3] == true").kind else {
            panic!("Expected equality.");
        };
        assert_eq!(op, "==");
        assert!(matches!(left.kind, ExprKind::Binary(op, _, _) if op == "in"));
        assert!(
            matches!(expression(&parser, "x notin []").kind, ExprKind::Binary(op, _, _) if op == "notin")
        );
        parse(&parser, "inside(notinside)");
        for text in [
            "1 inside",
            "1 notinside",
            "x inlist",
            "1in []",
            "1notin []",
            "1<2<3",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn chained_assignments_are_right_associative_statements() {
        let parser = CommandParser::new();
        let outer = statement(&parser, "a += b *= c = 3;");
        let StmtKind::Assign(_, op, rhs) = outer.kind else {
            panic!("Expected an assignment.")
        };
        assert_eq!(op, "+=");
        let ExprKind::Statement(inner) = rhs.kind else {
            panic!("Expected a statement operand.")
        };
        let StmtKind::Assign(_, op, rhs) = inner.kind else {
            panic!("Expected an assignment.")
        };
        assert_eq!(op, "*=");
        let ExprKind::Statement(inner) = rhs.kind else {
            panic!("Expected a statement operand.")
        };
        assert!(matches!(inner.kind, StmtKind::Assign(_, ref op, _) if op == "="));
        for code in ["a = b = 3;;", "(a = 3);", "a %= 3;"] {
            assert!(
                parser.parse("test:///invalid", code, &|| false).is_err(),
                "{code}"
            );
        }
    }

    #[test]
    fn control_statements_and_assignments() {
        let parser = CommandParser::new();
        assert!(matches!(
            statement(&parser, "if(true){;}else{;}").kind,
            StmtKind::If(_, _, Some(_))
        ));
        assert!(matches!(
            statement(&parser, "if(false){;}").kind,
            StmtKind::If(_, _, None)
        ));
        parse(&parser, "if(true){if(false){;}else{;}}else{;}");
        assert!(matches!(
            statement(&parser, "for(int x <- [1..3]){continue;}").kind,
            StmtKind::For { clauses, .. } if matches!(&clauses[..], [Clause::Bind { pattern: Pattern { kind: PatternKind::Typed(Type::Int, _), .. }, .. }])
        ));
        assert!(matches!(
            statement(&parser, "for(x <- [1,2]){break;}").kind,
            StmtKind::For { clauses, .. } if matches!(&clauses[..], [Clause::Bind { pattern: Pattern { kind: PatternKind::Name(_), .. }, .. }])
        ));
        assert!(matches!(
            statement(&parser, "while(true){break;}").kind,
            StmtKind::While(_, _)
        ));
        assert!(matches!(
            statement(&parser, "return;").kind,
            StmtKind::Return(None)
        ));
        assert!(matches!(
            statement(&parser, "continue;").kind,
            StmtKind::Continue(None)
        ));
        assert!(matches!(
            statement(&parser, "break;").kind,
            StmtKind::Break(None)
        ));
        for op in ["=", "+=", "-=", "*=", "/="] {
            let text = format!("items[1][2] {op} 3;");
            assert!(
                matches!(statement(&parser, &text).kind, StmtKind::Assign(Assignable { kind: AssignableKind::Index(target, _), .. }, actual, _)
                    if matches!(&target.kind, AssignableKind::Index(root, _) if matches!(&root.kind, AssignableKind::Name(name) if name == "items")) && actual == op)
            );
            let text = format!("item {op} 3;");
            assert!(
                matches!(statement(&parser, &text).kind, StmtKind::Assign(Assignable { kind: AssignableKind::Name(name), .. }, actual, _) if name == "item" && actual == op)
            );
        }
        for text in [
            "if(true){;}elsewhere{;}",
            "forx(int x <- []){;}",
            "returnx 1;",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn data_declarations_and_constructor_calls() {
        let parser = CommandParser::new();
        let text = "data Nat = zero() | succ(Nat prev);";
        let Command::Data {
            name,
            constructors,
            span,
            ..
        } = parse(&parser, text)
        else {
            panic!("Expected a data declaration.");
        };
        assert_eq!(name, "Nat");
        assert_eq!(constructors.len(), 2);
        assert_eq!(constructors[0].0, "zero");
        assert!(constructors[0].1.is_empty());
        assert_eq!(constructors[1].0, "succ");
        let fields = &constructors[1].1;
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].ty, Type::Named("Nat".into()));
        assert_eq!(fields[0].name, "prev");
        assert!(fields[0].default.is_none());
        assert_eq!(
            fields[0].span,
            Span {
                start: text.rfind("Nat").unwrap(),
                end: text.rfind("Nat").unwrap() + 3
            }
        );
        assert_eq!(
            span,
            Span {
                start: 0,
                end: text.chars().count()
            }
        );
        parse(&parser, "data Pair = pair(int left, list[Nat] right);");
        assert!(matches!(
            expression(&parser, "succ(zero())").kind,
            ExprKind::Call(_, _)
        ));
        parse(&parser, "Nat n = zero();");
        for text in [
            "data Nat = ;",
            "data Nat = zero;",
            "data Nat = zero() |;",
            "dataNat = zero() | succ(Nat prev);",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn abstract_data_declarations_preserve_source_spans() {
        // Rascal.rsc: Declaration.dataAbstract and Declaration.data.
        let parser = CommandParser::new();
        for (text, expected) in [("data T;", "T"), (r"data \if ; // layout", "if")] {
            let Command::Data {
                name,
                constructors,
                span,
                ..
            } = parse(&parser, text)
            else {
                panic!("Expected a data declaration.");
            };
            assert_eq!(name, expected);
            assert!(constructors.is_empty());
            assert_eq!(
                span,
                Span {
                    start: 0,
                    end: text.chars().count()
                }
            );
        }
        assert!(parser
            .parse("test:///data", "data T = ;", &|| false)
            .is_err());
    }

    #[test]
    fn selectors_retain_names_integer_spelling_and_order() {
        // Rascal.rsc: Expression.fieldProject and Field use IntegerLiteral or Name.
        let parser = CommandParser::new();
        let ExprKind::Project(value, fields) = expression(
            &parser,
            r"f(1).items[0][\if = 2+3]<0,0X2a,052,00,\else,name>",
        )
        .kind
        else {
            panic!("Expected a projection.");
        };
        let selected: Vec<_> = fields
            .iter()
            .map(|field| match field {
                FieldSelector::Index(raw) => ("index", raw.as_str()),
                FieldSelector::Name(name) => ("name", name.as_str()),
            })
            .collect();
        assert_eq!(
            selected,
            vec![
                ("index", "0"),
                ("index", "0X2a"),
                ("index", "052"),
                ("index", "00"),
                ("name", "else"),
                ("name", "name"),
            ]
        );
        let ExprKind::FieldUpdate(value, field, replacement) = value.kind else {
            panic!("Expected a field update.");
        };
        assert_eq!(field, "if");
        assert!(matches!(replacement.kind, ExprKind::Binary(op, _, _) if op == "+"));
        let ExprKind::Index(value, index) = value.kind else {
            panic!("Expected a subscript.");
        };
        assert!(matches!(&index[0].kind, ExprKind::Integer(raw) if raw == "0"));
        assert!(matches!(value.kind, ExprKind::Field(value, name)
            if name == "items" && matches!(value.kind, ExprKind::Call(_, _))));
        assert!(matches!(expression(&parser, r"x has \if is \else").kind,
            ExprKind::Is(value, name) if name == "else"
                && matches!(&value.kind, ExprKind::Has(_, name) if name == "if")));
        for text in [
            "x.has",
            "x.is",
            "has(is)",
            "island",
            "hasField",
            "x<name,name>",
        ] {
            parse(&parser, text);
        }
    }

    #[test]
    fn closure_selectors_and_operator_boundaries_follow_rascal() {
        let parser = CommandParser::new();
        for (source, expected) in [("r+", "+"), ("r*", "*")] {
            let ExprKind::Unary(operator, operand) = expression(&parser, source).kind else {
                panic!("Expected closure.");
            };
            assert_eq!(operator, expected);
            assert!(matches!(operand.kind, ExprKind::Name(_)));
        }
        let ExprKind::Index(receiver, _) = expression(&parser, "(r+)[1]").kind else {
            panic!("Expected selection.");
        };
        assert!(matches!(receiver.kind,ExprKind::Unary(ref op,_) if op=="+"));
        for source in ["r+[1]", "r+()", "r+ -r"] {
            assert!(
                matches!(expression(&parser,source).kind,ExprKind::Binary(ref op,_,_) if op=="+"),
                "{source}"
            );
        }
        let ExprKind::Binary(operator, _, right) = expression(&parser, "r o r+").kind else {
            panic!("Expected composition.");
        };
        assert_eq!(operator, "o");
        assert!(matches!(right.kind,ExprKind::Unary(ref op,_) if op=="+"));
        for source in ["r+=s;", "r*=s;"] {
            assert!(matches!(
                statement(&parser, source).kind,
                StmtKind::Assign(_, _, _)
            ));
        }
    }

    #[test]
    fn selectors_follow_reference_priorities_and_definedness_exclusions() {
        // Rascal.rsc: selectors share one priority group above isDefined and negation.
        // Only calls, subscripts, slices, and projections exclude isDefined receivers.
        let parser = CommandParser::new();
        for text in ["!x.field", "!x[key=1]", "!x<0>", "!x has field", "!x is C"] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Unary(op, _) if op == "!"),
                "{text}"
            );
        }
        for text in [
            "a + x.field",
            "a + x[key=1]",
            "a + x<0>",
            "a + x has field",
            "a + x is C",
        ] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Binary(op, _, _) if op == "+"),
                "{text}"
            );
        }
        for text in ["x.field?", "x[key=1]?", "x<0>?", "x has field?", "x is C?"] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Defined(_)),
                "{text}"
            );
        }
        assert!(matches!(expression(&parser, "x?.field").kind,
            ExprKind::Field(value, _) if matches!(value.kind, ExprKind::Defined(_))));
        assert!(matches!(expression(&parser, "x?[key=1]").kind,
            ExprKind::FieldUpdate(value, _, _) if matches!(value.kind, ExprKind::Defined(_))));
        assert!(matches!(expression(&parser, "x? has field").kind,
            ExprKind::Has(value, _) if matches!(value.kind, ExprKind::Defined(_))));
        assert!(matches!(expression(&parser, "x? is C").kind,
            ExprKind::Is(value, _) if matches!(value.kind, ExprKind::Defined(_))));
        assert!(matches!(expression(&parser, "x?<0>").kind,
            ExprKind::Otherwise(_, value) if matches!(value.kind, ExprKind::Tuple(_))));
        assert!(matches!(expression(&parser, "(x?)<0>").kind,
            ExprKind::Project(value, _) if matches!(value.kind, ExprKind::Defined(_))));
        assert!(matches!(expression(&parser, "x[key = a ? b : c]").kind,
            ExprKind::FieldUpdate(_, _, value) if matches!(value.kind, ExprKind::Conditional(_, _, _))));
        assert!(
            matches!(expression(&parser, "x is C.field[0](1)<name> has key").kind,
            ExprKind::Has(value, _) if matches!(value.kind, ExprKind::Project(_, _)))
        );
        for text in [
            "x.field ? fallback",
            "x is C && y has key",
            "x<0> == y<1>",
            "x<0><1>",
        ] {
            parse(&parser, text);
        }
    }

    #[test]
    fn nested_fields_and_destructuring_keep_assignable_structure() {
        // Rascal.rsc: Assignable.fieldAccess, constructor, and tuple.
        let parser = CommandParser::new();
        for op in ["=", "?=", "+=", "-=", "*=", "/=", "&="] {
            let text = format!("root.items[0].count {op} 1;");
            let StmtKind::Assign(target, actual, _) = statement(&parser, &text).kind else {
                panic!("Expected assignment.");
            };
            assert_eq!(actual, op);
            assert!(matches!(target.kind, AssignableKind::Field(value, name)
                if name == "count" && matches!(&value.kind, AssignableKind::Index(value, _)
                    if matches!(&value.kind, AssignableKind::Field(value, name)
                        if name == "items" && matches!(&value.kind, AssignableKind::Name(name) if name == "root")))));
        }
        let StmtKind::Assign(target, _, _) =
            statement(&parser, r"<x, pair(root.items[0].\if, <y,z>)> = rhs;").kind
        else {
            panic!("Expected assignment.");
        };
        let AssignableKind::Tuple(elements) = target.kind else {
            panic!("Expected a tuple target.");
        };
        assert_eq!(elements.len(), 2);
        assert!(matches!(&elements[0].kind, AssignableKind::Name(name) if name == "x"));
        let AssignableKind::Constructor(name, arguments) = &elements[1].kind else {
            panic!("Expected a constructor target.");
        };
        assert_eq!(name, "pair");
        assert_eq!(arguments.len(), 2);
        assert!(matches!(&arguments[0].kind, AssignableKind::Field(_, name) if name == "if"));
        let AssignableKind::Tuple(elements) = &arguments[1].kind else {
            panic!("Expected a tuple target.");
        };
        assert!(
            matches!(&elements[..], [Assignable { kind: AssignableKind::Name(y), .. }, Assignable { kind: AssignableKind::Name(z), .. }] if y == "y" && z == "z")
        );
        for text in [
            "<x> = <1>;",
            "f(x) = 1;",
            "<x,y> = <1,2>;",
            r"\if(x) = rhs;",
            "x.field[0] ? 1 += 2;",
            "x[0].field[..] = [];",
            "x[field] = 1;",
            "x.field[0,2..4] = [];",
        ] {
            parse(&parser, text);
        }
    }

    #[test]
    fn selector_and_destructuring_limits_remain_explicit() {
        let parser = CommandParser::new();
        for text in [
            "x<>",
            "x<+1>",
            "x<08>",
            "x<0xG>",
            "x<0,>",
            "x<if>",
            "x.0",
            "x.if;",
            "x[if=1]",
            "x has if;",
            "x is if;",
            "x hasField y",
            "x island C",
            "x[key=1,other=2]",
            "<> = rhs;",
            "f() = rhs;",
            "[x,y] = rhs;",
            "f(*x) = rhs;",
            "<*x,y> = rhs;",
            "f(x,) = rhs;",
            "f(key=x) = rhs;",
            "(x) = rhs;",
            "(x.field)[0] = rhs;",
            "<(x),y> = rhs;",
        ] {
            let error = parser
                .parse("test:///unsupported", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "UnsupportedSyntax", "{text}: {error:?}");
            assert_eq!(error.location.source, "test:///unsupported");
        }
        // The last `>` in `x<1+2>` can be the first half of a `>>` token.
        for text in [
            "x.", "x has ", "x is ", "x[key=", "x<0,", "pair(x,", "<x,y> =", "x<-1>", "x<1+2>",
        ] {
            let error = parser
                .parse("test:///incomplete", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "IncompleteInput", "{text}: {error:?}");
            assert_eq!(error.location.offset, text.chars().count(), "{text}");
        }
    }

    #[test]
    fn selector_spans_and_errors_use_unicode_source_positions() {
        let parser = CommandParser::new();
        let text = "\n  x[key=\"λ😀\"].field<0xA>";
        let source = Source::new("test:///selectors", text);
        let value = expression(&parser, text);
        assert_eq!(
            value.span,
            Span {
                start: 3,
                end: text.chars().count()
            }
        );
        let ExprKind::Project(value, _) = value.kind else {
            panic!("Expected projection.");
        };
        assert_eq!(source.slice(value.span), Some("x[key=\"λ😀\"].field"));
        let ExprKind::Field(value, _) = value.kind else {
            panic!("Expected field access.");
        };
        assert_eq!(source.slice(value.span), Some("x[key=\"λ😀\"]"));
        let ExprKind::FieldUpdate(_, _, value) = value.kind else {
            panic!("Expected field update.");
        };
        assert_eq!(source.slice(value.span), Some("\"λ😀\""));
        let text = "\n  x[key=\"λ😀\"].@";
        let error = parser
            .parse("test:///selectors", text, &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "UnsupportedSyntax");
        assert_eq!(error.location.offset, text.chars().count() - 1);
        assert_eq!(
            error.location.begin,
            Position {
                line: 2,
                column: text.chars().count() - 2
            }
        );
        let text = "\n  <x.field, pair(y[0],z)> = rhs;";
        let source = Source::new("test:///targets", text);
        let StmtKind::Assign(target, _, _) = statement(&parser, text).kind else {
            panic!("Expected assignment.");
        };
        assert_eq!(source.slice(target.span), Some("<x.field, pair(y[0],z)> "));
        let AssignableKind::Tuple(elements) = target.kind else {
            panic!("Expected tuple target.");
        };
        assert_eq!(source.slice(elements[0].span), Some("x.field"));
        assert_eq!(source.slice(elements[1].span), Some("pair(y[0],z)"));
    }

    #[test]
    fn selected_upstream_field_and_projection_functions_parse() {
        let parser = CommandParser::new();
        // Keep each selected function body unchanged. Remove only the test modifier.
        for (source, names) in [
            (
                include_str!("../stdlib/lang/rascal/tests/functionality/Assignment.rsc"),
                &[
                    "testTuple1",
                    "testTuple2",
                    "testTuple3",
                    "testTuple4",
                    "testADT31",
                    "testADT32",
                    "testADT33",
                    "testADT34",
                ][..],
            ),
            (
                include_str!("../stdlib/lang/rascal/tests/functionality/Projection.rsc"),
                &["nonEmpty1", "nonEmpty2"][..],
            ),
            (
                include_str!("../stdlib/lang/rascal/tests/basic/Tuples.rsc"),
                &["escape1", "escape3", "escape7", "escape11"][..],
            ),
            (
                include_str!("../stdlib/lang/rascal/tests/functionality/DataDeclaration.rsc"),
                &["escape1b", "escape1d", "escape1e"][..],
            ),
        ] {
            for name in names {
                let prefix = format!("test bool {name}(");
                let function = source
                    .lines()
                    .find(|line| line.starts_with(&prefix))
                    .unwrap();
                assert!(
                    matches!(
                        parse(&parser, function.strip_prefix("test ").unwrap()),
                        Command::Function { .. }
                    ),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn integer_bases_retain_raw_spelling() {
        let parser = CommandParser::new();
        for spelling in ["0", "42", "0x2A", "0X2a", "052", "00", "0777"] {
            let source = format!("{spelling} // trailing layout\n");
            assert!(
                matches!(expression(&parser, &source).kind, ExprKind::Integer(raw) if raw == spelling)
            );
        }
        for text in ["08", "09", "0x", "0XG", "0x1G", "0778", "052name"] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn field_labels_and_plain_aliases() {
        let parser = CommandParser::new();
        for (text, expected) in [
            (
                "map[str key,int amount] m;",
                Type::Map(
                    Shared::from(Type::Label(Shared::from(Type::Str), "key".into())),
                    Shared::from(Type::Label(Shared::from(Type::Int), "amount".into())),
                ),
            ),
            (
                "tuple[int first,list[str] second] m;",
                Type::Tuple(
                    vec![
                        Type::Label(Shared::from(Type::Int), "first".into()),
                        Type::Label(
                            Shared::from(Type::List(Shared::from(Type::Str))),
                            "second".into(),
                        ),
                    ]
                    .into(),
                ),
            ),
        ] {
            let StmtKind::Declare(ty, _) = statement(&parser, text).kind else {
                panic!("Expected a declaration.");
            };
            assert_eq!(ty, expected);
            let roundtrip = format!("{} m;", ty.name());
            assert!(
                matches!(statement(&parser, &roundtrip).kind, StmtKind::Declare(actual, _) if actual == ty)
            );
        }
        let text = "alias Numbers = list[int];";
        let Command::Alias { name, ty, span, .. } = parse(&parser, text) else {
            panic!("Expected an alias.");
        };
        assert_eq!(name, "Numbers");
        assert_eq!(ty, Type::List(Shared::from(Type::Int)));
        assert_eq!(
            span,
            Span {
                start: 0,
                end: text.len()
            }
        );
        for text in [
            "alias Numbers = ;",
            "list[int item] x;",
            "set[int item] x;",
            "int item extra;",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn splices_are_collection_elements() {
        let parser = CommandParser::new();
        let ExprKind::List(items) = expression(&parser, "[0, *[1, 2], 3]").kind else {
            panic!("Expected a list.");
        };
        assert_eq!(items.len(), 3);
        assert!(
            matches!(items[1].kind, ExprKind::Splice(ref value) if matches!(value.kind, ExprKind::List(_)))
        );
        assert_eq!(items[1].span, Span { start: 4, end: 11 });
        let ExprKind::Set(items) = expression(&parser, "{0, *{1,2}}").kind else {
            panic!("Expected a set.");
        };
        assert!(matches!(items[1].kind, ExprKind::Splice(_)));
        parse(&parser, "[*xs, *ys]");
        parse(&parser, "f([*xs], {*ys})");
        for text in ["*xs", "f(*xs)", "<*xs>", "(*xs:1)", "[*]", "[(*xs)]"] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn stepped_ranges_and_optional_slice_bounds() {
        let parser = CommandParser::new();
        let ExprKind::RangeStep(first, second, end) = expression(&parser, "[0,2..7]").kind else {
            panic!("Expected a stepped range.");
        };
        assert!(matches!(first.kind, ExprKind::Integer(ref raw) if raw == "0"));
        assert!(matches!(second.kind, ExprKind::Integer(ref raw) if raw == "2"));
        assert!(matches!(end.kind, ExprKind::Integer(ref raw) if raw == "7"));
        for (text, bounds) in [
            ("xs[1..4]", (true, false, true)),
            ("xs[..2]", (false, false, true)),
            ("xs[4..]", (true, false, false)),
            ("xs[..]", (false, false, false)),
            ("xs[0,2..6]", (true, true, true)),
            ("xs[,2..3]", (false, true, true)),
            ("xs[3,2..]", (true, true, false)),
            ("xs[,2..]", (false, true, false)),
        ] {
            let ExprKind::Slice {
                value,
                start,
                second,
                end,
            } = expression(&parser, text).kind
            else {
                panic!("Expected a slice: {text}");
            };
            assert!(matches!(value.kind, ExprKind::Name(ref name) if name == "xs"));
            assert_eq!(
                (start.is_some(), second.is_some(), end.is_some()),
                bounds,
                "{text}"
            );
        }
        let expr = expression(&parser, "\n\"é😀\"[1..3]");
        assert_eq!(expr.span, Span { start: 1, end: 11 });
        let ExprKind::Slice {
            start: Some(start),
            end: Some(end),
            ..
        } = expr.kind
        else {
            panic!("Expected slice bounds.");
        };
        assert_eq!(start.span, Span { start: 6, end: 7 });
        assert_eq!(end.span, Span { start: 9, end: 10 });
        assert!(
            matches!(expression(&parser, "-xs[0,2..6][0] + 1").kind, ExprKind::Binary(ref op, ref left, _) if op == "+" && matches!(left.kind, ExprKind::Unary(_, _)))
        );
        for text in [
            "[0,2..]",
            "[,2..3]",
            "xs[1,..3]",
            "xs[1,2,3..4]",
            "xs[1..2..3]",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn reference_operator_precedence_and_boundaries() {
        let parser = CommandParser::new();
        let ExprKind::Binary(op, left, right) = expression(&parser, "1+2 & 3*4 mod 5").kind else {
            panic!("Expected modulo.");
        };
        assert_eq!(op, "mod");
        assert!(matches!(right.kind, ExprKind::Integer(_)));
        let ExprKind::Binary(op, _, right) = left.kind else {
            panic!("Expected addition.");
        };
        assert_eq!(op, "+");
        assert!(matches!(right.kind, ExprKind::Binary(ref op, _, _) if op == "&"));
        let ExprKind::Binary(op, left, _) =
            expression(&parser, "int _ := x ==> true && false || true").kind
        else {
            panic!("Expected disjunction.");
        };
        assert_eq!(op, "||");
        let ExprKind::Binary(op, left, _) = left.kind else {
            panic!("Expected conjunction.");
        };
        assert_eq!(op, "&&");
        let ExprKind::Binary(op, left, _) = left.kind else {
            panic!("Expected implication.");
        };
        assert_eq!(op, "==>");
        assert!(matches!(left.kind, ExprKind::Match(_, _, false)));
        parse(&parser, "(true ==> false) <==> false");
        parse(&parser, "model(modular)");
        for text in [
            "true ==> false ==> true",
            "true <==> false ==> true",
            "1mod 3",
            "1 mod3",
            "1 modname",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
        assert!(
            matches!(statement(&parser, "xs &= ys;").kind, StmtKind::Assign(_, ref op, _) if op == "&=")
        );
        assert!(
            matches!(statement(&parser, "xs[0] &= ys;").kind, StmtKind::Assign(Assignable { kind: AssignableKind::Index(_, _), .. }, ref op, _) if op == "&=")
        );
    }

    #[test]
    fn statement_values_and_empty_function_bodies() {
        let parser = CommandParser::new();
        let block = statement(
            &parser,
            "{ int x; x = { int local = 2; local + 3; }; int y; y = if (x == 5) 10; else 20; return x == 5 && y == 10; }",
        );
        let StmtKind::Block(items) = block.kind else {
            panic!("Expected a block.");
        };
        assert!(matches!(
            items[1].kind,
            StmtKind::Assign(
                _,
                _,
                Expr {
                    kind: ExprKind::Statement(_),
                    ..
                }
            )
        ));
        assert!(matches!(items[2].kind, StmtKind::Empty));
        assert!(matches!(
            items[4].kind,
            StmtKind::Assign(
                _,
                _,
                Expr {
                    kind: ExprKind::Statement(_),
                    ..
                }
            )
        ));
        assert!(matches!(
            statement(&parser, "int x = { return 7; };").kind,
            StmtKind::Declare(_, variables)
                if matches!(&variables[..], [(_, Some(Expr { kind: ExprKind::Statement(_), .. }))])
        ));
        parse(&parser, "(int() { int x = { return 7; }; return 99; })();");
        parse(&parser, "f({ 1; })");
        assert!(matches!(
            expression(&parser, "({ 1; })").kind,
            ExprKind::Statement(_)
        ));
        assert!(matches!(
            statement(&parser, "{ 1; }").kind,
            StmtKind::Block(_)
        ));
        assert!(matches!(
            statement(&parser, "if(true) 1; else 2;").kind,
            StmtKind::If(_, _, Some(_))
        ));
        let Command::Function {
            body: FunctionBody::Block(body),
            ..
        } = parse(&parser, "void f(){}")
        else {
            panic!("Expected a named function.");
        };
        assert!(matches!(body.kind, StmtKind::Block(ref items) if items.is_empty()));
        for text in ["(){}", "(){return;}"] {
            assert!(
                matches!(expression(&parser, text).kind, ExprKind::Lambda { result: Type::Void, ref parameters, .. } if parameters.is_empty())
            );
        }
        assert!(
            matches!(expression(&parser, "()").kind, ExprKind::Map(ref entries) if entries.is_empty())
        );
        for text in [
            "int x = if(true) 1; else 2;",
            "int x = (if(true) 1; else 2;);",
            "f(if(true) 1; else 2;)",
            "(if(true) 1; else 2;)",
            "int(){}",
            "while(true){}",
        ] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn single_bodies_bind_else_to_nearest_if() {
        let parser = CommandParser::new();
        let StmtKind::If(_, then, None) = statement(&parser, "if(true) if(false) 1; else 2;").kind
        else {
            panic!("Expected an unmatched outer if.");
        };
        assert!(matches!(then.kind, StmtKind::If(_, _, Some(_))));
        for text in [
            "if(true) while(true) if(false) break; else continue;",
            "if(true) for(x <- []) if(false) 1; else 2;",
        ] {
            assert!(matches!(
                statement(&parser, text).kind,
                StmtKind::If(_, _, None)
            ));
        }
        assert!(matches!(
            statement(&parser, "if(true) if(false) 1; else 2; else 3;").kind,
            StmtKind::If(_, _, Some(_))
        ));
        parse(&parser, "while(true) break;");
        parse(&parser, "for(x <- []) continue;");
        parse(&parser, "if(true) { if(false) 1; } else 2;");
        parse(&parser, "if(true) x = if(false) 1; else 2; else 3;");
        parse(&parser, "if(int x := 3, x > 2) x += 1;");
    }

    #[test]
    fn assertions_and_new_syntax_locations() {
        let parser = CommandParser::new();
        assert!(matches!(
            statement(&parser, "assert true;").kind,
            StmtKind::Assert(_, None)
        ));
        let text = "\nassert false : \"é😀\";";
        let stmt = statement(&parser, text);
        assert_eq!(
            stmt.span,
            Span {
                start: 1,
                end: text.chars().count()
            }
        );
        let StmtKind::Assert(condition, Some(message)) = stmt.kind else {
            panic!("Expected an assertion message.");
        };
        assert_eq!(condition.span, Span { start: 8, end: 14 });
        assert_eq!(message.span, Span { start: 16, end: 20 });
        parse(&parser, "assert true ? false : true : \"message\";");
        for text in ["assert;", "assert true : ;", "assertion true;"] {
            assert!(
                parser.parse("test:///invalid", text, &|| false).is_err(),
                "{text}"
            );
        }
        for text in ["alias Numbers =", "xs[1,2..", "assert true :"] {
            let error = parser
                .parse("test:///incomplete", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "IncompleteInput");
            assert_eq!(error.location.offset, text.chars().count());
        }
    }

    #[test]
    fn scalar_syntax_locations_diagnostics_and_interrupts() {
        let parser = CommandParser::new();
        parse(&parser, "import IO;");
        parse(&parser, "// comment\nint counter = 1;");
        parse(&parser, "true ? 1 : false ? 2 : 3");
        parse(&parser, "{;}");
        assert!(
            matches!(expression(&parser, "\"hé\\n\"").kind, ExprKind::String(s) if s == "hé\n")
        );
        let expression = expression(&parser, "\n [\"é\"][0]");
        assert_eq!(expression.span, Span { start: 2, end: 10 });
        let error = parser
            .parse("test:///source", "\n[1,", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "IncompleteInput");
        assert_eq!(error.location.source, "test:///source");
        assert_eq!(error.location.offset, 4);
        let error = parser
            .parse("test:///source", "1 @ 2", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "UnsupportedSyntax");
        assert_eq!(error.location.offset, 2);
        let error = parser
            .parse("test:///source", "\"\\q\"", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "UnsupportedSyntax");
        assert_eq!(error.location.offset, 2);
        let error = parser
            .parse("test:///source", "[1,2]", &|| true)
            .unwrap_err();
        assert_eq!(error.kind, "Interrupted");
    }

    #[test]
    fn defined_and_otherwise_follow_reference_precedence() {
        // Rascal.rsc: Expression, isDefined, ifDefinedOtherwise, and ifThenElse.
        let parser = CommandParser::new();
        let ExprKind::Unary(op, value) = expression(&parser, "!f(0)[1..]?").kind else {
            panic!("Expected negation.");
        };
        assert_eq!(op, "!");
        assert!(matches!(value.kind, ExprKind::Defined(value)
            if matches!(value.kind, ExprKind::Slice { .. })));

        let ExprKind::Otherwise(left, right) = expression(&parser, "a == b ? c + d").kind else {
            panic!("Expected a default expression.");
        };
        assert!(matches!(left.kind, ExprKind::Binary(op, _, _) if op == "=="));
        assert!(matches!(right.kind, ExprKind::Binary(op, _, _) if op == "+"));
        let ExprKind::Binary(op, left, _) = expression(&parser, "a ? b && c").kind else {
            panic!("Expected conjunction.");
        };
        assert_eq!(op, "&&");
        assert!(matches!(left.kind, ExprKind::Otherwise(_, _)));
        assert!(matches!(expression(&parser, "int _ := a ? b").kind,
            ExprKind::Match(_, value, false) if matches!(value.kind, ExprKind::Otherwise(_, _))));

        let ExprKind::Conditional(condition, then_value, else_value) =
            expression(&parser, "(a ? b) ? c : d ? e : f").kind
        else {
            panic!("Expected a conditional expression.");
        };
        assert!(matches!(condition.kind, ExprKind::Otherwise(_, _)));
        assert!(matches!(then_value.kind, ExprKind::Name(name) if name == "c"));
        assert!(matches!(else_value.kind, ExprKind::Conditional(_, _, _)));
        let ExprKind::Conditional(condition, _, _) = expression(&parser, "n? ? 10 : -10").kind
        else {
            panic!("Expected a conditional expression.");
        };
        assert!(matches!(condition.kind, ExprKind::Defined(_)));

        for text in [
            "(a ? b) ? c",
            "a ? (b ? c)",
            "(f?)(0)",
            "(xs?)[0]",
            "(xs?)[..]",
            "(xs?)[0,2..]",
        ] {
            parse(&parser, text);
        }
        for text in ["f?(0)", "xs?[0]"] {
            assert!(matches!(
                expression(&parser, text).kind,
                ExprKind::Otherwise(_, _)
            ));
        }
        // The reference reports ambiguity because the middle operand has no priority restriction.
        for text in ["a ? b ? c : d", "a ? b ? c : d ? e : f"] {
            let error = parser
                .parse("test:///ambiguous", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "Ambiguity", "{text}");
            assert_eq!(error.location.offset, 0);
            assert_eq!(error.location.length, text.chars().count());
        }
        for text in ["a ? b ? c", "xs?[..]", "xs?[0,2..]"] {
            assert!(
                parser.parse("test:///priority", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn mapping_keys_exclude_unparenthesized_otherwise() {
        // Rascal.rsc: Mapping[&T] uses &T!ifDefinedOtherwise for its key.
        let parser = CommandParser::new();
        for text in ["(true ? 10 : 20)", "(true?10:20)"] {
            assert!(matches!(
                expression(&parser, text).kind,
                ExprKind::Conditional(_, _, _)
            ));
        }
        let ExprKind::Map(mappings) = expression(&parser, "((a ? b): c, d: e ? f)").kind else {
            panic!("Expected a map.");
        };
        assert_eq!(mappings.len(), 2);
        assert!(matches!(mappings[0].0.kind, ExprKind::Otherwise(_, _)));
        assert!(matches!(mappings[1].1.kind, ExprKind::Otherwise(_, _)));
        assert!(matches!(expression(&parser, "(a ? b : c | true)").kind,
            ExprKind::Comprehension { results, .. }
            if matches!(results[0].kind, ExprKind::Otherwise(_, _))));
        assert!(parser
            .parse("test:///mapping", "(a ? b: c, d: e)", &|| false)
            .is_err());

        let fixture = include_str!(
            "../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc"
        );
        let start = fixture.find("test bool booleanOperators()").unwrap() + "test ".len();
        let rest = &fixture[start..];
        let end = rest.find("\ntest ").unwrap();
        assert!(matches!(
            parse(&parser, &rest[..end]),
            Command::Function { .. }
        ));
    }

    #[test]
    fn recursive_assignables_retain_targets_and_slice_bounds() {
        // Rascal.rsc: Assignable defines subscripts, slices, and defaults.
        let parser = CommandParser::new();
        for op in ["=", "?=", "+=", "-=", "*=", "/=", "&="] {
            let text = format!("items[0][1..3] {op} [9];");
            let StmtKind::Assign(target, actual, value) = statement(&parser, &text).kind else {
                panic!("Expected assignment.");
            };
            assert_eq!(actual, op);
            assert!(matches!(value.kind, ExprKind::List(_)));
            let AssignableKind::Slice {
                target,
                start: Some(start),
                second: None,
                end: Some(end),
            } = target.kind
            else {
                panic!("Expected a slice target.");
            };
            assert!(matches!(start.kind, ExprKind::Integer(value) if value == "1"));
            assert!(matches!(end.kind, ExprKind::Integer(value) if value == "3"));
            assert!(matches!(target.kind, AssignableKind::Index(root, index)
                if matches!(&root.kind, AssignableKind::Name(name) if name == "items")
                && matches!(&index.kind, ExprKind::Integer(value) if value == "0")));

            if op != "?=" {
                let text = format!("items[0] ? 7 {op} 2;");
                assert!(matches!(statement(&parser, &text).kind,
                    StmtKind::Assign(Assignable { kind: AssignableKind::Default(_, Expr { kind: ExprKind::Integer(value), .. }), .. }, actual, _)
                    if value == "7" && actual == op));
            }
        }
        for (bounds, has_start, has_second, has_end) in [
            ("..", false, false, false),
            ("1..", true, false, false),
            ("..3", false, false, true),
            ("1..3", true, false, true),
            (",2..", false, true, false),
            (",2..4", false, true, true),
            ("1,2..", true, true, false),
            ("1,2..4", true, true, true),
        ] {
            let text = format!("xs[{bounds}] = [];");
            let StmtKind::Assign(
                Assignable {
                    kind:
                        AssignableKind::Slice {
                            start, second, end, ..
                        },
                    ..
                },
                _,
                _,
            ) = statement(&parser, &text).kind
            else {
                panic!("Expected a slice target: {text}");
            };
            assert_eq!(
                (start.is_some(), second.is_some(), end.is_some()),
                (has_start, has_second, has_end)
            );
        }
        let StmtKind::Assign(target, _, _) = statement(&parser, "items[0][1..] ? 7 += 2;").kind
        else {
            panic!("Expected assignment.");
        };
        assert!(matches!(target.kind, AssignableKind::Default(target, _)
            if matches!(&target.kind, AssignableKind::Slice { target, .. }
                if matches!(target.kind, AssignableKind::Index(_, _)))));
        for text in [
            "(n) += 1;",
            "(items[0]) = 1;",
            "(items)[0] = 1;",
            "(items ? 0) += 1;",
        ] {
            let error = parser
                .parse("test:///bracket-target", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "UnsupportedSyntax", "{text}");
            assert_eq!(error.location.source, "test:///bracket-target");
        }
        for text in [
            "[x] = [1];",
            "(x+1) = 2;",
            "xs[0,1] = 2;",
            "xs[1,..3] = [];",
            "xs[0] ? += 1;",
        ] {
            assert!(
                parser.parse("test:///target", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn typed_declarations_retain_order_and_optional_initializers() {
        // Rascal.rsc: Declarator uses one type and one or more Variable nodes.
        let parser = CommandParser::new();
        let StmtKind::Declare(ty, variables) =
            statement(&parser, r"int a, \if = 1 + 2, tail, \with-hyphen = a;").kind
        else {
            panic!("Expected a declaration.");
        };
        assert_eq!(ty, Type::Int);
        assert_eq!(
            variables
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["a", "if", "tail", "with-hyphen"]
        );
        assert!(variables[0].1.is_none());
        assert!(
            matches!(&variables[1].1, Some(Expr { kind: ExprKind::Binary(op, _, _), .. }) if op == "+")
        );
        assert!(variables[2].1.is_none());
        assert!(
            matches!(&variables[3].1, Some(Expr { kind: ExprKind::Name(name), .. }) if name == "a")
        );
        parse(
            &parser,
            "{ list[int] a = [], b, c = [1,2]; int x = f(1,2), y; }",
        );
        parse(&parser, "int x = { 1; }, y = 2;");
        for text in [
            "int;",
            "int a,;",
            "int a,,b;",
            "int a =, b;",
            "int a, int b;",
            "int a = 1, b =;",
        ] {
            assert!(
                parser
                    .parse("test:///declaration", text, &|| false)
                    .is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn do_while_keeps_the_nearest_else() {
        // Rascal.rsc: Statement.doWhile has a trailing semicolon.
        let parser = CommandParser::new();
        let StmtKind::DoWhile(body, condition) =
            statement(&parser, "do if(a) x=1; else x=2; while(c);").kind
        else {
            panic!("Expected do-while.");
        };
        assert!(matches!(body.kind, StmtKind::If(_, _, Some(_))));
        assert!(matches!(condition.kind, ExprKind::Name(name) if name == "c"));
        let StmtKind::If(_, body, Some(_)) =
            statement(&parser, "if(a) do if(b); while(c); else;").kind
        else {
            panic!("Expected an outer else branch.");
        };
        assert!(matches!(body.kind, StmtKind::DoWhile(body, _)
            if matches!(body.kind, StmtKind::If(_, _, None))));
        let StmtKind::DoWhile(body, _) =
            statement(&parser, "do while(a) if(b); else; while(c);").kind
        else {
            panic!("Expected do-while.");
        };
        assert!(matches!(body.kind, StmtKind::While(_, body)
            if matches!(body.kind, StmtKind::If(_, _, Some(_)))));
        parse(&parser, "do do; while(a); while(b);");
        parse(&parser, "do {int x, y = 1; x ?= y;} while(x?);");
        for text in [
            "do; while();",
            "do; while(true); else;",
            "dox; while(true);",
            "do; whilex(true);",
        ] {
            assert!(
                parser.parse("test:///do", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn escaped_names_follow_the_reference_lexical_rule() {
        // Rascal.rsc: Name. semantics/dynamic/Name.java removes the escape.
        let parser = CommandParser::new();
        for (text, expected) in [
            (r"\if", "if"),
            (r"\with-hyphen", "with-hyphen"),
            (r"\_", "_"),
            (r"\A0_--", "A0_--"),
        ] {
            let value = expression(&parser, text);
            assert_eq!(
                value.span,
                Span {
                    start: 0,
                    end: text.chars().count()
                }
            );
            assert!(matches!(value.kind, ExprKind::Name(name) if name == expected));
        }
        for keyword in crate::grammar_module::RASCAL_KEYWORDS {
            assert!(matches!(expression(&parser, &format!(r"\{keyword}")).kind,
                ExprKind::Name(name) if name == *keyword));
            let text = format!("int {keyword};");
            assert!(
                parser.parse("test:///keyword", &text, &|| false).is_err(),
                "{text}"
            );
        }
        assert!(
            matches!(parse(&parser, r"int \if(int \with-hyphen) = \with-hyphen;"),
            Command::Function { name, parameters, .. }
            if name == "if" && matches!(&parameters[..], [Parameter { pattern: Pattern { kind: PatternKind::Typed(Type::Int, name), .. }, .. }] if name == "with-hyphen"))
        );
        parse(&parser, r"\with-hyphen[0] ?= 1;");
        parse(&parser, r"[\if | int \if <- [1]]");
        parse(&parser, r"alias \if = int;");
        parse(&parser, r"data \if = \with-hyphen(int \else);");
        parse(&parser, r"import \with-hyphen;");
        for text in [
            r"\1name",
            r"\-name",
            r"\na\me",
            r"int with-hyphen;",
            r"\with-hyphen suffix",
        ] {
            assert!(
                parser.parse("test:///name", text, &|| false).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn increment_spans_use_the_original_unicode_source() {
        let parser = CommandParser::new();
        let text = "\n \\with-hyphen[0][1,3..] ? [\"é\"] += [2];";
        let source = Source::new("test:///spans", text);
        let stmt = statement(&parser, text);
        assert_eq!(
            stmt.span,
            Span {
                start: 2,
                end: text.chars().count()
            }
        );
        let StmtKind::Assign(target, _, value) = stmt.kind else {
            panic!("Expected assignment.");
        };
        assert_eq!(
            source.slice(target.span),
            Some("\\with-hyphen[0][1,3..] ? [\"é\"] ")
        );
        assert_eq!(source.slice(value.span), Some("[2]"));
        let AssignableKind::Default(target, default) = target.kind else {
            panic!("Expected a default target.");
        };
        assert_eq!(source.slice(default.span), Some("[\"é\"] "));
        let AssignableKind::Slice {
            target,
            second: Some(second),
            ..
        } = target.kind
        else {
            panic!("Expected a slice target.");
        };
        assert_eq!(source.slice(second.span), Some("3"));
        assert_eq!(source.slice(target.span), Some("\\with-hyphen[0]"));
        let AssignableKind::Index(target, index) = target.kind else {
            panic!("Expected an index target.");
        };
        assert_eq!(source.slice(target.span), Some(r"\with-hyphen"));
        assert_eq!(source.slice(index.span), Some("0"));

        let text = "\nint a, \\if = \"é\", b = xs[0]?;";
        let source = Source::new("test:///spans", text);
        let StmtKind::Declare(_, variables) = statement(&parser, text).kind else {
            panic!("Expected a declaration.");
        };
        assert_eq!(
            source.slice(variables[1].1.as_ref().unwrap().span),
            Some("\"é\"")
        );
        let defined = variables[2].1.as_ref().unwrap();
        assert_eq!(source.slice(defined.span), Some("xs[0]?"));
        assert!(
            matches!(&defined.kind, ExprKind::Defined(inner) if source.slice(inner.span) == Some("xs[0]"))
        );
    }

    #[test]
    fn increment_reports_incomplete_and_invalid_source_locations() {
        let parser = CommandParser::new();
        for text in [
            "do; while(true)",
            "do; while(",
            "int a,",
            "int a, b =",
            "xs[1,2..",
            "xs ?=",
            "xs ? 0 +=",
            r"\",
        ] {
            let error = parser
                .parse("test:///partial", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "IncompleteInput", "{text}: {error:?}");
            assert_eq!(error.location.source, "test:///partial");
            assert_eq!(error.location.offset, text.chars().count(), "{text}");
        }
        for (text, offset, line, column) in [
            ("\nint a, @;", 8, 2, 7),
            ("do; while(@);", 10, 1, 10),
            (r"\1name", 1, 1, 1),
            ("xs[0] ? @ += 1;", 8, 1, 8),
        ] {
            let error = parser
                .parse("test:///invalid", text, &|| false)
                .unwrap_err();
            assert_eq!(error.kind, "UnsupportedSyntax", "{text}: {error:?}");
            assert_eq!(error.location.source, "test:///invalid");
            assert_eq!(error.location.offset, offset, "{text}");
            assert_eq!(error.location.begin, Position { line, column }, "{text}");
        }
    }

    #[test]
    fn selected_upstream_assignment_and_defined_cases_parse() {
        let parser = CommandParser::new();
        // Assignment.rsc: testInteger5, testList12, testMap11, testMap12.
        // IsDefined.rsc: isDefinedStr1, isDefinedStr2, and isDefinedList9.
        // The list default case excludes the unsupported try/catch in isDefinedList7.
        for text in [
            "bool testInteger5() {int N = 6; N ?= 2; return N==6;}",
            "bool testList12() {list[list[int]] L = [[1,2,3],[10,20,30]]; L[0] ?= [4]; return L==[[1,2,3],[10,20,30]];}",
            "bool testMap11() {map[int,int] M = (1:10, 2:20); M[2] ? 0 += 30; return M==(1:10, 2:50);}",
            "bool testMap12() {map[int,int] M = (1:10, 2:20); M[3] ? 0 += 30; return M==(1:10, 2:20, 3:30);}",
            r#"bool isDefinedStr1() = ("abc"[0])?;"#,
            r#"bool isDefinedStr2() = !("abc"[5])?;"#,
            "bool listDefault() { int x; x = [0,1,2,3][2] ? 100; return x == 2; }",
            "bool isDefinedList9() { list[int] lst = [0,1,2]; lst[2] ? 0 += 1; return lst[2] == 3; }",
        ] {
            assert!(matches!(parse(&parser, text), Command::Function { .. }));
        }
    }

    #[test]
    fn increment_cancellation_stops_recognition_and_ast_conversion() {
        use std::cell::Cell;

        let parser = CommandParser::new();
        let source = "test:///increment-interrupt";
        for text in [
            "do if(a) xs[0] ? 0 += 1; while(xs[0]?);",
            "int a, b, c, d, e, f, g, h;",
            "xs[0][1][2][3] ? 0 += 1;",
            "f(0).items[0][key=1+2]<0,name,0X2A> has key is c",
            "<a.field, pair(b[0], <c,d>), e> = rhs;",
        ] {
            let count = Cell::new(0);
            let forest = parser
                .grammar
                .parse_with_interrupt(source, text, &|| {
                    count.set(count.get() + 1);
                    false
                })
                .unwrap();
            let polls = Cell::new(0);
            let error = parser
                .parse(source, text, &|| {
                    polls.set(polls.get() + 1);
                    polls.get() >= count.get() / 2
                })
                .unwrap_err();
            assert_eq!(error.kind, "Interrupted");
            assert_eq!(error.location.source, source);

            let count = Cell::new(0);
            let reader = Reader {
                grammar: &parser.grammar,
                forest: &forest,
                interrupt: &|| {
                    count.set(count.get() + 1);
                    false
                },
            };
            reader.command(forest.root()).unwrap();
            assert!(count.get() > 8);
            let polls = Cell::new(0);
            let reader = Reader {
                grammar: &parser.grammar,
                forest: &forest,
                interrupt: &|| {
                    polls.set(polls.get() + 1);
                    polls.get() >= count.get() / 2
                },
            };
            let error = reader.command(forest.root()).unwrap_err();
            assert_eq!(error.kind, "Interrupted");
            assert_eq!(error.location.source, source);
            assert!(error.location.length < text.chars().count());
            assert!(error.location.offset + error.location.length <= text.chars().count());
            parse(&parser, text);
        }
    }
}
