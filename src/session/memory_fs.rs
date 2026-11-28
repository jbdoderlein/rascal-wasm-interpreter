use crate::{benchmark::Benchmark, location::SourceLocationValue, ResourceError};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct MemoryFiles {
    authorities: BTreeMap<String, BTreeMap<String, Entry>>,
    last_stamp: i128,
}

pub(super) struct Entry {
    pub modified: i128,
    pub bytes: Option<Vec<u8>>,
}

impl MemoryFiles {
    pub fn get(&mut self, location: &SourceLocationValue) -> Result<&Entry, ResourceError> {
        let (authority, path) = location.authority_and_path();
        self.ensure_root(authority)?;
        lookup(&self.authorities[authority], &normalize(path))
    }

    pub fn read(&self, location: &SourceLocationValue) -> Result<Vec<u8>, ResourceError> {
        let (authority, path) = location.authority_and_path();
        let path = normalize(path);
        if path.is_empty() {
            return Err(is_directory());
        }
        let entries = self
            .authorities
            .get(authority)
            .ok_or(ResourceError::NotFound)?;
        lookup(entries, &path)?
            .bytes
            .clone()
            .ok_or_else(is_directory)
    }

    pub fn store(
        &mut self,
        location: &SourceLocationValue,
        bytes: Option<Vec<u8>>,
    ) -> Result<(), ResourceError> {
        let (authority, path) = location.authority_and_path();
        self.ensure_root(authority)?;
        let path = normalize(path);
        let entries = self.authorities.get_mut(authority).unwrap();
        let existing = entries.get(&path);
        if let Some(entry) = existing {
            match (entry.bytes.is_some(), bytes.is_some()) {
                (false, false) => return Ok(()),
                (false, true) => return Err(is_directory()),
                (true, false) => return Err(not_directory()),
                (true, true) => (),
            }
        }
        let new_file = bytes.is_some() && existing.is_none();
        let parents = parents(&path);
        if parents.clone().any(|parent| {
            entries
                .get(parent)
                .is_some_and(|entry| entry.bytes.is_some())
        }) {
            return Err(not_directory());
        }
        let stamp = next_stamp(&mut self.last_stamp)?;
        for parent in parents {
            entries.entry(parent.into()).or_insert(Entry {
                modified: stamp,
                bytes: None,
            });
        }
        if new_file {
            let (parent, _) = path.rsplit_once('/').unwrap_or(("", &path));
            entries.get_mut(parent).unwrap().modified = stamp;
        }
        entries.insert(
            path,
            Entry {
                modified: stamp,
                bytes,
            },
        );
        Ok(())
    }

    fn ensure_root(&mut self, authority: &str) -> Result<(), ResourceError> {
        if !self.authorities.contains_key(authority) {
            let stamp = next_stamp(&mut self.last_stamp)?;
            self.authorities.insert(
                authority.into(),
                BTreeMap::from([(
                    String::new(),
                    Entry {
                        modified: stamp,
                        bytes: None,
                    },
                )]),
            );
        }
        Ok(())
    }
}

fn lookup<'a>(
    entries: &'a BTreeMap<String, Entry>,
    path: &str,
) -> Result<&'a Entry, ResourceError> {
    if let Some(entry) = entries.get(path) {
        return Ok(entry);
    }
    for parent in parents(path) {
        match entries.get(parent) {
            Some(entry) if entry.bytes.is_some() => return Err(not_directory()),
            Some(_) => (),
            None => break,
        }
    }
    Err(ResourceError::NotFound)
}

fn parents(path: &str) -> impl Iterator<Item = &str> + Clone {
    path.match_indices('/').map(|(index, _)| &path[..index])
}

fn normalize(path: &str) -> String {
    path.split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn next_stamp(last: &mut i128) -> Result<i128, ResourceError> {
    let now = Benchmark::RealTime
        .execute()
        .map_err(|(_, message)| ResourceError::Io(message))?;
    *last = now.max(last.saturating_add(1));
    Ok(*last)
}

fn is_directory() -> ResourceError {
    ResourceError::Io("The memory path is a directory.".into())
}

fn not_directory() -> ResourceError {
    ResourceError::Io("A parent of the memory path is a file.".into())
}
