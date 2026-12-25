use super::*;
use serde_json::{json, Value as Json};

fn canonical(value: &Value) -> Json {
    match value {
        Value::Integer(n) => json!({"integer":n.to_string()}),
        Value::String(s) => json!({"string":s}),
        Value::Boolean(b) => json!({"bool":b}),
        Value::Location(_) => json!({"location":value.display()}),
        Value::List(xs) => json!({"list":xs.iter().map(canonical).collect::<Vec<_>>()}),
        Value::Tuple(xs) => json!({"tuple":xs.iter().map(canonical).collect::<Vec<_>>()}),
        Value::Set(xs) => {
            let mut items: Vec<_> = xs.iter().map(canonical).collect();
            items.sort_by_key(Json::to_string);
            json!({"set":items})
        }
        Value::Map(xs) => {
            let mut items: Vec<_> = xs
                .iter()
                .map(|(a, b)| json!([canonical(a), canonical(b)]))
                .collect();
            items.sort_by_key(Json::to_string);
            json!({"map":items})
        }
        Value::Data {
            datatype,
            constructor,
            fields,
            keywords,
            ..
        } => {
            let mut result = json!({"datatype":datatype,"constructor":constructor,"children":fields.iter().map(canonical).collect::<Vec<_>>()});
            if !keywords.is_empty() {
                result["keywords"] = json!(keywords
                    .iter()
                    .map(|(k, v)| (k.clone(), canonical(v)))
                    .collect::<BTreeMap<_, _>>());
            }
            result
        }
        Value::Node {
            name,
            children,
            keywords,
        } => {
            let mut result = json!({"constructor":name,"children":children.iter().map(canonical).collect::<Vec<_>>()});
            if !keywords.is_empty() {
                result["keywords"] = json!(keywords
                    .iter()
                    .map(|(k, v)| (k.clone(), canonical(v)))
                    .collect::<BTreeMap<_, _>>());
            }
            result
        }
        _ => panic!("Unexpected public tree value"),
    }
}

fn normalize(value: &mut Json) {
    match value {
        Json::Object(fields) => {
            for value in fields.values_mut() {
                normalize(value);
            }
            for name in ["set", "map"] {
                if let Some(Json::Array(items)) = fields.get_mut(name) {
                    items.sort_by_key(Json::to_string);
                }
            }
        }
        Json::Array(items) => {
            for item in items {
                normalize(item);
            }
        }
        _ => {}
    }
}

fn difference(actual: &Json, expected: &Json, path: &str) -> Option<String> {
    match (actual, expected) {
        (Json::Object(a), Json::Object(b)) if a.keys().eq(b.keys()) => a
            .iter()
            .find_map(|(key, value)| difference(value, &b[key], &format!("{path}.{key}"))),
        (Json::Array(a), Json::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(i, (a, b))| difference(a, b, &format!("{path}[{i}]"))),
        _ if actual == expected => None,
        _ => Some(format!(
            "{path}: actual={} expected={}",
            actual.to_string().chars().take(220).collect::<String>(),
            expected.to_string().chars().take(220).collect::<String>()
        )),
    }
}

#[test]
fn official_module_corpus_matches_complete_jvm_trees() {
    use std::cell::Cell;
    let corpus: Vec<Json> = serde_json::from_str(include_str!(
        "../../experiments/official-module-trees/module-corpus.json"
    ))
    .unwrap();
    let reference: Vec<Json> = serde_json::from_str(include_str!(
        "../../experiments/official-module-trees/module-reference-results.json"
    ))
    .unwrap();
    assert_eq!(corpus.len(), reference.len());
    let sources=vec![ModuleSource {
        source:"workspace:///TreeProbe.rsc".into(),
        code:r#"module TreeProbe
        import ParseTree;
        import lang::rascal::\syntax::Rascal;
        Tree parseModule(str input,loc origin)=parse(#Module,input,origin);
        Tree parseStart(str input,loc origin)=parse(#start[Module],input,origin);
        bool inspectModule(Module m)=Module n := m && n is \default && n has header && n has body && "<n.header.name>"=="Tiny";
        "#.into(),
    },ModuleSource {
        source:"stdlib:///lang/rascal/syntax/Rascal.rsc".into(),
        code:include_str!("../../stdlib/lang/rascal/syntax/Rascal.rsc").into(),
    }];
    let mut session = Session::new();
    let mut failures = Vec::new();
    let mut records = Vec::new();
    for (index, (case, reference)) in corpus.iter().zip(&reference).enumerate() {
        for key in ["name", "entry", "uri", "sourceSha256"] {
            assert_eq!(case[key], reference[key]);
        }
        let name = format!(
            "{}:{}",
            case["name"].as_str().unwrap(),
            case["entry"].as_str().unwrap()
        );
        let function = if case["entry"] == "Module" {
            "parseModule"
        } else {
            "parseStart"
        };
        let code = format!(
            "actual{index}={function}({},|{}|);",
            serde_json::to_string(case["source"].as_str().unwrap()).unwrap(),
            case["uri"].as_str().unwrap()
        );
        let polls = Cell::new(0);
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///tree-comparison",
                &code,
                &sources[0].source,
                &sources,
                &|| {
                    polls.set(polls.get() + 1);
                    polls.get() > 10_000_000
                },
            )
            .result;
        let mut error = None;
        if case["accepted"] == false {
            match result.diagnostic {
                Some(d) if d.kind == "ParseError" => {
                    let l = d.location;
                    let location = format!(
                        "|{}|({},{},<{},{}>,<{},{}>)",
                        l.source,
                        l.offset,
                        l.length,
                        l.begin.line,
                        l.begin.column,
                        l.end.line,
                        l.end.column
                    );
                    if reference["exception"]["children"][0]["location"] != location {
                        error = Some(format!("error location: {location}"));
                    }
                }
                other => error = Some(format!("expected ParseError, received {other:?}")),
            }
        } else if let Some(d) = result.diagnostic {
            error = Some(format!("unexpected diagnostic {d:?}"));
        } else {
            let value = &session.scopes.get(0).bindings[format!("actual{index}").as_str()].value;
            if value.ty().name() != reference["type"].as_str().unwrap() {
                error = Some(format!("syntax type: {}", value.ty().name()));
            }
            let actual = canonical(value);
            let mut expected = reference["tree"].clone();
            normalize(&mut expected);
            if let Some(diff) = difference(&actual, &expected, "tree") {
                std::fs::write(
                    format!("target/module-tree-{index}-native.json"),
                    serde_json::to_string_pretty(&actual).unwrap(),
                )
                .unwrap();
                error = Some(diff);
            }
            if function == "parseModule" {
                let inspected = session.evaluate(
                    "test:///tree-inspection",
                    &format!("inspectModule(actual{index});"),
                );
                if inspected.diagnostic.is_some() || inspected.value.as_deref() != Some("true") {
                    error = Some(format!("function inspection: {inspected:?}"));
                }
            }
        }
        if let Some(error) = &error {
            failures.push(format!("{name}: {error}"));
        }
        records.push(json!({"name":case["name"],"entry":case["entry"],"passed":error.is_none(),"difference":error,"polls":polls.get()}));
    }
    std::fs::write(
        "target/module-native-checks.json",
        serde_json::to_string_pretty(&records).unwrap(),
    )
    .unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
