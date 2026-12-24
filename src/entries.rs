//! Set elements and map entries in insertion order, with a hash index of the keys.
use crate::hash::FastHasher;
use crate::{shared::Shared, value::Value};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::OnceLock;

/// An item that a set or a map finds by its key.
pub(crate) trait Keyed {
    fn key(&self) -> &Value;
}
impl Keyed for Value {
    fn key(&self) -> &Value {
        self
    }
}
impl Keyed for (Value, Value) {
    fn key(&self) -> &Value {
        &self.0
    }
}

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

/// `heads` holds the last position of each hash. `previous` chains the earlier
/// positions, so that a copy of the index is two block copies.
#[derive(Clone, Debug, Default)]
struct Index {
    heads: HashMap<u64, u32, BuildHasherDefault<Hashed>>,
    previous: Vec<u32>,
}
const END: u32 = u32::MAX;
impl Index {
    fn add(&mut self, key: &Value) {
        let at = self.previous.len() as u32;
        let old = self.heads.insert(hash_of(key), at);
        self.previous.push(old.unwrap_or(END));
    }
}
/// Smaller collections compare the keys directly.
const INDEXED: usize = 32;

#[derive(Clone, Debug)]
pub(crate) struct Indexed<T> {
    items: Vec<T>,
    index: OnceLock<Box<Index>>,
}
pub(crate) type Entries = Indexed<(Value, Value)>;
pub(crate) type Elements = Indexed<Value>;

impl<T> Default for Indexed<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}
impl<T> From<Vec<T>> for Indexed<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            items,
            index: OnceLock::new(),
        }
    }
}
impl<T> From<Vec<T>> for Shared<Indexed<T>> {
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
        self.index.take();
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
impl<T: Keyed> Indexed<T> {
    pub fn find(&self, key: &Value) -> Result<Option<usize>, &'static str> {
        if self.items.len() < INDEXED {
            for (i, item) in self.items.iter().enumerate() {
                if item.key().equal(key)? {
                    return Ok(Some(i));
                }
            }
            return Ok(None);
        }
        let index = self.index.get_or_init(|| {
            let mut index = Box::<Index>::default();
            index.heads.reserve(self.items.len());
            index.previous.reserve(self.items.len());
            self.items.iter().for_each(|item| index.add(item.key()));
            index
        });
        let mut at = index.heads.get(&hash_of(key)).copied().unwrap_or(END);
        while at != END {
            if self.items[at as usize].key().equal(key)? {
                return Ok(Some(at as usize));
            }
            at = index.previous[at as usize];
        }
        Ok(None)
    }
    pub fn holds(&self, key: &Value) -> Result<bool, &'static str> {
        Ok(self.find(key)?.is_some())
    }
    /// Add an item whose key the collection does not hold.
    pub fn push_new(&mut self, item: T) {
        if let Some(index) = self.index.get_mut() {
            index.add(item.key());
        }
        self.items.push(item);
    }
    /// Replace an item with an item that has an equal key.
    pub fn replace(&mut self, at: usize, item: T) {
        self.items[at] = item;
    }
}
impl Entries {
    /// The value of an entry. A change to it does not affect the index.
    pub fn value_mut(&mut self, at: usize) -> &mut Value {
        &mut self.items[at].1
    }
}

/// The part of a key that the hash reads. `Value::equal` compares the candidates.
const DEPTH: usize = 6;
const WIDTH: usize = 16;

/// Feed `state` so that equal values feed equal data. A part without a cheap
/// hash adds only its kind.
fn structural_hash(value: &Value, depth: usize, state: &mut FastHasher) {
    std::mem::discriminant(value).hash(state);
    let ordered = |xs: &[Value], state: &mut FastHasher| {
        xs.len().hash(state);
        if depth > 0 {
            for x in xs.iter().take(WIDTH) {
                structural_hash(x, depth - 1, state);
            }
        }
    };
    // The order of a set or a map does not affect equality.
    let unordered = |keys: &mut dyn ExactSizeIterator<Item = &Value>, state: &mut FastHasher| {
        keys.len().hash(state);
        if depth > 0 && keys.len() <= WIDTH {
            keys.fold(0u64, |sum, x| sum.wrapping_add(hash_to(x, depth - 1)))
                .hash(state);
        }
    };
    match value {
        Value::Integer(n) => n.hash(state),
        Value::Boolean(b) => b.hash(state),
        Value::String(s) => s.hash(state),
        Value::Location(l) => l.hash(state),
        Value::List(xs) | Value::Tuple(xs) => ordered(xs, state),
        Value::Set(xs) => unordered(&mut xs.iter(), state),
        Value::Map(xs) => unordered(&mut xs.iter().map(|(key, _)| key), state),
        Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } => {
            datatype.hash(state);
            constructor.hash(state);
            ordered(fields, state);
        }
        _ => {}
    }
}
fn hash_to(value: &Value, depth: usize) -> u64 {
    let mut state = FastHasher::default();
    structural_hash(value, depth, &mut state);
    state.finish()
}
pub(crate) fn hash_of(value: &Value) -> u64 {
    hash_to(value, DEPTH)
}
impl<'a, T> IntoIterator for &'a mut Indexed<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}
