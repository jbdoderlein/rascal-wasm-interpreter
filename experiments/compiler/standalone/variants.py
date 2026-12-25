"""Make two copies of the repository for measure.py. See README.md.

Usage: variants.py ROOT NO_PARSER NO_OPTIONAL_PARTS
NO_PARSER has no parser for Rascal. The build supplies the syntax tree of the call of `main`.
NO_OPTIONAL_PARTS also has no JSON, ValueIO, Content, compressed files, and random tests.
These copies measure a possible size. They are not a proposal for the source.
"""
import pathlib, re, shutil, sys

W, V, V2 = (argument.rstrip("/") + "/" for argument in sys.argv[1:])
shutil.rmtree(V, ignore_errors=True)
for name in ["src", "examples"]:
    shutil.copytree(W + name, V + name)
for name in ["build.rs", "Cargo.toml", "Cargo.lock"]:
    shutil.copyfile(W + name, V + name)
pathlib.Path(V + "stdlib").symlink_to(pathlib.Path(W + "stdlib").resolve())


def ed(root,f,rs):
    s=open(root+f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,a,s.count(a)); s=s.replace(a,b)
    open(root+f,'w').write(s)
p=V+'src/command.rs'; s=open(p).read()
i=s.index("impl CommandParser {\n    pub fn new()"); j=s.index("/// The blank class of the `newline` concrete part")
m0=s.index("#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]\npub(crate) struct Module {"); m1=s.index("impl CommandParser {\n    /// Read the declared")
s=s[:i]+s[m0:m1]+'''impl CommandParser {
    pub fn new() -> Self {
        Self {
            prepared: RefCell::default(),
        }
    }
    /// The build supplies syntax trees. There is no parser for Rascal.
    pub fn parse(
        &self,
        source: &str,
        text: &str,
        _: &dyn Fn() -> bool,
    ) -> Result<Command, Diagnostic> {
        serde_json::from_str(text).map_err(|_| Self::missing(source))
    }
    pub(crate) fn module_header(
        &self,
        source: &str,
        code: &str,
        _: &dyn Fn() -> bool,
    ) -> Option<String> {
        Some(self.prepared.borrow().get(source, code)?.name.clone())
    }
    pub fn parse_module(
        &self,
        source: &str,
        text: &str,
        _: &dyn Fn() -> bool,
    ) -> Result<Module, Diagnostic> {
        let prepared = self.prepared.borrow();
        prepared
            .get(source, text)
            .cloned()
            .ok_or_else(|| Self::missing(source))
    }
    fn missing(source: &str) -> Diagnostic {
        Diagnostic::at(
            &crate::Source::new(source, ""),
            Span { start: 0, end: 0 },
            "UnsupportedSyntax",
            "This executable does not contain the parser for Rascal.",
        )
    }
}

'''+s[j:]
s=s.replace('''    grammar: Grammar,
    module_grammar: Grammar,
    header_grammar: Grammar,
    module_cache: RefCell<ModuleParseCache>,
''','',1)
open(p,'w').write(s)
ed(V,'examples/standalone.rs',[('''    let mut code = String::new();
    for part in module.split("::") {
        code += &format!("\\\\{}::", part.trim_start_matches('\\\\'));
    }
    code += "\\\\main(";
    if let Some(arguments) = arguments {''','''    let span = serde_json::json!({"start": 0, "end": 0});
    let expr = |kind| serde_json::json!({"kind": kind, "span": span});
    let positional = arguments.map(|arguments| {
        let texts: Vec<_> = arguments
            .iter()
            .map(|text| expr(serde_json::json!({"String": text})))
            .collect();
        serde_json::json!({"Positional": expr(serde_json::json!({"List": texts}))})
    });
    let name = expr(serde_json::json!({"Name": format!("{module}::main")}));
    let call = expr(serde_json::json!({"Call": [name, positional.into_iter().collect::<Vec<_>>()]}));
    serde_json::json!({"Statement": expr(serde_json::json!({"Expr": call}))}).to_string()
}
#[cfg(any())]
fn old() {
    {''')])
shutil.rmtree(V2,ignore_errors=True); shutil.copytree(V,V2,symlinks=True)
def early(f,sig,ret):
    s=open(V2+f).read()
    i=s.index(sig); m=re.compile(r'\)( -> [^{]*)? \{\n').search(s,i); k=m.end()
    s=s[:k]+f"        if true {{ {ret} }}\n"+s[k:]
    open(V2+f,'w').write(s)
u='panic!("This executable does not contain this operation.");'
early('src/session/json_library.rs','fn json_library_call','return None;')
early('src/session/json_library.rs','fn content_json',u)
early('src/session/compressed_stream.rs','fn decode',u)
early('src/session/compressed_stream.rs','fn encode',u)
early('src/session/property.rs','fn property_test(',u)
early('src/session/value_io.rs','fn value_io_call','return None;')
early('src/session/content.rs','fn content_call','return None;')
