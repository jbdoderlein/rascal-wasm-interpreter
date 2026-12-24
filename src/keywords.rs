//! The keyword fields of a value. Most values have none, and then this costs
//! one empty pointer.
use crate::{shared::Shared, value::Value, vecmap::VecMap};
use std::{
    collections::BTreeMap,
    ops::{Deref, DerefMut},
};

#[derive(Clone, Default)]
pub(crate) struct Keywords(Option<Shared<VecMap<Value>>>);

static NONE: VecMap<Value> = VecMap::new();

impl Keywords {
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => a.ptr_eq(b),
            (None, None) => true,
            _ => false,
        }
    }
}
impl Deref for Keywords {
    type Target = VecMap<Value>;
    fn deref(&self) -> &VecMap<Value> {
        self.0.as_deref().unwrap_or(&NONE)
    }
}
impl DerefMut for Keywords {
    fn deref_mut(&mut self) -> &mut VecMap<Value> {
        self.0.get_or_insert_with(|| VecMap::new().into())
    }
}
impl From<VecMap<Value>> for Keywords {
    fn from(map: VecMap<Value>) -> Self {
        Self((!map.is_empty()).then(|| map.into()))
    }
}
impl From<BTreeMap<String, Value>> for Keywords {
    fn from(map: BTreeMap<String, Value>) -> Self {
        VecMap::from(map).into()
    }
}
impl FromIterator<(String, Value)> for Keywords {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(items: I) -> Self {
        VecMap::from_iter(items).into()
    }
}
impl IntoIterator for Keywords {
    type Item = (String, Value);
    type IntoIter = <VecMap<Value> as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        self.0
            .map_or_else(VecMap::new, Shared::into_owned)
            .into_iter()
    }
}
impl<'a> IntoIterator for &'a Keywords {
    type Item = <&'a VecMap<Value> as IntoIterator>::Item;
    type IntoIter = <&'a VecMap<Value> as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&**self).into_iter()
    }
}
impl std::fmt::Debug for Keywords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}
