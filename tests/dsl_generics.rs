use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn constructor_keywords_match_the_pinned_jvm() {
    let modules = [ModuleSource {
        source: "test:///GenericContract.rsc".into(),
        code: include_str!("../experiments/spacetime-dsls/generic-modules/GenericContract.rsc")
            .into(),
    }];
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/generic-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/generic-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, expected) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(expected["passed"], true, "{name}: {expected}");
        assert_eq!(case["command"], expected["command"]);
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["expectedError"].as_str() {
            let error = result.diagnostic.as_ref().expect(name);
            assert_eq!(error.kind, kind, "{name}: {result:?}");
            assert_eq!(error.location.source, modules[0].source);
            let location = expected["errorLocation"].as_str().unwrap();
            let range = location.rsplit_once("|(").unwrap().1;
            let mut parts = range.split(',');
            assert_eq!(
                error.location.offset,
                parts.next().unwrap().parse::<usize>().unwrap()
            );
            assert_eq!(
                error.location.length,
                parts.next().unwrap().parse::<usize>().unwrap()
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

/// A number whose static type is a type parameter operates as the instantiated type of
/// the call. The variable keeps its declared type. Reference: pinned JVM evaluation of
/// the same commands (2026-12-09).
/// `lang::rascal::tests::library::analysis::statistics::RangeUtils::assureRangeTest`
/// depends on this.
#[test]
fn parameter_numbers_operate_as_the_instantiated_type() {
    let mut session = Session::new();
    for (command, expected) in [
        ("&T <: num f1(&T <: num n, &T <: num w) = n / w;", None),
        (
            "&T <: num f2(&T <: num n, &T <: num w) { t = n; return t / w; }",
            None,
        ),
        (
            "&T <: num f3(&T <: num n, &T <: num lo, &T <: num hi) { w = hi - lo; return n / w; }",
            None,
        ),
        (
            "&T <: num f4(&T <: num n, &T <: num w) { t = n; t -= 1; return t / w; }",
            None,
        ),
        ("{ num x = 17; f1(x, 10); }", Some("1.7")),
        ("{ num x = 17; f2(x, 10); }", Some("1.7")),
        ("{ num x = 17; f3(x, 0, 10); }", Some("1.7")),
        ("{ num x = 17; f4(x, 10); }", Some("1.6")),
        ("f1(17, 10);", Some("1")),
    ] {
        let result = session.evaluate("test:///generic-num", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected), "{command}");
        }
    }
}
