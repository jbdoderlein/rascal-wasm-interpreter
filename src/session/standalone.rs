//! Store a loaded program, and run it without the evaluator of syntax trees.
use super::compiled::Ready;
use super::*;
use crate::image::{record, Stored};

/// The initialization of the variables of one module.
struct Initialization {
    scope: usize,
    source: Arc<Source>,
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
                    source: Source::new(&modules[at].0.source, &*blanks[at]).into(),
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

    impl Session {
        /// Find an error in the expression of an application before the program runs: a
        /// function that does not exist, or a result that cannot be `Content`. The parent of
        /// scope 0 is the entry module.
        pub(crate) fn check_application(
            &mut self,
            (input, module): &(ModuleSource, Module),
        ) -> Option<Diagnostic> {
            let Some((
                Command::Function {
                    body: FunctionBody::Expression(e),
                    ..
                },
                _,
            )) = module.declarations.last()
            else {
                unreachable!("The entry module ends with a function.")
            };
            let scope = self.scopes.get(0).parent?;
            let environment = self.scopes.get(scope).environment.clone()?;
            let saved = self.replace_environment(environment);
            let source = Source::new(&input.source, &*input.code);
            let error = self
                .module_evaluator(source, scope, &|| false)
                .check_call(e, true);
            self.replace_environment(saved);
            error
        }
    }
    impl Evaluator<'_> {
        fn check_call(&self, e: &Expr, content: bool) -> Option<Diagnostic> {
            let ExprKind::Call(callee, arguments) = &e.kind else {
                return None;
            };
            let ExprKind::Name(name) = callee.kind else {
                return None;
            };
            let callee = match self.resolve_name(name, callee.span) {
                Ok(callee) => callee.value,
                Err(error) => return Some(error.into_diagnostic(&self.source)),
            };
            if let (Value::Function(functions), true) = (callee, content) {
                let expected = Type::Named("Content".into());
                if !functions
                    .iter()
                    .any(|f| expected.is_subtype_of(&f.result) || f.result.is_subtype_of(&expected))
                {
                    let result = functions[0].result.name();
                    let message = format!(
                        "The application must be a Content value, but {name} gives {result}."
                    );
                    let error = self.error(self.trim_span(e.span), "InvalidApplication", message);
                    return Some(error.into_diagnostic(&self.source));
                }
            }
            arguments.iter().find_map(|argument| {
                let (CallArgument::Positional(e) | CallArgument::Keyword(_, e)) = argument;
                self.check_call(e, false)
            })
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

#[cfg(all(feature = "standalone", feature = "browser-salix"))]
pub use run::Application;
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
        /// The modules without initial values.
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

        fn initialize(
            &mut self,
            output: &mut String,
            interrupt: &dyn Fn() -> bool,
        ) -> Result<(), Diagnostic> {
            std::mem::take(&mut self.modules)
                .into_iter()
                .try_for_each(|module| self.session.initialize(module, output, interrupt))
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
            if let Err(diagnostic) = self.initialize(&mut run.output, &|| false) {
                run.diagnostic = Some(diagnostic);
                return run;
            }
            let command = Source::new(command.0, command.1);
            let mut e = self.session.enter(command, self.scope, &|| false);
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

    /// A compiled Salix application. The session keeps its `Content` value.
    #[cfg(feature = "browser-salix")]
    pub struct Application {
        image: &'static [u8],
        start: crate::application::Start<'static>,
        program: Program,
        /// An initialization failed. The interpreter loads the modules again after this.
        failed: bool,
    }
    #[cfg(feature = "browser-salix")]
    impl Application {
        /// `start`: the file `application.txt` of the compiler.
        pub fn new(image: &'static [u8], start: &'static str) -> Self {
            Self {
                image,
                start: crate::application::Start::read(start),
                program: Program::new(image),
                failed: false,
            }
        }
        pub fn session(&mut self) -> &mut Session {
            &mut self.program.session
        }
        /// Make the application, and keep its `Content` value if `capture` is true. The
        /// modules are initialized at the first call. As in the interpreter, a later call makes
        /// a new application with the same module variables, and its preview replaces the
        /// earlier preview. `expression` must be the compiled expression. An error in it has
        /// the location that the interpreter gives.
        pub fn start(
            &mut self,
            source: &str,
            expression: &str,
            capture: bool,
            interrupt: &dyn Fn() -> bool,
        ) -> WorkspaceEvaluation {
            let mut output = String::new();
            let mut result = self.make(source, expression, capture, interrupt, &mut output);
            if let Some(error) = &mut result.diagnostic {
                self.start.relocate(error, source);
            }
            output.push_str(&result.output);
            result.output = output;
            WorkspaceEvaluation {
                result,
                module: None,
            }
        }
        fn make(
            &mut self,
            source: &str,
            expression: &str,
            capture: bool,
            interrupt: &dyn Fn() -> bool,
            output: &mut String,
        ) -> Evaluation {
            use crate::application::{normalize, FUNCTION};
            let compiled = self.start.expression;
            if normalize(expression) != compiled {
                return Evaluation::error(Diagnostic::at(
                    &Source::new(source, expression),
                    Span { start: 0, end: 0 },
                    "UnsupportedOperation",
                    format!("This program can evaluate only the compiled expression {compiled}."),
                ));
            }
            if self.failed {
                let reader = self.program.session.resource_reader.take();
                self.program = Program::new(self.image);
                self.program.session.resource_reader = reader;
            }
            let initialized = self.program.initialize(output, interrupt);
            self.failed = initialized.is_err();
            if let Err(error) = initialized {
                return Evaluation::error(error);
            }
            let Program {
                session,
                module,
                scope,
                ..
            } = &mut self.program;
            let name = format!("{module}::{FUNCTION}");
            let command = Source::new(source, format!("{name}();"));
            session.capture_content = capture;
            let mut e = session.enter(command, *scope, interrupt);
            let mut result = e.call_main(&name, None);
            // The function has the result type `value`, because the module does not always
            // import the type `Content`.
            if let Ok(TypedValue { value, ty }) = &mut result {
                if matches!(value, Value::Data { datatype, .. } if datatype == "Content") {
                    *ty = Type::Named("Content".into());
                }
            }
            let result = e.evaluation(result);
            session.capture_content = false;
            result
        }
    }

    impl Session {
        fn enter<'s>(
            &'s mut self,
            source: Source,
            scope: usize,
            interrupt: &'s dyn Fn() -> bool,
        ) -> Evaluator<'s> {
            let environment = self.scopes.get(scope).environment.clone();
            self.replace_environment(environment.expect("The module is loaded."));
            self.module_evaluator(source, scope, interrupt)
        }
        fn initialize(
            &mut self,
            module: Initialization,
            output: &mut String,
            interrupt: &dyn Fn() -> bool,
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
            let mut e = self.enter(Source::new("", ""), module.scope, interrupt);
            e.source = module.source;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{Reader, Writer};

    fn image(scopes: &crate::scopes::Scopes) -> Writer {
        let mut writer = Writer::default();
        scopes.write(&mut writer);
        writer
    }
    /// The program reads the scopes that the compiler wrote.
    #[test]
    fn scopes_are_equal_after_a_read() {
        let module = |name: &str, code: &str| ModuleSource {
            source: format!("test:///{name}.rsc"),
            code: format!("module {name}\n{code}"),
        };
        let sources = [
            module(
                "C",
                "extend B; import A; import String;
                data E(int size = 0) = sub(E l, E r) | many(set[Q] qs, bool mark = true);
                int eval(sub(E l, E r), bool b = false) = eval(l) - eval(r);
                tuple[P, loc] pair(rel[str, Text] r: {<\"é\", _>}, int n ...) = <<1, 2>, |a:///|>;",
            ),
            module(
                "B",
                "extend A; import ParseTree;
                alias Text = list[str];
                data E = add(E l, E r, Text notes = [\"a\"]);
                data Q = q() | q(int);
                private int eval(add(E l, E r)) = eval(l) + eval(r);
                str show((I)`<I i>x`) = \"<i>\" when true;",
            ),
            module(
                "A",
                "lexical I = [0-9]+ !>> [0-9] | \"x\"; start syntax S = left S \"+\" S > I;
                layout L = [\\ \\n]*;
                alias P = tuple[int x, int y];
                data E(str label = \"\") = lit(int n);
                @memo int eval(lit(int n)) = n;
                default int eval(E e) { throw e; }",
            ),
        ];
        let mut session = Session::new();
        let result = session.evaluate_workspace_with_interrupt(
            "test:///run",
            "",
            &sources[0].source,
            &sources,
            &|| false,
        );
        let diagnostic = result.result.diagnostic;
        assert!(diagnostic.is_none(), "{diagnostic:?}");
        let writer = image(&session.scopes);
        let natives = writer.natives.leak();
        let mut reader = Reader::new(writer.data.clone().leak(), natives);
        let copy = crate::scopes::Scopes::read(&mut reader);
        assert!(
            image(&copy).data == writer.data,
            "The images are different."
        );
    }
}
