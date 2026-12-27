//! The removal of functions keeps the behavior of a program.
use rascal_wasm_interpreter::{
    compile_application, compile_program, ModuleSource, Program, Session,
};
use std::collections::BTreeSet;

fn module(name: &str, code: &str) -> ModuleSource {
    ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    }
}
/// Run `main` with all functions and with the remaining functions.
fn compare(entry: ModuleSource, others: &[ModuleSource]) -> (Program, String) {
    let run = |sources: &[ModuleSource], artifact: Option<&[u8]>| {
        let mut session = Session::new();
        if let Some(artifact) = artifact {
            session.load_prepared_modules(artifact).unwrap();
        }
        let entry = &sources[0].source;
        let result = session
            .evaluate_workspace_with_interrupt("cli:///run", "main();", entry, sources, &|| false)
            .result;
        format!("{}{:?}{:?}", result.output, result.value, result.diagnostic)
    };
    let program = compile_program(entry.clone(), others).unwrap();
    let mut all = vec![entry];
    all.extend_from_slice(others);
    let expected = run(&all, None);
    assert_eq!(run(&program.sources, Some(&program.prepared)), expected);
    (program, expected)
}

#[test]
fn keeps_functions_that_a_program_reaches_indirectly() {
    let (program, output) = compare(
        module(
            "Overloads",
            include_str!("../experiments/compiler/standalone/inputs/Overloads.rsc"),
        ),
        &[module(
            "Base",
            include_str!("../experiments/compiler/standalone/inputs/Base.rsc"),
        )],
    );
    assert!(output.starts_with("[12,9,0]\n[42,210]\n"), "{output}");
    assert!(program.kept < program.total / 2);
    let (program, output) = compare(
        module(
            "Calculator",
            &include_str!("../experiments/compiler/standalone/inputs/Calculator.rsc")
                .replace("list[str] arguments", "list[str] arguments..."),
        ),
        &[],
    );
    assert!(output.contains("(a + 2) * b   = 42"), "{output}");
    assert_eq!((program.kept, program.total), (8, 10));
}

#[test]
fn removes_the_text_of_an_empty_module_and_keeps_its_import() {
    let (program, _) = compare(
        module("Main", "module Main\nimport Unused;\nint main() = 1;"),
        &[module(
            "Unused",
            "module Unused\nint f() = 1;\nint g() = f();",
        )],
    );
    assert_eq!((program.kept, program.total), (1, 3));
    assert_eq!(program.sources[1].code, "module Unused\n");
}

#[test]
fn reports_an_error_in_a_removed_declaration() {
    let code = "module Main\nint main() = 1;\nint f(Missing x) = 1;";
    let interpreted = Session::new()
        .evaluate_workspace_with_interrupt(
            "cli:///run",
            "main();",
            "test:///Main.rsc",
            &[module("Main", code)],
            &|| false,
        )
        .result
        .diagnostic;
    assert!(interpreted.is_some());
    let compiled = compile_program(module("Main", code), &[]).err();
    assert_eq!(
        compiled.map(|error| *error).map(|d| (d.kind, d.location)),
        interpreted.map(|d| (d.kind, d.location))
    );
}

#[test]
fn reports_each_construct_without_a_translation() {
    let text = include_str!("../experiments/compiler/standalone/inputs/rejected/Constructs.rsc");
    let program = compile_program(module("Constructs", text), &[]).unwrap();
    let lines = program.errors.iter().map(|e| e.location.begin.line);
    let reported: BTreeSet<_> = lines.collect();
    let expected: BTreeSet<_> = (1..)
        .zip(text.lines())
        .filter_map(|(at, line)| line.ends_with("// error").then_some(at))
        .collect();
    assert_eq!(reported, expected, "{:?}", program.errors);
}

#[test]
fn searches_a_local_name_that_an_extending_module_declares() {
    let base = "module Base\nint f(int n) { local = n; return local; }";
    let entry = "module Main\nextend Base;\nint local = 1;\nint main() = f(2);";
    // Only a function that finds a name at run time opens a scope here.
    for (entry, searches) in [
        (entry.to_string(), true),
        (entry.replace("local", "other"), false),
    ] {
        let program = compile_program(module("Main", &entry), &[module("Base", base)]).unwrap();
        assert!(program.errors.is_empty(), "{:?}", program.errors);
        assert_eq!(program.code.contains("e.enter()"), searches, "{entry}");
    }
}

#[test]
fn makes_the_entry_module_of_an_application() {
    let code = "module App
import Other;
int number() = 1;
Content main() = page(\"main\");";
    // `main` of an imported module does not replace `main` of the module.
    let other = "module Other
extend Content;
int main() = 1;
Content page(str text) = content(plain(text));";
    let compile = |expression: &str| {
        compile_application(module("App", code), &[module("Other", other)], expression)
    };
    // The expression has the imports of the module, and it can call the `main` of the module.
    for expression in ["main()", " page(\"a\") ; ", "page(\n  \"b\")"] {
        let program = compile(expression).unwrap();
        assert!(program.errors.is_empty(), "{:?}", program.errors);
        assert!(!program.image.is_empty());
        let imported = program.application.unwrap().contains("import \\Other;");
        assert_eq!(imported, expression != "main()");
    }
    let error = |expression: &str| {
        let errors = match compile(expression) {
            Ok(program) => program.errors,
            Err(error) => vec![*error],
        };
        let [error] = &errors[..] else {
            panic!("{expression}: {errors:?}")
        };
        let at = &error.location;
        assert_eq!(at.source, "application:///expression");
        format!("{}:{} {}", at.begin.line, at.begin.column, error.message)
    };
    assert_eq!(
        error("page(\n  text())"),
        "2:2 Name \"text\" is not declared in this scope."
    );
    assert_eq!(
        error("number()"),
        "1:0 The application must be a Content value, but number gives int."
    );
    assert_eq!(
        error("int x = 1"),
        "1:0 The application must be one expression."
    );
    assert!(error("main(").starts_with("1:5 "));
}
