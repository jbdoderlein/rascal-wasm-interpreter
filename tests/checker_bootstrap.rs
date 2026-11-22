use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};

fn sources() -> Vec<ModuleSource> {
    [
        (
            "BootstrapBase",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapBase.rsc"),
        ),
        (
            "BootstrapImport",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapImport.rsc"),
        ),
        (
            "BootstrapExtend",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapExtend.rsc"),
        ),
        (
            "BootstrapComment",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapComment.rsc"),
        ),
        (
            "BootstrapString",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapString.rsc"),
        ),
        (
            "BootstrapOrdinary",
            include_str!("../experiments/official-module-trees/bootstrap-BootstrapOrdinary.rsc"),
        ),
    ]
    .into_iter()
    .map(|(name, code)| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: code.into(),
    })
    .collect()
}
fn evaluate(
    session: &mut Session,
    modules: &[ModuleSource],
    active: &str,
    code: &str,
) -> Evaluation {
    session
        .evaluate_workspace_with_interrupt(
            "test:///bootstrap-command",
            code,
            &format!("workspace:///{active}.rsc"),
            modules,
            &|| false,
        )
        .result
}
fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected));
}

#[test]
fn tagged_modules_and_explicit_parse_match_jvm_values() {
    let modules = sources();
    let records: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/bootstrap-reference-results.json"
    ))
    .unwrap();
    assert_eq!(records.len(), 11);
    assert!(records.iter().all(|r| r["passed"] == true));
    let mut session = Session::new();
    value(
        evaluate(&mut session, &modules, "BootstrapBase", "answer();"),
        "42",
    );
    value(
        evaluate(&mut session, &modules, "BootstrapBase", "explicitParse();"),
        "\"x\"",
    );
    let grammar = session.evaluate(
        "test:///shell-grammar",
        r#"syntax ShellLetter = letter: "x";"#,
    );
    assert!(grammar.diagnostic.is_none(), "{grammar:?}");
    value(
        evaluate(
            &mut session,
            &modules,
            "BootstrapBase",
            "((ShellLetter) `x`) is letter;",
        ),
        "true",
    );
    for (name, answer) in [
        ("BootstrapExtend", "42"),
        ("BootstrapComment", "43"),
        ("BootstrapOrdinary", "44"),
    ] {
        value(evaluate(&mut session, &modules, name, "answer();"), answer);
    }
    value(
        evaluate(&mut session, &modules, "BootstrapString", "getMarker();"),
        "\"@bootstrapParser\"",
    );
}

#[test]
fn bootstrap_concrete_syntax_is_explicitly_unsupported_and_not_a_user_grammar_parse() {
    // The JVM checks concrete fragments during module import. This runtime checks
    // them during evaluation. These checks cover the explicit runtime limit.
    for marker in [
        "@bootstrapParser\n",
        "// @bootstrapParser\n",
        "str marker=\"@bootstrapParser\";\n",
    ] {
        let code = if marker.starts_with("str") {
            format!("module Base\n{marker}")
        } else {
            format!("{marker}module Base\n")
        } + "syntax Item = item: \"x\"; Item make()=(Item) `x`; bool matches(Item n)=(Item) `x` := n;";
        let mut modules = vec![ModuleSource {
            source: "workspace:///Base.rsc".into(),
            code,
        }];
        let mut session = Session::new();
        let result = evaluate(&mut session, &modules, "Base", "make();");
        let diagnostic = result
            .diagnostic
            .expect("The fixed parser path is unavailable.");
        assert_eq!(diagnostic.kind, "UnsupportedOperation");
        assert_eq!(diagnostic.location.source, "workspace:///Base.rsc");
        assert!(diagnostic.message.contains("fixed Rascal grammar"));
        value(session.evaluate("test:///recovery", "1+1;"), "2");
        value(
            evaluate(&mut session, &modules, "Base", r#""<(Item) `x`>";"#),
            "\"x\"",
        );
        let pattern = evaluate(&mut session, &modules, "Base", "matches((Item) `x`);");
        assert_eq!(pattern.diagnostic.unwrap().kind, "UnsupportedOperation");
        for (kind, expected_error) in [("import", false), ("extend", true)] {
            modules.truncate(1);
            modules.push(ModuleSource {
                source: "workspace:///Main.rsc".into(),
                code: format!("module Main {kind} Base; Item local()=(Item) `x`;"),
            });
            let result = evaluate(&mut session, &modules, "Main", r#""<local()>";"#);
            if expected_error {
                assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
            } else {
                value(result, "\"x\"");
            }
        }
    }
}

#[test]
fn retained_closures_keep_their_bootstrap_flag_after_reload() {
    let mut session = Session::new();
    let mut modules = vec![ModuleSource {
        source: "workspace:///Base.rsc".into(),
        code: "@bootstrapParser module Base syntax Item = item: \"x\"; Item make()=(Item) `x`;"
            .into(),
    }];
    let saved = evaluate(&mut session, &modules, "Base", "saved=make;");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    modules[0].code = modules[0].code.replace("@bootstrapParser ", "");
    value(
        evaluate(&mut session, &modules, "Base", r#""<make()>";"#),
        "\"x\"",
    );
    let retained = session.evaluate("test:///retained", "saved();");
    assert_eq!(retained.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(
        session.evaluate("test:///recovery", r#""<make()>";"#),
        "\"x\"",
    );
    modules[0].code.insert_str(0, "@bootstrapParser ");
    modules[0].code.push_str("public int broken=missing;");
    let failed = evaluate(&mut session, &modules, "Base", "saved=make;");
    assert_eq!(failed.diagnostic.unwrap().kind, "UndeclaredVariable");
    value(
        session.evaluate("test:///after-failed-reload", r#""<make()>";"#),
        "\"x\"",
    );
}
