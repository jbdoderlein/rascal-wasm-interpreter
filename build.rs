use std::{
    collections::BTreeSet,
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
        Err(_) => "pub(crate) static MODULES: &[CompiledModule] = &[];\n\
                   #[cfg(feature = \"standalone\")]\n\
                   pub(crate) static NATIVES: &[NativeBinding] = &[];\n"
            .into(),
    };
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(output.join("compiled.rs"), code).unwrap();
}
fn main() {
    link_compiled();
    // A standalone program contains only the library texts of the modules that the file
    // `RASCAL_TEXTS` names: one name on each line.
    println!("cargo:rerun-if-env-changed=RASCAL_STANDALONE");
    println!("cargo:rerun-if-env-changed=RASCAL_TEXTS");
    let standalone = env::var_os("RASCAL_STANDALONE").is_some();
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
    let texts = env::var("RASCAL_TEXTS").map_or(String::new(), |path| {
        println!("cargo:rerun-if-changed={path}");
        fs::read_to_string(path).expect("Read the file of RASCAL_TEXTS.")
    });
    let texts: BTreeSet<_> = texts.lines().collect();
    for path in &files {
        let relative = path.strip_prefix(&root).unwrap().with_extension("");
        let name = relative
            .iter()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>()
            .join("::");
        if standalone && !texts.contains(&*name) {
            continue;
        }
        code.push_str(&format!(
            "{name:?}=>Some(include_str!({:?})),\n",
            path.to_str().unwrap()
        ));
    }
    code.push_str(if standalone {
        // A missing text must not look like a missing file.
        "_ if MODULES.contains(&&*name.replace(\"::\", \"/\")) => \
         panic!(\"This executable does not contain the text of library module {name}.\"),\n"
    } else {
        ""
    });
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
    link_library();
}
/// Write the library functions that the executable contains. `RASCAL_LIBRARY` names a file with
/// one `Module::function` on each line. Without this variable, all functions stay.
fn link_library() {
    println!("cargo:rerun-if-env-changed=RASCAL_LIBRARY");
    let code = match env::var("RASCAL_LIBRARY") {
        Ok(path) => {
            println!("cargo:rerun-if-changed={path}");
            let text = fs::read_to_string(path).expect("Read the file of RASCAL_LIBRARY.");
            let names: Vec<_> = text
                .lines()
                .map(|line| {
                    line.rsplit_once("::")
                        .unwrap_or_else(|| panic!("Expected Module::function, but got {line:?}."))
                })
                .collect();
            let arms: String = names.iter().map(|n| format!("{n:?} => true,\n")).collect();
            format!(
                "const LINKED: Option<&[(&str, &str)]> = Some(&{names:?});
                pub(crate) fn contains(module: &str, name: &str) -> bool {{
                    match (module, name) {{ {arms} _ => false }}
                }}"
            )
        }
        Err(_) => "const LINKED: Option<&[(&str, &str)]> = None;
            pub(crate) fn contains(_: &str, _: &str) -> bool { true }"
            .into(),
    };
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(output.join("linked.rs"), code).unwrap();
}
