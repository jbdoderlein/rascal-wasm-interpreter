use rascal_wasm_interpreter::Session;

#[test]
fn map_keys_require_comparable_types() {
    let mut session = Session::new();
    let source = "test:///map-keys";
    for (code, expected) in [
        (
            "int nested(&T x) { map[&T,int] counts=(); void add(&T key){counts[key]=1;} add(x); int read(&T key){return counts[key];} return read(x); }",
            "int nested(&T);",
        ),
        ("nested(4);", "1"),
        (r#"nested("a");"#, "1"),
        ("{map[num,int] m = (1:42); m[1];}", "42"),
        (
            "bool mixed(map[tuple[int,value],int] m, tuple[value,int] t) = m[t]?;",
            "bool mixed(map[tuple[int,value],int], tuple[value,int]);",
        ),
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
    for code in [
        "mixed((<1,1>:42), <1,1>);",
        r#"{map[int,int] m = (1:42); m["1"]?;}"#,
    ] {
        assert_eq!(
            session.evaluate(source, code).diagnostic.unwrap().kind,
            "UnexpectedType",
            "{code}"
        );
    }
}

#[test]
fn collection_addition_and_products_follow_operand_types() {
    let mut session = Session::new();
    for code in [
        "1 + {2,3} == {1,2,3};",
        "1 + {<2,3>} == {1,<2,3>};",
        "[1] + {2} == [1,{2}];",
        "<1,2> + <3> == <1,2,3>;",
        "{<1,2>} * {3} == {<<1,2>,3>};",
        "{3} * {<1,2>} == {<3,<1,2>>};",
        "[<1,2>] * [<3,4>] == [<<1,2>,<3,4>>];",
        r#"{ tuple[int a] left = <1>; tuple[str b] right = <"x">; (left + right).b == "x"; }"#,
    ] {
        let result = session.evaluate("test:///collection-operators", code);
        assert_eq!(result.value.as_deref(), Some("true"), "{code}: {result:?}");
    }
    for code in [
        r#"{ tuple[int a] left = <1>; tuple[str a] right = <"x">; (left + right).a; }"#,
        r#"{ tuple[int a] left = <1>; (left + <"x">).a; }"#,
    ] {
        let result = session.evaluate("test:///collection-operators", code);
        assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredField", "{code}");
    }
}

#[test]
fn return_uses_the_statement_value_or_propagates_its_control_flow() {
    let mut session = Session::new();
    for (definition, call, expected) in [
        ("bool check() {return assert true;}", "check();", "true"),
        ("bool nested() {return return true;}", "nested();", "true"),
        (
            "int choose(bool b) {return if (b) 1; else 2;}",
            "choose(false);",
            "2",
        ),
        ("int change() {int n=0; return n=7;}", "change();", "7"),
    ] {
        let declaration = session.evaluate("test:///return-statement", definition);
        assert!(
            declaration.diagnostic.is_none(),
            "{definition}: {declaration:?}"
        );
        let result = session.evaluate("test:///return-statement", call);
        assert_eq!(
            result.value.as_deref(),
            Some(expected),
            "{call}: {result:?}"
        );
    }
}

#[test]
fn collection_and_statement_cases_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-expression-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-expression-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, expected) in cases.iter().zip(&reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["name"], expected["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if name == "collection-mod-sign" {
            assert_eq!(
                result.diagnostic.as_ref().unwrap().kind,
                "UnsupportedOperation"
            );
            continue;
        }
        if let Some(error) = expected["error"].as_str() {
            let expected_kind = if error == "Throw" {
                "AssertionFailed"
            } else {
                error
            };
            let diagnostic = result
                .diagnostic
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: {result:?}"));
            assert_eq!(diagnostic.kind, expected_kind, "{name}: {result:?}");
            assert_eq!(diagnostic.location.source, source, "{name}");
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                expected["actual"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn positive_modulus_and_literal_bases_use_arbitrary_precision() {
    let mut session = Session::new();
    for (code, expected) in [
        ("<7 mod 3,-7 mod 3>", "<1,2>"),
        ("0x10000000000000000", "18446744073709551616"),
        ("0X2A+052", "84"),
    ] {
        let result = session.evaluate("test:///numeric", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}

#[test]
fn numeric_ranges_keep_jvm_endpoint_types_and_step_values() {
    let mut session = Session::new();
    for code in [
        "[1..3.0] == [1., 2.0];",
        "[1, 2..3.5] == [1., 2., 3.];",
        "[1, 1.5..3] == [1, 1.5, 2.0, 2.5];",
        "[1r2..3r1] == [1r2, 3r2, 5r2];",
        "[1, 3r2..3] == [1, 3r2, 2r, 5r2];",
        "[3.0, 3.0..1.0] == [];",
        "{ num n = 1; [n..3.0] == [1, 2.0]; }",
        "{ list[real] r = [1..3.5]; r == [1., 2.0, 3.0]; }",
    ] {
        let result = session.evaluate("test:///range", code);
        assert_eq!(result.value.as_deref(), Some("true"), "{code}: {result:?}");
    }
    for (code, kind) in [
        ("[1, \"b\"..3];", "UnexpectedType"),
        ("[1r2..3];", "UnsupportedOperation"),
        ("[1..3r1];", "ClassCastException"),
        ("list[real] r = [1, 2..3.5];", "UnexpectedType"),
    ] {
        let result = session.evaluate("test:///range", code);
        assert_eq!(result.diagnostic.unwrap().kind, kind, "{code}");
    }
}
