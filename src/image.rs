//! The declarations of a standalone program in a compact binary form.
//!
//! The compiler loads the modules and writes the result: scopes, functions, data types,
//! aliases, imports, and grammars. The program reads it at its start and has no code that
//! loads modules. The form is private to one build, because the compiler and the program
//! come from the same source. Each type writes its fields in order. Equal shared payloads and
//! equal texts occur once.
#![allow(dead_code)] // The compiler writes an image, and only a program reads it.
use crate::command::*;
use crate::grammar_values::SyntaxType;
use crate::name::{Ident, Name};
use crate::shared::Shared;
use crate::standard_native::NativeBinding;
use crate::value::{Constructor, Value};
use crate::{Source, Span};
use std::any::{Any, TypeId};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

pub(crate) trait Stored: Sized {
    fn write(&self, w: &mut Writer);
    fn read(r: &mut Reader) -> Self;
}

#[derive(Default)]
pub(crate) struct Writer {
    pub data: Vec<u8>,
    /// The data with the position of each text and payload in place of its first content.
    /// Equal payloads have equal keys.
    key: Vec<u8>,
    /// The start of the last span in the data.
    start: usize,
    syntaxes: HashMap<u128, usize>,
    texts: HashMap<String, usize>,
    addresses: HashMap<*const (), usize>,
    payloads: HashMap<(TypeId, Vec<u8>), usize>,
    /// The names of each table with the keys of their values.
    tables: Vec<Box<dyn Any>>,
    /// The generated code contains these as a table.
    pub natives: Vec<NativeBinding>,
    /// The position in the table of compiled modules, and the text, for each source name.
    pub sources: HashMap<String, (usize, String)>,
    written: Vec<String>,
}
/// Compare the content of two values.
pub(crate) fn equal<T: Stored>(a: &T, b: &T) -> bool {
    let content = |value: &T| {
        let mut writer = Writer::default();
        value.write(&mut writer);
        writer.data
    };
    content(a) == content(b)
}
/// Append a number.
fn put(data: &mut Vec<u8>, mut n: usize) {
    while n >= 0x80 {
        data.push(n as u8 | 0x80);
        n >>= 7;
    }
    data.push(n as u8);
}
impl Writer {
    pub fn number(&mut self, n: usize) {
        put(&mut self.data, n);
        put(&mut self.key, n);
    }
    fn bytes(&mut self, bytes: &[u8]) {
        self.data.extend(bytes);
        self.key.extend(bytes);
    }
    pub fn text(&mut self, text: &str) {
        if let Some(at) = self.texts.get(text) {
            return self.number(at + 1);
        }
        let at = self.texts.len();
        self.texts.insert(text.into(), at);
        put(&mut self.data, 0);
        put(&mut self.data, text.len());
        self.data.extend(text.as_bytes());
        put(&mut self.key, at + 1);
    }
    fn payload<T: Stored + 'static>(&mut self, payload: &T) {
        let address = std::ptr::from_ref(payload).cast();
        if let Some(at) = self.addresses.get(&address) {
            return self.number(at + 1);
        }
        let (data, key, start) = (self.data.len(), self.key.len(), self.start);
        put(&mut self.data, 0);
        payload.write(self);
        let content = (TypeId::of::<T>(), self.key.split_off(key));
        let next = self.payloads.len();
        let at = *self.payloads.entry(content).or_insert(next);
        if at != next {
            // An equal payload has the same parts, so this content defines nothing.
            self.data.truncate(data);
            self.start = start;
            put(&mut self.data, at + 1);
        }
        put(&mut self.key, at + 1);
        self.addresses.insert(address, at);
    }
    /// The tables of most modules have almost the same entries. Write the differences from the
    /// most similar earlier table.
    pub fn table<K: Stored + Ord + Clone + 'static, V: Stored>(&mut self, table: &BTreeMap<K, V>) {
        type Keys<K> = BTreeMap<K, Vec<u8>>;
        let tables = std::mem::take(&mut self.tables);
        let earlier = tables.iter().enumerate();
        let earlier = earlier.filter_map(|(at, keys)| Some((at, keys.downcast_ref::<Keys<K>>()?)));
        let base = earlier.min_by_key(|(_, keys)| {
            let common = table.keys().filter(|name| keys.contains_key(name)).count();
            table.len() + keys.len() - 2 * common
        });
        self.number(base.map_or(0, |(at, _)| at + 1));
        let mut keys = base.map_or_else(Keys::new, |(_, keys)| keys.clone());
        for name in keys.keys().filter(|name| !table.contains_key(name)) {
            self.number(1);
            name.write(self);
        }
        keys.retain(|name, _| table.contains_key(name));
        for (name, value) in table {
            let (data, key, start) = (self.data.len(), self.key.len(), self.start);
            self.number(2);
            name.write(self);
            let at = self.key.len();
            value.write(self);
            let value = self.key[at..].to_vec();
            if keys.get(name) == Some(&value) {
                self.data.truncate(data);
                self.key.truncate(key);
                self.start = start;
            } else {
                keys.insert(name.clone(), value);
            }
        }
        self.number(0);
        self.tables = tables;
        self.tables.push(Box::new(keys));
    }
}

pub(crate) struct Reader {
    data: &'static [u8],
    /// The start of the last span.
    start: usize,
    /// Each text, and its entry in the table of names after the first use as a name.
    texts: Vec<(&'static str, Option<Ident>)>,
    payloads: Vec<Box<dyn Any>>,
    tables: Vec<Box<dyn Any>>,
    /// The name, the compiled module, and the text of each source.
    sources: Vec<(&'static str, Option<usize>, String)>,
    natives: &'static [NativeBinding],
}
impl Reader {
    pub fn new(data: &'static [u8], natives: &'static [NativeBinding]) -> Self {
        Self {
            data,
            start: 0,
            texts: Vec::new(),
            payloads: Vec::new(),
            tables: Vec::new(),
            sources: Vec::new(),
            natives,
        }
    }
    fn bytes(&mut self, count: usize) -> &'static [u8] {
        let (bytes, rest) = self.data.split_at(count);
        self.data = rest;
        bytes
    }
    pub fn number(&mut self) -> usize {
        let mut n = 0;
        let mut shift = 0;
        loop {
            let byte = self.bytes(1)[0];
            n |= usize::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return n;
            }
            shift += 7;
        }
    }
    /// The position of a text.
    fn text_position(&mut self) -> usize {
        match self.number() {
            0 => {
                let length = self.number();
                let text = std::str::from_utf8(self.bytes(length)).expect("The image is valid.");
                self.texts.push((text, None));
                self.texts.len() - 1
            }
            at => at - 1,
        }
    }
    pub fn text(&mut self) -> &'static str {
        let at = self.text_position();
        self.texts[at].0
    }
    fn name(&mut self) -> Ident {
        let at = self.text_position();
        let (text, name) = &mut self.texts[at];
        *name.get_or_insert_with(|| (*text).into())
    }
    fn payload<T: Stored, P: From<T> + Clone + 'static>(&mut self) -> P {
        match self.number() {
            0 => {
                let payload = P::from(T::read(self));
                self.payloads.push(Box::new(payload.clone()));
                payload
            }
            at => {
                let payload = self.payloads[at - 1].downcast_ref::<P>();
                payload.expect("The image is valid.").clone()
            }
        }
    }
}

impl Reader {
    pub fn table<K: Stored + Ord + Clone + 'static, V: Stored + Clone + 'static>(
        &mut self,
    ) -> Shared<BTreeMap<K, V>> {
        let mut table = match self.number() {
            0 => Shared::default(),
            at => {
                let table = self.tables[at - 1].downcast_ref::<Shared<BTreeMap<K, V>>>();
                table.expect("The image is valid.").clone()
            }
        };
        loop {
            match self.number() {
                0 => break,
                1 => {
                    let name = K::read(self);
                    table.remove(&name);
                }
                _ => {
                    let name = K::read(self);
                    let value = V::read(self);
                    table.insert(name, value);
                }
            }
        }
        self.tables.push(Box::new(table.clone()));
        table
    }
}

/// Store all fields of a structure.
macro_rules! record {
    ($ty:ty { $($field:tt),* $(,)? }) => {
        impl crate::image::Stored for $ty {
            fn write(&self, w: &mut crate::image::Writer) {
                $(crate::image::Stored::write(&self.$field, w);)*
            }
            fn read(r: &mut crate::image::Reader) -> Self {
                Self { $($field: crate::image::Stored::read(r)),* }
            }
        }
    };
}
/// Store the variants of an enumeration that a program can contain.
macro_rules! variants {
    ($ty:ty { $($tag:literal $name:ident
        $(($($item:ident),*))? $({$($field:ident),*})?),* $(,)? }) => {
        impl crate::image::Stored for $ty {
            fn write(&self, w: &mut crate::image::Writer) {
                #[allow(unreachable_patterns)]
                match self {
                    $(Self::$name $(($($item),*))? $({$($field),*})? => {
                        w.number($tag);
                        $($(crate::image::Stored::write($item, w);)*)?
                        $($(crate::image::Stored::write($field, w);)*)?
                    })*
                    other => panic!("A program cannot store {other:?}."),
                }
            }
            fn read(r: &mut crate::image::Reader) -> Self {
                match r.number() {
                    $($tag => {
                        $($(let $item = crate::image::Stored::read(r);)*)?
                        $($(let $field = crate::image::Stored::read(r);)*)?
                        Self::$name $(($($item),*))? $({$($field),*})?
                    })*
                    _ => unreachable!("The image is valid."),
                }
            }
        }
    };
}
pub(crate) use {record, variants};

impl Stored for usize {
    fn write(&self, w: &mut Writer) {
        w.number(*self);
    }
    fn read(r: &mut Reader) -> Self {
        r.number()
    }
}
impl Stored for bool {
    fn write(&self, w: &mut Writer) {
        w.number((*self).into());
    }
    fn read(r: &mut Reader) -> Self {
        r.number() == 1
    }
}
impl Stored for char {
    fn write(&self, w: &mut Writer) {
        w.number(u32::from(*self) as usize);
    }
    fn read(r: &mut Reader) -> Self {
        char::from_u32(r.number() as u32).expect("The image is valid.")
    }
}
impl Stored for u128 {
    fn write(&self, w: &mut Writer) {
        w.bytes(&self.to_le_bytes());
    }
    fn read(r: &mut Reader) -> Self {
        Self::from_le_bytes(r.bytes(16).try_into().unwrap())
    }
}
impl Stored for i128 {
    fn write(&self, w: &mut Writer) {
        w.bytes(&self.to_le_bytes());
    }
    fn read(r: &mut Reader) -> Self {
        Self::from_le_bytes(r.bytes(16).try_into().unwrap())
    }
}
macro_rules! texts {
    ($($ty:ty),*) => {
        $(impl Stored for $ty {
            fn write(&self, w: &mut Writer) {
                w.text(self);
            }
            fn read(r: &mut Reader) -> Self {
                r.text().into()
            }
        })*
    };
}
texts!(String, &'static str);
macro_rules! names {
    ($($ty:ty),*) => {
        $(impl Stored for $ty {
            fn write(&self, w: &mut Writer) {
                w.text(self);
            }
            fn read(r: &mut Reader) -> Self {
                r.name().into()
            }
        })*
    };
}
names!(Name, Ident);
impl<T: Stored> Stored for Option<T> {
    fn write(&self, w: &mut Writer) {
        w.number(self.is_some().into());
        if let Some(value) = self {
            value.write(w);
        }
    }
    fn read(r: &mut Reader) -> Self {
        (r.number() == 1).then(|| T::read(r))
    }
}
impl<T: Stored> Stored for Box<T> {
    fn write(&self, w: &mut Writer) {
        (**self).write(w);
    }
    fn read(r: &mut Reader) -> Self {
        Self::new(T::read(r))
    }
}
impl<T: Stored + 'static> Stored for Shared<T> {
    fn write(&self, w: &mut Writer) {
        w.payload(&**self);
    }
    fn read(r: &mut Reader) -> Self {
        r.payload::<T, Self>()
    }
}
impl<T: Stored + 'static> Stored for Arc<T> {
    fn write(&self, w: &mut Writer) {
        w.payload(&**self);
    }
    fn read(r: &mut Reader) -> Self {
        r.payload::<T, Self>()
    }
}
impl<T: Stored> Stored for Vec<T> {
    fn write(&self, w: &mut Writer) {
        w.number(self.len());
        self.iter().for_each(|item| item.write(w));
    }
    fn read(r: &mut Reader) -> Self {
        (0..r.number()).map(|_| T::read(r)).collect()
    }
}
impl<T: Stored + Ord> Stored for BTreeSet<T> {
    fn write(&self, w: &mut Writer) {
        w.number(self.len());
        self.iter().for_each(|item| item.write(w));
    }
    fn read(r: &mut Reader) -> Self {
        (0..r.number()).map(|_| T::read(r)).collect()
    }
}
impl<K: Stored + Ord, V: Stored> Stored for BTreeMap<K, V> {
    fn write(&self, w: &mut Writer) {
        w.number(self.len());
        for (key, value) in self {
            key.write(w);
            value.write(w);
        }
    }
    fn read(r: &mut Reader) -> Self {
        (0..r.number()).map(|_| Stored::read(r)).collect()
    }
}
impl<V: Stored> Stored for crate::name_map::NameMap<V> {
    fn write(&self, w: &mut Writer) {
        let items = self.iter();
        w.number(items.len());
        for (name, value) in items {
            name.write(w);
            value.write(w);
        }
    }
    fn read(r: &mut Reader) -> Self {
        (0..r.number()).map(|_| Stored::read(r)).collect()
    }
}
impl<T: Stored> Stored for crate::entries::Indexed<T> {
    fn write(&self, w: &mut Writer) {
        (**self).write(w);
    }
    fn read(r: &mut Reader) -> Self {
        Vec::read(r).into()
    }
}
impl<A: Stored, B: Stored> Stored for (A, B) {
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
        self.1.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        (A::read(r), B::read(r))
    }
}

impl Stored for Span {
    /// The start is relative to the last span, and the end is relative to the start. Most
    /// numbers are then small.
    fn write(&self, w: &mut Writer) {
        let distance = self.start as isize - w.start as isize;
        put(
            &mut w.data,
            (distance << 1 ^ distance >> (isize::BITS - 1)) as usize,
        );
        put(&mut w.data, self.end - self.start);
        put(&mut w.key, self.start);
        put(&mut w.key, self.end);
        w.start = self.start;
    }
    fn read(r: &mut Reader) -> Self {
        let distance = r.number();
        let distance = (distance >> 1) as isize ^ -((distance & 1) as isize);
        let start = r.start.wrapping_add_signed(distance);
        r.start = start;
        Self {
            start,
            end: start + r.number(),
        }
    }
}
impl Stored for Source {
    /// The spaces between the declarations are only a number.
    fn write(&self, w: &mut Writer) {
        if let Some(at) = w.written.iter().position(|name| name == self.name()) {
            return w.number(at + 1);
        }
        let key = w.key.len();
        w.number(0);
        w.written.push(self.name().into());
        let at = w.written.len();
        w.text(self.name());
        let known = w.sources.get(self.name()).cloned();
        let (module, text) = match known {
            Some((module, text)) => (Some(module), text),
            None => (None, self.text().to_owned()),
        };
        module.write(w);
        let mut rest = &*text;
        while !rest.is_empty() {
            let trimmed = rest.trim_start_matches(' ');
            let spaces = rest.len() - trimmed.len();
            let end = trimmed.find("    ").unwrap_or(trimmed.len());
            w.number(spaces + 1);
            w.number(end);
            w.bytes(&trimmed.as_bytes()[..end]);
            rest = &trimmed[end..];
        }
        w.number(0);
        w.key.truncate(key);
        put(&mut w.key, at);
    }
    fn read(r: &mut Reader) -> Self {
        let mut at = r.number();
        if at == 0 {
            let name = r.text();
            let module = Stored::read(r);
            let mut text = String::new();
            loop {
                let spaces = r.number();
                if spaces == 0 {
                    break;
                }
                text.extend(std::iter::repeat_n(' ', spaces - 1));
                let length = r.number();
                text += std::str::from_utf8(r.bytes(length)).expect("The image is valid.");
            }
            r.sources.push((name, module, text));
            at = r.sources.len();
        }
        let (name, module, text) = &r.sources[at - 1];
        let source = Self::new(*name, text.clone());
        let _ = source
            .compiled
            .set(module.map(crate::session::compiled::module));
        source
    }
}
impl Stored for NativeBinding {
    fn write(&self, w: &mut Writer) {
        let known = w.natives.iter().position(|native| native == self);
        let at = known.unwrap_or_else(|| {
            w.natives.push(*self);
            w.natives.len() - 1
        });
        w.number(at);
    }
    fn read(r: &mut Reader) -> Self {
        r.natives[r.number()]
    }
}

variants!(Type {
    0 Int, 1 Rat, 2 Real, 3 DateTime, 4 Loc, 5 Num, 6 Bool, 7 Str, 8 Void, 9 Value, 10 Node,
    11 List(a), 12 Set(a), 13 Map(a, b), 14 Tuple(a), 15 Function(a, b), 16 Named(a),
    17 Syntax(a), 18 Parameter(a, b), 19 Applied(a, b), 20 Overloaded(a), 21 Label(a, b),
});
variants!(SyntaxType {
    0 Sort(a), 1 Parameter(a), 2 Parameterized(a, b, c), 3 Lex(a), 4 Keywords(a), 5 Layouts(a),
    6 Start(a), 7 Iter(a, b), 8 Separated(a, b, c), 9 Literal(a), 10 Optional(a),
    11 Alternative(a), 12 Sequence(a), 13 CharClass(a), 14 Empty,
});
impl Stored for Pattern {
    fn write(&self, w: &mut Writer) {
        self.span.write(w);
        self.kind.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        Self {
            span: Stored::read(r),
            kind: Stored::read(r),
            resolution: Default::default(),
        }
    }
}
variants!(PatternKind {
    0 Wildcard, 1 Name(a), 2 Typed(a, b), 3 Guarded(a, b), 4 Literal(a), 5 Regex(a),
    6 Tuple(a), 7 List(a), 8 Set(a), 9 Map(a), 10 Splice(a), 11 Constructor(a, b, c),
    12 Node(a, b, c), 13 Becomes(a, b, c), 14 Concrete(a, b), 15 Descendant(a), 16 Anti(a),
});
variants!(ConcretePart { 0 Text(a), 1 Hole(a, b, c) });
impl<A: Stored, B: Stored, C: Stored> Stored for (A, B, C) {
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
        self.1.write(w);
        self.2.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        (A::read(r), B::read(r), C::read(r))
    }
}
record!(Expr { span, kind });
/// An expression that is not in the image. A program does not evaluate it.
fn compiled_part() -> ExprKind {
    ExprKind::Statement(Box::new(compiled_statement(Span { start: 0, end: 0 })))
}
fn compiled_statement(span: Span) -> Stmt {
    Stmt {
        kind: StmtKind::Empty,
        span,
    }
}
impl Stored for ExprKind {
    /// The runtime reads constants, names, and the static parts of some expressions. All
    /// other expressions are compiled code.
    fn write(&self, w: &mut Writer) {
        macro_rules! put {
            ($tag:literal $($part:expr),*) => {{
                w.number($tag);
                $($part.write(w);)*
            }};
        }
        match self {
            Self::DateTime(a) => put!(1 a),
            Self::Integer(a) => put!(2 a),
            Self::Real(a) => put!(3 a),
            Self::Rational(a) => put!(4 a),
            Self::Boolean(a) => put!(5 a),
            Self::String(a) => put!(6 a),
            Self::Name(a) => put!(7 a),
            Self::Reify(a) => put!(8 a),
            Self::InlineParse(a, b) => put!(9 a, b.span),
            Self::Concrete(a, b, c) => put!(10 a, b, c),
            Self::Unary(a, b) => put!(11 a, b),
            Self::Call(a, b) => put!(12 a, b),
            Self::List(a) => put!(13 a),
            Self::Set(a) => put!(14 a),
            Self::Map(a) => put!(15 a),
            Self::Tuple(a) => put!(16 a),
            Self::Project(a, b) => put!(17 a.span, b),
            Self::Visit {
                label,
                strategy,
                subject,
                cases,
            } => put!(18 label, strategy, subject.span, cases),
            // The expressions in a location or in a string are compiled code.
            Self::Location(parts) => {
                let texts: Vec<_> = parts
                    .iter()
                    .filter_map(|part| match part {
                        LocationPart::Text(text) => Some(text.clone()),
                        LocationPart::Expression(_) => None,
                    })
                    .collect();
                put!(19 texts)
            }
            Self::Interpolated(parts) => {
                // An error in a pattern has the position of the last text.
                let last = match parts.last() {
                    Some(StringPart::Text { span, .. }) => Some(*span),
                    _ => None,
                };
                put!(20 last)
            }
            Self::Lambda {
                syntax,
                result,
                parameters,
                keywords,
                guard,
                is_default,
                body,
            } => {
                w.number(21);
                // The function of the module `Content` has no text.
                syntax.write(body.span.end > 0, w);
                result.write(w);
                parameters.write(w);
                keywords.write(w);
                write_guard(guard, w);
                is_default.write(w);
                body.span.write(w);
            }
            _ => w.number(0),
        }
    }
    fn read(r: &mut Reader) -> Self {
        /// Compiled code has the value of this operand. An error can have its position.
        fn operand(r: &mut Reader) -> Box<Expr> {
            Box::new(Expr {
                kind: compiled_part(),
                span: Stored::read(r),
            })
        }
        match r.number() {
            0 => compiled_part(),
            1 => Self::DateTime(Stored::read(r)),
            2 => Self::Integer(Stored::read(r)),
            3 => Self::Real(Stored::read(r)),
            4 => Self::Rational(Stored::read(r)),
            5 => Self::Boolean(Stored::read(r)),
            6 => Self::String(Stored::read(r)),
            7 => Self::Name(Stored::read(r)),
            8 => Self::Reify(Stored::read(r)),
            9 => Self::InlineParse(Stored::read(r), operand(r)),
            10 => Self::Concrete(Stored::read(r), Stored::read(r), Stored::read(r)),
            11 => Self::Unary(Stored::read(r), Stored::read(r)),
            12 => Self::Call(Stored::read(r), Stored::read(r)),
            13 => Self::List(Stored::read(r)),
            14 => Self::Set(Stored::read(r)),
            15 => Self::Map(Stored::read(r)),
            16 => Self::Tuple(Stored::read(r)),
            17 => Self::Project(operand(r), Stored::read(r)),
            18 => Self::Visit {
                label: Stored::read(r),
                strategy: Stored::read(r),
                subject: operand(r),
                cases: Stored::read(r),
            },
            19 => {
                let parts = Vec::read(r).into_iter().map(LocationPart::Text);
                Self::Location(parts.collect())
            }
            20 => {
                let last = Option::read(r).map(|span| StringPart::Text {
                    value: String::new(),
                    indent: String::new(),
                    kind: StringTextKind::Post,
                    span,
                });
                Self::Interpolated(last.into_iter().collect())
            }
            21 => Self::Lambda {
                syntax: SyntaxHash::read(r),
                result: Stored::read(r),
                parameters: Stored::read(r),
                keywords: Stored::read(r),
                guard: read_guard(r),
                is_default: Stored::read(r),
                body: compiled_statement(Stored::read(r)).into(),
            },
            _ => unreachable!("The image is valid."),
        }
    }
}
variants!(CallArgument { 0 Positional(a), 1 Keyword(a, b) });
variants!(FieldSelector { 0 Index(a), 1 Name(a) });
variants!(VisitStrategy {
    0 Default, 1 BottomUp, 2 TopDown, 3 BottomUpBreak, 4 TopDownBreak, 5 Innermost, 6 Outermost,
});
/// The runtime reads only the presence of a condition.
pub(crate) fn write_guard(guard: &[Clause], w: &mut Writer) {
    w.number(usize::from(!guard.is_empty()));
}
pub(crate) fn read_guard(r: &mut Reader) -> Vec<Clause> {
    let span = Span { start: 0, end: 0 };
    let kind = compiled_part;
    (0..r.number())
        .map(|_| Clause::Filter(Expr { kind: kind(), span }))
        .collect()
}
impl Stored for VisitCase {
    fn write(&self, w: &mut Writer) {
        self.pattern.write(w);
        write_guard(&self.guard, w);
        self.span.write(w);
        matches!(self.body, VisitCaseBody::Rewrite(_)).write(w);
    }
    fn read(r: &mut Reader) -> Self {
        let pattern = Stored::read(r);
        let guard = read_guard(r);
        let span = Stored::read(r);
        let kind = compiled_part();
        Self {
            pattern,
            guard,
            span,
            body: if bool::read(r) {
                VisitCaseBody::Rewrite(Expr { kind, span })
            } else {
                VisitCaseBody::Action(Vec::new())
            },
        }
    }
}
record!(Parameter {
    span,
    pattern,
    varargs
});
record!(KeywordParameter {
    span,
    ty,
    name,
    default
});
record!(PropertyTags {
    is_test,
    tries,
    max_depth,
    max_width,
    expected
});
impl Stored for FunctionBody {
    fn write(&self, w: &mut Writer) {
        match self {
            // Only a nested function still has its memo tag.
            Self::Memoized {
                configuration,
                body,
            } => {
                w.number(4);
                configuration.write(w);
                body.write(w);
            }
            Self::Expression(value) => {
                w.number(0);
                value.write(w);
            }
            Self::Block(statement) => {
                w.number(1);
                statement.span.write(w);
            }
            Self::Constructor(constructor) => {
                w.number(2);
                constructor.write(w);
            }
            Self::Native { binding, span } => {
                w.number(3);
                binding.write(w);
                span.write(w);
            }
        }
    }
    fn read(r: &mut Reader) -> Self {
        match r.number() {
            0 => Self::Expression(Stored::read(r)),
            1 => Self::Block(compiled_statement(Stored::read(r)).into()),
            2 => Self::Constructor(Stored::read(r)),
            3 => Self::Native {
                binding: Stored::read(r),
                span: Stored::read(r),
            },
            _ => Self::Memoized {
                configuration: Stored::read(r),
                body: Stored::read(r),
            },
        }
    }
}
/// The runtime executes only declarations. The initial value of a variable and the body of
/// a function are compiled code.
impl Stored for Stmt {
    fn write(&self, w: &mut Writer) {
        match &self.kind {
            StmtKind::Declare(ty, variables) => {
                w.number(0);
                ty.write(w);
                variables.write(w);
            }
            StmtKind::Function {
                syntax,
                result,
                name,
                parameters,
                keywords,
                guard,
                is_default,
                body,
                is_test,
            } => {
                w.number(1);
                syntax.write(true, w);
                result.write(w);
                name.write(w);
                parameters.write(w);
                keywords.write(w);
                write_guard(guard, w);
                is_default.write(w);
                body.write(w);
                is_test.write(w);
            }
            other => panic!("A program cannot store {other:?}."),
        }
        self.span.write(w);
    }
    fn read(r: &mut Reader) -> Self {
        let kind = match r.number() {
            0 => StmtKind::Declare(Stored::read(r), Stored::read(r)),
            _ => StmtKind::Function {
                syntax: SyntaxHash::read(r),
                result: Stored::read(r),
                name: Stored::read(r),
                parameters: Stored::read(r),
                keywords: Stored::read(r),
                guard: read_guard(r),
                is_default: Stored::read(r),
                body: Stored::read(r),
                is_test: Stored::read(r),
            },
        };
        Self {
            kind,
            span: Stored::read(r),
        }
    }
}
record!(Assignable { span, kind });
variants!(AssignableKind {
    0 Name(a), 1 Index(a, b), 2 Field(a, b), 3 Tuple(a), 4 Constructor(a, b),
    5 Slice { target, start, second, end }, 6 Default(a, b),
});

record!(Constructor {
    datatype,
    declaration_only,
    name,
    type_parameters,
    fields,
    keywords,
    common_keywords,
    environment,
    source
});
impl Stored for crate::integer::Integer {
    fn write(&self, w: &mut Writer) {
        w.text(&self.to_string());
    }
    fn read(r: &mut Reader) -> Self {
        crate::session::parse_integer(r.text())
    }
}
variants!(Value {
    0 Integer(a), 1 Boolean(a), 2 String(a), 3 List(a), 4 Set(a), 5 Map(a), 6 Tuple(a),
    7 Node { name, children, keywords },
    8 Data { datatype, constructor, fields, arguments, keywords, declaration },
    9 Function(a), 10 Builtin(a), 11 Constructor(a), 12 Uninitialized, 13 Void,
});
impl Stored for crate::keywords::Keywords {
    fn write(&self, w: &mut Writer) {
        w.number(self.len());
        for (name, value) in self {
            w.text(name);
            value.write(w);
        }
    }
    fn read(r: &mut Reader) -> Self {
        (0..r.number()).map(|_| Stored::read(r)).collect()
    }
}
impl Stored for crate::value::TypeArguments {
    fn write(&self, w: &mut Writer) {
        (**self).write(w);
    }
    fn read(r: &mut Reader) -> Self {
        Vec::read(r).into()
    }
}
impl SyntaxHash {
    /// `declared`: a module declares the function. Only the image contains its syntax, so a
    /// number replaces the hash. The runtime also makes the hashes of its own functions.
    pub fn write(self, declared: bool, w: &mut Writer) {
        if declared {
            let next = w.syntaxes.len() + 1;
            let number = *w.syntaxes.entry(self.0).or_insert(next);
            w.number(number);
        } else {
            w.number(0);
            w.bytes(&self.0.to_le_bytes());
        }
    }
    pub fn read(r: &mut Reader) -> Self {
        Self(match r.number() {
            0 => u128::read(r),
            number => number as u128,
        })
    }
}
record!(crate::fields::ConstructorFields {
    common_keywords,
    positional,
    keywords
});
record!(crate::fields::Datatype {
    native_origin,
    order,
    overloads,
    common_keywords,
    reification_incomplete,
    parameters,
    constructors
});
