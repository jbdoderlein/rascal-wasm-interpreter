//! Evaluate the supported Rascal expressions and statements in one session.

mod accumulation;
mod collection_extras;
pub(crate) mod compiled;
mod compressed_stream;
mod content;
mod interactive_content;
mod io_library;
pub(crate) use content::callable_type as content_callable_type;
pub use interactive_content::{ContentPreview, ContentResponse, ContentResult};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use matching::has_interpolated_string;
pub(crate) use matching::PatternResolution;
mod datetime_library;
pub(crate) mod declarations;
pub(crate) mod dispatch;
mod exceptions;
mod files;
mod functions;
mod library;
mod manifest;
mod matching;
mod math_library;
pub(crate) mod memo;
mod memory_fs;
pub(crate) mod modules;
mod patterns;
mod property;
mod reflective;
mod regex;
mod resources;
mod traversal;
pub use modules::{
    MissingModule, ModulePreparation, ModuleSource, ModuleStatus, WorkspaceEvaluation,
};
mod concrete;
mod json_library;
mod json_reader;
mod locations;
mod message_library;
mod native_functions;
mod numeric;
mod parse_error_recovery;
mod parse_tree;
mod relations;
mod runtime_grammar;
mod salix_libraries;
#[cfg(any(feature = "standalone", not(target_arch = "wasm32")))]
mod standalone;
mod string_encodings;
#[cfg(all(feature = "standalone", feature = "browser-salix"))]
pub use standalone::Application;
#[cfg(feature = "standalone")]
pub use standalone::{Program, Run};
mod string_library;
mod value_io;

use crate::image::Stored;
use crate::integer::Integer;
use crate::name::Ident;
use crate::name::Name;
use crate::shared::Shared;
use crate::value::{contains, Value};
use crate::{
    command::{
        Assignable, AssignableKind, CallArgument, Clause, CollectionKind, Command, CommandParser,
        Expr, ExprKind, FunctionBody, KeywordParameter, Parameter, Stmt, StmtKind, StringPart,
        StringTemplate, StringTextKind, TemplateBody, Type,
    },
    no_evaluator, Diagnostic, Source, Span, STANDALONE,
};
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub mime_type: String,
    pub content: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Evaluation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<ContentPreview>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
    pub value: Option<String>,
    pub output: String,
    pub diagnostic: Option<Diagnostic>,
}
#[derive(Clone, Debug)]
pub(crate) struct Binding {
    pub ty: Type,
    pub value: Value,
    pub inferred: bool,
    pub callable_declaration: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct TypedValue {
    pub(crate) value: Value,
    pub(crate) ty: Type,
}

#[derive(Debug)]
pub(crate) struct ComposedFunction {
    pub(crate) choice: bool,
    pub(crate) left: TypedValue,
    pub(crate) right: TypedValue,
    pub(crate) ty: Type,
}
impl TypedValue {
    fn plain(value: Value) -> Self {
        let ty = value.ty();
        Self { value, ty }
    }
    fn matches(&self, ty: &Type) -> bool {
        self.ty.is_subtype_of(ty)
    }
    fn tuple(values: Vec<Self>) -> Self {
        let ty = Type::Tuple(values.iter().map(|v| v.ty.clone()).collect());
        Self {
            value: Value::Tuple(values.into_iter().map(|v| v.value).collect()),
            ty,
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct AccumulationFrame {
    pub scope: usize,
    /// The number of captures when the scope was made.
    pub mark: u64,
    pub label: Option<Ident>,
}

/// A function in one environment. A module that extends another module shares the code.
#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub environment: usize,
    pub code: Arc<FunctionCode>,
}
impl std::ops::Deref for Function {
    type Target = FunctionCode;
    fn deref(&self) -> &FunctionCode {
        &self.code
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FunctionCode {
    pub syntax: crate::command::SyntaxHash,
    pub memo: Option<memo::MemoConfig>,
    pub result: Type,
    pub parameters: Vec<Parameter>,
    pub parameter_types: Vec<Type>,
    /// `is_plain` is true for the result type and for each parameter type.
    pub plain: bool,
    pub keywords: Vec<KeywordParameter>,
    pub guard: Vec<Clause>,
    pub is_default: bool,
    pub name: Option<Ident>,
    pub type_bindings: crate::VecMap<Type>,
    pub dynamic_type_bindings: crate::VecMap<Type>,
    pub body: FunctionBody,
    pub source: Arc<Source>,
    pub signature: String,
    pub accumulators: Vec<AccumulationFrame>,
    pub property: crate::command::PropertyTags,
    pub compiled: Option<&'static compiled::CompiledFunction>,
}

#[derive(Clone, Debug)]
pub(crate) struct FunctionCandidate {
    pub function: Arc<Function>,
    pub unresolved_import_order: bool,
}

impl From<Arc<Function>> for FunctionCandidate {
    fn from(function: Arc<Function>) -> Self {
        Self {
            function,
            unresolved_import_order: false,
        }
    }
}

impl std::ops::Deref for FunctionCandidate {
    type Target = Function;

    fn deref(&self) -> &Self::Target {
        &self.function
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Alias {
    parameters: Vec<Type>,
    ty: Type,
}
crate::image::record!(Alias { parameters, ty });
crate::image::record!(Binding {
    ty,
    value,
    inferred,
    callable_declaration
});
crate::image::record!(Function { environment, code });
crate::image::record!(FunctionCandidate {
    function,
    unresolved_import_order
});
impl crate::image::Stored for FunctionCode {
    /// The declared functions of modules have no type bindings and no accumulators.
    fn write(&self, w: &mut crate::image::Writer) {
        let native = matches!(
            self.body,
            FunctionBody::Constructor(_) | FunctionBody::Native { .. }
        );
        self.syntax.write(!native, w);
        self.memo.write(w);
        self.result.write(w);
        self.parameters.write(w);
        self.parameter_types.write(w);
        self.plain.write(w);
        self.keywords.write(w);
        crate::image::write_guard(&self.guard, w);
        self.is_default.write(w);
        self.name.write(w);
        self.body.write(w);
        self.source.write(w);
        self.signature.write(w);
        self.property.write(w);
    }
    fn read(r: &mut crate::image::Reader) -> Self {
        let mut code = Self {
            syntax: crate::command::SyntaxHash::read(r),
            memo: Stored::read(r),
            result: Stored::read(r),
            parameters: Stored::read(r),
            parameter_types: Stored::read(r),
            plain: Stored::read(r),
            keywords: Stored::read(r),
            guard: crate::image::read_guard(r),
            is_default: Stored::read(r),
            name: Stored::read(r),
            type_bindings: crate::VecMap::new(),
            dynamic_type_bindings: crate::VecMap::new(),
            body: Stored::read(r),
            source: Stored::read(r),
            signature: Stored::read(r),
            accumulators: Vec::new(),
            property: Stored::read(r),
            compiled: None,
        };
        code.compiled = compiled::find(&code.source, code.body.span());
        code
    }
}

pub struct Session {
    resource_reader: Option<Arc<dyn crate::ResourceReader>>,
    files: files::Files,
    parser: CommandParser,
    concrete_patterns: std::cell::RefCell<concrete::PatternCache>,
    regexes: std::cell::RefCell<regex::Cache>,
    type_names: std::cell::RefCell<declarations::TypeNames>,
    grammar_environment: Shared<runtime_grammar::GrammarEnvironment>,
    scopes: crate::scopes::Scopes,
    imports: Shared<BTreeSet<String>>,
    datatypes: Shared<crate::fields::Datatypes>,
    constructor_index: crate::fields::ConstructorIndex,
    aliases: Shared<BTreeMap<Name, Shared<Alias>>>,
    visible_types: Option<Shared<BTreeSet<Name>>>,
    module: Option<modules::ActiveModule>,
    repl_environment: Option<modules::ModuleEnvironment>,
    capture_content: bool,
    content_attachment: Option<interactive_content::Attachment>,
    next_content_id: u64,
    content_paused: bool,
}
impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
impl Session {
    pub fn new() -> Self {
        Self {
            resource_reader: None,
            files: files::Files::default(),
            parser: CommandParser::new(),
            concrete_patterns: std::cell::RefCell::default(),
            regexes: std::cell::RefCell::default(),
            type_names: std::cell::RefCell::default(),
            grammar_environment: Shared::default(),
            scopes: crate::scopes::Scopes::new(),
            imports: Shared::default(),
            datatypes: crate::reification::schemas().clone().into(),
            constructor_index: Default::default(),
            aliases: Shared::default(),
            visible_types: None,
            module: None,
            repl_environment: None,
            capture_content: false,
            content_attachment: None,
            next_content_id: 1,
            content_paused: false,
        }
    }
    pub fn reset(&mut self) {
        self.files.memory = memory_fs::MemoryFiles::default();
        self.concrete_patterns.get_mut().clear();
        self.scopes = crate::scopes::Scopes::new();
        self.imports.clear();
        self.grammar_environment = Shared::default();
        self.datatypes = crate::reification::schemas().clone().into();
        self.aliases.clear();
        self.visible_types = None;
        self.module = None;
        self.repl_environment = None;
        self.capture_content = false;
        self.content_attachment = None;
        self.content_paused = false;
    }
    /// Use modules from `prepare_module_artifact` instead of parsing their sources.
    /// Reset preserves them.
    pub fn load_prepared_modules(&mut self, artifact: &[u8]) -> Result<(), String> {
        *self.parser.prepared.get_mut() = crate::prepared::PreparedSources::read(artifact)?;
        Ok(())
    }
    /// Set host file access. Reset clears Rascal state and preserves this host configuration.
    pub fn set_resource_reader(&mut self, reader: impl crate::ResourceReader + 'static) {
        self.resource_reader = Some(Arc::new(reader));
    }
    /// Enable native file and cwd URIs for trusted Rascal code. Use the process's OS permissions.
    /// Reset preserves this host setting.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_native_file_access(&mut self, enabled: bool) {
        self.files.native_access = enabled;
    }
    pub fn evaluate(&mut self, source: &str, code: &str) -> Evaluation {
        self.evaluate_with_interrupt(source, code, &|| false)
    }
    pub fn evaluate_with_interrupt(
        &mut self,
        source: &str,
        code: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        let command = self.parser.parse(source, code, interrupt);
        if matches!(&command,Ok(Command::Import(name,_)) if !modules::native_module(name) && crate::standard_library::source(name).is_some())
        {
            let (active, inputs) = self
                .module
                .as_ref()
                .map(|m| (m.source.clone(), m.inputs.clone()))
                .unwrap_or_else(|| {
                    (
                        "repl:///imports.rsc".into(),
                        vec![ModuleSource {
                            source: "repl:///imports.rsc".into(),
                            code: "module Repl".into(),
                        }],
                    )
                });
            return self
                .evaluate_workspace_with_interrupt(source, code, &active, &inputs, interrupt)
                .result;
        }
        self.evaluate_repl(source, code, command, interrupt)
    }
    /// Run a test function with random arguments, as the pinned JVM test runner does (D48).
    /// `test` is an expression that names one test function, for example `M::\\t`.
    /// The value is `true` when all tries pass. A failure gives `false` or the error,
    /// and the output gives the seed and the arguments of the failing try.
    pub fn run_property_test(
        &mut self,
        source: &str,
        test: &str,
        seed: u64,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        let code = format!("{test};");
        let command =
            self.parser
                .parse(source, &code, interrupt)
                .and_then(|command| match command {
                    Command::Expression(e)
                    | Command::Statement(Stmt {
                        kind: StmtKind::Expr(e),
                        ..
                    }) => Ok(Command::PropertyTest(e, seed)),
                    _ => Err(Diagnostic::at(
                        &Source::new(source, &code),
                        Span {
                            start: 0,
                            end: test.chars().count(),
                        },
                        "UnsupportedOperation",
                        "A property test requires an expression that names the test function.",
                    )),
                });
        self.evaluate_repl(source, &code, command, interrupt)
    }
    fn evaluate_current_with_interrupt(
        &mut self,
        source: &str,
        code: &str,
        command: Result<Command, Diagnostic>,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        let command = match command {
            Ok(c) => c,
            Err(d) => {
                return Evaluation::error(d);
            }
        };
        let mut e = Evaluator {
            session: self,
            source: Arc::new(Source::new(source, code)),
            interrupt,
            scope: 0,
            output: String::new(),
            depth: 0,
            stack_base: stack_address(),
            loops: 0,
            accumulators: Vec::new(),
            control_labels: Vec::new(),
            visits: Vec::new(),
            type_bindings: crate::VecMap::new(),
            dynamic_type_bindings: crate::VecMap::new(),
            function_name: None,
            current_span: Span { start: 0, end: 0 },
            literal_span: None,
        };
        let result = e.command(command);
        e.evaluation(result)
    }
}
impl Evaluation {
    pub(crate) fn error(diagnostic: Diagnostic) -> Self {
        Self {
            preview: None,
            display: None,
            value: None,
            output: String::new(),
            diagnostic: Some(diagnostic),
        }
    }
}
impl Evaluator<'_> {
    /// The answer to the host for the result of a command.
    fn evaluation(&mut self, result: Result<TypedValue, ExecutionError>) -> Evaluation {
        let response = match result {
            Ok(TypedValue {
                value: Value::Void, ..
            }) => Evaluation {
                preview: None,
                display: None,
                value: None,
                output: std::mem::take(&mut self.output),
                diagnostic: None,
            },
            Ok(v) => {
                let preview = self.capture_content_value(&v);
                match preview {
                    Ok(preview) => Evaluation {
                        preview,
                        display: content::display(&v.value),
                        value: Some(v.value.display()),
                        output: std::mem::take(&mut self.output),
                        diagnostic: None,
                    },
                    Err(error) => Evaluation {
                        preview: None,
                        display: None,
                        value: Some(v.value.display()),
                        output: std::mem::take(&mut self.output),
                        diagnostic: Some(error.into_diagnostic(&self.source)),
                    },
                }
            }
            Err(error) => {
                let diagnostic = match error {
                    ExecutionError::Diagnostic(d) => *d,
                    ExecutionError::Thrown(exception) => exception.diagnostic,
                    ExecutionError::Transfer(_) => Diagnostic::at(
                        &self.source,
                        Span { start: 0, end: 0 },
                        "UnexpectedControlFlow",
                        "Control flow has no enclosing target.",
                    ),
                };
                Evaluation {
                    preview: None,
                    display: None,
                    value: None,
                    output: std::mem::take(&mut self.output),
                    diagnostic: Some(diagnostic),
                }
            }
        };
        self.session.scopes.collect();
        response
    }
}

#[derive(Debug)]
enum Flow {
    Value(TypedValue),
    Return(TypedValue),
    Break(Option<crate::name::Ident>),
    Continue(Option<crate::name::Ident>),
    Fail(Option<crate::name::Ident>),
    Insert(TypedValue),
    RejectCall,
    /// Compiled code leaves a Rust closure for a target outside it.
    Leave,
}
#[derive(Debug)]
enum ExecutionError {
    Diagnostic(Box<Diagnostic>),
    Thrown(Box<ThrownValue>),
    Transfer(Box<Flow>),
}
impl ExecutionError {
    fn into_diagnostic(self, source: &Source) -> Diagnostic {
        match self {
            Self::Diagnostic(d) => *d,
            Self::Thrown(e) => e.diagnostic,
            Self::Transfer(_) => Diagnostic::at(
                source,
                Span { start: 0, end: 0 },
                "UnexpectedControlFlow",
                "Control flow has no enclosing target.",
            ),
        }
    }
    fn kind(&self) -> Option<&str> {
        match self {
            Self::Diagnostic(d) => Some(&d.kind),
            Self::Thrown(e) => Some(&e.diagnostic.kind),
            Self::Transfer(_) => None,
        }
    }
}
#[derive(Debug)]
struct ThrownValue {
    dispatch_mismatch: bool,
    value: Value,
    diagnostic: Diagnostic,
}
impl From<Diagnostic> for ExecutionError {
    fn from(d: Diagnostic) -> Self {
        Self::Diagnostic(Box::new(d))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ClauseMode {
    // Comprehensions and for statements reuse each generator scope.
    Shared,
    // Reducers replace the final clause scope after each complete result.
    Fresh,
    // all uses result scopes and stops at the first failed clause.
    Universal,
    // any writes bindings in the current scope, as the reference does.
    Any,
}

#[derive(Default)]
struct WalkResult {
    matched: bool,
    rejected: bool,
    stopped: bool,
}
type SliceBounds = (Option<BigInt>, Option<BigInt>, Option<BigInt>);

#[derive(Default)]
struct RenderedString {
    text: String,
    indent: String,
}
impl RenderedString {
    fn push(&mut self, text: &str, indent: &str) {
        self.text.push_str(text);
        self.indent = indent.into();
    }
}

// Keep this bound consistent for calls and lazy keyword defaults.
/// The stack bytes that one evaluation can use before a resource diagnostic.
/// The remaining bytes are for the work between two checks. A Wasm build has a
/// linear stack of 2 MiB (`build.rs`). V8 also keeps a machine stack, which the
/// guard cannot read. That stack overflows after 1.4 MiB of linear stack or more.
const STACK_LIMIT: usize = if cfg!(target_arch = "wasm32") {
    1024 * 1024
} else {
    // A Rust thread has 2 MiB by default.
    1536 * 1024
};

/// The address of a local variable. The stack grows to lower addresses.
#[inline(never)]
fn stack_address() -> usize {
    let marker = 0_u8;
    std::hint::black_box(&marker) as *const u8 as usize
}

/// See `Evaluator::assign_element`.
type ReleaseCollection<'r> = dyn FnMut(
        &mut Evaluator,
        &Type,
        &dyn Fn(&Value) -> bool,
        &dyn Fn(&Type) -> bool,
    ) -> Result<(), ExecutionError>
    + 'r;

struct Evaluator<'a> {
    session: &'a mut Session,
    source: Arc<Source>,
    interrupt: &'a dyn Fn() -> bool,
    scope: usize,
    output: String,
    depth: usize,
    /// The stack address at the start of the evaluation.
    stack_base: usize,
    loops: usize,
    type_bindings: crate::VecMap<Type>,
    dynamic_type_bindings: crate::VecMap<Type>,
    function_name: Option<Ident>,
    current_span: Span,
    /// The current span after the last literal of a pattern.
    literal_span: Option<Span>,
    accumulators: Vec<AccumulationFrame>,
    control_labels: Vec<Ident>,
    visits: Vec<Option<String>>,
}
/// The result of `value is name`. `None`: the value is not a node.
fn has_constructor(value: &Value, ty: &Type, name: &str) -> Option<bool> {
    match (value, ty.unlabel()) {
        (tree, ty) if crate::fields::is_concrete_tree(tree, ty) => Some(
            !concrete::tree_application(tree).is_some_and(|(production, _)| {
                concrete::parts(production, "Production", "error").is_some()
            }) && concrete::constructor_name(tree) == Some(name),
        ),
        (Value::Data { constructor, .. }, Type::Named(_) | Type::Applied(..) | Type::Node) => {
            Some(constructor == name)
        }
        (Value::Node { name: actual, .. }, Type::Node) => Some(actual == name),
        _ => None,
    }
}
impl Evaluator<'_> {
    fn error(&self, span: Span, kind: &str, message: impl Into<String>) -> ExecutionError {
        if matches!(kind, "EmptyList" | "EmptySet" | "UnavailableInformation") {
            return self.runtime_error(span, kind, message, vec![]);
        }
        Diagnostic::at(&self.source, span, kind, message).into()
    }
    fn check(&self, span: Span) -> Result<(), ExecutionError> {
        if (self.interrupt)() {
            Err(self.error(span, "Interrupted", "Execution was interrupted."))
        } else {
            Ok(())
        }
    }
    /// Each recursive step of the evaluator calls this guard.
    fn check_stack(&self, span: Span) -> Result<(), ExecutionError> {
        if self.stack_base.saturating_sub(stack_address()) > STACK_LIMIT {
            return Err(self.error(
                span,
                "ResourceLimit",
                "The evaluation exceeded the stack limit.",
            ));
        }
        Ok(())
    }
    fn semantic(&self, message: &'static str, span: Span) -> ExecutionError {
        self.error(span, "UnsupportedOperation", message)
    }
    fn lookup(&self, name: Ident) -> Option<&Binding> {
        self.session.scopes.lookup(self.scope, name, false)
    }
    // QualifiedNamePattern uses getSimpleVariable, which excludes named functions.
    fn lookup_variable(&self, name: Ident) -> Option<&Binding> {
        self.session.scopes.lookup(self.scope, name, true)
    }
    fn lookup_mut(&mut self, name: Ident) -> Option<&mut Binding> {
        self.session.scopes.lookup_mut(self.scope, name)
    }
    fn insert(&mut self, name: impl Into<Ident>, binding: Binding) {
        self.session
            .scopes
            .get_mut(self.scope)
            .bindings
            .insert(name.into(), binding);
    }
    fn exists_here(&self, name: &str) -> bool {
        self.session
            .scopes
            .get(self.scope)
            .bindings
            .contains_key(name.into())
    }
    fn validate_type(&self, ty: &Type, span: Span) -> Result<(), ExecutionError> {
        self.resolve_type(ty, span).map(|_| ())
    }
    fn command(&mut self, command: Command) -> Result<TypedValue, ExecutionError> {
        self.check(Span { start: 0, end: 0 })?;
        match command {
            Command::Extend(name, span) => self.extend_module(&name, span),
            Command::Grammar { code, span, .. } => self.declare_grammar(&code, span),
            Command::Expression(_) | Command::PropertyTest(..) if STANDALONE => no_evaluator(),
            Command::Expression(e) => {
                let parent = self.scope;
                self.scope = self.session.scopes.allocate(parent);
                let result = self.expr(&e);
                self.scope = parent;
                result
            }
            Command::Statement(s) => match self.control_stmt(&s)? {
                Flow::Value(v) => Ok(v),
                _ => Err(self.error(
                    s.span,
                    "UnexpectedControlFlow",
                    "This control statement requires an enclosing function or loop.",
                )),
            },
            Command::Alias {
                name,
                parameters,
                ty,
                span,
            } => self.declare_alias(name, parameters, ty, span),
            Command::Import(name, span) => {
                if self.repl_scope()
                    && self.module_scope().is_some_and(|scope| {
                        self.session.scopes.get(scope).module_name.as_deref() == Some(&name)
                    })
                {
                    return Ok(TypedValue::plain(Value::Void));
                }
                let imported = self
                    .session
                    .scopes
                    .get(self.scope)
                    .imports
                    .get(&name)
                    .copied()
                    .or_else(|| {
                        self.repl_scope()
                            .then(|| {
                                self.session
                                    .module
                                    .as_ref()
                                    .and_then(|m| m.modules.get(&name).copied())
                            })
                            .flatten()
                    });
                if let Some(id) = imported {
                    let scope = self.session.scopes.get_mut(self.scope);
                    scope.imports.insert(name.clone(), id);
                    if self.scope == 0 {
                        scope.import_order.insert(name.clone());
                    }
                    self.session.imports.insert(name);
                    return Ok(TypedValue::plain(Value::Void));
                }
                if !modules::native_module(&name) {
                    return Err(self.error(
                        span,
                        "UnsupportedModule",
                        format!("Module {name:?} is not supported yet."),
                    ));
                }
                if name == "Type" {
                    self.import_reification(span)?;
                }
                if name == "ParseTree" {
                    self.import_parse_tree(span)?;
                }
                if name == "Exception" {
                    self.import_native_adt(
                        "Exception",
                        "RuntimeException",
                        exceptions::runtime_schema(),
                        span,
                    )?;
                }
                if content::module(&name) {
                    self.import_content(&name, span)?;
                }
                if name == "util::Maybe" {
                    self.import_maybe(span)?;
                }
                if self.scope == 0 {
                    self.session
                        .scopes
                        .get_mut(0)
                        .import_order
                        .insert(name.clone());
                }
                self.session.imports.insert(name);
                Ok(TypedValue::plain(Value::Void))
            }
            Command::Function {
                syntax,
                result,
                name,
                parameters,
                keywords,
                guard,
                is_default,
                body,
                property,
                span,
            } => self.declare_function(
                syntax, result, name, parameters, keywords, guard, is_default, body, property, span,
            ),
            Command::PropertyTest(test, seed) => self.property_test(&test, seed),
            Command::Data {
                name,
                parameters,
                keywords,
                constructors,
                span,
            } => self.declare_data(name, parameters, keywords, constructors, span),
        }
    }
    // ModuleEnvironment.getVariable checks an ADT prefix before a module prefix.
    fn qualified_constructor(
        &self,
        datatype: &str,
        member: &str,
        span: Span,
    ) -> Result<Option<TypedValue>, ExecutionError> {
        let identity = match self.session.aliases.get(datatype).map(|alias| &alias.ty) {
            Some(Type::Named(name) | Type::Applied(name, _))
                if crate::scopes::split_qualified(name)
                    .is_some_and(|(_, local)| local == datatype) =>
            {
                name
            }
            _ => datatype,
        };
        let Some(schema) = self.session.datatypes.get(identity) else {
            return Ok(None);
        };
        if self
            .resolve_type(&Type::Named(datatype.into()), span)
            .is_err()
        {
            return Ok(None);
        }
        let missing = || {
            self.error(
                span,
                "UndeclaredVariable",
                format!("Name {datatype}::{member} is not declared in this scope."),
            )
        };
        if schema.native_origin == Some("Content") {
            // Native helpers also belong to the namespace of their return ADT.
            let name = format!("Content::{member}");
            let returns_datatype = |ty: &Type| match ty {
                Type::Function(result, _) => {
                    matches!(result.unlabel(), Type::Named(n) | Type::Applied(n, _) if n == datatype)
                }
                _ => false,
            };
            if let Some(ty) = content::callable_type(&name) {
                let valid = match &ty {
                    Type::Overloaded(alternatives) => alternatives.iter().all(returns_datatype),
                    _ => returns_datatype(&ty),
                };
                if valid {
                    return Ok(Some(TypedValue::plain(Value::Builtin(name))));
                }
            }
            return Err(missing());
        }
        let mut cursor = Some(self.scope);
        let mut external = false;
        while let Some(id) = cursor {
            let scope = self.session.scopes.get(id);
            let mut candidates = Vec::new();
            let mut consider = |binding: &Binding| {
                let mut add = |constructor: &Arc<crate::value::Constructor>| {
                    if constructor.datatype == identity
                        && constructor.name == member
                        && !candidates
                            .iter()
                            .any(|old: &Arc<crate::value::Constructor>| {
                                Arc::ptr_eq(old, constructor)
                                    || (old.source.name() == constructor.source.name()
                                        && old.fields == constructor.fields)
                            })
                    {
                        candidates.push(constructor.clone());
                    }
                };
                match &binding.value {
                    Value::Constructor(constructor) => add(constructor),
                    Value::Function(functions) if binding.callable_declaration => {
                        for function in functions {
                            if let FunctionBody::Constructor(constructor) = &function.body {
                                add(constructor);
                            }
                        }
                    }
                    _ => {}
                }
            };
            if !external
                || scope
                    .exports
                    .as_ref()
                    .is_some_and(|names| names.contains(member))
            {
                if let Some(binding) = scope.bindings.get(member.into()) {
                    consider(binding);
                }
                if let Some(binding) = scope.shadowed_constructors.get(&member.into()) {
                    consider(binding);
                }
            }
            if !external {
                for target in scope.imports.values() {
                    let imported = self.session.scopes.get(*target);
                    if imported
                        .exports
                        .as_ref()
                        .is_some_and(|names| names.contains(member))
                    {
                        if let Some(binding) = imported.exported_binding(member.into()) {
                            consider(binding);
                        }
                        if let Some(binding) = imported.shadowed_constructors.get(&member.into()) {
                            consider(binding);
                        }
                    }
                }
            }
            if candidates.len() > 1 {
                if candidates.iter().enumerate().any(|(i, current)| {
                    candidates[..i].iter().any(|old| {
                        crate::fields::same_constructor_signature(&old.fields, &current.fields)
                    })
                }) {
                    return Err(self.error(
                        span,
                        "UnsupportedOverloading",
                        "Multiple visible constructor declarations have identical parameter types.",
                    ));
                }
                return Ok(Some(TypedValue::plain(Value::Function(
                    candidates
                        .iter()
                        .map(|c| self.constructor_alternative(c))
                        .collect(),
                ))));
            }
            if let Some(constructor) = candidates.pop() {
                return Ok(Some(TypedValue::plain(Value::Constructor(constructor))));
            }
            if external {
                break;
            }
            external = id == 0;
            cursor = scope.parent;
        }
        Err(missing())
    }
    fn constructor_fields<'a>(
        &'a self,
        datatype: &str,
        constructor: &str,
        declaration: Option<&'a crate::value::Constructor>,
        arity: usize,
        span: Span,
    ) -> Result<&'a [(Type, String)], ExecutionError> {
        declaration
            .map(|value| value.fields.as_slice())
            .or_else(|| {
                self.session
                    .datatypes
                    .get(datatype)?
                    .fields(constructor, arity)
                    .map(|fields| fields.positional.as_slice())
            })
            .filter(|fields| fields.len() == arity)
            .ok_or_else(|| {
                self.error(
                    span,
                    "UnsupportedOperation",
                    "The constructor fields are unavailable.",
                )
            })
    }
    /// A variable that a local scope or the module declares under this name.
    fn variable(&self, name: Ident) -> Option<&Binding> {
        if crate::scopes::split_qualified(&name).is_some() {
            return None;
        }
        self.session
            .scopes
            .lexical_binding(self.scope, name)
            .filter(|b| !b.callable_declaration && !matches!(b.value, Value::Constructor(_)))
    }
    fn resolve_name(&self, name: Ident, span: Span) -> Result<TypedValue, ExecutionError> {
        if let Some(binding) = self.variable(name) {
            return self.read_name_binding(name, binding, span);
        }
        let qualified = crate::scopes::split_qualified(&name);
        let span = self.trim_span(span);
        if let Some((module, member)) = qualified {
            if let Some(constructor) = self.qualified_constructor(module, member, span)? {
                return Ok(constructor);
            }
            let mut cursor = Some(self.scope);
            while let Some(id) = cursor {
                let scope = self.session.scopes.get(id);
                let own = scope.module_name.as_deref() == Some(module);
                let target = if own {
                    Some(id)
                } else {
                    scope.imports.get(module).copied()
                };
                if let Some(target) = target {
                    let target_scope = self.session.scopes.get(target);
                    let binding = if !own
                        && target_scope
                            .shadowed_constructors
                            .contains_key(&member.into())
                    {
                        target_scope.exported_binding(member.into())
                    } else {
                        target_scope.bindings.get(member.into())
                    };
                    if let Some(binding) = binding {
                        return self.binding_value(binding, span);
                    }
                    return Err(self.error(
                        span,
                        "UndeclaredVariable",
                        format!("Name {name:?} is not exported by this module."),
                    ));
                }
                cursor = scope.parent;
            }
        }
        self.check_import_collision(name, span, false)?;
        if let Some(value) = self.imported_function(name) {
            return Ok(value);
        }
        if let Some(b) = self.lookup(name) {
            if let Value::Constructor(constructor) = &b.value {
                if crate::scopes::split_qualified(&name).is_none()
                    && crate::reification::schemas()
                        .get(constructor.datatype.as_str())
                        .and_then(|s| s.constructors.get(name.as_str()))
                        .is_some_and(|fields| fields.positional == constructor.fields)
                    && library::available(&name, &self.session.imports)
                {
                    return Ok(TypedValue::plain(Value::Builtin(format!(
                        "type-schema::{name}"
                    ))));
                }
            }
            return self.read_name_binding(name, b, span);
        }
        if let Some((module, _)) = crate::scopes::split_qualified(&name) {
            if !self.session.imports.contains(module) {
                return Err(self.error(
                    span,
                    "UndeclaredModule",
                    format!("Module {module:?} is not imported."),
                ));
            }
        }
        let builtin = name == "type" || library::available(&name, &self.session.imports);
        if builtin {
            if crate::scopes::split_qualified(&name).is_some_and(|(module, member)| {
                content::module(module) && content::constructor_only(member)
            }) {
                return Err(self.error(
                    span,
                    "UndeclaredVariable",
                    format!("Name {name:?} is not declared in this scope."),
                ));
            }
            let name =
                content::builtin_name(&name, &self.session.imports).unwrap_or_else(|| name.into());
            return Ok(TypedValue::plain(Value::Builtin(name)));
        }
        Err(self.error(
            span,
            if name == "it" {
                "UnguardedIt"
            } else {
                "UndeclaredVariable"
            },
            format!("Name {name:?} is not declared in this scope."),
        ))
    }
    fn read_name_binding(
        &self,
        name: Ident,
        binding: &Binding,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(binding.value, Value::Uninitialized) {
            return Err(self.error(
                self.trim_span(span),
                "UninitializedVariable",
                format!("Variable {name:?} is not initialized."),
            ));
        }
        Ok(TypedValue {
            value: binding.value.clone(),
            ty: binding.ty.clone(),
        })
    }
    fn walk_clauses<F>(
        &mut self,
        clauses: &[Clause],
        index: usize,
        mode: ClauseMode,
        visit: &mut F,
    ) -> Result<WalkResult, ExecutionError>
    where
        F: FnMut(&mut Self) -> Result<bool, ExecutionError>,
    {
        self.walk_condition_clauses(clauses, index, mode, visit)
    }
    fn comprehension(
        &mut self,
        kind: &CollectionKind,
        heads: &[Expr],
        map_value: Option<&Expr>,
        clauses: &[Clause],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let mut elements = crate::entries::Elements::default();
        let mut mappings = crate::entries::Entries::default();
        let mut element_type = Type::Void;
        let mut key_type = Type::Void;
        let result = self.walk_clauses(clauses, 0, ClauseMode::Shared, &mut |e| {
            e.check(span)?;
            if let Some(value) = map_value {
                let key = e.collection_value(&heads[0])?;
                let value = e.collection_value(value)?;
                key_type = key_type.lub(&key.ty);
                element_type = element_type.lub(&value.ty);
                if let Some(i) = mappings.find(&key.value).map_err(|m| e.semantic(m, span))? {
                    *mappings.value_mut(i) = value.value;
                } else {
                    mappings.push_new((key.value, value.value));
                }
            } else {
                for value in e.elements(heads, &mut element_type)? {
                    if matches!(kind, CollectionKind::List)
                        || !elements
                            .holds(&value.value)
                            .map_err(|m| e.semantic(m, span))?
                    {
                        elements.push_new(value.value);
                    }
                }
            }
            Ok(false)
        });
        self.scope = parent;
        result?;
        Ok(match kind {
            CollectionKind::List => TypedValue {
                value: Value::List(elements.into()),
                ty: Type::List(Shared::from(element_type)),
            },
            CollectionKind::Set => TypedValue {
                value: Value::Set(elements.into()),
                ty: Type::Set(Shared::from(element_type)),
            },
            CollectionKind::Map => TypedValue {
                value: Value::Map(mappings.into()),
                ty: Type::Map(Shared::from(key_type), Shared::from(element_type)),
            },
        })
    }
    fn quantifier(&mut self, all: bool, clauses: &[Clause]) -> Result<Value, ExecutionError> {
        let parent = self.scope;
        if all {
            self.scope = self.session.scopes.allocate(parent);
        }
        let result = self.walk_clauses(
            clauses,
            0,
            if all {
                ClauseMode::Universal
            } else {
                ClauseMode::Any
            },
            &mut |_| Ok(!all),
        );
        self.scope = parent;
        let result = result?;
        Ok(Value::Boolean(result.matched && (!all || !result.rejected)))
    }
    fn reducer(
        &mut self,
        initial: &Expr,
        result: &Expr,
        clauses: &[Clause],
    ) -> Result<TypedValue, ExecutionError> {
        let mut accumulator = self.collection_value(initial)?;
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let evaluation = self.walk_clauses(clauses, 0, ClauseMode::Fresh, &mut |e| {
            let scope = e
                .session
                .scopes
                .find(e.scope, "it".into())
                .unwrap_or(e.scope);
            e.session.scopes.get_mut(scope).bindings.insert(
                "it".into(),
                Binding {
                    ty: accumulator.ty.clone(),
                    value: accumulator.value.clone(),
                    inferred: true,
                    callable_declaration: false,
                },
            );
            accumulator = e.collection_value(result)?;
            Ok(false)
        });
        self.scope = parent;
        evaluation?;
        Ok(accumulator)
    }
    fn render_parts(
        &mut self,
        parts: &[StringPart],
        output: &mut RenderedString,
    ) -> Result<(), ExecutionError> {
        for part in parts {
            match part {
                StringPart::Text {
                    value,
                    indent,
                    kind,
                    ..
                } => {
                    output.push(
                        value,
                        match kind {
                            StringTextKind::Pre | StringTextKind::Middle => indent,
                            StringTextKind::Post => "",
                        },
                    );
                }
                StringPart::Expression(expression) => {
                    let value = self.expr(expression)?;
                    self.insert_text(value, output, expression.span)?;
                }
                StringPart::Template(template) => self.render_template(template, output)?,
            }
        }
        Ok(())
    }
    fn insert_text(
        &self,
        value: TypedValue,
        output: &mut RenderedString,
        span: Span,
    ) -> Result<(), ExecutionError> {
        let value = self.required_value(value, span)?;
        let text = match value.value {
            Value::String(s) => s,
            other => other
                .tree_yield()
                .or_else(|| reified_type_text(&other))
                .unwrap_or_else(|| other.display()),
        };
        let mut lines = text.split_inclusive('\n').peekable();
        while let Some(line) = lines.next() {
            self.check(span)?;
            output.text.push_str(line);
            if line.ends_with('\n') && lines.peek().is_some() {
                output.text.push_str(&output.indent);
            }
        }
        Ok(())
    }
    fn render_body(
        &mut self,
        body: &TemplateBody,
        output: &mut RenderedString,
    ) -> Result<(), ExecutionError> {
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = (|| {
            self.check(body.span)?;
            for statement in &body.before {
                let flow = self.control_stmt(statement)?;
                if !matches!(flow, Flow::Value(_)) {
                    return Err(ExecutionError::Transfer(Box::new(flow)));
                }
            }
            self.render_parts(&body.parts, output)?;
            for statement in &body.after {
                let flow = self.control_stmt(statement)?;
                if !matches!(flow, Flow::Value(_)) {
                    return Err(ExecutionError::Transfer(Box::new(flow)));
                }
            }
            Ok(())
        })();
        self.scope = parent;
        result
    }
    fn render_template(
        &mut self,
        template: &StringTemplate,
        output: &mut RenderedString,
    ) -> Result<(), ExecutionError> {
        let frame = if matches!(
            template,
            StringTemplate::For { .. }
                | StringTemplate::While { .. }
                | StringTemplate::DoWhile { .. }
        ) {
            Some(self.begin_accumulation(None))
        } else {
            None
        };
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = (|| {
            match template {
                StringTemplate::If {
                    clauses,
                    then_body,
                    else_body,
                } => {
                    let mut accepted = false;
                    self.walk_clauses(clauses, 0, ClauseMode::Shared, &mut |e| match e
                        .render_body(then_body, output)
                    {
                        Err(ExecutionError::Transfer(flow))
                            if matches!(&*flow, Flow::Fail(None)) =>
                        {
                            Ok(false)
                        }
                        Err(error) => Err(error),
                        Ok(()) => {
                            accepted = true;
                            Ok(true)
                        }
                    })?;
                    if !accepted {
                        if let Some(body) = else_body {
                            self.render_body(body, output)?;
                        }
                    }
                }
                StringTemplate::For { clauses, body } => {
                    self.loops += 1;
                    let result =
                        self.walk_clauses(clauses, 0, ClauseMode::Shared, &mut |e| match e
                            .render_body(body, output)
                        {
                            Ok(()) => Ok(false),
                            Err(ExecutionError::Transfer(flow)) => match *flow {
                                Flow::Continue(None) | Flow::Fail(None) => Ok(false),
                                Flow::Break(None) => Ok(true),
                                other => Err(ExecutionError::Transfer(Box::new(other))),
                            },
                            Err(error) => Err(error),
                        });
                    self.loops -= 1;
                    result?;
                }
                StringTemplate::While { condition, body }
                | StringTemplate::DoWhile { condition, body } => {
                    self.loops += 1;
                    let result = self
                        .iterate_while(
                            condition,
                            matches!(template, StringTemplate::DoWhile { .. }),
                            None,
                            body.span,
                            &mut |e| match e.render_body(body, output) {
                                Ok(()) => Ok(Flow::Value(TypedValue::plain(Value::Void))),
                                Err(ExecutionError::Transfer(flow)) => Ok(*flow),
                                Err(error) => Err(error),
                            },
                        )
                        .and_then(|flow| match flow {
                            Flow::Value(_) => Ok(()),
                            other => Err(ExecutionError::Transfer(Box::new(other))),
                        });
                    self.loops -= 1;
                    result?;
                }
            }
            Ok(())
        })();
        self.scope = parent;
        if let Some(frame) = frame {
            self.finish_accumulation(
                frame,
                result.map(|()| Flow::Value(TypedValue::plain(Value::Void))),
            )
            .map(|_| ())
        } else {
            result
        }
    }
    fn runtime_failure(error: &ExecutionError) -> bool {
        matches!(error, ExecutionError::Thrown(_))
            || matches!(error, ExecutionError::Diagnostic(d) if matches!(d.kind.as_str(),
            "UnavailableInformation" | "NoParent" | "InvalidUseOfLocation" | "MalFormedURI" | "ArithmeticException" | "AssertionFailed" | "IndexOutOfBounds" | "NoSuchKey" | "MultipleKey" | "NoSuchField" | "NameMismatch" | "ArityMismatch" | "EmptyList" | "EmptySet" | "CallFailed" | "IllegalArgument" | "ParseError" | "IO"))
    }
    /// The value of `name?`.
    fn name_defined(&self, name: Ident, span: Span) -> Result<bool, ExecutionError> {
        if let Some(Binding {
            value: Value::Boolean(present),
            ..
        }) = self.lookup_variable(keyword_presence_name(&name).into())
        {
            return Ok(*present);
        }
        match self.resolve_name(name, span) {
            Ok(_) => Ok(true),
            Err(ExecutionError::Diagnostic(d))
                if matches!(
                    d.kind.as_str(),
                    "UndeclaredVariable" | "UninitializedVariable"
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
    fn expression_defined(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        self.check(expression.span)?;
        match &expression.kind {
            ExprKind::Name(name) => self.name_defined(*name, expression.span),
            ExprKind::Index(receiver, indices) => {
                let value = self.expr(receiver)?;
                let keys = self.subscript_keys(indices)?;
                self.subscript_defined(&value, &keys, indices[0].span)
            }
            ExprKind::Field(receiver, name) => {
                let value = self.expr(receiver)?;
                self.field_defined(&value, name, receiver.span)
            }
            _ => match self.expr(expression) {
                Ok(_) => Ok(true),
                Err(error) if Self::runtime_failure(&error) => Ok(false),
                Err(error) => Err(error),
            },
        }
    }
    fn subscript_defined(
        &self,
        value: &TypedValue,
        keys: &[Option<TypedValue>],
        first: Span,
    ) -> Result<bool, ExecutionError> {
        let span = if keys.len() == 1 {
            first
        } else {
            self.current_span
        };
        if let Some(result) = self.relation_keys_defined(value, keys.len(), span) {
            return result;
        }
        let key = self.single_subscript(keys, span)?;
        self.key_defined(value, key, first)
    }
    fn field_defined(
        &mut self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        if let (Value::Location(location), Type::Loc, "ls") =
            (&value.value, value.ty.unlabel(), name)
        {
            if self.session.files.supports(location) {
                return match self.session.files.metadata(location) {
                    Ok(info) => Ok(info.is_directory),
                    Err(crate::ResourceError::NotFound | crate::ResourceError::Io(_)) => Ok(false),
                    Err(error) => Err(self.resource_failure(location, error, span, false)),
                };
            }
            if location.scheme() == "project" && self.session.resource_reader.is_none() {
                return Ok(false);
            }
        }
        crate::fields::defined(&value.value, &value.ty, name, &self.session.datatypes)
            .map_err(|error| self.error(self.trim_span(span), error.kind, error.message))
    }
    fn validate_key_type(
        &self,
        ty: &Type,
        key: &TypedValue,
        span: Span,
    ) -> Result<(), ExecutionError> {
        if let Type::Map(expected, _) = ty.unlabel() {
            if !expected.is_subtype_of(&key.ty) && !key.ty.is_subtype_of(expected) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "The key type does not match the map key type.",
                ));
            }
        }
        Ok(())
    }
    fn key_defined(
        &self,
        value: &TypedValue,
        key: &TypedValue,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        if let Some(result) = self.relation_keys_defined(value, 1, span) {
            return result;
        }
        if crate::fields::is_concrete_tree(&value.value, &value.ty) {
            // NodeResult.isKeyDefined uses constructor arity, including for syntax lists.
            if !matches!(key.ty.unlabel(), Type::Int) {
                return Err(self.error(span, "UnexpectedType", "The index must have type int."));
            }
            if let Value::Data { fields, .. } = &value.value {
                return self.position_defined(&key.value, fields.len(), span);
            }
        }
        self.validate_key_type(&value.ty, key, span)?;
        if !matches!(value.ty.unlabel(), Type::Map(_, _)) && !matches!(key.ty.unlabel(), Type::Int)
        {
            return Err(self.error(span, "UnexpectedType", "The index must have type int."));
        }
        match (&value.value, value.ty.unlabel()) {
            (Value::Map(entries), Type::Map(_, _)) => Ok(entries
                .find(&key.value)
                .map_err(|m| self.semantic(m, span))?
                .is_some()),
            (Value::List(items), Type::List(_)) | (Value::Tuple(items), Type::Tuple(_)) => {
                self.position_defined(&key.value, items.len(), span)
            }
            (
                Value::Node {
                    children: fields, ..
                },
                Type::Node,
            )
            | (Value::Data { fields, .. }, Type::Named(_) | Type::Applied(..) | Type::Node) => {
                self.position_defined(&key.value, fields.len(), span)
            }
            (Value::String(text), Type::Str) => {
                self.position_defined(&key.value, text.chars().count(), span)
            }
            _ => Err(self.error(
                span,
                "UnsupportedOperation",
                "This value does not support a definedness check for a key.",
            )),
        }
    }
    fn position_defined(
        &self,
        key: &Value,
        length: usize,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        let Value::Integer(index) = key else {
            return Err(self.error(span, "UnexpectedType", "The index must have type int."));
        };
        let len = Integer::from(length);
        Ok(index >= &-&len && index < &len)
    }
    pub(super) fn field_result(
        &mut self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let (Value::Location(location), Type::Loc, "ls") =
            (&value.value, value.ty.unlabel(), name)
        {
            if self.session.files.supports(location) {
                return self.directory_children(location, span);
            }
        }
        if let Type::Map(key, value_type) = value.ty.unlabel() {
            if let Some(index) = [key.as_ref(), value_type.as_ref()]
                .iter()
                .position(|field| matches!(field, Type::Label(_, label) if label == name))
            {
                return self.project_value(value, &[index], span);
            }
        }
        if let Type::List(element) | Type::Set(element) = value.ty.unlabel() {
            if matches!(element.unlabel(), Type::Tuple(_)) {
                let index = crate::fields::tuple_index(element, name)
                    .map_err(|error| self.error(span, error.kind, error.message))?;
                return self.project_value(value, &[index], span);
            }
        }
        match crate::fields::read(&value.value, &value.ty, name, &self.session.datatypes) {
            Ok((value, ty)) => Ok(TypedValue { value, ty }),
            Err(error) if error.kind == "KeywordDefault" => self.keyword_default(value, name, span),
            Err(error) if error.kind == "ParseErrorRecovery" => {
                let cause = self.runtime_error(
                    span,
                    "NoSuchField",
                    error.message,
                    vec![Value::String(name.into())],
                );
                Err(self.tree_recovery_error(&value.value, cause, span))
            }
            Err(error) if error.kind == "NoSuchField" => Err(self.runtime_error(
                span,
                "NoSuchField",
                error.message,
                vec![Value::String(name.into())],
            )),
            Err(error) => Err(self.error(span, error.kind, error.message)),
        }
    }
    fn expr(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        if STANDALONE {
            return self.compiled_value(e);
        }
        self.check(e.span)?;
        self.current_span = self.trim_span(e.span);
        match &e.kind {
            ExprKind::InlineParse(ty, input) => {
                // Expression.AsType evaluates the operand before resolving the target type.
                let input = self.expr(input)?;
                self.inline_parse(ty, input, e.span)
            }
            ExprKind::DateTime(text) => self.datetime_literal(text, e.span),
            ExprKind::Name(name) => self.resolve_name(*name, e.span),
            ExprKind::Call(callee, arguments) => self.call_expr(callee, arguments, e.span),
            ExprKind::Binary(op, _, _) if matches!(op.as_str(), "<<" | ">>") => Err(self.error(
                e.span,
                "UnsupportedOperation",
                "The expression append and insert operators have no interpreter implementation.",
            )),
            ExprKind::Binary(op, left, right)
                if !matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") =>
            {
                self.binary_expr(op, left, right)
            }
            ExprKind::List(..) | ExprKind::Tuple(..) | ExprKind::Set(..) | ExprKind::Map(..) => {
                self.collection_expr(e)
            }
            _ => self.other_expression(e),
        }
    }
    #[inline(never)]
    fn other_expression(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        match &e.kind {
            ExprKind::Visit {
                label,
                strategy,
                subject,
                cases,
            } => self.visit_expression(label.as_deref(), *strategy, subject, cases, e.span),
            ExprKind::Location(parts) => self.location_literal(parts, e.span),
            ExprKind::Concrete(ty, parts, start) => {
                self.concrete_expression(ty, parts, *start, e.span)
            }
            ExprKind::Reify(ty) => self.reified_type(ty, e.span),
            ExprKind::Real(raw) => self.real_literal(raw, e.span),
            ExprKind::Integer(raw) => Ok(TypedValue::plain(Value::Integer(parse_integer(raw)))),
            ExprKind::Rational(raw) => self.rational_literal(raw, e.span),
            ExprKind::Boolean(value) => Ok(TypedValue::plain(Value::Boolean(*value))),
            ExprKind::String(value) => Ok(TypedValue::plain(Value::String(value.clone()))),

            ExprKind::Unary(op, _) if op == "!" => {
                Ok(TypedValue::plain(Value::Boolean(self.boolean_value(e)?)))
            }
            ExprKind::Unary(op, operand) => self.unary_expr(op, operand, e.span),
            ExprKind::Binary(op, _, _) if matches!(op.as_str(), "&&" | "||" | "==>" | "<==>") => {
                Ok(TypedValue::plain(Value::Boolean(self.boolean_value(e)?)))
            }
            ExprKind::Binary(..) => {
                unreachable!("The dispatcher evaluates ordinary binary expressions.")
            }
            ExprKind::Conditional(condition, yes, no) => {
                if self.boolean(condition)? {
                    self.expr(yes)
                } else {
                    self.expr(no)
                }
            }
            ExprKind::Otherwise(value, otherwise) => {
                if self.expression_defined(value)? {
                    match self.expr(value) {
                        Ok(value) => Ok(value),
                        Err(error) if Self::runtime_failure(&error) => self.expr(otherwise),
                        Err(error) => Err(error),
                    }
                } else {
                    self.expr(otherwise)
                }
            }
            ExprKind::Defined(value) => Ok(TypedValue::plain(Value::Boolean(
                self.expression_defined(value)?,
            ))),

            ExprKind::Statement(statement) => self.statement_expression(statement),
            ExprKind::Index(receiver, indices) => {
                let value = self.expr(receiver)?;
                let keys = self.subscript_keys(indices)?;
                self.subscript(&value, &keys, indices[0].span)
            }
            ExprKind::Match(_, _, _) | ExprKind::Enumerate(_, _) => {
                Ok(TypedValue::plain(Value::Boolean(self.boolean_value(e)?)))
            }
            ExprKind::Lambda { .. } => self.lambda_expression(e),
            ExprKind::Field(..)
            | ExprKind::Has(..)
            | ExprKind::Is(..)
            | ExprKind::FieldUpdate(..)
            | ExprKind::Project(..) => self.field_expr(e),

            ExprKind::Range(..) | ExprKind::RangeStep(..) | ExprKind::Slice { .. } => {
                self.range_expr(e)
            }
            ExprKind::Interpolated(parts) => self.interpolated_expr(parts),
            ExprKind::Comprehension {
                kind,
                results,
                map_value,
                clauses,
            } => self.comprehension(kind, results, map_value.as_deref(), clauses, e.span),
            ExprKind::Quantifier { all, clauses } => {
                self.quantifier(*all, clauses).map(TypedValue::plain)
            }
            ExprKind::Reducer {
                initial,
                result,
                clauses,
            } => self.reducer(initial, result, clauses),
            ExprKind::InlineParse(..)
            | ExprKind::DateTime(..)
            | ExprKind::Name(..)
            | ExprKind::Call(..)
            | ExprKind::List(..)
            | ExprKind::Tuple(..)
            | ExprKind::Set(..)
            | ExprKind::Map(..) => unreachable!("The dispatcher selects the expression group."),
            ExprKind::Splice(_) => Err(self.error(
                e.span,
                "UnsupportedOperation",
                "Splicing requires a list or set literal.",
            )),
        }
    }
    fn reified_type(&mut self, ty: &Type, span: Span) -> Result<TypedValue, ExecutionError> {
        let ty = self.resolve_type(ty, span)?;
        let value = self.reify_with_grammar(&ty).map_err(|message| {
            if message == "Execution was interrupted." {
                self.error(span, "Interrupted", message)
            } else {
                self.semantic(message, span)
            }
        })?;
        Ok(TypedValue::plain(value))
    }
    fn real_literal(&self, raw: &str, span: Span) -> Result<TypedValue, ExecutionError> {
        let raw = raw.strip_suffix(['d', 'D']).unwrap_or(raw);
        let value = crate::decimal::Decimal::parse(raw).map_err(|m| {
            if m.contains("limit") || m.contains("range") {
                self.decimal_error(m, span)
            } else {
                self.error(span, "NumberFormatException", m)
            }
        })?;
        Ok(TypedValue::plain(Value::Real(Box::new(value))))
    }
    fn rational_literal(&self, raw: &str, span: Span) -> Result<TypedValue, ExecutionError> {
        let value = crate::rational::Rational::parse(raw)
            .map_err(|message| self.error(span, "ArithmeticException", message))?;
        Ok(TypedValue::plain(Value::Rational(Box::new(value))))
    }
    fn datetime_literal(&self, text: &str, span: Span) -> Result<TypedValue, ExecutionError> {
        crate::datetime::DateTimeValue::parse(text, true)
            .map(|v| TypedValue::plain(Value::DateTime(Box::new(v))))
            .map_err(|error| self.error(span, error.kind, error.message))
    }
    // Closure construction does not need storage in every expression frame.
    #[inline(never)]
    fn lambda_expression(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        let ExprKind::Lambda {
            syntax,
            result,
            parameters,
            keywords,
            guard,
            is_default,
            body,
        } = &e.kind
        else {
            unreachable!()
        };
        self.make_function(
            *syntax,
            result.clone(),
            None,
            parameters.clone(),
            keywords.clone(),
            guard.clone(),
            *is_default,
            FunctionBody::Block(body.clone()),
            e.span,
        )
        .map(TypedValue::plain)
    }
    fn unary_expr(
        &mut self,
        op: &str,
        operand: &Expr,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let operand = self.expr(operand)?;
        self.unary_value(op, operand, span)
    }
    fn unary_value(
        &self,
        op: &str,
        operand: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(op, "+" | "*") {
            return self.relation_closure(&operand, op == "*", span);
        }
        if matches!(operand.ty.unlabel(), Type::Value) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The declared value type does not support negation.",
            ));
        }
        match (op, operand.value) {
            ("-", Value::Rational(value)) => Ok(TypedValue {
                value: Value::Rational(Box::new(value.negate())),
                ty: operand.ty,
            }),
            ("-", Value::Real(value)) => Ok(TypedValue {
                value: Value::Real(Box::new(value.negate())),
                ty: operand.ty,
            }),
            ("-", Value::Integer(value)) => Ok(TypedValue {
                value: Value::Integer(-&value),
                ty: operand.ty.unlabel().clone(),
            }),
            _ => Err(self.error(span, "UnexpectedType", "Negation requires a number.")),
        }
    }
    fn binary_expr(
        &mut self,
        op: &str,
        left: &Expr,
        right: &Expr,
    ) -> Result<TypedValue, ExecutionError> {
        let left = self.expr(left)?;
        let value = self.expr(right)?;
        self.binary_typed(op, left, value, right.span)
    }
    /// The value of `value[keys]`. `first` is the span of the first key.
    fn subscript(
        &self,
        value: &TypedValue,
        keys: &[Option<TypedValue>],
        first: Span,
    ) -> Result<TypedValue, ExecutionError> {
        // Preserve the established single-index error ranges.
        let span = if keys.len() == 1 {
            first
        } else {
            self.current_span
        };
        let selected: Vec<_> = keys.iter().map(Option::as_ref).collect();
        if let Some(result) = self.relation_select(value, &selected, span) {
            return result;
        }
        let key = self.single_subscript(keys, span)?;
        let span = if matches!(value.ty.unlabel(), Type::Node) {
            self.current_span
        } else {
            span
        };
        self.index_typed(value, key, span)
    }
    fn call_expr(
        &mut self,
        callee: &Expr,
        arguments: &[CallArgument],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let value = self.expr(callee)?;
        self.check_callee(&value, callee.span)?;
        let (args, keywords) = self.evaluate_call_arguments(arguments)?;
        let qualified = match &callee.kind {
            ExprKind::Name(name) if crate::scopes::split_qualified(name).is_some() => {
                Some(name.as_str())
            }
            _ => None,
        };
        self.finish_call(value, args, keywords, qualified, span)
    }
    fn check_callee(&self, value: &TypedValue, span: Span) -> Result<(), ExecutionError> {
        if !matches!(
            value.value,
            Value::Function(_)
                | Value::Composed(_)
                | Value::Builtin(_)
                | Value::Parser(_)
                | Value::Constructor(_)
                | Value::String(_)
                | Value::Location(_)
        ) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The selected value is not a function.",
            ));
        }
        Ok(())
    }
    fn finish_call(
        &mut self,
        callee: TypedValue,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        qualified: Option<&str>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.current_span = self.trim_span(span);
        let mut result = self.call_with_keywords(callee, args, keywords, qualified, span);
        if let Err(ExecutionError::Thrown(error)) = &mut result {
            error.dispatch_mismatch = false;
        }
        self.current_span = self.trim_span(span);
        result
    }
    // Argument temporaries do not remain on the stack during the invoked body.
    #[inline(never)]
    fn evaluate_call_arguments(
        &mut self,
        arguments: &[CallArgument],
    ) -> Result<(Vec<TypedValue>, crate::VecMap<TypedValue>), ExecutionError> {
        let mut args = Vec::new();
        let mut keywords = crate::VecMap::new();
        for argument in arguments {
            match argument {
                CallArgument::Positional(e) => {
                    let value = self.expr(e)?;
                    if matches!(value.ty.unlabel(), Type::Void) {
                        return Err(self.error(
                            e.span,
                            "UninitializedPatternMatch",
                            "A positional argument has type void.",
                        ));
                    }
                    args.push(value);
                }
                CallArgument::Keyword(n, e) => {
                    let v = self.expr(e)?;
                    keywords.insert(n.clone(), v);
                }
            }
        }
        Ok((args, keywords))
    }
    fn field_expr(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        let value = match &e.kind {
            ExprKind::Field(receiver, name) => {
                let value = self.expr(receiver)?;
                return self.field_result(&value, name, receiver.span);
            }
            ExprKind::Has(receiver, name) => {
                let value = self.expr(receiver)?;
                Value::Boolean(
                    crate::fields::has(&value.value, &value.ty, name, &self.session.datatypes)
                        .map_err(|error| {
                            self.error(self.trim_span(receiver.span), error.kind, error.message)
                        })?,
                )
            }
            ExprKind::Is(receiver, name) => {
                let known = match &receiver.kind {
                    ExprKind::Name(variable) => self
                        .variable(*variable)
                        .filter(|binding| !matches!(binding.value, Value::Uninitialized)),
                    _ => None,
                };
                let result = if let Some(binding) = known {
                    has_constructor(&binding.value, &binding.ty, name)
                } else {
                    let value = self.expr(receiver)?;
                    has_constructor(&value.value, &value.ty, name)
                };
                Value::Boolean(result.ok_or_else(|| {
                    self.error(
                        self.trim_span(receiver.span),
                        "UnsupportedOperation",
                        "The is operator requires a node or constructor value.",
                    )
                })?)
            }
            ExprKind::FieldUpdate(receiver, name, replacement) => {
                let receiver = self.expr(receiver)?;
                let value = self.expr(replacement)?;
                return self.field_update(receiver, name, value, replacement.span);
            }
            ExprKind::Project(receiver, selectors) => {
                let value = self.expr(receiver)?;
                return self.project_fields(&value, receiver.span, selectors, e.span);
            }
            _ => unreachable!("The dispatcher selects the expression group."),
        };
        Ok(TypedValue::plain(value))
    }
    fn collection_expr(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        match &e.kind {
            ExprKind::List(elements) => {
                let mut ty = Type::Void;
                let values = self.elements(elements, &mut ty)?;
                Ok(TypedValue {
                    value: Value::List(values.into_iter().map(|v| v.value).collect()),
                    ty: Type::List(Shared::from(ty)),
                })
            }
            ExprKind::Tuple(elements) => {
                let values = self.values(elements)?;
                Ok(TypedValue::tuple(values))
            }
            ExprKind::Set(elements) => {
                let mut values = crate::entries::Elements::default();
                let mut ty = Type::Void;
                for value in self.elements(elements, &mut ty)? {
                    self.check(e.span)?;
                    if !values
                        .holds(&value.value)
                        .map_err(|m| self.semantic(m, e.span))?
                    {
                        values.push_new(value.value);
                    }
                }
                Ok(TypedValue {
                    value: Value::Set(values.into()),
                    ty: Type::Set(Shared::from(ty)),
                })
            }
            ExprKind::Map(elements) => {
                let mut values = crate::entries::Entries::default();
                let mut key_type = Type::Void;
                let mut value_type = Type::Void;
                for (key, value) in elements {
                    let key_value = self.collection_value(key)?;
                    let value = self.collection_value(value)?;
                    key_type = key_type.lub(&key_value.ty);
                    value_type = value_type.lub(&value.ty);
                    if values
                        .find(&key_value.value)
                        .map_err(|m| self.semantic(m, e.span))?
                        .is_some()
                    {
                        return Err(self.error(
                            key.span,
                            "MultipleKey",
                            "A map literal contains the same key more than once.",
                        ));
                    }
                    values.push_new((key_value.value, value.value));
                }
                Ok(TypedValue {
                    value: Value::Map(values.into()),
                    ty: Type::Map(Shared::from(key_type), Shared::from(value_type)),
                })
            }
            _ => unreachable!("The dispatcher selects the expression group."),
        }
    }
    fn range_expr(&mut self, e: &Expr) -> Result<TypedValue, ExecutionError> {
        match &e.kind {
            ExprKind::Range(first, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                self.numeric_range(first, None, last, e.span)
            }
            ExprKind::RangeStep(first, second, last) => {
                let first = self.expr(first)?;
                let last = self.expr(last)?;
                let second = self.expr(second)?;
                self.numeric_range(first, Some(second), last, e.span)
            }
            ExprKind::Slice {
                value,
                start,
                second,
                end,
            } => {
                let receiver = self.expr(value)?;
                let first = start.as_ref().map(|v| self.expr(v)).transpose()?;
                let step = second.as_ref().map(|v| self.expr(v)).transpose()?;
                let last = end.as_ref().map(|v| self.expr(v)).transpose()?;
                let span = end
                    .as_ref()
                    .or(second.as_ref())
                    .or(start.as_ref())
                    .map_or(e.span, |v| v.span);
                self.slice_value(receiver, [first, step, last], span, e.span)
            }
            _ => unreachable!("The dispatcher selects the expression group."),
        }
    }
    /// `span` is the range for an error in a bound.
    fn slice_value(
        &self,
        receiver: TypedValue,
        bounds: [Option<TypedValue>; 3],
        span: Span,
        whole: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(receiver.ty.unlabel(), Type::Value) {
            return Err(self.error(
                whole,
                "UnsupportedOperation",
                "The declared value type does not support slicing.",
            ));
        }
        // Most slices select a part of a list from the left to the right.
        if let (Value::List(items), Some((first, last))) =
            (&receiver.value, plain_bounds(&receiver.value, &bounds))
        {
            crate::collections::poll(self.interrupt)
                .map_err(|error| self.error(whole, error.kind, error.message))?;
            return Ok(TypedValue {
                value: Value::List(items[first..last].to_vec().into()),
                ty: receiver.ty,
            });
        }
        let bound = |value: Option<TypedValue>| {
            let value = value.map(|v| self.integer_value(v, span)).transpose()?;
            Ok::<_, ExecutionError>(value.map(BigInt::from))
        };
        let [first, step, last] = bounds;
        let (first, step, last) = (bound(first)?, bound(step)?, bound(last)?);
        let value = crate::collections::slice(
            &receiver.value,
            first.as_ref(),
            step.as_ref(),
            last.as_ref(),
            self.interrupt,
        )
        .map_err(|error| self.error(whole, error.kind, error.message))?;
        let ty = if matches!(receiver.value, Value::Node { .. } | Value::Data { .. }) {
            Type::List(Shared::from(Type::Value))
        } else {
            receiver.ty
        };
        Ok(TypedValue { value, ty })
    }
    fn interpolated_expr(&mut self, parts: &[StringPart]) -> Result<TypedValue, ExecutionError> {
        let frame = self.begin_accumulation(None);
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let mut rendered = RenderedString::default();
        let result = self.render_parts(parts, &mut rendered);
        self.scope = parent;
        self.finish_string_accumulation(frame);
        result?;
        Ok(TypedValue::plain(Value::String(rendered.text)))
    }
    /// A number with a type parameter as its static type operates as the instantiated
    /// type, or else as the bound. Reference: `ResultFactory.visitParameter` chooses the
    /// result class with the static type bindings of the current environment.
    fn number_operand(&self, mut operand: TypedValue) -> TypedValue {
        if !matches!(
            operand.value,
            Value::Integer(_) | Value::Rational(_) | Value::Real(_)
        ) {
            return operand;
        }
        while let Type::Parameter(name, bound) = operand.ty.unlabel() {
            operand.ty = match self.type_bindings.get(name) {
                Some(bound_type) if bound_type != operand.ty.unlabel() => bound_type.clone(),
                _ => (**bound).clone(),
            };
        }
        operand
    }
    fn binary_typed(
        &self,
        op: &str,
        left: TypedValue,
        right: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        // A comparison of bytes needs no function call.
        let symbol = op.as_bytes();
        // Most operations have two small integers. Other results use the general path.
        if let (Type::Int, Type::Int, Value::Integer(a), Value::Integer(b)) =
            (&left.ty, &right.ty, &left.value, &right.value)
        {
            if let Some(value) = small_integer_operation(op, a, b) {
                return Ok(TypedValue::plain(value));
            }
        }
        let (left, right) = (self.number_operand(left), self.number_operand(right));
        if matches!(symbol, b"o") {
            if Self::function_operand(&left) && Self::function_operand(&right) {
                return Ok(Self::function_composition(left, right));
            }
            return self.collection_composition(&left, &right, span);
        }
        if matches!(symbol, b"join") {
            return self.collection_join(&left, &right, self.current_span);
        }
        if matches!(symbol, b"==" | b"!=")
            && matches!(left.ty.unlabel(), Type::Syntax(_))
            && matches!(right.ty.unlabel(), Type::Syntax(_))
        {
            let equal = self.concrete_equal(&left.value, &right.value, span)?;
            return Ok(TypedValue::plain(Value::Boolean(
                if matches!(symbol, b"==") {
                    equal
                } else {
                    !equal
                },
            )));
        }
        if matches!(symbol, b"+") {
            if (matches!(left.value, Value::Composed(_))
                || matches!(right.value, Value::Composed(_)))
                && Self::function_operand(&left)
                && Self::function_operand(&right)
            {
                return Ok(Self::function_choice(left, right));
            }
            if let (Value::Function(left_functions), Value::Function(right_functions)) =
                (&left.value, &right.value)
            {
                if matches!(left.ty.unlabel(), Type::Function(..) | Type::Overloaded(_))
                    && matches!(right.ty.unlabel(), Type::Function(..) | Type::Overloaded(_))
                {
                    let mut alternatives = right_functions.clone();
                    for function in left_functions {
                        self.check(span)?;
                        if !alternatives.iter().any(|existing| {
                            existing.is_default == function.is_default
                                && crate::value::callable_equal(existing, function)
                        }) {
                            alternatives.push(function.clone());
                        }
                    }
                    if alternatives.len() < 2 {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "Function addition requires more than one distinct alternative.",
                        ));
                    }
                    return Ok(TypedValue::plain(Value::Function(alternatives)));
                }
            }
            match (
                left.ty.unlabel(),
                right.ty.unlabel(),
                &left.value,
                &right.value,
            ) {
                (Type::Set(_), rhs, Value::Set(_), element)
                    if !matches!(
                        rhs,
                        Type::Set(_) | Type::Void | Type::Function(..) | Type::Overloaded(_)
                    ) && !matches!(element, Value::Void | Value::Uninitialized) =>
                {
                    return self.insert_set_element(left, right, span);
                }
                (lhs, Type::Set(_), element, Value::Set(_))
                    if !matches!(
                        lhs,
                        Type::List(_)
                            | Type::Set(_)
                            | Type::Void
                            | Type::Function(..)
                            | Type::Overloaded(_)
                    ) && !matches!(element, Value::Void | Value::Uninitialized) =>
                {
                    return self.insert_set_element(right, left, span);
                }
                (Type::Tuple(a), Type::Tuple(b), Value::Tuple(xs), Value::Tuple(ys)) => {
                    let mut labels = BTreeSet::new();
                    // TupleResult keeps labels only when both sides have distinct field names.
                    let keep_labels = !a.is_empty()
                        && !b.is_empty()
                        && a.iter().chain(b).all(
                            |field| matches!(field, Type::Label(_, label) if labels.insert(label)),
                        );
                    let fields = a
                        .iter()
                        .chain(b)
                        .map(|field| {
                            if keep_labels {
                                field.clone()
                            } else {
                                field.unlabel().clone()
                            }
                        })
                        .collect();
                    let mut values = Vec::with_capacity(xs.len() + ys.len());
                    for value in xs.iter().chain(ys.iter()) {
                        self.check(span)?;
                        values.push(value.clone());
                    }
                    return Ok(TypedValue {
                        value: Value::Tuple(values.into()),
                        ty: Type::Tuple(fields),
                    });
                }
                _ => (),
            }
            let left_list = matches!(left.ty.unlabel(), Type::List(_));
            let right_list = matches!(right.ty.unlabel(), Type::List(_));
            if left_list != right_list {
                let element = if left_list { &right } else { &left };
                let callable = matches!(
                    element.value,
                    Value::Function(_)
                        | Value::Composed(_)
                        | Value::Constructor(_)
                        | Value::Builtin(_)
                );
                if !callable || matches!(element.ty.unlabel(), Type::Value) {
                    if matches!(element.value, Value::Void | Value::Uninitialized) {
                        return Err(self.error(
                            span,
                            "NonVoidTypeRequired",
                            "A list element must have a value.",
                        ));
                    }
                    self.check(span)?;
                    let (list, element) = if left_list {
                        (left, right)
                    } else {
                        (right, left)
                    };
                    let (Value::List(values), Type::List(ty)) = (list.value, list.ty.unlabel())
                    else {
                        unreachable!()
                    };
                    let mut result = crate::entries::Elements::with_room(values, 1);
                    if left_list {
                        result.push_new(element.value);
                    } else {
                        result.insert(0, element.value);
                    }
                    return Ok(TypedValue {
                        value: Value::List(result.into()),
                        ty: Type::List(Shared::from(ty.lub(&element.ty))),
                    });
                }
            }
        }
        if matches!(symbol, b"==" | b"!=") {
            let left_value = matches!(left.ty.unlabel(), Type::Value);
            let right_value = matches!(right.ty.unlabel(), Type::Value);
            let left_callable = matches!(
                left.value,
                Value::Function(_) | Value::Composed(_) | Value::Constructor(_)
            );
            let right_callable = matches!(
                right.value,
                Value::Function(_) | Value::Composed(_) | Value::Constructor(_)
            );
            // Result.nonEquals returns true for function and constructor results.
            // A declared value uses ValueResult dispatch instead.
            if matches!(symbol, b"!=") && left_callable && !left_value {
                return Ok(TypedValue::plain(Value::Boolean(true)));
            }
            if matches!(symbol, b"!=")
                && right_callable
                && !left_callable
                && !left_value
                && !right_value
            {
                return Err(self.error(
                    self.current_span,
                    "UnsupportedOperation",
                    "This inequality with a callable right operand is not supported.",
                ));
            }
            if (left_callable || right_callable) && left_value != right_value {
                return Ok(TypedValue::plain(Value::Boolean(matches!(symbol, b"!="))));
            }
        }
        if matches!(symbol, b"in" | b"notin")
            && matches!(left.ty.unlabel(), Type::Function(..) | Type::Overloaded(_))
            && matches!(right.ty.unlabel(), Type::List(_) | Type::Set(_))
        {
            return Err(self.error(
                self.current_span,
                "UnsupportedOperation",
                "Use a declared value for callable membership checks.",
            ));
        }
        // ListResult.removeElement deletes one occurrence and keeps the list type.
        if let (b"-", Type::List(element), Value::List(_)) =
            (symbol, left.ty.unlabel(), &left.value)
        {
            let same_shape = match (element.unlabel(), right.ty.unlabel()) {
                (Type::Tuple(fields), Type::Tuple(removed)) => fields.len() == removed.len(),
                (Type::Tuple(_), _) => false,
                _ => true,
            };
            if same_shape
                && !matches!(
                    right.ty.unlabel(),
                    Type::List(_) | Type::Function(..) | Type::Overloaded(_) | Type::Void
                )
                && !matches!(right.value, Value::Void | Value::Uninitialized)
            {
                let singleton = Value::List(vec![right.value].into());
                let value = crate::collections::binary("-", left.value, &singleton, self.interrupt)
                    .map_err(|error| self.error(span, error.kind, error.message))?;
                return Ok(TypedValue { value, ty: left.ty });
            }
        }
        // SetOrRelationResult.removeElement keeps the set's declared type.
        if let (b"-", Type::Set(_), Value::Set(values)) = (symbol, left.ty.unlabel(), &left.value) {
            if !matches!(
                right.ty.unlabel(),
                Type::Set(_) | Type::Function(..) | Type::Overloaded(_) | Type::Void
            ) {
                let mut found = None;
                for (index, value) in values.iter().enumerate() {
                    self.check(span)?;
                    if value
                        .equal(&right.value)
                        .map_err(|m| self.semantic(m, span))?
                    {
                        found = Some(index);
                        break;
                    }
                }
                let mut remaining = left.value;
                if let (Some(index), Value::Set(values)) = (found, &mut remaining) {
                    values.remove(index);
                }
                return Ok(TypedValue {
                    value: remaining,
                    ty: left.ty,
                });
            }
        }
        if (matches!(left.ty.unlabel(), Type::Value) || matches!(right.ty.unlabel(), Type::Value))
            && matches!(symbol, b"+" | b"-" | b"*" | b"/" | b"%" | b"mod" | b"&")
        {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "This operation is not available on the declared value type.",
            ));
        }
        if matches!(symbol, b"in" | b"notin") && matches!(right.ty.unlabel(), Type::Value) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The declared value type does not support membership checks.",
            ));
        }
        // ValueResult.lessThanOrEqual compares runtime types that are comparable. Other pairs
        // give false. A number lub compares as numbers.
        if matches!(symbol, b"<" | b"<=" | b">" | b">=")
            && (matches!(left.ty.unlabel(), Type::Value)
                || matches!(right.ty.unlabel(), Type::Value))
            && !crate::ordering::comparable(&left.value, &right.value)
        {
            return Ok(TypedValue::plain(Value::Boolean(false)));
        }
        if let Some(result) = self.location_binary(op, &left, &right, span) {
            return result;
        }
        if let Some(result) = self.numeric_binary(op, &left, &right, span) {
            return result;
        }
        if matches!(symbol, b"*") {
            if let Some(result) = self.collection_product(&left, &right, span) {
                return result;
            }
        }
        if (matches!(left.ty.unlabel(), Type::Num) || matches!(right.ty.unlabel(), Type::Num))
            && matches!(symbol, b"/" | b"%" | b"mod")
        {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "This operation on declared num values is not supported yet.",
            ));
        }
        let ty = match (left.ty.unlabel(), right.ty.unlabel(), op) {
            (Type::Num, Type::Num | Type::Int, "+" | "-" | "*")
            | (Type::Int, Type::Num, "+" | "-" | "*") => Some(Type::Num),
            (Type::List(_), Type::List(_), "-")
            | (Type::Set(_), Type::Set(_), "-")
            | (Type::Map(_, _), Type::Map(_, _), "-" | "&") => Some(left.ty.clone()),
            (Type::List(_), Type::List(_), "+" | "&")
            | (Type::Set(_), Type::Set(_), "+" | "&")
            | (Type::Map(_, _), Type::Map(_, _), "+") => Some(right.ty.lub(&left.ty)),
            _ => None,
        };
        let value = self.binary(op, left.value, right.value, span)?;
        Ok(TypedValue {
            ty: ty.unwrap_or_else(|| value.ty()),
            value,
        })
    }
    fn insert_set_element(
        &self,
        set: TypedValue,
        element: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let (Value::Set(values), Type::Set(element_type)) = (set.value, set.ty.unlabel()) else {
            unreachable!("The caller selects sets.")
        };
        let value = crate::collections::set_insert(values, element.value, self.interrupt)
            .map_err(|error| self.error(span, error.kind, error.message))?;
        Ok(TypedValue {
            value,
            ty: Type::Set(Shared::from(element.ty.lub(element_type))),
        })
    }
    fn integer_value(&self, value: TypedValue, span: Span) -> Result<Integer, ExecutionError> {
        if !matches!(value.ty.unlabel(), Type::Int) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "This expression requires an integer.",
            ));
        }
        match value.value {
            Value::Integer(value) => Ok(value),
            _ => Err(self.error(
                span,
                "UnexpectedType",
                "This expression requires an integer.",
            )),
        }
    }
    fn integer_range(
        &self,
        mut start: Integer,
        second: Integer,
        end: Integer,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let step = &second - &start;
        let mut result = Vec::new();
        if step.is_zero() {
            return Ok(Value::List(result.into()));
        }
        while (!step.is_negative() && start < end) || (step.is_negative() && start > end) {
            self.check(span)?;
            let next = &start + &step;
            result.push(Value::Integer(std::mem::replace(&mut start, next)));
        }
        Ok(Value::List(result.into()))
    }
    fn elements(
        &mut self,
        expressions: &[Expr],
        element_type: &mut Type,
    ) -> Result<Vec<TypedValue>, ExecutionError> {
        let mut values = Vec::new();
        for expression in expressions {
            self.check(expression.span)?;
            if let ExprKind::Splice(inner) = &expression.kind {
                let value = self.expr(inner)?;
                let element = match value.ty.unlabel() {
                    Type::List(ty) | Type::Set(ty) => Some((**ty).clone()),
                    _ => None,
                };
                if let Some(element) = element {
                    *element_type = element_type.lub(&element);
                    match value.value {
                        Value::List(items) | Value::Set(items) => {
                            for value in items {
                                values.push(TypedValue {
                                    value,
                                    ty: element.clone(),
                                });
                            }
                        }
                        _ => {
                            return Err(self.error(
                                expression.span,
                                "UnexpectedType",
                                "The splice value does not match its declared collection type.",
                            ));
                        }
                    }
                } else {
                    if matches!(value.value, Value::Void | Value::Uninitialized) {
                        return Err(self.error(
                            expression.span,
                            "NonVoidTypeRequired",
                            "A splice must produce a value.",
                        ));
                    }
                    *element_type = element_type.lub(&value.ty);
                    values.push(value);
                }
            } else {
                let value = self.collection_value(expression)?;
                *element_type = element_type.lub(&value.ty);
                values.push(value);
            }
        }
        Ok(values)
    }
    fn values(&mut self, expressions: &[Expr]) -> Result<Vec<TypedValue>, ExecutionError> {
        expressions
            .iter()
            .map(|e| self.collection_value(e))
            .collect()
    }
    fn collection_value(&mut self, expression: &Expr) -> Result<TypedValue, ExecutionError> {
        let value = self.expr(expression)?;
        self.required_value(value, expression.span)
    }
    fn required_value(&self, value: TypedValue, span: Span) -> Result<TypedValue, ExecutionError> {
        if matches!(value.value, Value::Void | Value::Uninitialized) {
            Err(self.error(
                span,
                "NonVoidTypeRequired",
                "This expression must produce a value.",
            ))
        } else {
            Ok(value)
        }
    }
    fn boolean(&mut self, expression: &Expr) -> Result<bool, ExecutionError> {
        self.boolean_value(expression)
    }
    /// `<`, `<=`, `>`, and `>=` from LessThanOrEqualResult. Result.lessThan uses `isLess`.
    /// ElementResult.greaterThan and greaterThanOrEqual swap the operands.
    pub(super) fn ordered_comparison(
        &self,
        op: &str,
        a: &Value,
        b: &Value,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        let order = |x: &Value, y: &Value| {
            crate::ordering::less_equal(x, y, self.interrupt).map_err(|error| match error {
                crate::ordering::OrderError::Unsupported => self.error(
                    span,
                    "UnsupportedOperation",
                    format!("Operator {op} is not supported for these values."),
                ),
                crate::ordering::OrderError::Interrupted => {
                    self.error(span, "Interrupted", "Execution was interrupted.")
                }
                crate::ordering::OrderError::Message(message) => self.semantic(message, span),
            })
        };
        Ok(match op {
            "<" => order(a, b)?.0,
            "<=" => {
                let (less, equal) = order(a, b)?;
                less || equal
            }
            ">" => order(b, a)?.0,
            _ => {
                let (less, equal) = order(b, a)?;
                less || equal
            }
        })
    }
    fn binary(&self, op: &str, a: Value, b: Value, span: Span) -> Result<Value, ExecutionError> {
        // A comparison of bytes needs no function call.
        let symbol = op.as_bytes();
        if let (Value::DateTime(left), Value::DateTime(right)) = (&a, &b) {
            if matches!(symbol, b"==" | b"!=" | b"<" | b"<=" | b">" | b">=") {
                let order = left
                    .compare(right)
                    .map_err(|e| self.error(span, e.kind, e.message))?;
                return Ok(Value::Boolean(match op {
                    "==" => order.is_eq(),
                    "!=" => !order.is_eq(),
                    "<" => order.is_lt(),
                    "<=" => !order.is_gt(),
                    ">" => order.is_gt(),
                    _ => !order.is_lt(),
                }));
            }
        }
        if matches!(symbol, b"==" | b"!=") {
            let same = a.language_equal(&b).map_err(|m| self.semantic(m, span))?;
            return Ok(Value::Boolean(if matches!(symbol, b"==") {
                same
            } else {
                !same
            }));
        }
        if matches!(symbol, b"in" | b"notin") {
            let found = match &b {
                Value::List(xs) | Value::Set(xs) => {
                    xs.holds(&a).map_err(|m| self.semantic(m, span))?
                }
                Value::Map(xs) => xs.find(&a).map_err(|m| self.semantic(m, span))?.is_some(),
                _ => {
                    return Err(self.error(
                        span,
                        "UnexpectedType",
                        "Membership requires a list, set, or map.",
                    ));
                }
            };
            return Ok(Value::Boolean(if matches!(symbol, b"in") {
                found
            } else {
                !found
            }));
        }
        // ListResult.lessThanOrEqualList: an ordered sublist test with element equality.
        if matches!(symbol, b"<" | b"<=" | b">" | b">=")
            && matches!((&a, &b), (Value::List(_), Value::List(_)))
        {
            return self
                .ordered_comparison(op, &a, &b, span)
                .map(Value::Boolean);
        }
        if matches!(
            (&a, &b),
            (Value::List(_), Value::List(_))
                | (Value::Set(_), Value::Set(_))
                | (Value::Map(_), Value::Map(_))
        ) {
            return crate::collections::binary(op, a, &b, self.interrupt)
                .map_err(|e| self.error(span, e.kind, e.message));
        }
        {
            use crate::ordering::{kind, Kind};
            if matches!(symbol, b"<" | b"<=" | b">" | b">=")
                && matches!(
                    (kind(&a), kind(&b)),
                    (Kind::Node, Kind::Node)
                        | (Kind::Boolean, Kind::Boolean)
                        | (Kind::Tuple, Kind::Tuple)
                )
            {
                return self
                    .ordered_comparison(op, &a, &b, span)
                    .map(Value::Boolean);
            }
        }
        match (a, b) {
            (Value::Integer(a), Value::Integer(b)) => Ok(match op {
                "+" => Value::Integer(&a + &b),
                "-" => Value::Integer(&a - &b),
                "*" => Value::Integer(&a * &b),
                "mod" => {
                    if b.is_zero() {
                        return Err(self.runtime_error(
                            span,
                            "ArithmeticException",
                            "Division or remainder by zero.",
                            vec![Value::String("/ by zero".into())],
                        ));
                    }
                    if b.is_negative() {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "mod currently requires a positive divisor.",
                        ));
                    }
                    let remainder = &a % &b;
                    Value::Integer(if remainder.is_negative() {
                        &remainder + &b
                    } else {
                        remainder
                    })
                }
                "/" | "%" => {
                    if b.is_zero() {
                        return Err(self.runtime_error(
                            span,
                            "ArithmeticException",
                            "Division or remainder by zero.",
                            vec![Value::String("/ by zero".into())],
                        ));
                    }
                    Value::Integer(if matches!(symbol, b"/") {
                        &a / &b
                    } else {
                        &a % &b
                    })
                }
                "<" => Value::Boolean(a < b),
                "<=" => Value::Boolean(a <= b),
                ">" => Value::Boolean(a > b),
                ">=" => Value::Boolean(a >= b),
                _ => {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "This integer operation is not supported.",
                    ));
                }
            }),
            (Value::Boolean(a), Value::Boolean(b)) if matches!(symbol, b"<==>") => {
                Ok(Value::Boolean(a == b))
            }
            (Value::String(a), Value::String(b)) => match op {
                "+" => Ok(Value::String(a + &b)),
                "<" => Ok(Value::Boolean(a < b)),
                "<=" => Ok(Value::Boolean(a <= b)),
                ">" => Ok(Value::Boolean(a > b)),
                ">=" => Ok(Value::Boolean(a >= b)),
                _ => Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This string operation is not supported.",
                )),
            },
            _ => Err(self.error(
                span,
                "UnsupportedOperation",
                "This operand combination is not supported.",
            )),
        }
    }
    fn integer_index(&self, key: &Value, len: usize, span: Span) -> Result<usize, ExecutionError> {
        let Value::Integer(n) = key else {
            return Err(self.error(span, "UnexpectedType", "The index must have type int."));
        };
        let n = if n.is_negative() {
            n + &len.into()
        } else {
            n.clone()
        };
        n.to_usize().filter(|i| *i < len).ok_or_else(|| {
            self.runtime_error(
                span,
                "IndexOutOfBounds",
                "The index is outside the collection.",
                vec![key.clone()],
            )
        })
    }
    fn index(&self, value: &Value, key: &Value, span: Span) -> Result<Value, ExecutionError> {
        match value {
            Value::List(xs) | Value::Tuple(xs) => {
                Ok(xs[self.integer_index(key, xs.len(), span)?].clone())
            }
            Value::String(s) => {
                let chars: Vec<_> = s.chars().collect();
                Ok(Value::String(
                    chars[self.integer_index(key, chars.len(), span)?].to_string(),
                ))
            }
            Value::Map(xs) => xs
                .find(key)
                .map_err(|m| self.semantic(m, span))?
                .map(|i| xs[i].1.clone())
                .ok_or_else(|| {
                    self.runtime_error(
                        span,
                        "NoSuchKey",
                        "The map does not contain this key.",
                        vec![key.clone()],
                    )
                }),
            _ => Err(self.error(
                span,
                "UnexpectedType",
                "This value does not support indexing.",
            )),
        }
    }
    fn field_update(
        &mut self,
        receiver: TypedValue,
        name: &str,
        replacement_value: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(receiver.ty.unlabel(), Type::Loc) {
            return self.location_update(&receiver, name, replacement_value, span);
        }
        if matches!(receiver.ty.unlabel(), Type::Node) {
            if matches!(replacement_value.value, Value::Void | Value::Uninitialized) {
                return Err(self.error(
                    span,
                    "NonVoidTypeRequired",
                    "The replacement must have a value.",
                ));
            }
            let value = crate::fields::replace(
                &receiver.value,
                &receiver.ty,
                name,
                replacement_value.value,
                &self.session.datatypes,
            )
            .map_err(|error| self.error(span, error.kind, error.message))?;
            return Ok(TypedValue {
                value,
                ty: receiver.ty,
            });
        }
        let field_type = if let Some(ty) =
            crate::fields::keyword_update_type(&receiver.value, name, &self.session.datatypes)
        {
            ty
        } else {
            self.field_result(&receiver, name, span)
                .map_err(|error| {
                    if matches!(receiver.value, Value::Data { .. })
                        && matches!(error.kind(), Some("UndeclaredField" | "NoSuchField"))
                    {
                        self.runtime_error(
                            span,
                            "NoSuchField",
                            format!("Field {name:?} is not present."),
                            vec![Value::String(name.into())],
                        )
                    } else {
                        error
                    }
                })?
                .ty
        };
        // TupleResult.fieldUpdate uses the reverse subtype test in the pinned interpreter.
        let accepted = if matches!(receiver.value, Value::Tuple(_)) {
            field_type.is_subtype_of(&replacement_value.ty)
        } else {
            replacement_value.ty.is_subtype_of(&field_type)
        };
        if !accepted {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The replacement type does not match the field type.",
            ));
        }
        let value = crate::fields::replace(
            &receiver.value,
            &receiver.ty,
            name,
            replacement_value.value,
            &self.session.datatypes,
        )
        .map_err(|error| self.error(span, error.kind, error.message))?;
        Ok(TypedValue {
            value,
            ty: receiver.ty,
        })
    }
    fn project_fields(
        &self,
        receiver_value: &TypedValue,
        receiver_span: Span,
        selectors: &[crate::command::FieldSelector],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let map_fields = if let Type::Map(key, value) = receiver_value.ty.unlabel() {
            Some(Type::Tuple(vec![(**key).clone(), (**value).clone()].into()))
        } else {
            None
        };
        let projection_type = match receiver_value.ty.unlabel() {
            Type::List(element) | Type::Set(element) => element.unlabel(),
            Type::Map(..) => map_fields.as_ref().unwrap(),
            ty => ty,
        };
        let mut indices = Vec::new();
        for selector in selectors {
            self.check(span)?;
            let index = match selector {
                crate::command::FieldSelector::Name(name) => {
                    if matches!(projection_type, Type::Void)
                        && matches!(receiver_value.ty.unlabel(), Type::List(_) | Type::Set(_))
                    {
                        return Err(self.error(
                            self.trim_span(receiver_span),
                            "UndeclaredField",
                            format!("Field {name:?} is not available on this value."),
                        ));
                    }
                    crate::fields::tuple_index(projection_type, name).map_err(|error| {
                        self.error(self.trim_span(receiver_span), error.kind, error.message)
                    })?
                }
                crate::command::FieldSelector::Index(raw) => {
                    parse_integer(raw).to_usize().ok_or_else(|| {
                        self.error(
                            span,
                            "IndexOutOfBounds",
                            "The projection index is outside the tuple.",
                        )
                    })?
                }
            };
            indices.push(index);
        }
        self.project_value(receiver_value, &indices, span)
    }
    fn index_typed(
        &self,
        value: &TypedValue,
        key: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if crate::fields::is_concrete_tree(&value.value, &value.ty) {
            let elements = concrete::subscript_elements(&value.value).ok_or_else(|| {
                self.error(
                    span,
                    "UnsupportedOperation",
                    "Indexing requires a context-free application or a concrete list.",
                )
            })?;
            if !matches!(key.ty.unlabel(), Type::Int) {
                return Err(self.error(span, "UnexpectedType", "The index must have type int."));
            }
            let index = if elements.is_empty() {
                Err(self.error(span, "EmptyList", "The list is empty."))
            } else {
                self.integer_index(&key.value, elements.len(), span)
            };
            let index = index.map_err(|error| {
                let Some((symbols, _)) = concrete::tree_application(&value.value)
                    .and_then(|(production, _)| crate::fields::error_production(production))
                else {
                    return error;
                };
                let arity = symbols
                    .iter()
                    .step_by(2)
                    .filter(|symbol| {
                        let symbol = concrete::parts(symbol, "Symbol", "label")
                            .map_or(*symbol, |fields| &fields[1]);
                        concrete::parts(symbol, "Symbol", "lit").is_none()
                            && concrete::parts(symbol, "Symbol", "cilit").is_none()
                    })
                    .count();
                if matches!(&key.value, Value::Integer(index) if index < &arity.into()) {
                    self.tree_recovery_error(&value.value, error, span)
                } else {
                    error
                }
            })?;
            return Ok(TypedValue {
                value: elements[index].clone(),
                ty: Type::Named("Tree".into()),
            });
        }
        if let Some(result) = self.relation_select(value, &[Some(key)], span) {
            return result;
        }
        self.validate_key_type(&value.ty, key, span)?;
        if !matches!(value.ty.unlabel(), Type::Map(_, _)) && !matches!(key.ty.unlabel(), Type::Int)
        {
            return Err(self.error(
                span,
                if matches!(value.ty.unlabel(), Type::Tuple(_)) {
                    "UnsupportedSubscript"
                } else {
                    "UnexpectedType"
                },
                "The index must have type int.",
            ));
        }
        let ty = match value.ty.unlabel() {
            Type::List(element) | Type::Map(_, element) => (**element).clone(),
            Type::Tuple(fields) => {
                let i = self.integer_index(&key.value, fields.len(), span)?;
                fields[i].unlabel().clone()
            }
            Type::Str => Type::Str,
            Type::Node => Type::Value,
            Type::Named(_) | Type::Applied(..) => Type::Value,
            _ => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This declared type does not support indexing.",
                ));
            }
        };
        let result = match &value.value {
            Value::Data { fields, .. }
            | Value::Node {
                children: fields, ..
            } => fields[self.integer_index(&key.value, fields.len(), span)?].clone(),
            _ => self.index(&value.value, &key.value, span)?,
        };
        Ok(TypedValue { value: result, ty })
    }
    fn assignment_value(
        &mut self,
        previous: Option<TypedValue>,
        op: &str,
        rhs: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(rhs.value, Value::Void | Value::Uninitialized) {
            return Err(self.error(
                span,
                "NonVoidTypeRequired",
                "The assignment requires a value.",
            ));
        }
        let previous = previous.filter(|v| !matches!(v.value, Value::Uninitialized));
        match (op, previous) {
            ("=", _) | ("?=", None) => Ok(rhs),
            ("?=", Some(old)) => Ok(old),
            (_, Some(old)) => self.binary_typed(op.trim_end_matches('='), old, rhs, span),
            (_, None) => Err(self.error(
                span,
                "UninitializedVariable",
                "A compound assignment requires an initialized value.",
            )),
        }
    }
    fn trim_span(&self, span: Span) -> Span {
        self.source.trim_end(span)
    }
    fn assignment_location(&self, target: &Assignable) -> Span {
        self.trim_span(target.span)
    }
    fn assignable_value(&mut self, target: &Assignable) -> Result<TypedValue, ExecutionError> {
        self.check(target.span)?;
        match &target.kind {
            AssignableKind::Name(name) => self.resolve_name(*name, target.span),
            AssignableKind::Index(receiver, index) => {
                let value = self.assignable_value(receiver)?;
                let key = self.expr(index)?;
                let span = if matches!(value.value, Value::Map(_)) {
                    self.assignment_location(target)
                } else {
                    index.span
                };
                self.index_typed(&value, &key, span)
            }
            AssignableKind::Field(receiver, name) => {
                let value = self.assignable_value(receiver)?;
                self.field_result(&value, name, target.span)
                    .map_err(|error| match error {
                        error if error.kind() == Some("NoSuchField") => self.error(
                            target.span,
                            "UndeclaredField",
                            format!("Field {name:?} is not present."),
                        ),
                        other => other,
                    })
            }
            AssignableKind::Slice { .. }
            | AssignableKind::Default(..)
            | AssignableKind::Tuple(..)
            | AssignableKind::Constructor(..) => Err(self.error(
                target.span,
                "UnsupportedOperation",
                "This assignment target cannot be read as a value.",
            )),
        }
    }
    fn assignment_bounds(
        &mut self,
        first: Option<&Expr>,
        second: Option<&Expr>,
        last: Option<&Expr>,
    ) -> Result<SliceBounds, ExecutionError> {
        let a = first.map(|e| self.expr(e)).transpose()?;
        let b = second.map(|e| self.expr(e)).transpose()?;
        let c = last.map(|e| self.expr(e)).transpose()?;
        let convert = |e: Option<&Expr>, v: Option<TypedValue>| {
            v.map(|v| {
                if !matches!(v.ty.unlabel(), Type::Int) {
                    return Err(self.error(
                        e.unwrap().span,
                        "UnsupportedSubscript",
                        "A slice bound must have type int.",
                    ));
                }
                match v.value {
                    Value::Integer(index) => Ok(index.into()),
                    _ => Err(self.error(
                        e.unwrap().span,
                        "UnsupportedSubscript",
                        "A slice bound must have type int.",
                    )),
                }
            })
            .transpose()
        };
        Ok((convert(first, a)?, convert(second, b)?, convert(last, c)?))
    }
    fn assignable_defined(&mut self, target: &Assignable) -> Result<bool, ExecutionError> {
        self.check(target.span)?;
        match &target.kind {
            AssignableKind::Name(name) => {
                if self.lookup(*name).is_none() {
                    return Err(self.error(
                        self.assignment_location(target),
                        "UndeclaredVariable",
                        "The assignment target is not declared.",
                    ));
                }
                Ok(true)
            }
            AssignableKind::Index(receiver, index) => {
                let key = self.expr(index)?;
                let value = self.assignable_value(receiver)?;
                self.key_defined(&value, &key, index.span)
            }
            AssignableKind::Field(receiver, name) => {
                let value = self.assignable_value(receiver)?;
                crate::fields::defined(&value.value, &value.ty, name, &self.session.datatypes)
                    .map_err(|error| self.error(target.span, error.kind, error.message))
            }
            _ => Err(self.error(
                target.span,
                "UnsupportedOperation",
                "This assignment target does not support a default value.",
            )),
        }
    }
    fn target_inferred(&self, target: &Assignable) -> bool {
        matches!(&target.kind,AssignableKind::Name(name) if self.lookup(*name).is_some_and(|b|b.inferred))
    }
    /// Release the reference of a plain variable to a collection, so that an
    /// element assignment changes the collection without a copy (D59).
    /// `held` tells if the variable holds the collection that the statement read.
    /// `fits` tells if the new element matches the declared collection type.
    /// Give the name and the type that the variable keeps. `None` selects the
    /// normal assignment path. All checks that can fail come before the release.
    fn release_collection<'a>(
        &mut self,
        target: &'a Assignable,
        ty: &Type,
        held: impl Fn(&Value) -> bool,
        fits: impl Fn(&Type) -> bool,
    ) -> Result<Option<(&'a str, Type)>, ExecutionError> {
        let AssignableKind::Name(name) = &target.kind else {
            return Ok(None);
        };
        // A native library global can be immutable. The normal path checks it.
        if name == "mimeTypes" {
            return Ok(None);
        }
        self.check(target.span)?;
        self.check_import_collision(*name, target.span, false)?;
        let Some(binding) = self.lookup_mut(*name) else {
            return Ok(None);
        };
        if !held(&binding.value) {
            return Ok(None);
        }
        let kept = if binding.inferred {
            binding.ty.lub(ty)
        } else if fits(&binding.ty) {
            binding.ty.clone()
        } else {
            return Ok(None);
        };
        binding.value = Value::Uninitialized;
        Ok(Some((name, kept)))
    }
    fn store_released(&mut self, name: &str, value: Value, ty: Type) -> TypedValue {
        let binding = self
            .lookup_mut(name.into())
            .expect("The released variable stays bound.");
        binding.value = value.clone();
        binding.ty = ty.clone();
        TypedValue { value, ty }
    }
    /// `+=` on a list variable. The variable owns the list, so it can grow in
    /// place. A copy for each step makes a loop of n appends take O(n^2) time.
    /// `None` selects the normal assignment path.
    fn append_in_place(
        &mut self,
        target: &Assignable,
        op: &str,
        rhs: &TypedValue,
        span: Span,
    ) -> Result<Option<TypedValue>, ExecutionError> {
        let AssignableKind::Name(name) = &target.kind else {
            return Ok(None);
        };
        if op != "+=" || matches!(rhs.value, Value::Void | Value::Uninitialized) {
            return Ok(None);
        }
        self.check(span)?;
        // A native library global can be immutable. The normal path checks it.
        if name != "mimeTypes" {
            if let Some(binding) = self.lookup_mut(*name) {
                if grow_list(&mut binding.value, &binding.ty, binding.inferred, rhs) {
                    return Ok(Some(TypedValue {
                        value: binding.value.clone(),
                        ty: binding.ty.clone(),
                    }));
                }
            }
        }
        let Some((held, ty)) = self
            .lookup(*name)
            .and_then(|b| match (&b.value, b.ty.unlabel()) {
                (Value::List(values), Type::List(_)) | (Value::Set(values), Type::Set(_)) => {
                    Some((values.clone(), b.ty.clone()))
                }
                _ => None,
            })
        else {
            return Ok(None);
        };
        // An empty collection of the same type gives the added elements and the
        // result type. `+` takes both from the types and `rhs`.
        let is_set = matches!(ty.unlabel(), Type::Set(_));
        let empty = Vec::new().into();
        let added = self.binary_typed(
            "+",
            TypedValue {
                value: if is_set {
                    Value::Set(empty)
                } else {
                    Value::List(empty)
                },
                ty,
            },
            TypedValue {
                value: rhs.value.clone(),
                ty: rhs.ty.clone(),
            },
            span,
        )?;
        let tail: Vec<Value> = match &added.value {
            Value::List(tail) if !is_set => tail.to_vec(),
            Value::Set(tail) if is_set => {
                let mut fresh = Vec::new();
                for value in tail {
                    if !held.holds(value).map_err(|m| self.semantic(m, span))? {
                        fresh.push(value.clone());
                    }
                }
                fresh
            }
            _ => return Ok(None),
        };
        let released = self.release_collection(
            target,
            &added.ty,
            |value| matches!(value, Value::List(other) | Value::Set(other) if other.ptr_eq(&held)),
            |declared| match declared.unlabel() {
                // The variable already holds values of this type.
                Type::List(element) | Type::Set(element) => tail.iter().all(|v| v.matches(element)),
                _ => false,
            },
        )?;
        let Some((name, kept)) = released else {
            return Ok(None);
        };
        let mut values = held;
        let value = if is_set {
            let items: &mut crate::entries::Elements = &mut values;
            tail.into_iter().for_each(|value| items.push_new(value));
            Value::Set(values)
        } else {
            values.extend(tail);
            Value::List(values)
        };
        Ok(Some(self.store_released(name, value, kept)))
    }
    fn assign(
        &mut self,
        target: &Assignable,
        op: &str,
        rhs: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check(target.span)?;
        match &target.kind {
            AssignableKind::Name(name) => {
                self.check_import_collision(*name, target.span, false)?;
                let native_mime =
                    name == "mimeTypes" && self.session.imports.iter().any(|m| content::module(m));
                if native_mime
                    && self
                        .session
                        .scopes
                        .find(self.scope, *name)
                        .is_some_and(|id| {
                            id == 0 || self.session.scopes.get(id).module_name.is_some()
                        })
                {
                    return Err(self.semantic(
                        "Mutation of native library globals is not implemented.",
                        target.span,
                    ));
                }
                if let Some(next) = self.append_in_place(target, op, &rhs, span)? {
                    return Ok(next);
                }
                let binding = self.lookup(*name);
                let old = binding.map(|b| (b.inferred, b.callable_declaration, b.ty.clone()));
                let previous = binding.map(|b| TypedValue {
                    value: b.value.clone(),
                    ty: b.ty.clone(),
                });
                let operation_span = if previous
                    .as_ref()
                    .is_none_or(|b| matches!(b.value, Value::Uninitialized))
                {
                    self.assignment_location(target)
                } else {
                    span
                };
                let mut next = self.assignment_value(previous, op, rhs, operation_span)?;
                let is_variable = matches!(old, Some((_, false, _)));
                if let Some((inferred, _, ty)) = old {
                    // The static type of an overloaded function is the join of the
                    // alternatives. It is `value` if the numbers of parameters differ.
                    let ty = match ty {
                        Type::Overloaded(types) if op != "?=" => {
                            crate::types::overload_type(&types)
                        }
                        ty => ty,
                    };
                    if inferred {
                        next.ty = ty.lub(&next.ty);
                    } else {
                        // AssignableEvaluator.newResult checks the runtime value type.
                        if !next.value.matches(&ty) {
                            return Err(self.error(
                                span,
                                "UnexpectedType",
                                format!("The assignment must have type {}.", ty.name()),
                            ));
                        }
                        next.ty = ty;
                    }
                }
                // Environment.storeVariable does not replace a function. It adds a
                // variable to the current scope.
                if is_variable {
                    let binding = self.lookup_mut(*name).unwrap();
                    binding.value = next.value.clone();
                    binding.ty = next.ty.clone();
                } else {
                    self.insert(
                        *name,
                        Binding {
                            value: next.value.clone(),
                            ty: next.ty.clone(),
                            inferred: true,
                            callable_declaration: false,
                        },
                    );
                }
                Ok(next)
            }
            AssignableKind::Default(receiver, default) => {
                if self.assignable_defined(receiver)? {
                    self.assign(receiver, op, rhs, span)
                } else {
                    let initial = self.expr(default)?;
                    let next = self.assignment_value(Some(initial), op, rhs, span)?;
                    self.assign(receiver, "=", next, span)
                }
            }
            AssignableKind::Field(receiver, name) => {
                let value = self.assignable_value(receiver)?;
                if matches!(value.ty.unlabel(), Type::Loc) {
                    let previous = self.field_result(&value, name, target.span)?;
                    let next = self.assignment_value(Some(previous), op, rhs, span)?;
                    let updated = self.location_update(&value, name, next, target.span)?;
                    return self.assign(receiver, "=", updated, span);
                }
                if matches!(value.ty.unlabel(), Type::Node) {
                    return Err(self.error(
                        target.span,
                        "UndeclaredField",
                        "A positional field assignment requires the declared ADT type.",
                    ));
                }
                // A missing keyword accepts ?= without evaluating its default.
                let unset_keyword_type = match &value.value {
                    Value::Data { keywords, .. }
                        if op == "?="
                            && !keywords.contains_key(name)
                            && matches!(value.ty.unlabel(), Type::Named(_) | Type::Applied(..)) =>
                    {
                        crate::fields::keyword_update_type(
                            &value.value,
                            name,
                            &self.session.datatypes,
                        )
                    }
                    _ => None,
                };
                let (previous, field_type) = if let Some(ty) = unset_keyword_type {
                    (None, ty)
                } else {
                    let old = self
                        .field_result(&value, name, target.span)
                        .map_err(|error| match error {
                            error if error.kind() == Some("NoSuchField") => self.error(
                                target.span,
                                "UndeclaredField",
                                format!("Field {name:?} is not present."),
                            ),
                            other => other,
                        })?;
                    let ty = old.ty.clone();
                    (Some(old), ty)
                };
                if matches!(value.value, Value::Data { .. }) && !rhs.ty.is_subtype_of(&field_type) {
                    return Err(self.error(
                        target.span,
                        "UnexpectedType",
                        format!(
                            "Field {name:?} requires {}, got {}.",
                            field_type.name(),
                            rhs.ty.name()
                        ),
                    ));
                }
                let next = self.assignment_value(previous, op, rhs, span)?;
                let updated = crate::fields::replace(
                    &value.value,
                    &value.ty,
                    name,
                    next.value,
                    &self.session.datatypes,
                )
                .map_err(|error| self.error(target.span, error.kind, error.message))?;
                self.assign(
                    receiver,
                    "=",
                    TypedValue {
                        value: updated,
                        ty: value.ty,
                    },
                    span,
                )
            }
            AssignableKind::Tuple(targets) => {
                let Type::Tuple(types) = rhs.ty.unlabel() else {
                    return Err(self.error(
                        target.span,
                        if matches!(rhs.ty, Type::Value) {
                            "UnsupportedOperation"
                        } else {
                            "UnexpectedType"
                        },
                        "Tuple assignment requires a tuple type.",
                    ));
                };
                let Value::Tuple(values) = rhs.value else {
                    return Err(self.error(
                        target.span,
                        "UnexpectedType",
                        "Tuple assignment requires a tuple value.",
                    ));
                };
                if targets.len() != values.len() {
                    return Err(self.error(
                        target.span,
                        "UnexpectedType",
                        "The tuple assignment arities do not match.",
                    ));
                }
                let mut result = Vec::new();
                for ((target, value), ty) in targets.iter().zip(values).zip(types) {
                    result.push(self.assign(
                        target,
                        "=",
                        TypedValue {
                            value,
                            ty: ty.unlabel().clone(),
                        },
                        span,
                    )?);
                }
                Ok(TypedValue::tuple(result))
            }
            AssignableKind::Constructor(name, targets) => {
                if !matches!(
                    rhs.ty.unlabel(),
                    Type::Named(_) | Type::Applied(..) | Type::Node
                ) {
                    return Err(self.error(
                        target.span,
                        "UnexpectedType",
                        "Constructor assignment requires a constructor value.",
                    ));
                }
                let Value::Data {
                    datatype,
                    constructor,
                    arguments,
                    keywords,
                    declaration,
                    fields,
                } = rhs.value
                else {
                    return Err(self.error(
                        target.span,
                        "UnexpectedType",
                        "Constructor assignment requires a constructor value.",
                    ));
                };
                if name != &constructor {
                    let text = self.source.slice(target.span).unwrap();
                    let length = text.split('(').next().unwrap().trim_end().chars().count();
                    return Err(self.error(
                        Span {
                            start: target.span.start,
                            end: target.span.start + length,
                        },
                        "NameMismatch",
                        "The constructor names do not match.",
                    ));
                }
                if targets.len() != fields.len() {
                    return Err(self.error(
                        target.span,
                        "ArityMismatch",
                        "The constructor assignment arities do not match.",
                    ));
                }
                let types = self
                    .constructor_fields(
                        &datatype,
                        &constructor,
                        declaration.as_deref(),
                        fields.len(),
                        target.span,
                    )?
                    .to_vec();
                let mut result = Vec::new();
                for ((target, value), (ty, _)) in targets.iter().zip(fields).zip(types) {
                    let ty = self.data_field_type(&datatype, &arguments, &ty);
                    result.push(
                        self.assign(target, "=", TypedValue { value, ty }, span)?
                            .value,
                    );
                }
                Ok(TypedValue {
                    value: Value::Data {
                        datatype,
                        constructor,
                        arguments,
                        keywords,
                        declaration,
                        fields: result.into(),
                    },
                    ty: rhs.ty,
                })
            }
            AssignableKind::Index(receiver, index) => {
                let value = self.assignable_value(receiver)?;
                let key = self.expr(index)?;
                let inferred = self.target_inferred(receiver);
                let spans = (target.span, index.span, span);
                let mut released = None;
                let updated = self.assign_element(
                    (value, inferred),
                    key,
                    op,
                    rhs,
                    spans,
                    &mut |e, ty, held, fits| {
                        released = e.release_collection(receiver, ty, held, fits)?;
                        Ok(())
                    },
                )?;
                if let Some((name, ty)) = released {
                    return Ok(self.store_released(name, updated.value, ty));
                }
                self.assign(receiver, "=", updated, span)
            }
            AssignableKind::Slice {
                target: receiver,
                start,
                second,
                end,
            } => {
                let value = self.assignable_value(receiver)?;
                let (first, next, last) =
                    self.assignment_bounds(start.as_deref(), second.as_deref(), end.as_deref())?;
                if !matches!(
                    value.value,
                    Value::List(_) | Value::String(_) | Value::Node { .. }
                ) {
                    return Err(self.error(
                        target.span,
                        "UnsupportedSlice",
                        "Slice assignment requires a list, a string, or a general node.",
                    ));
                }
                self.assignment_value(Some(value.clone()), op, rhs.clone(), span)?;
                let updated = crate::collections::replace_slice(
                    &value.value,
                    first.as_ref(),
                    next.as_ref(),
                    last.as_ref(),
                    &rhs.value,
                    self.interrupt,
                )
                .map_err(|error| {
                    self.error(
                        end.as_ref()
                            .or(second.as_ref())
                            .or(start.as_ref())
                            .map_or(target.span, |b| b.span),
                        error.kind,
                        error.message,
                    )
                })?;
                self.assign(
                    receiver,
                    "=",
                    TypedValue {
                        value: updated,
                        ty: value.ty,
                    },
                    span,
                )
            }
        }
    }
    /// Replace one element of `value` for an assignment. The spans are the target, the
    /// index, and the statement. `release` runs after the checks of a list or a map. It
    /// gets the new type, a test for the old collection, and a test for the declared type.
    /// If it drops the last other reference, the update does not copy the collection.
    fn assign_element(
        &mut self,
        (value, inferred): (TypedValue, bool),
        key: TypedValue,
        op: &str,
        rhs: TypedValue,
        (target, index, span): (Span, Span, Span),
        release: &mut ReleaseCollection,
    ) -> Result<TypedValue, ExecutionError> {
        if let Type::Map(expected, _) = value.ty.unlabel() {
            if !inferred && !key.ty.is_subtype_of(expected) {
                return Err(self.error(
                    index,
                    "UnexpectedType",
                    "The key type does not match the map key type.",
                ));
            }
        } else if !matches!(key.ty.unlabel(), Type::Int) {
            return Err(self.error(
                target,
                "UnsupportedSubscript",
                "This assignment requires an integer index.",
            ));
        }
        let mut ty = value.ty.clone();
        let updated =
            match value.value {
                Value::List(mut values) => {
                    if !matches!(key.value, Value::Integer(_)) {
                        return Err(self.error(
                            target,
                            "UnsupportedSubscript",
                            "A list assignment requires an integer index.",
                        ));
                    }
                    let i = self.integer_index(&key.value, values.len(), index)?;
                    let element = match value.ty.unlabel() {
                        Type::List(t) => (**t).clone(),
                        _ => {
                            return Err(self.error(
                                target,
                                "UnsupportedOperation",
                                "The declared type does not support list assignment.",
                            ))
                        }
                    };
                    let next = self.assignment_value(
                        Some(TypedValue {
                            value: values[i].clone(),
                            ty: element.clone(),
                        }),
                        op,
                        rhs,
                        span,
                    )?;
                    if inferred {
                        ty = Type::List(Shared::from(element.lub(&next.ty)));
                    }
                    release(
                        self,
                        &ty,
                        &|held| matches!(held, Value::List(other) if other.ptr_eq(&values)),
                        &|declared| match declared.unlabel() {
                            Type::Value => next.value.matches(declared),
                            Type::List(element) => next.value.matches(element),
                            _ => false,
                        },
                    )?;
                    values[i] = next.value;
                    Value::List(values)
                }
                Value::Map(mut values) => {
                    let (key_type, element) = match value.ty.unlabel() {
                        Type::Map(k, v) => ((**k).clone(), (**v).clone()),
                        _ => {
                            return Err(self.error(
                                target,
                                "UnsupportedOperation",
                                "The declared type does not support map assignment.",
                            ))
                        }
                    };
                    let i = values
                        .find(&key.value)
                        .map_err(|m| self.semantic(m, index))?;
                    let next = self.assignment_value(
                        i.map(|i| TypedValue {
                            value: values[i].1.clone(),
                            ty: element.clone(),
                        }),
                        op,
                        rhs,
                        span,
                    )?;
                    if inferred {
                        ty = Type::Map(
                            Shared::from(key_type.lub(&key.ty)),
                            Shared::from(element.lub(&next.ty)),
                        );
                    }
                    release(
                        self,
                        &ty,
                        &|held| matches!(held, Value::Map(other) if other.ptr_eq(&values)),
                        &|declared| match declared.unlabel() {
                            Type::Value => next.value.matches(declared),
                            Type::Map(keys, elements) => {
                                key.value.matches(keys) && next.value.matches(elements)
                            }
                            _ => false,
                        },
                    )?;
                    if let Some(i) = i {
                        *values.value_mut(i) = next.value;
                    } else {
                        values.push_new((key.value, next.value));
                    }
                    Value::Map(values)
                }
                Value::Tuple(mut values) => {
                    let i = self.integer_index(&key.value, values.len(), index)?;
                    let Type::Tuple(types) = value.ty.unlabel() else {
                        return Err(self.error(
                            target,
                            "UnsupportedOperation",
                            "The declared type does not support tuple assignment.",
                        ));
                    };
                    let next = self.assignment_value(
                        Some(TypedValue {
                            value: values[i].clone(),
                            ty: types[i].unlabel().clone(),
                        }),
                        op,
                        rhs,
                        span,
                    )?;
                    values[i] = next.value;
                    Value::Tuple(values)
                }
                Value::Data {
                    datatype,
                    constructor,
                    arguments,
                    keywords,
                    declaration,
                    mut fields,
                } => {
                    let i = self.integer_index(&key.value, fields.len(), index)?;
                    let field_type = self.constructor_fields(
                        &datatype,
                        &constructor,
                        declaration.as_deref(),
                        fields.len(),
                        target,
                    )?[i]
                        .0
                        .clone();
                    let field_type = self.data_field_type(&datatype, &arguments, &field_type);
                    let next = self.assignment_value(
                        Some(TypedValue {
                            value: fields[i].clone(),
                            ty: field_type.clone(),
                        }),
                        op,
                        rhs,
                        span,
                    )?;
                    if !next.value.matches(&field_type) {
                        return Err(self.error(
                            target,
                            "UnexpectedType",
                            "The replacement type does not match the constructor field.",
                        ));
                    }
                    fields[i] = next.value;
                    Value::Data {
                        datatype,
                        constructor,
                        arguments,
                        keywords,
                        declaration,
                        fields,
                    }
                }
                Value::Node { .. } => return Err(self.error(
                    target,
                    "UnsupportedOperation",
                    "The pinned interpreter does not support indexed assignment on a general node.",
                )),
                Value::String(_) | Value::Integer(_) | Value::Boolean(_) => {
                    return Err(self.error(
                        target,
                        "UnsupportedSubscript",
                        "This value does not support indexed assignment.",
                    ))
                }
                _ => {
                    return Err(self.error(
                        target,
                        "UnsupportedOperation",
                        "This value does not support indexed assignment.",
                    ))
                }
            };
        Ok(TypedValue { value: updated, ty })
    }
    fn control_stmt(&mut self, s: &Stmt) -> Result<Flow, ExecutionError> {
        match self.stmt(s) {
            Err(ExecutionError::Transfer(flow)) => Ok(*flow),
            other => other,
        }
    }
    fn statement_expression(&mut self, s: &Stmt) -> Result<TypedValue, ExecutionError> {
        match self.control_stmt(s)? {
            Flow::Value(v) => Ok(v),
            flow => Err(ExecutionError::Transfer(Box::new(flow))),
        }
    }
    fn stmt(&mut self, s: &Stmt) -> Result<Flow, ExecutionError> {
        self.stmt_with_label(s, None)
    }
    fn stmt_with_label(&mut self, s: &Stmt, label: Option<&str>) -> Result<Flow, ExecutionError> {
        self.check(s.span)?;
        if STANDALONE {
            // The declarations of a module contain only this statement.
            let StmtKind::Declare(ty, declarations) = &s.kind else {
                no_evaluator()
            };
            return self.declare_variables(ty, declarations, s.span);
        }
        match &s.kind {
            StmtKind::Expr(e) => self.expression_statement(e),
            StmtKind::Block(ss) => self.block_statement(ss),
            StmtKind::Return(e) => self.return_statement(e, s.span),
            StmtKind::If(clauses, yes, no) => {
                self.condition_statement(clauses, yes, no.as_deref(), label)
            }
            StmtKind::Append(target, body) => {
                self.append_statement(target.as_deref(), body, s.span)
            }
            StmtKind::While(clauses, body) => self.accumulating_loop(label, |e| {
                e.iterate_condition_while(clauses, label, s.span, &mut |e| e.control_stmt(body))
            }),
            StmtKind::Solve(names, bound, body) => {
                self.solve_statement(names, bound.as_ref(), body, s.span)
            }
            StmtKind::DoWhile(body, condition) => self.accumulating_loop(label, |e| {
                e.iterate_do_while(condition, &mut |e| e.control_stmt(body))
            }),
            StmtKind::For { clauses, body } => self.accumulating_for(clauses, body, label, s.span),
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => self.try_statement(body, handlers, finally.as_deref()),
            StmtKind::Switch(subject, cases) => self.switch_statement(subject, cases),
            _ => self.other_statement(s),
        }
    }
    #[inline(never)]
    fn other_statement(&mut self, s: &Stmt) -> Result<Flow, ExecutionError> {
        Ok(match &s.kind {
            StmtKind::Assert(condition, message) => {
                let value = self.expr(condition)?;
                if !self.asserted(value, s.span)? {
                    let span = message.as_ref().map_or(s.span, |e| e.span);
                    let message = message.as_ref().map(|e| self.expr(e)).transpose()?;
                    return Err(self.failed_assertion(message, span));
                }
                Flow::Value(TypedValue::plain(Value::Boolean(true)))
            }
            StmtKind::Expr(..)
            | StmtKind::Block(..)
            | StmtKind::Return(..)
            | StmtKind::If(..)
            | StmtKind::Append(..)
            | StmtKind::While(..)
            | StmtKind::Solve(..)
            | StmtKind::DoWhile(..)
            | StmtKind::For { .. }
            | StmtKind::Try { .. }
            | StmtKind::Switch(..) => {
                unreachable!("The dispatcher selects the statement group.")
            }
            StmtKind::Empty => Flow::Value(TypedValue::plain(Value::Void)),
            StmtKind::LocalJavaDeclaration => {
                return Err(self.error(
                    s.span,
                    "UnsupportedOperation",
                    "Local Java declarations require Java interoperability.",
                ));
            }
            StmtKind::Declare(ty, declarations) => {
                self.declare_variables(ty, declarations, s.span)?
            }
            StmtKind::Assign(target, op, expression) => {
                let rhs = self.expr(expression)?;
                Flow::Value(self.assign(target, op, rhs, self.current_span)?)
            }

            StmtKind::Labeled(name, body) => {
                self.control_labels.push(*name);
                let result = self.stmt_with_label(body, Some(name));
                self.control_labels.pop();
                result?
            }

            StmtKind::Insert(target, body) => {
                // Statement.Insert in the pinned interpreter ignores the optional data target.
                let _ = target;
                if self.visits.is_empty() {
                    return Err(self.error(
                        s.span,
                        "UnguardedInsert",
                        "Insert requires an enclosing visit.",
                    ));
                }
                match self.control_stmt(body)? {
                    Flow::Value(value) if matches!(value.ty.unlabel(), Type::Void) => {
                        return Err(self.error(
                            body.span,
                            "NonVoidTypeRequired",
                            "Insert requires a value.",
                        ));
                    }
                    Flow::Value(value) => Flow::Insert(value),
                    other => other,
                }
            }

            StmtKind::Break(target) | StmtKind::Continue(target) => {
                if self.loops == 0 {
                    return Err(self.error(
                        s.span,
                        "UnexpectedControlFlow",
                        "Loop control requires an enclosing loop.",
                    ));
                }
                if matches!(s.kind, StmtKind::Break(_)) {
                    Flow::Break(*target)
                } else {
                    Flow::Continue(*target)
                }
            }

            StmtKind::Throw(expression) => {
                let value = self.collection_value(expression)?;
                return Err(self.thrown(value.value, expression.span));
            }

            StmtKind::Fail(label) => {
                if label.is_some()
                    && label != &self.function_name
                    && self.loops == 0
                    && self.visits.is_empty()
                    && !self
                        .control_labels
                        .iter()
                        .any(|name| Some(name) == label.as_ref())
                {
                    return Err(self.error(
                        s.span,
                        "UnguardedFail",
                        "The fail label has no enclosing target.",
                    ));
                }
                Flow::Fail(*label)
            }
            StmtKind::Function { .. } => self.function_statement(s)?,
        })
    }
    #[inline(never)]
    fn expression_statement(&mut self, e: &Expr) -> Result<Flow, ExecutionError> {
        Ok({
            let parent = self.scope;
            let mark = self.session.scopes.captures.get();
            let scope = self.session.scopes.allocate(parent);
            self.scope = scope;
            let result = self.expr(e);
            self.scope = parent;
            self.session.scopes.release(scope, mark);
            Flow::Value(result?)
        })
    }
    /// The test of an `assert` statement.
    fn asserted(&self, value: TypedValue, span: Span) -> Result<bool, ExecutionError> {
        match value.value {
            Value::Boolean(passed) => Ok(passed),
            _ => Err(self.error(
                span,
                "UnexpectedType",
                "An assertion requires a Boolean expression.",
            )),
        }
    }
    /// The error of an `assert` statement. `span` is the message, or the statement.
    fn failed_assertion(&self, message: Option<TypedValue>, span: Span) -> ExecutionError {
        let (text, fields) = match message.map(|message| message.value) {
            None => ("Assertion failed.".into(), vec![]),
            Some(Value::String(text)) => (text.clone(), vec![Value::String(text)]),
            Some(_) => {
                return self.error(
                    span,
                    "UnexpectedType",
                    "An assertion message must have type str.",
                )
            }
        };
        self.runtime_error(span, "AssertionFailed", text, fields)
    }
    /// The largest number of iterations of a `solve` statement.
    fn solve_limit(&self, bound: TypedValue) -> Result<usize, ExecutionError> {
        let span = self.current_span;
        let (Type::Int, Value::Integer(number)) = (&bound.ty, &bound.value) else {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The solve bound must have type int.",
            ));
        };
        if number <= &0.into() {
            return Err(self.runtime_error(
                span,
                "IndexOutOfBounds",
                "The solve bound must be positive.",
                vec![bound.value],
            ));
        }
        let limit = number.to_i32().and_then(|n| usize::try_from(n).ok());
        limit.ok_or_else(|| {
            self.error(
                span,
                "ResourceLimit",
                "The solve bound exceeds the supported iteration limit.",
            )
        })
    }
    /// True: an iteration of a `solve` statement changed a variable.
    fn solve_changed(
        &self,
        previous: &mut [Value],
        current: Vec<Value>,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        let mut changed = false;
        for (previous, current) in previous.iter_mut().zip(current) {
            let equal = current.equal(previous);
            changed |= !equal.map_err(|m| self.semantic(m, span))?;
            *previous = current;
        }
        Ok(changed)
    }
    // Statement.Solve compares values after each body execution, in one enclosing scope.
    #[inline(never)]
    fn solve_statement(
        &mut self,
        names: &[(crate::name::Ident, Span)],
        bound: Option<&Expr>,
        body: &Stmt,
        span: Span,
    ) -> Result<Flow, ExecutionError> {
        let mut previous = names
            .iter()
            .map(|(name, location)| self.resolve_name(*name, *location).map(|v| v.value))
            .collect::<Result<Vec<_>, _>>()?;
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = (|| {
            let limit = if let Some(bound) = bound {
                let value = self.expr(bound)?;
                Some(self.solve_limit(value)?)
            } else {
                None
            };
            let mut iterations = 0usize;
            loop {
                self.check(span)?;
                let result = self.control_stmt(body)?;
                if !matches!(result, Flow::Value(_)) {
                    return Ok(result);
                }
                let current = names
                    .iter()
                    .map(|(name, location)| self.resolve_name(*name, *location).map(|v| v.value))
                    .collect::<Result<Vec<_>, _>>()?;
                let changed = self.solve_changed(&mut previous, current, span)?;
                iterations += 1;
                if !changed || limit.is_some_and(|limit| iterations >= limit) {
                    return Ok(result);
                }
            }
        })();
        self.scope = parent;
        result
    }
    #[inline(never)]
    fn block_statement(&mut self, ss: &[Stmt]) -> Result<Flow, ExecutionError> {
        let old = self.scope;
        let mark = self.session.scopes.captures.get();
        let scope = self.session.scopes.allocate(old);
        self.scope = scope;
        let result = self.block_statements(ss);
        self.scope = old;
        self.session.scopes.release(scope, mark);
        result
    }
    #[inline(never)]
    fn block_statements(&mut self, ss: &[Stmt]) -> Result<Flow, ExecutionError> {
        let mut result = Flow::Value(TypedValue::plain(Value::Void));
        for statement in ss {
            // An assignment gives its value. If the block keeps the value here, the
            // next assignment to a part of the collection must copy all of it.
            drop(result);
            result = self.control_stmt(statement)?;
            if !matches!(result, Flow::Value(_)) {
                return Ok(result);
            }
        }
        Ok(result)
    }
    #[inline(never)]
    fn return_statement(&mut self, e: &Option<Expr>, span: Span) -> Result<Flow, ExecutionError> {
        if self.depth == 0 {
            return Err(self.error(
                span,
                "UnexpectedControlFlow",
                "Return requires an enclosing function.",
            ));
        }
        if let Some(e) = e {
            self.expr(e).map(Flow::Return)
        } else {
            Ok(Flow::Return(TypedValue::plain(Value::Void)))
        }
    }
    // Declaration storage is not needed while an existing function executes.
    #[inline(never)]
    fn function_statement(&mut self, s: &Stmt) -> Result<Flow, ExecutionError> {
        let StmtKind::Function {
            syntax,
            result,
            name,
            parameters,
            keywords,
            guard,
            is_default,
            body,
            is_test,
        } = &s.kind
        else {
            unreachable!()
        };
        Ok(Flow::Value(self.declare_function(
            *syntax,
            result.clone(),
            name.to_string(),
            parameters.clone(),
            keywords.clone(),
            guard.clone(),
            *is_default,
            body.clone(),
            crate::command::PropertyTags {
                is_test: *is_test,
                ..Default::default()
            },
            s.span,
        )?))
    }
    fn declare_variables(
        &mut self,
        ty: &Type,
        declarations: &[(Ident, Option<Expr>)],
        span: Span,
    ) -> Result<Flow, ExecutionError> {
        let mut result = Flow::Value(TypedValue::plain(Value::Void));
        for (name, expression) in declarations {
            result = self.declare(ty, name, expression.as_ref(), span)?;
        }
        Ok(result)
    }
    fn declare(
        &mut self,
        ty: &Type,
        name: &str,
        expression: Option<&Expr>,
        span: Span,
    ) -> Result<Flow, ExecutionError> {
        let ty = self.resolve_type(ty, span)?;
        if self.exists_here(name) {
            return Err(self.error(
                span,
                "RedeclaredVariable",
                format!("Variable {name:?} is already declared in this scope."),
            ));
        }
        let value = if let Some(expression) = expression {
            let value = self.expr(expression)?;
            if matches!(value.ty.unlabel(), Type::Void) || !value.matches(&ty) {
                return Err(self.error(
                    expression.span,
                    "UnexpectedType",
                    format!("The initializer must have type {}.", ty.name()),
                ));
            }
            value.value
        } else {
            Value::Uninitialized
        };
        self.insert(
            name,
            Binding {
                ty: ty.clone(),
                value: value.clone(),
                inferred: false,
                callable_declaration: false,
            },
        );
        Ok(Flow::Value(if matches!(value, Value::Uninitialized) {
            TypedValue::plain(Value::Void)
        } else {
            TypedValue { value, ty }
        }))
    }
}
pub(crate) fn keyword_presence_name(name: &str) -> String {
    format!("${name}isSet")
}
/// String interpolation of a reified type value prints the type: `E` for sort("E"),
/// `"+"` for lit("+"), nothing for layouts, and `list[int]` for list(int()).
/// The JVM displays the same value as a constructor term elsewhere.
fn reified_type_text(value: &Value) -> Option<String> {
    let Value::Data {
        datatype,
        constructor,
        fields,
        ..
    } = value
    else {
        return None;
    };
    if datatype != "type" || constructor != "type" {
        return None;
    }
    let symbol = fields.first()?;
    // vallang MapType.toString separates its fields with ", "; tuples and relations use ",".
    fn type_text(t: &Type) -> String {
        match t {
            Type::Map(k, v) => format!("map[{}, {}]", type_text(k), type_text(v)),
            other => display_type(other),
        }
    }
    match crate::reification::symbol_type(symbol).ok()? {
        Type::Syntax(_) => Some(crate::grammar_values::print_symbol(symbol, false)),
        other => Some(type_text(&other)),
    }
}

fn display_type(t: &Type) -> String {
    match t {
        Type::Function(r, ps) => format!(
            "{} ({})",
            display_type(r),
            ps.iter().map(display_type).collect::<Vec<_>>().join(", ")
        ),
        _ => t.name(),
    }
}

/// `list += rhs`, if the list keeps its type: `rhs` is an element with the type of the
/// elements, or a list with the type of the list. False: `+` finds the result or the error.
fn grow_list(list: &mut Value, ty: &Type, inferred: bool, rhs: &TypedValue) -> bool {
    let (Value::List(items), Type::List(element)) = (list, ty) else {
        return false;
    };
    match (&rhs.value, &**element) {
        // The join of types removes a label. An operator reads the bound of a parameter.
        (_, Type::Label(..) | Type::Parameter(..) | Type::Void) => false,
        (Value::List(more), _) if rhs.ty == *ty => {
            let fits = inferred || more.iter().all(|value| value.matches(element));
            if fits {
                items.extend(more.iter().cloned());
            }
            fits
        }
        (
            Value::List(_)
            | Value::Function(_)
            | Value::Composed(_)
            | Value::Constructor(_)
            | Value::Builtin(_),
            _,
        ) => false,
        (value, _) => {
            let fits = rhs.ty == **element && (inferred || value.matches(element));
            if fits {
                items.push_new(value.clone());
            }
            fits
        }
    }
}
/// The bounds of `list[first..last]`, if they have this order.
fn plain_bounds(list: &Value, bounds: &[Option<TypedValue>; 3]) -> Option<(usize, usize)> {
    let (Value::List(items), [first, None, last]) = (list, bounds) else {
        return None;
    };
    let index = |bound: &Option<TypedValue>, missing| match bound {
        None => Some(missing),
        Some(bound) => match (&bound.value, bound.ty.unlabel()) {
            (Value::Integer(Integer::Small(at)), Type::Int) => {
                let length = i64::try_from(items.len()).ok()?;
                let at = if *at < 0 { at + length } else { *at };
                usize::try_from(at.clamp(0, length)).ok()
            }
            _ => None,
        },
    };
    let (first, last) = (index(first, 0)?, index(last, items.len())?);
    (first <= last).then_some((first, last))
}
fn small_integer_operation(op: &str, a: &Integer, b: &Integer) -> Option<Value> {
    let (Integer::Small(a), Integer::Small(b)) = (a, b) else {
        return None;
    };
    let result = match op {
        "+" => a.checked_add(*b)?,
        "-" => a.checked_sub(*b)?,
        "*" => a.checked_mul(*b)?,
        "/" => a.checked_div(*b)?,
        "%" => a.checked_rem(*b)?,
        "<" => return Some(Value::Boolean(a < b)),
        "<=" => return Some(Value::Boolean(a <= b)),
        ">" => return Some(Value::Boolean(a > b)),
        ">=" => return Some(Value::Boolean(a >= b)),
        "==" => return Some(Value::Boolean(a == b)),
        "!=" => return Some(Value::Boolean(a != b)),
        _ => return None,
    };
    Some(Value::Integer(Integer::Small(result)))
}
pub(crate) fn parse_integer(s: &str) -> Integer {
    let (digits, radix) = if s.starts_with("0x") || s.starts_with("0X") {
        (&s[2..], 16)
    } else if s.len() > 1 && s.starts_with('0') {
        (&s[1..], 8)
    } else {
        (s, 10)
    };
    if let Ok(n) = i64::from_str_radix(digits, radix) {
        return n.into();
    }
    BigInt::parse_bytes(digits.as_bytes(), radix)
        .expect("The grammar validates the integer spelling.")
        .into()
}

#[cfg(test)]
mod module_tree_tests;
