//! Names of datatypes and constructors in values.
//!
//! A program declares a limited number of these names, and each data value has
//! two of them. A name lives until the process ends. A copy is free.
use crate::hash::FastSet;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct Name(&'static str);

impl Name {
    /// Text of the program itself needs no table entry.
    pub const fn fixed(text: &'static str) -> Self {
        Self(text)
    }
    pub const fn as_str(&self) -> &'static str {
        self.0
    }
}
impl From<&str> for Name {
    fn from(text: &str) -> Self {
        static NAMES: OnceLock<Mutex<FastSet<&'static str>>> = OnceLock::new();
        let mut names = NAMES
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(name) = names.get(text) {
            return Self(name);
        }
        let name: &'static str = Box::leak(text.into());
        names.insert(name);
        Self(name)
    }
}
impl From<&String> for Name {
    fn from(text: &String) -> Self {
        text.as_str().into()
    }
}
impl From<String> for Name {
    fn from(text: String) -> Self {
        text.as_str().into()
    }
}
impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0.into()
    }
}
impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}
impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0) || self.0 == other.0
    }
}
impl Eq for Name {}
impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}
impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}
impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        self.0 == other
    }
}
impl PartialEq<Name> for String {
    fn eq(&self, other: &Name) -> bool {
        self == other.0
    }
}
impl std::hash::Hash for Name {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}
impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        self.0
    }
}
impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, f)
    }
}
impl std::borrow::Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.0
    }
}
impl From<&Name> for Name {
    fn from(name: &Name) -> Self {
        *name
    }
}
impl<'de> serde::Deserialize<'de> for Name {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        std::borrow::Cow::<str>::deserialize(deserializer).map(|text| (&*text).into())
    }
}

/// The name of a variable, a function, or a label. Each identifier is in the table of
/// names, so equal identifiers have equal addresses.
#[derive(Clone, Copy, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct Ident(&'static str);

impl Ident {
    #[inline]
    pub fn address(self) -> usize {
        self.0.as_ptr() as usize
    }
    pub const fn as_str(&self) -> &'static str {
        self.0
    }
}
impl From<Name> for Ident {
    fn from(name: Name) -> Self {
        // A fixed name is not in the table.
        name.0.into()
    }
}
impl From<Ident> for Name {
    fn from(ident: Ident) -> Self {
        Self(ident.0)
    }
}
impl From<&str> for Ident {
    fn from(text: &str) -> Self {
        Self(Name::from(text).0)
    }
}
impl From<&String> for Ident {
    fn from(text: &String) -> Self {
        text.as_str().into()
    }
}
impl From<String> for Ident {
    fn from(text: String) -> Self {
        text.as_str().into()
    }
}
impl From<Ident> for String {
    fn from(ident: Ident) -> Self {
        ident.0.into()
    }
}
impl std::ops::Deref for Ident {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}
impl PartialEq for Ident {
    fn eq(&self, other: &Self) -> bool {
        self.address() == other.address()
    }
}
impl Eq for Ident {}
impl PartialEq<str> for Ident {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}
impl PartialEq<&str> for Ident {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}
impl PartialEq<String> for Ident {
    fn eq(&self, other: &String) -> bool {
        self.0 == other
    }
}
impl PartialEq<Ident> for String {
    fn eq(&self, other: &Ident) -> bool {
        self == other.0
    }
}
impl std::hash::Hash for Ident {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // Equal identifiers have equal addresses.
        state.write_usize(self.address());
    }
}
impl AsRef<str> for Ident {
    fn as_ref(&self) -> &str {
        self.0
    }
}
impl std::fmt::Display for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::fmt::Debug for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, f)
    }
}
impl<'de> serde::Deserialize<'de> for Ident {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        std::borrow::Cow::<str>::deserialize(deserializer).map(|text| (&*text).into())
    }
}
