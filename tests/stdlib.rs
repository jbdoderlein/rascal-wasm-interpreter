use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

fn run(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///stdlib", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}
fn error(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///stdlib", code);
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, expected, "{code}");
    assert_eq!(diagnostic.location.source, "test:///stdlib");
    assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
}

#[test]
fn collection_and_source_is_empty_overloads_match_the_pinned_jvm() {
    let source = "test:///Mixed.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: r#"module Mixed
import List;
import Map;
import Set;
import String;
data Model = absent() | present();
bool isEmpty(absent()) = true;
default bool isEmpty(Model _) = false;
tuple[bool,bool,bool,bool,bool,bool] mixed()
    = <isEmpty([]),isEmpty((1:2)),isEmpty({}),isEmpty("x"),isEmpty(absent()),isEmpty(present())>;
bool retained() {
    f = isEmpty;
    return f([]) && !f(present());
}

"#
        .into(),
    }];
    let mut session = Session::new();
    for (code, expected) in [
        ("mixed();", "<true,false,true,false,true,false>"),
        ("retained();", "true"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt("test:///stdlib", code, source, &modules, &|| false)
            .result;
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}
#[test]
fn collection_and_source_delete_overloads_match_the_pinned_jvm() {
    let source = "test:///Mixed.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: r#"module Mixed
import List;
import Map;
int delete(loc _) = 7;
bool mixed() {
    map[loc,int] entries = (|memory:///x|:1);
    map[loc,int] empty = ();
    f = delete;
    return f(entries, |memory:///x|) == () && f(empty, |memory:///x|) == ()
        && f([1,2], 0) == [2] && f(|memory:///x|) == 7;
}
"#
        .into(),
    }];
    let result = Session::new()
        .evaluate_workspace_with_interrupt("test:///stdlib", "mixed();", source, &modules, &|| {
            false
        })
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn imports_qualified_calls_and_reset_control_library_visibility() {
    let mut session = Session::new();
    error(&mut session, "reverse([1,2]);", "UndeclaredVariable");
    run(&mut session, "import List;", "void");
    run(&mut session, "List::reverse([1,2]);", "[2,1]");
    error(&mut session, "Map::domain((1:2));", "UndeclaredModule");
    run(&mut session, "import Map;", "void");
    run(&mut session, "import Set;", "void");
    run(&mut session, "Map::domain((1:2))=={1};", "true");
    error(&mut session, "List::size({1,2});", "CallFailed");
    run(&mut session, "Set::size({1,2});", "2");
    session.reset();
    error(&mut session, "List::reverse([1,2]);", "UndeclaredModule");
}
#[test]
fn library_results_keep_labels_immutable_values_and_nested_closures() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "list[tuple[int x]] xs=[<1>,<2>];",
        "[<1>,<2>]",
    );
    run(&mut session, "head(reverse(xs)).x;", "2");
    run(
        &mut session,
        "head(mapper(xs,tuple[int y](tuple[int x] p){return <p.x+1>;})).y;",
        "2",
    );
    run(&mut session, "xs[0].x;", "1");
    run(
        &mut session,
        "functions=mapper([1,2],int (int)(int n){return int(int x){return n+x;};});",
        "[int (int);,int (int);]",
    );
    run(&mut session, "functions[1](3);", "5");
    run(&mut session, "data Item=item(int number);", "void");
    run(
        &mut session,
        "(list[Item](){list[value] xs=[1];return mapper(xs,item);})();",
        "[item(1)]",
    );
}
#[test]
fn library_callbacks_restore_scope_after_interrupt_and_keep_completed_changes() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(&mut session, "int completed=0;", "0");
    run(
        &mut session,
        "int wait(int n){completed+=1;while(true){completed+=0;}return n;}",
        "int wait(int);",
    );
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///stdlib-interrupt",
        "mapper([1,2],wait) ? [];",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 20_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    run(&mut session, "completed;", "1");
    run(
        &mut session,
        "mapper([1,2],int(int n){return n+1;});",
        "[2,3]",
    );
    error(&mut session, "n;", "UndeclaredVariable");
}
#[test]
fn recursive_library_callbacks_reach_resource_guard_and_recover() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "int recurse(int n)=head(mapper([n],int(int x){return recurse(x+1);}));",
        "int recurse(int);",
    );
    let result = session.evaluate("test:///stdlib-call", "recurse(0);");
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    run(&mut session, "head([3]);", "3");
}

#[test]
fn selected_library_functions_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/reference/stdlib-cases.json")).unwrap();
    let observations: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/reference/stdlib-results.json")).unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(observations) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{}", case["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, code);
        let kind = if expected["error"] == "Throw" {
            case["expectedKind"].as_str()
        } else {
            expected["error"].as_str()
        };
        if let Some(kind) = kind {
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
        if let Some(diagnostic) = actual.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}: {diagnostic:?}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn default_sort_handles_large_inputs_and_preserves_values() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(&mut session, "import Set;", "void");
    run(
        &mut session,
        "list[int] descending=[4095..-1];",
        &format!(
            "[{}]",
            (0..4096)
                .rev()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
    );
    run(
        &mut session,
        "List::sort(descending)==[0..4096] && descending==[4095..-1];",
        "true",
    );
    run(&mut session, "List::sort([0..4096])==[0..4096];", "true");
    run(
        &mut session,
        "List::sort([x%7 | x <- [0..4096]])==[x | x <- [0..7], y <- [0..4096], y%7==x];",
        "true",
    );
    run(
        &mut session,
        "List::sort([999999999999999999999999, -999999999999999999999999, 0]);",
        "[-999999999999999999999999,0,999999999999999999999999]",
    );
    run(
        &mut session,
        "List::sort([\"z\",\"é\",\"a\",\"😀\",\"a\"]);",
        "[\"a\",\"a\",\"z\",\"é\",\"😀\"]",
    );
    run(
        &mut session,
        "Set::sort({3,1,2})==[1,2,3] && List::sort([])==[];",
        "true",
    );
    // BoolResult orders false before true (experiments/dramb-gaps order-sort-bools).
    run(&mut session, "List::sort([true,false]);", "[false,true]");
}

#[test]
fn default_sort_interrupts_inside_merge_and_preserves_session() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "list[int] descending=[4095..-1];",
        &format!(
            "[{}]",
            (0..4096)
                .rev()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
    );
    // Measure command preparation separately. The remaining budget reaches sorting.
    let polls = Cell::new(0);
    let missing =
        Session::new().evaluate_with_interrupt("test:///sort", "List::sort(descending);", &|| {
            polls.set(polls.get() + 1);
            false
        });
    assert!(missing.diagnostic.is_some());
    let limit = polls.get() + 10_000;
    polls.set(0);
    let result =
        session.evaluate_with_interrupt("test:///sort", "List::sort(descending);", &|| {
            polls.set(polls.get() + 1);
            polls.get() >= limit
        });
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "Interrupted");
    assert_eq!(diagnostic.location.source, "test:///sort");
    run(
        &mut session,
        "descending==[4095..-1] && List::sort([3,1,2])==[1,2,3];",
        "true",
    );
}
