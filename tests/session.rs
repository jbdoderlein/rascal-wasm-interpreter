use rascal_wasm_interpreter::{Evaluation, Session};

fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///command", code);
    assert!(
        result.diagnostic.is_none(),
        "{code:?}: {:?}",
        result.diagnostic
    );
    assert_eq!(result.value.as_deref(), Some(expected), "{code:?}");
}
fn error(session: &mut Session, code: &str, kind: &str) -> Evaluation {
    let result = session.evaluate("test:///error", code);
    assert_eq!(result.diagnostic.as_ref().unwrap().kind, kind, "{code:?}");
    result
}

#[test]
fn arbitrary_precision_arithmetic_and_rascal_operator_precedence() {
    let mut session = Session::new();
    for (code, expected) in [
        ("1 + 2 * 3", "7"),
        ("(1+2)*3", "9"),
        ("10-3-2", "5"),
        ("9223372036854775808 + 1", "9223372036854775809"),
        (
            "9223372036854775808 * 9223372036854775808",
            "85070591730234615865843651857942052864",
        ),
        ("-7/3", "-2"),
        ("7/-3", "-2"),
        ("-7/-3", "2"),
        ("-7%3", "-1"),
        ("7%-3", "1"),
        ("-7%-3", "-1"),
    ] {
        value(&mut session, code, expected);
    }
}

#[test]
fn boolean_operators_and_conditional_expressions_are_lazy() {
    let mut session = Session::new();
    for (code, expected) in [
        ("false && (1/0==0)", "false"),
        ("true || (1/0==0)", "true"),
        ("true ? 7 : 1/0", "7"),
        ("false ? 1/0 : 8", "8"),
        ("false ? 1 : true ? 2 : 3", "2"),
        ("!false && 2<3", "true"),
        ("2<=2 && 3>=3 && 2!=3", "true"),
    ] {
        value(&mut session, code, expected);
    }
}

#[test]
fn declarations_and_assignments_persist_and_keep_their_types() {
    let mut session = Session::new();
    value(&mut session, "int counter = 4;", "4");
    value(&mut session, "counter += 3;", "7");
    value(&mut session, "counter = 9;", "9");
    error(&mut session, "counter = \"bad\";", "UnexpectedType");
    value(&mut session, "counter", "9");
    error(&mut session, "int counter = 99;", "RedeclaredVariable");
    value(&mut session, "counter", "9");
}

#[test]
fn named_expression_functions_and_recursion_match_the_reference_examples() {
    let mut session = Session::new();
    value(&mut session, "int square(int n) = n*n;", "int square(int);");
    value(&mut session, "square(12)", "144");
    value(
        &mut session,
        "int add(int a, int b) = a+b;",
        "int add(int, int);",
    );
    value(&mut session, "add(square(3), 4)", "13");
    value(
        &mut session,
        "int factorial(int n) = n<=1 ? 1 : n*factorial(n-1);",
        "int factorial(int);",
    );
    value(&mut session, "factorial(10)", "3628800");
    error(&mut session, "square(\"hello\")", "CallFailed");
    value(&mut session, "square(5)", "25");
}

#[test]
fn function_calls_use_lexical_globals_and_restore_parameter_frames() {
    let mut session = Session::new();
    value(&mut session, "int n = 3;", "3");
    value(&mut session, "int read() = n;", "int read();");
    value(
        &mut session,
        "int caller(int n) = read();",
        "int caller(int);",
    );
    value(&mut session, "caller(99)", "3");
    value(&mut session, "n = 8;", "8");
    value(&mut session, "read()", "8");
    value(&mut session, "n", "8");
}

#[test]
fn scalar_strings_use_rascal_escapes_and_io_captures_actual_text() {
    let mut session = Session::new();
    value(&mut session, r#""\<\>\"\\\n\t""#, r#""\<\>\"\\\n\t""#);
    value(&mut session, "\"hi\"+\" there\"", "\"hi there\"");
    error(&mut session, "println(42);", "UndeclaredVariable");
    let imported = session.evaluate("test:///io", "import IO;");
    assert!(imported.diagnostic.is_none());
    assert!(imported.value.is_none());
    let printed = session.evaluate("test:///io", "println(42);");
    assert_eq!(printed.output, "42\n");
    assert!(printed.value.is_none());
    let printed = session.evaluate("test:///io", "println(\"hello\");");
    assert_eq!(printed.output, "hello\n");
}

#[test]
fn blocks_restore_local_bindings_and_preserve_output_before_an_error() {
    let mut session = Session::new();
    value(&mut session, "int x=1;", "1");
    value(&mut session, "{ int x=2; x+=3; }", "5");
    value(&mut session, "x", "1");
    session.evaluate("test:///io", "import IO;");
    let failed = error(
        &mut session,
        "{ println(\"before\"); int local=1; 1/0; }",
        "ArithmeticException",
    );
    assert_eq!(failed.output, "before\n");
    error(&mut session, "local", "UndeclaredVariable");
}

#[test]
fn finite_while_loops_update_state_and_return_an_empty_accumulator() {
    let mut session = Session::new();
    value(&mut session, "int x=0;", "0");
    value(&mut session, "while(x<4) { x+=1; }", "[]");
    value(&mut session, "x", "4");
    value(&mut session, "while(false) {;}", "[]");
}

#[test]
fn reset_discards_bindings_functions_and_imports() {
    let mut session = Session::new();
    session.evaluate("test:///reset", "int x=1;");
    session.evaluate("test:///reset", "int f(int x)=x;");
    session.evaluate("test:///reset", "import IO;");
    session.reset();
    error(&mut session, "x", "UndeclaredVariable");
    error(&mut session, "f(1)", "UndeclaredVariable");
    error(&mut session, "println(1)", "UndeclaredVariable");
}

#[test]
fn errors_have_source_positions_and_do_not_disable_the_session() {
    let mut session = Session::new();
    let result = error(&mut session, "1/0", "ArithmeticException");
    assert_eq!(result.diagnostic.unwrap().location.source, "test:///error");
    error(&mut session, "1+", "UnsupportedOperation");
    error(&mut session, "1/", "IncompleteInput");
    value(&mut session, "[1,2]", "[1,2]");
    value(&mut session, "2+3", "5");
}

#[test]
fn recursive_calls_fail_with_an_explicit_resource_error_before_stack_exhaustion() {
    let mut session = Session::new();
    session.evaluate("test:///recursive", "int loop(int x)=loop(x);");
    error(&mut session, "loop(1)", "ResourceLimit");
    session.evaluate(
        "test:///recursive-binary",
        "int recursiveBinary(int x)=1+recursiveBinary(x+1);",
    );
    error(&mut session, "recursiveBinary(0)", "ResourceLimit");
    session.evaluate(
        "test:///recursive-list",
        "list[value] recursiveList(int x)=[recursiveList(x+1)];",
    );
    error(&mut session, "recursiveList(0)", "ResourceLimit");
    value(&mut session, "1+1", "2");
}

#[test]
fn callee_resolution_precedes_argument_effects_and_respects_shadowing() {
    let mut session = Session::new();
    session.evaluate("test:///io", "import IO;");
    let result = error(
        &mut session,
        "missing(println(\"not reached\"))",
        "UndeclaredVariable",
    );
    assert_eq!(result.output, "");
    session.evaluate("test:///function", "int f(int n)=n;");
    session.evaluate("test:///shadow", "int caller(int f)=f(1);");
    error(&mut session, "caller(2)", "UnexpectedType");
    value(&mut session, "f(3)", "3");
}
