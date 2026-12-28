//! Encode values with the same wire messages as the JVM writer.

use crate::shared::Shared;
use num_traits::ToPrimitive;

use crate::{command::Type, fields::Datatypes, resources::MAX_RESOURCE_BYTES, value::Value};

use super::{
    wire::{FILE_HEADER, MAX_DEPTH, WIRE_VERSION},
    Error,
};

pub(crate) fn encode(
    value: &Value,
    datatypes: &Datatypes,
    compression: bool,
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<u8>, Error> {
    let mut writer = Writer {
        output: WIRE_VERSION.to_vec(),
        datatypes,
        interrupt,
    };
    writer.varint(0)?; // No string reference window.
    writer.start(4242)?;
    writer.tag(4, 4)?;
    writer.value(value, 1)?;
    writer.end()?;
    let mut result = FILE_HEADER.to_vec();
    if compression {
        result.push(3);
        result.extend(ruzstd::encoding::compress_to_vec(
            writer.output.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        ));
    } else {
        result.push(0);
        result.extend(writer.output);
    }
    if interrupt() {
        return Err(Error::Interrupted);
    }
    if result.len() > MAX_RESOURCE_BYTES {
        return Err(Error::Limit);
    }
    Ok(result)
}

struct Writer<'a> {
    output: Vec<u8>,
    datatypes: &'a Datatypes,
    interrupt: &'a dyn Fn() -> bool,
}

impl Writer<'_> {
    fn append(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.len() > MAX_RESOURCE_BYTES - self.output.len() {
            return Err(Error::Limit);
        }
        self.output.extend_from_slice(bytes);
        Ok(())
    }

    fn varint(&mut self, mut value: u32) -> Result<(), Error> {
        let mut bytes = [0; 5];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = value as u8 & 127;
            value >>= 7;
            if value == 0 {
                return self.append(&bytes[..=index]);
            }
            *byte |= 128;
        }
        Err(Error::Limit)
    }

    fn tag(&mut self, id: u32, kind: u32) -> Result<(), Error> {
        self.varint(id << 3 | kind)
    }

    fn start(&mut self, id: u32) -> Result<(), Error> {
        self.tag(id, 0)
    }
    fn end(&mut self) -> Result<(), Error> {
        self.varint(0)
    }

    fn integer(&mut self, id: u32, value: i32) -> Result<(), Error> {
        self.tag(id, 2)?;
        self.varint(value as u32)
    }

    fn text(&mut self, value: &str) -> Result<(), Error> {
        self.varint(u32::try_from(value.len()).map_err(|_| Error::Limit)?)?;
        self.append(value.as_bytes())
    }

    fn string(&mut self, id: u32, value: &str) -> Result<(), Error> {
        self.tag(id, 3)?;
        self.text(value)
    }

    fn repeated(&mut self, id: u32, kind: u32, length: usize) -> Result<(), Error> {
        if length > MAX_RESOURCE_BYTES {
            return Err(Error::Limit);
        }
        self.tag(id, 5)?;
        self.tag(length as u32, kind)
    }

    fn strings<'a>(
        &mut self,
        id: u32,
        values: impl ExactSizeIterator<Item = &'a str>,
    ) -> Result<(), Error> {
        self.repeated(id, 3, values.len())?;
        for value in values {
            self.tag(0, 3)?;
            self.text(value)?;
        }
        Ok(())
    }

    fn bytes(&mut self, id: u32, bytes: &[u8]) -> Result<(), Error> {
        self.repeated(id, 0, bytes.len())?;
        self.append(bytes)
    }

    fn check(&self, depth: usize) -> Result<(), Error> {
        if (self.interrupt)() {
            return Err(Error::Interrupted);
        }
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        Ok(())
    }

    fn value(&mut self, value: &Value, depth: usize) -> Result<(), Error> {
        self.check(depth)?;
        match value {
            Value::Boolean(value) => {
                self.start(2)?;
                if *value {
                    self.integer(1, 1)?;
                }
            }
            Value::Integer(value) => {
                self.start(3)?;
                if let Some(value) = value.to_i32() {
                    self.integer(1, value)?;
                } else {
                    self.bytes(2, &value.big().to_signed_bytes_be())?;
                }
            }
            Value::Real(value) => {
                self.start(4)?;
                self.bytes(1, &value.coefficient.to_signed_bytes_be())?;
                self.integer(2, value.scale)?;
            }
            Value::Rational(value) => {
                self.start(33)?;
                let (numerator, denominator) = value.parts();
                self.tag(1, 4)?;
                self.value(&Value::Integer(numerator.into()), depth + 1)?;
                self.tag(2, 4)?;
                self.value(&Value::Integer(denominator.into()), depth + 1)?;
            }
            Value::Location(location) => {
                self.start(5)?;
                for (id, field) in [
                    (8, "scheme"),
                    (9, "authority"),
                    (10, "path"),
                    (11, "query"),
                    (12, "fragment"),
                ] {
                    if let Ok((Value::String(value), _)) = location.read(field) {
                        if !value.is_empty() {
                            self.string(id, &value)?;
                        }
                    }
                }
                for (id, field) in [(2, "offset"), (3, "length")] {
                    if let Ok((Value::Integer(value), _)) = location.read(field) {
                        self.integer(id, value.to_i32().ok_or(Error::Limit)?)?;
                    }
                }
                for (line, column, field) in [(4, 6, "begin"), (5, 7, "end")] {
                    if let Ok((Value::Tuple(values), _)) = location.read(field) {
                        let [Value::Integer(row), Value::Integer(col)] = values.as_slice() else {
                            return Err(Error::Format("Invalid source range."));
                        };
                        self.integer(line, row.to_i32().ok_or(Error::Limit)?)?;
                        self.integer(column, col.to_i32().ok_or(Error::Limit)?)?;
                    }
                }
            }
            Value::String(value) => {
                self.start(6)?;
                self.string(1, value)?;
            }
            Value::Data {
                datatype,
                constructor,
                fields,
                declaration,
                keywords,
                ..
            } => {
                self.start(7)?;
                let Some((parameters, signature)) = declaration
                    .as_ref()
                    .map(|d| (d.type_parameters.as_slice(), d.fields.as_slice()))
                    .or_else(|| {
                        let data = self.datatypes.get(datatype.as_str())?;
                        Some((
                            data.parameters.as_slice(),
                            data.fields(constructor, fields.len())?
                                .positional
                                .as_slice(),
                        ))
                    })
                else {
                    return Err(Error::Unsupported(
                        "Constructor schema is unavailable for binary writing.",
                    ));
                };
                let parameters = parameters.to_vec();
                let signature = signature
                    .iter()
                    .map(|(ty, name)| {
                        if name.is_empty() {
                            ty.clone()
                        } else {
                            Type::Label(Shared::from(ty.clone()), name.clone().into())
                        }
                    })
                    .collect();
                self.tag(4, 4)?;
                self.start(114)?;
                self.string(1, constructor)?;
                self.tag(2, 4)?;
                self.adt(datatype, &parameters, depth + 2)?;
                self.tag(3, 4)?;
                self.ty(&Type::Tuple(signature), depth + 2)?;
                self.end()?;
                self.children(1, fields, depth)?;
                self.keywords(2, keywords, depth)?;
            }
            Value::Node {
                name,
                children,
                keywords,
            } => {
                self.start(8)?;
                self.string(1, name)?;
                self.children(2, children, depth)?;
                self.keywords(3, keywords, depth)?;
            }
            Value::Tuple(values) => {
                self.start(9)?;
                self.children(1, values, depth)?;
            }
            Value::List(values) => {
                self.start(10)?;
                self.children(1, values, depth)?;
            }
            Value::Set(values) => {
                self.start(12)?;
                self.children(1, values, depth)?;
            }
            Value::Map(values) => {
                self.start(11)?;
                self.repeated(1, 4, values.len().checked_mul(2).ok_or(Error::Limit)?)?;
                for (key, value) in values {
                    self.value(key, depth + 1)?;
                    self.value(value, depth + 1)?;
                }
            }
            Value::DateTime(value) => {
                self.start(32)?;
                let (date, time) = value.binary_parts();
                for (first, parts) in [
                    (1, date.as_ref().map(|parts| parts.as_slice())),
                    (4, time.as_ref().map(|parts| parts.as_slice())),
                ] {
                    for (index, &value) in parts.unwrap_or_default().iter().enumerate() {
                        self.integer(first + index as u32, value)?;
                    }
                }
            }
            _ => {
                return Err(Error::Unsupported(
                    "This value cannot be written in Vallang binary format.",
                ))
            }
        }
        self.end()
    }

    fn children(&mut self, id: u32, values: &[Value], depth: usize) -> Result<(), Error> {
        self.repeated(id, 4, values.len())?;
        for value in values {
            self.value(value, depth + 1)?;
        }
        Ok(())
    }

    fn keywords(
        &mut self,
        id: u32,
        keywords: &crate::VecMap<Value>,
        depth: usize,
    ) -> Result<(), Error> {
        if keywords.is_empty() {
            return Ok(());
        }
        self.tag(id, 4)?;
        self.start(13)?;
        self.strings(1, keywords.keys().map(String::as_str))?;
        self.repeated(2, 4, keywords.len())?;
        for value in keywords.values() {
            self.value(value, depth + 2)?;
        }
        self.end()
    }

    fn adt(&mut self, name: &str, params: &[Type], depth: usize) -> Result<(), Error> {
        self.start(113)?;
        self.string(1, name)?;
        self.tag(2, 4)?;
        if params.is_empty() {
            self.ty(&Type::Void, depth + 1)?;
        } else {
            self.ty(&Type::Tuple(params.to_vec().into()), depth + 1)?;
        }
        self.end()
    }

    fn ty(&mut self, ty: &Type, depth: usize) -> Result<(), Error> {
        use Type::*;
        self.check(depth)?;
        let id = match ty.unlabel() {
            Bool => 102,
            Loc => 103,
            DateTime => 104,
            Int => 105,
            Num => 106,
            Rat => 107,
            Real => 108,
            Str => 109,
            Value => 110,
            Void => 111,
            Node => 112,
            Named(name) => return self.adt(name, &[], depth),
            Applied(name, args) => return self.adt(name, args, depth),
            Tuple(types) => {
                self.start(116)?;
                let labels = types
                    .iter()
                    .filter_map(|ty| match ty {
                        Label(_, name) => Some(name.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                if !labels.is_empty() && labels.len() == types.len() {
                    self.strings(1, labels.into_iter())?;
                } else if !labels.is_empty() {
                    return Err(Error::Unsupported(
                        "Partially labeled tuples cannot be serialized.",
                    ));
                }
                self.repeated(2, 4, types.len())?;
                for ty in types {
                    self.ty(ty, depth + 1)?;
                }
                return self.end();
            }
            List(element) | Set(element) => {
                self.start(if matches!(ty.unlabel(), List(_)) {
                    117
                } else {
                    119
                })?;
                self.tag(1, 4)?;
                self.ty(element, depth + 1)?;
                return self.end();
            }
            Map(key, value) => {
                self.start(118)?;
                for (id, ty) in [(1, key.as_ref()), (2, value.as_ref())] {
                    if let Label(_, name) = ty {
                        self.string(id + 2, name)?;
                    }
                    self.tag(id, 4)?;
                    self.ty(ty, depth + 1)?;
                }
                return self.end();
            }
            Parameter(name, bound) => {
                self.start(120)?;
                self.string(1, name)?;
                self.tag(2, 4)?;
                self.ty(bound, depth + 1)?;
                return self.end();
            }
            _ => {
                return Err(Error::Unsupported(
                    "This type cannot be written in Vallang binary format.",
                ))
            }
        };
        self.start(id)?;
        self.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_constructor_field_types_use_the_jvm_empty_tuple_message() {
        let datatypes = Datatypes::new();
        let mut writer = Writer {
            output: WIRE_VERSION.to_vec(),
            datatypes: &datatypes,
            interrupt: &|| false,
        };
        writer.varint(0).unwrap();
        writer.ty(&Type::Tuple(Vec::new().into()), 0).unwrap();
        let message = crate::binary_value::wire::message(&writer.output, &|| false).unwrap();
        assert_eq!(message.id, 116);
    }
}
