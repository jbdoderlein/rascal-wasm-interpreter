//! Package step: replace build machine paths in library type models (D61).

use std::path::Path;

fn relocate(directory: &Path) {
    for entry in std::fs::read_dir(directory).expect("Cannot read the model directory.") {
        let path = entry.expect("Cannot read a model entry.").path();
        if path.is_dir() {
            relocate(&path);
        } else if path.extension().is_some_and(|extension| extension == "tpl") {
            let bytes = std::fs::read(&path).expect("Cannot read a model.");
            match rascal_wasm_interpreter::relocate_library_model(&bytes) {
                Ok(model) => std::fs::write(&path, model).expect("Cannot write a model."),
                Err(message) => {
                    eprintln!("{}: {message}", path.display());
                    std::process::exit(1);
                }
            }
        }
    }
}

fn main() {
    let directory = std::env::args()
        .nth(1)
        .expect("Supply the model directory.");
    relocate(Path::new(&directory));
}
