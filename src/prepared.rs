//! Modules that the package step parsed ahead of time (D58).
//!
//! The artifact is gzip-compressed. Its first line is the runtime version.
//! The rest is JSON: one record for each source URI.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use md5::{Digest, Md5};

use crate::command::{CommandParser, Module};
use crate::{Diagnostic, ModuleSource};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct PreparedModule {
    hash: [u8; 16],
    module: Module,
}

/// Prepared modules by source URI.
#[derive(Default)]
pub(crate) struct PreparedSources(BTreeMap<String, PreparedModule>);

impl PreparedSources {
    /// Return the module only if the source text is the text that was parsed.
    pub(crate) fn get(&self, source: &str, text: &str) -> Option<&Module> {
        let entry = self.0.get(source)?;
        (entry.hash == hash(text)).then_some(&entry.module)
    }

    pub(crate) fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut data = Vec::new();
        GzDecoder::new(bytes)
            .read_to_end(&mut data)
            .map_err(|error| format!("Cannot decompress the prepared modules: {error}"))?;
        let mut parts = data.splitn(2, |byte| *byte == b'\n');
        if parts.next() != Some(VERSION.as_bytes()) {
            return Err(format!(
                "The prepared modules are not from runtime version {VERSION}."
            ));
        }
        serde_json::from_slice(parts.next().unwrap_or_default())
            .map(Self)
            .map_err(|error| format!("Cannot read the prepared modules: {error}"))
    }
}

fn hash(text: &str) -> [u8; 16] {
    Md5::digest(text.as_bytes()).into()
}

/// Parse each source and return the artifact for `Session::load_prepared_modules`.
pub fn prepare_module_artifact(sources: &[ModuleSource]) -> Result<Vec<u8>, Diagnostic> {
    let parser = CommandParser::new();
    let mut modules = BTreeMap::new();
    for input in sources {
        let module = parser.parse_module(&input.source, &input.code, &|| false)?;
        modules.insert(
            input.source.clone(),
            PreparedModule {
                hash: hash(&input.code),
                module,
            },
        );
    }
    let mut output = GzEncoder::new(Vec::new(), Compression::best());
    let written = writeln!(output, "{VERSION}")
        .and_then(|()| serde_json::to_writer(&mut output, &modules).map_err(Into::into))
        .and_then(|()| output.finish());
    Ok(written.expect("A write to memory succeeds."))
}
