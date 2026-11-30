use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn join_uses_the_pinned_relation_product() {
    let mut session = Session::new();
    let source = "test:///relation-join";
    for code in [
        "{<1,2>} join {<2,3>} == {<1,2,2,3>}",
        "{<1,2>} join {3,4} == {<1,2,3>,<1,2,4>}",
        "{1,2,3} join {2} == {<1,2>,<2,2>,<3,2>}",
        "{<1,2>} join {} == {} && {} join {<2,3>} == {}",
        "[<1,2>,<1,2>] join [<3,4>,<5,6>] == [<1,2,3,4>,<1,2,5,6>,<1,2,3,4>,<1,2,5,6>]",
        "[<1,2>,<1,2>] join [3,4] == [<1,2,3>,<1,2,4>,<1,2,3>,<1,2,4>]",
        "{ rel[int a,int b] r={<1,2>}; (r join r)<0> == {1}; }",
        "{ rel[int,int] e={}; (e join {<1,2>})<1> == {}; }",
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
    let result = session.evaluate(source, "[1] join [<2,3>]");
    let diagnostic = result.diagnostic.expect("list join list relation");
    assert_eq!(diagnostic.kind, "UnsupportedOperation");
    assert_eq!(diagnostic.location.source, source);
    assert_eq!(diagnostic.location.offset, 13);
    assert_eq!(diagnostic.location.length, 1);

    let result = session.evaluate(source, "{1} join {<2,3>}");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
}

#[test]
fn pinned_relation_cases() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relations/cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if let Some(error) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, error, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count()
            );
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
fn unchanged_lcs_source_computes_a_diff() {
    let modules = vec![ModuleSource {
        source: "test:///salix/util/LCS.rsc".into(),
        code: include_str!("../libraries/salix/src/salix/util/LCS.rsc").into(),
    }];
    let mut session = Session::new();
    let polls = Cell::new(0);
    let result=session.evaluate_workspace_with_interrupt("test:///lcs",r#"getDiff(lcsMatrix([1,2],[1,3],bool(int a,int b){return a==b;}),[1,2],[1,3],2,2,bool(int a,int b){return a==b;})==[same(1,1),remove(2,1),add(3,1)];"#,&modules[0].source,&modules,&||{polls.set(polls.get()+1);polls.get()>5_000_000});
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref(), Some("true"));
}

#[test]
fn unchanged_index_and_lcs_sources_execute() {
    let suite: serde_json::Value =
        serde_json::from_str(include_str!("../experiments/relations/source-checks.json")).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    let mut session = Session::new();
    for case in suite["cases"].as_array().unwrap() {
        let polls = Cell::new(0);
        let result = session.evaluate_workspace_with_interrupt(
            "test:///relations-source",
            case["code"].as_str().unwrap(),
            suite["active"].as_str().unwrap(),
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 20_000_000
            },
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.result.value.as_deref(), Some("true"));
    }
}

#[test]
fn product_interruption_preserves_bindings() {
    let mut session = Session::new();
    for code in ["int kept=7;", "list[int] xs=[0..1000];"] {
        assert!(session
            .evaluate("test:///relation-interrupt", code)
            .diagnostic
            .is_none());
    }
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///relation-interrupt", "xs*xs;", &|| {
        polls.set(polls.get() + 1);
        polls.get() > 20_000
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///relation-interrupt", "kept;")
            .value
            .as_deref(),
        Some("7")
    );
    assert_eq!(
        session
            .evaluate("test:///relation-interrupt", "xs[999];")
            .value
            .as_deref(),
        Some("999")
    );
}
