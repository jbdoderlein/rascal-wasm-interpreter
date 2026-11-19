//! Run a grammar module through the shared engine on the native host.

use std::{env, fs, process::ExitCode};

use rascal_wasm_interpreter::prepare_grammar_module;

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("Usage: cargo run --example grammar -- <module.rsc> <nonterminal> <input>");
        return ExitCode::from(2);
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let text = fs::read_to_string(&args[0]).map_err(|error| error.to_string())?;
    let module = prepare_grammar_module(&args[0], text).map_err(|error| error.to_string())?;
    let forest = module
        .parse(&args[1], "argument:input", &args[2])
        .map_err(|error| error.to_string())?;
    let labels: Vec<_> = forest
        .node(forest.root())
        .alternatives()
        .iter()
        .map(|alternative| {
            module
                .grammar()
                .production(alternative.production)
                .label
                .as_str()
        })
        .collect();
    println!("Parsed {}::{}.", module.name(), args[1]);
    println!("Root alternatives: {labels:?}");
    println!(
        "Ambiguity: {}. Cycles: {}.",
        forest.has_ambiguity(),
        forest.has_cycles()
    );
    Ok(())
}
