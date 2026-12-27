//! IO module functions for session and native files (D31, D52, D54).
//! Reads also accept bundled and project resources.
//! Reference: Prelude.java, URIResolverRegistry, and MemoryResolver at the pinned revision.
use super::memory_fs::stored_scheme;
use super::string_encodings::{decode_base32, decode_base64, encode_base};
use super::*;
use crate::standard_library::require;
use crate::{
    datetime::DateTimeValue,
    location::SourceLocationValue,
    unicode::{self, Charset},
    ResourceError,
};
use num_bigint::BigInt;
use num_traits::ToPrimitive;

const FUNCTIONS: &[&str] = &[
    "readFile",
    "readFileEnc",
    "readFileLines",
    "readFileLinesEnc",
    "readFileBytes",
    "writeFile",
    "writeFileEnc",
    "writeFileLines",
    "writeFileBytes",
    "appendToFile",
    "appendToFileEnc",
    "exists",
    "isDirectory",
    "isFile",
    "isReadable",
    "isWritable",
    "mkDirectory",
    "lastModified",
    "created",
    "listEntries",
    "remove",
    "rename",
    "move",
    "copy",
    "copyFile",
    "copyDirectory",
    "touch",
    "setLastModified",
    "md5HashFile",
    "readBase32",
    "writeBase32",
    "readBase64",
    "writeBase64",
    "toBase64",
    "uuencode",
    "uudecode",
    "iprint",
    "iprintln",
    "find",
    "resolveLocation",
    "watch",
    "unwatch",
    "registerLocations",
    "unregisterLocations",
    "findResources",
];

pub(super) fn exports(name: &str) -> bool {
    FUNCTIONS.contains(&name)
}

/// The keyword parameters that each function declares in IO.rsc.
fn declared_keywords(member: &str) -> &'static [&'static str] {
    match member {
        "readFile" | "appendToFile" => &["charset", "inferCharset"],
        "readFileLines" | "writeFile" | "writeFileLines" => &["charset"],
        "readBase32" | "readBase64" | "toBase64" => &["includePadding"],
        "remove" => &["recursive"],
        "rename" | "move" => &["overwrite"],
        "copy" => &["recursive", "overwrite"],
        "iprint" | "iprintln" => &["lineLimit"],
        _ => &[],
    }
}

/// BufferedReader.readLine: a line ends at `\n`, `\r`, or `\r\n`.
fn split_lines(text: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' | '\r' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(Value::String(std::mem::take(&mut line)));
            }
            c => line.push(c),
        }
    }
    if !line.is_empty() {
        lines.push(Value::String(line));
    }
    lines
}

fn child(location: &SourceLocationValue, name: &str) -> SourceLocationValue {
    let (_, path) = location.authority_and_path();
    let path = format!("{}/{name}", path.trim_end_matches('/'));
    location
        .update("path", &Value::String(path))
        .expect("a child path is a valid location path")
}

fn no_such_file(location: &SourceLocationValue) -> ResourceError {
    ResourceError::Io(format!("No such file: {}", location.display()))
}

impl Evaluator<'_> {
    pub(super) fn directory_children(
        &mut self,
        location: &SourceLocationValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let info = self.session.files.metadata(location).map_err(|error| {
            let error = if matches!(error, ResourceError::NotFound) {
                ResourceError::Io("You can only access ls on an existing location.".into())
            } else {
                error
            };
            self.resource_failure(location, error, span, false)
        })?;
        if !info.is_directory {
            return Err(self.resource_failure(
                location,
                ResourceError::Io("You can only access ls on a directory, or a container.".into()),
                span,
                false,
            ));
        }
        let names = self
            .session
            .files
            .children(location)
            .map_err(|error| self.io_failure(location, error, span))?;
        let (Value::Location(top), _) = location.read("top").expect("A location has a top URI.")
        else {
            unreachable!();
        };
        let values = names
            .into_iter()
            .map(|name| Value::Location(child(&top, &name).into()))
            .collect::<Vec<_>>();
        Ok(TypedValue::plain(Value::List(values.into())))
    }

    pub(super) fn io_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, member) = crate::scopes::split_qualified(name)
            .map_or((None, name), |(module, member)| (Some(module), member));
        if !exports(member)
            || !super::library::module_available("IO", qualification, &self.session.imports)
        {
            return None;
        }
        Some(self.io_member(member, args, keywords, span))
    }

    fn io_member(
        &mut self,
        member: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "IO", member in FUNCTIONS, span);
        if let Some(name) = keywords
            .keys()
            .find(|name| !declared_keywords(member).contains(&name.as_str()))
        {
            return Err(self.error(
                span,
                "UndeclaredKeywordParameter",
                format!("{member} does not declare keyword parameter {name:?}."),
            ));
        }
        let call_failed = || {
            self.error(
                span,
                "CallFailed",
                format!("The arguments do not match the signature of {member}."),
            )
        };
        let keyword = |name: &str| keywords.get(name).map(|value| &value.value);
        let keyword_bool = |name: &str, default: bool| match keyword(name) {
            None => Ok(default),
            Some(Value::Boolean(flag)) => Ok(*flag),
            Some(_) => Err(self.error(
                span,
                "UnexpectedType",
                format!("The {name} option must be a Boolean."),
            )),
        };
        let keyword_charset = || match keyword("charset") {
            None => Ok(None),
            Some(Value::String(name)) => self.charset(name, span).map(Some),
            Some(_) => Err(self.error(span, "UnexpectedType", "The charset must be a string.")),
        };
        let location = |index: usize| match args.get(index).map(|arg| &arg.value) {
            Some(Value::Location(location)) => Ok(location.as_ref()),
            _ => Err(call_failed()),
        };
        let string = |index: usize| match args.get(index).map(|arg| &arg.value) {
            Some(Value::String(text)) => Ok(text.as_str()),
            _ => Err(call_failed()),
        };
        let arity = |count: usize| {
            if args.len() == count {
                Ok(())
            } else {
                Err(call_failed())
            }
        };
        let void = || Ok(TypedValue::plain(Value::Void));
        let string_result = |text: String| Ok(TypedValue::plain(Value::String(text)));
        self.check(span)?;
        match member {
            "watch" | "unwatch" | "registerLocations" | "unregisterLocations" | "findResources" => {
                Err(self.error(
                    span,
                    "UnsupportedOperation",
                    format!("{member} is not available in the browser runtime (D52)."),
                ))
            }
            "readFile" | "readFileEnc" | "readFileLines" | "readFileLinesEnc" => {
                let file = location(0)?;
                let charset = match member {
                    "readFileEnc" | "readFileLinesEnc" => {
                        arity(2)?;
                        Some(self.charset(string(1)?, span)?)
                    }
                    _ => {
                        arity(1)?;
                        let charset = keyword_charset()?;
                        if member == "readFile" && keyword_bool("inferCharset", charset.is_none())?
                        {
                            None
                        } else {
                            Some(charset.unwrap_or(Charset::Utf8))
                        }
                    }
                };
                let text = self.resource_text(file, span, false, charset)?;
                if member.starts_with("readFileLines") {
                    let lines = split_lines(&text);
                    self.check(span)?;
                    return Ok(TypedValue::plain(Value::List(lines.into())));
                }
                string_result(text)
            }
            "readFileBytes" => {
                arity(1)?;
                let bytes = self.resource_bytes(location(0)?, span, false)?;
                let values: Vec<_> = bytes
                    .into_iter()
                    .map(|byte| Value::Integer(byte.into()))
                    .collect();
                Ok(TypedValue::plain(Value::List(values.into())))
            }
            "md5HashFile" => {
                arity(1)?;
                use md5::{Digest, Md5};
                let bytes = self.resource_bytes(location(0)?, span, false)?;
                let mut digest = Md5::new();
                for chunk in bytes.chunks(65536) {
                    self.check(span)?;
                    digest.update(chunk);
                }
                string_result(format!("{:x}", digest.finalize()))
            }
            "readBase32" | "readBase64" | "toBase64" | "uuencode" => {
                arity(1)?;
                let file = location(0)?;
                // Prelude reports a missing file as `IO`.
                let bytes = self.resource_bytes(file, span, true)?;
                let padding = keyword_bool("includePadding", true)?;
                let base32 = member == "readBase32";
                string_result(encode_base(&bytes, base32, padding, &mut || {
                    self.check(span)
                })?)
            }
            "writeBase32" | "writeBase64" | "uudecode" => {
                arity(2)?;
                let (file, content) = (location(0)?, string(1)?);
                let bytes = if member == "writeBase32" {
                    decode_base32(content, &mut || self.check(span))?
                } else {
                    let encoded: Vec<_> = content.encode_utf16().map(|unit| unit as u8).collect();
                    let mut bytes = Vec::new();
                    for block in encoded.chunks(4096) {
                        self.check(span)?;
                        decode_base64(block, &mut bytes).map_err(|message| {
                            self.runtime_error(
                                span,
                                "Java",
                                &message,
                                vec![
                                    Value::String("IllegalArgumentException".into()),
                                    Value::String(message.clone()),
                                ],
                            )
                        })?;
                    }
                    bytes
                };
                self.store_file(file, bytes, span)?;
                void()
            }
            "writeFile" | "writeFileEnc" | "appendToFile" | "appendToFileEnc" => {
                let file = location(0)?;
                let (explicit, values) = if member.ends_with("Enc") {
                    (
                        Some(self.charset(string(1)?, span)?),
                        &args[2.min(args.len())..],
                    )
                } else {
                    (keyword_charset()?, &args[1.min(args.len())..])
                };
                let mut text = String::new();
                for value in values {
                    self.check(span)?;
                    match &value.value {
                        Value::String(part) => text.push_str(part),
                        other => match other.tree_yield() {
                            Some(part) => text.push_str(&part),
                            None => text.push_str(&other.display()),
                        },
                    }
                }
                let append = member.starts_with("append");
                self.write_text(
                    file,
                    &text,
                    explicit,
                    append,
                    keyword_bool("inferCharset", explicit.is_none())?,
                    span,
                )?;
                void()
            }
            "writeFileLines" => {
                arity(2)?;
                let file = location(0)?;
                let Value::List(lines) = &args[1].value else {
                    return Err(call_failed());
                };
                let mut text = String::new();
                for line in lines.iter() {
                    let Value::String(line) = line else {
                        return Err(call_failed());
                    };
                    text.push_str(line);
                    text.push('\n');
                }
                self.write_text(file, &text, keyword_charset()?, false, false, span)?;
                void()
            }
            "writeFileBytes" => {
                arity(2)?;
                let file = location(0)?;
                let Value::List(values) = &args[1].value else {
                    return Err(call_failed());
                };
                let mut bytes = Vec::with_capacity(values.len());
                for value in values.iter() {
                    let Value::Integer(n) = value else {
                        return Err(call_failed());
                    };
                    // OutputStream.write((byte) intValue) keeps the low eight bits.
                    bytes.push((n.big().as_ref() & BigInt::from(0xff)).to_u8().unwrap_or(0));
                }
                self.store_file(file, bytes, span)?;
                void()
            }
            "exists" | "isDirectory" | "isFile" => {
                arity(1)?;
                let file = location(0)?;
                if file.scheme() == "stdlib" {
                    // Accept the form that reading accepts: `stdlib:///<path>`.
                    let uri = file.uri();
                    let Some(path) = uri
                        .strip_prefix("stdlib:///")
                        .filter(|path| !path.contains([':', '?', '#']))
                    else {
                        return Ok(TypedValue::plain(Value::Boolean(false)));
                    };
                    let is_file = path
                        .strip_suffix(".rsc")
                        .is_some_and(|module| crate::standard_library::MODULES.contains(&module));
                    let directory = path.strip_suffix('/').unwrap_or(path);
                    let is_directory = directory.is_empty()
                        || crate::standard_library::MODULES.iter().any(|module| {
                            module
                                .strip_prefix(directory)
                                .is_some_and(|rest| rest.starts_with('/'))
                        });
                    return Ok(TypedValue::plain(Value::Boolean(match member {
                        "isFile" => is_file,
                        "isDirectory" => is_directory,
                        _ => is_file || is_directory,
                    })));
                }
                if !self.session.files.supports(file) {
                    if matches!(file.scheme(), "error" | "unknown") {
                        return Ok(TypedValue::plain(Value::Boolean(false)));
                    }
                    return Err(self.unsupported_scheme(member, file, span));
                }
                let result = match self.session.files.metadata(file) {
                    Ok(entry) => match member {
                        "isFile" => entry.is_file,
                        "isDirectory" => entry.is_directory,
                        _ => true,
                    },
                    Err(ResourceError::NotFound | ResourceError::Io(_)) => false,
                    Err(error) => return Err(self.io_failure(file, error, span)),
                };
                Ok(TypedValue::plain(Value::Boolean(result)))
            }
            "isReadable" | "isWritable" => {
                arity(1)?;
                let file = self.memory_location(member, location(0)?, span)?;
                match self.session.files.memory.get(file) {
                    Ok(entry) if entry.bytes.is_some() => {
                        Ok(TypedValue::plain(Value::Boolean(true)))
                    }
                    _ => Err(self.io_failure(file, no_such_file(file), span)),
                }
            }
            "lastModified" | "created" => {
                arity(1)?;
                let file = location(0)?;
                if matches!(file.scheme(), "error" | "unknown") {
                    let message = if file.scheme() == "error" {
                        "Unsupported scheme 'error'"
                    } else {
                        "The unknown scheme cannot be read/written to, it indicates someone didn't know the location"
                    };
                    return Err(self.io_failure(file, ResourceError::Io(message.into()), span));
                }
                let file = self.stored(member, file, span)?;
                let stamp = self
                    .session
                    .files
                    .metadata(file)
                    .map(|entry| {
                        if member == "created" {
                            entry.created
                        } else {
                            entry.modified
                        }
                    })
                    .map_err(|error| self.resource_failure(file, error, span, false))?
                    .ok_or_else(|| {
                        self.resource_failure(
                            file,
                            ResourceError::Io(format!("The file does not provide {member}.")),
                            span,
                            false,
                        )
                    })?;
                let date = DateTimeValue::from_epoch_millis(stamp).map_err(|error| {
                    self.io_failure(file, ResourceError::Io(error.message), span)
                })?;
                Ok(TypedValue::plain(Value::DateTime(Box::new(date))))
            }
            "setLastModified" => {
                arity(2)?;
                let file = self.stored(member, location(0)?, span)?;
                let Value::DateTime(date) = &args[1].value else {
                    return Err(call_failed());
                };
                self.session
                    .files
                    .set_modified(file, i128::from(date.instant()))
                    .map_err(|error| self.io_failure(file, error, span))?;
                void()
            }
            "touch" => {
                arity(1)?;
                let file = self.stored(member, location(0)?, span)?;
                if self.session.files.metadata(file).is_ok() {
                    self.session
                        .files
                        .touch(file)
                        .map_err(|error| self.io_failure(file, error, span))?;
                } else {
                    // Prelude.touch: writeFile(sloc, [""], "UTF-8").
                    self.write_text(file, "", Some(Charset::Utf8), false, false, span)?;
                }
                void()
            }
            "mkDirectory" => {
                arity(1)?;
                let file = self.stored(member, location(0)?, span)?;
                self.session
                    .files
                    .store(file, None)
                    .map_err(|error| self.io_failure(file, error, span))?;
                void()
            }
            "listEntries" => {
                arity(1)?;
                let file = self.stored(member, location(0)?, span)?;
                let names = self
                    .session
                    .files
                    .children(file)
                    .map_err(|error| self.resource_failure(file, error, span, false))?;
                let values: Vec<_> = names.into_iter().map(Value::String).collect();
                Ok(TypedValue::plain(Value::List(values.into())))
            }
            "remove" => {
                arity(1)?;
                let file = self.stored(member, location(0)?, span)?;
                let recursive = keyword_bool("recursive", true)?;
                #[cfg(not(target_arch = "wasm32"))]
                if self.session.files.is_native(file) {
                    self.check(span)?;
                    self.session
                        .files
                        .remove_native(file, recursive)
                        .map_err(|error| self.io_failure(file, error, span))?;
                    return void();
                }
                self.remove_file(file, recursive, span)?;
                void()
            }
            "rename" | "move" | "copy" | "copyFile" | "copyDirectory" => {
                arity(2)?;
                let source = self.memory_location(member, location(0)?, span)?;
                let target = self.memory_location(member, location(1)?, span)?;
                let (recursive, overwrite) = match member {
                    "rename" => (true, keyword_bool("overwrite", false)?),
                    "move" => (true, keyword_bool("overwrite", true)?),
                    "copyFile" => (false, true),
                    "copyDirectory" => (true, true),
                    _ => (
                        keyword_bool("recursive", false)?,
                        keyword_bool("overwrite", true)?,
                    ),
                };
                self.copy_file(source, target, recursive, overwrite, span)?;
                if matches!(member, "rename" | "move") {
                    self.remove_file(source, true, span)?;
                }
                void()
            }
            "iprint" | "iprintln" => {
                arity(1)?;
                let limit = match keyword("lineLimit") {
                    None => 1000,
                    Some(Value::Integer(n)) => n.to_i64().unwrap_or(i64::MAX),
                    Some(_) => {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The lineLimit option must be an integer.",
                        ))
                    }
                };
                let text = args[0].value.indented_display();
                // LimitedLineWriter stops after `limit` line ends and writes "...".
                let mut written = 0;
                for c in text.chars() {
                    self.output.push(c);
                    if limit > 0 && matches!(c, '\n' | '\r') {
                        written += 1;
                        if written == limit {
                            self.output.push_str("...");
                            break;
                        }
                    }
                }
                if member == "iprintln" {
                    self.output.push('\n');
                }
                void()
            }
            "find" => {
                arity(2)?;
                let name = string(0)?;
                let Value::List(path) = &args[1].value else {
                    return Err(call_failed());
                };
                let mut directories = Vec::new();
                for directory in path.iter() {
                    let Value::Location(directory) = directory else {
                        return Err(call_failed());
                    };
                    directories.push(directory);
                }
                let mut candidates = Vec::new();
                for directory in directories {
                    let candidate = child(directory, name);
                    // `find` calls `exists`, which has the same scheme limits.
                    if !self.session.files.supports(&candidate) {
                        if matches!(candidate.scheme(), "error" | "unknown") {
                            candidates.push(Value::Location(candidate.into()));
                            continue;
                        }
                        return Err(self.unsupported_scheme("exists", &candidate, span));
                    }
                    let found = match self.session.files.metadata(&candidate) {
                        Ok(_) => true,
                        Err(ResourceError::NotFound | ResourceError::Io(_)) => false,
                        Err(error) => return Err(self.io_failure(&candidate, error, span)),
                    };
                    if found {
                        return Ok(TypedValue::plain(Value::Location(candidate.into())));
                    }
                    candidates.push(Value::Location(candidate.into()));
                }
                Err(self.runtime_error(
                    span,
                    "PathNotFound",
                    format!("{name} was not found on the path."),
                    vec![Value::Set(candidates.into())],
                ))
            }
            // MemoryResolver is not logical. `tmp` is stored in the session, so it is
            // not resolved to the host temporary directory (D52).
            "resolveLocation" => {
                arity(1)?;
                Ok(args[0].clone())
            }
            _ => unreachable!("{member} is in FUNCTIONS"),
        }
    }

    /// `Charset.forName` for the charsets that `unicode` implements.
    fn charset(&self, name: &str, span: Span) -> Result<Charset, ExecutionError> {
        Charset::from_name(name).map_err(|_| {
            self.error(
                span,
                "UnsupportedOperation",
                format!("The charset {name:?} is not supported."),
            )
        })
    }

    /// Accept a location with a configured file backend.
    fn stored<'l>(
        &self,
        member: &str,
        location: &'l SourceLocationValue,
        span: Span,
    ) -> Result<&'l SourceLocationValue, ExecutionError> {
        if self.session.files.supports(location) {
            Ok(location)
        } else {
            Err(self.unsupported_scheme(member, location, span))
        }
    }

    fn memory_location<'l>(
        &self,
        member: &str,
        location: &'l SourceLocationValue,
        span: Span,
    ) -> Result<&'l SourceLocationValue, ExecutionError> {
        if stored_scheme(location) {
            Ok(location)
        } else {
            Err(self.unsupported_scheme(member, location, span))
        }
    }

    fn unsupported_scheme(
        &self,
        member: &str,
        location: &SourceLocationValue,
        span: Span,
    ) -> ExecutionError {
        self.error(
            span,
            "UnsupportedOperation",
            format!(
                "{member} does not support the {:?} scheme (D52).",
                location.scheme()
            ),
        )
    }

    /// Prelude reports every IOException as `IO`, also a missing file.
    fn io_failure(
        &self,
        location: &SourceLocationValue,
        error: ResourceError,
        span: Span,
    ) -> ExecutionError {
        match error {
            ResourceError::NotFound => {
                self.resource_failure(location, no_such_file(location), span, false)
            }
            error => self.resource_failure(location, error, span, false),
        }
    }

    pub(super) fn store_file(
        &mut self,
        location: &SourceLocationValue,
        bytes: Vec<u8>,
        span: Span,
    ) -> Result<(), ExecutionError> {
        // URIResolverRegistry.getOutputStream ignores a source range: the write replaces the file.
        if !self.session.files.supports_stream(location) {
            return Err(self.unsupported_scheme("writeFile", location, span));
        }
        self.check(span)?;
        self.session
            .files
            .write(location, bytes, self.interrupt)
            .map_err(|error| self.resource_failure(location, error, span, false))
    }

    /// Prelude.writeFile and appendToFile. An append that infers the charset uses the
    /// charset of the existing file. An append does not write a byte order mark.
    /// For a location with a source range, Prelude.writeFileEnc reads the file with the
    /// charset and keeps the code points before the range and after it. An append keeps
    /// the range itself. The result replaces the complete file.
    fn write_text(
        &mut self,
        location: &SourceLocationValue,
        text: &str,
        charset: Option<Charset>,
        append: bool,
        infer: bool,
        span: Span,
    ) -> Result<(), ExecutionError> {
        if !self.session.files.supports_stream(location) {
            return Err(self.unsupported_scheme("writeFile", location, span));
        }
        if append && super::compressed_stream::backing_location(location).is_some() {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Appending a compressed member is not supported.",
            ));
        }
        let mut bytes = Vec::new();
        let mut charset = charset.unwrap_or(Charset::Utf8);
        if append {
            bytes = self
                .session
                .files
                .read(location, self.interrupt)
                .map_err(|error| self.resource_failure(location, error, span, false))?;
            if infer {
                charset = unicode::detect_charset(&bytes);
            }
        }
        if let Some((offset, length)) = location.offset_and_length() {
            let existing = self.resource_decoded(location, span, false, Some(charset))?;
            let offset = usize::try_from(offset).unwrap_or(0);
            let end = offset.saturating_add(usize::try_from(length).unwrap_or(0));
            let at = |n: usize| {
                existing
                    .char_indices()
                    .nth(n)
                    .map_or(existing.len(), |(i, _)| i)
            };
            let prefix = &existing[..at(if append { end } else { offset })];
            let combined = [prefix, text, &existing[at(end)..]].concat();
            bytes.clear();
            unicode::encode_file(charset, &combined, append, &mut bytes);
        } else {
            unicode::encode_file(charset, text, append, &mut bytes);
        }
        self.store_file(location, bytes, span)
    }

    /// URIResolverRegistry.remove.
    fn remove_file(
        &mut self,
        location: &SourceLocationValue,
        recursive: bool,
        span: Span,
    ) -> Result<(), ExecutionError> {
        self.check(span)?;
        let directory = self
            .session
            .files
            .memory
            .get(location)
            .is_ok_and(|entry| entry.bytes.is_none());
        if directory && recursive {
            let names = self
                .session
                .files
                .memory
                .children(location)
                .map_err(|error| self.io_failure(location, error, span))?;
            for name in names {
                self.remove_file(&child(location, &name), true, span)?;
            }
        }
        self.session
            .files
            .memory
            .remove_entry(location)
            .map_err(|error| self.io_failure(location, error, span))
    }

    /// URIResolverRegistry.copy. The memory scheme uses MemoryResolver.localCopy.
    /// The tmp scheme uses filesystem copy behavior.
    fn copy_file(
        &mut self,
        source: &SourceLocationValue,
        target: &SourceLocationValue,
        recursive: bool,
        overwrite: bool,
        span: Span,
    ) -> Result<(), ExecutionError> {
        self.check(span)?;
        let local = source.scheme() == "memory" && target.scheme() == "memory";
        let files = &mut self.session.files.memory;
        let (bytes, target_entry) = match files.get(source) {
            Ok(entry) => (
                entry.bytes.clone(),
                files.get(target).ok().map(|e| e.bytes.is_some()),
            ),
            Err(error) => return Err(self.io_failure(source, error, span)),
        };
        let io = |message: String| ResourceError::Io(message);
        match bytes {
            Some(bytes) => {
                let (_, target_path) = target.authority_and_path();
                match (target_entry, local) {
                    (Some(_), _) if !overwrite => {
                        let message = if local {
                            target_path.to_string()
                        } else {
                            format!("file exists {}", source.display())
                        };
                        return Err(self.io_failure(target, io(message), span));
                    }
                    // MemoryResolver.copyFile replaces the file, then adds it again, which
                    // throws FileAlreadyExistsException.
                    (Some(_), true) => {
                        self.store_file(target, bytes, span)?;
                        return Err(self.io_failure(target, io(target_path.to_string()), span));
                    }
                    (Some(_), false) => self.remove_file(target, false, span)?,
                    (None, _) => (),
                }
                self.store_file(target, bytes, span)
            }
            None => {
                if target_entry == Some(true) && !local {
                    if !overwrite {
                        let message = format!(
                            "can not make directory because file exists: {}",
                            target.display()
                        );
                        return Err(self.io_failure(target, io(message), span));
                    }
                    self.remove_file(target, false, span)?;
                }
                self.session
                    .files
                    .memory
                    .store(target, None)
                    .map_err(|error| self.io_failure(target, error, span))?;
                let names = self
                    .session
                    .files
                    .memory
                    .children(source)
                    .map_err(|error| self.io_failure(source, error, span))?;
                for name in names {
                    let (from, to) = (child(source, &name), child(target, &name));
                    let file = self
                        .session
                        .files
                        .memory
                        .get(&from)
                        .is_ok_and(|entry| entry.bytes.is_some());
                    if file || recursive {
                        self.copy_file(&from, &to, recursive, overwrite, span)?;
                    } else {
                        self.session
                            .files
                            .memory
                            .store(&to, None)
                            .map_err(|error| self.io_failure(&to, error, span))?;
                    }
                }
                Ok(())
            }
        }
    }
}
