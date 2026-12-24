//! Replace the build machine paths in a prebuilt library type model (D61).
//!
//! Only location messages change. The values that the model shares stay shared.
//! Strings are written in full, without string references.

use std::io::Write;

use flate2::{write::GzEncoder, Compression};

use crate::resources::MAX_RESOURCE_BYTES;

use super::wire::{self, Field, Message, FILE_HEADER, WIRE_VERSION};

const LOCATION: u32 = 5;
const SCHEME: u32 = 8;
const PATH: u32 = 10;
const LIBRARY: &str = "/src/org/rascalmpl/library/";

/// A `file:` location in the library sources becomes a `stdlib:///` location.
/// Any other `file:` location is an error.
pub fn relocate_library_model(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let fail = |error| format!("Cannot read the model: {error:?}");
    let data = wire::payload(bytes, &|| false).map_err(fail)?;
    let message = wire::message(&data, &|| false).map_err(fail)?;
    let mut output = WIRE_VERSION.to_vec();
    output.push(0); // No string reference window.
    write_message(&mut output, &message)?;
    let mut encoder = GzEncoder::new([FILE_HEADER, &[1]].concat(), Compression::best());
    let result = encoder
        .write_all(&output)
        .and_then(|()| encoder.finish())
        .map_err(|error| format!("Cannot compress the model: {error}"))?;
    if result.len() > MAX_RESOURCE_BYTES {
        return Err("The model exceeds the resource byte limit.".into());
    }
    // The reader limits the size of the uncompressed data.
    wire::payload(&result, &|| false).map_err(fail)?;
    Ok(result)
}

fn varint(output: &mut Vec<u8>, mut value: u32) {
    while value >= 128 {
        output.push(value as u8 | 128);
        value >>= 7;
    }
    output.push(value as u8);
}

fn text(output: &mut Vec<u8>, value: &str) {
    varint(output, value.len() as u32);
    output.extend_from_slice(value.as_bytes());
}

fn length(output: &mut Vec<u8>, length: usize, kind: u32) {
    let escape = u32::MAX >> 3;
    match u32::try_from(length) {
        Ok(length) if length < escape => varint(output, length << 3 | kind),
        _ => {
            varint(output, escape << 3 | kind);
            varint(output, length as u32);
        }
    }
}

fn write_message(output: &mut Vec<u8>, message: &Message<'_>) -> Result<(), String> {
    let file = message.id == LOCATION
        && message
            .fields
            .iter()
            .any(|(id, field)| *id == SCHEME && matches!(field, Field::Text("file")));
    varint(output, message.id << 3);
    for (id, field) in &message.fields {
        let tag = id << 3;
        match field {
            Field::Text(value) => {
                let value = match *id {
                    SCHEME if file => "stdlib".into(),
                    PATH if file => {
                        let Some((_, module)) = value.split_once(LIBRARY) else {
                            return Err(format!("A location is outside the library: {value}"));
                        };
                        format!("/{module}")
                    }
                    _ => value.to_string(),
                };
                varint(output, tag | 3);
                text(output, &value);
            }
            Field::Integer(value) => {
                varint(output, tag | 2);
                varint(output, *value as u32);
            }
            Field::Nested(nested) => {
                varint(output, tag | 4);
                write_message(output, nested)?;
            }
            Field::Bytes(bytes) => {
                varint(output, tag | 5);
                length(output, bytes.len(), 0);
                output.extend_from_slice(bytes);
            }
            Field::Integers(values) => {
                varint(output, tag | 5);
                length(output, values.len(), 2);
                for value in values {
                    varint(output, *value);
                }
            }
            Field::Strings(values) => {
                varint(output, tag | 5);
                length(output, values.len(), 3);
                for value in values {
                    varint(output, 3);
                    text(output, value);
                }
            }
            Field::Messages(messages) => {
                varint(output, tag | 5);
                length(output, messages.len(), 4);
                for message in messages {
                    write_message(output, message)?;
                }
            }
        }
    }
    varint(output, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{location::SourceLocationValue, value::Value};

    fn location(uri: &str) -> Value {
        Value::Location(SourceLocationValue::parse(uri).unwrap().into())
    }

    fn model(uris: &[&str]) -> Vec<u8> {
        let values = uris.iter().map(|uri| location(uri)).collect::<Vec<_>>();
        let value = Value::List(values.into());
        super::super::encode(&value, &Default::default(), true, &|| false).unwrap()
    }

    #[test]
    fn library_paths_become_stdlib_locations() {
        let input = model(&[
            "file:///build/src/org/rascalmpl/library/util/Math.rsc",
            "rascal+module:///util/Math",
        ]);
        let output = relocate_library_model(&input).unwrap();
        let value = super::super::decode(&output, &|| false, &|_, _, _| None).unwrap();
        let Value::List(values) = value else {
            panic!("The model is a list.")
        };
        let uris = values
            .iter()
            .map(|value| match value {
                Value::Location(location) => location.uri(),
                _ => panic!("The list holds locations."),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            uris,
            ["stdlib:///util/Math.rsc", "rascal+module:///util/Math"]
        );
    }

    #[test]
    fn a_file_outside_the_library_is_an_error() {
        let input = model(&["file:///home/someone/Main.rsc"]);
        assert!(relocate_library_model(&input).is_err());
    }
}
