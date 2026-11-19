use rascal_wasm_interpreter::{Evaluation, Session};

fn run(session: &mut Session, code: &str) -> Evaluation {
    let result = session.evaluate("test:///basic", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result
}
fn value(session: &mut Session, code: &str, expected: &str) {
    assert_eq!(
        run(session, code).value.as_deref(),
        Some(expected),
        "{code}"
    );
}

#[test]
fn anonymous_function_from_the_user_example() {
    let mut s = Session::new();
    run(&mut s, "b = int(int x){return x+1;};");
    value(&mut s, "b(4)", "5");
    value(&mut s, "b(-2)", "-1");
    run(&mut s, "int(int) typed = b;");
    value(&mut s, "typed(10)", "11");
}

#[test]
fn returned_closures_keep_and_update_captured_variables() {
    let mut s = Session::new();
    run(
        &mut s,
        "int() makeCounter(int n) { return int() { n+=1; return n; }; }",
    );
    run(&mut s, "next = makeCounter(10);");
    value(&mut s, "next()", "11");
    value(&mut s, "next()", "12");
    run(&mut s, "other = makeCounter(40);");
    value(&mut s, "other()", "41");
    value(&mut s, "next()", "13");
}

#[test]
fn lexical_capture_and_nested_named_recursion() {
    let mut s = Session::new();
    run(&mut s, "int n=3;");
    run(&mut s, "int() make(int n) { int read() = n; return read; }");
    run(&mut s, "readLocal = make(8);");
    run(&mut s, "n=100;");
    value(&mut s, "readLocal()", "8");
    run(&mut s, "int outer(int x) { int fact(int n) { if(n<=1){return 1;} return n*fact(n-1); } return fact(x); }");
    value(&mut s, "outer(6)", "720");
}

#[test]
fn lists_maps_and_nested_updates_preserve_old_values() {
    let mut s = Session::new();
    value(&mut s, "list[int] xs=[1,2,3];", "[1,2,3]");
    run(&mut s, "old=xs;");
    value(&mut s, "xs[1]=9;", "[1,9,3]");
    value(&mut s, "xs", "[1,9,3]");
    value(&mut s, "old", "[1,2,3]");
    value(&mut s, "xs[-1]", "3");
    value(&mut s, "xs+[4]", "[1,9,3,4]");
    value(&mut s, "map[int,int] xa=();", "()");
    value(&mut s, "xa[2]=7;", "(2:7)");
    value(&mut s, "xa[2]", "7");
    run(&mut s, "map[str,list[int]] nested=(\"a\":[1,2]);");
    run(&mut s, "before=nested;");
    value(&mut s, "nested[\"a\"][0]=8;", "(\"a\":[8,2])");
    value(&mut s, "before[\"a\"][0]", "1");
    value(&mut s, "nested[\"a\"][0]", "8");
}

#[test]
fn unordered_collection_equality_and_membership() {
    let mut s = Session::new();
    value(&mut s, "{1,2,1}=={2,1}", "true");
    value(&mut s, "(1:2,3:4)==(3:4,1:2)", "true");
    value(&mut s, "2 in [1,2,3]", "true");
    value(&mut s, "4 notin {1,2,3}", "true");
    value(&mut s, "1 in (1:2)", "true");
    value(&mut s, "<1,\"a\">==<1,\"a\">", "true");
}

#[test]
fn control_flow_and_generators() {
    let mut s = Session::new();
    run(&mut s, "int sum=0;");
    run(
        &mut s,
        "for(int x <- [1,2,3,4]) { if(x==2){continue;} sum+=x; if(sum>5){break;} }",
    );
    value(&mut s, "sum", "8");
    run(
        &mut s,
        "int f(int x) { while(x>0) { if(x==2){return x;} x-=1; } return 0; }",
    );
    value(&mut s, "f(5)", "2");
    value(&mut s, "f(0)", "0");
}

#[test]
fn data_constructors_have_types_and_structural_equality() {
    let mut s = Session::new();
    run(&mut s, "data Nat = zero() | succ(Nat prev);");
    value(&mut s, "succ(zero())", "succ(zero())");
    value(&mut s, "succ(zero())==succ(zero())", "true");
    value(&mut s, "zero()==succ(zero())", "false");
    run(&mut s, "Nat n=succ(zero());");
    value(&mut s, "n", "succ(zero())");
}

#[test]
fn errors_and_interruptions_leave_collections_and_closures_available() {
    let mut s = Session::new();
    run(&mut s, "list[int] xs=[1,2];");
    run(&mut s, "f = int(int x){return x+1;};");
    for code in ["xs[0]=\"bad\";", "xs[99]", "map[int,int] m=(1:\"bad\");"] {
        assert!(
            s.evaluate("test:///bad", code).diagnostic.is_some(),
            "{code}"
        );
    }
    value(&mut s, "xs", "[1,2]");
    value(&mut s, "f(4)", "5");
    let result = s.evaluate_with_interrupt("test:///interrupt", "while(true){xs[0]+=1;}", &|| true);
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut s, "f(5)", "6");
}

#[test]
fn captured_updates_survive_function_errors_and_source_frames_unwind() {
    let mut s = Session::new();
    run(
        &mut s,
        "int() makeFailingCounter() { int n=0; return int() { n+=1; return 1/(n-1); }; }",
    );
    run(&mut s, "next=makeFailingCounter();");
    let failed = s.evaluate("test:///call", "next()");
    let diagnostic = failed.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "ArithmeticException");
    assert_eq!(diagnostic.location.source, "test:///basic");
    value(&mut s, "next()", "1");
    let failed = s.evaluate("test:///after", "missing");
    assert_eq!(failed.diagnostic.unwrap().location.source, "test:///after");
}

#[test]
fn scopes_captured_inside_collections_survive_interrupted_calls() {
    use std::cell::Cell;
    let mut s = Session::new();
    run(
        &mut s,
        "list[int()] makePair() { int n=0; return [int(){return n;},int(){while(true){n+=1;}}]; }",
    );
    run(&mut s, "pair=makePair();");
    let checks = Cell::new(0usize);
    let failed = s.evaluate_with_interrupt("test:///call", "pair[1]()", &|| {
        checks.set(checks.get() + 1);
        checks.get() >= 10000
    });
    assert_eq!(failed.diagnostic.unwrap().kind, "Interrupted");
    value(&mut s, "pair[0]()>0", "true");
    value(&mut s, "1+1", "2");
}

#[test]
fn assignment_uses_state_and_indices_after_right_hand_effects() {
    let mut s = Session::new();
    run(&mut s, "list[int] xs=[1,2];");
    run(&mut s, "int mutate(){xs[1]=8;return 9;}");
    value(&mut s, "xs[0]=mutate();", "[9,8]");
    run(&mut s, "int n=1;");
    run(&mut s, "int bump(){n=10;return 2;}");
    value(&mut s, "n+=bump();", "12");
    run(&mut s, "int i=0;");
    run(&mut s, "int pick(){i=1;return 5;}");
    value(&mut s, "xs[i]=pick();", "[9,5]");
    assert_eq!(
        s.evaluate("test:///duplicate", "(1:2,1:2)")
            .diagnostic
            .unwrap()
            .kind,
        "MultipleKey"
    );
}
