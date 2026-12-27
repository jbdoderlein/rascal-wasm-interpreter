//! Compile Rascal modules to Rust source for `session::compiled`.
//!
//! The input is the syntax tree of each module. The output keeps the meaning of the
//! evaluator, because it calls the evaluator for each operation that has no direct
//! translation. A function that the compiler cannot translate stays interpreted.
#[cfg(not(target_arch = "wasm32"))]
mod emit;
#[cfg(not(target_arch = "wasm32"))]
mod reach;
pub(crate) mod walk;

#[cfg(not(target_arch = "wasm32"))]
pub use output::{compile_modules, CompiledCode, FunctionReport};
#[cfg(not(target_arch = "wasm32"))]
pub use reach::{compile_program, Program};

#[cfg(not(target_arch = "wasm32"))]
mod output {
    use super::emit::{self, Job};
    use super::walk::{self, Node, Uses};
    use crate::command::*;
    use crate::name::Ident;
    use crate::{Diagnostic, ModuleSource};
    use std::collections::BTreeSet;
    use std::fmt::Write;

    /// The Rust code for a set of modules.
    pub struct CompiledCode {
        /// The file for the build variable `RASCAL_COMPILED`.
        pub code: String,
        pub functions: Vec<FunctionReport>,
        /// The modules that the parser rejects. They stay interpreted.
        pub rejected: Vec<Diagnostic>,
    }
    #[derive(Debug, serde::Serialize)]
    pub struct FunctionReport {
        pub module: String,
        pub name: String,
        pub offset: usize,
        /// The reason, if the function stays interpreted.
        pub interpreted: Option<String>,
        /// The reasons for the parts that the evaluator interprets.
        pub parts: Vec<String>,
    }

    /// Compile the functions of these modules. The code applies only to these texts.
    pub fn compile_modules(sources: &[ModuleSource]) -> CompiledCode {
        let parser = CommandParser::new();
        let mut modules = Vec::new();
        let mut rejected = Vec::new();
        for input in sources {
            match parser.parse_module(&input.source, &input.code, &|| false) {
                Ok(module) => modules.push((input.clone(), module)),
                Err(diagnostic) => rejected.push(diagnostic),
            }
        }
        let (code, functions) = generate(&modules);
        CompiledCode {
            code,
            functions,
            rejected,
        }
    }

    pub(super) fn generate(modules: &[(ModuleSource, Module)]) -> (String, Vec<FunctionReport>) {
        let mut code = String::new();
        let mut table = String::from("pub(crate) static MODULES: &[CompiledModule] = &[\n");
        let mut functions = Vec::new();
        for (index, (input, module)) in modules.iter().enumerate() {
            let source = crate::Source::new(&input.source, &input.code);
            let mut entries = Vec::new();
            for (at, job) in jobs(module).into_iter().enumerate() {
                let mut report = FunctionReport {
                    module: module.name.clone(),
                    name: job.name.map_or("<closure>".into(), |name| name.to_string()),
                    offset: job.body.span().start,
                    interpreted: None,
                    parts: Vec::new(),
                };
                let name = format!("f{index}_{at}");
                match emit::function(&source, &job, &name) {
                    Ok(compiled) => {
                        let _ = writeln!(
                            code,
                            "// {} {}\n{}",
                            module.name, report.name, compiled.code
                        );
                        let span = job.body.span();
                        entries.push(((span.start, span.end), compiled.entry));
                        report.parts = compiled.parts;
                    }
                    Err(reason) => report.interpreted = Some(reason),
                }
                functions.push(report);
            }
            if entries.is_empty() {
                continue;
            }
            entries.sort();
            let count = entries.len();
            let entries: String = entries.into_iter().map(|(_, entry)| entry).collect();
            let _ = writeln!(
                code,
                "static M{index}: [CompiledFunction; {count}] = [\n{entries}];"
            );
            let _ = writeln!(
                table,
                "CompiledModule {{ length: {}, hash: {:#x}, functions: &M{index} }},",
                input.code.len(),
                crate::session::compiled::text_hash(&input.code),
            );
        }
        table.push_str("];\n");
        (code + &table, functions)
    }

    /// Each function with a body in a module, also the nested functions.
    fn jobs(module: &Module) -> Vec<Job<'_>> {
        let mut jobs = Vec::new();
        let mut variables = BTreeSet::new();
        for (command, _) in &module.declarations {
            if let Command::Statement(statement) = command {
                match &statement.kind {
                    StmtKind::Declare(_, names) => variables.extend(names.iter().map(|(n, _)| *n)),
                    StmtKind::Assign(
                        Assignable {
                            kind: AssignableKind::Name(n),
                            ..
                        },
                        ..,
                    ) => {
                        variables.insert(*n);
                    }
                    _ => {}
                }
            }
        }
        for (command, _) in &module.declarations {
            match command {
                Command::Function {
                    result,
                    name,
                    parameters,
                    keywords,
                    guard,
                    body,
                    ..
                } => add(
                    Job {
                        name: Some(name.into()),
                        result,
                        parameters,
                        keywords,
                        guard,
                        body: body.into(),
                        outer: variables.clone(),
                    },
                    &mut jobs,
                ),
                Command::Statement(s) => nested(Node::Stmt(s), &variables, &mut jobs),
                Command::Expression(e) => nested(Node::Expr(e), &variables, &mut jobs),
                _ => {}
            }
        }
        jobs
    }
    fn add<'a>(job: Job<'a>, jobs: &mut Vec<Job<'a>>) {
        let mut uses = Uses::default();
        let mut roots = Vec::new();
        for parameter in job.parameters {
            uses.add(Node::Pattern(&parameter.pattern));
        }
        for keyword in job.keywords {
            uses.own.insert(keyword.name);
            let presence = crate::session::keyword_presence_name(&keyword.name);
            uses.own.insert(presence.into());
            roots.push(Node::Expr(&keyword.default));
        }
        walk::clauses(job.guard, &mut |node| roots.push(node));
        match job.body {
            emit::Body::Expr(e) => roots.push(Node::Expr(e)),
            emit::Body::Block(s) => roots.push(Node::Stmt(s)),
            emit::Body::Other(_) => {}
        }
        roots.iter().for_each(|node| uses.add(*node));
        let mut outer = job.outer.clone();
        outer.extend(uses.own);
        jobs.push(job);
        for node in roots {
            nested(node, &outer, jobs);
        }
    }
    fn nested<'a>(node: Node<'a>, outer: &BTreeSet<Ident>, jobs: &mut Vec<Job<'a>>) {
        match node {
            Node::Expr(Expr {
                kind:
                    ExprKind::Lambda {
                        result,
                        parameters,
                        keywords,
                        guard,
                        body,
                        ..
                    },
                ..
            }) => add(
                Job {
                    name: None,
                    result,
                    parameters,
                    keywords,
                    guard,
                    body: emit::Body::Block(body),
                    outer: outer.clone(),
                },
                jobs,
            ),
            Node::Stmt(Stmt {
                kind:
                    StmtKind::Function {
                        result,
                        name,
                        parameters,
                        keywords,
                        guard,
                        body,
                        ..
                    },
                ..
            }) => add(
                Job {
                    name: Some(*name),
                    result,
                    parameters,
                    keywords,
                    guard,
                    body: body.into(),
                    outer: outer.clone(),
                },
                jobs,
            ),
            node => walk::children(node, &mut |child| nested(child, outer, jobs)),
        }
    }
}
