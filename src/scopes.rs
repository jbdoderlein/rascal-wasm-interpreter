//! Own variable scopes and remove unreachable scopes between commands.

use crate::hash::FastMap;
use crate::image::{Reader, Stored, Writer};
use crate::name::Ident;
use crate::{session::Binding, value::Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(crate) type ScopeId = usize;

pub(crate) type Bindings = crate::name_map::NameMap<Binding>;

#[derive(Clone, Debug)]
pub(crate) struct ScopedKeyword {
    pub parameter: crate::command::KeywordParameter,
    pub source: std::sync::Arc<crate::Source>,
}
// ModuleEnvironment visits imports in OpenJDK 11 HashMap order.
#[derive(Clone, Debug, Default)]
pub(crate) struct ImportOrder {
    buckets: Vec<Vec<String>>,
    size: usize,
}

impl ImportOrder {
    fn bucket(name: &str, capacity: usize) -> usize {
        let hash = name.encode_utf16().fold(0u32, |hash, unit| {
            hash.wrapping_mul(31).wrapping_add(u32::from(unit))
        });
        ((hash ^ (hash >> 16)) as usize) & (capacity - 1)
    }

    fn resize(&mut self, capacity: usize) {
        let mut buckets = vec![vec![]; capacity];
        for name in self.buckets.drain(..).flatten() {
            let bucket = Self::bucket(&name, capacity);
            buckets[bucket].push(name);
        }
        self.buckets = buckets;
    }

    pub fn insert(&mut self, name: String) {
        if self.buckets.is_empty() {
            self.resize(16);
        }
        let capacity = self.buckets.len();
        let bucket = &mut self.buckets[Self::bucket(&name, capacity)];
        if bucket.contains(&name) {
            return;
        }
        bucket.push(name);
        if bucket.len() >= 9 && capacity < 64 {
            self.resize(capacity * 2);
        }
        self.size += 1;
        if self.size > self.buckets.len() * 3 / 4 {
            self.resize(self.buckets.len() * 2);
        }
    }

    pub fn put_all(&mut self, source: &Self) {
        if source.size == 0 {
            return;
        }
        if self.buckets.is_empty() {
            self.resize(source.copy_capacity());
        } else if source.size > self.buckets.len() * 3 / 4 {
            self.resize(self.buckets.len() * 2);
        }
        for name in source.buckets.iter().flatten() {
            self.insert(name.clone());
        }
    }

    pub fn copy_capacity(&self) -> usize {
        if self.size == 0 {
            return 0;
        }
        let target = (self.size as f32 / 0.75 + 1.0) as usize;
        target.next_power_of_two()
    }

    pub fn stable_capacity(&self, initial: usize) -> bool {
        let mut capacity = initial;
        loop {
            let too_many_entries = self.size > capacity * 3 / 4;
            let crowded = capacity < 64 && {
                let mut populations = vec![0u8; capacity];
                self.buckets.iter().flatten().any(|name| {
                    let bucket = Self::bucket(name, capacity);
                    populations[bucket] += 1;
                    populations[bucket] == 9
                })
            };
            if !too_many_entries && !crowded {
                return capacity == self.buckets.len();
            }
            capacity *= 2;
        }
    }

    pub fn buckets(&self) -> &[Vec<String>] {
        &self.buckets
    }
}

/// The parts of a scope that only modules and declarations of constructors use.
#[derive(Debug)]
pub(crate) struct ScopeExtras {
    pub shadowed_constructors: BTreeMap<Ident, Binding>,
    pub datatype_defaults: BTreeMap<String, Vec<ScopedKeyword>>,
    pub public_variables: BTreeSet<String>,
    pub environment: Option<crate::session::modules::ModuleEnvironment>,
    pub exports: Option<BTreeSet<String>>,
    pub module_name: Option<String>,
    pub bootstrap_parser: bool,
    pub imports: BTreeMap<String, ScopeId>,
    pub import_order: ImportOrder,
    pub import_capacity_known: bool,
}

impl Default for ScopeExtras {
    fn default() -> Self {
        Self {
            shadowed_constructors: BTreeMap::new(),
            datatype_defaults: BTreeMap::new(),
            public_variables: BTreeSet::new(),
            environment: None,
            exports: None,
            module_name: None,
            bootstrap_parser: false,
            imports: BTreeMap::new(),
            import_order: ImportOrder::default(),
            import_capacity_known: true,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Scope {
    pub parent: Option<ScopeId>,
    /// The first enclosing module scope or REPL scope. It can be this scope.
    pub root: Option<ScopeId>,
    pub bindings: Bindings,
    // A change of one of these fields allocates them.
    extras: Option<Box<ScopeExtras>>,
}
impl Scope {
    fn new(parent: Option<ScopeId>) -> Self {
        Self {
            parent,
            root: None,
            bindings: Bindings::new(),
            extras: None,
        }
    }
}
impl Scope {
    #[inline]
    pub fn has_imports(&self) -> bool {
        self.extras
            .as_ref()
            .is_some_and(|extras| !extras.imports.is_empty())
    }
}
impl std::ops::Deref for Scope {
    type Target = ScopeExtras;
    fn deref(&self) -> &ScopeExtras {
        thread_local!(static EMPTY: &'static ScopeExtras = Box::leak(Box::default()));
        match &self.extras {
            Some(extras) => extras,
            None => EMPTY.with(|empty| *empty),
        }
    }
}
impl std::ops::DerefMut for Scope {
    fn deref_mut(&mut self) -> &mut ScopeExtras {
        self.extras.get_or_insert_default()
    }
}
impl Scope {
    pub fn add_datatype_defaults(&mut self, datatype: String, defaults: Vec<ScopedKeyword>) {
        let fields = self.datatype_defaults.entry(datatype).or_default();
        for field in defaults {
            if let Some(old) = fields
                .iter_mut()
                .find(|old| old.parameter.name == field.parameter.name)
            {
                *old = field;
            } else {
                fields.push(field);
            }
        }
    }

    fn exports_constructor_over_variable(&self, name: Ident) -> bool {
        !self.public_variables.contains(name.as_str())
            && self.shadowed_constructors.contains_key(&name)
    }

    pub fn exported_binding(&self, name: Ident) -> Option<&Binding> {
        if !self
            .exports
            .as_ref()
            .is_some_and(|names| names.contains(name.as_str()))
        {
            return None;
        }
        if self.exports_constructor_over_variable(name) {
            self.shadowed_constructors.get(&name)
        } else {
            self.bindings.get(name)
        }
    }
}
crate::image::record!(ScopedKeyword { parameter, source });
crate::image::record!(ImportOrder { buckets, size });
crate::image::record!(ScopeExtras {
    shadowed_constructors,
    datatype_defaults,
    public_variables,
    environment,
    exports,
    module_name,
    bootstrap_parser,
    imports,
    import_order,
    import_capacity_known
});
/// The scopes of the modules that this module extends. The image contains them first.
fn bases(id: ScopeId, extras: &Option<Box<ScopeExtras>>) -> Vec<ScopeId> {
    let environment = extras.as_ref().and_then(|e| e.environment.as_ref());
    let bases = environment.into_iter().flat_map(|e| e.extensions.values());
    bases.copied().filter(|base| *base < id).collect()
}
/// The binding that a module gets from a base.
fn inherited(name: Ident, binding: &Binding, scope: ScopeId) -> Binding {
    let mut binding = binding.clone();
    crate::session::modules::inherit(name, &mut binding.value, scope);
    binding
}
impl Stored for Scopes {
    /// For each binding of a base, a flag tells if the module has the inherited binding.
    fn write(&self, w: &mut Writer) {
        w.number(self.slots.len());
        for (id, scope) in self.slots.iter().enumerate() {
            w.number(scope.is_some().into());
            let Some(scope) = scope else { continue };
            scope.parent.write(w);
            scope.root.write(w);
            scope.extras.write(w);
            let mut own = scope.bindings.clone();
            for base in bases(id, &scope.extras) {
                let names = self.get(base).bindings.iter().map(|(name, binding)| {
                    let same = own
                        .get(name)
                        .is_some_and(|own| crate::image::equal(own, &inherited(name, binding, id)));
                    if same {
                        own.remove(name);
                    }
                    same
                });
                names.collect::<Vec<_>>().write(w);
            }
            own.write(w);
        }
        self.free.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        let mut scopes = Self::new();
        scopes.slots.clear();
        for id in 0..r.number() {
            let scope = (r.number() == 1).then(|| {
                let (parent, root) = Stored::read(r);
                let extras = Stored::read(r);
                let mut bindings = Bindings::new();
                for base in bases(id, &extras) {
                    let same = Vec::<bool>::read(r);
                    bindings.reserve(same.len());
                    let names = scopes.get(base).bindings.iter().zip(same);
                    let names = names.filter(|(_, same)| *same);
                    bindings.extend(names.map(|((n, b), _)| (n, inherited(n, b, id))));
                }
                bindings.extend(Bindings::read(r));
                Box::new(Scope {
                    parent,
                    root,
                    bindings,
                    extras,
                })
            });
            scopes.slots.push(scope);
        }
        scopes.free = Stored::read(r);
        scopes
    }
}
/// The scope, the name, and the session imports that add native alternatives.
pub(crate) type LookupKey = (ScopeId, bool, bool);
/// The overloaded function of an import lookup, or none for another kind of name.
pub(crate) type Lookup = Option<crate::session::TypedValue>;

/// The imports of a scope that export one name.
#[derive(Debug)]
pub(crate) struct Exporters {
    pub scopes: Box<[ScopeId]>,
    /// The bindings do not collide, with and without the check of keyword defaults.
    pub compatible: [std::cell::Cell<bool>; 2],
}

#[derive(Debug)]
pub(crate) struct Scopes {
    pub(crate) memo: crate::session::memo::MemoStore,
    /// Imported function lookups from module scopes. A change to a module scope clears them.
    pub(crate) lookups: RefCell<FastMap<LookupKey, FastMap<Ident, Lookup>>>,
    pub(crate) resolved: RefCell<Resolutions>,
    /// The imports of a scope that export a name. A change to a module scope clears all entries.
    exporters: RefCell<FastMap<ScopeId, FastMap<Ident, Rc<Exporters>>>>,
    /// An empty slot costs one pointer.
    slots: Vec<Option<Box<Scope>>>,
    free: Vec<ScopeId>,
    /// Empty scopes for the next allocations. Most scopes live for one block.
    /// A slot takes the box, so a reused scope does not move.
    #[allow(clippy::vec_box)]
    spare: Vec<Box<Scope>>,
    /// Counts the values that keep a scope alive after its block ends.
    pub(crate) captures: std::cell::Cell<u64>,
    content_root: Option<ScopeId>,
    /// Counts the changes that can change the declarations of a module.
    declarations: u64,
    /// The number of scopes that starts the next search for unreachable ones after a request.
    next_collection: usize,
}
/// The address of the imports of the session. See `Shared::is`.
pub(crate) type Imports = std::sync::Weak<BTreeSet<String>>;
/// The results that compiled code reads from a module scope. They are valid for one
/// value of `Scopes::declarations`.
#[derive(Debug, Default)]
pub(crate) struct Resolutions {
    declarations: u64,
    /// The functions and constructors that a name gives in a scope. A library function also
    /// depends on the imports of the session.
    pub names: FastMap<(ScopeId, Ident), (Option<Imports>, crate::session::TypedValue)>,
    /// The assumptions of a compiled function, identified by its address.
    pub accepted: FastMap<(ScopeId, usize), bool>,
    /// The possible alternatives of a function, identified by the address of its
    /// alternatives and by the module of the call.
    pub dispatch: FastMap<(usize, Option<ScopeId>), crate::session::dispatch::Dispatch>,
    /// The constant keyword defaults of a constructor, identified by the module of the access
    /// and by the address of the constructor.
    pub defaults: FastMap<(ScopeId, usize), crate::session::declarations::ConstantDefaults>,
}
impl Resolutions {
    /// Remove the results of other declarations.
    pub fn current(&mut self, declarations: u64) -> &mut Self {
        if self.declarations != declarations {
            self.declarations = declarations;
            self.names.clear();
            self.accepted.clear();
            self.dispatch.clear();
            self.defaults.clear();
        }
        self
    }
}
/// Split a qualified name into its module and its member. Most names have no
/// colon, and the search for one character is much cheaper than for two.
#[inline]
pub(crate) fn split_qualified(name: &str) -> Option<(&str, &str)> {
    if name.as_bytes().contains(&b':') {
        split_at_colon(name)
    } else {
        None
    }
}
#[inline(never)]
fn split_at_colon(name: &str) -> Option<(&str, &str)> {
    let member = name.bytes().rposition(|byte| byte == b':')? + 1;
    match name[..member].strip_suffix("::") {
        Some(module) => Some((module, &name[member..])),
        None => name.rsplit_once("::"),
    }
}
/// The module, if the name has one, and the member.
pub(crate) fn qualification(name: &str) -> (Option<&str>, &str) {
    split_qualified(name).map_or((None, name), |(module, member)| (Some(module), member))
}

const SPARE_SCOPES: usize = 64;
/// The smallest number of new scopes before a request searches for unreachable ones.
const NEW_SCOPES: usize = 1024;
impl Scopes {
    pub fn new() -> Self {
        Self {
            memo: Default::default(),
            lookups: Default::default(),
            resolved: Default::default(),
            exporters: Default::default(),
            slots: vec![Some(Box::new(Scope {
                root: Some(0),
                ..Scope::new(None)
            }))],
            free: Vec::new(),
            spare: Vec::new(),
            captures: Default::default(),
            content_root: None,
            declarations: 0,
            next_collection: 0,
        }
    }
    pub fn get(&self, id: ScopeId) -> &Scope {
        self.slots[id].as_ref().expect("A retained scope is live.")
    }
    pub fn get_mut(&mut self, id: ScopeId) -> &mut Scope {
        let scope = self.slots[id].as_mut().expect("A retained scope is live.");
        if scope.root == Some(id) {
            self.declarations += 1;
        }
        if id != 0 && scope.root == Some(id) {
            if !self.lookups.get_mut().is_empty() {
                self.lookups.get_mut().clear();
            }
            if !self.exporters.get_mut().is_empty() {
                self.exporters.get_mut().clear();
            }
        } else if scope.has_imports() {
            self.exporters.get_mut().remove(&id);
        }
        scope
    }
    pub fn declarations(&self) -> u64 {
        self.declarations
    }
    pub fn allocate(&mut self, parent: ScopeId) -> ScopeId {
        self.allocate_with_parent(Some(parent))
    }
    pub fn allocate_detached(&mut self) -> ScopeId {
        self.allocate_with_parent(None)
    }
    fn allocate_with_parent(&mut self, parent: Option<ScopeId>) -> ScopeId {
        let root = parent.and_then(|parent| self.get(parent).root);
        let mut scope = match self.spare.pop() {
            Some(mut scope) => {
                scope.parent = parent;
                scope
            }
            None => Box::new(Scope::new(parent)),
        };
        scope.root = root;
        let scope = Some(scope);
        if let Some(id) = self.free.pop() {
            self.slots[id] = scope;
            id
        } else {
            self.slots.push(scope);
            self.slots.len() - 1
        }
    }
    pub fn capture(&self) {
        self.captures.set(self.captures.get() + 1);
    }
    /// Free a scope now if nothing captured a scope since `mark`.
    pub fn release(&mut self, id: ScopeId, mark: u64) {
        if self.captures.get() != mark {
            return;
        }
        if let Some(mut scope) = self.slots[id].take() {
            // The slot can hold a scope with other imports later.
            if scope.has_imports() {
                self.exporters.get_mut().remove(&id);
            }
            self.free.push(id);
            if self.spare.len() < SPARE_SCOPES {
                scope.bindings.clear();
                scope.extras = None;
                self.spare.push(scope);
            }
        }
    }
    /// The imports of this scope that export `name`, in the order of `Scope::imports`.
    pub fn exporters(&self, id: ScopeId, name: Ident) -> Rc<Exporters> {
        if let Some(found) = self
            .exporters
            .borrow()
            .get(&id)
            .and_then(|names| names.get(&name))
        {
            return found.clone();
        }
        let scopes = self
            .get(id)
            .imports
            .values()
            .copied()
            .filter(|imported| self.get(*imported).exported_binding(name).is_some())
            .collect();
        let found = Rc::new(Exporters {
            scopes,
            compatible: Default::default(),
        });
        self.exporters
            .borrow_mut()
            .entry(id)
            .or_default()
            .insert(name, found.clone());
        found
    }
    /// The module scope or REPL scope that encloses `id`. None: a scope before it has one
    /// of the names.
    pub fn root_without(&self, mut id: ScopeId, names: &[Ident]) -> Option<ScopeId> {
        loop {
            let scope = self.get(id);
            if scope.root == Some(id) {
                return Some(id);
            }
            if !scope.bindings.is_empty()
                && names.iter().any(|name| scope.bindings.contains_key(*name))
            {
                return None;
            }
            id = scope.parent?;
        }
    }
    pub fn find(&self, id: ScopeId, name: Ident) -> Option<ScopeId> {
        self.find_kind(id, name, false).map(|(scope, _)| scope)
    }
    // Stop before imports or the REPL's external parent can affect lookup.
    pub fn lexical_binding(&self, mut id: ScopeId, name: Ident) -> Option<&Binding> {
        loop {
            let scope = self.get(id);
            if let Some(binding) = scope.bindings.get(name) {
                return Some(binding);
            }
            if id == 0 || scope.has_imports() {
                return None;
            }
            id = scope.parent?;
        }
    }
    pub fn lookup(&self, id: ScopeId, name: Ident, variables_only: bool) -> Option<&Binding> {
        let (scope, external) = self.find_kind(id, name, variables_only)?;
        if external {
            self.get(scope).exported_binding(name)
        } else {
            self.get(scope).bindings.get(name)
        }
    }
    pub fn lookup_mut(&mut self, id: ScopeId, name: Ident) -> Option<&mut Binding> {
        let (scope, external) = self.find_kind(id, name, false)?;
        if external && self.get(scope).exports_constructor_over_variable(name) {
            return self.get_mut(scope).shadowed_constructors.get_mut(&name);
        }
        // The lookup caches depend on the names and the declared functions of a
        // scope. The value of a variable does not change them.
        if self.get(scope).bindings.get(name)?.callable_declaration {
            return self.get_mut(scope).bindings.get_mut(name);
        }
        let scope = self.slots[scope]
            .as_mut()
            .expect("A retained scope is live.");
        scope.bindings.get_mut(name)
    }
    fn find_kind(
        &self,
        mut id: ScopeId,
        name: Ident,
        variables_only: bool,
    ) -> Option<(ScopeId, bool)> {
        let visible = |binding: Option<&Binding>| {
            binding.is_some_and(|b| !variables_only || !b.callable_declaration)
        };
        let mut external = false;
        loop {
            let scope = self.get(id);
            if visible(if external {
                scope.exported_binding(name)
            } else {
                scope.bindings.get(name)
            }) {
                return Some((id, external));
            }
            if external
                && scope
                    .exports
                    .as_ref()
                    .is_some_and(|names| !names.contains(name.as_str()))
            {
                return None;
            }
            if scope.has_imports() {
                for imported in self.exporters(id, name).scopes.iter() {
                    if visible(self.get(*imported).exported_binding(name)) {
                        return Some((*imported, true));
                    }
                }
            }
            external = id == 0;
            id = scope.parent?;
        }
    }
    pub fn set_content_root(&mut self, scope: Option<ScopeId>) {
        self.content_root = scope;
    }
    /// Remove the unreachable scopes after a command. The command can change the imports and
    /// the types of the session, so the lookup caches start again.
    pub fn collect(&mut self) {
        self.forget_lookups();
        self.remove_unreachable();
    }
    fn forget_lookups(&mut self) {
        self.declarations += 1;
        *self.resolved.get_mut() = Resolutions::default();
        self.lookups.get_mut().clear();
        self.exporters.get_mut().clear();
    }
    /// Remove the unreachable scopes after a call that declares nothing. Do it only if the
    /// number of scopes became much larger, because the search reads all values.
    pub fn collect_after_request(&mut self) {
        if self.slots.len() - self.free.len() < self.next_collection {
            self.memo.expire();
        } else {
            self.remove_unreachable();
        }
    }
    fn remove_unreachable(&mut self) {
        self.memo.expire();
        let mut functions = BTreeSet::new();
        let mut compositions = BTreeSet::new();
        let mut marked = vec![false; self.slots.len()];
        let mut pending = vec![0];
        pending.extend(self.content_root);
        while let Some(id) = pending.pop() {
            if std::mem::replace(&mut marked[id], true) {
                continue;
            }
            let scope = self.get(id);
            if let Some(parent) = scope.parent {
                pending.push(parent);
            }
            pending.extend(scope.imports.values().copied());
            if let Some(environment) = &scope.environment {
                pending.extend(environment.extensions.values().copied());
            }
            let mut values: Vec<_> = scope
                .bindings
                .values()
                .chain(scope.shadowed_constructors.values())
                .map(|b| &b.value)
                .collect();
            while let Some(v) = values.pop() {
                match v {
                    Value::Function(fs) => {
                        for candidate in fs {
                            if !candidate.unresolved_import_order
                                && functions.insert(crate::session::memo::MemoStore::identity(
                                    &candidate.function,
                                ))
                            {
                                values.extend(self.memo.roots(&candidate.function));
                            }
                        }
                        pending.extend(fs.iter().map(|f| f.environment));
                        pending.extend(
                            fs.iter()
                                .flat_map(|f| f.accumulators.iter().map(|a| a.scope)),
                        );
                    }
                    Value::Constructor(c) => pending.push(c.environment),
                    Value::Composed(function) => {
                        if compositions.insert(std::sync::Arc::as_ptr(function)) {
                            values.push(&function.left.value);
                            values.push(&function.right.value);
                        }
                    }
                    Value::Parser(parser) => values.push(&parser.reified),
                    Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => values.extend(xs),
                    Value::Map(xs) => {
                        for (k, v) in xs {
                            values.push(k);
                            values.push(v);
                        }
                    }
                    Value::Node {
                        children, keywords, ..
                    } => {
                        values.extend(children);
                        values.extend(keywords.values());
                    }
                    Value::Data {
                        fields,
                        keywords,
                        declaration,
                        ..
                    } => {
                        values.extend(fields);
                        values.extend(keywords.values());
                        if let Some(c) = declaration {
                            pending.push(c.environment);
                        }
                    }
                    _ => {}
                }
            }
        }
        self.memo.retain(&functions);
        let mut known = false;
        for (id, slot) in self.slots.iter_mut().enumerate() {
            if !marked[id] {
                if let Some(scope) = slot.take() {
                    known |= scope.root == Some(id) || scope.has_imports();
                    self.free.push(id);
                }
            }
        }
        self.next_collection = 2 * (self.slots.len() - self.free.len()) + NEW_SCOPES;
        // The freed slot can hold a different module later.
        if known {
            self.forget_lookups();
        }
    }
    #[cfg(test)]
    fn live(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        command::{Expr, ExprKind, FunctionBody, Type},
        session::Function,
        Source, Span,
    };
    use std::sync::Arc;
    #[test]
    fn a_name_is_split_at_the_last_separator() {
        for name in [
            "", ":", "::", ":::", "::::", "a", "a:b", "a::", "::a", "a::b", "a::b::c", "a::b:c",
            "a:b::c", "é::ü",
        ] {
            assert_eq!(split_qualified(name), name.rsplit_once("::"), "{name}");
        }
    }
    #[test]
    fn content_root_keeps_its_callback_until_disposal() {
        let mut scopes = Scopes::new();
        let root = scopes.allocate_detached();
        let captured = scopes.allocate_detached();
        scopes
            .get_mut(root)
            .bindings
            .insert("callback".into(), binding(function(captured)));
        scopes.set_content_root(Some(root));
        scopes.collect();
        assert_eq!(scopes.live(), 3);
        scopes.set_content_root(None);
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }
    #[test]
    fn node_children_and_keywords_keep_closures_until_the_node_is_removed() {
        let mut scopes = Scopes::new();
        let child = scopes.allocate_detached();
        let keyword = scopes.allocate_detached();
        scopes.get_mut(0).bindings.insert(
            "node".into(),
            binding(Value::Node {
                name: "callbacks".into(),
                children: vec![function(child)].into(),
                keywords: BTreeMap::from([(
                    "callback".into(),
                    Value::List(vec![function(keyword)].into()),
                )])
                .into(),
            }),
        );
        scopes.collect();
        assert_eq!(scopes.live(), 3);
        assert_eq!(scopes.get(child).parent, None);
        assert_eq!(scopes.get(keyword).parent, None);
        scopes.get_mut(0).bindings.clear();
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }

    fn function(environment: usize) -> Value {
        Value::Function(
            vec![Arc::new(Function {
                environment,
                code: Arc::new(crate::session::FunctionCode {
                    memo: None,
                    syntax: "test-function".into(),
                    result: Type::Int,
                    parameters: vec![],
                    parameter_types: vec![],
                    keywords: vec![],
                    guard: vec![],
                    is_default: false,
                    name: None,
                    type_bindings: crate::VecMap::new(),
                    dynamic_type_bindings: crate::VecMap::new(),
                    body: FunctionBody::Expression(
                        Expr {
                            kind: ExprKind::Integer("1".into()),
                            span: Span { start: 0, end: 1 },
                        }
                        .into(),
                    ),
                    source: Arc::new(Source::new("test:///gc", "1")),
                    signature: "int ();".into(),
                    accumulators: vec![],
                    property: Default::default(),
                    compiled: None,
                    plain: false,
                }),
            })
            .into()]
            .into(),
        )
    }
    fn binding(value: Value) -> Binding {
        Binding {
            ty: Type::Value,
            value,
            inferred: false,
            callable_declaration: false,
        }
    }
    #[test]
    fn unreachable_recursive_scope_is_collected_and_slot_can_be_reused() {
        let mut scopes = Scopes::new();
        let id = scopes.allocate(0);
        scopes
            .get_mut(id)
            .bindings
            .insert("self".into(), binding(function(id)));
        scopes.collect();
        assert_eq!(scopes.live(), 1);
        assert_eq!(scopes.allocate(0), id);
    }
    #[test]
    fn nested_collection_closures_keep_scopes_until_removed() {
        let mut scopes = Scopes::new();
        let id = scopes.allocate(0);
        scopes.get_mut(0).bindings.insert(
            "keep".into(),
            binding(Value::Map(
                vec![(
                    Value::List(vec![function(id)].into()),
                    Value::Tuple(vec![function(id)].into()),
                )]
                .into(),
            )),
        );
        scopes.collect();
        assert_eq!(scopes.live(), 2);
        scopes.get_mut(0).bindings.clear();
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }
    #[test]
    fn captured_accumulator_cycles_are_traced_and_collected() {
        let mut scopes = Scopes::new();
        let target = scopes.allocate_detached();
        let Value::Function(functions) = function(0) else {
            unreachable!()
        };
        let mut closure = (*functions[0]).clone();
        Arc::make_mut(&mut closure.code).accumulators = vec![crate::session::AccumulationFrame {
            mark: 0,
            scope: target,
            label: Some("result".into()),
        }];
        let closure = Value::Function(vec![Arc::new(closure).into()].into());
        scopes.get_mut(target).bindings.insert(
            "$accumulator".into(),
            binding(Value::List(vec![closure.clone()].into())),
        );
        scopes
            .get_mut(0)
            .bindings
            .insert("saved".into(), binding(closure));
        scopes.collect();
        assert_eq!(scopes.live(), 2);
        scopes.get_mut(0).bindings.remove("saved".into());
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }
    fn constructor(environment: usize) -> Arc<crate::value::Constructor> {
        Arc::new(crate::value::Constructor {
            declaration_only: false,
            datatype: "Term".into(),
            name: "term".into(),
            type_parameters: vec![],
            fields: vec![],
            keywords: vec![],
            common_keywords: 0,
            environment,
            source: Arc::new(Source::new("test:///gc", "")),
        })
    }

    #[test]
    fn all_function_alternatives_retain_their_scopes() {
        let mut scopes = Scopes::new();
        let first = scopes.allocate_detached();
        let second = scopes.allocate_detached();
        let Value::Function(mut alternatives) = function(first) else {
            unreachable!()
        };
        let Value::Function(other) = function(second) else {
            unreachable!()
        };
        alternatives.extend(other);
        scopes
            .get_mut(0)
            .bindings
            .insert("f".into(), binding(Value::Function(alternatives)));
        scopes.collect();
        assert_eq!(scopes.live(), 3);
        scopes.get_mut(0).bindings.clear();
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }

    #[test]
    fn constructor_and_data_declarations_retain_default_scopes() {
        let mut scopes = Scopes::new();
        let callable = scopes.allocate_detached();
        let declared = scopes.allocate_detached();
        scopes.get_mut(0).bindings.insert(
            "ctor".into(),
            binding(Value::Constructor(constructor(callable))),
        );
        scopes.get_mut(0).bindings.insert(
            "data".into(),
            binding(Value::Data {
                datatype: "Term".into(),
                constructor: "term".into(),
                arguments: Default::default(),
                fields: vec![].into(),
                keywords: BTreeMap::new().into(),
                declaration: Some(constructor(declared)),
            }),
        );
        scopes.collect();
        assert_eq!(scopes.live(), 3);
        scopes.get_mut(0).bindings.remove("ctor".into());
        scopes.collect();
        assert_eq!(scopes.live(), 2);
        assert_eq!(scopes.get(declared).parent, None);
        scopes.get_mut(0).bindings.clear();
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }

    #[test]
    fn data_traces_positional_and_explicit_keyword_closures() {
        let mut scopes = Scopes::new();
        let positional = scopes.allocate_detached();
        let keyword = scopes.allocate_detached();
        scopes.get_mut(0).bindings.insert(
            "data".into(),
            binding(Value::Data {
                datatype: "Term".into(),
                constructor: "term".into(),
                arguments: Default::default(),
                fields: vec![function(positional)].into(),
                keywords: BTreeMap::from([(
                    "callback".into(),
                    Value::List(vec![function(keyword)].into()),
                )])
                .into(),
                declaration: None,
            }),
        );
        scopes.collect();
        assert_eq!(scopes.live(), 3);
        assert_eq!(scopes.get(keyword).parent, None);
        scopes.get_mut(0).bindings.clear();
        scopes.collect();
        assert_eq!(scopes.live(), 1);
    }
}
