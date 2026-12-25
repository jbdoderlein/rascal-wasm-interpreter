//! Fixed Message.write body. Reference: Messages.java, lines 132–267.
use super::*;
use crate::location::{LocationError, SourceLocationValue};
use std::cmp::Ordering;

struct MessageEntry<'a> {
    kind: &'a str,
    text: &'a str,
    location: &'a SourceLocationValue,
    scheme: String,
    authority: String,
    path: String,
    begin: Option<(i32, i32)>,
    offset: Option<i32>,
    causes: &'a [Value],
}

fn location_string(location: &SourceLocationValue, field: &str) -> Result<String, LocationError> {
    let (Value::String(value), _) = location.read(field)? else {
        unreachable!("The selected location field has type str.");
    };
    Ok(value)
}

fn message_order(a: &MessageEntry<'_>, b: &MessageEntry<'_>) -> Ordering {
    // Java String.compareTo compares UTF-16 units, including supplementary characters.
    for (left, right) in [
        (&a.scheme, &b.scheme),
        (&a.authority, &b.authority),
        (&a.path, &b.path),
    ] {
        let order = left.encode_utf16().cmp(right.encode_utf16());
        if order != Ordering::Equal {
            return order;
        }
    }
    match (a.begin, b.begin) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ => match (a.offset, b.offset) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        },
    }
}

fn message_width(maximum: i32) -> usize {
    // Preserve Java's max + 1 overflow and NaN-to-zero conversion.
    f64::from(maximum.wrapping_add(1)).log10() as usize + 1
}

fn relative_message_path(
    root: &SourceLocationValue,
    location: &SourceLocationValue,
) -> Result<String, LocationError> {
    // URIUtil.relativize removes one trailing slash before equality and parent checks.
    let normalize = |location: &SourceLocationValue| {
        let path = location_string(location, "path")?;
        location.update(
            "path",
            &Value::String(path.strip_suffix('/').unwrap_or(&path).into()),
        )
    };
    let outside = normalize(root)?;
    let inside = normalize(location)?;
    if outside == inside {
        return Ok("/".into());
    }
    let outside_path = location_string(&outside, "path")?;
    let inside_path = location_string(&inside, "path")?;
    let prefix = if outside_path.ends_with('/') {
        outside_path
    } else {
        format!("{outside_path}/")
    };
    if location_string(&outside, "scheme")? == location_string(&inside, "scheme")?
        && location_string(&outside, "authority")? == location_string(&inside, "authority")?
        && inside_path.len() > prefix.len()
        && inside_path.starts_with(&prefix)
    {
        return Ok(format!("/{}", &inside_path[prefix.len()..]));
    }
    // A non-child retains its original path, including its trailing slash.
    location_string(location, "path")
}

impl Evaluator<'_> {
    pub(super) fn message_write(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let [messages] = args else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Message.write requires one positional argument.",
            ));
        };
        let Value::List(messages) = &messages.value else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Message.write requires a list of Message values.",
            ));
        };
        let Some(Binding {
            value: Value::Location(root),
            ..
        }) = self.lookup("projectRoot".into())
        else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Message.write requires its bound projectRoot location.",
            ));
        };
        self.format_messages(messages, Some(root), span)
            .map(|output| TypedValue::plain(Value::String(output)))
    }

    pub(super) fn format_messages(
        &self,
        messages: &[Value],
        root: Option<&SourceLocationValue>,
        span: Span,
    ) -> Result<String, ExecutionError> {
        let mut entries = Vec::with_capacity(messages.len());
        let (mut max_line, mut max_column) = (0, 0);
        for message in messages.iter() {
            self.check(span)?;
            let entry = self.message_entry(message, span)?;
            if let Some((line, column)) = entry.begin {
                max_line = max_line.max(line);
                max_column = max_column.max(column);
            }
            entries.push(entry);
        }
        let (line_width, column_width) = (message_width(max_line), message_width(max_column));
        entries.sort_by(message_order);
        self.check(span)?;
        let mut output = String::new();
        for entry in entries {
            self.check(span)?;
            output.push_str(match entry.kind {
                "error" => "[ERROR] ",
                "warning" => "[WARNING] ",
                _ => "[INFO] ",
            });
            self.message_text(&mut output, &entry, root, line_width, column_width, span)?;
            output.push('\n');
            // The reference prints direct causes only. It does not sort them or recompute widths.
            for cause in entry.causes {
                self.check(span)?;
                let cause = self.message_entry(cause, span)?;
                output.push_str("    * ");
                self.message_text(&mut output, &cause, root, line_width, column_width, span)?;
                output.push('\n');
            }
        }
        Ok(output)
    }

    fn message_entry<'a>(
        &self,
        value: &'a Value,
        span: Span,
    ) -> Result<MessageEntry<'a>, ExecutionError> {
        let invalid = || {
            self.error(
                span,
                "UnsupportedOperation",
                "Message.write requires the owned Message constructors and fields.",
            )
        };
        let Value::Data {
            datatype,
            constructor,
            fields,
            keywords,
            ..
        } = value
        else {
            return Err(invalid());
        };
        if datatype != "Message" || !matches!(constructor.as_str(), "error" | "warning" | "info") {
            return Err(invalid());
        }
        let [Value::String(text), Value::Location(location)] = fields.as_slice() else {
            return Err(invalid());
        };
        let causes = match keywords.get("causes") {
            None => &[][..],
            Some(Value::List(values)) => values.as_slice(),
            _ => return Err(invalid()),
        };
        let location_error = |error: LocationError| self.error(span, error.kind, error.message);
        let begin = if location.defined("begin").map_err(location_error)? {
            let (Value::Tuple(position), _) = location.read("begin").map_err(location_error)?
            else {
                unreachable!("A location position has type tuple[int,int].");
            };
            let [Value::Integer(line), Value::Integer(column)] = position.as_slice() else {
                unreachable!("A location position contains two integers.");
            };
            Some((line.to_i32().unwrap(), column.to_i32().unwrap()))
        } else {
            None
        };
        let offset = if location.defined("offset").map_err(location_error)? {
            let (Value::Integer(offset), _) = location.read("offset").map_err(location_error)?
            else {
                unreachable!("A location offset has type int.");
            };
            Some(offset.to_i32().unwrap())
        } else {
            None
        };
        Ok(MessageEntry {
            kind: constructor,
            text,
            location,
            scheme: location_string(location, "scheme").map_err(location_error)?,
            authority: location_string(location, "authority").map_err(location_error)?,
            path: location_string(location, "path").map_err(location_error)?,
            begin,
            offset,
            causes,
        })
    }

    fn message_text(
        &self,
        output: &mut String,
        entry: &MessageEntry<'_>,
        root: Option<&SourceLocationValue>,
        line_width: usize,
        column_width: usize,
        span: Span,
    ) -> Result<(), ExecutionError> {
        let path = root
            .map(|root| relative_message_path(root, entry.location))
            .unwrap_or_else(|| location_string(entry.location, "path"))
            .map_err(|error| self.error(span, error.kind, error.message))?;
        if path != "/" && !path.is_empty() {
            if root.is_some() {
                let Some(relative) = path.strip_prefix('/') else {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Message.write requires an absolute location path.",
                    ));
                };
                output.push_str(relative);
            } else {
                output.push_str(&entry.location.display());
            }
            if let Some((line, column)) = entry.begin.filter(|position| *position != (0, 0)) {
                output.push_str(&format!(":{line:0line_width$}:{column:0column_width$}"));
            }
            output.push_str(": ");
        }
        output.push_str(entry.text);
        Ok(())
    }
}
