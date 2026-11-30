use std::{cell::Cell, collections::BTreeMap};

use rascal_wasm_interpreter::{Diagnostic, Evaluation, ModuleSource, Session, WorkspaceEvaluation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct Inventory {
    pub source: String,
    pub sha256: String,
    pub declarations: Vec<Declaration>,
    pub tests: Vec<Test>,
}
#[derive(Debug, Deserialize)]
pub struct Declaration {
    pub id: String,
    pub name: Option<String>,
    pub offset: usize,
    pub length: usize,
    pub line: usize,
    pub source: String,
    pub command: String,
    pub test: bool,
}
#[derive(Debug, Deserialize)]
pub struct Test {
    pub name: String,
    pub declaration: String,
    pub line: usize,
}
#[derive(Debug, Deserialize)]
pub struct Case {
    pub name: String,
    pub dependencies: Vec<String>,
    pub feature: String,
}
#[derive(Debug, Serialize)]
pub struct Observation {
    pub name: String,
    pub feature: String,
    pub line: usize,
    pub status: String,
    pub phase: String,
    pub declaration: Option<String>,
    pub value: Option<String>,
    pub diagnostic: Option<Diagnostic>,
    pub original_location: Option<OriginalLocation>,
}
#[derive(Debug, Serialize)]
pub struct OriginalLocation {
    pub source: String,
    pub offset: usize,
    pub length: usize,
    pub line: usize,
}

pub fn run_module(inventory: &Inventory, source: &str) -> WorkspaceEvaluation {
    let path = inventory.source.strip_prefix("modules/").unwrap();
    let location = format!("workspace:///{path}");
    let modules = [ModuleSource {
        source: location.clone(),
        code: source.into(),
    }];
    let work = Cell::new(0usize);
    Session::new().evaluate_workspace_with_interrupt(
        "exercise:///module-main",
        "main([]);",
        &location,
        &modules,
        &|| {
            work.set(work.get() + 1);
            work.get() >= 150_000_000
        },
    )
}

fn evaluate(session: &mut Session, source: &str, code: &str) -> Evaluation {
    let work = Cell::new(0usize);
    session.evaluate_with_interrupt(source, code, &|| {
        work.set(work.get() + 1);
        work.get() >= 1_000_000
    })
}
fn source_uri(id: &str) -> String {
    format!("exercise:///declaration/{id}")
}
fn status(evaluation: &Evaluation) -> &'static str {
    match evaluation.diagnostic.as_ref().map(|d| d.kind.as_str()) {
        Some(
            "UnsupportedSyntax"
            | "IncompleteInput"
            | "UnsupportedLiteral"
            | "UnsupportedFeature"
            | "UnsupportedOperation"
            | "UnsupportedModule"
            | "UnsupportedOverloading"
            | "UndeclaredType",
        ) => "unsupported",
        Some("Interrupted" | "ResourceLimit") => "resource_limit",
        Some(_) => "failure",
        None => "passed",
    }
}
fn observation(
    inventory: &Inventory,
    case: &Case,
    test: &Test,
    phase: &str,
    declaration: Option<&Declaration>,
    evaluation: Evaluation,
) -> Observation {
    let original_location = evaluation.diagnostic.as_ref().and_then(|diagnostic| {
        let id = diagnostic
            .location
            .source
            .strip_prefix("exercise:///declaration/")?;
        let d = inventory.declarations.iter().find(|d| d.id == id)?;
        let removed = if d.test { 5 } else { 0 };
        let offset = diagnostic.location.offset + removed;
        let line = d.line + d.source.chars().take(offset).filter(|c| *c == '\n').count();
        Some(OriginalLocation {
            source: inventory.source.clone(),
            offset: d.offset + offset,
            length: diagnostic.location.length,
            line,
        })
    });
    Observation {
        name: case.name.clone(),
        feature: case.feature.clone(),
        line: test.line,
        status: status(&evaluation).into(),
        phase: phase.into(),
        declaration: declaration.map(|d| d.id.clone()),
        value: evaluation.value,
        diagnostic: evaluation.diagnostic,
        original_location,
    }
}

pub fn run(inventory: &Inventory, cases: &[Case], source: &str) -> Vec<Observation> {
    let chars: Vec<_> = source.chars().collect();
    let mut declarations = BTreeMap::new();
    for d in &inventory.declarations {
        assert_eq!(
            d.source,
            chars[d.offset..d.offset + d.length]
                .iter()
                .collect::<String>(),
            "Invalid source span: {}",
            d.id
        );
        assert_eq!(
            d.line,
            1 + chars[..d.offset].iter().filter(|c| **c == '\n').count(),
            "Invalid source line: {}",
            d.id
        );
        assert_eq!(
            d.command,
            if d.test {
                d.source
                    .strip_prefix("test ")
                    .expect("The test adapter removes only its leading modifier.")
            } else {
                &d.source
            },
            "Unexpected source adaptation: {}",
            d.id
        );
        assert!(
            declarations.insert(d.id.as_str(), d).is_none(),
            "Duplicate declaration id"
        );
    }
    assert_eq!(
        inventory.tests.len(),
        cases.len(),
        "Every original test requires one manifest case."
    );
    let mut results = Vec::new();
    for (test, case) in inventory.tests.iter().zip(cases) {
        assert_eq!(test.name, case.name, "The manifest must retain test order.");
        let d = declarations[test.declaration.as_str()];
        assert!(d.test);
        assert_eq!(d.name.as_deref(), Some(test.name.as_str()));
        let mut session = Session::new();
        let declaration = evaluate(&mut session, &source_uri(&d.id), &d.command);
        if declaration.diagnostic.is_some() {
            results.push(observation(
                inventory,
                case,
                test,
                "test_declaration",
                Some(d),
                declaration,
            ));
            continue;
        }
        let mut blocked = None;
        // The dependency names are explicit. Keep overloads and extended declarations in source order.
        for name in &case.dependencies {
            assert!(
                inventory
                    .declarations
                    .iter()
                    .any(|d| d.name.as_ref() == Some(name) && !d.test),
                "Missing dependency {name} for {}",
                case.name
            );
        }
        for dependency in inventory.declarations.iter().filter(|d| {
            !d.test
                && d.name
                    .as_ref()
                    .is_some_and(|name| case.dependencies.contains(name))
        }) {
            let evaluation = evaluate(
                &mut session,
                &source_uri(&dependency.id),
                &dependency.command,
            );
            if evaluation.diagnostic.is_some() {
                blocked = Some(observation(
                    inventory,
                    case,
                    test,
                    "dependency",
                    Some(dependency),
                    evaluation,
                ));
                break;
            }
        }
        if let Some(blocked) = blocked {
            results.push(blocked);
            continue;
        }
        let evaluation = evaluate(
            &mut session,
            &format!("exercise:///call/{}", test.name),
            &format!("{}()", test.name),
        );
        let mut result = observation(inventory, case, test, "call", None, evaluation);
        if result.diagnostic.is_none() && result.value.as_deref() != Some("true") {
            result.status = "failure".into();
        }
        results.push(result);
    }
    results
}
