use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};
fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///InlineCases.rsc".into(),
            code: include_str!("../experiments/inline-parsing/InlineCases.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///BootstrapInline.rsc".into(),
            code: include_str!("../experiments/inline-parsing/BootstrapInline.rsc").into(),
        },
    ]
}
fn session() -> Session {
    let mut session = Session::new();
    session.set_resource_reader(
        ProjectFileReader::new(
            [(
                "inline".into(),
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("experiments/inline-parsing/fixtures"),
            )]
            .into(),
        )
        .unwrap(),
    );
    session
}
#[test]
fn inline_parsing_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/inline-parsing/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/inline-parsing/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = session();
    let modules = modules();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["expectedError"].as_str() {
            let diagnostic = result.diagnostic.unwrap();
            assert_eq!(diagnostic.kind, kind, "{name}");
            if let Some(location) = observed["errorLocation"].as_str() {
                let fields: Vec<_> = location.split("|(").nth(1).unwrap().split(',').collect();
                assert_eq!(
                    diagnostic.location.length,
                    fields[1].parse::<usize>().unwrap(),
                    "{name}"
                );
                if name == "non-syntax-target" {
                    assert_eq!(diagnostic.location.source, source);
                    assert_eq!(diagnostic.location.offset, 0);
                } else {
                    assert!(diagnostic.location.source.ends_with("InlineCases.rsc"));
                }
            }
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn interrupting_cold_inline_preparation_preserves_effects_and_recovers() {
    use std::cell::Cell;
    let mut session = Session::new();
    let source = "workspace:///InterruptInline.rsc";
    let code="@bootstrapParser module InterruptInline syntax Module=local:\"@@\"; int effects=0; bool run(){effects+=1;Module tree=[Module] \"module DummyModule\";return tree has header;} int count()=effects;";
    let modules = [ModuleSource {
        source: source.into(),
        code: code.into(),
    }];
    let setup = session
        .evaluate_workspace_with_interrupt("test:///inline-setup", "1;", source, &modules, &|| {
            false
        })
        .result;
    assert!(setup.diagnostic.is_none(), "{setup:?}");
    let polls = Cell::new(0);
    let stopped = session.evaluate_with_interrupt("test:///inline-stop", "run();", &|| {
        polls.set(polls.get() + 1);
        polls.get() >= 50000
    });
    assert_eq!(stopped.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///inline-effects", "count();")
            .value
            .as_deref(),
        Some("1")
    );
    let retry = session.evaluate("test:///inline-retry", "run();");
    assert!(retry.diagnostic.is_none(), "{retry:?}");
    assert_eq!(retry.value.as_deref(), Some("true"));
    assert_eq!(
        session
            .evaluate("test:///inline-effects", "count();")
            .value
            .as_deref(),
        Some("2")
    );
}

#[test]
fn retained_inline_functions_keep_their_defining_grammar_after_reload() {
    let mut session = Session::new();
    let mut modules=[ModuleSource{source:"workspace:///ChangingInline.rsc".into(),code:"@bootstrapParser module ChangingInline syntax Module=local:\"@@\"; bool make(){Module tree=[Module] \"module DummyModule\";return tree has header;}".into()}];
    fn run(
        session: &mut Session,
        modules: &[ModuleSource],
        code: &str,
    ) -> rascal_wasm_interpreter::Evaluation {
        session
            .evaluate_workspace_with_interrupt(
                "test:///inline-reload",
                code,
                &modules[0].source,
                modules,
                &|| false,
            )
            .result
    }
    let saved = run(&mut session, &modules, "saved=make;");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    assert_eq!(
        run(&mut session, &modules, "make();").value.as_deref(),
        Some("true")
    );
    modules[0].code = modules[0]
        .code
        .replace("@bootstrapParser ", "")
        .replace("module DummyModule", "@@")
        .replace("tree has header", "tree is local");
    for command in ["make();", "saved();"] {
        let result = run(&mut session, &modules, command);
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some("true"));
    }
    session.reset();
    assert_eq!(
        run(&mut session, &modules, "make();").value.as_deref(),
        Some("true")
    );
    assert_eq!(
        session
            .evaluate("test:///inline-reset", "saved;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn ambiguous_input_returns_a_forest() {
    let mut session = Session::new();
    let modules = [ModuleSource {
        source: "workspace:///AmbInline.rsc".into(),
        code: "module AmbInline syntax Amb=first:\"x\"|second:\"x\";".into(),
    }];
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///inline-ambiguous",
            "[Amb] \"x\";",
            &modules[0].source,
            &modules,
            &|| false,
        )
        .result;
    // Expression.AsType parses with allowAmbiguity=true.
    assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
    assert!(result.value.unwrap().starts_with("amb("));
}
#[test]
fn a_changed_grammar_makes_the_kept_parsers_invalid() {
    let mut session = Session::new();
    // Run each command two times. The second run uses the kept parser.
    let mut check = |code: &str, expected: &str| {
        for _ in 0..2 {
            let result = session.evaluate("test:///parsers", code);
            let actual = match result.diagnostic {
                Some(diagnostic) => diagnostic.kind,
                None => result.value.unwrap_or_default(),
            };
            let actual = match actual.starts_with("type(") {
                true => "a type".into(),
                false => actual,
            };
            assert_eq!(actual, expected, "{code}");
        }
    };
    check("import ParseTree;", "");
    check("syntax E = \"a\";", "");
    check("syntax F = \"f\" E;", "");
    check("\"<[E] \"a\">\";", "\"a\"");
    check("\"<[F] \"fa\">\";", "\"fa\"");
    check("[E] \"b\";", "ParseError");
    check("old = #F;", "a type");
    check("\"<parse(old, \"fa\")>\";", "\"fa\"");
    check("syntax E = \"b\";", "");
    check("\"<[E] \"b\">\";", "\"b\"");
    check("\"<[F] \"fb\">\";", "\"fb\"");
    check("\"<parse(#F, \"fb\")>\";", "\"fb\"");
    // A reified type keeps its own grammar.
    check("parse(old, \"fb\");", "ParseError");
    check("\"<parse(old, \"fa\")>\";", "\"fa\"");
}
