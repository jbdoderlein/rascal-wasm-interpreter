//! Load an explicit source graph. Publish the graph only after successful initialization.
//!
//! Reference: semantics/dynamic/Module.java initializes types, functions, then globals.
//! Declaration.Variable makes default globals private. FunctionDeclaration makes default functions public.

use super::*;
use crate::command::{Module, ModuleVisibility};
use crate::image::{Reader, Stored, Writer};
use crate::name::Name;
use std::cell::RefCell;
use std::collections::{hash_map::Entry, HashMap};

#[derive(Clone, Debug, Serialize)]
pub struct WorkspaceEvaluation {
    #[serde(flatten)]
    pub result: Evaluation,
    pub module: Option<ModuleStatus>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModuleStatus {
    pub name: String,
    pub reloaded: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModuleEnvironment {
    imports: Shared<BTreeSet<String>>,
    pub(crate) extensions: Shared<BTreeMap<String, usize>>,
    datatypes: Shared<crate::fields::Datatypes>,
    aliases: Shared<BTreeMap<Name, Shared<Alias>>>,
    visible_types: Option<Shared<BTreeSet<Name>>>,
    local_types: Shared<BTreeSet<Name>>,
    grammar: Shared<super::runtime_grammar::GrammarEnvironment>,
}
/// Make the value of a binding in a base module belong to the scope that extends it.
pub(crate) fn inherit(name: Ident, value: &mut Value, scope: usize) {
    match value {
        Value::Function(functions) => {
            for function in functions {
                if function.name == Some(name) {
                    let mut inherited = (*function.function).clone();
                    inherited.environment = scope;
                    if let FunctionBody::Constructor(constructor) = &inherited.body {
                        let mut constructor = (**constructor).clone();
                        constructor.environment = scope;
                        Arc::make_mut(&mut inherited.code).body =
                            FunctionBody::Constructor(Arc::new(constructor));
                    }
                    function.function = Arc::new(inherited);
                }
            }
        }
        Value::Constructor(constructor) => {
            let mut inherited = (**constructor).clone();
            inherited.environment = scope;
            *constructor = Arc::new(inherited);
        }
        _ => {}
    }
}
impl Stored for ModuleEnvironment {
    fn write(&self, w: &mut Writer) {
        self.imports.write(w);
        self.extensions.write(w);
        w.table(&self.datatypes);
        w.table(&self.aliases);
        self.visible_types.write(w);
        self.local_types.write(w);
        self.grammar.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        Self {
            imports: Stored::read(r),
            extensions: Stored::read(r),
            datatypes: r.table(),
            aliases: r.table(),
            visible_types: Stored::read(r),
            local_types: Stored::read(r),
            grammar: Stored::read(r),
        }
    }
}

impl ModuleEnvironment {
    /// The tables that decide what a type name means.
    #[allow(clippy::type_complexity)]
    pub(super) fn type_tables(
        &self,
    ) -> (
        &Shared<super::runtime_grammar::GrammarEnvironment>,
        &Shared<crate::fields::Datatypes>,
        &Shared<BTreeMap<Name, Shared<Alias>>>,
        &Option<Shared<BTreeSet<Name>>>,
    ) {
        (
            &self.grammar,
            &self.datatypes,
            &self.aliases,
            &self.visible_types,
        )
    }
}

// Each function call swaps the environment. The swap must not allocate.
fn no_extensions() -> Shared<BTreeMap<String, usize>> {
    static NONE: std::sync::LazyLock<Shared<BTreeMap<String, usize>>> =
        std::sync::LazyLock::new(Shared::default);
    NONE.clone()
}
fn no_types() -> Shared<BTreeSet<Name>> {
    static NONE: std::sync::LazyLock<Shared<BTreeSet<Name>>> =
        std::sync::LazyLock::new(Shared::default);
    NONE.clone()
}

pub(super) struct ActiveModule {
    pub(super) source: String,
    name: String,
    scope: usize,
    sources: BTreeMap<String, String>,
    pub(super) inputs: Vec<ModuleSource>,
    pub(super) modules: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ModuleSource {
    pub source: String,
    pub code: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct MissingModule {
    pub name: String,
    pub location: crate::Location,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModulePreparation {
    pub missing_modules: Vec<MissingModule>,
    pub diagnostic: Option<Diagnostic>,
}

fn native_extension_import_order(name: &str) -> Option<crate::scopes::ImportOrder> {
    use crate::scopes::ImportOrder;
    let mut order = ImportOrder::default();
    match name {
        "Content" => order.insert("lang::json::IO".into()),
        "ParseTree" => {
            // ParseTree extends List, Message, and Type before its direct imports.
            for imports in [&["Exception", "Map"][..], &["IO"][..]] {
                let mut base = ImportOrder::default();
                for name in imports {
                    base.insert((*name).into());
                }
                order.put_all(&base);
            }
            order.insert("Node".into());
            order.insert("Set".into());
        }
        _ => return None,
    }
    Some(order)
}

fn source_for(
    name: &str,
    named: &BTreeMap<String, Vec<&ModuleSource>>,
    location: &Source,
    span: Span,
    missing: &mut Vec<MissingModule>,
) -> Result<Option<ModuleSource>, Diagnostic> {
    if let Some(candidates) = named.get(name) {
        if candidates.len() != 1 {
            return Err(Diagnostic::at(
                location,
                span,
                "ModuleImport",
                format!("Module {name:?} has more than one supplied source."),
            ));
        }
        return Ok(Some(candidates[0].clone()));
    }
    if let Some(code) = crate::standard_library::source(name) {
        return Ok(Some(ModuleSource {
            source: format!("stdlib:///{}.rsc", name.replace("::", "/")),
            code: code.into(),
        }));
    }
    let diagnostic = Diagnostic::at(
        location,
        span,
        "ModuleImport",
        format!("Module {name:?} has no supplied source."),
    );
    if !missing.iter().any(|module| module.name == name) {
        missing.push(MissingModule {
            name: name.into(),
            location: diagnostic.location,
        });
    }
    Ok(None)
}

struct PreparedModules {
    root: String,
    roots: Vec<String>,
    modules: BTreeMap<String, (ModuleSource, Module)>,
    order: Vec<String>,
    sources: BTreeMap<String, String>,
    inputs: Vec<ModuleSource>,
    /// The results of `extension_ancestors`. The modules do not change.
    ancestors: RefCell<BTreeMap<String, Arc<BTreeSet<String>>>>,
}

pub(super) fn native_module(name: &str) -> bool {
    [
        "IO",
        "ValueIO",
        "List",
        "ParseTree",
        "Exception",
        "Map",
        "Set",
        "String",
        "Boolean",
        "Node",
        "Content",
        "util::Webserver",
        "Type",
        "util::Maybe",
        "util::Math",
        "lang::json::IO",
    ]
    .contains(&name)
}

fn module_exports(module: &Module) -> BTreeSet<String> {
    let mut exports = BTreeSet::new();
    for (command, visibility) in &module.declarations {
        match command {
            Command::Data { constructors, .. } => {
                exports.extend(constructors.iter().map(|(n, _)| n.clone()))
            }
            Command::Function { name, .. } if !matches!(visibility, ModuleVisibility::Private) => {
                exports.insert(name.clone());
            }
            Command::Statement(Stmt {
                kind: StmtKind::Declare(_, variables),
                ..
            }) if matches!(visibility, ModuleVisibility::Public) => {
                exports.extend(variables.iter().map(|(n, _)| (*n).into()))
            }
            _ => {}
        }
    }
    exports
}

// Type definitions belong to each module. Imports combine definitions in the importing context.
// A module that declares an empty ADT does not acquire constructors from its importers.
fn graph_environment(
    name: &str,
    graph: &PreparedModules,
    stores: &BTreeMap<String, ModuleEnvironment>,
    skeletons: &crate::fields::Datatypes,
    qualified: &BTreeMap<Name, Shared<Alias>>,
    local_types: &BTreeMap<String, BTreeSet<Name>>,
    before_imports: bool,
) -> ModuleEnvironment {
    let mut visible = local_types[name].clone();
    let mut native_aliases = BTreeMap::new();
    visible.extend(crate::reification::schemas().keys().map(Name::from));
    let mut imports = BTreeSet::new();
    let extensions = extension_ancestors(name, graph);
    let mut visible_modules = BTreeSet::clone(&extensions);
    for owner in extensions.iter() {
        for (command, _) in &graph.modules[owner].1.declarations {
            if let Command::Import(dependency, _) | Command::Extend(dependency, _) = command {
                if matches!(command, Command::Import(..)) {
                    if before_imports && owner == name {
                        continue;
                    }
                    imports.insert(dependency.clone());
                }
                if super::content::module(dependency) {
                    native_aliases.extend(super::content::aliases(dependency));
                }
                for (name, _) in super::salix_libraries::native_type_schemas(dependency) {
                    visible.insert(name.into());
                }
                if let Some(types) = local_types.get(dependency) {
                    visible.extend(types.iter().cloned());
                    visible_modules.extend(extension_ancestors(dependency, graph).iter().cloned());
                }
            }
        }
    }
    let mut reachable = BTreeSet::new();
    let mut pending = vec![name.to_owned()];
    while let Some(current) = pending.pop() {
        if !reachable.insert(current.clone()) {
            continue;
        }
        for (command, _) in &graph.modules[&current].1.declarations {
            if let Command::Import(dependency, _) | Command::Extend(dependency, _) = command {
                if (!before_imports || current != name || matches!(command, Command::Extend(..)))
                    && graph.modules.contains_key(dependency)
                {
                    pending.push(dependency.clone());
                }
            }
        }
    }
    let mut datatypes = skeletons.clone();
    let mut aliases = if before_imports {
        qualified
            .iter()
            .filter(|(name, _)| {
                name.rsplit_once("::").is_some_and(|(module, _)| {
                    reachable.contains(module) || imports.contains(module)
                })
            })
            .map(|(name, alias)| (*name, alias.clone()))
            .collect()
    } else {
        qualified.clone()
    };
    aliases.retain(|name, alias| {
        !matches!(&alias.ty, Type::Named(target) | Type::Applied(target, _) if target == name)
    });
    visible.extend(native_aliases.keys());
    aliases.extend(native_aliases);
    for module in &graph.order {
        if !reachable.contains(module) {
            continue;
        }
        if let Some(store) = stores.get(module) {
            aliases.extend(store.aliases.clone());
            for (name, schema) in &store.datatypes {
                let target = datatypes
                    .entry(name.clone())
                    .or_insert_with(|| schema.clone());
                if target.is_undeclared() {
                    *target = schema.clone();
                    continue;
                }
                target.parameters = schema.parameters.clone();
                target.native_origin = schema.native_origin;
                target.merge_variants(schema);
            }
        }
    }
    // A source import supplies the short name. The qualified aliases retain
    // both identities when the module also imports a built-in type.
    let mut isolated: BTreeMap<String, Option<String>> = BTreeMap::new();
    for owner in visible_modules {
        if owner == name {
            continue;
        }
        for (command, _) in &graph.modules[&owner].1.declarations {
            let Command::Data { name: local, .. } = command else {
                continue;
            };
            let identity = datatype_identity(skeletons, &owner, local);
            if identity != *local {
                isolated
                    .entry(local.clone())
                    .and_modify(|previous| {
                        if previous.as_deref() != Some(identity.as_str()) {
                            *previous = None;
                        }
                    })
                    .or_insert(Some(identity));
            }
        }
    }
    for (command, _) in &graph.modules[name].1.declarations {
        if let Command::Data { name: local, .. } = command {
            let identity = datatype_identity(skeletons, name, local);
            isolated.remove(local);
            if identity != *local {
                isolated.insert(local.clone(), Some(identity));
            }
        }
    }
    for (local, identity) in isolated {
        if let Some(alias) = identity
            .as_ref()
            .and_then(|identity| qualified.get(identity.as_str()))
        {
            aliases.insert(local.into(), alias.clone());
        } else {
            visible.remove(local.as_str());
        }
    }
    ModuleEnvironment {
        imports: imports.into(),
        extensions: Shared::default(),
        datatypes: datatypes.into(),
        aliases: aliases.into(),
        visible_types: Some(visible.into()),
        local_types: local_types[name].clone().into(),
        grammar: Shared::default(),
    }
}

fn builtin_datatype(provider: &str, name: &str) -> bool {
    (matches!(provider, "Type" | "ParseTree" | "Prelude")
        && crate::reification::schemas().contains_key(name))
        || super::salix_libraries::native_type_schemas(provider)
            .iter()
            .any(|(datatype, _)| *datatype == name)
}

fn imports_builtin_datatype(module: &str, graph: &PreparedModules, name: &str) -> bool {
    extension_ancestors(module, graph).iter().any(|owner| {
        graph.modules[owner]
            .1
            .declarations
            .iter()
            .any(|(command, _)| match command {
                Command::Import(provider, _) | Command::Extend(provider, _) => {
                    builtin_datatype(provider, name)
                }
                Command::Grammar { .. } => builtin_datatype("ParseTree", name),
                _ => false,
            })
    })
}

fn datatype_identity(skeletons: &crate::fields::Datatypes, module: &str, name: &str) -> String {
    let qualified = format!("{module}::{name}");
    if skeletons.contains_key(&qualified) {
        qualified
    } else {
        name.to_owned()
    }
}

// Extension ancestors contribute local declarations. Imports retain their own scope.
fn extension_ancestors(name: &str, graph: &PreparedModules) -> Arc<BTreeSet<String>> {
    if let Some(known) = graph.ancestors.borrow().get(name) {
        return known.clone();
    }
    let mut result = BTreeSet::new();
    let mut pending = vec![name.to_owned()];
    while let Some(name) = pending.pop() {
        if !result.insert(name.clone()) {
            continue;
        }
        for (command, _) in &graph.modules[&name].1.declarations {
            if let Command::Extend(dependency, _) = command {
                if graph.modules.contains_key(dependency) {
                    pending.push(dependency.clone());
                }
            }
        }
    }
    let result = Arc::new(result);
    let mut ancestors = graph.ancestors.borrow_mut();
    ancestors.insert(name.to_owned(), result.clone());
    result
}

// Grammar.dependencies: imports, transitive extends, and imports followed by extends.
// An extended module contributes its imports too: extend copies them into the extending module.
fn grammar_dependencies(name: &str, graph: &PreparedModules) -> Vec<String> {
    let ancestors = extension_ancestors(name, graph);
    let mut dependencies = BTreeSet::clone(&ancestors);
    for ancestor in ancestors.iter() {
        for (command, _) in &graph.modules[ancestor].1.declarations {
            if let Command::Import(imported, _) = command {
                if graph.modules.contains_key(imported) {
                    dependencies.extend(extension_ancestors(imported, graph).iter().cloned());
                }
            }
        }
    }
    dependencies.remove(name);
    dependencies.into_iter().collect()
}

fn dependency_path(
    start: &str,
    target: &str,
    modules: &BTreeMap<String, (ModuleSource, Module)>,
    extensions_only: bool,
) -> bool {
    let mut pending = vec![start.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if name == target {
            return true;
        }
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some((_, module)) = modules.get(&name) else {
            continue;
        };
        for (command, _) in &module.declarations {
            match command {
                Command::Extend(n, _) => pending.push(n.clone()),
                Command::Import(n, _) if !extensions_only => pending.push(n.clone()),
                _ => {}
            }
        }
    }
    false
}

fn empty_evaluation() -> Evaluation {
    Evaluation {
        preview: None,
        display: None,
        value: None,
        output: String::new(),
        diagnostic: None,
    }
}

impl Session {
    pub(super) fn current_environment(&self) -> ModuleEnvironment {
        ModuleEnvironment {
            extensions: no_extensions(),
            imports: self.imports.clone(),
            datatypes: self.datatypes.clone(),
            aliases: self.aliases.clone(),
            grammar: self.grammar_environment.clone(),
            visible_types: self.visible_types.clone(),
            local_types: no_types(),
        }
    }
    pub(super) fn replace_environment(
        &mut self,
        environment: ModuleEnvironment,
    ) -> ModuleEnvironment {
        ModuleEnvironment {
            extensions: no_extensions(),
            imports: std::mem::replace(&mut self.imports, environment.imports),
            datatypes: std::mem::replace(&mut self.datatypes, environment.datatypes),
            aliases: std::mem::replace(&mut self.aliases, environment.aliases),
            grammar: std::mem::replace(&mut self.grammar_environment, environment.grammar),
            visible_types: std::mem::replace(&mut self.visible_types, environment.visible_types),
            local_types: no_types(),
        }
    }

    // Existing library bindings read the evaluator's current type and import environment.
    // Keep that interface and select the environment at each function boundary.
    pub(super) fn evaluate_repl(
        &mut self,
        source: &str,
        code: &str,
        command: Result<Command, Diagnostic>,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        let native_import = match &command {
            Ok(Command::Import(name, _)) if native_module(name) => Some(name.clone()),
            _ => None,
        };
        let imported_types: BTreeSet<String> = native_import
            .as_ref()
            .into_iter()
            .flat_map(|n| super::salix_libraries::native_type_schemas(n))
            .map(|(name, _)| name.to_owned())
            .collect();
        let imported_aliases: BTreeSet<String> = native_import
            .as_ref()
            .filter(|m| super::content::module(m))
            .map(|m| {
                super::content::aliases(m)
                    .into_keys()
                    .map(Into::into)
                    .collect()
            })
            .unwrap_or_default();
        let declared_data = match &command {
            Ok(Command::Data { name, .. }) => Some(name.clone()),
            _ => None,
        };
        let own = self.replace_environment(ModuleEnvironment::default());
        let mut visible = self
            .module
            .as_ref()
            .and_then(|module| self.scopes.get(module.scope).environment.clone())
            .unwrap_or_default();
        // An import belongs to its module. Imported library functions are not re-exported.
        visible.imports = own.imports.clone();
        let mut names = visible.local_types.clone();
        names.extend(own.datatypes.keys().map(Name::from));
        names.extend(own.aliases.keys());
        names.extend(own.grammar.types.keys().map(Name::from));
        for scope in self.scopes.get(0).imports.values() {
            if let Some(environment) = &self.scopes.get(*scope).environment {
                names.extend(environment.local_types.iter().cloned());
                visible.grammar.merge(&environment.grammar);
                visible.aliases.extend(environment.aliases.clone());
                for (name, schema) in &environment.datatypes {
                    let target = visible
                        .datatypes
                        .entry(name.clone())
                        .or_insert_with(|| schema.clone());
                    target.merge_variants(schema);
                }
            }
        }
        visible.visible_types = Some(names);
        for (name, ty) in &own.grammar.types {
            visible.grammar.types.insert(name.clone(), ty.clone());
        }
        for declaration in &own.grammar.declarations {
            if !visible.grammar.declarations.contains(declaration) {
                visible.grammar.declarations.push(declaration.clone());
            }
        }
        for (key, value) in &own.grammar.definitions {
            if let Some((_, old)) = visible
                .grammar
                .definitions
                .iter_mut()
                .find(|(k, _)| k.equal(key).unwrap_or(false))
            {
                *old = value.clone();
            } else {
                visible
                    .grammar
                    .definitions
                    .push((key.clone(), value.clone()));
            }
        }
        visible.aliases.extend(own.aliases.clone());
        visible.datatypes.extend(own.datatypes.clone());
        let inherited_aliases: BTreeSet<_> = visible
            .aliases
            .keys()
            .filter(|name| !own.aliases.contains_key(*name))
            .cloned()
            .collect();
        let inherited_data: BTreeSet<_> = visible
            .datatypes
            .keys()
            .filter(|name| !own.datatypes.contains_key(*name))
            .cloned()
            .collect();
        self.repl_environment = Some(visible.clone());
        self.replace_environment(visible);
        let grammar_declaration = match &command {
            Ok(Command::Grammar {
                name,
                code,
                is_start,
                ..
            }) => Some((name.clone(), code.clone(), *is_start)),
            _ => None,
        };
        let response = self.evaluate_current_with_interrupt(source, code, command, interrupt);
        let mut owned_grammar = own.grammar.clone();
        if response.diagnostic.is_none() {
            if let Some((name, code, is_start)) = grammar_declaration {
                use crate::grammar_values::SyntaxType;
                owned_grammar.declarations.push(
                    self.grammar_environment
                        .declarations
                        .iter()
                        .find(|entry| entry.module == "$repl$" && entry.code == code)
                        .expect("The successful declaration retains its context.")
                        .clone(),
                );
                if let Some(ty) = self.grammar_environment.types.get(&name) {
                    owned_grammar.types.insert(name.clone(), ty.clone());
                }
                let new_start = if is_start {
                    owned_grammar
                        .types
                        .get(&name)
                        .map(|symbol| SyntaxType::Start(Box::new(symbol.clone())))
                } else {
                    None
                };
                owned_grammar.definitions = self
                    .grammar_environment
                    .definitions
                    .iter()
                    .filter(|(symbol, _)| {
                        let Ok(ty) = SyntaxType::from_symbol(symbol) else {
                            return false;
                        };
                        let retained = || {
                            owned_grammar
                                .definitions
                                .iter()
                                .any(|(own, _)| own.equal(symbol).unwrap_or(false))
                        };
                        match &ty {
                            SyntaxType::Empty => true,
                            SyntaxType::Layouts(name) if name == "$default$" => true,
                            SyntaxType::Start(_) => new_start.as_ref() == Some(&ty) || retained(),
                            SyntaxType::Parameterized(base, _, _) => base == &name || retained(),
                            _ => owned_grammar.types.values().any(|own| own == &ty),
                        }
                    })
                    .cloned()
                    .collect();
            }
        }
        self.grammar_environment = owned_grammar;
        for name in inherited_aliases {
            if response.diagnostic.is_none()
                && (imported_aliases.contains(name.as_str())
                    || native_import
                        .as_ref()
                        .is_some_and(|m| name.starts_with(&format!("{m}::"))))
            {
                continue;
            }
            self.aliases.remove(&name);
        }
        for name in inherited_data {
            if declared_data.as_ref() != Some(&name)
                && !(response.diagnostic.is_none() && imported_types.contains(&name))
            {
                self.datatypes.remove(&name);
            }
        }
        self.repl_environment = None;
        self.visible_types = own.visible_types;
        response
    }

    /// Prepare dependencies without running initializers or the command.
    pub fn prepare_workspace_with_interrupt(
        &self,
        source: &str,
        code: &str,
        active: &str,
        sources: &[ModuleSource],
        expected: &BTreeMap<String, String>,
        interrupt: &dyn Fn() -> bool,
    ) -> ModulePreparation {
        for input in sources {
            if let Some(expected) = expected.get(&input.source) {
                let actual = self
                    .parser
                    .module_header(&input.source, &input.code, interrupt);
                if interrupt() {
                    return ModulePreparation {
                        missing_modules: Vec::new(),
                        diagnostic: Some(Diagnostic::at(
                            &Source::new(&input.source, &input.code),
                            Span { start: 0, end: 0 },
                            "Interrupted",
                            "Module preparation was interrupted.",
                        )),
                    };
                }
                if actual.as_ref() != Some(expected) {
                    return ModulePreparation {
                        missing_modules: Vec::new(),
                        diagnostic: Some(Diagnostic::at(
                            &Source::new(&input.source, &input.code),
                            Span { start: 0, end: 0 },
                            "ModuleNameMismatch",
                            format!(
                                "Expected module {expected:?}, but the source declares {actual:?}."
                            ),
                        )),
                    };
                }
            }
        }
        let parsed = if code.is_empty() {
            None
        } else {
            match self.parser.parse(source, code, interrupt) {
                Ok(c) => Some(c),
                Err(d) => {
                    return ModulePreparation {
                        missing_modules: Vec::new(),
                        diagnostic: Some(d),
                    };
                }
            }
        };
        let origin = Source::new(source, code);
        let requested = parsed.as_ref().and_then(|command| {
            if let Command::Import(name, span) = command {
                Some((name.as_str(), &origin, *span))
            } else {
                None
            }
        });
        let mut missing = Vec::new();
        let result = self.prepare_modules(active, sources, requested, interrupt, &mut missing);
        ModulePreparation {
            diagnostic: if missing.is_empty() {
                result.err()
            } else {
                None
            },
            missing_modules: missing,
        }
    }

    /// Check if the active module exports a function with no positional parameters.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn workspace_exports_nullary_function(&self, name: &str) -> bool {
        let binding = self
            .module
            .as_ref()
            .and_then(|module| self.scopes.get(module.scope).exported_binding(name.into()));
        matches!(
            binding.map(|binding| &binding.value),
            Some(Value::Function(alternatives))
                if alternatives.iter().any(|entry| entry.function.parameters.is_empty())
        )
    }

    /// Each module that uses the functions of `module`, and a name in it that these functions
    /// must not find: a variable with a name of `absent[0]`, or any value with a name of
    /// `absent[1]`. The module itself and each module that extends it use the functions.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn name_conflicts(
        &self,
        module: &str,
        absent: &[Vec<Ident>; 2],
    ) -> Vec<(String, Ident)> {
        let Some(loaded) = &self.module else {
            return Vec::new();
        };
        let modules = &loaded.modules;
        let extends = |mut pending: Vec<usize>| {
            let mut seen = BTreeSet::new();
            while let Some(id) = pending.pop() {
                if modules.get(module) == Some(&id) {
                    return true;
                }
                if seen.insert(id) {
                    let environment = self.scopes.get(id).environment.as_ref();
                    pending.extend(environment.iter().flat_map(|e| e.extensions.values()));
                }
            }
            false
        };
        modules
            .iter()
            .filter(|(_, id)| extends(vec![**id]))
            .flat_map(|(owner, id)| {
                let find = |names: &[Ident], variables| {
                    let names = names.iter().copied();
                    names
                        .filter(|name| self.scopes.lookup(*id, *name, variables).is_some())
                        .collect::<Vec<_>>()
                };
                let names = [find(&absent[0], true), find(&absent[1], false)].concat();
                names.into_iter().map(|name| (owner.clone(), name))
            })
            .collect()
    }

    pub fn evaluate_workspace_with_interrupt(
        &mut self,
        source: &str,
        code: &str,
        active_source: &str,
        sources: &[ModuleSource],
        interrupt: &dyn Fn() -> bool,
    ) -> WorkspaceEvaluation {
        let mut result = empty_evaluation();
        let parsed = self.parser.parse(source, code, interrupt);
        let requested = parsed.as_ref().ok().and_then(|command| {
            if let Command::Import(name, span) = command {
                Some((name.clone(), *span))
            } else {
                None
            }
        });
        let cached = self.module.as_ref().is_some_and(|module| {
            module.source == active_source
                && module.inputs == sources
                && requested.as_ref().is_none_or(|(name, _)| {
                    native_module(name) || module.modules.contains_key(name)
                })
        });
        let command_source = Source::new(source, code);
        let prepared = if cached {
            None
        } else {
            Some(
                self.prepare_modules(
                    active_source,
                    sources,
                    requested
                        .as_ref()
                        .map(|(name, span)| (name.as_str(), &command_source, *span)),
                    interrupt,
                    &mut Vec::new(),
                ),
            )
        };
        let mut unchanged = cached;
        match prepared {
            Some(Ok(graph)) => {
                unchanged = self
                    .module
                    .as_ref()
                    .is_some_and(|m| m.source == active_source && m.sources == graph.sources);
                if !unchanged {
                    result = self.load_modules(active_source, graph, interrupt);
                } else if let Some(module) = &mut self.module {
                    module.inputs = sources.to_vec();
                }
            }
            Some(Err(diagnostic)) => result.diagnostic = Some(diagnostic),
            None => {}
        }
        if unchanged && code.is_empty() && result.diagnostic.is_none() && interrupt() {
            result.diagnostic = Some(Diagnostic::at(
                &Source::new(source, code),
                Span { start: 0, end: 0 },
                "Interrupted",
                "Execution was interrupted.",
            ));
        }
        let failed = result.diagnostic.is_some();
        self.content_paused = failed;
        let status = self
            .module
            .as_ref()
            .filter(|_| !failed)
            .map(|module| ModuleStatus {
                name: module.name.clone(),
                reloaded: !unchanged,
            });
        if !failed && !code.is_empty() {
            let mut command = self.evaluate_repl(source, code, parsed, interrupt);
            result.output.push_str(&command.output);
            command.output = result.output;
            result = command;
        }
        WorkspaceEvaluation {
            result,
            module: status,
        }
    }

    fn prepare_modules(
        &self,
        active: &str,
        sources: &[ModuleSource],
        requested: Option<(&str, &Source, Span)>,
        interrupt: &dyn Fn() -> bool,
        missing: &mut Vec<MissingModule>,
    ) -> Result<PreparedModules, Diagnostic> {
        let active_input = sources.iter().find(|s| s.source == active).ok_or_else(|| {
            Diagnostic::at(
                &Source::new(active, ""),
                Span { start: 0, end: 0 },
                "ModuleImport",
                "The active module source is not available.",
            )
        })?;
        // Read module headers through the parser. Never derive semantic names from filenames.
        // Unreachable editor files do not need to parse successfully.
        let mut named = BTreeMap::new();
        let mut locations = BTreeSet::new();
        for input in sources {
            if !locations.insert(&input.source) {
                return Err(Diagnostic::at(
                    &Source::new(&input.source, &input.code),
                    Span { start: 0, end: 0 },
                    "ModuleImport",
                    "Each supplied module must have a distinct source URI.",
                ));
            }
            if interrupt() {
                return Err(Diagnostic::at(
                    &Source::new(&input.source, &input.code),
                    Span { start: 0, end: 0 },
                    "Interrupted",
                    "Execution was interrupted.",
                ));
            }
            if let Some(name) = self
                .parser
                .module_header(&input.source, &input.code, interrupt)
            {
                named.entry(name).or_insert_with(Vec::new).push(input);
            }
        }
        let active_module = self
            .parser
            .parse_module(active, &active_input.code, interrupt)?;
        let root = active_module.name.clone();
        let mut modules = BTreeMap::new();
        modules.insert(root.clone(), (active_input.clone(), active_module));
        if named
            .get(&root)
            .is_some_and(|candidates| candidates.len() != 1)
        {
            return Err(Diagnostic::at(
                &Source::new(active, &active_input.code),
                Span { start: 0, end: 0 },
                "ModuleImport",
                "The active module has more than one supplied source.",
            ));
        }
        let mut roots = vec![root.clone()];
        for name in self
            .imports
            .iter()
            .map(String::as_str)
            .chain(requested.map(|(name, _, _)| name))
        {
            let active_location = Source::new(active, &active_input.code);
            let (location, span) = requested
                .filter(|(requested, _, _)| *requested == name)
                .map(|(_, location, span)| (location, span))
                .unwrap_or((&active_location, Span { start: 0, end: 0 }));
            if native_module(name) || modules.contains_key(name) {
                continue;
            }
            let Some(input) = source_for(name, &named, location, span, missing)? else {
                continue;
            };
            let parsed = self
                .parser
                .parse_module(&input.source, &input.code, interrupt)?;
            if parsed.name != name {
                return Err(Diagnostic::at(
                    &Source::new(&input.source, &input.code),
                    Span { start: 0, end: 0 },
                    "ModuleNameMismatch",
                    format!(
                        "Expected module {name:?}, but the source declares {:?}.",
                        parsed.name
                    ),
                ));
            }
            roots.push(name.into());
            modules.insert(name.into(), (input.clone(), parsed));
        }
        let mut pending = roots.clone();
        let mut order = Vec::new();
        let mut visited = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !visited.insert(name.clone()) {
                continue;
            }
            let (input, module) = &modules[&name];
            let imports: Vec<_> = module
                .declarations
                .iter()
                .filter_map(|(c, _)| {
                    if let Command::Import(n, s) | Command::Extend(n, s) = c {
                        Some((n.clone(), *s))
                    } else {
                        None
                    }
                })
                .collect();
            let location = Source::new(&input.source, &input.code);
            for (dependency, span) in imports.into_iter().rev() {
                if native_module(&dependency) {
                    continue;
                }
                if !modules.contains_key(&dependency) {
                    let Some(input) = source_for(&dependency, &named, &location, span, missing)?
                    else {
                        continue;
                    };
                    let parsed = self
                        .parser
                        .parse_module(&input.source, &input.code, interrupt)?;
                    if parsed.name != dependency {
                        return Err(Diagnostic::at(
                            &Source::new(&input.source, &input.code),
                            Span { start: 0, end: 0 },
                            "ModuleNameMismatch",
                            format!(
                                "Expected module {dependency:?}, but the source declares {:?}.",
                                parsed.name
                            ),
                        ));
                    }
                    modules.insert(dependency.clone(), (input.clone(), parsed));
                }
                pending.push(dependency);
            }
            order.push(name);
        }
        if let Some(first) = missing.first() {
            return Err(Diagnostic {
                kind: "ModuleImport".into(),
                message: format!("Module {:?} has no supplied source.", first.name),
                location: first.location.clone(),
            });
        }
        // Reject pure extension cycles before initialization.
        // Reference: semantics/dynamic/Import.java, extendCurrentModule.
        for (name, (input, module)) in &modules {
            for (command, _) in &module.declarations {
                if let Command::Extend(dependency, span) = command {
                    if dependency_path(dependency, name, &modules, true) {
                        let kind = "CyclicExtend";
                        return Err(Diagnostic::at(
                            &Source::new(&input.source, &input.code),
                            *span,
                            kind,
                            format!(
                                "Module {name:?} has a cyclic extension through {dependency:?}."
                            ),
                        ));
                    }
                }
            }
        }
        // A postorder initializes dependencies before their importers and visits diamonds once.
        order.clear();
        let mut seen = BTreeSet::new();
        let mut initializing = BTreeSet::new();
        let mut pending: Vec<_> = roots
            .iter()
            .rev()
            .map(|name| (name.clone(), false))
            .collect();
        while let Some((name, expanded)) = pending.pop() {
            if expanded {
                initializing.remove(&name);
                order.push(name);
                continue;
            }
            if !seen.insert(name.clone()) {
                continue;
            }
            initializing.insert(name.clone());
            pending.push((name.clone(), true));
            let declarations = &modules[&name].1.declarations;
            for (command, _) in declarations
                .iter()
                .rev()
                .filter(|(c, _)| matches!(c, Command::Import(..)))
                .chain(
                    declarations
                        .iter()
                        .rev()
                        .filter(|(c, _)| matches!(c, Command::Extend(..))),
                )
            {
                if let Command::Import(dependency, _) | Command::Extend(dependency, _) = command {
                    if modules.contains_key(dependency) {
                        if let Command::Extend(_, span) = command {
                            if initializing.contains(dependency) {
                                let input = &modules[&name].0;
                                return Err(Diagnostic::at(
                                    &Source::new(&input.source, &input.code),
                                    *span,
                                    "CyclicImportExtend",
                                    format!(
                                        "Module {dependency:?} is not initialized during extension."
                                    ),
                                ));
                            }
                        }
                        pending.push((dependency.clone(), false));
                    }
                }
            }
        }
        let snapshots = modules
            .values()
            .map(|(i, _)| (i.source.clone(), i.code.clone()))
            .collect();
        Ok(PreparedModules {
            root,
            roots,
            modules,
            order,
            sources: snapshots,
            inputs: sources.to_vec(),
            ancestors: RefCell::default(),
        })
    }
    /// The modules in the order of their initialization, with their scopes.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn module_order(
        &self,
        sources: &[ModuleSource],
    ) -> Result<Vec<(String, usize)>, Diagnostic> {
        let active = &sources[0].source;
        let graph = self.prepare_modules(active, sources, None, &|| false, &mut Vec::new())?;
        let module = self.module.as_ref().expect("The program is loaded.");
        let scoped = graph.order.into_iter().map(|name| {
            let scope = module.modules[&name];
            (name, scope)
        });
        Ok(scoped.collect())
    }
    pub(super) fn module_evaluator<'s>(
        &'s mut self,
        source: Source,
        scope: usize,
        interrupt: &'s dyn Fn() -> bool,
    ) -> Evaluator<'s> {
        Evaluator {
            session: self,
            source: Arc::new(source),
            interrupt,
            scope,
            output: String::new(),
            depth: 0,
            stack_base: stack_address(),
            loops: 0,
            accumulators: Vec::new(),
            control_labels: Vec::new(),
            visits: Vec::new(),
            type_bindings: crate::VecMap::new(),
            dynamic_type_bindings: crate::VecMap::new(),
            function_name: None,
            current_span: Span { start: 0, end: 0 },
            literal_span: None,
        }
    }

    fn load_modules(
        &mut self,
        active: &str,
        graph: PreparedModules,
        interrupt: &dyn Fn() -> bool,
    ) -> Evaluation {
        let mut result = empty_evaluation();
        let saved = self.replace_environment(ModuleEnvironment::default());
        let mut scopes = BTreeMap::new();
        for (name, (_, module)) in &graph.modules {
            let id = self.scopes.allocate_detached();
            let scope = self.scopes.get_mut(id);
            scope.module_name = Some(name.clone());
            scope.root = Some(id);
            // ModuleEnvironment.extend inherits this flag. Imports do not.
            scope.bootstrap_parser = extension_ancestors(name, &graph)
                .iter()
                .any(|ancestor| graph.modules[ancestor].1.bootstrap_parser);
            scope.exports = Some(module_exports(module));
            for (command, visibility) in &module.declarations {
                if let (
                    Command::Statement(Stmt {
                        kind: StmtKind::Declare(_, variables),
                        ..
                    }),
                    ModuleVisibility::Public,
                ) = (command, visibility)
                {
                    scope
                        .public_variables
                        .extend(variables.iter().map(|(name, _)| (*name).into()));
                }
            }
            scopes.insert(name.clone(), id);
        }
        for (name, (_, module)) in &graph.modules {
            for (command, _) in &module.declarations {
                if let Command::Import(n, _) = command {
                    if let Some(id) = scopes.get(n) {
                        self.scopes
                            .get_mut(scopes[name])
                            .imports
                            .insert(n.clone(), *id);
                    }
                }
            }
        }
        // Predeclare ADTs for recursive fields and import cycles.
        let mut types = crate::reification::schemas().clone();
        let builtin_names: BTreeSet<_> = types
            .keys()
            .cloned()
            .chain(
                ["Type", "ParseTree", "Exception", "Content", "util::Maybe"]
                    .into_iter()
                    .flat_map(super::salix_libraries::native_type_schemas)
                    .map(|(name, _)| name.to_owned()),
            )
            .collect();
        for (_, module) in graph.modules.values() {
            for (command, _) in &module.declarations {
                if let Command::Import(dependency, _) | Command::Extend(dependency, _) = command {
                    for (name, schema) in super::salix_libraries::native_type_schemas(dependency) {
                        types.entry(name.into()).or_insert_with(|| schema.into());
                    }
                }
            }
        }
        for (owner, (_, module)) in &graph.modules {
            for (command, _) in &module.declarations {
                if let Command::Data {
                    name, parameters, ..
                } = command
                {
                    let identity = if builtin_names.contains(name)
                        && !imports_builtin_datatype(owner, &graph, name)
                    {
                        format!("{owner}::{name}")
                    } else {
                        name.clone()
                    };
                    types.entry(identity).or_insert_with(|| {
                        crate::fields::Datatype {
                            native_origin: None,
                            order: Vec::new(),
                            overloads: BTreeMap::new(),
                            common_keywords: Vec::new(),
                            reification_incomplete: false,
                            parameters: parameters.clone(),
                            constructors: BTreeMap::new(),
                        }
                        .into()
                    });
                }
            }
        }
        let mut local_types: BTreeMap<String, BTreeSet<Name>> = graph
            .modules
            .iter()
            .map(|(n, (_, m))| {
                let mut names: BTreeSet<_> = m
                    .declarations
                    .iter()
                    .filter_map(|(c, _)| match c {
                        Command::Data { name, .. }
                        | Command::Alias { name, .. }
                        | Command::Grammar { name, .. } => Some(name.into()),
                        _ => None,
                    })
                    .collect();
                if m.declarations.iter().any(
                    |(command, _)| matches!(command, Command::Extend(name, _) if name == "Content"),
                ) {
                    names.extend(
                        super::salix_libraries::native_type_schemas("Content")
                            .into_iter()
                            .map(|(name, _)| Name::from(name)),
                    );
                    names.extend(["Body", "ViewColumn"].map(Name::from));
                }
                if m.declarations.iter().any(
                    |(command, _)| matches!(command, Command::Extend(name, _) if name == "ParseTree"),
                ) {
                    names.extend(crate::reification::schemas().keys().map(Name::from));
                    names.insert("Tree".into());
                }
                (n.clone(), names)
            })
            .collect();
        for name in &graph.order {
            let inherited: BTreeSet<_> = extension_ancestors(name, &graph)
                .iter()
                .flat_map(|n| local_types[n].iter().copied())
                .collect();
            local_types.get_mut(name).unwrap().extend(inherited);
        }
        let mut aliases: BTreeMap<Name, Shared<Alias>> = BTreeMap::new();
        for (_, module) in graph.modules.values() {
            for (command, _) in &module.declarations {
                if let Command::Import(dependency, _) | Command::Extend(dependency, _) = command {
                    for (name, schema) in super::salix_libraries::native_type_schemas(dependency) {
                        aliases.insert(
                            format!("{dependency}::{name}").into(),
                            Alias {
                                parameters: schema.parameters.clone(),
                                ty: if schema.parameters.is_empty() {
                                    Type::Named(name.into())
                                } else {
                                    Type::Applied(name.into(), schema.parameters.into())
                                },
                            }
                            .into(),
                        );
                    }
                    if matches!(dependency.as_str(), "Type" | "ParseTree" | "Prelude") {
                        for (name, schema) in crate::reification::schemas() {
                            aliases.insert(
                                format!("{dependency}::{name}").into(),
                                Alias {
                                    parameters: schema.parameters.clone(),
                                    ty: if schema.parameters.is_empty() {
                                        Type::Named(name.clone().into())
                                    } else {
                                        Type::Applied(
                                            name.clone().into(),
                                            schema.parameters.clone().into(),
                                        )
                                    },
                                }
                                .into(),
                            );
                        }
                    }
                }
            }
        }
        for (module, (_, parsed)) in &graph.modules {
            for (command, _) in &parsed.declarations {
                if let Command::Data {
                    name, parameters, ..
                } = command
                {
                    let identity = datatype_identity(&types, module, name);
                    aliases.insert(
                        format!("{module}::{name}").into(),
                        Alias {
                            parameters: parameters.clone(),
                            ty: if parameters.is_empty() {
                                Type::Named(identity.into())
                            } else {
                                Type::Applied(identity.into(), parameters.clone().into())
                            },
                        }
                        .into(),
                    );
                }
            }
        }
        let mut initialized = BTreeMap::new();
        // Keep reuse inside this load so a new source graph builds its own definitions.
        let mut prepared_grammars = HashMap::new();
        let grammar_modules: BTreeSet<&String> = graph
            .modules
            .iter()
            .filter(|(_, (_, module))| {
                let mut commands = module.declarations.iter().map(|(command, _)| command);
                commands.any(|command| matches!(command, Command::Grammar { .. }))
            })
            .map(|(name, _)| name)
            .collect();
        let mut stores: BTreeMap<String, ModuleEnvironment> = BTreeMap::new();
        'initialize: for name in &graph.order {
            let (input, module) = &graph.modules[name];
            // Import.loadModule predeclares local types before an import recurses.
            // A forward edge in this postorder reenters such a module.
            for (command, _) in &module.declarations {
                let Command::Import(dependency, _) = command else {
                    continue;
                };
                if dependency == name || stores.contains_key(dependency) {
                    continue;
                }
                let Some((source, imported)) = graph.modules.get(dependency) else {
                    continue;
                };
                let pending: Vec<_> = imported
                    .declarations
                    .iter()
                    .filter(|(command, _)| matches!(command, Command::Alias { .. }))
                    .map(|(command, _)| command.clone())
                    .collect();
                if pending.is_empty() {
                    continue;
                }
                let early = graph_environment(
                    dependency,
                    &graph,
                    &stores,
                    &types,
                    &aliases,
                    &local_types,
                    true,
                );
                let inherited = early.aliases.clone();
                self.replace_environment(early);
                let source = Source::new(&source.source, &source.code);
                let mut evaluator = self.module_evaluator(source, scopes[dependency], interrupt);
                if let Err(error) = evaluator.initialize_aliases(pending, true) {
                    result.diagnostic = Some(match error {
                        ExecutionError::Diagnostic(diagnostic) => *diagnostic,
                        _ => unreachable!("Type declarations do not evaluate statements."),
                    });
                    break 'initialize;
                }
                let mut declared = BTreeMap::new();
                for (command, _) in &imported.declarations {
                    if let Command::Alias { name, .. } = command {
                        if let Some(alias) = self
                            .aliases
                            .get(name.as_str())
                            .filter(|_| !inherited.contains_key(name.as_str()))
                        {
                            declared.insert(name.into(), alias.clone());
                            aliases.insert(format!("{dependency}::{name}").into(), alias.clone());
                        }
                    }
                }
                stores.insert(
                    dependency.clone(),
                    ModuleEnvironment {
                        aliases: declared.into(),
                        ..ModuleEnvironment::default()
                    },
                );
            }
            // Normal initialization resolves the module's own aliases again with imports.
            stores.remove(name);
            let mut environment =
                graph_environment(name, &graph, &stores, &types, &aliases, &local_types, false);
            // Modules.fuse composes the module with Grammar.dependencies: its extends, its
            // direct imports, and the extends of those imports. Syntax that a module only
            // reaches through the imports of an import is not visible.
            let visible: BTreeSet<String> =
                grammar_dependencies(name, &graph).into_iter().collect();
            // These modules determine the grammar, because a load does not change a module.
            let contributors: Vec<&String> = graph
                .order
                .iter()
                .filter(|dependency| {
                    grammar_modules.contains(dependency)
                        && (*dependency == name || visible.contains(*dependency))
                })
                .collect();
            if !contributors.is_empty() {
                match prepared_grammars.entry(contributors) {
                    Entry::Occupied(entry) => {
                        if interrupt() {
                            result.diagnostic = Some(Diagnostic::at(
                                &Source::new(&input.source, &input.code),
                                Span { start: 0, end: 0 },
                                "Interrupted",
                                "Execution was interrupted.",
                            ));
                            break;
                        }
                        environment.grammar = Shared::clone(entry.get());
                    }
                    Entry::Vacant(entry) => {
                        let (grammar_codes, grammar_origins): (Vec<_>, Vec<_>) = entry
                            .key()
                            .iter()
                            .flat_map(|dependency| {
                                let (origin, module) = &graph.modules[*dependency];
                                let dependencies = grammar_dependencies(dependency, &graph);
                                module.declarations.iter().filter_map(move |(command, _)| {
                                    let Command::Grammar { code, span, .. } = command else {
                                        return None;
                                    };
                                    let entry = super::runtime_grammar::GrammarEntry {
                                        code: code.clone(),
                                        module: (*dependency).clone(),
                                        dependencies: dependencies.clone(),
                                    };
                                    Some((entry, (origin, *span)))
                                })
                            })
                            .unzip();
                        let (grammar_source, contexts) =
                            super::runtime_grammar::grammar_source(&grammar_codes);
                        match crate::grammar_values::declarations_with_contexts(
                            &input.source,
                            &grammar_source,
                            &contexts,
                            interrupt,
                        ) {
                            Ok((types, Value::Map(definitions))) => {
                                let grammar =
                                    Shared::from(super::runtime_grammar::GrammarEnvironment {
                                        types,
                                        declarations: grammar_codes,
                                        definitions,
                                    });
                                entry.insert(grammar.clone());
                                self.concrete_patterns.get_mut().loaded_module(
                                    name,
                                    &input.code,
                                    &grammar,
                                );
                                environment.grammar = grammar;
                            }
                            Ok(_) => unreachable!(),
                            Err(mut diagnostic) => {
                                if let Some((context, (origin, span))) =
                                    contexts.iter().zip(grammar_origins).find(|(context, _)| {
                                        context.span.start <= diagnostic.location.offset
                                            && diagnostic.location.offset <= context.span.end
                                    })
                                {
                                    let offset = (span.start + diagnostic.location.offset
                                        - context.span.start)
                                        .min(span.end);
                                    let end = (offset + diagnostic.location.length).min(span.end);
                                    diagnostic = Diagnostic::at(
                                        &Source::new(&origin.source, &origin.code),
                                        Span { start: offset, end },
                                        &diagnostic.kind,
                                        diagnostic.message,
                                    );
                                }
                                result.diagnostic = Some(diagnostic);
                                break;
                            }
                        }
                    }
                }
            }
            environment.extensions = module
                .declarations
                .iter()
                .filter_map(|(command, _)| {
                    if let Command::Extend(dependency, _) = command {
                        scopes.get(dependency).map(|id| (dependency.clone(), *id))
                    } else {
                        None
                    }
                })
                .collect();
            self.scopes.get_mut(scopes[name]).environment = Some(environment.clone());
            self.replace_environment(environment);
            let source = Source::new(&input.source, &input.code);
            let mut evaluator = self.module_evaluator(source, scopes[name], interrupt);
            let mut declarations = module.declarations.clone();
            for (command, _) in &mut declarations {
                if let Command::Data { name: local, .. } = command {
                    *local = datatype_identity(&types, name, local);
                }
            }
            let outcome = evaluator.initialize_module(declarations);
            result.output.push_str(&evaluator.output);
            if let Err(error) = outcome {
                result.diagnostic = Some(match error {
                    ExecutionError::Diagnostic(d) => *d,
                    ExecutionError::Thrown(exception) => exception.diagnostic,
                    ExecutionError::Transfer(_) => Diagnostic::at(
                        &evaluator.source,
                        Span { start: 0, end: 0 },
                        "UnexpectedControlFlow",
                        "Control flow has no enclosing target.",
                    ),
                });
                break;
            }
            self.scopes.get_mut(scopes[name]).environment = Some(ModuleEnvironment {
                extensions: self
                    .scopes
                    .get(scopes[name])
                    .environment
                    .as_ref()
                    .unwrap()
                    .extensions
                    .clone(),
                imports: self.imports.clone(),
                datatypes: self.datatypes.clone(),
                aliases: self.aliases.clone(),
                grammar: self.grammar_environment.clone(),
                visible_types: self.visible_types.clone(),
                local_types: local_types[name].clone().into(),
            });
            let mut local_data = crate::fields::Datatypes::new();
            let mut local_aliases = BTreeMap::new();
            for (command, _) in &module.declarations {
                match command {
                    Command::Extend(name, _) if name == "Content" => {
                        local_aliases.extend(super::content::aliases("Content"));
                    }
                    Command::Data {
                        name: local,
                        keywords,
                        constructors,
                        ..
                    } => {
                        let names: BTreeSet<_> = constructors.iter().map(|(n, _)| n).collect();
                        let identity = datatype_identity(&types, name, local);
                        let mut schema = self.datatypes[&identity].clone();
                        schema.constructors.retain(|n, _| names.contains(n));
                        schema.overloads.retain(|n, _| names.contains(n));
                        schema.common_keywords.retain(|field| {
                            keywords.iter().any(|declared| declared.name == field.name)
                        });
                        let target = local_data.entry(identity).or_insert_with(|| {
                            crate::fields::Datatype {
                                native_origin: None,
                                order: Vec::new(),
                                overloads: BTreeMap::new(),
                                common_keywords: Vec::new(),
                                reification_incomplete: schema.reification_incomplete,
                                parameters: schema.parameters.clone(),
                                constructors: BTreeMap::new(),
                            }
                            .into()
                        });
                        target.merge_variants(&schema);
                    }
                    Command::Alias { name: local, .. } => {
                        let alias = self.aliases[local.as_str()].clone();
                        local_aliases.insert(local.into(), alias.clone());
                        aliases.insert(format!("{name}::{local}").into(), alias);
                    }
                    _ => {}
                }
            }
            // Qualified names belong to the extending module as well as the base.
            for local in &local_types[name] {
                if let Some(alias) = self.aliases.get(local.as_str()) {
                    aliases.insert(format!("{name}::{local}").into(), alias.clone());
                } else if self.grammar_environment.types.contains_key(local.as_str()) {
                    aliases.insert(
                        format!("{name}::{local}").into(),
                        Alias {
                            parameters: vec![],
                            ty: Type::Syntax(
                                crate::grammar_values::SyntaxType::Sort(local.to_string()).into(),
                            ),
                        }
                        .into(),
                    );
                } else if let Some(schema) = self.datatypes.get(local.as_str()) {
                    aliases.insert(
                        format!("{name}::{local}").into(),
                        Alias {
                            parameters: schema.parameters.clone(),
                            ty: if schema.parameters.is_empty() {
                                Type::Named(*local)
                            } else {
                                Type::Applied(*local, schema.parameters.clone().into())
                            },
                        }
                        .into(),
                    );
                }
            }
            stores.insert(
                name.clone(),
                ModuleEnvironment {
                    datatypes: local_data.into(),
                    aliases: local_aliases.into(),
                    ..ModuleEnvironment::default()
                },
            );
            initialized.insert(
                name.clone(),
                ModuleEnvironment {
                    extensions: self
                        .scopes
                        .get(scopes[name])
                        .environment
                        .as_ref()
                        .unwrap()
                        .extensions
                        .clone(),
                    imports: self.imports.clone(),
                    datatypes: Shared::default(),
                    aliases: Shared::default(),
                    grammar: self.grammar_environment.clone(),
                    visible_types: self.visible_types.clone(),
                    local_types: local_types[name].clone().into(),
                },
            );
        }
        if result.diagnostic.is_none() {
            self.dispose_current_content();
            for (name, mut env) in initialized {
                let context = graph_environment(
                    &name,
                    &graph,
                    &stores,
                    &types,
                    &aliases,
                    &local_types,
                    false,
                );
                env.datatypes = context.datatypes;
                env.aliases = context.aliases;
                self.scopes.get_mut(scopes[&name]).environment = Some(env);
            }
            let scope = scopes[&graph.root];
            self.scopes.get_mut(0).parent = Some(scope);
            for name in &graph.roots {
                if name != &graph.root {
                    self.scopes
                        .get_mut(0)
                        .imports
                        .insert(name.clone(), scopes[name]);
                }
            }
            for (name, id) in &mut self.scopes.get_mut(0).imports {
                if let Some(replacement) = scopes.get(name) {
                    *id = *replacement;
                }
            }
            self.module = Some(ActiveModule {
                source: active.into(),
                name: graph.root,
                scope,
                sources: graph.sources,
                inputs: graph.inputs,
                modules: scopes,
            });
        }
        self.replace_environment(saved);
        self.scopes.collect();
        result
    }
}

impl Evaluator<'_> {
    // ModuleEnvironment.extend copies bindings and imports. Declared functions use
    // cloneInto(this). Closures stored in variables keep their original environment.
    /// ModuleEnvironment.extendFunctionEnv keeps all constructors and functions
    /// of one name. `None` means that the extended binding alone is correct.
    fn join_callables(&self, existing: &Binding, extended: &Binding) -> Option<Value> {
        if !existing.callable_declaration || !extended.callable_declaration {
            return None;
        }
        let alternatives = |value: &Value| match value {
            Value::Function(functions) => Some(functions.clone()),
            Value::Constructor(constructor) => {
                Some(vec![self.constructor_alternative(constructor)].into())
            }
            _ => None,
        };
        let mut joined = alternatives(&existing.value)?;
        // A diamond contributes the same source declaration only once. The
        // datatype, name, and field types identify a constructor. A built-in
        // constructor can come from two modules.
        for function in alternatives(&extended.value)? {
            if !joined.iter().any(|old| {
                old.syntax == function.syntax
                    && (matches!(function.body, FunctionBody::Constructor(_))
                        || old.source.name() == function.source.name())
            }) {
                joined.push(function);
            }
        }
        // The same constructor on both sides stays a constructor.
        if joined.len() == 1 && matches!(extended.value, Value::Constructor(_)) {
            return None;
        }
        Some(Value::Function(joined))
    }

    pub(super) fn extend_module(
        &mut self,
        name: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if name == "Content" {
            return self.extend_content(span);
        }
        if name == "ParseTree" {
            return self.extend_parse_tree(span);
        }
        let target = self
            .session
            .scopes
            .get(self.scope)
            .environment
            .as_ref()
            .and_then(|environment| environment.extensions.get(name))
            .copied();
        let Some(target) = target else {
            return Err(self.error(
                span,
                "UnsupportedModule",
                format!("Module {name:?} is not available for extension."),
            ));
        };
        self.check(span)?;
        let base = self.session.scopes.get(target);
        let mut bindings = base.bindings.clone();
        let mut shadowed_constructors = base.shadowed_constructors.clone();
        let datatype_defaults = base.datatype_defaults.clone();
        let public_variables = base.public_variables.clone();
        let imports = base.imports.clone();
        let exports = base.exports.clone().unwrap_or_default();
        let environment = base.environment.clone().unwrap_or_default();
        for (name, binding) in bindings.iter_mut().chain(&mut shadowed_constructors) {
            inherit(*name, &mut binding.value, self.scope);
        }
        let scope = self.session.scopes.get_mut(self.scope);
        scope.imports.extend(imports);
        scope.public_variables.extend(public_variables);
        scope.shadowed_constructors.extend(shadowed_constructors);
        for (datatype, defaults) in datatype_defaults {
            scope.add_datatype_defaults(datatype, defaults);
        }
        scope
            .exports
            .get_or_insert_with(BTreeSet::new)
            .extend(exports.iter().cloned());
        for (name, mut binding) in bindings {
            // A native schema imported by the base is available in the
            // extender, but does not replace a declaration already there.
            let scope = self.session.scopes.get(self.scope);
            if !exports.contains(name.as_str())
                && scope.bindings.contains_key(name)
                && matches!(&binding.value, Value::Constructor(constructor)
                    if crate::reification::schemas()
                        .get(constructor.datatype.as_str())
                        .and_then(|schema| schema.constructors.get(name.as_str()))
                        .is_some_and(|fields| fields.positional == constructor.fields))
            {
                continue;
            }
            if let Some(existing) = scope.bindings.get(name) {
                if let Some(joined) = self.join_callables(existing, &binding) {
                    binding.value = joined;
                    binding.ty = binding.value.ty();
                }
            }
            self.session
                .scopes
                .get_mut(self.scope)
                .bindings
                .insert(name, binding);
        }
        self.session.imports.extend(environment.imports);
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn check_import_collision(
        &self,
        name: Ident,
        span: Span,
        ignore_keyword_defaults: bool,
    ) -> Result<(), ExecutionError> {
        let mut cursor = Some(self.scope);
        while let Some(id) = cursor {
            let scope = self.session.scopes.get(id);
            if scope.bindings.get(name).is_some() {
                return Ok(());
            }
            if !scope.has_imports() {
                cursor = scope.parent;
                continue;
            }
            let exporters = self.session.scopes.exporters(id, name);
            let compatible = &exporters.compatible[usize::from(ignore_keyword_defaults)];
            if compatible.get() {
                return Ok(());
            }
            if exporters.scopes.is_empty() {
                if id == 0 {
                    return Ok(());
                }
                cursor = scope.parent;
                continue;
            }
            let bindings: Vec<_> = exporters
                .scopes
                .iter()
                .filter_map(|target| self.session.scopes.get(*target).exported_binding(name))
                .collect();
            if bindings.len() > 1
                && !bindings
                    .iter()
                    .all(|b| matches!(b.value, Value::Function(_)))
                && !(bindings
                    .iter()
                    .any(|b| matches!(b.value, Value::Function(_)))
                    && bindings.iter().all(|b| {
                        b.callable_declaration
                            && matches!(b.value, Value::Function(_) | Value::Constructor(_))
                    }))
            {
                let constructors_compatible = bindings.iter().enumerate().all(|(index, left)| {
                    bindings[index + 1..].iter().all(|right| {
                        match (&left.value, &right.value) {
                            (Value::Constructor(a), Value::Constructor(b)) => {
                                // ConstructorFunction.call selects arguments by dynamic type.
                                let disjoint = a.fields.len() != b.fields.len()
                                    || a.fields.iter().zip(&b.fields).any(|((a, _), (b, _))| {
                                        !a.is_subtype_of(b)
                                            && !b.is_subtype_of(a)
                                            && !a.intersects(b)
                                    });
                                disjoint
                                    || a.datatype == b.datatype
                                        && a.fields == b.fields
                                        && a.type_parameters == b.type_parameters
                                        // Common keyword defaults belong to the datatype,
                                        // as in Box2Text, Tree2Box and Formatters.
                                        && (ignore_keyword_defaults
                                            || a.keywords.len() == a.common_keywords
                                                && b.keywords.len() == b.common_keywords)
                            }
                            _ => false,
                        }
                    })
                });
                if !constructors_compatible {
                    return Err(self.error(
                        span,
                        "UnsupportedOverloading",
                        "These imported bindings require unsupported name disambiguation.",
                    ));
                }
            }
            compatible.set(true);
            return Ok(());
        }
        Ok(())
    }
    /// The library adds alternatives to a function with this name: `Type::typeOf`, and the
    /// functions on collections.
    pub(super) fn native_alternatives(&self, name: Ident) -> (bool, bool) {
        let type_of = name == "typeOf"
            && super::library::module_available("Type", None, &self.session.imports);
        let collections = matches!(
            name.as_str(),
            "isEmpty" | "delete" | "domain" | "range" | "invert" | "index" | "split"
        ) || matches!(name.as_str(), "min" | "max")
            && self.session.imports.contains("util::Math");
        (type_of, collections)
    }
    pub(super) fn imported_function(&self, name: Ident) -> Option<TypedValue> {
        let mut cursor = Some(self.scope);
        let mut alternatives = Vec::new();
        let mut external = false;
        let (type_of, native_overloads) = self.native_alternatives(name);
        while let Some(id) = cursor {
            let scope = self.session.scopes.get(id);
            if external {
                if scope
                    .exports
                    .as_ref()
                    .is_some_and(|names| names.contains(name.as_str()))
                {
                    if let Some(Binding {
                        value: Value::Function(functions),
                        callable_declaration: true,
                        ..
                    }) = scope.exported_binding(name)
                    {
                        return Some(TypedValue::plain(Value::Function(functions.clone())));
                    }
                }
                return None;
            }
            // A module scope with no local alternatives gives the same result on each call.
            let key = (id != 0 && scope.module_name.is_some() && alternatives.is_empty())
                .then_some((id, type_of, native_overloads));
            if let Some(found) = key.and_then(|key| {
                let lookups = self.session.scopes.lookups.borrow();
                lookups.get(&key)?.get(&name).cloned()
            }) {
                return found;
            }
            let mut schema_constructor = None;
            let mut constructors = Vec::new();
            if let Some(binding) = scope.bindings.get(name) {
                if !binding.callable_declaration {
                    return None;
                }
                match &binding.value {
                    Value::Function(functions) => {
                        alternatives.extend(functions.iter().cloned());
                    }
                    Value::Constructor(c)
                        if crate::reification::schemas()
                            .get(c.datatype.as_str())
                            .and_then(|s| s.constructors.get(name.as_str()))
                            .is_some_and(|fields| fields.positional == c.fields) =>
                    {
                        schema_constructor = Some(c.clone())
                    }
                    Value::Constructor(c) if scope.module_name.is_some() => {
                        constructors.push((0, c));
                    }
                    _ => return None,
                }
            }
            // Environment.getAllFunctions collects named clauses from each local scope.
            // ModuleEnvironment adds imports after the local and module clauses.
            if id != 0 && scope.module_name.is_none() {
                cursor = scope.parent;
                continue;
            }
            let copies_local_schema = |candidate: &crate::value::Constructor| {
                schema_constructor.as_ref().is_some_and(|local| {
                    local.datatype == candidate.datatype
                        && local.fields == candidate.fields
                        && local.source.name() == candidate.source.name()
                })
            };
            let exporters = scope
                .has_imports()
                .then(|| self.session.scopes.exporters(id, name));
            let exporters = exporters.as_deref().map_or(&[][..], |found| &found.scopes);
            let mut add_bucket = |modules: &mut dyn Iterator<Item = &String>| {
                let first = alternatives.len();
                // The providers that add primary and default alternatives to this bucket.
                let (mut primaries, mut defaults) = (0, 0);
                for target in modules.filter_map(|name| scope.imports.get(name)) {
                    if !exporters.contains(target) {
                        continue;
                    }
                    let Some(binding) = self
                        .session
                        .scopes
                        .get(*target)
                        .exported_binding(name)
                        .filter(|binding| binding.callable_declaration)
                    else {
                        continue;
                    };
                    match &binding.value {
                        Value::Function(functions) => {
                            let (mut primary, mut default) = (false, false);
                            for function in functions {
                                if matches!(&function.body, FunctionBody::Constructor(c) if copies_local_schema(c))
                                {
                                    continue;
                                }
                                let declared = |f: &FunctionCandidate| {
                                    f.syntax == function.syntax
                                        && f.source.name() == function.source.name()
                                };
                                // AbstractFunction.equals: the same declaration environment and AST.
                                // Keep the earlier uncertain candidate if a later
                                // bucket also exports its declaration.
                                if alternatives.iter().any(|f| {
                                    !f.unresolved_import_order
                                        && (Arc::ptr_eq(&f.function, &function.function)
                                            || (f.environment == function.environment
                                                && declared(f)))
                                }) {
                                    continue;
                                }
                                // A copy of a declaration from an extended module has its own
                                // environment. It is a separate alternative, but it does not make
                                // its provider a second source of this declaration.
                                if !alternatives.iter().any(declared) {
                                    primary |= !function.is_default;
                                    default |= function.is_default;
                                }
                                alternatives.push(function.clone());
                            }
                            primaries += usize::from(primary);
                            defaults += usize::from(default);
                        }
                        Value::Constructor(constructor) if !copies_local_schema(constructor) => {
                            constructors.push((alternatives.len(), constructor));
                        }
                        _ => (),
                    }
                }
                // OverloadedFunction tries all primary candidates before the default candidates,
                // and a constructor is a default candidate. The import order matters only
                // between alternatives of one class from different providers.
                let bucket = &mut alternatives[first..];
                let mut bucket_defaults = bucket.iter().filter(|function| function.is_default);
                let same_default = bucket_defaults.next().is_some_and(|first| {
                    let Some(value) = boolean_default(first) else {
                        return false;
                    };
                    bucket_defaults.all(|function| {
                        function.parameter_types == first.parameter_types
                            && boolean_default(function) == Some(value)
                    })
                });
                // The order matters only when clauses from different environments can overlap.
                for index in 0..bucket.len() {
                    let function = &bucket[index];
                    let class_unresolved = if function.is_default {
                        defaults > 1 && !same_default
                    } else {
                        primaries > 1
                    };
                    if class_unresolved
                        && bucket.iter().any(|other| {
                            function.environment != other.environment
                                && !disjoint_clauses(function, other)
                        })
                    {
                        bucket[index].unresolved_import_order = true;
                    }
                }
            };
            if exporters.is_empty() {
            } else if scope.import_capacity_known {
                for modules in scope.import_order.buckets() {
                    add_bucket(&mut modules.iter());
                }
            } else {
                add_bucket(&mut scope.imports.keys());
            }
            if native_overloads && (!alternatives.is_empty() || !constructors.is_empty()) {
                alternatives.extend(self.collection_functions(&name));
            }
            // A constructor of `ParseTree` is in the scope of the module itself. A constructor of an
            // import can overload it: `error` of `Message`.
            let overloaded_constructors = schema_constructor
                .as_ref()
                .or(constructors.first().map(|(_, first)| *first))
                .is_some_and(|first| {
                    constructors.iter().any(|(_, candidate)| {
                        candidate.datatype != first.datatype || candidate.fields != first.fields
                    })
                });
            if !alternatives.is_empty() || overloaded_constructors {
                for (index, (position, constructor)) in constructors.into_iter().enumerate() {
                    alternatives
                        .insert(position + index, self.constructor_alternative(constructor));
                }
                // Type.typeOf(value) participates in source overload dispatch.
                if type_of {
                    alternatives.push(self.type_of_function());
                }
                if let Some(constructor) = schema_constructor {
                    alternatives.push(self.constructor_alternative(&constructor));
                }
                let result = TypedValue::plain(Value::Function(alternatives.into()));
                if let Some(key) = key {
                    self.session
                        .scopes
                        .lookups
                        .borrow_mut()
                        .entry(key)
                        .or_default()
                        .insert(name.to_owned(), Some(result.clone()));
                }
                return Some(result);
            }
            if !constructors.is_empty() || schema_constructor.is_some() {
                if let Some(key) = key {
                    self.session
                        .scopes
                        .lookups
                        .borrow_mut()
                        .entry(key)
                        .or_default()
                        .insert(name.to_owned(), None);
                }
                return None;
            }
            external = id == 0;
            cursor = scope.parent;
        }
        None
    }
    pub(super) fn module_scope(&self) -> Option<usize> {
        let scopes = &self.session.scopes;
        match scopes.get(self.scope).root? {
            // The active module encloses the REPL scope.
            0 => scopes.get(scopes.get(0).parent?).root,
            module => Some(module),
        }
    }
    pub(super) fn repl_scope(&self) -> bool {
        self.session.scopes.get(self.scope).root == Some(0)
    }
    pub(super) fn environment_for_scope(&self, id: usize) -> Option<ModuleEnvironment> {
        let root = self.session.scopes.get(id).root?;
        if root == 0 {
            // Refresh this snapshot when a REPL closure is called from the REPL.
            return if self.repl_scope() {
                None
            } else {
                self.session.repl_environment.clone()
            };
        }
        if self.module_scope() == Some(root) && !self.repl_scope() {
            return None;
        }
        self.session.scopes.get(root).environment.clone()
    }
    pub(super) fn binding_value(
        &self,
        binding: &Binding,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if matches!(binding.value, Value::Uninitialized) {
            return Err(self.error(
                span,
                "UninitializedVariable",
                "The variable is not initialized.",
            ));
        }
        Ok(TypedValue {
            value: binding.value.clone(),
            ty: binding.ty.clone(),
        })
    }

    fn initialize_module(
        &mut self,
        declarations: Vec<(Command, ModuleVisibility)>,
    ) -> Result<BTreeSet<String>, ExecutionError> {
        let mut extensions = Vec::new();
        let mut imports = Vec::new();
        let mut data = Vec::new();
        let mut aliases = Vec::new();
        let mut functions = Vec::new();
        let mut globals = Vec::new();
        let mut exports = BTreeSet::new();
        let mut types = BTreeSet::new();
        let mut alias_names = BTreeSet::new();
        let mut has_syntax = false;
        for (command, visibility) in declarations {
            self.check(Span { start: 0, end: 0 })?;
            match &command {
                Command::Import(..) => imports.push(command),
                Command::Extend(..) => extensions.push(command),
                Command::Grammar { .. } => has_syntax = true,
                Command::Data {
                    name,
                    constructors,
                    span,
                    ..
                } => {
                    let local = name.rsplit("::").next().unwrap();
                    if alias_names.contains(local) {
                        return Err(self.error(
                            *span,
                            "RedeclaredType",
                            "This type name is already declared.",
                        ));
                    }
                    types.insert(local.to_owned());
                    exports.extend(constructors.iter().map(|(name, _)| name.clone()));
                    data.push(command);
                }
                Command::Alias { name, span, .. } => {
                    if !types.insert(name.clone()) {
                        return Err(self.error(
                            *span,
                            "RedeclaredType",
                            "This type name is already declared.",
                        ));
                    }
                    alias_names.insert(name.clone());
                    aliases.push(command);
                }
                Command::Function { name, .. } => {
                    if !matches!(visibility, ModuleVisibility::Private) {
                        exports.insert(name.clone());
                    }
                    functions.push(command);
                }
                Command::Statement(Stmt {
                    kind: StmtKind::Declare(_, variables),
                    ..
                }) => {
                    if matches!(visibility, ModuleVisibility::Public) {
                        exports.extend(variables.iter().map(|(name, _)| (*name).into()));
                    }
                    globals.push(command);
                }
                _ => unreachable!("The module grammar accepts declarations only."),
            }
        }
        let mut import_order = crate::scopes::ImportOrder::default();
        let mut initial_capacities = Vec::new();
        let scope = self.session.scopes.get(self.scope);
        for command in &extensions {
            let Command::Extend(name, _) = command else {
                unreachable!()
            };
            let native;
            let base = if let Some(base) = scope
                .environment
                .as_ref()
                .and_then(|env| env.extensions.get(name))
            {
                &self.session.scopes.get(*base).import_order
            } else if let Some(order) = native_extension_import_order(name) {
                native = order;
                &native
            } else {
                continue;
            };
            let capacity = base.copy_capacity();
            if capacity != 0 {
                initial_capacities.push(capacity);
            }
            import_order.put_all(base);
        }
        if has_syntax {
            import_order.insert("ParseTree".into());
        }
        for command in &imports {
            let Command::Import(name, _) = command else {
                unreachable!()
            };
            import_order.insert(name.clone());
        }
        let scope = self.session.scopes.get_mut(self.scope);
        scope.import_capacity_known = initial_capacities
            .into_iter()
            .all(|capacity| import_order.stable_capacity(capacity));
        scope.import_order = import_order;
        for command in extensions {
            self.command(command)?;
        }
        for command in imports {
            self.command(command)?;
        }
        // Register all ADT names before fields and aliases can refer to them.
        let mut registered = BTreeSet::new();
        for command in &data {
            if let Command::Data {
                name,
                parameters,
                span,
                ..
            } = command
            {
                if !registered.insert(name.clone()) {
                    continue;
                }
                if self.session.aliases.contains_key(name.as_str()) {
                    return Err(self.error(
                        *span,
                        "RedeclaredType",
                        "This type name is already declared.",
                    ));
                }
                self.session
                    .datatypes
                    .entry(name.clone())
                    .or_insert_with(|| {
                        crate::fields::Datatype {
                            native_origin: None,
                            order: Vec::new(),
                            overloads: BTreeMap::new(),
                            common_keywords: Vec::new(),
                            reification_incomplete: false,
                            parameters: parameters.clone(),
                            constructors: BTreeMap::new(),
                        }
                        .into()
                    });
            }
        }
        self.initialize_aliases(aliases, false)?;
        for command in data.into_iter().chain(functions).chain(globals) {
            self.command(command)?;
        }
        self.check(Span { start: 0, end: 0 })?;
        Ok(exports)
    }

    fn initialize_aliases(
        &mut self,
        mut aliases: Vec<Command>,
        before_imports: bool,
    ) -> Result<(), ExecutionError> {
        // The reference permits aliases that refer to later type declarations.
        // Retry unresolved aliases. Reject a cycle or a missing type when no alias resolves.
        while !aliases.is_empty() {
            let before = aliases.len();
            let mut pending = Vec::new();
            let mut unresolved = None;
            for command in aliases {
                self.check(Span { start: 0, end: 0 })?;
                let Command::Alias {
                    parameters,
                    ty,
                    span,
                    ..
                } = &command
                else {
                    unreachable!()
                };
                // A parameter bound can refer to an alias declared later.
                let resolved = parameters
                    .iter()
                    .try_for_each(|parameter| self.resolve_type(parameter, *span).map(|_| ()))
                    .and_then(|_| self.resolve_type(ty, *span));
                match resolved {
                    Ok(_) => {
                        self.command(command)?;
                    }
                    Err(error) => {
                        unresolved = Some(error);
                        pending.push(command);
                    }
                }
            }
            if pending.len() == before {
                if before_imports {
                    return Ok(());
                }
                return Err(unresolved.unwrap());
            }
            aliases = pending;
        }
        Ok(())
    }
}

// These clauses cannot accept the same call, regardless of import order.
fn disjoint_clauses(left: &Function, right: &Function) -> bool {
    if [left, right]
        .iter()
        .any(|function| function.parameters.last().is_some_and(|p| p.varargs))
    {
        return false;
    }
    left.parameters.len() != right.parameters.len()
        || left
            .parameters
            .iter()
            .zip(&right.parameters)
            .zip(left.parameter_types.iter().zip(&right.parameter_types))
            .any(|((left, right), (a, b))| {
                matches!(left.pattern.kind, crate::command::PatternKind::Typed(..))
                    && matches!(right.pattern.kind, crate::command::PatternKind::Typed(..))
                    && !a.is_subtype_of(b)
                    && !b.is_subtype_of(a)
                    && !a.intersects(b)
            })
}

// The order of unconditional defaults with the same Boolean result has no effect.
fn boolean_default(function: &Function) -> Option<bool> {
    if function.result != Type::Bool
        || !function.guard.is_empty()
        || !function.keywords.is_empty()
        || function.memo.is_some()
        || function.parameters.iter().any(|p| {
            p.varargs
                || !matches!(
                    p.pattern.kind,
                    crate::command::PatternKind::Typed(..) | crate::command::PatternKind::Wildcard
                )
        })
    {
        return None;
    }
    match &function.body {
        FunctionBody::Expression(expression) => match expression.kind {
            ExprKind::Boolean(value) => Some(value),
            _ => None,
        },
        _ => None,
    }
}
