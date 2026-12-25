use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("Read the pinned standard library.") {
        let path = entry.expect("Read a standard-library entry.").path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|s| s == "rsc") {
            files.push(path);
        }
    }
}
/// Link the code that `examples/compile_modules.rs` wrote. `RASCAL_COMPILED` names the file.
fn link_compiled() {
    println!("cargo:rerun-if-env-changed=RASCAL_COMPILED");
    println!("cargo:rustc-check-cfg=cfg(compiled_modules)");
    let code = match env::var("RASCAL_COMPILED") {
        Ok(path) => {
            println!("cargo:rerun-if-changed={path}");
            println!("cargo:rustc-cfg=compiled_modules");
            fs::read_to_string(path).expect("Read the file of RASCAL_COMPILED.")
        }
        Err(_) => "pub(crate) static MODULES: &[CompiledModule] = &[];\n".into(),
    };
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(output.join("compiled.rs"), code).unwrap();
}
/// The library modules that a standalone program can read. `examples/compile_program.rs` wrote
/// their names in the directory `RASCAL_STANDALONE`. `None` keeps the complete library.
fn standalone_library() -> Option<Vec<String>> {
    println!("cargo:rerun-if-env-changed=RASCAL_STANDALONE");
    let path = env::var("RASCAL_STANDALONE").ok()? + "/library.txt";
    println!("cargo:rerun-if-changed={path}");
    let names = fs::read_to_string(path).expect("Read the library names of the program.");
    Some(names.lines().map(Into::into).collect())
}
fn main() {
    link_compiled();
    let library = standalone_library();
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        // `STACK_LIMIT` permits the evaluator to use the first half.
        println!("cargo:rustc-link-arg-cdylib=-zstack-size=2097152");
        println!("cargo:rustc-link-arg-examples=-zstack-size=2097152");
    }
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("stdlib");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    collect(&root, &mut files);
    files.sort();
    let mut code =
        String::from("pub(crate) fn source(name:&str)->Option<&'static str>{match name {\n");
    for path in &files {
        let relative = path.strip_prefix(&root).unwrap().with_extension("");
        let name = relative
            .iter()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>()
            .join("::");
        if library.as_ref().is_some_and(|names| !names.contains(&name)) {
            // A missing text must not look like a missing file.
            code.push_str(&format!(
                "{name:?}=>panic!(\"This executable does not contain the text of library module {name}.\"),\n"
            ));
            continue;
        }
        code.push_str(&format!(
            "{name:?}=>Some(include_str!({:?})),\n",
            path.to_str().unwrap()
        ));
    }
    code.push_str("_=>None,}}\n");
    code.push_str("pub(crate) const MODULES: &[&str] = &[\n");
    for path in &files {
        let relative = path.strip_prefix(&root).unwrap().with_extension("");
        let name = relative
            .to_str()
            .unwrap()
            .replace(std::path::MAIN_SEPARATOR, "/");
        code.push_str(&format!("{name:?},\n"));
    }
    code.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("standard_library.rs"),
        code,
    )
    .unwrap();
}
