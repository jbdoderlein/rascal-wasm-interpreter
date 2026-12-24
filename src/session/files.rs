//! File operations shared by the Rascal IO and resource readers.
use super::memory_fs::{stored_scheme, MemoryFiles};
use super::compressed_stream;
use crate::{location::SourceLocationValue, ResourceError};

#[derive(Default)]
pub(super) struct Files {
    pub(super) memory: MemoryFiles,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) native_access: bool,
}

pub(super) struct FileInfo {
    pub is_file: bool,
    pub is_directory: bool,
    pub created: Option<i128>,
    pub modified: Option<i128>,
}

impl Files {
    pub fn supports(&self, location: &SourceLocationValue) -> bool {
        stored_scheme(location) || self.is_native(location)
    }

    pub fn supports_stream(&self, location: &SourceLocationValue) -> bool {
        self.supports(location) || compressed_stream::backing_location(location).is_some()
    }

    pub fn write(
        &mut self,
        location: &SourceLocationValue,
        bytes: Vec<u8>,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<(), ResourceError> {
        if let Some(backing) = compressed_stream::backing_location(location) {
            let compressed = compressed_stream::encode(location, &bytes, interrupt)?;
            return self.memory.store(&backing, Some(compressed));
        }
        self.store(location, Some(bytes))
    }

    pub fn is_native(&self, _location: &SourceLocationValue) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.native_access && matches!(_location.scheme(), "file" | "cwd") {
            return true;
        }
        false
    }

    pub fn read(
        &self,
        location: &SourceLocationValue,
        _interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        if let Some(backing) = compressed_stream::backing_location(location) {
            return compressed_stream::decode(location, &self.memory.read(&backing)?, _interrupt);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            return native::read(location, _interrupt);
        }
        self.memory.read(location)
    }

    pub fn store(
        &mut self,
        location: &SourceLocationValue,
        bytes: Option<Vec<u8>>,
    ) -> Result<(), ResourceError> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            return native::store(location, bytes);
        }
        self.memory.store(location, bytes)
    }

    pub fn metadata(&mut self, location: &SourceLocationValue) -> Result<FileInfo, ResourceError> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            return native::metadata(location);
        }
        let entry = self.memory.get(location)?;
        Ok(FileInfo {
            is_file: entry.bytes.is_some(),
            is_directory: entry.bytes.is_none(),
            created: Some(entry.created),
            modified: Some(entry.modified),
        })
    }

    pub fn children(
        &mut self,
        location: &SourceLocationValue,
    ) -> Result<Vec<String>, ResourceError> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            return native::children(location);
        }
        self.memory.children(location)
    }

    pub fn set_modified(
        &mut self,
        location: &SourceLocationValue,
        stamp: i128,
    ) -> Result<(), ResourceError> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            return native::set_modified(location, stamp);
        }
        self.memory.set_modified(location, stamp)
    }

    pub fn touch(&mut self, location: &SourceLocationValue) -> Result<(), ResourceError> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.is_native(location) {
            let stamp = crate::benchmark::Benchmark::RealTime
                .execute()
                .map_err(|(_, message)| ResourceError::Io(message))?;
            return native::set_modified(location, stamp);
        }
        self.memory.touch(location)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn remove_native(
        &self,
        location: &SourceLocationValue,
        recursive: bool,
    ) -> Result<(), ResourceError> {
        native::remove(location, recursive)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use crate::MAX_RESOURCE_BYTES;
    use std::{
        fs::{self, File, FileTimes},
        io::{self, Read},
        path::{Path, PathBuf},
        time::{Duration, SystemTime},
    };

    fn path(location: &SourceLocationValue) -> Result<PathBuf, ResourceError> {
        let (authority, text) = location.authority_and_path();
        if !authority.is_empty() || location.uri().contains(['?', '#']) {
            return Err(ResourceError::Unsupported(
                "A native file or cwd URI must have no authority, query, or fragment.".into(),
            ));
        }
        if location.scheme() == "cwd" {
            // CWDURIResolver resolves the path relative to the process working directory.
            let root = std::env::current_dir().map_err(failure)?;
            return Ok(root.join(text.trim_start_matches('/')));
        }
        #[cfg(windows)]
        let text = text
            .strip_prefix('/')
            .filter(|p| p.as_bytes().get(1) == Some(&b':'))
            .unwrap_or(text);
        let path = PathBuf::from(text);
        if !path.is_absolute() {
            return Err(ResourceError::Unsupported(
                "A native file URI must contain an absolute path.".into(),
            ));
        }
        Ok(path)
    }

    fn failure(error: io::Error) -> ResourceError {
        match error.kind() {
            io::ErrorKind::NotFound => ResourceError::NotFound,
            _ => ResourceError::Io(error.to_string()),
        }
    }

    fn millis(timestamp: SystemTime) -> i128 {
        match timestamp.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(duration) => duration.as_millis() as i128,
            Err(error) => -(error.duration().as_millis() as i128),
        }
    }

    pub fn read(
        location: &SourceLocationValue,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        let path = path(location)?;
        let metadata = fs::metadata(&path).map_err(failure)?;
        if !metadata.is_file() {
            return Err(ResourceError::Io("The path is not a regular file.".into()));
        }
        let limit = || ResourceError::Limit("The resource byte limit was reached.".into());
        if metadata.len() > MAX_RESOURCE_BYTES as u64 {
            return Err(limit());
        }
        let mut file = File::open(path).map_err(failure)?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        let mut chunk = [0; 8192];
        loop {
            if interrupt() {
                return Err(ResourceError::Interrupted);
            }
            let size = match file.read(&mut chunk) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => result.map_err(failure)?,
            };
            if size == 0 {
                return Ok(bytes);
            }
            if bytes.len() + size > MAX_RESOURCE_BYTES {
                return Err(limit());
            }
            bytes.extend_from_slice(&chunk[..size]);
        }
    }

    pub fn store(
        location: &SourceLocationValue,
        bytes: Option<Vec<u8>>,
    ) -> Result<(), ResourceError> {
        let path = path(location)?;
        if let Some(bytes) = bytes {
            require_regular_file_or_missing(&path)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(failure)?;
            }
            fs::write(path, bytes).map_err(failure)
        } else {
            fs::create_dir_all(path).map_err(failure)
        }
    }

    fn require_regular_file_or_missing(path: &Path) -> Result<(), ResourceError> {
        match fs::metadata(path) {
            Ok(metadata) if metadata.is_file() => Ok(()),
            Ok(_) => Err(ResourceError::Io("The path is not a regular file.".into())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failure(error)),
        }
    }

    pub fn metadata(location: &SourceLocationValue) -> Result<FileInfo, ResourceError> {
        let metadata = fs::metadata(path(location)?).map_err(failure)?;
        Ok(FileInfo {
            is_file: metadata.is_file(),
            is_directory: metadata.is_dir(),
            created: metadata.created().ok().map(millis),
            modified: metadata.modified().ok().map(millis),
        })
    }

    pub fn children(location: &SourceLocationValue) -> Result<Vec<String>, ResourceError> {
        let mut names = fs::read_dir(path(location)?)
            .map_err(failure)?
            .map(|entry| {
                entry
                    .map_err(failure)?
                    .file_name()
                    .into_string()
                    .map_err(|_| ResourceError::Io("A filename is not valid Unicode.".into()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        names.sort_unstable();
        Ok(names)
    }

    pub fn remove(location: &SourceLocationValue, recursive: bool) -> Result<(), ResourceError> {
        let path = path(location)?;
        let result = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() && recursive => fs::remove_dir_all(&path),
            Ok(metadata) if metadata.is_dir() => fs::remove_dir(&path),
            Ok(metadata) => unlink(&path, metadata),
            Err(error) => Err(error),
        };
        match result {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other.map_err(failure),
        }
    }

    fn unlink(path: &Path, _metadata: fs::Metadata) -> io::Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::FileTypeExt;
            if _metadata.file_type().is_symlink_dir() {
                return fs::remove_dir(path);
            }
        }
        fs::remove_file(path)
    }

    pub fn set_modified(location: &SourceLocationValue, stamp: i128) -> Result<(), ResourceError> {
        let magnitude = u64::try_from(stamp.unsigned_abs())
            .ok()
            .map(Duration::from_millis)
            .and_then(|duration| {
                if stamp < 0 {
                    SystemTime::UNIX_EPOCH.checked_sub(duration)
                } else {
                    SystemTime::UNIX_EPOCH.checked_add(duration)
                }
            })
            .ok_or_else(|| {
                ResourceError::Io("The modification timestamp is out of range.".into())
            })?;
        let path = path(location)?;
        let metadata = fs::metadata(&path).map_err(failure)?;
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(ResourceError::Io(
                "The path is not a regular file or directory.".into(),
            ));
        }
        open_for_timestamps(&path)
            .and_then(|file| file.set_times(FileTimes::new().set_modified(magnitude)))
            .map_err(failure)
    }

    #[cfg(not(windows))]
    fn open_for_timestamps(path: &Path) -> io::Result<File> {
        File::open(path)
    }

    #[cfg(windows)]
    fn open_for_timestamps(path: &Path) -> io::Result<File> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }
}
