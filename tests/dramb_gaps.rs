//! Language gaps found by the Dr Ambiguity probe. The JVM observations are in experiments/dramb-gaps.
use rascal_wasm_interpreter::{ModuleSource, Session};

fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///GapSyntax.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapSyntax.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapTagged.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapTagged.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapAttr.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapAttr.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapWeight.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapWeight.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapVisSyn.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapVisSyn.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapVisMid.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapVisMid.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///GapVisMain.rsc".into(),
            code: include_str!("../experiments/dramb-gaps/GapVisMain.rsc").into(),
        },
    ]
}

/// Case-name prefixes of the gaps that this runtime implements. Other cases are open work.
/// See experiments/dramb-gaps/README.md.
const IMPLEMENTED: &[&str] = &["tag-", "unset-", "rand-", "lub-", "hide-", "take-", "amb-", "enum-", "kwtype-", "setmap-", "anti-", "order-", "ptx-", "dt-", "kwarg-", "fmt-", "esc-", "vis-", "fmtg-"];

/// Each case either has the JVM `expected` value or a `nativeError` diagnostic kind.
/// A `nativeError` case also records the JVM error in the reference results.
#[test]
fn dramb_gaps_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/dramb-gaps/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/dramb-gaps/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let dump = std::env::var_os("DRAMB_GAPS_DUMP").is_some();
    let modules = modules();
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, observed) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observed["command"], "{name}");
        assert_eq!(observed["passed"], true, "{name}: {observed}");
        // ReferenceProbe starts a new evaluator for a freshSession case.
        if case["freshSession"] == true {
            session = Session::new();
        }
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        let actual = match &result.diagnostic {
            Some(d) => format!("!{}: {}", d.kind, d.message),
            None => result.value.clone().unwrap_or_else(|| "void".into()),
        };
        let ok = match case["nativeError"].as_str() {
            Some(kind) => result.diagnostic.as_ref().is_some_and(|d| d.kind == kind),
            None => result.diagnostic.is_none() && Some(actual.as_str()) == case["expected"].as_str(),
        };
        if dump {
            println!("{} {name} | {}", if ok { "PASS" } else { "FAIL" }, actual.replace('\n', "\\n"));
        }
        if !ok && IMPLEMENTED.iter().any(|prefix| name.starts_with(prefix)) {
            failures.push(format!("{name}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
