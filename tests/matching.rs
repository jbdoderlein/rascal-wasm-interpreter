use rascal_wasm_interpreter::Session;
use serde_json::Value;

#[test]
fn generic_patterns_use_the_dynamic_types_in_the_defining_call() {
    let mut session = Session::new();
    let source = "test:///dynamic-formal-types";
    for code in [
        "bool accepts(type[&T] _, value x) = &T _ := x;",
        "value wide = 1;",
        "type[value] wideType = #int;",
        "bool fromValue(&T witness, value x) = &T _ := x;",
        "bool nested(type[&T] _, list[value] xs) = [&T _] := xs;",
        "bool mixed(<type[&T] _, 0>, value v) = &T _ := v;",
        "bool (value) checker(type[&T] _) = bool(value x) { return &T _ := x; };",
        "bool (value) intChecker = checker(wideType);",
        "bool (value) strChecker = checker(#str);",
        "bool other(value x) = &T _ := x;",
        "bool outer(type[&T] _, value x) = other(x);",
        "bool repeated(&T a, &T b, value x) = &T _ := x;",
        "bool choose([*value before,&T item,*value after], value x) = &T _ := x when before != [];",
    ] {
        success(&mut session, source, code);
    }
    for code in [
        r#"accepts(wideType, 1) && !accepts(wideType, "x");"#,
        r#"fromValue(wide, 1) && !fromValue(wide, "x");"#,
        r#"nested(#int, [1]) && !nested(#int, ["x"]);"#,
        r#"mixed(<#int, 0>, 1) && !mixed(<#int, 0>, "x");"#,
        r#"intChecker(1) && !intChecker("x") && strChecker("x") && !strChecker(1);"#,
        r#"outer(#int, "x");"#,
        r#"repeated(1, 2, 3) && !repeated(1, 2, "x") && repeated(1, "a", true);"#,
        r#"choose([1,"a"], false) && choose(["a",1], false);"#,
    ] {
        let result = success(&mut session, source, code);
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn anti_patterns_work_inside_function_formals() {
    let mut session = Session::new();
    let source = "test:///anti-formals";
    for code in [
        "bool differentHeads([head], [!head]) = true;",
        "default bool differentHeads(list[value] _, list[value] _) = false;",
    ] {
        success(&mut session, source, code);
    }
    for (code, expected) in [
        ("differentHeads([1],[2]);", "true"),
        ("differentHeads([1],[1]);", "false"),
        ("differentHeads([1],[]);", "false"),
    ] {
        let result = success(&mut session, source, code);
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
    let result = session.evaluate(source, "bool different(!0) = true;");
    assert_eq!(result.diagnostic.unwrap().kind, "IllegalArgumentException");
}

#[test]
fn anti_patterns_use_the_pinned_child_search() {
    let source = "test:///anti-pattern";
    let mut session = Session::new();
    for (code, expected) in [
        ("!4 := 3", "true"),
        ("!4 !:= 4", "true"),
        ("!!4 := 4", "true"),
        ("!(!!4 := 3)", "true"),
        ("![1,2] := [1,3]", "true"),
        ("!{1,2} := {1,3}", "false"),
        ("!{int x,int y} := {1}", "true"),
        ("![_] := []", "false"),
        ("!![_] := []", "false"),
        ("list[int] args: ![_] := [1,2] && args == [1,2]", "true"),
        ("list[int] args: ![_] := [1]", "false"),
        ("<!<x,2>,x> := <<1,3>,4> && x == 4", "true"),
        ("<int y, !y> := <2,1>", "true"),
        ("[x | x <- [1,2,3], !2 := x]", "[1,3]"),
        ("!{int x,int y,*int z} := {1,2,3}", "false"),
        ("all(![1,2] := [1,3])", "true"),
        (r#"!"n"(1) := "m"(1)"#, "false"),
        (r#"!"n"(1) := "n"(2)"#, "true"),
        (r#"!"n"(args=[1,2]) := "n"(args=[1])"#, "false"),
        (r#""n"(args= ![_]) := "n"(args=[1,2])"#, "true"),
    ] {
        session.reset();
        let result = success(&mut session, source, code);
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
    for (code, kind, offset, length) in [
        ("!1 := \"str\"", "UnexpectedType", 6, 5),
        ("{ ![int n,2] := [1,3]; n; }", "UndeclaredVariable", 23, 1),
    ] {
        let diagnostic = session.evaluate(source, code).diagnostic.unwrap();
        assert_eq!(diagnostic.kind, kind);
        assert_eq!(diagnostic.location.source, source);
        assert_eq!(diagnostic.location.offset, offset);
        assert_eq!(diagnostic.location.length, length);
    }
}

#[test]
fn core_matching_compares_with_the_pinned_jvm() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../experiments/reference/matching-cases.json")).unwrap();
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/matching-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{name}");
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, code);
        let kind = if case["implementationStatus"] == "unsupported" {
            case["expectedNativeError"].as_str()
        } else if expected["error"] == "Throw" {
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
            if case["implementationStatus"] != "unsupported" && expected["errorSpan"].is_object() {
                let wanted = &expected["errorSpan"];
                let actual_location = serde_json::to_value(&diagnostic.location).unwrap();
                let expected_location = serde_json::json!({"source":wanted["uri"],"offset":wanted["offset"],"length":wanted["length"],"begin":wanted["begin"],"end":wanted["end"]});
                if actual_location != expected_location {
                    failures.push(format!(
                        "{name}: expected location {expected_location}, got {actual_location}"
                    ));
                }
            }

            assert_eq!(diagnostic.location.source, source, "{name}");
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}: {diagnostic:?}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn success(session: &mut Session, source: &str, code: &str) -> rascal_wasm_interpreter::Evaluation {
    let result = session.evaluate(source, code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result
}
#[test]
fn closures_retain_match_bindings_after_command_collection() {
    let mut session = Session::new();
    success(
        &mut session,
        "test:///match-capture",
        "int() captured=int(){return 0;};",
    );
    success(
        &mut session,
        "test:///match-capture",
        "int x := 7 && { captured = int(){return x;}; true; };",
    );
    let result = success(&mut session, "test:///match-capture-call", "captured();");
    assert_eq!(result.value.as_deref(), Some("7"));
    assert_eq!(
        session
            .evaluate("test:///match-capture-call", "x;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}
#[test]
fn interrupted_matching_guards_keep_completed_writes_and_restore_scopes() {
    use std::cell::Cell;
    let mut session = Session::new();
    success(&mut session, "test:///match-global", "int count=0;");
    success(
        &mut session,
        "test:///match-guard",
        "bool guard(){count+=1;while(true){count+=0;}return true;}",
    );
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///match-interrupt",
        "[*int a,*int b] := [1,2] && guard();",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 20_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        success(&mut session, "test:///match-recover", "count;")
            .value
            .as_deref(),
        Some("1")
    );
    for name in ["a;", "b;"] {
        assert_eq!(
            session
                .evaluate("test:///match-recover", name)
                .diagnostic
                .unwrap()
                .kind,
            "UndeclaredVariable"
        );
    }
    assert_eq!(
        success(
            &mut session,
            "test:///match-recover",
            "[1,*int rest] := [1,2] && rest == [2];"
        )
        .value
        .as_deref(),
        Some("true")
    );
}
#[test]
fn set_partition_search_checks_interruption_before_all_solutions_exist() {
    use std::cell::Cell;
    let mut session = Session::new();
    success(
        &mut session,
        "test:///match-set",
        "set[int] many={0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19};",
    );
    success(&mut session, "test:///match-set", "int emitted=0;");
    success(
        &mut session,
        "test:///match-set",
        "bool seen(){emitted+=1;return true;}",
    );
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///match-set-search",
        "[<a,b> | {*int a,*int b} := many, seen()];",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 40_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        success(&mut session, "test:///match-set-recover", "emitted > 0;")
            .value
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        success(
            &mut session,
            "test:///match-set-recover",
            "{1,int x} := {1,2} && x == 2;"
        )
        .value
        .as_deref(),
        Some("true")
    );
}
#[test]
fn recursive_boolean_guards_reach_the_resource_limit() {
    let mut session = Session::new();
    success(
        &mut session,
        "test:///match-recursion",
        "bool recur(int n)=true && recur(n+1);",
    );
    assert_eq!(
        session
            .evaluate("test:///match-call", "recur(0);")
            .diagnostic
            .unwrap()
            .kind,
        "ResourceLimit"
    );
    assert_eq!(
        success(&mut session, "test:///match-call", "1+1;")
            .value
            .as_deref(),
        Some("2")
    );
}

#[test]
fn equivalence_restarts_the_right_operand_and_isolates_bindings() {
    let mut session = Session::new();
    let source = "test:///match-equivalence";
    for (code, expected) in [
        ("(int x := 1) <==> true;", "true"),
        ("x?;", "false"),
        ("(0 := 1) <==> (2 := 3);", "true"),
        ("((int x := 1) || false) <==> x?;", "false"),
    ] {
        assert_eq!(
            success(&mut session, source, code).value.as_deref(),
            Some(expected)
        );
    }
    for code in [
        "int checks = 0;",
        "bool tick() { checks+=1; return true; }",
        "int loops = 0;",
        "if ([*int _, int _, *int _] := [1,2,3] <==> tick()) { loops += 1; fail; }",
        "int both = 0;",
        "if ((int n <- [1,2]) <==> (int m <- [3,4])) { both += 1; fail; }",
    ] {
        success(&mut session, source, code);
    }
    assert_eq!(
        success(&mut session, source, "<loops,checks,both,n?,m?>;")
            .value
            .as_deref(),
        Some("<3,4,3,false,false>")
    );
}

/// The pinned interpreter parses map patterns, but Expression.Map.buildMatcher throws
/// ImplementationError. A call fails also when another overload would match.
/// The expected values are JVM observations (basic/Overloading.rsc uses such a formal).
#[test]
fn map_patterns_parse_but_do_not_match_as_in_the_jvm() {
    let mut session = Session::new();
    let source = "test:///map-patterns";
    for (code, expected) in [
        ("bool f({()}) = true;", "bool f(set[map[void,value]]);"),
        ("default bool f(value _) = false;", "bool f(value);"),
        (
            r#"bool g(("a":int x, "b":2)) = true;"#,
            "bool g(map[str,value]);",
        ),
    ] {
        let result = success(&mut session, source, code);
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
    for code in [
        "f(1);",
        "f({()});",
        "() := ();",
        r#"("a":x) := ("a":1);"#,
        "try { () := (); } catch: 1;",
    ] {
        let diagnostic = session.evaluate(source, code).diagnostic.expect(code);
        assert_eq!(diagnostic.kind, "ImplementationError", "{code}");
        assert_eq!(
            diagnostic.message, "Map in pattern not yet implemented",
            "{code}"
        );
    }
}
