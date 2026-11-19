use rascal_wasm_interpreter::{ModuleSource, Session, Source, Span};
use serde_json::Value;
use std::path::Path;

const ACTIVE_SOURCE: &str = "workspace:///Main.rsc";
const COMMAND_SOURCE: &str = "test:///module-dependency-reference";

fn dependency_sources() -> Vec<ModuleSource> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("experiments/reference/modules/deps");
    let mut paths: Vec<_> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rsc"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let code = std::fs::read_to_string(&path).unwrap();
            // This native subset excludes the unsupported descendant pattern.
            let code = if path.file_stem().unwrap() == "UseShared" {
                code.lines()
                    .filter(|line| !line.starts_with("bool sharedAlternatives()"))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                code
            };
            ModuleSource {
                source: format!(
                    "workspace:///deps/{}",
                    path.file_name().unwrap().to_str().unwrap()
                ),
                code,
            }
        })
        .collect()
}

fn reference_cases(imports: &str, names: &[&str]) {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/module-reification-cases.json"
    ))
    .unwrap();
    let observations: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/module-reification-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let dependencies = dependency_sources();
    let mut failures = Vec::new();
    for name in names {
        let index = cases.iter().position(|case| case["name"] == *name).unwrap();
        let case = &cases[index];
        let expected = &observations[index];
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{name}");
        let command = case["command"].as_str().unwrap();
        // The host imports replace JVM shell setup. Each case has a fresh graph.
        let prefix = format!("module Main\n{imports}\nvalue referenceCase() {{ return ");
        let host = ModuleSource {
            source: ACTIVE_SOURCE.into(),
            code: format!("{prefix}{command} }}\n"),
        };
        let mut modules = dependencies.clone();
        modules.push(host);
        let actual = Session::new()
            .evaluate_workspace_with_interrupt(
                COMMAND_SOURCE,
                "referenceCase();",
                ACTIVE_SOURCE,
                &modules,
                &|| false,
            )
            .result;
        if let Some(error) = expected["error"].as_str() {
            let Some(diagnostic) = &actual.diagnostic else {
                failures.push(format!("{name}: expected {error}, received {actual:?}"));
                continue;
            };
            if diagnostic.kind != error {
                failures.push(format!("{name}: expected {error}, received {diagnostic:?}"));
                continue;
            }
            let location = expected["errorLocation"].as_str().unwrap();
            let mut span = location.split("|(").nth(1).unwrap().split(',');
            let offset: usize = span.next().unwrap().parse().unwrap();
            let length: usize = span.next().unwrap().parse().unwrap();
            // Shell errors move into Main. Dependency errors retain their source spans.
            let (source, offset) = if location.starts_with("|file:") {
                let source = location.split('|').nth(1).unwrap();
                let filename = source.rsplit('/').next().unwrap();
                (format!("workspace:///deps/{filename}"), offset)
            } else {
                (ACTIVE_SOURCE.to_owned(), prefix.chars().count() + offset)
            };
            let source_code = &modules
                .iter()
                .find(|module| module.source == source)
                .unwrap()
                .code;
            let expected_location = Source::new(&source, source_code)
                .location(Span {
                    start: offset,
                    end: offset + length,
                })
                .expect("The reference span must belong to its original source body.");
            let span_text: String = source_code.chars().skip(offset).take(length).collect();
            match *name {
                "mr-type-isolated-alias" => assert_eq!(span_text, "UnrelatedAlias"),
                "mr-type-isolated-adt" => assert_eq!(span_text, "UnrelatedADT"),
                _ => {}
            }
            if diagnostic.location != expected_location {
                failures.push(format!(
                    "{name}: expected {source} span ({offset},{length}) {span_text:?}, received {diagnostic:?}",
                ));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref() != expected["actual"].as_str()
        {
            failures.push(format!(
                "{name}: expected {}, received {actual:?}",
                expected["actual"],
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn diamond_initialization_and_direct_function_visibility_match_jvm() {
    reference_cases(
        "import deps::Diamond;",
        &[
            "mr-diamond-values",
            "mr-diamond-once-order",
            "mr-transitive-unqualified",
            "mr-transitive-qualified",
            "mr-direct-qualified",
        ],
    );
}

#[test]
fn qualified_private_functions_match_jvm() {
    reference_cases(
        "import deps::Leaf;",
        &[
            "mr-public-unqualified",
            "mr-public-qualified",
            "mr-private-internal",
            "mr-private-unqualified",
            "mr-private-qualified",
            "mr-global-default-private",
            "mr-global-private-qualified",
        ],
    );
}

#[test]
fn cyclic_functions_and_initializer_order_match_jvm() {
    reference_cases(
        "import deps::CycleA;",
        &["mr-cycle-functions", "mr-cycle-init-order"],
    );
    reference_cases(
        "import deps::CycleA; import deps::CycleB;",
        &["mr-cycle-back-function"],
    );
}

#[test]
fn shared_adt_values_patterns_and_definition_context_match_jvm() {
    reference_cases(
        "import deps::UseShared;",
        &[
            "mr-shared-identity",
            "mr-shared-patterns",
            "mr-shared-definitions",
            "mr-shared-base-reification",
        ],
    );
}

#[test]
fn independent_same_name_adts_match_jvm() {
    reference_cases(
        "import deps::UnrelatedA; import deps::UnrelatedB;",
        &[
            "mr-unrelated-values",
            "mr-unrelated-type-equality",
            "mr-unrelated-compatible",
        ],
    );
    reference_cases(
        "import deps::UnrelatedA; import deps::UnrelatedB; import deps::UnrelatedC;",
        &[
            "mr-unrelated-different-constructors",
            "mr-unrelated-same-symbol",
            "mr-unrelated-different-definition-equality",
            "mr-unrelated-different-definition-pattern",
        ],
    );
}

#[test]
fn imported_overloads_dispatch_by_argument_type_like_jvm() {
    reference_cases("import deps::OverloadUse;", &["mr-overload-types"]);
    reference_cases(
        "import deps::OverloadA; import deps::OverloadB;",
        &["mr-overload-root-types", "mr-overload-qualified"],
    );
}

#[test]
fn indirect_type_imports_and_qualified_type_lookup_match_jvm() {
    reference_cases(
        "import deps::TypeBridge;",
        &[
            "mr-type-bridge-internal",
            "mr-type-transitive-adt",
            "mr-type-transitive-qualified-adt",
            "mr-type-transitive-alias-variable",
            "mr-type-transitive-generic-alias-variable",
            "mr-type-transitive-adt-variable",
            "mr-type-transitive-qualified-alias-variable",
            "mr-type-transitive-variable",
            "mr-type-transitive-qualified-variable",
            "mr-type-transitive-function",
        ],
    );
    reference_cases(
        "import deps::TypeLeaf;",
        &[
            "mr-type-direct-adt",
            "mr-type-direct-alias",
            "mr-type-direct-variable",
        ],
    );
}

#[test]
fn unrelated_loaded_modules_do_not_supply_unqualified_types() {
    reference_cases(
        "import deps::TypeUnrelated; import deps::TypeIsolated;",
        &[
            "mr-type-isolated-alias",
            "mr-type-isolated-qualified-alias",
            "mr-type-isolated-adt",
            "mr-type-isolated-qualified-adt",
        ],
    );
}
