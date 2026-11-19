# Salix language prerequisites

The user approved implementation of generics, keyword parameters and defaults, varargs, and function dispatch.
Include switch, guarded/default clauses, formal patterns, and labeled function failure needed by Salix.
Use the confirmed AST evaluator, typed values, generalized parser, scopes, and collector.
Reference semantics remain authoritative. Do not implement a browser Salix host or a dependency loader in this increment.

## Shared interfaces

Parser owner writes `src/command.rs` only.

- Type adds `Parameter(String, Box<Type>)` (bound defaults to value), `Applied(String, Vec<Type>)`, `Num`, and `Overloaded(Vec<Type>)`.
- `Parameter { pub pattern: Pattern, pub varargs: bool, pub span: Span }`.
- `KeywordParameter { pub ty: Type, pub name: String, pub default: Expr, pub span: Span }`.
- `CallArgument::Positional(Expr)` and `CallArgument::Keyword(String, Expr)`.
- ExprKind::Call holds `Vec<CallArgument>`. Tuple literals retain ordinary expressions.
- Named functions (Command and Stmt) and Lambda replace old parameter tuples with `Vec<Parameter>` and add `keywords: Vec<KeywordParameter>`, `guard: Vec<Clause>`, `is_default: bool`.
- Alias adds `parameters: Vec<Type>`.
- Data adds `parameters: Vec<Type>` and `keywords: Vec<KeywordParameter>` (common keyword fields).
- `ConstructorField` retains fields and adds `default: Option<Expr>`. Remove its unnecessary PartialEq derive.
- PatternKind::Constructor adds third `Vec<(String, Pattern)>` keyword field.
- PatternKind::Becomes adds `Option<Type>, String, Box<Pattern>`.
- `SwitchCase { pub pattern: Option<Pattern>, pub guard: Vec<Clause>, pub body: Vec<Stmt>, pub span: Span }`.
- StmtKind::Switch(Expr, Vec<SwitchCase>) and StmtKind::Fail(Option<String>).

Generic helper owner writes `src/types.rs` and NEW `src/generics.rs` only.
- `generics::substitute(&Type, &BTreeMap<String,Type>) -> Type` recursively substitutes parameters, labels, applied types, functions, and overloads.
- `generics::match_type(formal:&Type, actual:&Type, bindings:&mut BTreeMap<String,Type>) -> bool` binds and joins type parameters and enforces bounds with Rascal semantics.
- `generics::parameters(&Type) -> BTreeMap<String,Type>` collects parameters and bounds.
- No Session or AST evaluator dependencies. Coordinator registers module and connects alias/ADT/call resolution.

Coordinator owns runtime files, field/value schemas, collector, integration, checks, and reports.
Reference owner writes only `experiments/reference/salix-prerequisites-*` and `docs/tasks/SALIX_PREREQUISITES_REFERENCE.md`.

## Runtime direction

Use one function-value representation for one or more function alternatives.
Use existing scopes for each call and matcher alternative.
Retain constructor declaration scopes for keyword defaults through the existing collector.
Preserve partial generic instances in constructor and expression types.
Remove old parameter-only call paths after integration.

## Acceptance

Use pinned JVM comparisons for ordinary and higher-order generics, generic aliases/ADTs, keyword defaults, keyword constructor fields, varargs, overloads, guards, default fallback, formal patterns, switch, and fail.
Use Salix-shaped declarations from Core, Node, HTML, and App.
Check module initialization and replacement, closures, field types, errors, source positions, and interruption.
Run native, production Wasm, browser, and complete exercise coverage.
Report all four complete only when these bounded Salix prerequisites pass. Broader Rascal features remain explicit.

## Value and field interfaces

Field/value owner writes `src/fields.rs`, `src/value.rs`, `src/scopes.rs`, and `src/session/content.rs` only.

- `fields::Datatypes = BTreeMap<String, Datatype>`.
- `Datatype { pub parameters: Vec<Type>, pub constructors: BTreeMap<String, ConstructorFields> }`, with Default.
- `ConstructorFields { pub positional: Vec<(Type,String)>, pub keywords: Vec<KeywordParameter> }`.
- `value::Constructor { pub datatype:String, pub name:String, pub type_parameters:Vec<Type>, pub fields:Vec<(Type,String)>, pub keywords:Vec<KeywordParameter>, pub environment:usize, pub source:Arc<Source> }`.
- `Value::Constructor(Arc<Constructor>)` replaces the old struct variant.
- `Value::Function(Vec<Arc<Function>>)` replaces the old single-function variant. The Function record is owned by coordinator.
- `Value::Data` retains datatype, constructor, fields and adds `arguments:Vec<Type>`, `keywords:BTreeMap<String,Value>`, `declaration:Option<Arc<Constructor>>`.
- Constructor keyword defaults remain lazy. Pure field read returns internal FieldError kind `KeywordDefault` when a declared keyword is absent. Coordinator evaluates defaults through the existing evaluator.
- Data runtime type is Named(datatype) when arguments empty, otherwise Applied(datatype,arguments).
- Value Function type uses each Function.parameter_types and Function.result. Multiple alternatives use Type::Overloaded.
- Collector traces all function environments, constructor environments, data declaration environments, data positional and explicit keyword values.
- Native Content data values use empty arguments/keywords and no declaration. Its schemas use Datatype/ConstructorFields.
- Field type reads substitute ADT type parameters with the Data arguments.
- Pure value/field tests use the new schema. Do not keep old representation fallbacks.

## Completion report

All four prerequisites are implemented. The coordinating contributor reviewed and integrated the changes.
See [the implementation report](../SALIX_PREREQUISITES.md) for behavior, checks, limits, and source references.

Changed implementation files: `src/command.rs`, `src/generics.rs`, `src/types.rs`, `src/value.rs`, `src/fields.rs`, `src/scopes.rs`, `src/lib.rs`, and `src/session.rs`.
Changed session files: `functions.rs`, `declarations.rs`, `modules.rs`, `matching.rs`, `patterns.rs`, and `content.rs` under `src/session/`.
The new AST and value interfaces above replace the previous representations. The browser worker protocol does not change.

The new native integration suite is `tests/salix_prerequisites.rs`.
Reference fixtures and their environment records are under `experiments/reference/salix-prerequisites*`.
BetterRascal fixture copies are under `betterrascal/tests/fixtures/`.
Native module checks, terminal Wasm checks, BetterRascal Wasm checks, and Chromium checks cover the new forms.
The complete exercise expectation records seven additional supported cases. Its source remains unchanged.

The pinned JVM accepts all 136 reference commands with their recorded outcomes.
Two commands expose reference limitations. Tests keep those limitations separate from the 134 semantic targets.
Native debug, release, and Content-enabled suites each pass 286 tests.
Production Wasm passes 900 terminal checks and 181 BetterRascal checks in each configuration.
Chromium passes 74 default checks and 76 Content-enabled checks without page errors.
The parser example passes 25 Wasm checks. The complete exercise has 42 passes and 40 explicit unsupported cases.
Formatting and Clippy with warnings denied pass.

Remaining work includes multiple source modules, imported ADT extension, traversal, reification, additional libraries, and the browser event host.
Function identity as collection keys also remains unresolved.
The original Salix application is not yet executable in Wasm.
