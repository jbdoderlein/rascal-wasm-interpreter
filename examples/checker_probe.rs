//! Run a bounded checker-study probe without changing interpreter behavior.
use rascal_wasm_interpreter::{
    prepare_grammar_module_with_interrupt, ModuleSource, ProjectFileReader, Session,
};
use serde::Deserialize;
use std::{cell::Cell, collections::BTreeMap, env, fs, time::Instant};

#[derive(Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
}

fn main() {
    let mut arguments = env::args().skip(1);
    let mode = arguments.next().expect("Supply prepare or load.");
    let path = arguments.next().expect("Supply a workspace JSON path.");
    let code = arguments.next().unwrap_or_default();
    let limit: usize = arguments
        .next()
        .unwrap_or_else(|| "2000000".into())
        .parse()
        .unwrap();
    let mut session = Session::new();
    if let Some(directory) = arguments.next() {
        let roots = BTreeMap::from([("checker-models".into(), directory.into())]);
        session
            .set_resource_reader(ProjectFileReader::new(roots).expect("Open checker model root."));
    }
    let polls = Cell::new(0usize);
    let start = Instant::now();
    let interrupted = || {
        polls.set(polls.get() + 1);
        polls.get() > limit
    };
    if mode == "grammar" {
        let outcome = match prepare_grammar_module_with_interrupt(
            &path,
            fs::read_to_string(&path).unwrap(),
            &interrupted,
        ) {
            Err(error) => serde_json::json!({"phase":"prepareGrammar","error":error.to_string()}),
            Ok(grammar) => match grammar.parse_with_interrupt(
                "Module",
                "checker:///grammar-input",
                &code,
                &interrupted,
            ) {
                Err(error) => serde_json::json!({"phase":"parseModule","error":error.to_string()}),
                Ok(forest) => {
                    serde_json::json!({"phase":"parsed","ambiguity":forest.has_ambiguity(),"cycles":forest.has_cycles()})
                }
            },
        };
        println!(
            "{}",
            serde_json::json!({"mode":mode,"polls":polls.get(),"limit":limit,"elapsedMs":start.elapsed().as_secs_f64()*1000.0,"result":outcome})
        );
        return;
    }
    let workspace: Workspace = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let result = match mode.as_str() {
        "prepare" => serde_json::to_value(session.prepare_workspace_with_interrupt(
            "test:///checker-study",
            &code,
            &workspace.active,
            &workspace.modules,
            &BTreeMap::new(),
            &interrupted,
        )),
        "load" => serde_json::to_value(session.evaluate_workspace_with_interrupt(
            "test:///checker-study",
            &code,
            &workspace.active,
            &workspace.modules,
            &interrupted,
        )),
        _ => panic!("Use prepare or load."),
    }
    .unwrap();
    println!(
        "{}",
        serde_json::json!({"mode":mode,"polls":polls.get(),"limit":limit,"elapsedMs":start.elapsed().as_secs_f64()*1000.0,"result":result})
    );
}
