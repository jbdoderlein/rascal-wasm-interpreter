//! Explicit synchronous file providers for configured project resources.
use crate::{location::SourceLocationValue, value::Value};

pub const MAX_RESOURCE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRequest {
    pub uri: String,
    pub project: String,
    pub path: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceError {
    NotFound,
    Io(String),
    Unsupported(String),
    Interrupted,
    Limit(String),
}

/// Read one complete resource. Check interruption during IO and enforce the byte limit.
pub trait ResourceReader {
    fn read(
        &self,
        request: &ResourceRequest,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError>;
}

// Java's UTF-8 reader replaces an encoded surrogate as one malformed sequence.
pub(crate) fn decode_utf8(
    mut bytes: &[u8],
    interrupt: &dyn Fn() -> bool,
) -> Result<String, ResourceError> {
    let mut text = String::with_capacity(bytes.len());
    loop {
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        match std::str::from_utf8(bytes) {
            Ok(rest) => {
                text.push_str(rest);
                return Ok(text);
            }
            Err(error) => {
                let valid = error.valid_up_to();
                text.push_str(std::str::from_utf8(&bytes[..valid]).unwrap());
                bytes = &bytes[valid..];
                let length = if bytes[0] == 0xed
                    && bytes.get(1).is_some_and(|b| (0xa0..=0xbf).contains(b))
                {
                    2 + usize::from(bytes.get(2).is_some_and(|b| (0x80..=0xbf).contains(b)))
                } else {
                    error.error_len().unwrap_or(bytes.len())
                };
                text.push('\u{fffd}');
                bytes = &bytes[length..];
            }
        }
    }
}

impl ResourceRequest {
    pub(crate) fn from_location(location: &SourceLocationValue) -> Result<Self, ResourceError> {
        let field = |name| match location.read(name) {
            Ok((Value::String(value), _)) => value,
            _ => String::new(),
        };
        if field("scheme") != "project" {
            return Err(ResourceError::Unsupported(
                "Only configured project resources can be read.".into(),
            ));
        }
        let project = field("authority");
        let path = field("path");
        if project.is_empty()
            || !project
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.~-".contains(c))
            || !field("query").is_empty()
            || !field("fragment").is_empty()
            || path.contains('\\')
            || path
                .chars()
                .any(|c| matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'))
            || !path.starts_with('/')
            || path.ends_with('/')
        {
            return Err(ResourceError::Unsupported(
                "The resource must identify a project file without a query or fragment.".into(),
            ));
        }
        let path: Vec<_> = path[1..].split('/').map(str::to_owned).collect();
        if path
            .iter()
            .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(ResourceError::Unsupported(
                "The resource path must remain inside its configured project root.".into(),
            ));
        }
        Ok(Self {
            uri: location.uri(),
            project,
            path,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct ProjectFileReader {
    roots: std::collections::BTreeMap<String, std::path::PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ProjectFileReader {
    pub fn new(
        roots: std::collections::BTreeMap<String, std::path::PathBuf>,
    ) -> std::io::Result<Self> {
        let roots = roots
            .into_iter()
            .map(|(name, path)| Ok((name, path.canonicalize()?)))
            .collect::<std::io::Result<_>>()?;
        Ok(Self { roots })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ResourceReader for ProjectFileReader {
    fn read(
        &self,
        request: &ResourceRequest,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        use std::io::Read;
        let map_error = |error: std::io::Error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ResourceError::NotFound
            } else {
                ResourceError::Io(error.to_string())
            }
        };
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        let Some(root) = self.roots.get(&request.project) else {
            return Err(ResourceError::Unsupported(format!(
                "Project {:?} has no resource root.",
                request.project
            )));
        };
        let path = request
            .path
            .iter()
            .fold(root.clone(), |path, part| path.join(part));
        let path = path.canonicalize().map_err(map_error)?;
        if !path.starts_with(root) {
            return Err(ResourceError::Unsupported(
                "The resource resolves outside its project root.".into(),
            ));
        }
        let mut file = std::fs::File::open(path).map_err(map_error)?;
        let metadata = file.metadata().map_err(map_error)?;
        if !metadata.is_file() {
            return Err(ResourceError::Io("The resource is not a file.".into()));
        }
        if metadata.len() > MAX_RESOURCE_BYTES as u64 {
            return Err(ResourceError::Limit(
                "The resource byte limit was reached.".into(),
            ));
        }
        let mut result = Vec::new();
        let mut buffer = [0u8; 65536];
        loop {
            if interrupt() {
                return Err(ResourceError::Interrupted);
            }
            let length = file.read(&mut buffer).map_err(map_error)?;
            if length == 0 {
                return Ok(result);
            }
            if result.len() + length > MAX_RESOURCE_BYTES {
                return Err(ResourceError::Limit(
                    "The resource byte limit was reached.".into(),
                ));
            }
            result.extend_from_slice(&buffer[..length]);
        }
    }
}
