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
        pub parts: Vec<(usize, String)>,
        #[serde(skip)]
        pub(super) absent: [Vec<Ident>; 2],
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
        let (code, functions) = generate(&modules, false);
        CompiledCode {
            code,
            functions,
            rejected,
        }
    }

    /// `standalone`: also report and compile the code outside functions that the evaluator
    /// runs in the interpreter.
    pub(super) fn generate(
        modules: &[(ModuleSource, Module)],
        standalone: bool,
    ) -> (String, Vec<FunctionReport>) {
        let mut code = String::new();
        let mut table = String::from("pub(crate) static MODULES: &[CompiledModule] = &[\n");
        let mut functions = Vec::new();
        for (index, (input, module)) in modules.iter().enumerate() {
            let source = crate::Source::new(&input.source, &input.code);
            let mut entries = Vec::new();
            for (at, job) in jobs(module, standalone).into_iter().enumerate() {
                let mut report = FunctionReport {
                    module: module.name.clone(),
                    name: job.name.map_or("<closure>".into(), |name| name.to_string()),
                    offset: job.body.span().start,
                    interpreted: None,
                    parts: Vec::new(),
                    absent: Default::default(),
                };
                let name = format!("f{index}_{at}");
                match emit::function(&source, &job, &name, standalone) {
                    Ok(compiled) => {
                        let _ = writeln!(
                            code,
                            "// {} {}\n{}",
                            module.name, report.name, compiled.code
                        );
                        let span = job.body.span();
                        entries.push(((span.start, span.end), compiled.entry));
                        report.parts = compiled.parts;
                        report.absent = compiled.absent;
                    }
                    Err(reason) => report.interpreted = Some(reason),
                }
                if standalone {
                    job.nodes(&mut |node| interpolated(node, &mut report.parts));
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

    /// The matcher of the evaluator computes the expressions in a string pattern.
    fn interpolated(node: Node, parts: &mut Vec<(usize, String)>) {
        if let Node::Pattern(pattern) = node {
            if let PatternKind::Literal(e) = &pattern.kind {
                if let ExprKind::Interpolated(_) = e.kind {
                    parts.push((pattern.span.start, "an interpolated pattern".into()));
                }
            }
        }
        walk::children(node, &mut |child| interpolated(child, parts));
    }
    /// The code that the compiler translates in one module.
    struct Jobs<'a> {
        jobs: Vec<Job<'a>>,
        /// Include the initial values.
        standalone: bool,
    }
    impl<'a> Jobs<'a> {
        /// Add the code for the initial value of a variable or a keyword parameter.
        fn initial(&mut self, name: Ident, value: &'a Expr, outer: &BTreeSet<Ident>) {
            if self.standalone {
                self.jobs.push(Job {
                    name: Some(name),
                    result: &Type::Value,
                    parameters: &[],
                    keywords: &[],
                    guard: &[],
                    body: emit::Body::Expr(value),
                    outer: outer.clone(),
                    initial: true,
                });
            }
        }
        fn memo_configuration(
            &mut self,
            name: Ident,
            body: &'a FunctionBody,
            outer: &BTreeSet<Ident>,
        ) {
            if let FunctionBody::Memoized {
                configuration: Some(value),
                ..
            } = body
            {
                self.initial(name, value, outer);
            }
        }
    }
    /// Each function with a body in a module, also the nested functions.
    fn jobs(module: &Module, standalone: bool) -> Vec<Job<'_>> {
        let mut jobs = Jobs {
            jobs: Vec::new(),
            standalone,
        };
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
                } => {
                    jobs.memo_configuration(name.into(), body, &variables);
                    let job = Job {
                        name: Some(name.into()),
                        result,
                        parameters,
                        keywords,
                        guard,
                        body: body.into(),
                        outer: variables.clone(),
                        initial: false,
                    };
                    add(job, &mut jobs);
                }
                Command::Statement(s) => {
                    if let StmtKind::Declare(_, declarations) = &s.kind {
                        for (name, value) in declarations {
                            if let Some(value) = value {
                                jobs.initial(*name, value, &variables);
                            }
                        }
                    }
                    nested(Node::Stmt(s), &variables, &mut jobs);
                }
                Command::Data {
                    keywords,
                    constructors,
                    ..
                } => {
                    let mut outer = variables.clone();
                    outer.extend(keywords.iter().map(|k| k.name));
                    let fields = constructors.iter().flat_map(|(_, fields)| fields);
                    outer.extend(fields.map(|field| Ident::from(&field.name)));
                    let common = keywords.iter().map(|k| (k.name, &k.default));
                    let fields = constructors.iter().flat_map(|(_, fields)| fields);
                    let fields =
                        fields.filter_map(|f| Some(((&f.name).into(), f.default.as_ref()?)));
                    for (name, value) in common.chain(fields) {
                        jobs.initial(name, value, &outer);
                        nested(Node::Expr(value), &outer, &mut jobs);
                    }
                }
                Command::Expression(e) => nested(Node::Expr(e), &variables, &mut jobs),
                _ => {}
            }
        }
        jobs.jobs
    }
    fn add<'a>(job: Job<'a>, jobs: &mut Jobs<'a>) {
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
        for keyword in job.keywords {
            jobs.initial(keyword.name, &keyword.default, &outer);
        }
        jobs.jobs.push(job);
        for node in roots {
            nested(node, &outer, jobs);
        }
    }
    fn nested<'a>(node: Node<'a>, outer: &BTreeSet<Ident>, jobs: &mut Jobs<'a>) {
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
                    initial: false,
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
            }) => {
                jobs.memo_configuration(*name, body, outer);
                let job = Job {
                    name: Some(*name),
                    result,
                    parameters,
                    keywords,
                    guard,
                    body: body.into(),
                    outer: outer.clone(),
                    initial: false,
                };
                add(job, jobs);
            }
            node => walk::children(node, &mut |child| nested(child, outer, jobs)),
        }
    }
}
