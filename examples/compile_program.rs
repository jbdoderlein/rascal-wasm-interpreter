//! Prepare the build of one executable from a Rascal file with a `main` function.
//! See experiments/compiler/standalone/README.md.
use rascal_wasm_interpreter::{compile_program, Diagnostic, ModuleSource};
use std::path::{Path, PathBuf};
use std::{env, fs};

fn modules(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            modules(&path, found);
        } else if path.extension().is_some_and(|e| e == "rsc") {
            found.push(path);
        }
    }
}
/// The URI that `rascal` gives to this file.
fn uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for b in path.to_str().unwrap().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) {
            uri.push(char::from(b));
        } else {
            uri += &format!("%{b:02X}");
        }
    }
    uri
}
fn source(path: &Path) -> ModuleSource {
    ModuleSource {
        source: uri(path),
        code: fs::read_to_string(path).unwrap(),
    }
}
fn reject(errors: &[Diagnostic]) -> ! {
    for error in errors {
        let at = &error.location;
        eprintln!(
            "{} {} at {}:{}:{}",
            error.kind, error.message, at.source, at.begin.line, at.begin.column
        );
    }
    std::process::exit(1);
}
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let [output, entry, roots @ ..] = &args[..] else {
        panic!("Usage: compile_program OUTPUT_DIRECTORY MODULE.rsc [SOURCE_DIRECTORY]...")
    };
    let entry = env::current_dir().unwrap().join(entry);
    let mut others = Vec::new();
    for root in roots {
        modules(&env::current_dir().unwrap().join(root), &mut others);
    }
    let others: Vec<_> = others
        .iter()
        .filter(|path| **path != entry)
        .map(|path| source(path))
        .collect();
    let program = match compile_program(source(&entry), &others) {
        Ok(program) if program.errors.is_empty() => program,
        Ok(program) => reject(&program.errors),
        Err(error) => reject(&[*error]),
    };
    println!(
        "modules: {}, function declarations: {} of {} stay",
        program.sources.len(),
        program.kept,
        program.total,
    );
    let sources: Vec<_> = program
        .sources
        .iter()
        .map(|s| serde_json::json!({ "source": s.source, "code": s.code }))
        .collect();
    let output = Path::new(output);
    fs::create_dir_all(output).unwrap();
    fs::write(output.join("compiled.rs"), program.code).unwrap();
    fs::write(output.join("modules.gz"), program.prepared).unwrap();
    fs::write(output.join("library.txt"), program.library.join("\n")).unwrap();
    fs::write(
        output.join("program.json"),
        serde_json::json!({
            "module": program.module,
            "nullary_main": program.nullary_main,
            "sources": sources,
        })
        .to_string(),
    )
    .unwrap();
}
