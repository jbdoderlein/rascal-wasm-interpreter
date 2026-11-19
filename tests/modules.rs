use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session, WorkspaceEvaluation};
use std::cell::Cell;

const MODULE_SOURCE: &str = "workspace:///Main.rsc";

fn workspace(session: &mut Session, module: &str, code: &str) -> WorkspaceEvaluation {
    session.evaluate_workspace_with_interrupt(
        "repl:///modules",
        code,
        MODULE_SOURCE,
        &[ModuleSource {
            source: MODULE_SOURCE.into(),
            code: module.into(),
        }],
        &|| false,
    )
}
fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected));
}
fn error(result: Evaluation, expected: &str) {
    assert_eq!(
        result.diagnostic.expect("Expected a diagnostic.").kind,
        expected
    );
}
fn repl(session: &mut Session, code: &str) -> Evaluation {
    session.evaluate("repl:///modules", code)
}

#[test]
fn load_reload_and_unchanged_source_preserve_repl_bindings() {
    let mut session = Session::new();
    repl(&mut session, "int unrelated = 40;");
    let module = "module Main public int count = 1; int increment() { count += 1; return count; }";
    let loaded = workspace(&mut session, module, "increment();");
    assert!(loaded.module.unwrap().reloaded);
    value(loaded.result, "2");
    let unchanged = workspace(&mut session, module, "count;");
    assert!(!unchanged.module.unwrap().reloaded);
    value(unchanged.result, "2");
    let replacement = module.replace("count = 1", "count = 8");
    let reloaded = workspace(&mut session, &replacement, "count + unrelated;");
    assert!(reloaded.module.unwrap().reloaded);
    value(reloaded.result, "48");
    value(repl(&mut session, "unrelated;"), "40");
    // REPL declarations shadow module exports.
    repl(&mut session, "int count = 77;");
    value(workspace(&mut session, module, "count;").result, "77");
    value(repl(&mut session, "Main::count;"), "1");
}

#[test]
fn reload_only_runs_initializers_once_and_does_not_evaluate_a_body() {
    let mut session = Session::new();
    let module =
        "module Main import IO; int setup() { println(1); return 3; } public int count = setup();";
    let first = workspace(&mut session, module, "");
    assert!(first.result.diagnostic.is_none(), "{first:?}");
    assert_eq!(first.result.value, None);
    assert_eq!(first.result.output, "1\n");
    let second = workspace(&mut session, module, "");
    assert!(!second.module.unwrap().reloaded);
    assert_eq!(second.result.output, "");
    value(repl(&mut session, "count;"), "3");
}

#[test]
fn failed_parse_and_initialization_block_the_command_and_keep_the_valid_module() {
    let mut session = Session::new();
    repl(&mut session, "int sideEffect = 0;");
    let valid = "module Main int answer() = 42;";
    workspace(&mut session, valid, "");
    for invalid in [
        "module Main int answer() = ;",
        "module Main public int bad = missing;",
        "module Main int good() = 8; public int bad = good() / 0;",
    ] {
        let failed = workspace(&mut session, invalid, "sideEffect += 1;");
        assert!(failed.module.is_none(), "{failed:?}");
        let diagnostic = failed.result.diagnostic.unwrap();
        assert_eq!(diagnostic.location.source, MODULE_SOURCE);
        value(repl(&mut session, "sideEffect;"), "0");
        value(repl(&mut session, "answer();"), "42");
    }
    let unchanged = workspace(&mut session, valid, "answer();");
    assert!(!unchanged.module.unwrap().reloaded);
    value(unchanged.result, "42");
}

#[test]
fn command_failure_after_load_still_reports_the_loaded_module() {
    let mut session = Session::new();
    let result = workspace(
        &mut session,
        "module Main int broken() = missing;",
        "broken();",
    );
    assert!(result.module.unwrap().reloaded);
    let diagnostic = result.result.diagnostic.unwrap();
    assert_eq!(diagnostic.location.source, MODULE_SOURCE);
    assert_eq!(diagnostic.kind, "UndeclaredVariable");
}

#[test]
fn types_functions_and_globals_initialize_in_reference_order() {
    let mut session = Session::new();
    let module = "module Main import List; public Number initial = later(4); public Box box = wrap(initial); public bool recursive = even(8); alias Number = Count; alias Count = int; data Box = wrap(Number number); int later(int x) = head([x + 1]); bool even(int x) = x == 0 ? true : odd(x - 1); bool odd(int x) = x == 0 ? false : even(x - 1);";
    value(
        workspace(&mut session, module, "<initial, box.number, recursive>;").result,
        "<5,5,true>",
    );
}

#[test]
fn visibility_and_qualified_names_follow_the_reference() {
    let mut session = Session::new();
    let module = "module demo::Main int hiddenGlobal = 4; private int hidden() = hiddenGlobal; int exported() = hidden(); public int visible = 9;";
    value(
        workspace(&mut session, module, "demo::Main::exported();").result,
        "4",
    );
    value(repl(&mut session, "demo::Main::visible;"), "9");
    // The pinned JVM permits qualified access to a private function.
    value(repl(&mut session, "demo::Main::hidden();"), "4");
    for code in ["hiddenGlobal;", "hidden();"] {
        error(repl(&mut session, code), "UndeclaredVariable");
    }
}

#[test]
fn private_type_declarations_follow_the_reference_type_store_rules() {
    let mut session = Session::new();
    let module = "module Main private alias Count = Later; private alias Later = int; private alias Pair[&T] = tuple[&T first, &T second]; private data Box[&T] = box(&T item); Count increment(Count n) = n + 1;";
    value(workspace(&mut session, module, "increment(3);").result, "4");
    // The pinned interpreter imports private types and their constructors.
    value(repl(&mut session, "Count n = 3;"), "3");
    value(repl(&mut session, "Pair[int] p = <n, 4>;"), "<3,4>");
    value(repl(&mut session, "Box[int] b = box(p.second);"), "box(4)");
    value(repl(&mut session, "Main::Count q = b.item;"), "4");
    value(
        repl(&mut session, "#Pair[int] == #tuple[int first, int second];"),
        "true",
    );
}

#[test]
fn retained_functions_keep_private_aliases_after_reload() {
    let mut session = Session::new();
    let old = "module Main private alias Count = int; int answer() { Count n = 7; return n; }";
    let retained = workspace(&mut session, old, "int () saved = answer;");
    assert!(retained.result.diagnostic.is_none(), "{retained:?}");
    let new =
        "module Main private alias Count = str; str answer() { Count n = \"new\"; return n; }";
    value(workspace(&mut session, new, "answer();").result, "\"new\"");
    value(repl(&mut session, "saved();"), "7");
    let bad = "module Main private alias Count = Missing; int answer() = 0;";
    error(
        workspace(&mut session, bad, "saved = answer;").result,
        "UndeclaredType",
    );
    value(repl(&mut session, "saved();"), "7");
    value(repl(&mut session, "answer();"), "\"new\"");
}

#[test]
fn module_scope_has_no_access_to_repl_bindings() {
    let mut session = Session::new();
    repl(&mut session, "int external = 20;");
    let result = workspace(
        &mut session,
        "module Main public int copied = external;",
        "external = 0;",
    );
    assert!(result.module.is_none());
    error(result.result, "UndeclaredVariable");
    value(repl(&mut session, "external;"), "20");
}

#[test]
fn reload_removes_functions_constructors_aliases_and_imports() {
    let mut session = Session::new();
    let old = "module Main import List; alias Count = int; data Box = box(int number); int first() = head([3]);";
    value(workspace(&mut session, old, "first();").result, "3");
    let new = "module Main int current() = 8;";
    value(workspace(&mut session, new, "current();").result, "8");
    for code in ["first();", "box(1);", "head([1]);"] {
        error(repl(&mut session, code), "UndeclaredVariable");
    }
    for code in ["Count count = 1;", "Box item;"] {
        error(repl(&mut session, code), "UndeclaredType");
    }
    error(
        workspace(
            &mut session,
            "module Main int current() = head([3]);",
            "current();",
        )
        .result,
        "UndeclaredVariable",
    );
}

#[test]
fn old_closures_retain_their_scope_imports_and_types_after_collection() {
    let mut session = Session::new();
    let old = "module Main import List; alias Count = int; data Box = box(int number); int offset = 10; int helper(int x) = head([x]) + offset; int old() { Count n = helper(2); Box b = box(n); return b.number; }";
    workspace(&mut session, old, "int () retained = old;");
    let new =
        "module Main int offset = 100; int helper(int x) = x + offset; int old() = helper(3);";
    value(workspace(&mut session, new, "old();").result, "103");
    for _ in 0..8 {
        value(repl(&mut session, "retained();"), "12");
        value(repl(&mut session, "old();"), "103");
    }
}

#[test]
fn diagnostics_use_absolute_unicode_offsets_in_the_complete_source() {
    let mut session = Session::new();
    for comment in ["// café λ\n", "/* café λ **/\n"] {
        let module = format!("{comment}module Main\npublic int broken = missing;\n");
        let failed = workspace(&mut session, &module, "");
        let diagnostic = failed.result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "UndeclaredVariable");
        assert_eq!(diagnostic.location.source, MODULE_SOURCE);
        assert_eq!(
            diagnostic.location.offset,
            module[..module.find("missing").unwrap()].chars().count()
        );
        assert_eq!(diagnostic.location.begin.line, 3);
        assert_eq!(diagnostic.location.begin.column, 20);
    }
    let module = "// café λ\nmodule Main\npublic int broken = @;";
    let diagnostic = workspace(&mut session, module, "")
        .result
        .diagnostic
        .unwrap();
    assert_eq!(
        diagnostic.location.offset,
        module[..module.find('@').unwrap()].chars().count()
    );
    assert_eq!(diagnostic.location.begin.line, 3);
}

#[test]
fn interrupted_reload_preserves_module_repl_bindings_and_completed_output() {
    let mut session = Session::new();
    repl(&mut session, "int preserved = 17;");
    let valid = "module Main int answer() = 42;";
    workspace(&mut session, valid, "");
    let polls = Cell::new(0);
    let module = "module Main import IO; int spin() { println(7); while (true) { int local = 0; } return 0; } public int result = spin();";
    // Count parser polls separately. Interrupt only after initialization starts.
    let count = Cell::new(0);
    let mut probe = Session::new();
    let finite =
        "module Main import IO; int spin() { println(7); return 0; } public int result = spin();";
    probe.evaluate_workspace_with_interrupt(
        "repl:///probe",
        "",
        MODULE_SOURCE,
        &[ModuleSource {
            source: MODULE_SOURCE.into(),
            code: finite.into(),
        }],
        &|| {
            count.set(count.get() + 1);
            false
        },
    );
    let failed = session.evaluate_workspace_with_interrupt(
        "repl:///modules",
        "preserved = 0;",
        MODULE_SOURCE,
        &[ModuleSource {
            source: MODULE_SOURCE.into(),
            code: module.into(),
        }],
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > count.get() * 4 + 1000
        },
    );
    assert!(failed.module.is_none());
    assert_eq!(failed.result.output, "7\n");
    error(failed.result, "Interrupted");
    value(repl(&mut session, "preserved;"), "17");
    value(repl(&mut session, "answer();"), "42");
    let immediate = session.evaluate_workspace_with_interrupt(
        "repl:///modules",
        "preserved = 0;",
        MODULE_SOURCE,
        &[ModuleSource {
            source: MODULE_SOURCE.into(),
            code: "module Other".into(),
        }],
        &|| true,
    );
    assert!(immediate.module.is_none());
    error(immediate.result, "Interrupted");
    value(repl(&mut session, "answer();"), "42");
}

#[test]
fn reset_discards_active_module_and_retained_closures() {
    let mut session = Session::new();
    let module = "module Main int answer() = 42;";
    workspace(&mut session, module, "int () retained = answer;");
    session.reset();
    error(repl(&mut session, "answer();"), "UndeclaredVariable");
    error(repl(&mut session, "retained();"), "UndeclaredVariable");
    let loaded = workspace(&mut session, module, "answer();");
    assert!(loaded.module.unwrap().reloaded);
    value(loaded.result, "42");
}

#[test]
fn switching_source_identity_reloads_and_replaces_the_active_module() {
    let mut session = Session::new();
    workspace(&mut session, "module Main int old() = 1;", "");
    let switched = session.evaluate_workspace_with_interrupt(
        "repl:///modules",
        "current();",
        "workspace:///Other.rsc",
        &[ModuleSource {
            source: "workspace:///Other.rsc".into(),
            code: "module Other int current() = 2;".into(),
        }],
        &|| false,
    );
    assert_eq!(switched.module.unwrap().name, "Other");
    value(switched.result, "2");
    error(repl(&mut session, "old();"), "UndeclaredVariable");
}

#[test]
fn unsupported_imports_and_flags_fail_without_executing_the_command() {
    let mut session = Session::new();
    repl(&mut session, "int preserved = 1;");
    for module in [
        "module Main import Missing;",
        "module Main test bool testIt() = true;",
        "module Main int answer() = 1; import List;",
    ] {
        let failed = workspace(&mut session, module, "preserved = 0;");
        assert!(failed.module.is_none(), "{failed:?}");
        assert!(failed.result.diagnostic.is_some(), "{failed:?}");
        value(repl(&mut session, "preserved;"), "1");
    }
}

#[test]
fn repeated_data_declarations_extend_the_same_adt_without_losing_variants() {
    let mut session = Session::new();
    let module = "module Main data Marker; data Marker = marker(); data Marker = other(int number); public Marker initial = marker();";
    value(
        workspace(&mut session, module, "<initial, other(3).number>;").result,
        "<marker(),3>",
    );
    error(
        workspace(
            &mut session,
            "module Main alias Marker = int; data Marker = marker();",
            "",
        )
        .result,
        "RedeclaredType",
    );
}

#[test]
fn workspace_result_serializes_with_a_flattened_evaluation() {
    let mut session = Session::new();
    let result = workspace(&mut session, "module Main int answer() = 42;", "answer();");
    let json = serde_json::to_value(result).unwrap();
    assert_eq!(json["value"], "42");
    assert_eq!(json["module"]["name"], "Main");
    assert_eq!(json["module"]["reloaded"], true);
    assert!(json.get("result").is_none());
}

#[test]
fn importing_the_active_module_is_idempotent_and_keeps_its_globals() {
    let mut session = Session::new();
    let module = "module pkg::MyModule public int count=1; bool id(bool b)=b;";
    value(workspace(&mut session, module, "count=7;").result, "7");
    let imported = workspace(&mut session, module, "import pkg::MyModule;");
    assert!(imported.result.diagnostic.is_none(), "{imported:?}");
    assert!(!imported.module.unwrap().reloaded);
    value(workspace(&mut session, module, "count;").result, "7");
    value(workspace(&mut session, module, "id(true);").result, "true");
    error(
        workspace(&mut session, module, "import Missing;").result,
        "ModuleImport",
    );
}
