use rascal_wasm_interpreter::Session;

const SOURCE: &str = "test:///core-evaluator";

fn value(session: &mut Session, code: &str, expected: Option<&str>) {
    let result = session.evaluate(SOURCE, code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(result.value.as_deref(), expected, "{code}");
}

fn error(session: &mut Session, code: &str, kind: &str, message: &str) {
    let diagnostic = session.evaluate(SOURCE, code).diagnostic.expect(code);
    assert_eq!(diagnostic.kind, kind, "{code}: {diagnostic:?}");
    assert_eq!(diagnostic.message, message, "{code}");
    assert_eq!(diagnostic.location.source, SOURCE, "{code}");
    let end = diagnostic.location.offset + diagnostic.location.length;
    assert!(end <= code.chars().count(), "{code}: {diagnostic:?}");
}

#[test]
fn operator_errors_distinguish_bad_values_and_declared_types() {
    let mut session = Session::default();
    value(&mut session, "value boxed = [2];", Some("[2]"));
    for (code, kind, message) in [
        ("-true;", "UnexpectedType", "Negation requires a number."),
        (
            "1 << 2;",
            "UnsupportedOperation",
            "The expression append and insert operators have no interpreter implementation.",
        ),
        (
            "1 in 2;",
            "UnexpectedType",
            "Membership requires a list, set, or map.",
        ),
        (
            "1 in boxed;",
            "UnsupportedOperation",
            "The declared value type does not support membership checks.",
        ),
        (
            "1 mod 0;",
            "ArithmeticException",
            "Division or remainder by zero.",
        ),
        (
            "1 & 2;",
            "UnsupportedOperation",
            "This integer operation is not supported.",
        ),
        (
            r#""a" - "b";"#,
            "UnsupportedOperation",
            "This string operation is not supported.",
        ),
        (
            "<1,2><9999999999999999999999999>;",
            "IndexOutOfBounds",
            "The projection index is outside the tuple.",
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(&mut session, "boxed == [2];", Some("true"));
}

#[test]
fn invalid_nested_assignments_preserve_the_original_bindings() {
    let mut session = Session::new();
    for (code, expected) in [
        ("tuple[int a, int b] t = <1,2>;", "<1,2>"),
        (r#"map[int,str] m = (1:"old");"#, r#"(1:"old")"#),
        ("list[int] nums = [1,2];", "[1,2]"),
        ("int x = 0;", "0"),
    ] {
        value(&mut session, code, Some(expected));
    }
    for (code, kind, message) in [
        (
            r#"m["wrong"] = "value";"#,
            "UnexpectedType",
            "The key type does not match the map key type.",
        ),
        (
            r#"nums["wrong"] = 1;"#,
            "UnsupportedSubscript",
            "This assignment requires an integer index.",
        ),
        (
            r#"nums["wrong"..] = [];"#,
            "UnsupportedSubscript",
            "A slice bound must have type int.",
        ),
        (
            "x[0] = 3;",
            "UnsupportedSubscript",
            "This value does not support indexed assignment.",
        ),
        (
            "x[0..] = [];",
            "UnsupportedSlice",
            "Slice assignment requires a list, a string, or a general node.",
        ),
        (
            "x.nope.other = 1;",
            "UnsupportedOperation",
            r#"Field "nope" is not available on this value."#,
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(
        &mut session,
        r#"t == <1,2> && m == (1:"old") && nums == [1,2] && x == 0;"#,
        Some("true"),
    );
}

#[test]
fn control_errors_preserve_scope_and_report_the_original_source() {
    let mut session = Session::new();
    value(&mut session, "int x = 0;", Some("0"));
    for (code, kind, message) in [
        (
            "assert 1;",
            "UnexpectedType",
            "An assertion requires a Boolean expression.",
        ),
        (
            "assert false : 42;",
            "UnexpectedType",
            "An assertion message must have type str.",
        ),
        (
            "break;",
            "UnexpectedControlFlow",
            "Loop control requires an enclosing loop.",
        ),
        (
            "return 3;",
            "UnexpectedControlFlow",
            "Return requires an enclosing function.",
        ),
        (
            "solve(x; 2147483648) x = 1;",
            "ResourceLimit",
            "The solve bound exceeds the supported iteration limit.",
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(&mut session, "x;", Some("0"));
}

#[test]
fn property_runner_rejects_a_declaration_and_keeps_repl_bindings() {
    let mut session = Session::new();
    value(&mut session, "int retained = 8;", Some("8"));
    let code = r#"str notATest = "é😀""#;
    let result = session.run_property_test(SOURCE, code, 1, &|| false);
    let diagnostic = result.diagnostic.expect("property test needs a function");
    assert_eq!(diagnostic.kind, "UnsupportedOperation");
    assert_eq!(diagnostic.location.source, SOURCE);
    assert_eq!(diagnostic.location.offset, 0);
    assert_eq!(diagnostic.location.length, code.chars().count());
    assert!(result.output.is_empty());
    assert!(result.value.is_none());
    value(&mut session, "retained;", Some("8"));
    error(
        &mut session,
        "notATest;",
        "UndeclaredVariable",
        "Name \"notATest\" is not declared in this scope.",
    );
}

#[test]
fn rejecting_void_values_preserves_completed_output() {
    let mut session = Session::new();
    value(&mut session, "import IO;", None);
    value(&mut session, r#"node n = "n"();"#, Some(r#""n"()"#));
    value(&mut session, "str take(str x)=x;", Some("str take(str);"));
    for (command, message) in [
        (r#"[*(println("done"))];"#, "A splice must produce a value."),
        (
            r#"n[foo=println("done")];"#,
            "The replacement must have a value.",
        ),
    ] {
        let result = session.evaluate(SOURCE, command);
        let diagnostic = result.diagnostic.expect(command);
        assert_eq!(diagnostic.kind, "NonVoidTypeRequired");
        assert_eq!(diagnostic.message, message);
        assert_eq!(result.output, "done\n");
    }
    let result = session.evaluate(SOURCE, r#"take(println("done"));"#);
    assert_eq!(result.output, "done\n");
    let diagnostic = result.diagnostic.expect("void positional argument");
    assert_eq!(diagnostic.kind, "UninitializedPatternMatch");
    assert_eq!(diagnostic.message, "A positional argument has type void.");
    let result = session.evaluate(SOURCE, r#"[1] + println("done");"#);
    assert_eq!(result.output, "done\n");
    let diagnostic = result.diagnostic.expect("void appended value");
    assert_eq!(diagnostic.kind, "NonVoidTypeRequired");
    assert_eq!(diagnostic.message, "A list element must have a value.");
    value(&mut session, "n;", Some(r#""n"()"#));
}

#[test]
fn string_template_control_flow_propagates_through_each_loop_kind() {
    let mut session = Session::new();
    for (declaration, call, expected) in [
        (
            r#"str choose() { return "<if (true) {fail;>yes<} else {>no<}>"; }"#,
            "choose",
            r#""no""#,
        ),
        (
            r#"str loopBefore() { return "<for(int n <- [1,2,3]) {if (n == 2) continue; ><n><}>"; }"#,
            "loopBefore",
            r#""13""#,
        ),
        (
            r#"str loopAfter() { return "<for(int n <- [1,2,3]) {><n><if (n == 2) break; }>"; }"#,
            "loopAfter",
            r#""12""#,
        ),
        (
            r#"str loopReturn() { str rendered = "<for(int n <- [1]) {return "early";>late<}>"; return rendered; }"#,
            "loopReturn",
            r#""early""#,
        ),
        (
            r#"str whileReturn() { str rendered = "<while(true) {return "early";>late<}>"; return rendered; }"#,
            "whileReturn",
            r#""early""#,
        ),
        (
            r#"str doReturn() { str rendered = "<do {return "early";>late<} while(true)>"; return rendered; }"#,
            "doReturn",
            r#""early""#,
        ),
    ] {
        value(&mut session, declaration, Some(&format!("str {call}();")));
        value(&mut session, &format!("{call}();"), Some(expected));
    }
}

#[test]
fn string_templates_report_errors_at_the_inner_expression() {
    let mut session = Session::new();
    for code in [
        r#""<if(true) {><1/0><}>";"#,
        r#""<for(int n <- [1]) {><1/0><}>";"#,
        r#""<while(true) {><1/0><}>";"#,
    ] {
        let diagnostic = session.evaluate(SOURCE, code).diagnostic.expect(code);
        assert_eq!(diagnostic.kind, "ArithmeticException", "{code}");
        assert_eq!(diagnostic.location.source, SOURCE, "{code}");
        assert_eq!(
            diagnostic.location.offset,
            code.find('0').unwrap(),
            "{code}"
        );
        assert_eq!(diagnostic.location.length, 1, "{code}");
    }
    value(&mut session, r#""next <1+1>";"#, Some(r#""next 2""#));
}

#[test]
fn assignment_checks_both_declared_types_and_constructor_fields() {
    let mut session = Session::new();
    for (code, expected) in [
        ("value l = [1,2];", Some("[1,2]")),
        ("value m = (1:2);", Some("(1:2)")),
        ("value t = <1,2>;", Some("<1,2>")),
        ("int a = 1;", Some("1")),
        ("int b = 2;", Some("2")),
        ("data Box = box(int val) | empty();", None),
        ("Box item = box(7);", Some("box(7)")),
        ("Box unboxed = empty();", Some("empty()")),
    ] {
        value(&mut session, code, expected);
    }
    for (code, kind, message) in [
        (
            "l[0] = 3;",
            "UnsupportedOperation",
            "The declared type does not support list assignment.",
        ),
        (
            "m[0] = 3;",
            "UnsupportedOperation",
            "The declared type does not support map assignment.",
        ),
        (
            "t[0] = 3;",
            "UnsupportedOperation",
            "The declared type does not support tuple assignment.",
        ),
        (
            "<a,b> = t;",
            "UnsupportedOperation",
            "Tuple assignment requires a tuple type.",
        ),
        (
            "box(a) = 2;",
            "UnexpectedType",
            "Constructor assignment requires a constructor value.",
        ),
        (
            r#"item[0]="bad";"#,
            "UnexpectedType",
            "The replacement type does not match the constructor field.",
        ),
        (
            "unboxed.val.other = 3;",
            "UndeclaredField",
            r#"Field "val" is not present."#,
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(
        &mut session,
        "a == 1 && b == 2 && item == box(7) && unboxed == empty();",
        Some("true"),
    );
}

#[test]
fn definedness_uses_the_declared_receiver_type_and_rechecks_values() {
    let mut session = Session::new();
    value(&mut session, "int readings = 0;", Some("0"));
    value(
        &mut session,
        "list[int] readOnce() { readings += 1; return readings == 1 ? [1] : []; }",
        Some("list[int] readOnce();"),
    );
    value(&mut session, "readOnce()[0] ? 7;", Some("7"));
    value(&mut session, "readings;", Some("2"));
    error(
        &mut session,
        "1[0]?;",
        "UnsupportedOperation",
        "This value does not support a definedness check for a key.",
    );
    error(
        &mut session,
        r#"<1,2>["x"];"#,
        "UnsupportedSubscript",
        "The index must have type int.",
    );
    value(&mut session, "|memory:///missing|.ls?;", Some("false"));
}

#[test]
fn labelled_fields_project_maps_and_list_relations() {
    let mut session = Session::new();
    value(
        &mut session,
        r#"map[int label,str text] named=(1:"x");"#,
        Some(r#"(1:"x")"#),
    );
    value(&mut session, r#"named.text == {"x"};"#, Some("true"));
    value(
        &mut session,
        r#"list[tuple[int code,str text]] rows=[<3,"x">,<4,"y">];"#,
        Some(r#"[<3,"x">,<4,"y">]"#),
    );
    value(&mut session, "rows.code == [3,4];", Some("true"));
    for code in ["(1:2).missing;", "[1].missing;"] {
        error(
            &mut session,
            code,
            "UnsupportedOperation",
            r#"Field "missing" is not available on this value."#,
        );
    }
}

#[test]
fn degenerate_function_addition_and_large_real_literals_have_explicit_errors() {
    let mut session = Session::new();
    value(&mut session, "int f(int x)=x;", Some("int f(int);"));
    error(
        &mut session,
        "f + f;",
        "UnsupportedOperation",
        "Function addition requires more than one distinct alternative.",
    );
    value(
        &mut session,
        "value boxedFunction = f;",
        Some("int f(int);"),
    );
    error(
        &mut session,
        "boxedFunction + f;",
        "UnsupportedOperation",
        "This operation is not available on the declared value type.",
    );
    error(
        &mut session,
        "[1] + f;",
        "UnsupportedOperation",
        "This operand combination is not supported.",
    );
    error(
        &mut session,
        "1.0e10000000000;",
        "ResourceLimit",
        "The real exponent is outside the supported range.",
    );
    value(&mut session, "f(11);", Some("11"));
}

#[test]
fn modules_distinguish_missing_imports_from_missing_members() {
    use rascal_wasm_interpreter::ModuleSource;

    let mut session = Session::new();
    error(
        &mut session,
        "import CoreEvaluatorMissing;",
        "UnsupportedModule",
        r#"Module "CoreEvaluatorMissing" is not supported yet."#,
    );
    let sources = [
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import Helper;".into(),
        },
        ModuleSource {
            source: "workspace:///Helper.rsc".into(),
            code: "module Helper int answer=19;".into(),
        },
    ];
    let run = |session: &mut Session, code: &str| {
        session
            .evaluate_workspace_with_interrupt(SOURCE, code, &sources[0].source, &sources, &|| {
                false
            })
            .result
    };
    let result = run(&mut session, "Helper::missing;");
    let diagnostic = result.diagnostic.expect("missing member");
    assert_eq!(diagnostic.kind, "UndeclaredVariable");
    assert_eq!(
        diagnostic.message,
        r#"Name "Helper::missing" is not exported by this module."#
    );
    assert_eq!(diagnostic.location.source, SOURCE);
    let result = run(&mut session, "Helper::answer;");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("19"));
}

#[test]
fn failed_native_import_keeps_the_conflicting_alias() {
    let mut session = Session::new();
    value(&mut session, "alias RuntimeException = int;", None);
    error(
        &mut session,
        "import Exception;",
        "RedeclaredType",
        r#"An alias already uses "RuntimeException"."#,
    );
    value(&mut session, "RuntimeException code = 17;", Some("17"));
}

#[test]
fn indexing_and_definedness_check_the_concrete_tree_type() {
    let mut session = Session::new();
    value(&mut session, "import ParseTree;", None);
    value(&mut session, "lexical D = [0-9]+;", None);
    error(
        &mut session,
        r#"parse(#D,"12")["a"];"#,
        "UnsupportedOperation",
        "Indexing requires a context-free application or a concrete list.",
    );
    error(
        &mut session,
        r#"parse(#D,"12")["a"]?;"#,
        "UnexpectedType",
        "The index must have type int.",
    );
    value(&mut session, r#"parse(#D,"12")[0]?;"#, Some("true"));
}

#[test]
fn fallback_propagates_a_type_error_on_its_second_evaluation() {
    let mut session = Session::new();
    value(&mut session, "int seen = 0;", Some("0"));
    let declaration = "int key() {seen+=1; if (seen==1) return 0; return -true;}";
    let source = "test:///core-evaluator/key";
    let result = session.evaluate(source, declaration);
    assert!(result.diagnostic.is_none(), "{result:?}");
    let diagnostic = session
        .evaluate(SOURCE, "[42][key()] ? 7;")
        .diagnostic
        .expect("second index evaluation fails");
    assert_eq!(diagnostic.kind, "UnexpectedType");
    assert_eq!(diagnostic.message, "Negation requires a number.");
    assert_eq!(diagnostic.location.source, source);
    assert_eq!(
        diagnostic.location.offset,
        declaration.find("-true").unwrap()
    );
    assert_eq!(diagnostic.location.length, 5);
    value(&mut session, "seen;", Some("2"));
}

#[test]
fn callable_and_operator_checks_use_the_declared_type() {
    let mut session = Session::new();
    value(&mut session, "value hidden = [1,2];", Some("[1,2]"));
    value(&mut session, "num numeric = 1;", Some("1"));
    for (code, kind, message) in [
        (
            "hidden[0..1];",
            "UnsupportedOperation",
            "The declared value type does not support slicing.",
        ),
        (
            "-hidden;",
            "UnsupportedOperation",
            "The declared value type does not support negation.",
        ),
        (
            "hidden + 1;",
            "UnsupportedOperation",
            "This operation is not available on the declared value type.",
        ),
        (
            "hidden();",
            "UnexpectedType",
            "The selected value is not a function.",
        ),
        (
            "1 mod -2;",
            "UnsupportedOperation",
            "mod currently requires a positive divisor.",
        ),
        (
            r#"numeric / "wrong";"#,
            "UnsupportedOperation",
            "This operation on declared num values is not supported yet.",
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(&mut session, "[1,1..3];", Some("[]"));
}

#[test]
fn destructuring_reports_wrong_names_and_arities_before_updating() {
    let mut session = Session::new();
    value(&mut session, "int a = 0;", Some("0"));
    value(&mut session, "data Box = box(int val) | empty();", None);
    value(&mut session, "Box emptyItem = empty();", Some("empty()"));
    for (code, kind, message) in [
        (
            "box(a)[0] = 2;",
            "UnsupportedOperation",
            "This assignment target cannot be read as a value.",
        ),
        (
            "box(a) = empty();",
            "NameMismatch",
            "The constructor names do not match.",
        ),
        (
            "box(a,a) = box(1);",
            "ArityMismatch",
            "The constructor assignment arities do not match.",
        ),
        (
            "emptyItem.val = 2;",
            "UndeclaredField",
            r#"Field "val" is not present."#,
        ),
    ] {
        error(&mut session, code, kind, message);
    }
    value(&mut session, "Box item = box(7);", Some("box(7)"));
    error(
        &mut session,
        "item[missing=1];",
        "NoSuchField",
        r#"Field "missing" is not present."#,
    );
    value(&mut session, "item[0] += 1;", Some("box(8)"));
    value(&mut session, "a == 0 && item == box(8);", Some("true"));
}

#[test]
fn bare_control_statements_need_their_enclosing_construct() {
    let mut session = Session::new();
    error(
        &mut session,
        "fail other;",
        "UnguardedFail",
        "The fail label has no enclosing target.",
    );
    error(
        &mut session,
        "insert 4;",
        "UnguardedInsert",
        "Insert requires an enclosing visit.",
    );
    value(&mut session, "int n = 0;", Some("0"));
    error(
        &mut session,
        r#"solve(n; "x") n = 3;"#,
        "UnexpectedType",
        "The solve bound must have type int.",
    );
    value(&mut session, "n;", Some("0"));
}

#[test]
fn runtime_exceptions_can_be_updated_and_destructured_by_their_schema() {
    let mut session = Session::new();
    value(&mut session, "import Exception;", None);
    value(
        &mut session,
        r#"RuntimeException caught(){try {1/0;} catch RuntimeException e: return e; throw "no exception";}"#,
        Some("RuntimeException caught();"),
    );
    value(
        &mut session,
        "RuntimeException err=caught();",
        Some(r#"ArithmeticException("/ by zero")"#),
    );
    value(
        &mut session,
        r#"err[0]="changed";"#,
        Some(r#"ArithmeticException("changed")"#),
    );
    value(&mut session, r#"str message="";"#, Some(r#""""#));
    value(
        &mut session,
        "ArithmeticException(message)=err;",
        Some(r#"ArithmeticException("changed")"#),
    );
    value(&mut session, "message;", Some(r#""changed""#));
}

#[test]
fn collection_updates_keep_their_declared_types() {
    let mut session = Session::new();
    for (code, expected) in [
        ("tuple[int a, int b] p = <1,2>;", "<1,2>"),
        ("p[0] += 2;", "<3,2>"),
        (r#"map[int,str] names = (1:"old");"#, r#"(1:"old")"#),
        (r#"names[1] += "!";"#, r#"(1:"old!")"#),
        (r#"node nd = "abc"(1,2,3);"#, r#""abc"(1,2,3)"#),
        ("nd[0..2];", "[1,2]"),
    ] {
        value(&mut session, code, Some(expected));
    }
    error(
        &mut session,
        "nd[0] = 2;",
        "UnsupportedOperation",
        "The pinned interpreter does not support indexed assignment on a general node.",
    );
    error(
        &mut session,
        "[1,2][0.5..1];",
        "UnexpectedType",
        "This expression requires an integer.",
    );
    value(
        &mut session,
        r#"p.a == 3 && names[1] == "old!";"#,
        Some("true"),
    );
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn native_location_definedness_preserves_resolver_errors() {
    let mut session = Session::new();
    session.set_native_file_access(true);
    error(
        &mut session,
        "|file://invalid-authority/path|.ls?;",
        "UnsupportedOperation",
        "A native file or cwd URI must have no authority, query, or fragment.",
    );
    value(
        &mut session,
        "|memory:///still-missing|.ls?;",
        Some("false"),
    );
}

#[test]
fn nested_ordering_reports_incompatible_date_and_time() {
    let mut session = Session::new();
    value(&mut session, "import DateTime;", None);
    value(
        &mut session,
        "datetime timeOfDay=createTime(12,0,0,0,0,0);",
        Some("$T12:00:00.000+00:00$"),
    );
    error(
        &mut session,
        "<$2020-02-29$> < <timeOfDay>;",
        "UnsupportedOperation",
        "Operator < is not supported for these values.",
    );
    value(&mut session, "$2020-02-29$ >= $2020-02-29$;", Some("true"));
    error(
        &mut session,
        "$2020-02-29$ in $2020-03-01$;",
        "UnexpectedType",
        "Membership requires a list, set, or map.",
    );
    value(
        &mut session,
        "datetime d=$2020-02-29$;",
        Some("$2020-02-29$"),
    );
    error(
        &mut session,
        "d[0] = 4;",
        "UnsupportedOperation",
        "This value does not support indexed assignment.",
    );
}

#[test]
fn nested_ordering_reports_the_decimal_conversion_limit() {
    let mut session = Session::new();
    value(&mut session, "import util::Math;", None);
    error(
        &mut session,
        "<10 * toInt(1.0e99999)> < <1.0>;",
        "UnsupportedOperation",
        "The real digit limit was reached.",
    );
}

#[test]
fn control_from_a_template_requires_a_target_outside_the_template() {
    let mut session = Session::new();
    for code in [
        r#""<while(true) {break somewhere;>never<}>""#,
        r#""<for(int n <- [1]) {break somewhere;>never<}>""#,
    ] {
        error(
            &mut session,
            code,
            "UnexpectedControlFlow",
            "Control flow has no enclosing target.",
        );
    }
    value(&mut session, r#""still <2>";"#, Some(r#""still 2""#));
}

#[test]
fn relation_assignments_use_definedness_and_nested_indexing() {
    let mut session = Session::new();
    value(
        &mut session,
        "list[tuple[int,int]] pairs = [<1,2>,<3,4>];",
        Some("[<1,2>,<3,4>]"),
    );
    value(
        &mut session,
        "pairs[1] ? <0,0> = <3,9>;",
        Some("[<1,2>,<3,9>]"),
    );
    value(&mut session, "pairs[1][0] = 7;", Some("[<1,2>,<7,9>]"));
    value(&mut session, "pairs;", Some("[<1,2>,<7,9>]"));
    value(
        &mut session,
        r#"list[tuple[str,int]] rows = [<"x",1>,<"y",2>];"#,
        Some(r#"[<"x",1>,<"y",2>]"#),
    );
    error(
        &mut session,
        r#"rows["x"][0] = 9;"#,
        "UnsupportedSubscript",
        "This assignment requires an integer index.",
    );
    value(&mut session, "rows;", Some(r#"[<"x",1>,<"y",2>]"#));
}

#[test]
fn exception_field_update_requires_a_visible_constructor_schema() {
    let mut session = Session::new();
    value(
        &mut session,
        r#"value savedError(){try {1/0;} catch value e: return e; throw "no exception";}"#,
        Some("value savedError();"),
    );
    value(
        &mut session,
        "value saved = savedError();",
        Some(r#"ArithmeticException("/ by zero")"#),
    );
    error(
        &mut session,
        r#"saved[0] = "changed";"#,
        "UnsupportedOperation",
        "The constructor fields are unavailable.",
    );
    value(
        &mut session,
        "saved;",
        Some(r#"ArithmeticException("/ by zero")"#),
    );
    value(&mut session, "import Type;", None);
    value(
        &mut session,
        "node exceptionNode = typeCast(#node,saved);",
        Some(r#"ArithmeticException("/ by zero")"#),
    );
    value(&mut session, r#"str message="";"#, Some(r#""""#));
    error(
        &mut session,
        "ArithmeticException(message)=exceptionNode;",
        "UnsupportedOperation",
        "The constructor fields are unavailable.",
    );
    value(&mut session, "message;", Some(r#""""#));
}

#[test]
fn compound_updates_require_a_valid_previous_value_and_replacement() {
    let mut session = Session::new();
    for (code, expected) in [
        (r#"map[int,str] names = (1:"old");"#, Some(r#"(1:"old")"#)),
        ("tuple[int a,int b] pair = <1,2>;", Some("<1,2>")),
        ("list[int] nums = [1,2];", Some("[1,2]")),
        ("data Pet = pet(int age);", None),
        ("Pet p = pet(1);", Some("pet(1)")),
    ] {
        value(&mut session, code, expected);
    }
    error(
        &mut session,
        r#"names[2] += "!";"#,
        "UninitializedVariable",
        "A compound assignment requires an initialized value.",
    );
    for code in [
        r#"pair[0] += "!";"#,
        r#"p[0] += "!";"#,
        r#"nums[0] += "!";"#,
    ] {
        error(
            &mut session,
            code,
            "UnsupportedOperation",
            "This operand combination is not supported.",
        );
    }
    value(
        &mut session,
        r#"names == (1:"old") && pair == <1,2> && p == pet(1) && nums == [1,2];"#,
        Some("true"),
    );
}

#[test]
fn location_definedness_handles_missing_project_hosts_and_memory_directories() {
    use rascal_wasm_interpreter::{ResourceError, ResourceReader, ResourceRequest};

    struct FileReader;
    impl ResourceReader for FileReader {
        fn read(
            &self,
            _: &ResourceRequest,
            _: &dyn Fn() -> bool,
        ) -> Result<Vec<u8>, ResourceError> {
            Ok(b"file".to_vec())
        }
    }

    let mut session = Session::new();
    value(
        &mut session,
        "|project://sample/no-reader|.ls?;",
        Some("false"),
    );
    value(&mut session, "import IO;", None);
    value(&mut session, "mkDirectory(|memory:///example|);", None);
    value(&mut session, "|memory:///example|.ls?;", Some("true"));
    value(&mut session, "|memory:///example|.ls;", Some("[]"));
    session.set_resource_reader(FileReader);
    error(
        &mut session,
        "|project://sample/file|.ls?;",
        "UnsupportedOperation",
        "Directory access requires a location resolver.",
    );
    value(
        &mut session,
        "readFile(|project://sample/file|);",
        Some(r#""file""#),
    );
}

#[test]
fn property_runner_parses_a_name_before_a_trailing_comment() {
    let mut session = Session::new();
    value(
        &mut session,
        "test bool stable() = true;",
        Some("bool stable();"),
    );
    let result = session.run_property_test(SOURCE, "stable // trailing comment", 7, &|| false);
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn property_runner_reports_control_flow_that_escapes_the_test() {
    let mut session = Session::new();
    value(
        &mut session,
        "test bool escaping() { while(true) {break outside;} return true; }",
        Some("bool escaping();"),
    );
    let result = session.run_property_test(SOURCE, "escaping", 7, &|| false);
    let diagnostic = result.diagnostic.expect("break has no target");
    assert_eq!(diagnostic.kind, "UnexpectedControlFlow");
    assert_eq!(diagnostic.location.source, SOURCE);
    assert!(result.output.contains("try 1 with seed 7"));
    assert!(result.value.is_none());
}

#[test]
fn content_names_use_their_declared_namespace() {
    let mut session = Session::new();
    value(&mut session, "import util::Webserver;", None);
    error(
        &mut session,
        "util::Webserver::ok();",
        "UndeclaredVariable",
        r#"Name "util::Webserver::ok" is not declared in this scope."#,
    );
    value(&mut session, "import Content;", None);
    error(
        &mut session,
        "Request::plain;",
        "UndeclaredVariable",
        "Name Request::plain is not declared in this scope.",
    );
    value(
        &mut session,
        r#"Response::plain("fine") is response;"#,
        Some("true"),
    );
}

#[test]
fn missing_modules_and_empty_concrete_lists_have_distinct_errors() {
    let mut session = Session::new();
    error(
        &mut session,
        "NoSuchModule::name?;",
        "UndeclaredModule",
        r#"Module "NoSuchModule" is not imported."#,
    );
    value(&mut session, "import ParseTree;", None);
    value(
        &mut session,
        r#"Tree emptyList = appl(regular(\iter-star(sort("L"))),[]);"#,
        Some(r#"appl(regular(\iter-star(sort("L"))),[])"#),
    );
    error(
        &mut session,
        "emptyList[0];",
        "EmptyList",
        "The list is empty.",
    );
}

#[test]
fn interruption_at_the_last_poll_preserves_session_bindings() {
    use std::cell::Cell;

    for command in ["<1,2> < <1,3>;", "#list[int];"] {
        let polls = Cell::new(0);
        let mut session = Session::new();
        value(&mut session, "int saved=7;", Some("7"));
        let baseline = session.evaluate_with_interrupt(SOURCE, command, &|| {
            polls.set(polls.get() + 1);
            false
        });
        assert!(baseline.diagnostic.is_none(), "{command}: {baseline:?}");

        let last = polls.replace(0);
        let interrupted = session.evaluate_with_interrupt(SOURCE, command, &|| {
            polls.set(polls.get() + 1);
            polls.get() >= last
        });
        let diagnostic = interrupted.diagnostic.expect(command);
        assert_eq!(diagnostic.kind, "Interrupted", "{command}");
        assert_eq!(diagnostic.location.source, SOURCE, "{command}");
        assert_eq!(
            diagnostic.message, "Execution was interrupted.",
            "{command}"
        );
        value(&mut session, "saved;", Some("7"));
    }
}

#[test]
fn shadowed_constructor_remains_visible_through_module_qualification() {
    use rascal_wasm_interpreter::ModuleSource;

    let sources = [
        ("Shell", "module Shell import IgnoredExtension;"),
        (
            "IgnoredBase",
            include_str!("../experiments/constructor-variable-names/IgnoredBase.rsc"),
        ),
        (
            "IgnoredExtension",
            include_str!("../experiments/constructor-variable-names/IgnoredExtension.rsc"),
        ),
    ]
    .map(|(name, code)| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: code.into(),
    });
    let mut session = Session::new();
    for code in [
        "IgnoredExtension::ignored() is ignored;",
        r#"IgnoredExtension::exposed == {"public"};"#,
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(SOURCE, code, &sources[0].source, &sources, &|| {
                false
            })
            .result;
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn nested_function_declaration_errors_point_to_the_declaration() {
    let source = "test:///core-evaluator/nested-declaration";
    let declaration = "int outer() { int inner=3; int inner(){return 1;} return inner(); }";
    let mut session = Session::new();
    let result = session.evaluate(source, declaration);
    assert!(result.diagnostic.is_none(), "{result:?}");
    let diagnostic = session
        .evaluate(SOURCE, "outer();")
        .diagnostic
        .expect("local declaration conflicts with the variable");
    assert_eq!(diagnostic.kind, "RedeclaredVariable");
    assert_eq!(diagnostic.location.source, source);
    assert_eq!(
        diagnostic.location.offset,
        declaration.find("int inner()").unwrap()
    );
    assert_eq!(diagnostic.message, "This name is already bound to a value.");
}

#[test]
fn constructor_assignment_rejects_a_general_node_and_tuple_assignment_requires_a_tuple() {
    let mut session = Session::new();
    value(&mut session, "int first=1;", Some("1"));
    value(&mut session, "int second=2;", Some("2"));
    error(
        &mut session,
        "<first,second> = 3;",
        "UnexpectedType",
        "Tuple assignment requires a tuple type.",
    );
    error(
        &mut session,
        r#"box(first) = "box"(5);"#,
        "UnexpectedType",
        "Constructor assignment requires a constructor value.",
    );
    value(&mut session, "<first,second>;", Some("<1,2>"));
}

#[test]
fn interruption_before_collection_update_preserves_the_original_binding() {
    use std::cell::Cell;

    for (declaration, command, name, original, updated) in [
        (
            "list[int] xs = [1,2];",
            "xs[0] = 9;",
            "xs;",
            "[1,2]",
            "[9,2]",
        ),
        (
            "map[int,int] m = (1:2);",
            "m[1] = 9;",
            "m;",
            "(1:2)",
            "(1:9)",
        ),
    ] {
        let polls = Cell::new(0);
        let mut session = Session::new();
        value(&mut session, declaration, Some(original));
        let result = session.evaluate_with_interrupt(SOURCE, command, &|| {
            polls.set(polls.get() + 1);
            false
        });
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(updated));

        let last = polls.replace(0);
        session.reset();
        value(&mut session, declaration, Some(original));
        let interrupted = session.evaluate_with_interrupt(SOURCE, command, &|| {
            polls.set(polls.get() + 1);
            polls.get() >= last
        });
        let diagnostic = interrupted.diagnostic.expect(command);
        assert_eq!(diagnostic.kind, "Interrupted", "{command}");
        assert_eq!(diagnostic.location.source, SOURCE, "{command}");
        value(&mut session, name, Some(original));
    }
}
