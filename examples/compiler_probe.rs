//! Time the prepared Rascal checker on one module. See experiments/compiler/README.md.
use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};
use std::{collections::BTreeMap, env, fs, time::Instant};

#[derive(serde::Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, checker, input, count] = &args[..] else {
        panic!("Usage: compiler_probe CHECKER_DIRECTORY MODULE_FILE COUNT")
    };
    let count: usize = count.parse().expect("COUNT is a number.");
    let text = fs::read_to_string(input).unwrap();
    let name = text
        .lines()
        .find_map(|line| line.strip_prefix("module "))
        .expect("The input has a module header.")
        .trim();
    let workspace: Workspace =
        serde_json::from_slice(&fs::read(format!("{checker}/workspace.json")).unwrap()).unwrap();
    let mut session = Session::new();
    let roots = BTreeMap::from([("checker-models".into(), format!("{checker}/models").into())]);
    session.set_resource_reader(ProjectFileReader::new(roots).unwrap());
    session
        .load_prepared_modules(&fs::read(format!("{checker}/modules.prepared")).unwrap())
        .unwrap();
    let start = Instant::now();
    for step in 0..=count {
        let code = if step == 0 {
            "import BrowserChecker;".to_string()
        } else {
            let source = serde_json::to_string(&format!("{text}// {step}\n"))
                .unwrap()
                .replace('<', "\\<")
                .replace('>', "\\>")
                .replace('\'', "\\'");
            format!("checkSavedModule(\"{name}\", (\"{name}\": {source}));")
        };
        let time = Instant::now();
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl{step}"),
                &code,
                &workspace.active,
                &workspace.modules,
                &|| false,
            )
            .result;
        if let Some(d) = result.diagnostic {
            panic!("{}: {}", d.kind, d.message);
        }
        eprintln!("step {step}: {:.1} ms", time.elapsed().as_secs_f64() * 1e3);
        if step == count {
            println!("{}", result.output);
        }
    }
    eprintln!("total: {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
}
