use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
#[cfg(target_os = "linux")]
fn benchmark_source_helpers_match_jvm_observations() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/benchmark-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/benchmark-library/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///BenchmarkChecks.rsc".into(),
            code: include_str!("../experiments/benchmark-library/BenchmarkChecks.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{observation}");
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///benchmark",
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case["name"]);
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn jvm_only_operations_fail_on_call_and_preserve_the_session() {
    let mut session = Session::new();
    let imported = session.evaluate("test:///benchmark", "import util::Benchmark;");
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    let imported = session.evaluate("test:///benchmark", "int kept=42;");
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    for code in [
        "heapDump(|memory:///heap|);",
        "heapDump(|memory:///heap|,live=false);",
        "getFreeMemory();",
        "getTotalMemory();",
        "getMaxMemory();",
        "getUsedMemory();",
        "getMaxFreeMemory();",
        "gc();",
    ] {
        let result = session.evaluate("test:///benchmark-unsupported", code);
        let diagnostic = result.diagnostic.expect(code);
        assert_eq!(
            diagnostic.kind, "UnsupportedOperation",
            "{code}: {diagnostic:?}"
        );
        assert!(
            diagnostic.location.source.ends_with("Benchmark.rsc"),
            "{diagnostic:?}"
        );
        assert_eq!(
            session
                .evaluate("test:///recovery", "kept;")
                .value
                .as_deref(),
            Some("42")
        );
    }
}

#[test]
fn a_failing_measured_closure_keeps_its_error() {
    let mut session = Session::new();
    let setup = session.evaluate("test:///benchmark", "import util::Benchmark;");
    assert!(setup.diagnostic.is_none(), "{setup:?}");
    let setup = session.evaluate("test:///benchmark", "void bad(){ throw 7; }");
    assert!(setup.diagnostic.is_none(), "{setup:?}");
    for code in [
        "realTimeOf(bad);",
        "cpuTimeOf(bad);",
        "benchmark((\"bad\":bad));",
    ] {
        if code.starts_with("cpuTime") && !cfg!(target_os = "linux") {
            continue;
        }
        let result = session.evaluate("test:///benchmark-failure", code);
        assert_eq!(result.diagnostic.expect(code).kind, "Throw");
    }
}
