use rascal_wasm_interpreter::Session;
use std::cell::Cell;

fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///visit", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}

#[test]
fn rewrites_heterogeneous_children_and_preserves_collection_semantics() {
    let mut session = Session::new();
    value(
        &mut session,
        "visit ([1,\"x\",<2,true>]) { case int n => n+10 }",
        "[11,\"x\",<12,true>]",
    );
    value(
        &mut session,
        "(visit ({1,2}) { case int n => 0 }) == {0}",
        "true",
    );
    value(
        &mut session,
        "(visit ((1:2,3:4)) { case int n => n+10 }) == (11:12,13:14)",
        "true",
    );
}

#[test]
fn all_strategies_apply_and_fixed_points_repeat_at_the_node() {
    let mut session = Session::new();
    for strategy in [
        "",
        "bottom-up ",
        "top-down ",
        "bottom-up-break ",
        "top-down-break ",
        "innermost ",
        "outermost ",
    ] {
        let expected = if matches!(strategy, "innermost " | "outermost ") {
            "[2]"
        } else {
            "[1]"
        };
        value(
            &mut session,
            &format!("{strategy}visit ([0]) {{ case 0 => 1 case 1 => 2 }}"),
            expected,
        );
    }
}

#[test]
fn break_strategies_stop_on_action_matches() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    value(
        &mut session,
        "top-down-break visit ([1,2]) { case list[int] ns: count += 1; case int n: count += 10; }",
        "[1,2]",
    );
    value(&mut session, "count", "1");
    value(&mut session, "count=0;", "0");
    value(
        &mut session,
        "bottom-up-break visit ([1,2]) { case list[int] ns: count += 1; case int n: count += 10; }",
        "[1,2]",
    );
    value(&mut session, "count", "20");
}

#[test]
fn traversal_order_is_observable_in_completed_assignments() {
    for (strategy, expected) in [("bottom-up", "[1,2,9]"), ("top-down", "[9,1,2]")] {
        let mut session = Session::new();
        value(&mut session, "list[int] seen=[];", "[]");
        value(&mut session, &format!("{strategy} visit ([1,2]) {{ case list[int] ns: seen += [9]; case int n: seen += [n]; }}"), "[1,2]");
        value(&mut session, "seen", expected);
    }
}

#[test]
fn failure_retries_rules_without_reverting_side_effects() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    value(
        &mut session,
        "visit ([1,2]) { case int n: { count += 1; fail; } case int n => n+10 }",
        "[11,12]",
    );
    value(&mut session, "count", "2");
    value(
        &mut session,
        "visit ([1,2]) { case int n => n+10 when n==2 }",
        "[1,12]",
    );
    value(
        &mut session,
        "visit ([1,2]) { case int n: { if(n==1) fail; insert n+10; } }",
        "[11,12]",
    );
}

#[test]
fn failed_set_match_alternatives_retain_search() {
    let mut session = Session::new();
    value(
        &mut session,
        "visit ({1,2}) { case {int n,*int rest} => {n+10} when n==2 }",
        "{12}",
    );
}

#[test]
fn constructor_children_include_explicit_keywords_without_defaults() {
    let mut session = Session::new();
    value(&mut session, "int defaults=0;", "0");
    value(
        &mut session,
        "int defaultValue() { defaults += 1; return 8; }",
        "int defaultValue();",
    );
    value(
        &mut session,
        "data Tree = leaf(int n, int extra=defaultValue());",
        "void",
    );
    value(&mut session, "Tree original=leaf(1);", "leaf(1)");
    value(
        &mut session,
        "visit (original) { case int n => n+1 }",
        "leaf(2)",
    );
    value(&mut session, "defaults", "0");
    value(
        &mut session,
        "visit (leaf(1,extra=3)) { case int n => n+1 }",
        "leaf(2,extra=4)",
    );
    value(
        &mut session,
        "(visit (original) { case int n => n+1 }).extra",
        "8",
    );
    value(&mut session, "defaults", "1");
}

#[test]
fn constructor_type_arguments_and_declarations_survive() {
    let mut session = Session::new();
    value(
        &mut session,
        "data Box[&T] = box(&T item, &T extra);",
        "void",
    );
    value(
        &mut session,
        "Box[value] original=box(1,\"x\");",
        "box(1,\"x\")",
    );
    value(
        &mut session,
        "(visit (original) { case int n => n+1 }).item",
        "2",
    );
}

#[test]
fn string_rules_visit_suffixes_and_do_not_match_literal_prefixes() {
    let mut session = Session::new();
    value(
        &mut session,
        "visit (\"aba\") { case \"a\" => \"X\" }",
        "\"abX\"",
    );
    value(
        &mut session,
        "visit (\"ab\") { case \"a\" => \"X\" }",
        "\"ab\"",
    );
    value(
        &mut session,
        "outermost visit (\"aba\") { case \"a\" => \"X\" }",
        "\"abX\"",
    );
    value(
        &mut session,
        "visit (\"aba\") { case str s => \"X\" }",
        "\"X\"",
    );
    value(&mut session, "visit (\"\") { case \"\" => \"X\" }", "\"X\"");
    value(&mut session, "int count=0;", "0");
    value(
        &mut session,
        "visit (\"aba\") { case str s: count+=1; }",
        "\"aba\"",
    );
    value(&mut session, "count", "3");
}

#[test]
fn regex_string_visits_replace_matched_ranges() {
    let mut session = Session::new();
    value(&mut session, "import String;", "void");
    value(
        &mut session,
        r#"visit ("éABcD!") { case /<ch:[A-Z]>/ => toLowerCase(ch) when ch != "A" }"#,
        r#""éAbcd!""#,
    );
    value(
        &mut session,
        r#"visit ("a1b") { case /b/ => "B" case /1/ => "x" }"#,
        r#""a1B""#,
    );
    value(&mut session, r#"visit ("") { case /^$/ => "X" }"#, r#""X""#);
    value(
        &mut session,
        r#"visit ("abc") { case /$/ => "X" }"#,
        r#""abcX""#,
    );
    let stalled = session.evaluate("test:///visit", r#"visit ("abc") { case /^/ => "X" }"#);
    assert_eq!(stalled.diagnostic.unwrap().kind, "ResourceLimit");
}

#[test]
fn string_replacement_rejects_unsupported_pattern_forms() {
    let mut session = Session::new();
    let result = session.evaluate("test:///visit", "visit (\"abc\") { case _: insert \"x\"; }");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(&mut session, "1+1", "2");
}

#[test]
fn equal_insert_fixed_point_stops_on_interrupt_and_session_recovers() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    let checks = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///visit",
        "innermost visit (1) { case int n: { count+=1; insert n; } }",
        &|| {
            let next = checks.get() + 1;
            checks.set(next);
            next > 100_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut session, "count>0", "true");
    value(&mut session, "visit (2) { case int n => n+1 }", "3");
    let outside = session.evaluate("test:///outside", "fail;");
    assert!(outside.diagnostic.is_some());
}

#[test]
fn a_deep_traversal_returns_an_error_and_preserves_the_session() {
    let mut session = Session::new();
    value(
        &mut session,
        "data Tree = leaf(int n) | branch(Tree child);",
        "void",
    );
    value(&mut session, "Tree tree=leaf(0);", "leaf(0)");
    let build = "for (_ <- [0..100]) tree=branch(tree);";
    assert!(session
        .evaluate("test:///build", build)
        .diagnostic
        .is_none());
    let result = session.evaluate("test:///visit", "visit (tree) { case int n => n+1 }");
    assert!(result.diagnostic.is_none(), "{result:?}");
    let build = "for (_ <- [0..3000]) tree=branch(tree);";
    assert!(session
        .evaluate("test:///build", build)
        .diagnostic
        .is_none());
    let result = session.evaluate("test:///visit", "visit (tree) { case int n => n+1 }");
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "ResourceLimit");
    assert_eq!(diagnostic.location.source, "test:///visit");
    value(&mut session, "visit (1) { case int n => n+1 }", "2");
}

#[test]
fn visit_error_restores_scopes_and_retains_completed_assignments() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    let result = session.evaluate(
        "test:///visit",
        "visit ([1,2]) { case int n: { count+=1; insert 1/0; } }",
    );
    assert!(result.diagnostic.is_some());
    value(&mut session, "count", "1");
    assert!(session.evaluate("test:///scope", "n").diagnostic.is_some());
    value(&mut session, "visit ([3]) { case int n => n+1 }", "[4]");
}

#[test]
fn default_visit_keeps_static_type_and_explicit_visit_uses_dynamic_type() {
    let mut session = Session::new();
    value(&mut session, "value subject=<1,2>;", "<1,2>");
    let result = session.evaluate(
        "test:///visit",
        "(visit (subject) { case int n => n+1 })[0]",
    );
    assert!(result.diagnostic.is_some());
    value(
        &mut session,
        "(bottom-up visit (subject) { case int n => n+1 })[0]",
        "2",
    );
}

#[test]
fn reified_type_reconstruction_keeps_original_type_arguments() {
    let mut session = Session::new();
    value(&mut session, "import Type;", "void");
    value(
        &mut session,
        "type[list[int]] rewritten=visit (#list[int]) { case \\int() => \\str() };",
        "type(list(str()),())",
    );
    value(
        &mut session,
        "rewritten.symbol == (#list[str]).symbol",
        "true",
    );
    value(&mut session, "rewritten == #list[str]", "false");
    value(&mut session, "rewritten == #list[int]", "false");
}

#[test]
fn fixed_point_order_differs_between_innermost_and_outermost() {
    for (strategy, expected) in [("innermost", "leaf(12)"), ("outermost", "leaf(11)")] {
        let mut session = Session::new();
        value(
            &mut session,
            "data Tree = leaf(int n) | branch(Tree child);",
            "void",
        );
        value(&mut session, &format!("{strategy} visit (branch(leaf(1))) {{ case branch(leaf(int n)) => leaf(n+10) case 1 => 2 }}"), expected);
    }
}

#[test]
fn return_transfer_leaves_the_visit_and_restores_its_context() {
    let mut session = Session::new();
    value(
        &mut session,
        "int fromVisit() { visit (1) { case int n: return n+9; } return 0; }",
        "int fromVisit();",
    );
    value(&mut session, "fromVisit()", "10");
    value(&mut session, "visit (2) { case int n => n+1 }", "3");
}

#[test]
fn insert_ignores_its_data_target_as_the_pinned_interpreter_does() {
    let mut session = Session::new();
    value(
        &mut session,
        "visit ([1]) { case int n: insert absent: n+1; }",
        "[2]",
    );
}

#[test]
fn unsupported_default_insert_reports_an_error_and_recovers() {
    let mut session = Session::new();
    let result = session.evaluate("test:///visit", "visit ([1]) { default: insert [9]; }");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(&mut session, "visit (1) { case int n => n+1 }", "2");
}

#[test]
fn closures_retain_case_bindings_after_visit_scope_collection() {
    let mut session = Session::new();
    value(&mut session, "int() captured=int(){return 0;};", "int ();");
    value(
        &mut session,
        "visit ([7]) { case int n: captured=int(){return n;}; }",
        "[7]",
    );
    value(&mut session, "captured()", "7");
}

#[test]
fn replacement_type_errors_use_the_visit_location() {
    let mut session = Session::new();
    let code = "visit (1) { case int n => \"wrong\" }";
    let result = session.evaluate("test:///visit-type", code);
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "UnexpectedType");
    assert_eq!(diagnostic.location.source, "test:///visit-type");
    assert_eq!(diagnostic.location.offset, 0);
    assert_eq!(diagnostic.location.length, code.chars().count());
    value(&mut session, "visit (2) { case int n => n+1 }", "3");
}

#[test]
fn visit_handles_fail_with_any_label_as_the_pinned_interpreter_does() {
    let mut session = Session::new();
    value(
        &mut session,
        "named: visit ([1]) { case int n: fail named; case int n => n+1 }",
        "[2]",
    );
    value(
        &mut session,
        "visit ([1]) { case int n: fail absent; case int n => n+1 }",
        "[2]",
    );
    value(&mut session, "visit (1) { case int n => n+1 }", "2");
}

#[test]
fn subject_evaluation_uses_the_callers_visit_context() {
    let mut session = Session::new();
    let result = session.evaluate(
        "test:///visit",
        "visit ({ insert 2; }) { case int n => n+1 }",
    );
    assert_eq!(result.diagnostic.unwrap().kind, "UnguardedInsert");
    value(
        &mut session,
        "visit (1) { case int n: insert (visit ({ insert 2; }) { case int x => x+10 }); }",
        "2",
    );
}

#[test]
fn top_down_uses_the_original_kind_to_select_children() {
    let mut session = Session::new();
    value(
        &mut session,
        "top-down visit (1) { case value v => [2] when v==1 case int n => n+10 }",
        "[2]",
    );
    let result = session.evaluate(
        "test:///visit",
        "top-down visit ([1]) { case value v => 0 when v==[1] }",
    );
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(
        &mut session,
        "top-down-break visit ([1]) { case value v => 0 }",
        "0",
    );
}

#[test]
fn generic_constructor_reconstruction_infers_arguments_from_changed_children() {
    let mut session = Session::new();
    value(
        &mut session,
        "data Box[&T] = box(&T item, &T extra=0);",
        "void",
    );
    value(
        &mut session,
        "Box[str] rewritten=bottom-up visit (box(1)) { case value v => \"bad\" when v==1 };",
        "box(\"bad\")",
    );
    value(&mut session, "rewritten.item", "\"bad\"");
    value(
        &mut session,
        "Box[int] rewrittenKeyword=bottom-up visit (box(1,extra=2)) { case value v => \"bad\" when v==2 };",
        "box(1,extra=\"bad\")",
    );
}

#[test]
fn constructor_only_visits_preserve_supplementary_text_children() {
    let mut session = Session::new();
    value(
        &mut session,
        "data Tree = text(str content) | wrap(Tree child);",
        "void",
    );
    value(
        &mut session,
        "visit (wrap(text(\"😀\"))) { case wrap(Tree child) => child }",
        "text(\"😀\")",
    );
    value(
        &mut session,
        "visit (text(\"😀\")) { case saved:wrap(Tree child) => child }",
        "text(\"😀\")",
    );
}

#[test]
fn string_relevant_supplementary_visits_remain_explicitly_unsupported() {
    let mut session = Session::new();
    for code in [
        "visit (\"😀\") { case str s => s }",
        "visit (\"😀\") { case value v: ; }",
        "visit (\"😀\") { case _: ; }",
        "visit (\"😀\") { default: ; }",
    ] {
        let result = session.evaluate("test:///visit", code);
        assert_eq!(
            result.diagnostic.unwrap().kind,
            "UnsupportedOperation",
            "{code}"
        );
    }
    value(
        &mut session,
        "visit (\"😀\") { case 1 => 2 case true => false }",
        "\"😀\"",
    );
}

#[test]
fn nested_visits_share_the_stack_limit() {
    let mut session = Session::new();
    value(&mut session,"int recurse(int n)=visit([[[[[[[[n]]]]]]]]){case int m=>recurse(m+1)}[0][0][0][0][0][0][0][0];","int recurse(int);");
    let result = session.evaluate("test:///nested-visit-limit", "recurse(0);");
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    value(&mut session, "visit([1]){case int n=>n+1}", "[2]");
}
