//! Make a program that contains only the functions that its `main` function can use.
//!
//! The evaluator finds a function only by a name in the syntax tree (`Scopes::lookup`).
//! It has no operation that makes a name from a string value. Thus a function is not
//! necessary if its name does not occur in a retained declaration. The analysis does not
//! resolve names: one occurrence keeps each function with that name in each module. This
//! includes overloads, `extend`, function values, defaults, and interpreted parts.
//!
//! Data, alias, syntax, and variable declarations always stay. They change types, grammars,
//! and the state of the program without a use of their name.
use super::output::{generate, FunctionReport, Searched};
use super::walk::{self, Node};
use crate::application;
use crate::command::{Command, CommandParser, ExprKind, Module, Stmt, StmtKind};
use crate::{Diagnostic, ModuleSource, Session};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The input for the build of one executable.
pub struct Program {
    /// The file for the build variable `RASCAL_COMPILED`.
    pub code: String,
    /// The compiled and interpreted functions that stay.
    pub functions: Vec<FunctionReport>,
    /// The constructs without a translation. An executable has no evaluator, so a program
    /// with errors has no executable.
    pub errors: Vec<Diagnostic>,
    /// The declarations for `Program::new` of the executable.
    pub image: Vec<u8>,
    /// The entry module of an application. The executable gets it with the image.
    pub application: Option<String>,
    /// The lines of the file for the build variable `RASCAL_LIBRARY`.
    pub library: BTreeSet<String>,
    /// The remaining module texts and their syntax trees for the interpreter. The tests compare
    /// them with the complete modules. The first text is the entry module.
    pub sources: Vec<ModuleSource>,
    pub prepared: Vec<u8>,
    /// The number of function declarations before and after the removal.
    pub total: usize,
    pub kept: usize,
}

/// Compile the entry module and the modules that it imports. `others` supplies the modules
/// that are not in the standard library.
pub fn compile_program(
    entry: ModuleSource,
    others: &[ModuleSource],
) -> Result<Program, Box<Diagnostic>> {
    compile(&CommandParser::new(), entry, others, "main")
}

/// Compile the application that `expression` makes in the context of `module`. The entry
/// module is `application::text`. An error in the expression has the source
/// `application::SOURCE` and its position in the expression.
pub fn compile_application(
    module: ModuleSource,
    others: &[ModuleSource],
    expression: &str,
) -> Result<Program, Box<Diagnostic>> {
    let parser = CommandParser::new();
    let expression = application::normalize(expression);
    let command = parser.parse(application::SOURCE, &format!("{expression};"), &|| false)?;
    let Command::Statement(Stmt {
        kind: StmtKind::Expr(call),
        ..
    }) = &command
    else {
        return Err(Box::new(Diagnostic::at(
            &crate::Source::new(application::SOURCE, expression),
            crate::Span { start: 0, end: 0 },
            "InvalidApplication",
            "The application must be one expression.",
        )));
    };
    let modules = closure(&parser, module.clone(), others)?;
    let name = parser.module_header(&module.source, &module.code, &|| false);
    let mut imports = vec![name.expect("The module is correct.")];
    // The interpreter evaluates the expression in the scope of the module. Thus it also finds
    // names that the module imports, but a declaration of the module comes first. Only an
    // expression with a name that the module does not declare needs the same imports.
    let declared = functions(&modules);
    let mut complete = true;
    walk::nodes(Node::Expr(call), &mut |node| {
        if let Node::Expr(e) = node {
            complete &=
                !matches!(e.kind, ExprKind::Name(name) if !declared.contains(name.as_str()));
        }
    });
    if !complete {
        for (command, _) in &modules[0].1.declarations {
            if let Command::Import(name, _) | Command::Extend(name, _) = command {
                if !imports.contains(name) {
                    imports.push(name.clone());
                }
            }
        }
    }
    if !imports.iter().any(|name| name == "Content") {
        imports.push("Content".into()); // The entry module declares a Content value.
    }
    let text = application::text(&imports, expression);
    let entry = ModuleSource {
        source: application::SOURCE.into(),
        code: text.clone(),
    };
    let mut others = others.to_vec();
    others.push(module);
    let relocate = |mut error: Diagnostic| {
        application::relocate(&mut error, &text, application::SOURCE);
        error
    };
    let program = compile(&parser, entry, &others, application::FUNCTION);
    let mut program = program.map_err(|error| Box::new(relocate(*error)))?;
    program.errors = program.errors.into_iter().map(relocate).collect();
    program.application = Some(text);
    Ok(program)
}

/// The functions of the first module and of the modules that it extends.
fn functions(modules: &[(ModuleSource, Module)]) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    let mut extended = vec![&*modules[0].1.name];
    let mut at = 0;
    while at < extended.len() {
        let module = modules.iter().find(|(_, m)| m.name == extended[at]);
        for (command, _) in module.iter().flat_map(|(_, m)| &m.declarations) {
            match command {
                Command::Function { name, .. } => {
                    found.insert(&**name);
                }
                Command::Extend(name, _) if !extended.contains(&&**name) => extended.push(name),
                _ => {}
            }
        }
        at += 1;
    }
    found
}

/// `main`: the function of the entry module that the program calls.
fn compile(
    parser: &CommandParser,
    entry: ModuleSource,
    others: &[ModuleSource],
    main: &str,
) -> Result<Program, Box<Diagnostic>> {
    let mut modules = closure(parser, entry, others)?;
    let entry = modules[0].1.name.clone();
    let total = count(&modules);
    let words = reach(&modules, main);
    let full = declarations(&modules);
    for (source, module) in &mut modules {
        module.declarations.retain(|(command, _)| match command {
            Command::Function { name, .. } => words.contains(name),
            _ => true,
        });
        // An import must keep its module name, because the import order selects between
        // overloads. Only a module without declarations can lose its text.
        let empty = module
            .declarations
            .iter()
            .all(|(c, _)| matches!(c, Command::Import(..) | Command::Extend(..)));
        if empty && module.name != entry {
            source.code = format!("module {}\n", module.name);
        }
    }
    // A removed declaration must not hide an error that the interpreter reports.
    let empty = declarations(&modules);
    let (error, mut session) = load(&empty);
    if let (Some(hidden), None) = (load(&full).0, &error) {
        return Err(Box::new(hidden));
    }
    let error = error.or_else(|| {
        let application = main == application::FUNCTION;
        application.then(|| session.check_application(&modules[0]))?
    });
    let kept = count(&modules);
    // A module that extends another module can declare a name that a function of the other
    // module uses for a local variable. The function then finds this name at run time.
    let mut searched = Searched::new();
    let (mut code, functions, constants) = loop {
        let generated = generate(&modules, true, &searched);
        let mut complete = true;
        for function in generated.1.iter().filter(|_| error.is_none()) {
            for (_, name) in session.name_conflicts(&function.module, &function.absent) {
                let key = (function.module.clone(), function.offset);
                complete &= !searched.entry(key).or_default().insert(name);
            }
        }
        if complete {
            break generated;
        }
    };
    let errors = match error {
        Some(error) => vec![error],
        None => untranslated(&modules, &functions, &session),
    };
    let mut image = Vec::new();
    if errors.is_empty() {
        let rascal =
            modules.iter().any(|(_, m)| m.bootstrap_parser) || words.contains("ParseModule");
        let natives;
        (image, natives) = session.into_image(&modules, &empty.0, constants, rascal)?;
        let natives: String = natives
            .iter()
            .map(|native| match format!("{native:?}").strip_suffix(')') {
                Some(text) => {
                    let (group, operation) = text.split_once('(').unwrap();
                    format!("NativeBinding::{group}(native::{group}::{operation}), ")
                }
                None => format!("NativeBinding::{native:?}, "),
            })
            .collect();
        code += &format!("pub(crate) static NATIVES: &[NativeBinding] = &[{natives}];\n");
    }
    Ok(Program {
        code,
        functions,
        errors,
        image,
        application: None,
        library: Session::module_library_functions(modules.iter().map(|(_, m)| m)),
        prepared: artifact(&modules),
        sources: modules.into_iter().map(|(source, _)| source).collect(),
        total,
        kept,
    })
}

/// Each construct in the retained declarations that only the evaluator can run.
fn untranslated(
    modules: &[(ModuleSource, Module)],
    functions: &[FunctionReport],
    session: &Session,
) -> Vec<Diagnostic> {
    let sources: HashMap<_, _> = modules
        .iter()
        .map(|(source, module)| {
            (
                &*module.name,
                crate::Source::new(&source.source, &source.code),
            )
        })
        .collect();
    let mut found = BTreeSet::new();
    for function in functions {
        // The runtime implements a function without a body.
        let whole = function.interpreted.iter().filter(|r| *r != "native body");
        let whole = whole.map(|reason| (function.offset, reason.clone()));
        let conflict = session.name_conflicts(&function.module, &function.absent);
        let conflict = conflict.into_iter().map(|(module, name)| {
            let reason = format!("the name {name} also has a declaration in module {module}");
            (function.offset, reason)
        });
        for (offset, reason) in whole.chain(function.parts.iter().cloned()).chain(conflict) {
            found.insert((&*function.module, offset, &*function.name, reason));
        }
    }
    let at = |(module, offset, name, reason): (&str, _, _, _)| {
        let span = crate::Span {
            start: offset,
            end: offset,
        };
        let message = format!("The compiler cannot translate {name}: {reason}.");
        Diagnostic::at(&sources[module], span, "NotTranslated", message)
    };
    found.into_iter().map(at).collect()
}

fn count(modules: &[(ModuleSource, Module)]) -> usize {
    let commands = modules.iter().flat_map(|(_, module)| &module.declarations);
    commands
        .filter(|(command, _)| matches!(command, Command::Function { .. }))
        .count()
}

fn library_source(name: &str) -> Option<ModuleSource> {
    Some(ModuleSource {
        source: format!("stdlib:///{}.rsc", name.replace("::", "/")),
        code: crate::standard_library::source(name)?.into(),
    })
}

/// Parse the entry module and the modules that it needs.
fn closure(
    parser: &CommandParser,
    entry: ModuleSource,
    others: &[ModuleSource],
) -> Result<Vec<(ModuleSource, Module)>, Box<Diagnostic>> {
    let supplied: HashMap<_, _> = others
        .iter()
        .filter_map(|s| Some((parser.module_header(&s.source, &s.code, &|| false)?, s)))
        .collect();
    let module = parser.parse_module(&entry.source, &entry.code, &|| false)?;
    let mut seen = BTreeSet::from([module.name.clone()]);
    let mut modules = vec![(entry, module)];
    let mut at = 0;
    while at < modules.len() {
        let (origin, module) = &modules[at];
        let origin = crate::Source::new(&origin.source, &origin.code);
        let mut found = Vec::new();
        for (command, _) in &module.declarations {
            let (Command::Import(name, span) | Command::Extend(name, span)) = command else {
                continue;
            };
            if !seen.insert(name.clone()) || built_in(name) {
                continue;
            }
            let source = supplied
                .get(name)
                .map(|source| (*source).clone())
                .or_else(|| library_source(name))
                .ok_or_else(|| {
                    Diagnostic::at(
                        &origin,
                        *span,
                        "ModuleImport",
                        format!("Module {name:?} has no supplied source."),
                    )
                })?;
            let module = parser.parse_module(&source.source, &source.code, &|| false)?;
            found.push((source, module));
        }
        modules.extend(found);
        at += 1;
    }
    Ok(modules)
}

/// The runtime implements some modules in Rust. It does not parse a source for them.
fn built_in(name: &str) -> bool {
    let input = |source: &str, code: String| ModuleSource {
        source: source.into(),
        code,
    };
    let sources = [
        input("probe:///a", format!("module Probe\nimport {name};\n")),
        input("probe:///b", format!("module {name}\n?")),
    ];
    let result = Session::new().prepare_workspace_with_interrupt(
        "probe:///c",
        "",
        "probe:///a",
        &sources,
        &BTreeMap::new(),
        &|| false,
    );
    result.diagnostic.is_none()
}

/// The names that the retained declarations contain. The runtime calls `main`.
fn reach(modules: &[(ModuleSource, Module)], main: &str) -> BTreeSet<String> {
    let mut functions: HashMap<&str, Vec<&Command>> = HashMap::new();
    let mut reached = BTreeSet::new();
    let mut pending = BTreeSet::from([main.to_string()]);
    for schema in crate::reification::schemas().values() {
        pending.extend(schema.constructors.keys().cloned());
    }
    for (command, _) in modules.iter().flat_map(|(_, m)| &m.declarations) {
        match command {
            Command::Function { name, .. } => functions.entry(name).or_default().push(command),
            // A value that a parser or a reader makes can call a function with the name of
            // its constructor. The words of a data or syntax declaration contain that name.
            command => words(command, &mut pending),
        }
    }
    while let Some(word) = pending.pop_first() {
        for function in functions.remove(word.as_str()).unwrap_or_default() {
            words(function, &mut pending);
        }
        reached.insert(word);
        pending.retain(|word| !reached.contains(word));
    }
    reached
}

/// Collect each word in the strings of a syntax tree, but not in the text of a literal.
fn words(command: &Command, found: &mut BTreeSet<String>) {
    fn walk(value: &serde_json::Value, found: &mut BTreeSet<String>) {
        use serde_json::Value::*;
        match value {
            String(text) => {
                let word = |c: char| c.is_alphanumeric() || c == '_';
                for part in text.split(|c| !word(c) && c != '-') {
                    found.insert(part.into());
                    found.extend(part.split('-').map(Into::into));
                }
            }
            Array(items) => items.iter().for_each(|item| walk(item, found)),
            Object(fields) => fields
                .iter()
                .filter(|(key, _)| !matches!(key.as_str(), "String" | "Text"))
                .for_each(|(_, item)| walk(item, found)),
            Null | Bool(_) | Number(_) => {}
        }
    }
    let text = serde_json::to_string(command).expect("A syntax tree can be encoded as JSON.");
    walk(&serde_json::from_str(&text).unwrap(), found);
}

/// The modules without the initial values of variables.
fn declarations(modules: &[(ModuleSource, Module)]) -> (Vec<ModuleSource>, Vec<u8>) {
    let modules: Vec<_> = modules
        .iter()
        .cloned()
        .map(|(source, mut module)| {
            for (command, _) in &mut module.declarations {
                if let Command::Statement(Stmt {
                    kind: StmtKind::Declare(_, variables),
                    ..
                }) = command
                {
                    variables.iter_mut().for_each(|(_, value)| *value = None);
                }
            }
            (source, module)
        })
        .collect();
    let artifact = artifact(&modules);
    (modules.into_iter().map(|(s, _)| s).collect(), artifact)
}
fn load((sources, artifact): &(Vec<ModuleSource>, Vec<u8>)) -> (Option<Diagnostic>, Session) {
    let mut session = Session::new();
    session.load_prepared_modules(artifact).unwrap();
    let entry = &sources[0].source;
    let result =
        session.evaluate_workspace_with_interrupt("compile:///load", "", entry, sources, &|| false);
    (result.result.diagnostic, session)
}

/// Write the format that `PreparedSources::read` reads.
fn artifact(modules: &[(ModuleSource, Module)]) -> Vec<u8> {
    use flate2::{write::GzEncoder, Compression};
    use md5::{Digest, Md5};
    use std::io::Write;
    #[derive(serde::Serialize)]
    struct Record<'a> {
        hash: [u8; 16],
        module: &'a Module,
    }
    let records: BTreeMap<_, _> = modules
        .iter()
        .map(|(source, module)| {
            let hash = Md5::digest(&source.code).into();
            (&source.source, Record { hash, module })
        })
        .collect();
    let mut output = GzEncoder::new(Vec::new(), Compression::best());
    writeln!(output, env!("CARGO_PKG_VERSION")).unwrap();
    serde_json::to_writer(&mut output, &records).unwrap();
    output.finish().unwrap()
}
