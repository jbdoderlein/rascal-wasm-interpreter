use rascal_wasm_interpreter::{ModuleSource, Session};

fn sources() -> Vec<ModuleSource> {
    let mut result = vec![ModuleSource {
        source: "workspace:///Shell.rsc".into(),
        code: "module Shell".into(),
    }];
    for (name, code) in [
        (
            "FixedQuotes",
            include_str!("../experiments/official-module-trees/bootstrap-concrete-FixedQuotes.rsc"),
        ),
        (
            "IsolatedQuote",
            include_str!(
                "../experiments/official-module-trees/bootstrap-concrete-IsolatedQuote.rsc"
            ),
        ),
        (
            "QuoteImport",
            include_str!("../experiments/official-module-trees/bootstrap-concrete-QuoteImport.rsc"),
        ),
        (
            "QuoteExtend",
            include_str!("../experiments/official-module-trees/bootstrap-concrete-QuoteExtend.rsc"),
        ),
    ] {
        result.push(ModuleSource {
            source: format!("workspace:///{name}.rsc"),
            code: code.into(),
        });
    }
    result
}

#[test]
fn bootstrap_quotations_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/bootstrap-concrete-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/bootstrap-concrete-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let sources = sources();
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn retained_bootstrap_closures_keep_the_fixed_parser_after_reload() {
    let mut session = Session::new();
    let mut modules=vec![ModuleSource{
        source:"workspace:///ChangingQuote.rsc".into(),
        code:"@bootstrapParser module ChangingQuote import ParseTree; syntax Expression=local:\"@@\"; Expression make()=(Expression) `1 + 2`;".into(),
    }];
    let evaluate = |session: &mut Session, modules: &[ModuleSource], code: &str| {
        session
            .evaluate_workspace_with_interrupt(
                "test:///quote-reload",
                code,
                &modules[0].source,
                modules,
                &|| false,
            )
            .result
    };
    let saved = evaluate(&mut session, &modules, "saved=make;");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    let first = evaluate(&mut session, &modules, "make() is addition;");
    assert_eq!(first.value.as_deref(), Some("true"));
    modules[0].code = modules[0]
        .code
        .replace("@bootstrapParser ", "")
        .replace("`1 + 2`", "`@@`");
    let current = evaluate(&mut session, &modules, "make() is local;");
    assert!(current.diagnostic.is_none(), "{current:?}");
    assert_eq!(current.value.as_deref(), Some("true"));
    let retained = session.evaluate("test:///retained-quote", "saved() is addition;");
    assert!(retained.diagnostic.is_none(), "{retained:?}");
    assert_eq!(retained.value.as_deref(), Some("true"));
}

#[test]
fn interrupting_fixed_grammar_preparation_preserves_context_and_recovers() {
    use std::cell::Cell;
    let modules = sources();
    let active = "workspace:///IsolatedQuote.rsc";
    let mut session = Session::new();
    let initial = session
        .evaluate_workspace_with_interrupt(
            "test:///quote-setup",
            "int preserved=41;",
            active,
            &modules,
            &|| false,
        )
        .result;
    assert!(initial.diagnostic.is_none(), "{initial:?}");
    let polls = Cell::new(0);
    let stopped = session
        .evaluate_workspace_with_interrupt(
            "test:///quote-stop",
            "fixedQuote();",
            active,
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() >= 5000
            },
        )
        .result;
    assert_eq!(stopped.diagnostic.unwrap().kind, "Interrupted");
    let preserved = session.evaluate("test:///quote-preserved", "preserved;");
    assert_eq!(preserved.value.as_deref(), Some("41"));
    let recovered = session
        .evaluate_workspace_with_interrupt(
            "test:///quote-retry",
            "fixedPattern();",
            active,
            &modules,
            &|| false,
        )
        .result;
    assert!(recovered.diagnostic.is_none(), "{recovered:?}");
    assert_eq!(recovered.value.as_deref(), Some("true"));
    session.reset();
    let reset = session
        .evaluate_workspace_with_interrupt(
            "test:///quote-reset",
            "fixedPattern();",
            active,
            &modules,
            &|| false,
        )
        .result;
    assert!(reset.diagnostic.is_none(), "{reset:?}");
    assert_eq!(reset.value.as_deref(), Some("true"));
    assert_eq!(
        session
            .evaluate("test:///reset-binding", "preserved;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}
