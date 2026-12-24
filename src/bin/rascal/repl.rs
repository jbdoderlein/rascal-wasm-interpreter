use super::project::{diagnostic, Project, Result, Workspace};
use rascal_wasm_interpreter::ModuleSource;
use rustyline::{error::ReadlineError, DefaultEditor};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub(super) fn run(sources: Vec<PathBuf>) -> Result<u8> {
    let Project {
        mut session, roots, ..
    } = Project::open(sources)?;
    let mut workspace = Workspace::new(
        ModuleSource {
            source: "repl:///workspace.rsc".into(),
            code: "module rascal::native::Console".into(),
        },
        None,
    );
    let mut editor = DefaultEditor::new()?;
    let interrupted = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&interrupted);
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
    let interrupt = || interrupted.load(Ordering::Relaxed);

    let mut input = String::new();
    let mut command_number = 1;
    let mut incomplete = None;
    let interactive = io::stdin().is_terminal();
    loop {
        let prompt = if !interactive {
            ""
        } else if input.is_empty() {
            "rascal> "
        } else {
            "     > "
        };
        let line = match editor.readline(prompt) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                input.clear();
                incomplete = None;
                continue;
            }
            Err(ReadlineError::Eof) => {
                if let Some(error) = incomplete {
                    return Err(diagnostic(error).into());
                }
                return Ok(0);
            }
            Err(error) => return Err(error.into()),
        };
        if input.is_empty() {
            match line.trim() {
                "" => continue,
                ":quit" => return Ok(0),
                _ => {}
            }
        } else {
            input.push('\n');
        }
        input.push_str(&line);

        interrupted.store(false, Ordering::Relaxed);
        let source = format!("repl:///command/{command_number}");
        let checkpoint = workspace.checkpoint();
        match workspace.prepare(&session, &source, &input, &roots, &interrupt) {
            Ok(Some(error)) if error.kind == "IncompleteInput" => {
                incomplete = Some(error);
                continue;
            }
            Ok(Some(error)) => {
                workspace.discard_after(checkpoint);
                eprintln!("{}", diagnostic(error));
            }
            Err(error) => {
                workspace.discard_after(checkpoint);
                eprintln!("{error}");
            }
            Ok(None) => {
                let result = workspace.evaluate(&mut session, &source, &input, &interrupt);
                let mut stdout = io::stdout().lock();
                stdout.write_all(result.output.as_bytes())?;
                if let Some(value) = result.value {
                    writeln!(stdout, "{value}")?;
                }
                stdout.flush()?;
                if let Some(error) = result.diagnostic {
                    eprintln!("{}", diagnostic(error));
                    workspace.discard_after(checkpoint);
                }
            }
        }
        editor.add_history_entry(input.as_str())?;
        input.clear();
        incomplete = None;
        command_number += 1;
    }
}
