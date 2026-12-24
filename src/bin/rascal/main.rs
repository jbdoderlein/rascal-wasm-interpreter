#[cfg(not(target_arch = "wasm32"))]
mod project;

#[cfg(not(target_arch = "wasm32"))]
mod repl;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match project::run() {
        Ok(status) => status.into(),
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    eprintln!("Run rascal on a native target.");
}
