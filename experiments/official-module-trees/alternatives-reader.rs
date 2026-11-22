//! Diagnose the official grammar rules without changing the owned source.
use rascal_wasm_interpreter::prepare_grammar_module_with_interrupt;
use std::{cell::Cell, time::Instant};

fn main() {
    let original = std::fs::read_to_string("stdlib/lang/rascal/syntax/Rascal.rsc").unwrap();
    let (_, rules) = original
        .split_once("module lang::rascal::\\syntax::Rascal")
        .unwrap();
    let text = format!("module AlternativesGrammarProbe\n{rules}");
    let polls = Cell::new(0usize);
    let start = Instant::now();
    let result =
        prepare_grammar_module_with_interrupt("probe:///alternatives-rules.rsc", text, &|| {
            polls.set(polls.get() + 1);
            polls.get() > 60_000_000
        });
    let observation = match result {
        Ok(_) => "prepared".to_owned(),
        Err(error) => format!("{error:?}"),
    };
    println!(
        "{}",
        serde_json::json!({
            "phase": "prepareGrammar", "observation": observation,
            "polls": polls.get(), "limit": 60_000_000,
            "elapsedMs": start.elapsed().as_secs_f64() * 1000.0,
            "scope": "Replace the annotated module header only. Retain all grammar rules. This probe does not produce a public Module tree."
        })
    );
}
