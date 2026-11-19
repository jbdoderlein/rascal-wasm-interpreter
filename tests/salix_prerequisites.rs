use rascal_wasm_interpreter::Session;
use serde_json::Value;

#[test]
fn prerequisites_match_the_pinned_jvm() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/salix-prerequisites-cases.json"
    ))
    .unwrap();
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/salix-prerequisites-results.json"
    ))
    .unwrap();
    let extra_cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/salix-prerequisites-extra-cases.json"
    ))
    .unwrap();
    let extra_reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/salix-prerequisites-extra-results.json"
    ))
    .unwrap();
    let mut cases = cases;
    let mut reference = reference;
    cases.extend(extra_cases);
    reference.extend(extra_reference);
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{name}");
        if case["freshSession"] == true {
            session.reset();
        }
        let actual = session.evaluate(&format!("test:///repl/{name}"), code);
        let kind = match expected["error"].as_str() {
            Some("Throw") => case["expectedLanguageError"]
                .as_str()
                .map(|s| s.split('(').next().unwrap()),
            Some("ClassCastException") => Some("UnexpectedType"),
            Some("ParseError") => Some("UnsupportedSyntax"),
            x => x,
        };
        if let Some(diagnostic) = &actual.diagnostic {
            let source = diagnostic.location.source.as_str();
            let source_case = cases
                .iter()
                .find(|c| format!("test:///repl/{}", c["name"].as_str().unwrap()) == source)
                .expect("A diagnostic identifies a submitted source.");
            assert!(
                diagnostic.location.offset + diagnostic.location.length
                    <= source_case["command"].as_str().unwrap().chars().count(),
                "{name}: {diagnostic:?}"
            );
            assert!(
                diagnostic.location.begin.line >= 1
                    && diagnostic.location.end.line >= diagnostic.location.begin.line
            );
        }
        if let Some(kind) = kind {
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn success(session: &mut Session, code: &str) -> rascal_wasm_interpreter::Evaluation {
    let result = session.evaluate("test:///prerequisite-integration", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result
}
#[test]
fn generic_module_callbacks_and_keyword_closures_keep_their_original_environment() {
    let mut session = Session::new();
    let module="module Prerequisites alias App[&T]=tuple[str id,&T() read,&T(int) step]; data Box[&T](str origin=\"local\")=box(&T val); int base=10; data Handler=handler(int(int) f=int(int n){return base+n;}); App[int] make(str id,int initial=0,int step=1){int model=initial;int read()=model;int move(int n){model+=step*n;return model;}return <id,read,move>;} str describe(box(int n,origin=str label))=\"<label>:<n>\"; default str describe(value _) = \"other\";";
    let loaded = session.evaluate_workspace_with_interrupt(
        "test:///app-command",
        "App[int] app=make(\"root\",initial=2,step=3);",
        "workspace:///Prerequisites.rsc",
        &[rascal_wasm_interpreter::ModuleSource {
            source: "workspace:///Prerequisites.rsc".into(),
            code: module.into(),
        }],
        &|| false,
    );
    assert!(loaded.result.diagnostic.is_none(), "{loaded:?}");
    assert_eq!(
        success(&mut session, "<app.step(2),app.read(),describe(box(4))>;")
            .value
            .as_deref(),
        Some("<8,8,\"local:4\">")
    );
    success(&mut session, "int(int) kept=handler().f;");
    let result = session.evaluate_workspace_with_interrupt(
        "test:///app-command",
        "kept(2);",
        "workspace:///Prerequisites.rsc",
        &[rascal_wasm_interpreter::ModuleSource {
            source: "workspace:///Prerequisites.rsc".into(),
            code: "module Prerequisites int base=100;".into(),
        }],
        &|| false,
    );
    assert_eq!(result.result.value.as_deref(), Some("12"), "{result:?}");
    assert_eq!(
        success(&mut session, "app.step(1);").value.as_deref(),
        Some("11")
    );
}
#[test]
fn interrupted_defaults_restore_scopes_and_keep_completed_writes() {
    use std::cell::Cell;
    let mut session = Session::new();
    success(&mut session, "int hits=0;");
    success(
        &mut session,
        "int wait(){hits+=1;while(true){hits+=0;}return 0;}",
    );
    success(&mut session, "int work(int n=wait())=n;");
    let count = Cell::new(0);
    let result =
        session.evaluate_with_interrupt("test:///default-interrupt", "work() ? 9;", &|| {
            count.set(count.get() + 1);
            count.get() > 20000
        });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(success(&mut session, "hits;").value.as_deref(), Some("1"));
    assert_eq!(
        success(&mut session, "work(n=7);").value.as_deref(),
        Some("7")
    );
    assert_eq!(
        success(&mut session, "(str(){&T id(&T x)=x;return id(\"ok\");})();")
            .value
            .as_deref(),
        Some("\"ok\"")
    );
}
#[test]
fn interrupted_formal_pattern_search_is_lazy_and_recoverable() {
    use std::cell::Cell;
    let mut session = Session::new();
    success(
        &mut session,
        "set[int] many={0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19};",
    );
    success(&mut session, "int seen=0;");
    success(
        &mut session,
        "int search({*int left,*int right}){seen+=1;fail search;}",
    );
    let count = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///formal-search", "search(many);", &|| {
        count.set(count.get() + 1);
        count.get() > 40000
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        success(&mut session, "seen>0;").value.as_deref(),
        Some("true")
    );
    assert_eq!(
        success(
            &mut session,
            "(int(){int f(int xs...,int n=2)=(0|it+x|x<-xs)+n;return f(1,2,n=3);})();"
        )
        .value
        .as_deref(),
        Some("6")
    );
}
#[test]
fn recursive_generic_keyword_and_pattern_calls_reach_the_resource_guard() {
    let mut session = Session::new();
    for (definition, call) in [
        ("&T generic(&T n)=generic(n);", "generic(0);"),
        ("int keyed(int n=0)=keyed(n=n+1);", "keyed();"),
        ("int pattern([int n])=pattern([n+1]);", "pattern([0]);"),
        ("list[value] nested(int n)=[nested(n+1)];", "nested(0);"),
    ] {
        success(&mut session, definition);
        assert_eq!(
            session
                .evaluate("test:///recursive-prerequisite", call)
                .diagnostic
                .unwrap()
                .kind,
            "ResourceLimit",
            "{call}"
        );
    }
    assert_eq!(success(&mut session, "1+1;").value.as_deref(), Some("2"));
}
