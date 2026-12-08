use rascal_wasm_interpreter::{ModuleSource, Session, WorkspaceEvaluation};

fn sources(modules: &[(&str, &str)]) -> Vec<ModuleSource> {
    modules
        .iter()
        .map(|(name, code)| ModuleSource {
            source: format!("workspace:///{name}.rsc"),
            code: (*code).into(),
        })
        .collect()
}
fn run(session: &mut Session, modules: &[ModuleSource], code: &str) -> WorkspaceEvaluation {
    session.evaluate_workspace_with_interrupt(
        "test:///dependency-command",
        code,
        "workspace:///Main.rsc",
        modules,
        &|| false,
    )
}
fn value(result: WorkspaceEvaluation, expected: &str) {
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref().unwrap_or("void"), expected);
}

#[test]
fn diamond_initializes_once_and_imports_do_not_reexport_functions() {
    let modules=sources(&[
        ("Main","module Main import Left; import Right; int answer()=left()+right();"),
        ("Leaf","module Leaf import IO; public int n=setup(); int setup(){println(\"leaf\");return 3;} int leaf()=n;"),
        ("Left","module Left import Leaf; int left()=leaf();"),
        ("Right","module Right import Leaf; int right()=leaf();"),
        ("Unused","module Unused int broken = ;"),
    ]);
    let mut session = Session::new();
    let loaded = run(&mut session, &modules, "answer();");
    assert!(loaded.result.diagnostic.is_none(), "{loaded:?}");
    assert_eq!(loaded.result.output, "leaf\n");
    value(loaded, "6");
    let unchanged = run(&mut session, &modules, "answer();");
    assert!(!unchanged.module.as_ref().unwrap().reloaded);
    assert_eq!(unchanged.result.output, "");
    value(unchanged, "6");
    assert_eq!(
        run(&mut session, &modules, "leaf();")
            .result
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
    assert_eq!(
        run(&mut session, &modules, "Leaf::leaf();")
            .result
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredModule"
    );
}

#[test]
fn dependency_reload_is_atomic_and_old_callbacks_keep_their_group() {
    let mut modules = sources(&[
        (
            "Main",
            "module Main import Dependency; int answer()=next();",
        ),
        (
            "Dependency",
            "module Dependency int n=1; int next(){n+=1;return n;}",
        ),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &modules, "int unrelated=40;"), "40");
    let retained = run(&mut session, &modules, "old=answer;");
    assert!(retained.result.diagnostic.is_none(), "{retained:?}");
    value(run(&mut session, &modules, "answer();"), "2");
    modules[1].code = modules[1].code.replace("n=1", "n=10");
    value(run(&mut session, &modules, "answer()+unrelated;"), "51");
    value(run(&mut session, &modules, "old();"), "3");
    modules[1].code = "module Dependency public int bad=missing; int next()=99;".into();
    let failed = run(&mut session, &modules, "unrelated=0;");
    assert!(failed.module.is_none());
    let diagnostic = failed.result.diagnostic.unwrap();
    assert_eq!(diagnostic.location.source, modules[1].source);
    assert_eq!(diagnostic.kind, "UndeclaredVariable");
    assert_eq!(
        session
            .evaluate("test:///after-failure", "unrelated;")
            .value
            .as_deref(),
        Some("40")
    );
    assert_eq!(
        session
            .evaluate("test:///after-failure", "answer();")
            .value
            .as_deref(),
        Some("12")
    );
    assert_eq!(
        session
            .evaluate("test:///after-failure", "old();")
            .value
            .as_deref(),
        Some("4")
    );
}

#[test]
fn cyclic_imports_and_shared_datatype_extensions_work() {
    let modules=sources(&[
        ("Main","module Main import A; import B; bool check()=a(2)==2 && accept(inc()) && accept(dec());"),
        ("Base","module Base data Msg; bool accept(Msg m)=true;"),
        ("A","module A import B; import Base; data Msg=inc(); int a(int n)=n==0 ? 0 : b(n-1)+1;"),
        ("B","module B import A; import Base; data Msg=dec(); int b(int n)=n==0 ? 0 : a(n-1)+1;"),
    ]);
    // Main needs a direct import of Base for its function.
    let mut modules = modules;
    modules[0].code = modules[0]
        .code
        .replace("import A;", "import Base; import A;");
    let mut session = Session::new();
    value(run(&mut session, &modules, "check();"), "true");
}

#[test]
fn missing_and_duplicate_modules_fail_at_the_import() {
    let mut session = Session::new();
    let mut modules = sources(&[("Main", "module Main import Missing; int answer()=1;")]);
    let missing = run(&mut session, &modules, "answer();");
    let d = missing.result.diagnostic.unwrap();
    assert_eq!(d.kind, "ModuleImport");
    assert_eq!(d.location.source, modules[0].source);
    modules.extend(sources(&[
        ("First", "module Missing int answer()=1;"),
        ("Second", "module Missing int answer()=2;"),
    ]));
    assert_eq!(
        run(&mut session, &modules, "answer();")
            .result
            .diagnostic
            .unwrap()
            .kind,
        "ModuleImport"
    );
}

#[test]
fn repl_import_loads_an_open_module_outside_the_active_import_graph() {
    let modules = sources(&[
        ("Main", "module Main int mainValue()=1;"),
        ("Other", "module Other int otherValue()=2; data Remote=remote(int n); alias Ns=list[int]; type[Remote] kind()=#Remote;"),
    ]);
    let mut session = Session::new();
    let loaded = run(&mut session, &modules, "import Other;");
    assert!(loaded.result.diagnostic.is_none(), "{loaded:?}");
    value(
        run(&mut session, &modules, "mainValue()+otherValue();"),
        "3",
    );
    value(
        run(&mut session, &modules, "Remote item=remote(7);"),
        "remote(7)",
    );
    value(
        run(&mut session, &modules, "#Remote==Other::kind();"),
        "true",
    );
    value(run(&mut session, &modules, "Ns ns=[1,2];"), "[1,2]");
    value(
        run(&mut session, &modules, "data Remote=extra(str text);"),
        "void",
    );
    value(run(&mut session, &modules, "extra(\"x\").text;"), "\"x\"");
}

#[test]
fn interruption_during_dependency_initialization_keeps_the_published_group() {
    use std::cell::Cell;
    let mut session = Session::new();
    let mut modules = sources(&[
        (
            "Main",
            "module Main import Dependency; int answer()=number();",
        ),
        ("Dependency", "module Dependency int number()=7;"),
    ]);
    value(run(&mut session, &modules, "int preserved=40;"), "40");
    modules[1].code="module Dependency import IO; int initialize(){println(\"begin\");int n=0;while(true){n+=1;}return 1;} public int initialized=initialize(); int number()=99;".into();
    let checks = Cell::new(0usize);
    let result = session.evaluate_workspace_with_interrupt(
        "test:///interrupted-graph",
        "preserved=0;",
        "workspace:///Main.rsc",
        &modules,
        &|| {
            checks.set(checks.get() + 1);
            checks.get() > 100_000
        },
    );
    assert!(result.module.is_none());
    assert_eq!(
        result.result.diagnostic.as_ref().unwrap().kind,
        "Interrupted",
        "{result:?}"
    );
    assert_eq!(result.result.output, "begin\n");
    assert_eq!(
        session
            .evaluate("test:///recover", "answer()+preserved;")
            .value
            .as_deref(),
        Some("47")
    );
}

#[test]
fn imported_functions_use_the_reference_order() {
    let modules = sources(&[
        (
            "Main",
            "module Main import A; import B; int answer()=same(1);",
        ),
        ("A", "module A int same(int n)=1;"),
        ("B", "module B int same(int n)=2;"),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &modules, "answer();"), "1");
}

#[test]
fn cyclic_imports_use_early_local_aliases_and_defer_imported_types() {
    let modules = sources(&[
        (
            "Main",
            "module Main import CycleA; tuple[int,str] result() = <answer(),title()>;",
        ),
        ("Base", "module Base alias Element = int;"),
        (
            "CycleA",
            r#"module CycleA
extend Base;
import CycleB;
alias Items[&T <: Element] = list[&T];
alias Numbers = Items[int];
alias Late = Foreign;
Late title() = "cycle";
int answer() = first([7]);
"#,
        ),
        (
            "CycleB",
            r#"module CycleB
import CycleA;
alias Foreign = str;
int first(CycleA::Numbers xs) = xs[0];
"#,
        ),
    ]);
    value(
        run(&mut Session::new(), &modules, "result();"),
        r#"<7,"cycle">"#,
    );
}
