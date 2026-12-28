//! Set elements and map entries in insertion order, with a hash index of the keys.
use crate::hash::FastHasher;
use crate::{command::Type, shared::Shared, value::Value};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    OnceLock,
};

/// An item that a set or a map finds by its key.
pub(crate) trait Keyed {
    fn key(&self) -> &Value;
    /// Find out if this item can be in a collection of the type.
    fn matches_in(&self, collection: &Type) -> bool;
    fn names(&self) -> Names;
    fn hash(&self) -> u64;
}
impl Keyed for Value {
    fn key(&self) -> &Value {
        self
    }
    fn matches_in(&self, collection: &Type) -> bool {
        match collection {
            Type::List(element) | Type::Set(element) => self.matches(element),
            _ => false,
        }
    }
    fn names(&self) -> Names {
        Names::of(self)
    }
    fn hash(&self) -> u64 {
        hash_of(self)
    }
}
impl Keyed for (Value, Value) {
    fn key(&self) -> &Value {
        &self.0
    }
    fn matches_in(&self, collection: &Type) -> bool {
        match collection {
            Type::Map(key, value) => self.0.matches(key) && self.1.matches(value),
            _ => false,
        }
    }
    fn names(&self) -> Names {
        Names::of(&self.0).union(Names::of(&self.1))
    }
    fn hash(&self) -> u64 {
        let mut state = FastHasher::default();
        state.write_u64(hash_of(&self.0));
        state.write_u64(hash_of(&self.1));
        state.finish()
    }
}

/// A set of constructor and node names. Different names can share a bit, so a
/// name that is not in the set is certain, and a name in the set is not.
#[derive(Clone, Copy, Default)]
pub(crate) struct Names(u64);
impl Names {
    pub const ALL: Self = Self(u64::MAX);
    pub fn add(&mut self, name: &str) {
        let mut state = FastHasher::default();
        name.hash(&mut state);
        self.0 |= 1 << (state.finish() % 63);
    }
    fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub fn intersect(self, other: Self) -> bool {
        other.0 == u64::MAX || self.0 & other.0 != 0
    }
    /// The names in the value and its children, as a visit finds them.
    pub fn of(value: &Value) -> Self {
        let (mut names, keywords) = match value {
            Value::List(items) | Value::Set(items) | Value::Tuple(items) => return items.names(),
            Value::Map(entries) => return entries.names(),
            // A pattern can match a tree by the label of its production.
            Value::Data { datatype, .. } if datatype == "Tree" => return Self::ALL,
            Value::Data {
                constructor,
                fields,
                keywords,
                ..
            } => {
                let mut names = fields.names();
                names.add(constructor);
                (names, keywords)
            }
            Value::Node {
                name,
                children,
                keywords,
            } => {
                let mut names = children.names();
                names.add(name);
                (names, keywords)
            }
            _ => return Self::default(),
        };
        for value in keywords.values() {
            names = names.union(Self::of(value));
        }
        names
    }
}
/// Facts about the items and all their children. A shared value computes them once.
#[derive(Debug, Default)]
struct Summary {
    /// The names after the first request. The high bit is set then.
    names: AtomicU64,
    /// The hash after the first request. Zero is an unknown hash. The low bit is
    /// set if the hash depends on the order of the items.
    hash: AtomicU64,
}
impl Clone for Summary {
    fn clone(&self) -> Self {
        Self {
            names: self.names.load(Relaxed).into(),
            hash: self.hash.load(Relaxed).into(),
        }
    }
}
const KNOWN: u64 = 1 << 63;

/// The keys of the index are hashes already.
#[derive(Clone, Default)]
struct Hashed(u64);
impl Hasher for Hashed {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("The index key is a u64.")
    }
    fn write_u64(&mut self, hash: u64) {
        self.0 = hash;
    }
}

/// The hash of each key. A larger collection also has a table: `heads` holds the
/// last position of each hash, and `previous` chains the earlier positions. A copy
/// of the index is then three block copies.
#[derive(Clone, Debug, Default)]
struct Index {
    hashes: Vec<u64>,
    heads: HashMap<u64, u32, BuildHasherDefault<Hashed>>,
    previous: Vec<u32>,
}
const END: u32 = u32::MAX;
impl Index {
    fn add(&mut self, key: &Value) {
        self.hashes.push(hash_of(key));
        if self.hashes.len() > SCANNED {
            for at in self.previous.len()..self.hashes.len() {
                let old = self.heads.insert(self.hashes[at], at as u32);
                self.previous.push(old.unwrap_or(END));
            }
        }
    }
    /// Find the first candidate with the hash that `accept` permits.
    fn find(
        &self,
        hash: u64,
        mut accept: impl FnMut(usize) -> Result<bool, &'static str>,
    ) -> Result<Option<usize>, &'static str> {
        if self.previous.is_empty() {
            for (at, known) in self.hashes.iter().enumerate() {
                if *known == hash && accept(at)? {
                    return Ok(Some(at));
                }
            }
            return Ok(None);
        }
        let mut at = self.heads.get(&hash).copied().unwrap_or(END);
        while at != END {
            if accept(at as usize)? {
                return Ok(Some(at as usize));
            }
            at = self.previous[at as usize];
        }
        Ok(None)
    }
}
/// Smaller collections compare the keys directly.
const INDEXED: usize = 8;
/// A search reads each hash of a collection up to this size.
const SCANNED: usize = 48;

#[derive(Clone, Debug)]
pub(crate) struct Indexed<T> {
    items: Vec<T>,
    facts: OnceLock<Box<Facts>>,
    summary: Summary,
}
/// Results that a change to the items can make invalid.
#[derive(Clone, Debug, Default)]
struct Facts {
    index: OnceLock<Index>,
    /// A type of the collection that all items match. A function call checks it.
    checked: OnceLock<Type>,
    /// The first projection of a relation, for example `overloads<2>`.
    projected: OnceLock<(Vec<usize>, Shared<Elements>)>,
}
/// Smaller collections check each item again.
const CHECKED: usize = 8;
pub(crate) type Entries = Indexed<(Value, Value)>;
pub(crate) type Elements = Indexed<Value>;

impl Elements {
    /// The known projection of these items.
    pub fn projected(&self, indices: &[usize]) -> Option<&Shared<Elements>> {
        let (known, result) = self.facts.get()?.projected.get()?;
        (known == indices).then_some(result)
    }
    pub fn keep_projected(&self, indices: &[usize], result: &Shared<Elements>) {
        if self.items.len() >= INDEXED {
            let facts = self.facts.get_or_init(Default::default);
            let _ = facts.projected.set((indices.to_vec(), result.clone()));
        }
    }
}
impl<T> Default for Indexed<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}
impl<T> From<Vec<T>> for Indexed<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            items,
            facts: OnceLock::new(),
            summary: Summary::default(),
        }
    }
}
impl<T: 'static> From<Vec<T>> for Shared<Indexed<T>> {
    fn from(items: Vec<T>) -> Self {
        Indexed::from(items).into()
    }
}
impl<T> FromIterator<T> for Indexed<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Vec::from_iter(items).into()
    }
}
impl<T> std::ops::Deref for Indexed<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.items
    }
}
impl<T> std::ops::DerefMut for Indexed<T> {
    // A direct change can move or change keys.
    fn deref_mut(&mut self) -> &mut Vec<T> {
        self.facts.take();
        self.summary = Summary::default();
        &mut self.items
    }
}
impl<'a, T> IntoIterator for &'a Indexed<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}
impl<T> IntoIterator for Indexed<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}
impl<T: Clone> Indexed<T> {
    /// Items with space for `extra` more. If no other value has the items, they do not move.
    pub fn with_room(shared: Shared<Self>, extra: usize) -> Self {
        match shared.try_own() {
            Ok(mut own) => {
                own.items.reserve(extra);
                own
            }
            Err(shared) => {
                let mut items = Vec::with_capacity(shared.items.len() + extra);
                items.extend_from_slice(&shared.items);
                Self {
                    items,
                    facts: shared.facts.clone(),
                    summary: shared.summary.clone(),
                }
            }
        }
    }
}
impl<T: Keyed> Indexed<T> {
    /// The order of a set or a map does not affect its equality.
    fn hash(&self, ordered: bool) -> u64 {
        let known = self.summary.hash.load(Relaxed);
        if known != 0 && known & 1 == ordered as u64 {
            return known;
        }
        let hash = if ordered {
            let mut state = FastHasher::default();
            self.items.iter().for_each(|x| state.write_u64(x.hash()));
            state.finish() | 1
        } else {
            let sum = self
                .items
                .iter()
                .fold(0_u64, |sum, x| sum.wrapping_add(x.hash()));
            // A zero sum is not an unknown hash.
            (sum << 1).max(2)
        };
        self.summary.hash.store(hash, Relaxed);
        hash
    }
    /// Find out if known hashes show that two collections are different.
    pub fn differs(&self, other: &Self) -> bool {
        let (a, b) = (
            self.summary.hash.load(Relaxed),
            other.summary.hash.load(Relaxed),
        );
        a != b && a != 0 && b != 0 && a & 1 == b & 1
    }
    fn names(&self) -> Names {
        let known = self.summary.names.load(Relaxed);
        if known & KNOWN != 0 {
            // `ALL` contains the high bit. Other sets do not use it.
            return Names(if known == u64::MAX {
                known
            } else {
                known & !KNOWN
            });
        }
        let names = self
            .items
            .iter()
            .fold(Names::default(), |names, item| names.union(item.names()));
        self.summary.names.store(names.0 | KNOWN, Relaxed);
        names
    }
    pub fn find(&self, key: &Value) -> Result<Option<usize>, &'static str> {
        if self.items.len() < INDEXED {
            for (i, item) in self.items.iter().enumerate() {
                if item.key().equal(key)? {
                    return Ok(Some(i));
                }
            }
            return Ok(None);
        }
        let index = self
            .facts
            .get_or_init(Default::default)
            .index
            .get_or_init(|| {
                let mut index = Index::default();
                index.hashes.reserve(self.items.len());
                self.items.iter().for_each(|item| index.add(item.key()));
                index
            });
        index.find(hash_of(key), |at| self.items[at].key().equal(key))
    }
    pub fn holds(&self, key: &Value) -> Result<bool, &'static str> {
        Ok(self.find(key)?.is_some())
    }
    /// Add an item to a list, or an item whose key the set or map does not hold.
    pub fn push_new(&mut self, item: T) {
        if let Some(facts) = self.facts.get_mut() {
            if let Some(index) = facts.index.get_mut() {
                index.add(item.key());
            }
            facts.projected.take();
            if facts.checked.get().is_some_and(|ty| !item.matches_in(ty)) {
                facts.checked.take();
            }
        }
        *self.summary.hash.get_mut() = 0;
        let names = self.summary.names.get_mut();
        if *names & KNOWN != 0 {
            *names |= item.names().0;
        }
        self.items.push(item);
    }
    fn forget(&mut self) {
        self.summary = Summary::default();
        if let Some(facts) = self.facts.get_mut() {
            facts.checked.take();
            facts.projected.take();
        }
    }
    /// Find out if each item can be in a collection of the type.
    pub fn matches(&self, collection: &Type) -> bool {
        if self.items.len() < CHECKED {
            return self.items.iter().all(|item| item.matches_in(collection));
        }
        if let Some(checked) = self.facts.get().and_then(|facts| facts.checked.get()) {
            if checked == collection {
                return true;
            }
        }
        let matches = self.items.iter().all(|item| item.matches_in(collection));
        if matches {
            // The first type stays. A value rarely has more than one.
            let facts = self.facts.get_or_init(Default::default);
            let _ = facts.checked.set(collection.clone());
        }
        matches
    }
    /// Replace an item with an item that has an equal key.
    pub fn replace(&mut self, at: usize, item: T) {
        self.forget();
        self.items[at] = item;
    }
}
impl Entries {
    /// The value of an entry. A change to it does not affect the index.
    pub fn value_mut(&mut self, at: usize) -> &mut Value {
        self.forget();
        &mut self.items[at].1
    }
}

/// Equal values have equal hashes. A part without a cheap hash adds only its
/// kind, and keyword fields add nothing. `Value::equal` compares the candidates.
pub(crate) fn hash_of(value: &Value) -> u64 {
    let mut state = FastHasher::default();
    std::mem::discriminant(value).hash(&mut state);
    match value {
        Value::Integer(n) => n.hash(&mut state),
        Value::Boolean(b) => b.hash(&mut state),
        Value::String(s) => s.hash(&mut state),
        Value::Location(l) => l.hash(&mut state),
        Value::List(xs) | Value::Tuple(xs) => state.write_u64(xs.hash(true)),
        Value::Set(xs) => state.write_u64(xs.hash(false)),
        Value::Map(xs) => state.write_u64(xs.hash(false)),
        Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } => {
            datatype.hash(&mut state);
            constructor.hash(&mut state);
            state.write_u64(fields.hash(true));
        }
        _ => {}
    }
    state.finish()
}
impl<'a, T> IntoIterator for &'a mut Indexed<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}
