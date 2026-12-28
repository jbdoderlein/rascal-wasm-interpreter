/// A small map sorted by name.
#[derive(Clone, Debug)]
pub struct VecMap<V>(Vec<(String, V)>);
impl<V> VecMap<V> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &String> + ExactSizeIterator {
        self.0.iter().map(|(n, _)| n)
    }
    pub fn values_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut V> {
        self.0.iter_mut().map(|(_, v)| v)
    }
    pub fn into_keys(self) -> impl DoubleEndedIterator<Item = String> {
        self.0.into_iter().map(|(n, _)| n)
    }
    pub fn into_values(self) -> impl DoubleEndedIterator<Item = V> {
        self.0.into_iter().map(|(_, v)| v)
    }
    fn find<Q: AsRef<str> + ?Sized>(&self, name: &Q) -> Result<usize, usize> {
        self.0
            .binary_search_by(|(n, _)| n.as_str().cmp(name.as_ref()))
    }
    pub fn get<Q: AsRef<str> + ?Sized>(&self, name: &Q) -> Option<&V> {
        self.find(name).ok().map(|i| &self.0[i].1)
    }
    pub fn get_mut<Q: AsRef<str> + ?Sized>(&mut self, name: &Q) -> Option<&mut V> {
        self.find(name).ok().map(|i| &mut self.0[i].1)
    }
    pub fn contains_key<Q: AsRef<str> + ?Sized>(&self, name: &Q) -> bool {
        self.find(name).is_ok()
    }
    pub fn insert(&mut self, name: String, value: V) -> Option<V> {
        match self.find(&name) {
            Ok(i) => Some(std::mem::replace(&mut self.0[i].1, value)),
            Err(i) => {
                if self.0.len() == self.0.capacity() {
                    self.0.reserve_exact(self.0.len().max(1));
                }
                self.0.insert(i, (name, value));
                None
            }
        }
    }
    pub fn remove<Q: AsRef<str> + ?Sized>(&mut self, name: &Q) -> Option<V> {
        self.find(name).ok().map(|i| self.0.remove(i).1)
    }
    /// Change each value and keep the names.
    pub fn map<W>(self, mut change: impl FnMut(V) -> W) -> VecMap<W> {
        let items = self.0.into_iter();
        VecMap(items.map(|(n, v)| (n, change(v))).collect())
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = (&String, &mut V)> {
        self.0.iter_mut().map(|(n, b)| (&*n, b))
    }
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> {
        self.0.iter().map(|(_, b)| b)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&String, &V)> {
        self.0.iter().map(|(n, b)| (n, b))
    }
    pub fn extend<I: IntoIterator<Item = (String, V)>>(&mut self, items: I) {
        for (n, b) in items {
            self.insert(n, b);
        }
    }
}
impl<V, Q: AsRef<str> + ?Sized> std::ops::Index<&Q> for VecMap<V> {
    type Output = V;
    fn index(&self, name: &Q) -> &V {
        self.get(name).expect("The name is bound.")
    }
}
impl<'a, V> IntoIterator for &'a VecMap<V> {
    type Item = (&'a String, &'a V);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (String, V)>,
        fn(&'a (String, V)) -> (&'a String, &'a V),
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().map(|(n, b)| (n, b))
    }
}
impl<V> IntoIterator for VecMap<V> {
    type Item = (String, V);
    type IntoIter = std::vec::IntoIter<(String, V)>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<V> FromIterator<(String, V)> for VecMap<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(items: I) -> Self {
        let mut all = Self::new();
        all.extend(items);
        all
    }
}

impl<V> Default for VecMap<V> {
    fn default() -> Self {
        Self::new()
    }
}
impl<V: PartialEq> PartialEq for VecMap<V> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<V, const N: usize> From<[(String, V); N]> for VecMap<V> {
    fn from(items: [(String, V); N]) -> Self {
        items.into_iter().collect()
    }
}

impl<V> From<std::collections::BTreeMap<String, V>> for VecMap<V> {
    fn from(map: std::collections::BTreeMap<String, V>) -> Self {
        Self(map.into_iter().collect())
    }
}
