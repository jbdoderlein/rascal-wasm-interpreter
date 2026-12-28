//! Decode Vallang values and their reference windows.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use num_bigint::BigInt;

use crate::shared::Shared;
use crate::{
    command::Type,
    datetime::DateTimeValue,
    decimal::Decimal,
    location::SourceLocationValue,
    value::{Constructor, Value},
    Source,
};

use super::{
    wire::{self, Field, Message},
    Error,
};

const HEADER: u32 = 4242;
const SHARED: u32 = 31;
const FIELDS: Error = Error::Format("Invalid fields in a Vallang value or type.");

pub(crate) type Resolver<'a> =
    dyn Fn(&str, &str, &[(Type, String)]) -> Option<Arc<Constructor>> + 'a;

pub(crate) fn decode(
    bytes: &[u8],
    interrupt: &dyn Fn() -> bool,
    resolve: &Resolver<'_>,
) -> Result<Value, Error> {
    let data = wire::payload(bytes, interrupt)?;
    let header = wire::message(&data, interrupt)?;
    if header.id != HEADER {
        return Err(Error::Format("Missing Vallang value header."));
    }
    let mut decoder = Decoder {
        values: Window::new(integer(&header, 1)?.unwrap_or(0))?,
        types: Window::new(integer(&header, 2)?.unwrap_or(0))?,
        locations: Window::new(integer(&header, 3)?.unwrap_or(0))?,
        interrupt,
        resolve,
        source: Arc::new(Source::new("binary:///constructor", "")),
    };
    decoder.value(nested(field(&header, 4).ok_or(FIELDS)?)?)
}

struct Window<T> {
    length: usize,
    entries: VecDeque<T>,
}

impl<T: Clone> Window<T> {
    fn new(length: i32) -> Result<Self, Error> {
        Ok(Self {
            length: usize::try_from(length).map_err(|_| FIELDS)?,
            entries: VecDeque::new(),
        })
    }

    fn push(&mut self, value: &T) {
        if self.length != 0 {
            if self.entries.len() == self.length {
                self.entries.pop_front();
            }
            self.entries.push_back(value.clone());
        }
    }

    fn get(&self, distance: i32) -> Result<T, Error> {
        let index = usize::try_from(distance).map_err(|_| FIELDS)?;
        self.entries
            .iter()
            .rev()
            .nth(index)
            .cloned()
            .ok_or(Error::Format("Invalid Vallang back reference."))
    }
}

#[derive(Clone)]
enum DecodedType {
    Plain(Type),
    Constructor(Arc<Constructor>),
}

struct Decoder<'a> {
    values: Window<Value>,
    types: Window<DecodedType>,
    locations: Window<SourceLocationValue>,
    interrupt: &'a dyn Fn() -> bool,
    resolve: &'a Resolver<'a>,
    source: Arc<Source>,
}

fn field<'a, 'b>(m: &'b Message<'a>, id: u32) -> Option<&'b Field<'a>> {
    m.fields
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, field)| field)
}

fn integer(m: &Message<'_>, id: u32) -> Result<Option<i32>, Error> {
    match field(m, id) {
        Some(Field::Integer(v)) => Ok(Some(*v)),
        None => Ok(None),
        _ => Err(FIELDS),
    }
}

fn text<'a>(m: &Message<'a>, id: u32) -> Result<Option<&'a str>, Error> {
    match field(m, id) {
        Some(Field::Text(v)) => Ok(Some(*v)),
        None => Ok(None),
        _ => Err(FIELDS),
    }
}

fn bytes<'a>(m: &Message<'a>, id: u32) -> Result<Option<&'a [u8]>, Error> {
    match field(m, id) {
        Some(Field::Bytes(v)) => Ok(Some(*v)),
        None => Ok(None),
        _ => Err(FIELDS),
    }
}

fn messages<'a, 'b>(f: &'b Field<'a>) -> Result<&'b [Message<'a>], Error> {
    match f {
        Field::Messages(values) => Ok(values),
        _ => Err(FIELDS),
    }
}

fn nested<'a, 'b>(f: &'b Field<'a>) -> Result<&'b Message<'a>, Error> {
    match f {
        Field::Nested(m) => Ok(m),
        _ => Err(FIELDS),
    }
}

fn names<'a, 'b>(m: &'b Message<'a>, id: u32) -> Result<&'b [&'a str], Error> {
    match field(m, id) {
        Some(Field::Strings(names)) => Ok(names),
        None => Ok(&[]),
        _ => Err(FIELDS),
    }
}

fn fields(ty: Type) -> Result<Vec<Type>, Error> {
    match ty {
        Type::Void => Ok(Vec::new()),
        Type::Tuple(fields) => Ok(fields.into_owned()),
        _ => Err(FIELDS),
    }
}

impl Decoder<'_> {
    fn poll(&self) -> Result<(), Error> {
        if (self.interrupt)() {
            Err(Error::Interrupted)
        } else {
            Ok(())
        }
    }

    fn value(&mut self, m: &Message<'_>) -> Result<Value, Error> {
        self.poll()?;
        let value = match m.id {
            1 => return self.values.get(integer(m, 1)?.ok_or(FIELDS)?),
            2 => Value::Boolean(field(m, 1).is_some()),
            3 => Value::Integer(match bytes(m, 2)? {
                Some(bytes) if !bytes.is_empty() => BigInt::from_signed_bytes_be(bytes).into(),
                Some(_) => return Err(FIELDS),
                None => integer(m, 1)?.ok_or(FIELDS)?.into(),
            }),
            4 => Value::Real(Box::new(Decimal {
                coefficient: BigInt::from_signed_bytes_be(bytes(m, 1)?.ok_or(FIELDS)?),
                scale: integer(m, 2)?.unwrap_or(0),
            })),
            5 => Value::Location(self.location(m)?.into()),
            6 => Value::String(text(m, 1)?.unwrap_or("").into()),
            7 | 8 => self.node(m)?,
            9 => Value::Tuple(self.sequence(m)?.into()),
            10 => Value::List(self.sequence(m)?.into()),
            11 => {
                let mut values = self.sequence(m)?.into_iter();
                let mut pairs = Vec::new();
                while let Some(key) = values.next() {
                    pairs.push((key, values.next().ok_or(FIELDS)?));
                }
                Value::Map(pairs.into())
            }
            12 => Value::Set(self.sequence(m)?.into()),
            32 => Value::DateTime(Box::new(self.datetime(m)?)),
            33 => {
                let mut numerator = BigInt::default();
                let mut denominator = BigInt::default();
                for (id, field) in &m.fields {
                    let part = match id {
                        1 => &mut numerator,
                        2 => &mut denominator,
                        _ => continue,
                    };
                    let Value::Integer(value) = self.value(nested(field)?)? else {
                        return Err(FIELDS);
                    };
                    *part = value.into();
                }
                Value::Rational(Box::new(
                    crate::rational::Rational::new(numerator, denominator)
                        .map_err(Error::Format)?,
                ))
            }
            _ => return Err(Error::Unsupported("Unsupported Vallang value kind.")),
        };
        if field(m, SHARED).is_some() {
            self.values.push(&value);
        }
        Ok(value)
    }

    fn values(&mut self, field: &Field<'_>) -> Result<Vec<Value>, Error> {
        messages(field)?.iter().map(|m| self.value(m)).collect()
    }

    fn sequence(&mut self, m: &Message<'_>) -> Result<Vec<Value>, Error> {
        field(m, 1).map_or_else(|| Ok(Vec::new()), |f| self.values(f))
    }

    fn keywords(&mut self, mode: &Field<'_>) -> Result<crate::VecMap<Value>, Error> {
        let m = nested(mode)?;
        if m.id != 13 {
            return Err(FIELDS);
        }
        let labels = names(m, 1)?;
        let values = field(m, 2).map_or_else(|| Ok(Vec::new()), |f| self.values(f))?;
        if labels.len() != values.len() {
            return Err(FIELDS);
        }
        Ok(labels.iter().map(|s| (*s).into()).zip(values).collect())
    }

    fn node(&mut self, m: &Message<'_>) -> Result<Value, Error> {
        let mut children = Vec::new();
        let mut keywords = BTreeMap::new();
        let mut constructor = None;
        for (id, field) in &m.fields {
            match (m.id, id) {
                (7, 1) | (8, 2) => children = self.values(field)?,
                (7, 2) | (8, 3) => keywords.extend(self.keywords(field)?),
                (7, 4) => constructor = Some(self.ty(nested(field)?)?),
                (7, 3) | (8, 4) => {
                    return Err(Error::Unsupported(
                        "Legacy Vallang annotations are unsupported.",
                    ))
                }
                _ => {}
            }
        }
        if m.id == 8 {
            return Ok(Value::Node {
                name: text(m, 1)?.ok_or(FIELDS)?.into(),
                children: children.into(),
                keywords: keywords.into(),
            });
        }
        let Some(DecodedType::Constructor(declaration)) = constructor else {
            return Err(FIELDS);
        };
        if children.len() != declaration.fields.len() {
            return Err(FIELDS);
        }
        // RascalValueFactory reconstructs the represented type from the symbol.
        if declaration.datatype == "type" && declaration.name == "type" {
            let [symbol, definitions] = <[Value; 2]>::try_from(children).map_err(|_| FIELDS)?;
            if !keywords.is_empty() {
                return Err(FIELDS);
            }
            return crate::reification::from_parts(symbol, definitions).map_err(Error::Format);
        }
        let mut arguments = declaration.type_parameters.clone();
        let mut inferred = crate::VecMap::new();
        if !arguments.is_empty() {
            for ((ty, _), value) in declaration.fields.iter().zip(&children).rev() {
                crate::generics::match_type(ty, &value.ty(), &mut inferred);
            }
        }
        for argument in &mut arguments {
            *argument = crate::generics::substitute(argument, &inferred);
            if let Type::Parameter(_, bound) = argument {
                *argument = bound.as_ref().clone();
            }
        }
        Ok(Value::Data {
            datatype: declaration.datatype,
            constructor: declaration.name,
            fields: children.into(),
            arguments: arguments.into(),
            keywords: keywords.into(),
            declaration: Some(declaration),
        })
    }

    fn location(&mut self, m: &Message<'_>) -> Result<SourceLocationValue, Error> {
        let loc = if let Some(distance) = integer(m, 1)? {
            self.locations.get(distance)?
        } else {
            let loc = SourceLocationValue::from_binary_parts(
                text(m, 8)?.ok_or(FIELDS)?,
                text(m, 9)?.unwrap_or(""),
                text(m, 10)?.unwrap_or(""),
                text(m, 11)?,
                text(m, 12)?,
            )
            .map_err(|_| FIELDS)?;
            self.locations.push(&loc);
            loc
        };
        let (Some(offset), Some(length)) = (integer(m, 2)?, integer(m, 3)?) else {
            return Ok(loc);
        };
        let lines = integer(m, 4)?
            .map(|begin| {
                Ok((
                    (begin, integer(m, 6)?.ok_or(FIELDS)?),
                    (integer(m, 5)?.ok_or(FIELDS)?, integer(m, 7)?.ok_or(FIELDS)?),
                ))
            })
            .transpose()?;
        loc.with_binary_region(offset, length, lines)
            .map_err(|_| FIELDS)
    }

    fn datetime(&self, m: &Message<'_>) -> Result<DateTimeValue, Error> {
        let read = |id| integer(m, id)?.ok_or(FIELDS);
        let date = if field(m, 1).is_some() {
            Some([read(1)?, read(2)?, read(3)?])
        } else {
            None
        };
        let time = if field(m, 4).is_some() {
            Some([read(4)?, read(5)?, read(6)?, read(7)?, read(8)?, read(9)?])
        } else {
            None
        };
        if date.is_none() && time.is_none() {
            return Err(FIELDS);
        }
        DateTimeValue::from_parts(date, time).map_err(|_| FIELDS)
    }

    fn plain(&mut self, message: &Message<'_>) -> Result<Type, Error> {
        match self.ty(message)? {
            DecodedType::Plain(ty) => Ok(ty),
            _ => Err(FIELDS),
        }
    }

    fn ty(&mut self, m: &Message<'_>) -> Result<DecodedType, Error> {
        use Type::*;
        self.poll()?;
        let decoded = match m.id {
            101 => return self.types.get(integer(m, 1)?.ok_or(FIELDS)?),
            114 => {
                let mut datatype = None;
                let mut positional = Vec::new();
                for (id, field) in &m.fields {
                    match id {
                        2 => datatype = Some(self.plain(nested(field)?)?),
                        3 => positional = fields(self.plain(nested(field)?)?)?,
                        _ => {}
                    }
                }
                let (datatype, parameters) = match datatype.ok_or(FIELDS)? {
                    Named(name) => (name, Vec::new()),
                    Applied(name, args) => (name, args.into_owned()),
                    _ => return Err(FIELDS),
                };
                let name = text(m, 1)?.ok_or(FIELDS)?;
                let fields = positional
                    .into_iter()
                    .map(|ty| match ty {
                        Label(inner, name) => (inner.into_owned(), name.into()),
                        ty => (ty, String::new()),
                    })
                    .collect::<Vec<_>>();
                let declaration = (self.resolve)(&datatype, name, &fields)
                    .filter(|declaration| declaration.type_parameters == parameters)
                    .unwrap_or_else(|| {
                        Arc::new(Constructor {
                            datatype,
                            declaration_only: true,
                            name: name.into(),
                            fields,
                            type_parameters: parameters,
                            keywords: Vec::new(),
                            common_keywords: 0,
                            environment: 0,
                            source: self.source.clone(),
                        })
                    });
                DecodedType::Constructor(declaration)
            }
            _ => DecodedType::Plain(match m.id {
                102 => Bool,
                103 => Loc,
                104 => DateTime,
                105 => Int,
                106 => Num,
                107 => Rat,
                108 => Real,
                109 => Str,
                110 => Value,
                111 => Void,
                112 => Node,
                113 => {
                    let name = text(m, 1)?.ok_or(FIELDS)?.into();
                    let args =
                        field(m, 2).map_or(Ok(Vec::new()), |f| fields(self.plain(nested(f)?)?))?;
                    if args.is_empty() {
                        Named(name)
                    } else {
                        Applied(name, args.into())
                    }
                }
                115 => {
                    let symbol = self.value(nested(field(m, 1).ok_or(FIELDS)?)?)?;
                    crate::reification::symbol_type(&symbol).map_err(Error::Unsupported)?
                }
                116 => {
                    let labels = names(m, 1)?;
                    let members = if let Some(field) = field(m, 2) {
                        messages(field)?
                            .iter()
                            .map(|m| self.plain(m))
                            .collect::<Result<Vec<_>, _>>()?
                    } else {
                        Vec::new()
                    };
                    if labels.is_empty() {
                        Tuple(members.into())
                    } else if labels.len() == members.len() {
                        Tuple(
                            labels
                                .iter()
                                .zip(members)
                                .map(|(label, ty)| Label(Shared::from(ty), (*label).into()))
                                .collect(),
                        )
                    } else {
                        return Err(FIELDS);
                    }
                }
                117 | 119 => {
                    let element = Shared::from(self.plain(nested(field(m, 1).ok_or(FIELDS)?)?)?);
                    if m.id == 117 {
                        List(element)
                    } else {
                        Set(element)
                    }
                }
                118 => {
                    let mut types = [None, None];
                    for (id, field) in &m.fields {
                        if *id == 1 || *id == 2 {
                            types[*id as usize - 1] = Some(self.plain(nested(field)?)?);
                        }
                    }
                    let mut member = |id: usize| -> Result<Shared<Type>, Error> {
                        let ty = types[id].take().ok_or(FIELDS)?;
                        Ok(Shared::from(match text(m, id as u32 + 3)? {
                            Some(label) => Label(Shared::from(ty), label.into()),
                            None => ty,
                        }))
                    };
                    Map(member(0)?, member(1)?)
                }
                120 => Parameter(
                    text(m, 1)?.ok_or(FIELDS)?.into(),
                    Shared::from(self.plain(nested(field(m, 2).ok_or(FIELDS)?)?)?),
                ),
                121 => {
                    let mut aliased = None;
                    for (id, field) in &m.fields {
                        match id {
                            2 => aliased = Some(self.plain(nested(field)?)?),
                            3 => {
                                self.plain(nested(field)?)?;
                            }
                            _ => {}
                        }
                    }
                    aliased.ok_or(FIELDS)?
                }
                _ => return Err(Error::Unsupported("Unsupported Vallang type kind.")),
            }),
        };
        if field(m, SHARED).is_some() {
            self.types.push(&decoded);
        }
        Ok(decoded)
    }
}
