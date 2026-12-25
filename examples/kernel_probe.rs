//! Time expressions of one module. See experiments/compiler/README.md.
use rascal_wasm_interpreter::{ModuleSource, Session};
use std::{env, fs, time::Instant};

fn main() {
    let mut args = env::args().skip(1);
    let path = args
        .next()
        .expect("Usage: kernel_probe MODULE_FILE EXPRESSION...");
    let path = std::path::Path::new(&path);
    let name = path.file_stem().unwrap().to_str().unwrap();
    let source = format!("test:///{name}.rsc");
    // The module can import the other modules in its directory.
    let modules: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "rsc"))
        .map(|path| ModuleSource {
            source: format!("test:///{}", path.file_name().unwrap().to_str().unwrap()),
            code: fs::read_to_string(&path).unwrap(),
        })
        .collect();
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
