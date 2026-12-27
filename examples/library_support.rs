//! Package step: record which standard-library modules and functions this runtime supports.
//!
//! Input lines: `module<TAB>function<TAB>function...`.
//! Output lines: `module<TAB>ok|error<TAB>message<TAB>missing functions, separated by commas`.

use rascal_wasm_interpreter::Session;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const STACK: usize = 256 << 20;

/// Escape each name part. A part can be a Rascal keyword, such as `syntax`.
fn escape(module: &str) -> String {
    let parts: Vec<_> = module.split("::").map(|part| format!("\\{part}")).collect();
    parts.join("::")
}

fn check(line: &str) -> String {
    let mut fields = line.split('\t');
    let module = fields.next().unwrap();
    let mut session = Session::new();
    let import = session.evaluate("repl:///support", &format!("import {};", escape(module)));
    if let Some(diagnostic) = import.diagnostic {
        return format!(
            "{module}\terror\t{}\t",
            diagnostic.message.replace(['\t', '\n'], " ")
        );
    }
    let missing: Vec<_> = fields
        .filter(|name| {
            let result = session.evaluate("repl:///support", &format!("\\{name};"));
            result
                .diagnostic
                .is_some_and(|d| d.kind == "UndeclaredVariable")
        })
        .collect();
    format!("{module}\tok\t\t{}", missing.join(","))
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("Supply the library names path.");
    let text = std::fs::read_to_string(path).expect("Cannot read the library names.");
    let lines: Vec<_> = text.lines().filter(|line| !line.is_empty()).collect();
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, || {
                    while let Some(line) = lines.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let row = check(line);
                        rows.lock().unwrap().push(row);
                    }
                })
                .expect("Cannot start a thread.");
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort();
    for row in rows {
        println!("{row}");
    }
}
