use num_bigint::BigInt;
use rascal_wasm_interpreter::{
    manifest_main_attributes, Diagnostic, Evaluation, Location, ModuleSource, ProjectFileReader,
    Session,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::{env, fs};

const USAGE: &str = "\
Run from the root of a trusted Rascal project.

Usage: rascal [repl [--source DIR]...]
       rascal run [NAME | --module NAME] [--function NAME] [--source DIR]... [-- ARGS...]
       rascal FILE.rsc [ARGS...]

Project runs read META-INF/RASCAL.MF. Use --source to add a local library source directory.
Direct file runs call main. An entry point can take list[str] or no parameters.";

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Options {
    module: Option<String>,
    function: Option<String>,
    sources: Vec<PathBuf>,
    arguments: Vec<String>,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Self>> {
        let mut options = Self::default();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--help" | "-h" => return Ok(None),
                "--" => {
                    options.arguments.extend(args);
                    break;
                }
                "--module" | "--function" | "--source" => {
                    let value = args
                        .next()
                        .filter(|value| !value.is_empty() && !value.starts_with("--"))
                        .ok_or_else(|| format!("Supply a value for {flag}."))?;
                    match flag.as_str() {
                        "--module" => options.set_module(value)?,
                        "--function" => options.function = Some(value),
                        _ => options.sources.push(value.into()),
                    }
                }
                _ if !flag.starts_with('-') => options.set_module(flag)?,
                _ => return Err(format!("Unknown option {flag:?}.\n{USAGE}").into()),
            }
        }
        Ok(Some(options))
    }

    fn set_module(&mut self, module: String) -> Result<()> {
        if self.module.replace(module).is_some() {
            return Err("Supply only one entry module.".into());
        }
        Ok(())
    }
}

fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Cannot read {}. {error}", path.display()).into()),
    }
}

fn pom_project_name(root: &Path) -> Result<Option<String>> {
    let Some(text) = read_optional(&root.join("pom.xml"))? else {
        return Ok(None);
    };
    let doc = roxmltree::Document::parse(&text)
        .map_err(|error| format!("Cannot parse pom.xml. {error}"))?;
    let project = doc.root_element();
    Ok(project
        .children()
        .find(|node| {
            node.has_tag_name("artifactId")
                && node.tag_name().namespace() == project.tag_name().namespace()
        })
        .and_then(|node| node.text())
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.contains("${"))
        .map(str::to_owned))
}

fn name_part(part: &str) -> Result<&str> {
    let part = part.strip_prefix('\\').unwrap_or(part);
    let mut chars = part.chars();
    if chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Ok(part)
    } else {
        Err(format!("Invalid Rascal name component {part:?}.").into())
    }
}

fn load_module(roots: &[PathBuf], name: &str) -> Result<ModuleSource> {
    let mut relative = name
        .split("::")
        .map(name_part)
        .collect::<Result<PathBuf>>()?;
    relative.set_extension("rsc");
    for root in roots {
        let path = root.join(&relative);
        if let Some(code) = read_optional(&path)? {
            return Ok(ModuleSource {
                source: file_uri(&path)?,
                code,
            });
        }
    }
    Err(format!("Module {name:?} was not found in the configured source roots.").into())
}

fn file_uri(path: &Path) -> Result<String> {
    let path = path.to_str().ok_or("A module path is not valid UTF-8.")?;
    #[cfg(windows)]
    let path = path.replace('\\', "/");
    let mut uri = String::from(if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) {
            uri.push(char::from(b));
        } else {
            write!(uri, "%{b:02X}").unwrap();
        }
    }
    Ok(uri)
}

fn entry_command(module: &str, function: &str, arguments: Option<&[String]>) -> Result<String> {
    let mut code = String::new();
    for part in module.split("::") {
        write!(code, "\\{}::", name_part(part)?)?;
    }
    write!(code, "\\{}(", name_part(function)?)?;
    let Some(arguments) = arguments else {
        code.push_str(");");
        return Ok(code);
    };
    code.push('[');
    for (index, arg) in arguments.iter().enumerate() {
        if index > 0 {
            code.push(',');
        }
        code.push('"');
        for c in arg.chars() {
            match c {
                '"' | '\\' | '<' | '>' | '\'' => {
                    code.push('\\');
                    code.push(c);
                }
                c if c.is_control() || (c.is_whitespace() && c != ' ') => {
                    let n = u32::from(c);
                    if n <= 0xffff {
                        write!(code, "\\u{n:04X}")?;
                    } else {
                        write!(code, "\\U{n:06X}")?;
                    }
                }
                c => code.push(c),
            }
        }
        code.push('"');
    }
    code.push_str("]);");
    Ok(code)
}

fn at(location: &Location) -> String {
    format!(
        "{}:{}:{}",
        location.source, location.begin.line, location.begin.column
    )
}

pub(super) fn diagnostic(error: Diagnostic) -> String {
    format!(
        "{} {} at {}",
        error.kind,
        error.message,
        at(&error.location)
    )
}

pub fn run() -> Result<u8> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        None => super::repl::run(Vec::new()),
        Some("repl") => run_repl(args),
        Some("run") => match Options::parse(args)? {
            Some(options) => run_project(options),
            None => show_usage(),
        },
        Some(path) if path.ends_with(".rsc") => run_file(Path::new(path), args.collect()),
        Some("--help" | "-h") => show_usage(),
        Some(other) => Err(format!("Unknown command {other:?}.\n{USAGE}").into()),
    }
}

fn show_usage() -> Result<u8> {
    println!("{USAGE}");
    Ok(0)
}

fn run_repl(mut args: impl Iterator<Item = String>) -> Result<u8> {
    let mut sources = Vec::new();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--help" | "-h" => return show_usage(),
            "--source" => {
                let value = args
                    .next()
                    .filter(|value| !value.is_empty() && !value.starts_with("--"))
                    .ok_or("Supply a directory for --source.")?;
                sources.push(PathBuf::from(value));
            }
            _ => return Err(format!("Unknown option {flag:?}.\n{USAGE}").into()),
        }
    }
    super::repl::run(sources)
}

fn run_file(path: &Path, arguments: Vec<String>) -> Result<u8> {
    let path = env::current_dir()?.join(path);
    let code = fs::read_to_string(&path)
        .map_err(|error| format!("Cannot read {}. {error}", path.display()))?;
    let entry = ModuleSource {
        source: file_uri(&path)?,
        code,
    };
    evaluate(Session::new(), entry, None, &[], "main", &arguments)
}

pub(super) struct Project {
    pub(super) session: Session,
    pub(super) roots: Vec<PathBuf>,
    attributes: BTreeMap<String, String>,
}

impl Project {
    pub(super) fn open(sources: Vec<PathBuf>) -> Result<Self> {
        let root = env::current_dir()?;
        let manifest = match fs::read(root.join("META-INF/RASCAL.MF")) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Cannot read META-INF/RASCAL.MF. {error}").into()),
        };
        let mut attrs = manifest_main_attributes(manifest.as_deref().unwrap_or_default())
            .map_err(|error| format!("Cannot parse META-INF/RASCAL.MF. {error}"))?;
        attrs.retain(|_, value| {
            *value = value.trim().to_owned();
            !value.is_empty()
        });
        let project = match attrs.get("project-name") {
            Some(name) => name.clone(),
            None => pom_project_name(&root)?.unwrap_or_else(|| {
                root.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }),
        };
        let fallback_source = if manifest.is_none() && root.join("src/main/rascal").is_dir() {
            "src/main/rascal"
        } else {
            "src"
        };
        let roots = attrs
            .get("source")
            .map_or(fallback_source, String::as_str)
            .split(',')
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(|path| root.join(path))
            .chain(sources.into_iter().map(|path| root.join(path)))
            .collect::<Vec<_>>();
        let mut session = Session::new();
        session.set_native_file_access(true);
        session.set_resource_reader(ProjectFileReader::new(BTreeMap::from([(project, root)]))?);
        Ok(Self {
            session,
            roots,
            attributes: attrs,
        })
    }
}

fn run_project(options: Options) -> Result<u8> {
    let Project {
        session,
        roots,
        attributes,
    } = Project::open(options.sources)?;
    let module = options
        .module
        .or_else(|| attributes.get("main-module").cloned())
        .ok_or("Supply --module or add Main-Module to META-INF/RASCAL.MF.")?;
    let module = module
        .split("::")
        .map(name_part)
        .collect::<Result<Vec<_>>>()?
        .join("::");
    let function = options
        .function
        .as_ref()
        .or_else(|| attributes.get("main-function"))
        .map_or("main", String::as_str);
    let function = name_part(function)?;
    let entry = load_module(&roots, &module)?;
    evaluate(
        session,
        entry,
        Some(module),
        &roots,
        function,
        &options.arguments,
    )
}

fn evaluate(
    mut session: Session,
    entry: ModuleSource,
    module: Option<String>,
    roots: &[PathBuf],
    function: &str,
    arguments: &[String],
) -> Result<u8> {
    let mut workspace = Workspace::new(entry, module);
    session.set_native_file_access(true);

    const COMMAND_SOURCE: &str = "cli:///run";
    let interrupt = || false;
    if let Some(error) = workspace.prepare(&session, COMMAND_SOURCE, "", roots, &interrupt)? {
        return Err(diagnostic(error).into());
    }
    let initialized = session.evaluate_workspace_with_interrupt(
        COMMAND_SOURCE,
        "",
        &workspace.active,
        &workspace.sources,
        &interrupt,
    );
    let mut stdout = io::stdout().lock();
    stdout.write_all(initialized.result.output.as_bytes())?;
    if let Some(error) = initialized.result.diagnostic {
        return Err(diagnostic(error).into());
    }
    let module = initialized.module.ok_or("The entry module did not load.")?;
    let use_nullary = arguments.is_empty() && session.workspace_exports_nullary_function(function);
    let command = entry_command(&module.name, function, (!use_nullary).then_some(arguments))?;
    let result = workspace.evaluate(&mut session, COMMAND_SOURCE, &command, &interrupt);
    stdout.write_all(result.output.as_bytes())?;
    let mut status = 0;
    if let Some(error) = result.diagnostic {
        return Err(diagnostic(error).into());
    }
    if let Some(value) = result.value {
        if let Ok(int) = value.parse::<BigInt>() {
            // The process exit status uses the low byte.
            status = int.iter_u32_digits().next().unwrap_or(0) as u8;
            if int.sign() == num_bigint::Sign::Minus {
                status = status.wrapping_neg();
            }
        } else {
            writeln!(stdout, "{value}")?;
        }
    }
    stdout.flush()?;
    Ok(status)
}

pub(super) struct Workspace {
    active: String,
    sources: Vec<ModuleSource>,
    expected: BTreeMap<String, String>,
}

impl Workspace {
    pub(super) fn new(entry: ModuleSource, name: Option<String>) -> Self {
        let active = entry.source.clone();
        let expected = name
            .map(|name| (active.clone(), name))
            .into_iter()
            .collect();
        Self {
            active,
            sources: vec![entry],
            expected,
        }
    }

    pub(super) fn checkpoint(&self) -> usize {
        self.sources.len()
    }

    pub(super) fn discard_after(&mut self, checkpoint: usize) {
        for input in self.sources.drain(checkpoint..) {
            self.expected.remove(&input.source);
        }
    }

    pub(super) fn prepare(
        &mut self,
        session: &Session,
        source: &str,
        code: &str,
        roots: &[PathBuf],
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Option<Diagnostic>> {
        loop {
            let preparation = session.prepare_workspace_with_interrupt(
                source,
                code,
                &self.active,
                &self.sources,
                &self.expected,
                interrupt,
            );
            if preparation.missing_modules.is_empty() {
                return Ok(preparation.diagnostic);
            }
            for missing in preparation.missing_modules {
                if roots.is_empty() {
                    return Err(format!(
                        "Module {:?} is unavailable in a direct file run. Import at {}",
                        missing.name,
                        at(&missing.location)
                    )
                    .into());
                }
                let input = load_module(roots, &missing.name)
                    .map_err(|error| format!("{error} Import at {}", at(&missing.location)))?;
                if self.expected.contains_key(&input.source) {
                    return Err(format!(
                        "Module {:?} resolves to an already loaded source.",
                        missing.name
                    )
                    .into());
                }
                self.expected.insert(input.source.clone(), missing.name);
                self.sources.push(input);
            }
        }
    }

    pub(super) fn evaluate(
        &self,
        session: &mut Session,
        source: &str,
        code: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        session
            .evaluate_workspace_with_interrupt(source, code, &self.active, &self.sources, interrupt)
            .result
    }
}
