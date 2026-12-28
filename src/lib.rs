//! A Rust runtime for the selected Rascal subset.
//!
//! This increment prepares a restricted grammar-module syntax and retains shared parse forests.
//! It evaluates basic values, closures, collections, data constructors, and statements in persistent sessions.

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
mod allocator;
#[cfg(any(
    not(target_arch = "wasm32"),
    all(feature = "standalone", feature = "browser-salix")
))]
mod application;
mod benchmark;
mod binary_value;
#[path = "session/case_tables.rs"]
mod case_tables;
mod collections;
mod command;
mod compiler;
mod datetime;
mod datetime_format;
mod datetime_native;
mod decimal;
mod decimal_math;
mod diagnostic;
mod entries;
mod entropy;
mod fields;
mod forest;
mod generics;
mod grammar;
mod grammar_module;
mod grammar_values;
mod hash;
mod ide_services;
mod image;
mod integer;
mod json_cursor;
mod keywords;
mod location;
mod manifest;
mod monitor;
mod name;
mod name_map;
mod ordering;
mod parser;
mod prepared;
mod rational;
mod reflective;
mod reification;
mod resources;
mod restrictions;
mod scopes;
mod semver;
mod session;
mod shared;
mod source;
mod standard_library;
mod standard_native;
mod text_value;
mod types;
mod unicode;
mod value;
mod vecmap;
pub(crate) use vecmap::VecMap;

/// The build of one compiled program. It has no parser for Rascal code, and it does not
/// evaluate syntax trees. The compiler rejects a program that needs them.
const STANDALONE: bool = cfg!(feature = "standalone");
fn no_evaluator() -> ! {
    panic!("Internal error: the compiled program needs the evaluator.")
}

// A standalone program has these exports only if it is a Salix application.
#[cfg(all(
    target_arch = "wasm32",
    any(not(feature = "standalone"), feature = "browser-salix")
))]
mod wasm;

pub use binary_value::relocate_library_model;
#[cfg(not(target_arch = "wasm32"))]
pub use compiler::{
    compile_application, compile_modules, compile_program, CompiledCode, FunctionReport, Program,
};
pub use forest::{Alternative, ForestNode, NodeId, NodeKind, ParseForest};
pub use grammar::{
    Grammar, GrammarBuilder, GrammarError, Nonterminal, Production, ProductionId, Symbol,
};
pub use grammar_module::{
    prepare_grammar_module, prepare_grammar_module_with_interrupt, GrammarModule,
    GrammarModuleError,
};
#[cfg(not(target_arch = "wasm32"))]
pub use manifest::manifest_main_attributes;
pub use parser::{Expected, ParseError, ParseErrorKind};
pub use prepared::prepare_module_artifact;
#[cfg(not(target_arch = "wasm32"))]
pub use resources::ProjectFileReader;
pub use resources::{ResourceError, ResourceReader, ResourceRequest, MAX_RESOURCE_BYTES};
pub use restrictions::{Associativity, Condition};
pub use source::{Location, Position, Source, Span};

pub use diagnostic::Diagnostic;
#[cfg(all(feature = "standalone", feature = "browser-salix"))]
pub use session::Application;
pub use session::{
    ContentPreview, ContentResponse, ContentResult, Display, Evaluation, MissingModule,
    ModulePreparation, ModuleSource, ModuleStatus, Session, WorkspaceEvaluation,
};
#[cfg(feature = "standalone")]
pub use session::{Program as CompiledProgram, Run};
