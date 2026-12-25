//! Time expressions of one module. See experiments/compiler/README.md.
use rascal_wasm_interpreter::{ModuleSource, Session};
use std::{env, fs, time::Instant};

fn main() {
    let mut args = env::args().skip(1);
    let path = args
        .next()
        .expect("Usage: kernel_probe MODULE_FILE EXPRESSION...");
    let code = fs::read_to_string(&path).unwrap();
    let name = path
        .rsplit('/')
        .next()
        .unwrap()
        .trim_end_matches(".rsc")
        .to_string();
    let source = format!("test:///{name}.rsc");
    let modules = [ModuleSource {
        source: source.clone(),
        code,
    }];
    let mut session = Session::new();
    for (step, code) in [format!("import {name};")]
        .into_iter()
        .chain(args)
        .enumerate()
    {
        let mut best = f64::MAX;
        let mut value = None;
        for repeat in 0..if step == 0 { 1 } else { 5 } {
            let time = Instant::now();
            let result = session
                .evaluate_workspace_with_interrupt(
                    &format!("test:///repl{step}x{repeat}"),
                    if step == 0 {
                        code.clone()
                    } else {
                        format!("{code};")
                    }
                    .as_str(),
                    &source,
                    &modules,
                    &|| false,
                )
                .result;
            best = best.min(time.elapsed().as_secs_f64() * 1e3);
            if let Some(d) = result.diagnostic {
                panic!("{code}: {}: {}", d.kind, d.message);
            }
            value = result.value;
        }
        println!("{code}: {best:.2} ms = {}", value.unwrap_or_default());
    }
}
