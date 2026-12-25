//! Compile Rascal modules to Rust for the build variable RASCAL_COMPILED.
//! See experiments/compiler/README.md.
use rascal_wasm_interpreter::{compile_modules, ModuleSource};
use std::{collections::BTreeMap, env, fs};

#[derive(serde::Deserialize)]
struct Workspace {
    modules: Vec<ModuleSource>,
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let [output, inputs @ ..] = &args[..] else {
        panic!("Usage: compile_modules OUTPUT.rs (WORKSPACE.json | MODULE.rsc)...")
    };
    let mut sources = Vec::new();
    for path in inputs {
        let text = fs::read_to_string(path).unwrap();
        if path.ends_with(".json") {
            sources.extend(serde_json::from_str::<Workspace>(&text).unwrap().modules);
        } else {
            sources.push(ModuleSource {
                source: format!("file:///{path}"),
                code: text,
            });
        }
    }
    let compiled = compile_modules(&sources);
    for diagnostic in &compiled.rejected {
        println!("rejected: {}: {}", diagnostic.kind, diagnostic.message);
    }
    fs::write(output, compiled.code).unwrap();
    let mut reasons = BTreeMap::new();
    let (mut whole, mut parts, mut interpreted) = (0, 0, 0);
    for function in &compiled.functions {
        match &function.interpreted {
            Some(reason) => {
                interpreted += 1;
                *reasons.entry(format!("interpreted: {reason}")).or_insert(0) += 1;
            }
            None if function.parts.is_empty() => whole += 1,
            None => parts += 1,
        }
        for part in &function.parts {
            let reason = part.split_once(": ").unwrap().1;
            *reasons.entry(format!("part: {reason}")).or_insert(0) += 1;
        }
        if env::var_os("VERBOSE").is_some() {
            println!("{}", serde_json::to_string(function).unwrap());
        }
    }
    println!("compiled: {whole}, with interpreted parts: {parts}, interpreted: {interpreted}");
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (reason, count) in reasons.iter().take(40) {
        println!("{count:6} {reason}");
    }
}
