//! Run a compiled program without the evaluator of syntax trees.
use super::modules::ModuleSource;
use super::*;

/// The result of a compiled program.
pub struct Run {
    pub output: String,
    /// The value of `main`. `None` for void.
    pub value: Option<String>,
    pub diagnostic: Option<Diagnostic>,
}

impl Session {
    /// Initialize the modules and call `main`. The first source is the entry module.
    /// `arguments`: the argument of `main(list[str])`. `None` calls `main()`.
    /// The locations of the call are in `command`, the text that `rascal` runs.
    pub fn run_program(
        &mut self,
        sources: &[ModuleSource],
        command: (&str, &str),
        arguments: Option<&[String]>,
    ) -> Run {
        let loaded = self.load_program(&sources[0].source, sources);
        let mut run = Run {
            output: loaded.output,
            value: None,
            diagnostic: loaded.diagnostic,
        };
        if run.diagnostic.is_some() {
            return run;
        }
        let (scope, name) = self.program_entry();
        let environment = self.scopes.get(scope).environment.clone();
        self.replace_environment(environment.expect("The module is initialized."));
        let command = ModuleSource {
            source: command.0.into(),
            code: command.1.into(),
        };
        let mut e = self.module_evaluator(&command, scope, &|| false);
        let result = e.call_main(&format!("{name}::main"), arguments);
        run.output.push_str(&e.output);
        match result {
            Ok(TypedValue {
                value: Value::Void, ..
            }) => {}
            Ok(value) => run.value = Some(value.value.display()),
            Err(error) => run.diagnostic = Some(error.into_diagnostic(&e.source)),
        }
        run
    }
}
