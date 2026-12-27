//! Store a loaded program, and run it without the evaluator of syntax trees.
use super::compiled::Ready;
use super::*;
use crate::image::{record, Stored};

/// The initialization of the variables of one module.
struct Initialization {
    scope: usize,
    source: Source,
    /// The variables that this module inherits, in the order of its `extend` declarations.
    inherited: Vec<(usize, Vec<Ident>)>,
    declarations: Vec<Stmt>,
}
record!(Initialization {
    scope,
    source,
    inherited,
    declarations
});
/// The result of the module loader, before the initialization of variables.
struct Image {
    module: String,
    scope: usize,
    nullary_main: bool,
    /// The names and the syntax nodes of each compiled function.
    constants: Vec<Ready>,
    scopes: crate::scopes::Scopes,
    /// The grammar of Rascal, if the program can use it.
    rascal: Option<Shared<runtime_grammar::GrammarEnvironment>>,
    modules: Vec<Initialization>,
}
record!(Image {
    module,
    scope,
    nullary_main,
    constants,
    scopes,
    rascal,
    modules
});

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use super::super::modules::ModuleSource;
    use super::*;
    use crate::command::Module;
    use crate::image::Writer;
    use crate::standard_native::NativeBinding;

    impl Session {
        /// Store this session. The modules were loaded without initial values, so each variable
        /// has no value. `modules`: the same modules with their initial values. The result also
        /// contains the native functions that the image refers to.
        pub(crate) fn into_image(
            mut self,
            modules: &[(ModuleSource, Module)],
            sources: &[ModuleSource],
            constants: Vec<Ready>,
            rascal: bool,
        ) -> Result<(Vec<u8>, Vec<NativeBinding>), Box<Diagnostic>> {
            let span = Span { start: 0, end: 0 };
            let blanks = modules.iter().map(|(input, module)| blank(input, module));
            let blanks: Vec<_> = blanks.collect();
            let order = self.module_order(sources)?;
            let scopes: BTreeMap<_, _> = order.iter().map(|(name, id)| (&**name, *id)).collect();
            let variables = |scopes: &crate::scopes::Scopes, scope: usize| {
                let bindings = scopes.get(scope).bindings.iter();
                let bindings = bindings.filter(|(_, b)| matches!(b.value, Value::Uninitialized));
                bindings.map(|(name, _)| name).collect::<BTreeSet<_>>()
            };
            let mut initializations = Vec::new();
            for (name, scope) in &order {
                let at = modules.iter().position(|(_, m)| m.name == *name);
                let at = at.expect("The program contains this module.");
                let own = variables(&self.scopes, *scope);
                let mut inherited = Vec::new();
                let mut declarations = Vec::new();
                for (command, _) in &modules[at].1.declarations {
                    match command {
                        Command::Extend(base, _) => {
                            if let Some(base) = scopes.get(&**base) {
                                let names = variables(&self.scopes, *base)
                                    .intersection(&own)
                                    .copied()
                                    .collect();
                                inherited.push((*base, names));
                            }
                        }
                        Command::Statement(statement) => declarations.push(statement.clone()),
                        _ => {}
                    }
                }
                initializations.push(Initialization {
                    scope: *scope,
                    source: Source::new(&modules[at].0.source, &*blanks[at]),
                    inherited,
                    declarations,
                });
            }
            // A variable does not exist before its module is initialized.
            for (_, scope) in &order {
                let scope = self.scopes.get_mut(*scope);
                let bindings = std::mem::take(&mut scope.bindings);
                let bindings = bindings.iter().map(|(name, b)| (name, b.clone()));
                let bindings = bindings.filter(|(_, b)| !matches!(b.value, Value::Uninitialized));
                scope.bindings = bindings.collect();
            }
            let entry = &modules[0].1.name;
            let scope = scopes[&**entry];
            let nullary_main = self.workspace_exports_nullary_function("main");
            let rascal = rascal.then(|| {
                let e = self.module_evaluator(Source::new("", ""), scope, &|| false);
                let grammar = e.fixed_rascal_grammar(span);
                grammar.map_err(|error| Box::new(error.into_diagnostic(&e.source)))
            });
            let image = Image {
                module: entry.clone(),
                scope,
                nullary_main,
                constants,
                rascal: rascal.transpose()?,
                scopes: self.scopes,
                modules: initializations,
            };
            let mut writer = Writer::default();
            for (at, ((input, _), text)) in modules.iter().zip(blanks).enumerate() {
                writer.sources.insert(input.source.clone(), (at, text));
            }
            image.write(&mut writer);
            Ok((writer.data, writer.natives))
        }
    }

    /// The module text with white space in place of each part that is not in a declaration.
    /// The positions in the declarations do not change.
    fn blank(input: &ModuleSource, module: &Module) -> String {
        let mut spans: Vec<_> = module
            .declarations
            .iter()
            .filter_map(|(command, _)| match command {
                Command::Statement(Stmt { span, .. })
                | Command::Alias { span, .. }
                | Command::Data { span, .. }
                | Command::Function { span, .. } => Some(*span),
                _ => None,
            })
            .collect();
        spans.sort_by_key(|span| span.start);
        let mut spans = spans.into_iter().peekable();
        let blank = |(at, c): (usize, char)| {
            while spans.next_if(|span| span.end <= at).is_some() {}
            let kept = spans.peek().is_some_and(|span| span.start <= at);
            if kept || matches!(c, '\r' | '\n') {
                c
            } else {
                ' '
            }
        };
        input.code.chars().enumerate().map(blank).collect()
    }
}

#[cfg(feature = "standalone")]
pub use run::{Program, Run};
#[cfg(feature = "standalone")]
mod run {
    use super::*;
    use crate::image::Reader;

    /// The result of a compiled program.
    pub struct Run {
        pub output: String,
        /// The value of `main`. `None` for void.
        pub value: Option<String>,
        pub diagnostic: Option<Diagnostic>,
    }
    /// The program that this executable contains.
    pub struct Program {
        session: Session,
        /// The name of the entry module.
        pub module: String,
        scope: usize,
        /// `main` has an alternative without parameters.
        pub nullary_main: bool,
        modules: Vec<Initialization>,
    }

    impl Program {
        /// `image`: the file that `compile_program` made with the linked code.
        pub fn new(image: &'static [u8]) -> Self {
            let mut reader = Reader::new(image, compiled::generated::NATIVES);
            let image = Image::read(&mut reader);
            compiled::set_constants(image.constants);
            let mut session = Session::new();
            session.scopes = image.scopes;
            session.concrete_patterns.get_mut().bootstrap = image.rascal;
            Self {
                session,
                module: image.module,
                scope: image.scope,
                nullary_main: image.nullary_main,
                modules: image.modules,
            }
        }
        pub fn session(&mut self) -> &mut Session {
            &mut self.session
        }

        /// Initialize the modules and call `main`.
        /// `arguments`: the argument of `main(list[str])`. `None` calls `main()`.
        /// The locations of the call are in `command`, the text that `rascal` runs.
        pub fn run(mut self, command: (&str, &str), arguments: Option<&[String]>) -> Run {
            let mut run = Run {
                output: String::new(),
                value: None,
                diagnostic: None,
            };
            for module in self.modules {
                if let Err(diagnostic) = self.session.initialize(module, &mut run.output) {
                    run.diagnostic = Some(diagnostic);
                    return run;
                }
            }
            let command = Source::new(command.0, command.1);
            let mut e = self.session.enter(command, self.scope);
            let result = e.call_main(&format!("{}::main", self.module), arguments);
            run.output.push_str(&e.output);
            match result {
                Ok(TypedValue {
                    value: Value::Void, ..
                }) => {}
                Ok(value) => run.value = Some(value.value.display()),
                // `rascal` runs the call as a statement.
                Err(ExecutionError::Transfer(_)) => {
                    let end = e.source.characters().len();
                    run.diagnostic = Some(Diagnostic::at(
                        &e.source,
                        Span { start: 0, end },
                        "UnexpectedControlFlow",
                        "This control statement requires an enclosing function or loop.",
                    ));
                }
                Err(error) => run.diagnostic = Some(error.into_diagnostic(&e.source)),
            }
            run
        }
    }

    impl Session {
        fn enter(&mut self, source: Source, scope: usize) -> Evaluator<'_> {
            let environment = self.scopes.get(scope).environment.clone();
            self.replace_environment(environment.expect("The module is loaded."));
            self.module_evaluator(source, scope, &|| false)
        }
        fn initialize(
            &mut self,
            module: Initialization,
            output: &mut String,
        ) -> Result<(), Diagnostic> {
            for (base, names) in module.inherited {
                for name in names {
                    let binding = self.scopes.get(base).bindings.get(name);
                    let mut binding = binding.expect("The base is initialized.").clone();
                    modules::inherit(name, &mut binding.value, module.scope);
                    let scope = self.scopes.get_mut(module.scope);
                    scope.bindings.insert(name, binding);
                }
            }
            if module.declarations.is_empty() {
                return Ok(());
            }
            let mut e = self.enter(module.source, module.scope);
            let result = module.declarations.iter().try_for_each(|statement| {
                let StmtKind::Declare(ty, variables) = &statement.kind else {
                    unreachable!("The image contains only declarations of variables.")
                };
                e.declare_variables(ty, variables, statement.span)
                    .map(|_| ())
            });
            output.push_str(&e.output);
            result.map_err(|error| error.into_diagnostic(&e.source))
        }
    }
}
