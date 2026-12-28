//! Share immutable payloads. Clone a payload only when a writer changes it.

use crate::command::Type;
use std::{
    any::Any,
    ops::{Deref, DerefMut},
    sync::{Arc, OnceLock},
};

#[derive(Debug)]
pub(crate) struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    /// A writer moves the payload to a new address while this reference exists.
    pub(crate) fn downgrade(&self) -> std::sync::Weak<T> {
        Arc::downgrade(&self.0)
    }
    #[inline]
    pub(crate) fn is(&self, known: &std::sync::Weak<T>) -> bool {
        std::ptr::eq(Arc::as_ptr(&self.0), known.as_ptr())
    }
    pub(crate) fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}
/// Types without parts are the elements of most collections. Each of them has one payload.
fn common_type(ty: &Type) -> Option<&'static Shared<Type>> {
    use Type::*;
    static TYPES: [OnceLock<Shared<Type>>; 11] = [const { OnceLock::new() }; 11];
    let at = match ty {
        Int => 0,
        Rat => 1,
        Real => 2,
        DateTime => 3,
        Loc => 4,
        Num => 5,
        Bool => 6,
        Str => 7,
        Void => 8,
        Value => 9,
        Node => 10,
        _ => return None,
    };
    Some(TYPES[at].get_or_init(|| Shared(Arc::new(ty.clone()))))
}
impl<T: 'static> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        // The Rust compiler removes this test for other payloads.
        let ty = (&value as &dyn Any).downcast_ref();
        if let Some(common) = ty.and_then(common_type) {
            if let Some(common) = (common as &dyn Any).downcast_ref::<Self>() {
                return common.clone();
            }
        }
        Self(Arc::new(value))
    }
}
impl<T: Default + 'static> Default for Shared<T> {
    fn default() -> Self {
        T::default().into()
    }
}
impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}
impl<T: Clone> Shared<T> {
    /// The payload if no other reference exists.
    pub(crate) fn try_own(self) -> Result<T, Self> {
        Arc::try_unwrap(self.0).map_err(Self)
    }
    pub(crate) fn into_owned(self) -> T {
        Arc::unwrap_or_clone(self.0)
    }
}
impl<T: Clone + IntoIterator> IntoIterator for Shared<T> {
    type Item = T::Item;
    type IntoIter = T::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        self.into_owned().into_iter()
    }
}
impl<'a, T> IntoIterator for &'a Shared<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&**self).into_iter()
    }
}
impl<'a, T: Clone> IntoIterator for &'a mut Shared<T>
where
    &'a mut T: IntoIterator,
{
    type Item = <&'a mut T as IntoIterator>::Item;
    type IntoIter = <&'a mut T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&mut **self).into_iter()
    }
}
impl<A, T: FromIterator<A> + 'static> FromIterator<A> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = A>>(iter: I) -> Self {
        T::from_iter(iter).into()
    }
}
impl<T> AsRef<T> for Shared<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}
impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other) || self.0 == other.0
    }
}
impl<T: Eq> Eq for Shared<T> {}
impl<T: std::hash::Hash> std::hash::Hash for Shared<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}
impl<T: serde::Serialize> serde::Serialize for Shared<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        T::serialize(self, serializer)
    }
}
impl<'de, T: serde::Deserialize<'de> + 'static> serde::Deserialize<'de> for Shared<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Into::into)
    }
}
