//! A small map from identifiers. The address of a name decides its position, so a
//! search compares no text. An iteration follows the order of the text.
use crate::name::Ident;

#[derive(Clone, Debug)]
pub(crate) struct NameMap<V>(Vec<(Ident, V)>);

/// For few names, a linear search is faster than a binary search.
const SCANNED: usize = 8;

impl<V> NameMap<V> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    #[inline]
    fn find(&self, name: Ident) -> Result<usize, usize> {
        let address = name.address();
        if self.0.len() <= SCANNED {
            for (index, (other, _)) in self.0.iter().enumerate() {
                if other.address() >= address {
                    return if other.address() == address {
                        Ok(index)
                    } else {
                        Err(index)
                    };
                }
            }
            return Err(self.0.len());
        }
        self.0
            .binary_search_by_key(&address, |(other, _)| other.address())
    }
    #[inline]
    pub fn get(&self, name: Ident) -> Option<&V> {
        self.find(name).ok().map(|index| &self.0[index].1)
    }
    pub fn get_mut(&mut self, name: Ident) -> Option<&mut V> {
        self.find(name).ok().map(|index| &mut self.0[index].1)
    }
    pub fn contains_key(&self, name: Ident) -> bool {
        self.find(name).is_ok()
    }
    pub fn reserve(&mut self, names: usize) {
        self.0.reserve_exact(names);
    }
    pub fn insert(&mut self, name: Ident, value: V) {
        match self.find(name) {
            Ok(index) => self.0[index].1 = value,
            Err(index) => {
                if self.0.len() == self.0.capacity() && self.0.len() < SCANNED {
                    // Most scopes have one or two names.
                    self.0.reserve_exact(self.0.len().max(1));
                }
                self.0.insert(index, (name, value));
            }
        }
    }
    #[cfg(test)]
    pub fn remove(&mut self, name: Ident) {
        if let Ok(index) = self.find(name) {
            self.0.remove(index);
        }
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.0.iter().map(|(_, value)| value)
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Ident, &mut V)> {
        self.0.iter_mut().map(|(name, value)| (&*name, value))
    }
    pub fn iter(&self) -> std::vec::IntoIter<(Ident, &V)> {
        let mut items: Vec<_> = self.0.iter().map(|(name, value)| (*name, value)).collect();
        items.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        items.into_iter()
    }
    pub fn extend(&mut self, items: impl IntoIterator<Item = (Ident, V)>) {
        for (name, value) in items {
            self.insert(name, value);
        }
    }
}
impl<V> Default for NameMap<V> {
    fn default() -> Self {
        Self::new()
    }
}
impl<V> std::ops::Index<Ident> for NameMap<V> {
    type Output = V;
    fn index(&self, name: Ident) -> &V {
        self.get(name).expect("The name is bound.")
    }
}
impl<V> std::ops::Index<&str> for NameMap<V> {
    type Output = V;
    fn index(&self, name: &str) -> &V {
        &self[Ident::from(name)]
    }
}
impl<'a, V> IntoIterator for &'a NameMap<V> {
    type Item = (Ident, &'a V);
    type IntoIter = std::vec::IntoIter<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<V> IntoIterator for NameMap<V> {
    type Item = (Ident, V);
    type IntoIter = std::vec::IntoIter<Self::Item>;
    fn into_iter(mut self) -> Self::IntoIter {
        self.0.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        self.0.into_iter()
    }
}
impl<V> FromIterator<(Ident, V)> for NameMap<V> {
    fn from_iter<I: IntoIterator<Item = (Ident, V)>>(items: I) -> Self {
        let mut map = Self::new();
        map.extend(items);
        map
    }
}
