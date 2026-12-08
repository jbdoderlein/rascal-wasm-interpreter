use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn relation_functions_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-library/results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [ModuleSource {
        source: "test:///Main.rsc".into(),
        code: "module Main".into(),
    }];
    let mut session = Session::new();
    let mut failures = vec![];
    for (case, reference) in cases.iter().zip(&reference) {
        assert_eq!(case["command"], reference["command"]);
        assert_eq!(reference["passed"], true, "{reference}");
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///relation-library",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!("{}: {result:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn list_relation_index_coexists_with_list_relation_and_map_overloads() {
    let mut session = Session::new();
    for code in [
        "import List;",
        "import ListRelation;",
        "import Relation;",
        "import Map;",
    ] {
        let result = session.evaluate("test:///list-relation-library", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    for code in [
        "index([1,2]) == [0,1];",
        "index([<1,2>,<1,3>,<1,2>]) == (1:{2,3});",
        "index([]) == ();",
        "List::index([<1,2>]) == [0];",
        "ListRelation::index([<1,2>]) == (1:{2});",
        "index({<1,2>}) == (1:{2});",
        "carrier({<1,2>}) == {1,2} && carrier([<1,2>]) == [1,2];",
        "domain((1:2)) == {1} && range((1:2)) == {2};",
    ] {
        let result = session.evaluate("test:///list-relation-library", code);
        assert_eq!(result.value.as_deref(), Some("true"), "{code}: {result:?}");
    }
}
