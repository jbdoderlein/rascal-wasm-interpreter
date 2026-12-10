//! Session-local files for the `memory` and `tmp` schemes (D31, D52).
//! Reference: MemoryResolver and FileSystemTree in the pinned interpreter.
use crate::{benchmark::Benchmark, location::SourceLocationValue, ResourceError};
use std::collections::BTreeMap;

/// The schemes stored here. Each scheme and authority has its own root.
pub(super) fn stored_scheme(location: &SourceLocationValue) -> bool {
    matches!(location.scheme(), "memory" | "tmp")
}

#[derive(Default)]
pub(super) struct MemoryFiles {
    roots: BTreeMap<(String, String), BTreeMap<String, Entry>>,
    last_stamp: i128,
}

pub(super) struct Entry {
    pub created: i128,
    pub modified: i128,
    pub bytes: Option<Vec<u8>>,
}

fn key(location: &SourceLocationValue) -> ((String, String), String) {
    let (authority, path) = location.authority_and_path();
    (
        (location.scheme().to_string(), authority.to_string()),
        normalize(path),
    )
}

impl MemoryFiles {
    pub fn get(&mut self, location: &SourceLocationValue) -> Result<&Entry, ResourceError> {
        let (root, path) = key(location);
        self.ensure_root(&root)?;
        lookup(&self.roots[&root], &path)
    }

    pub fn read(&self, location: &SourceLocationValue) -> Result<Vec<u8>, ResourceError> {
        let (root, path) = key(location);
        let directory = || {
            // MemoryResolver: NoSuchFileException(path, null, "not a file, but a directory").
            let (_, raw) = location.authority_and_path();
            ResourceError::Io(format!("No such file: {raw}: not a file, but a directory"))
        };
        if path.is_empty() {
            return Err(directory());
        }
        let entries = self.roots.get(&root).ok_or(ResourceError::NotFound)?;
        lookup(entries, &path)?.bytes.clone().ok_or_else(directory)
    }

    /// Write a file (`Some`) or make a directory (`None`). Missing parents become
    /// directories. A rewritten file keeps its creation time.
    pub fn store(
        &mut self,
        location: &SourceLocationValue,
        bytes: Option<Vec<u8>>,
    ) -> Result<(), ResourceError> {
        let (root, path) = key(location);
        self.ensure_root(&root)?;
        let stamp = next_stamp(location.scheme(), &mut self.last_stamp)?;
        let entries = self.roots.get_mut(&root).unwrap();
        let existing = entries.get(&path);
        if let Some(entry) = existing {
            match (entry.bytes.is_some(), bytes.is_some()) {
                (false, false) => return Ok(()),
                (false, true) => return Err(is_directory()),
                (true, false) => return Err(not_directory()),
                (true, true) => (),
            }
        }
        let created = existing.map_or(stamp, |entry| entry.created);
        let new_file = bytes.is_some() && existing.is_none();
        let parents = parents(&path);
        if parents.clone().any(|parent| {
            entries
                .get(parent)
                .is_some_and(|entry| entry.bytes.is_some())
        }) {
            return Err(not_directory());
        }
        for parent in parents {
            entries.entry(parent.into()).or_insert(Entry {
                created: stamp,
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
                created,
                modified: stamp,
                bytes,
            },
        );
        Ok(())
    }

    /// The names of the direct children of a directory, in name order.
    /// The JVM lists them in ConcurrentHashMap order.
    pub fn children(
        &mut self,
        location: &SourceLocationValue,
    ) -> Result<Vec<String>, ResourceError> {
        let (root, path) = key(location);
        self.ensure_root(&root)?;
        let entries = &self.roots[&root];
        if lookup(entries, &path)?.bytes.is_some() {
            return Err(ResourceError::NotFound);
        }
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{path}/")
        };
        Ok(entries
            .keys()
            .filter_map(|name| name.strip_prefix(&prefix))
            .filter(|rest| !rest.is_empty() && !rest.contains('/'))
            .map(str::to_string)
            .collect())
    }

    /// FileSystemTree.remove for one entry: a missing entry is not an error, and a
    /// directory must be empty. Removing the root keeps it.
    pub fn remove_entry(&mut self, location: &SourceLocationValue) -> Result<(), ResourceError> {
        let (root, path) = key(location);
        let stamp = next_stamp(location.scheme(), &mut self.last_stamp)?;
        let Some(entries) = self.roots.get_mut(&root) else {
            return Ok(());
        };
        if !path.is_empty() && entries.contains_key(&path) {
            let prefix = format!("{path}/");
            if entries.keys().any(|name| name.starts_with(&prefix)) {
                return Err(ResourceError::Io(format!(
                    "directory is not empty {}",
                    location.display()
                )));
            }
            entries.remove(&path);
            let (parent, _) = path.rsplit_once('/').unwrap_or(("", &path));
            if let Some(parent) = entries.get_mut(parent) {
                parent.modified = parent.modified.max(stamp);
            }
        }
        Ok(())
    }

    pub fn set_modified(
        &mut self,
        location: &SourceLocationValue,
        stamp: i128,
    ) -> Result<(), ResourceError> {
        let (root, path) = key(location);
        self.ensure_root(&root)?;
        let entries = self.roots.get_mut(&root).unwrap();
        lookup(entries, &path)?;
        entries.get_mut(&path).unwrap().modified = stamp;
        Ok(())
    }

    /// Set the modification time of an existing entry to now.
    pub fn touch(&mut self, location: &SourceLocationValue) -> Result<(), ResourceError> {
        let stamp = next_stamp(location.scheme(), &mut self.last_stamp)?;
        self.set_modified(location, stamp)
    }

    fn ensure_root(&mut self, root: &(String, String)) -> Result<(), ResourceError> {
        if !self.roots.contains_key(root) {
            let stamp = next_stamp(&root.0, &mut self.last_stamp)?;
            self.roots.insert(
                root.clone(),
                BTreeMap::from([(
                    String::new(),
                    Entry {
                        created: stamp,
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

fn next_stamp(scheme: &str, last: &mut i128) -> Result<i128, ResourceError> {
    let now = Benchmark::RealTime
        .execute()
        .map_err(|(_, message)| ResourceError::Io(message))?;
    if scheme == "tmp" {
        return Ok(now);
    }
    *last = now.max(last.saturating_add(1));
    Ok(*last)
}

fn is_directory() -> ResourceError {
    ResourceError::Io("The memory path is a directory.".into())
}

fn not_directory() -> ResourceError {
    ResourceError::Io("A parent of the memory path is a file.".into())
}
