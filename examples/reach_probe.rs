//! Compare each library module before and after the removal of functions.
//! See experiments/compiler/standalone/README.md.
//!
//! For each module with nullary tests, make a program that calls one half of them. Run the
//! program with all functions, and with the functions that `compile_program` keeps.
//! The evaluator interprets both. Thus a difference is an error in the analysis.
use rascal_wasm_interpreter::{compile_program, ModuleSource, Session};
use std::{env, fs, path::Path};

fn collect(directory: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, found);
        } else if path.extension().is_some_and(|e| e == "rsc") {
            found.push(path);
        }
    }
}
fn run(sources: &[ModuleSource], prepared: Option<&[u8]>) -> (String, String) {
    let mut session = Session::new();
    if let Some(artifact) = prepared {
        session.load_prepared_modules(artifact).unwrap();
    }
    let result = session
        .evaluate_workspace_with_interrupt(
            "cli:///run",
            "Main::main();",
            "test:///Main.rsc",
            sources,
            &|| false,
        )
        .result;
    let error = result.diagnostic.map(|error| {
        let at = error.location;
        format!(
            "{} {} {}:{}",
            error.kind, error.message, at.source, at.offset
        )
    });
    (result.output, error.unwrap_or_default())
}
fn main() {
    let root = env::args().nth(1).expect("Usage: reach_probe stdlib");
    let mut paths = Vec::new();
    collect(Path::new(&root), &mut paths);
    paths.sort();
    let (mut programs, mut calls, mut kept, mut total, mut different, mut rejected, mut complete) =
        (0, 0, 0, 0, 0, 0, 0);
    for path in paths {
        let name = path.strip_prefix(&root).unwrap().with_extension("");
        let parts: Vec<_> = name
            .iter()
            .map(|p| format!("\\{}", p.to_str().unwrap()))
            .collect();
        let name = parts.join("::");
        let text = fs::read_to_string(&path).unwrap();
        let tests: Vec<_> = text
            .split("test bool ")
            .skip(1)
            .filter_map(|rest| rest.split_once("()"))
            .map(|(test, _)| test.trim_start_matches('\\'))
            .filter(|test| test.chars().all(|c| c.is_alphanumeric() || c == '_'))
            .step_by(2)
            .collect();
        if tests.is_empty() {
            continue;
        }
        let mut code = format!("module Main\nimport {name};\nimport IO;\nvoid main() {{\n");
        for test in &tests {
            code += &format!(
                "  try println(\"{test} <{name}::\\{test}()>\"); catch e: println(\"{test} <e>\");\n"
            );
        }
        code += "}\n";
        let entry = ModuleSource {
            source: "test:///Main.rsc".into(),
            code,
        };
        let program = match compile_program(entry.clone(), &[]) {
            Ok(program) => program,
            Err(error) => {
                rejected += 1;
                println!("rejected {name}: {} {}", error.kind, error.message);
                continue;
            }
        };
        let expected = run(&[entry], None);
        let actual = run(&program.sources, Some(&program.prepared));
        programs += 1;
        calls += tests.len();
        kept += program.kept;
        total += program.total;
        let mut functions = program.functions.iter().filter(|f| f.module != "Main");
        complete += usize::from(functions.all(|f| f.interpreted.is_none() && f.parts.is_empty()));
        if expected != actual {
            different += 1;
            println!("different {name}: {} of {}", program.kept, program.total);
            for (a, b) in expected
                .0
                .lines()
                .zip(actual.0.lines())
                .filter(|(a, b)| a != b)
            {
                println!("  - {a}\n  + {b}");
            }
            println!("  - {}\n  + {}", expected.1, actual.1);
        }
    }
    println!(
        "programs: {programs}, calls: {calls}, declarations: {kept} of {total} stay, different: {different}, rejected: {rejected}, without interpreted parts: {complete}"
    );
}
