//! Pure type values. See docs/tasks/REIFICATION_VALUES.md for reference sources.

use crate::shared::Shared;
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    command::Type,
    fields::{ConstructorFields, Datatypes},
    value::Value,
};

const UNSUPPORTED: &str = "This type symbol is not supported.";
const INVALID: &str = "The type value has invalid fields.";

fn data(datatype: &'static str, constructor: &'static str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: crate::name::Name::fixed(datatype),
        constructor: crate::name::Name::fixed(constructor),
        arguments: Default::default(),
        fields: fields.into(),
        keywords: BTreeMap::new().into(),
        declaration: None,
    }
}
fn symbol(constructor: &'static str, fields: Vec<Value>) -> Value {
    data("Symbol", constructor, fields)
}
fn label(name: &str, value: Value) -> Value {
    symbol("label", vec![Value::String(name.into()), value])
}
fn type_value(ty: Type, symbol: Value, definitions: Value) -> Value {
    let mut value = data("type", "type", vec![symbol, definitions]);
    let Value::Data { arguments, .. } = &mut value else {
        unreachable!()
    };
    arguments.push(ty);
    value
}

/// Resolve aliases before this call. The function does not access a session.
pub(crate) fn reify(
    ty: &Type,
    datatypes: &Datatypes,
    interrupt: &dyn Fn() -> bool,
) -> Result<Value, &'static str> {
    let mut builder = Builder {
        datatypes,
        interrupt,
        visited: BTreeSet::new(),
        definitions: vec![],
        collect_definitions: true,
    };
    let symbol = builder.symbol(ty)?;
    Ok(type_value(
        symbol_type(&symbol)?,
        symbol,
        Value::Map(builder.definitions.into()),
    ))
}

/// Encode a dynamic type without collecting ADT definitions. Reference: Type.typeOf.
pub(crate) fn type_symbol(ty: &Type, interrupt: &dyn Fn() -> bool) -> Result<Value, &'static str> {
    let datatypes = Datatypes::new();
    Builder {
        datatypes: &datatypes,
        interrupt,
        visited: BTreeSet::new(),
        definitions: vec![],
        collect_definitions: false,
    }
    .symbol(ty)
}

struct Builder<'a> {
    datatypes: &'a Datatypes,
    interrupt: &'a dyn Fn() -> bool,
    visited: BTreeSet<String>,
    definitions: Vec<(Value, Value)>,
    collect_definitions: bool,
}
impl Builder<'_> {
    fn symbols(&mut self, types: &[Type]) -> Result<Value, &'static str> {
        types
            .iter()
            .map(|ty| match ty {
                Type::Label(inner, name) => Ok(label(name, self.symbol(inner)?)),
                _ => self.symbol(ty),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|values| Value::List(values.into()))
    }
    fn symbol(&mut self, ty: &Type) -> Result<Value, &'static str> {
        if (self.interrupt)() {
            return Err("Execution was interrupted.");
        }
        use Type::*;
        Ok(match ty {
            Int => symbol("int", vec![]),
            Rat => symbol("rat", vec![]),
            Real => symbol("real", vec![]),
            DateTime => symbol("datetime", vec![]),
            Loc => symbol("loc", vec![]),
            Num => symbol("num", vec![]),
            Bool => symbol("bool", vec![]),
            Str => symbol("str", vec![]),
            Void => symbol("void", vec![]),
            Value => symbol("value", vec![]),
            Node => symbol("node", vec![]),
            List(t) => symbol("list", vec![self.symbol(t)?]),
            Set(t) => symbol("set", vec![self.symbol(t)?]),
            // BasicType.Map uses mapTypeFromTuple: a void field makes the field tuple
            // void, and the map type becomes map[void,void].
            Map(k, v) if matches!(k.unlabel(), Void) || matches!(v.unlabel(), Void) => {
                symbol("map", vec![symbol("void", vec![]), symbol("void", vec![])])
            }
            Map(k, v) => {
                let (key, value) = match (k.as_ref(), v.as_ref()) {
                    (Label(key, key_name), Label(value, value_name)) => (
                        label(key_name, self.symbol(key)?),
                        label(value_name, self.symbol(value)?),
                    ),
                    _ => (self.symbol(k)?, self.symbol(v)?),
                };
                symbol("map", vec![key, value])
            }
            Tuple(ts) => {
                let types = tuple_type(ts.to_vec());
                match types {
                    Type::Void => symbol("void", vec![]),
                    Type::Tuple(ts) => symbol("tuple", vec![self.symbols(&ts)?]),
                    _ => unreachable!(),
                }
            }
            Function(result, parameters) => {
                let Type::Tuple(parameters) = tuple_type(parameters.to_vec()) else {
                    return Err(INVALID);
                };
                symbol(
                    "func",
                    vec![
                        self.symbol(result)?,
                        self.symbols(&parameters)?,
                        crate::value::Value::List(vec![].into()),
                    ],
                )
            }
            Parameter(name, bound) => symbol(
                "parameter",
                vec![
                    crate::value::Value::String(name.clone()),
                    self.symbol(bound)?,
                ],
            ),
            Label(ty, _) => self.symbol(ty)?,
            Applied(name, args) if name == "type" => {
                let [arg] = args.as_slice() else {
                    return Err(INVALID);
                };
                symbol("reified", vec![self.symbol(arg)?])
            }
            Syntax(symbol) => symbol.symbol(),
            Named(name) => self.adt(name, &[])?,
            Applied(name, args) => self.adt(name, args)?,
            // Type::Overloaded does not retain the reference default alternatives.
            Overloaded(_) => return Err(UNSUPPORTED),
        })
    }
    fn adt(&mut self, name: &str, arguments: &[Type]) -> Result<Value, &'static str> {
        let result = symbol(
            "adt",
            vec![Value::String(name.into()), self.symbols(arguments)?],
        );
        if !self.collect_definitions {
            return Ok(result);
        }
        let declaration = self
            .datatypes
            .get(name)
            .ok_or("The datatype is not declared. Resolve aliases before reification.")?;
        if declaration.reification_incomplete {
            return Err("Reification of incomplete datatype definitions is not supported.");
        }
        if declaration.parameters.len() != arguments.len() {
            return Err("The datatype has an incorrect number of type arguments.");
        }
        if !self.visited.insert(name.into()) {
            return Ok(result);
        }
        // The grammar contains the open declaration, not the instantiated fields.
        let declaration = declaration.clone();
        let open = symbol(
            "adt",
            vec![
                Value::String(name.into()),
                self.symbols(&declaration.parameters)?,
            ],
        );
        let mut alternatives = vec![];
        for (constructor, fields) in
            declaration
                .constructors
                .iter()
                .chain(
                    declaration
                        .overloads
                        .iter()
                        .flat_map(|(name, alternatives)| {
                            alternatives.iter().map(move |fields| (name, fields))
                        }),
                )
        {
            let positional = fields
                .positional
                .iter()
                .map(|(ty, name)| {
                    let value = self.symbol(ty)?;
                    Ok(if name.is_empty() {
                        value
                    } else {
                        label(name, value)
                    })
                })
                .collect::<Result<Vec<_>, &'static str>>()?;
            let keywords = keyword_order(fields, &declaration.common_keywords)?
                .into_iter()
                .map(|kw| Ok(label(&kw.name, self.symbol(&kw.ty)?)))
                .collect::<Result<Vec<_>, &'static str>>()?;
            alternatives.push(data(
                "Production",
                "cons",
                vec![
                    label(constructor, open.clone()),
                    Value::List(positional.into()),
                    Value::List(keywords.into()),
                    Value::Set(vec![].into()),
                ],
            ));
        }
        // An ADT without constructors contributes no grammar relation entries.
        if !alternatives.is_empty() {
            self.definitions.push((
                open.clone(),
                data(
                    "Production",
                    "choice",
                    vec![open, Value::Set(alternatives.into())],
                ),
            ));
        }
        Ok(result)
    }
}

/// Reproduce TypeStore.getKeywordParameters and ConstructorType.asProductions.
/// Keep Java HashMap details local to this observable keyword list order.
fn keyword_order<'a>(
    fields: &'a ConstructorFields,
    datatype_common: &'a [crate::command::KeywordParameter],
) -> Result<Vec<&'a crate::command::KeywordParameter>, &'static str> {
    if fields.common_keywords > fields.keywords.len() {
        return Err(INVALID);
    }
    let (common, local) = fields.keywords.split_at(fields.common_keywords);
    let mut result = KeywordBuckets::default();
    // TypeStore copies constructor keywords first, then common ADT keywords.
    let common = if datatype_common.is_empty() {
        common
    } else {
        datatype_common
    };
    for group in [local, common] {
        let mut source = KeywordBuckets::default();
        for keyword in group {
            source.insert(keyword)?;
        }
        result.put_all(source)?;
    }
    // ConstructorType inserts each visited keyword at the front of the list.
    Ok(result.buckets.into_iter().flatten().rev().collect())
}

#[derive(Default)]
struct KeywordBuckets<'a> {
    buckets: Vec<Vec<&'a crate::command::KeywordParameter>>,
    size: usize,
}

fn keyword_hash(name: &str) -> usize {
    let hash = name.encode_utf16().fold(0u32, |hash, ch| {
        hash.wrapping_mul(31).wrapping_add(ch as u32)
    });
    (hash ^ (hash >> 16)) as usize
}

impl<'a> KeywordBuckets<'a> {
    fn resize(&mut self, capacity: usize) {
        let mut buckets = vec![vec![]; capacity];
        for keyword in self.buckets.drain(..).flatten() {
            buckets[keyword_hash(&keyword.name) & (capacity - 1)].push(keyword);
        }
        self.buckets = buckets;
    }

    fn insert(
        &mut self,
        keyword: &'a crate::command::KeywordParameter,
    ) -> Result<(), &'static str> {
        if self.buckets.is_empty() {
            self.resize(16);
        }
        let capacity = self.buckets.len();
        let bucket = &mut self.buckets[keyword_hash(&keyword.name) & (capacity - 1)];
        if let Some(previous) = bucket.iter_mut().find(|old| old.name == keyword.name) {
            *previous = keyword;
            return Ok(());
        }
        bucket.push(keyword);
        if bucket.len() >= 9 {
            // HashMap.treeifyBin grows small tables before it builds a tree.
            // Tree iteration can move a root to the front. Do not approximate it.
            if capacity >= 64 {
                return Err("Reification of constructor keyword hash tree bins is not supported.");
            }
            self.resize(capacity * 2);
        }
        self.size += 1;
        if self.size > self.buckets.len() * 3 / 4 {
            self.resize(self.buckets.len() * 2);
        }
        Ok(())
    }

    fn put_all(&mut self, source: Self) -> Result<(), &'static str> {
        if source.size == 0 {
            return Ok(());
        }
        // OpenJDK 11 HashMap.putMapEntries pre-sizes an empty destination.
        // A copy of twelve entries has 32 buckets, although its source has 16.
        if self.buckets.is_empty() {
            let target = (source.size as f32 / 0.75 + 1.0) as usize;
            self.resize(target.next_power_of_two());
        } else if source.size > self.buckets.len() * 3 / 4 {
            self.resize(self.buckets.len() * 2);
        }
        for keyword in source.buckets.into_iter().flatten() {
            self.insert(keyword)?;
        }
        Ok(())
    }
}

/// Construct a type value without changing a type store or a session.
pub(crate) fn from_parts(symbol: Value, definitions: Value) -> Result<Value, &'static str> {
    let schemas = schemas();
    validate(&symbol, &Type::Named("Symbol".into()), schemas)?;
    validate(
        &definitions,
        &Type::Map(
            Shared::from(Type::Named("Symbol".into())),
            Shared::from(Type::Named("Production".into())),
        ),
        schemas,
    )?;
    let ty = symbol_type(&symbol)?;
    Ok(type_value(ty, symbol, definitions))
}

fn validate(value: &Value, ty: &Type, schemas: &Datatypes) -> Result<(), &'static str> {
    match (value, ty) {
        (_, Type::Value) => Ok(()),
        (Value::String(_), Type::Str) | (Value::Integer(_), Type::Int) => Ok(()),
        (Value::List(xs), Type::List(t)) | (Value::Set(xs), Type::Set(t)) => {
            xs.iter().try_for_each(|x| validate(x, t, schemas))
        }
        (Value::Map(xs), Type::Map(k, v)) => xs.iter().try_for_each(|(a, b)| {
            validate(a, k, schemas)?;
            validate(b, v, schemas)
        }),
        // The `type` constructor checks only the static types Symbol and map[Symbol,Production].
        // Keyword parameters, such as a weight that a program declares on Production, remain.
        (
            Value::Data {
                datatype,
                constructor,
                fields,
                arguments,
                ..
            },
            Type::Named(name),
        ) if datatype == name && arguments.is_empty() => {
            let constructor = schemas
                .get(name.as_str())
                .and_then(|d| d.constructors.get(constructor.as_str()))
                .ok_or(UNSUPPORTED)?;
            if constructor.positional.len() != fields.len() {
                return Err(INVALID);
            }
            fields
                .iter()
                .zip(&constructor.positional)
                .try_for_each(|(value, (ty, _))| validate(value, ty, schemas))
        }
        _ => Err(INVALID),
    }
}

/// Decode supported symbols. This function does not reconstruct declarations.
pub(crate) fn symbol_type(value: &Value) -> Result<Type, &'static str> {
    if let Ok(symbol) = crate::grammar_values::SyntaxType::from_symbol(value) {
        if !matches!(symbol, crate::grammar_values::SyntaxType::Parameter(_)) {
            return Ok(Type::Syntax(symbol.into()));
        }
    }
    let Value::Data {
        datatype,
        constructor,
        fields,
        arguments,
        keywords,
        ..
    } = value
    else {
        return Err(INVALID);
    };
    if datatype != "Symbol" || !arguments.is_empty() || !keywords.is_empty() {
        return Err(INVALID);
    }
    let unary = |xs: &[Value]| -> Result<Type, &'static str> {
        let [x] = xs else { return Err(INVALID) };
        symbol_type(x)
    };
    let types = |value: &Value| -> Result<Vec<Type>, &'static str> {
        let Value::List(xs) = value else {
            return Err(INVALID);
        };
        xs.iter()
            .map(|value| {
                if let Value::Data {
                    datatype,
                    constructor,
                    fields,
                    arguments,
                    keywords,
                    ..
                } = value
                {
                    if datatype == "Symbol"
                        && constructor == "label"
                        && arguments.is_empty()
                        && keywords.is_empty()
                    {
                        let [Value::String(name), inner] = fields.as_slice() else {
                            return Err(INVALID);
                        };
                        return Ok(Type::Label(
                            Shared::from(symbol_type(inner)?),
                            name.clone().into(),
                        ));
                    }
                }
                symbol_type(value)
            })
            .collect()
    };
    Ok(match (constructor.as_str(), fields.as_slice()) {
        ("int", []) => Type::Int,
        ("rat", []) => Type::Rat,
        ("real", []) => Type::Real,
        ("datetime", []) => Type::DateTime,
        ("loc", []) => Type::Loc,
        ("num", []) => Type::Num,
        ("bool", []) => Type::Bool,
        ("str", []) => Type::Str,
        ("void", []) => Type::Void,
        ("value", []) => Type::Value,
        ("node", []) => Type::Node,
        ("label", [Value::String(_), inner]) => symbol_type(inner)?,
        ("list", xs) => Type::List(Shared::from(unary(xs)?)),
        ("set", xs) => Type::Set(Shared::from(unary(xs)?)),
        ("lrel", [xs]) => Type::List(Shared::from(tuple_type(types(xs)?))),
        ("rel", [xs]) => Type::Set(Shared::from(tuple_type(types(xs)?))),
        ("map", [k, v]) => {
            let mut fields = types(&Value::List(vec![k.clone(), v.clone()].into()))?;
            if !fields.iter().all(|field| matches!(field, Type::Label(..))) {
                fields = fields
                    .into_iter()
                    .map(|field| field.unlabel().clone())
                    .collect();
            }
            let value = fields.pop().unwrap();
            let key = fields.pop().unwrap();
            Type::Map(Shared::from(key), Shared::from(value))
        }
        ("tuple", [xs]) => tuple_type(types(xs)?),
        ("reified", xs) => Type::Applied("type".into(), vec![unary(xs)?].into()),
        ("parameter", [Value::String(name), bound]) => {
            Type::Parameter(name.clone().into(), Shared::from(symbol_type(bound)?))
        }
        ("adt", [Value::String(name), parameters]) => {
            // ADT parameters retain void. An empty constructor can bind &T to void.
            let args = types(parameters)?
                .into_iter()
                .map(|t| t.unlabel().clone())
                .collect::<Vec<_>>();
            if name == "type" {
                return Err(UNSUPPORTED);
            }
            if args.is_empty() {
                Type::Named(name.clone().into())
            } else {
                Type::Applied(name.clone().into(), args.into())
            }
        }
        ("func", [result, parameters, Value::List(keywords)]) if keywords.is_empty() => {
            let Type::Tuple(parameters) = tuple_type(types(parameters)?) else {
                return Err(INVALID);
            };
            Type::Function(Shared::from(symbol_type(result)?), parameters)
        }
        _ => return Err(UNSUPPORTED),
    })
}

// TypeFactory.fromSymbols removes all labels when one field has no label.
pub(crate) fn tuple_type(mut fields: Vec<Type>) -> Type {
    if fields.iter().any(|t| matches!(t.unlabel(), Type::Void)) {
        return Type::Void;
    }
    if !fields.iter().all(|t| matches!(t, Type::Label(_, _))) {
        fields = fields.into_iter().map(|t| t.unlabel().clone()).collect();
    }
    Type::Tuple(fields.into())
}

/// Return the pinned built-in declarations and their required dependencies.
/// Borrow fixed built-in definitions. Mutable session stores clone this table.
pub(crate) fn schemas() -> &'static Datatypes {
    static SCHEMAS: std::sync::OnceLock<Datatypes> = std::sync::OnceLock::new();
    SCHEMAS.get_or_init(build_schemas)
}

fn build_schemas() -> Datatypes {
    let mut result = Datatypes::new();
    let mut add = |datatype: &str, constructor: &str, fields: Vec<(Type, &str)>| {
        result
            .entry(datatype.into())
            .or_default()
            .constructors
            .insert(
                constructor.into(),
                ConstructorFields {
                    common_keywords: 0,
                    positional: fields
                        .into_iter()
                        .map(|(ty, name)| (ty, name.into()))
                        .collect(),
                    keywords: vec![],
                }
                .into(),
            );
    };
    add(
        "Production",
        "prod",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "symbols",
            ),
            (
                Type::Set(Shared::from(Type::Named("Attr".into()))),
                "attributes",
            ),
        ],
    );
    add(
        "Production",
        "regular",
        vec![(Type::Named("Symbol".into()), "def")],
    );
    add(
        "Production",
        "cons",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "symbols",
            ),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "kwTypes",
            ),
            (
                Type::Set(Shared::from(Type::Named("Attr".into()))),
                "attributes",
            ),
        ],
    );
    add(
        "Production",
        "func",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "symbols",
            ),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "kwTypes",
            ),
            (
                Type::Set(Shared::from(Type::Named("Attr".into()))),
                "attributes",
            ),
        ],
    );
    add(
        "Production",
        "choice",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (
                Type::Set(Shared::from(Type::Named("Production".into()))),
                "alternatives",
            ),
        ],
    );
    add(
        "Production",
        "priority",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (
                Type::List(Shared::from(Type::Named("Production".into()))),
                "choices",
            ),
        ],
    );
    add(
        "Production",
        "composition",
        vec![
            (Type::Named("Production".into()), "lhs"),
            (Type::Named("Production".into()), "rhs"),
        ],
    );
    add(
        "Production",
        "associativity",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (Type::Named("Associativity".into()), "assoc"),
            (
                Type::Set(Shared::from(Type::Named("Production".into()))),
                "alternatives",
            ),
        ],
    );
    add(
        "Production",
        "error",
        vec![
            (Type::Named("Symbol".into()), "def"),
            (Type::Named("Production".into()), "prod"),
            (Type::Int, "dot"),
        ],
    );
    add(
        "Production",
        "skipped",
        vec![(Type::Named("Symbol".into()), "def")],
    );
    add(
        "Attr",
        "assoc",
        vec![(Type::Named("Associativity".into()), "assoc")],
    );
    add("Attr", "tag", vec![(Type::Value, "tag")]);
    add("Attr", "bracket", vec![]);
    add("Associativity", "left", vec![]);
    add("Associativity", "right", vec![]);
    add("Associativity", "assoc", vec![]);
    add("Associativity", "non-assoc", vec![]);
    add(
        "Condition",
        "follow",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Condition",
        "not-follow",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Condition",
        "precede",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Condition",
        "not-precede",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Condition",
        "delete",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add("Condition", "end-of-line", vec![]);
    add("Condition", "begin-of-line", vec![]);
    add("Condition", "at-column", vec![(Type::Int, "column")]);
    add("Condition", "except", vec![(Type::Str, "label")]);
    add(
        "Symbol",
        "label",
        vec![
            (Type::Str, "name"),
            (Type::Named("Symbol".into()), "symbol"),
        ],
    );
    add(
        "Symbol",
        "start",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add("Symbol", "lit", vec![(Type::Str, "string")]);
    add("Symbol", "cilit", vec![(Type::Str, "string")]);
    add("Symbol", "empty", vec![]);
    add(
        "Symbol",
        "seq",
        vec![(
            Type::List(Shared::from(Type::Named("Symbol".into()))),
            "symbols",
        )],
    );
    add(
        "Symbol",
        "opt",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "alt",
        vec![(
            Type::Set(Shared::from(Type::Named("Symbol".into()))),
            "alternatives",
        )],
    );
    add("Symbol", "sort", vec![(Type::Str, "name")]);
    add("Symbol", "lex", vec![(Type::Str, "name")]);
    add("Symbol", "keywords", vec![(Type::Str, "name")]);
    add(
        "Symbol",
        "meta",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "conditional",
        vec![
            (Type::Named("Symbol".into()), "symbol"),
            (
                Type::Set(Shared::from(Type::Named("Condition".into()))),
                "conditions",
            ),
        ],
    );
    add(
        "Symbol",
        "iter-seps",
        vec![
            (Type::Named("Symbol".into()), "symbol"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "separators",
            ),
        ],
    );
    add(
        "Symbol",
        "iter-star-seps",
        vec![
            (Type::Named("Symbol".into()), "symbol"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "separators",
            ),
        ],
    );
    add(
        "Symbol",
        "iter",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "iter-star",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "parameterized-sort",
        vec![
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
        ],
    );
    add(
        "Symbol",
        "parameterized-lex",
        vec![
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
        ],
    );
    add(
        "Symbol",
        "parameter",
        vec![(Type::Str, "name"), (Type::Named("Symbol".into()), "bound")],
    );
    add("Symbol", "layouts", vec![(Type::Str, "name")]);
    add(
        "Symbol",
        "char-class",
        vec![(
            Type::List(Shared::from(Type::Named("CharRange".into()))),
            "ranges",
        )],
    );
    add("Symbol", "int", vec![]);
    add("Symbol", "rat", vec![]);
    add("Symbol", "bool", vec![]);
    add("Symbol", "real", vec![]);
    add("Symbol", "str", vec![]);
    add("Symbol", "node", vec![]);
    add("Symbol", "num", vec![]);
    add("Symbol", "void", vec![]);
    add("Symbol", "value", vec![]);
    add("Symbol", "loc", vec![]);
    add("Symbol", "datetime", vec![]);
    add(
        "Symbol",
        "set",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "rel",
        vec![(
            Type::List(Shared::from(Type::Named("Symbol".into()))),
            "symbols",
        )],
    );
    add(
        "Symbol",
        "lrel",
        vec![(
            Type::List(Shared::from(Type::Named("Symbol".into()))),
            "symbols",
        )],
    );
    add(
        "Symbol",
        "tuple",
        vec![(
            Type::List(Shared::from(Type::Named("Symbol".into()))),
            "symbols",
        )],
    );
    add(
        "Symbol",
        "list",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "map",
        vec![
            (Type::Named("Symbol".into()), "from"),
            (Type::Named("Symbol".into()), "to"),
        ],
    );
    add(
        "Symbol",
        "bag",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "adt",
        vec![
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
        ],
    );
    add(
        "Symbol",
        "reified",
        vec![(Type::Named("Symbol".into()), "symbol")],
    );
    add(
        "Symbol",
        "func",
        vec![
            (Type::Named("Symbol".into()), "ret"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "kwTypes",
            ),
        ],
    );
    add(
        "Symbol",
        "alias",
        vec![
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
            (Type::Named("Symbol".into()), "aliased"),
        ],
    );
    add(
        "Symbol",
        "cons",
        vec![
            (Type::Named("Symbol".into()), "adt"),
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
        ],
    );
    add(
        "Symbol",
        "overloaded",
        vec![
            (
                Type::Set(Shared::from(Type::Named("Symbol".into()))),
                "overloads",
            ),
            (
                Type::Set(Shared::from(Type::Named("Symbol".into()))),
                "defaults",
            ),
        ],
    );
    add(
        "Symbol",
        "prod",
        vec![
            (Type::Named("Symbol".into()), "sort"),
            (Type::Str, "name"),
            (
                Type::List(Shared::from(Type::Named("Symbol".into()))),
                "parameters",
            ),
            (
                Type::Set(Shared::from(Type::Named("Attr".into()))),
                "attributes",
            ),
        ],
    );
    add("CharRange", "single", vec![(Type::Int, "")]);
    add(
        "CharRange",
        "range",
        vec![(Type::Int, "begin"), (Type::Int, "end")],
    );
    add(
        "type",
        "type",
        vec![
            (Type::Named("Symbol".into()), "symbol"),
            (
                Type::Map(
                    Shared::from(Type::Named("Symbol".into())),
                    Shared::from(Type::Named("Production".into())),
                ),
                "definitions",
            ),
        ],
    );

    result.get_mut("type").unwrap().parameters =
        vec![Type::Parameter("T".into(), Shared::from(Type::Value))];
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reify(ty: &Type, datatypes: &Datatypes) -> Result<Value, &'static str> {
        super::reify(ty, datatypes, &|| false)
    }
    use crate::fields::Datatype;

    fn parts(value: &Value) -> (&Value, &Value) {
        let Value::Data {
            fields,
            declaration,
            keywords,
            ..
        } = value
        else {
            panic!("Expected a type value")
        };
        assert!(declaration.is_none());
        assert!(keywords.is_empty());
        (&fields[0], &fields[1])
    }
    fn parameter() -> Type {
        Type::Parameter("T".into(), Shared::from(Type::Value))
    }
    fn tree() -> Datatypes {
        Datatypes::from([(
            "Tree".into(),
            Datatype {
                native_origin: None,
                order: Vec::new(),
                overloads: BTreeMap::new(),
                common_keywords: Vec::new(),
                reification_incomplete: false,
                parameters: vec![parameter()],
                constructors: BTreeMap::from([
                    (
                        "leaf".into(),
                        ConstructorFields {
                            common_keywords: 0,
                            positional: vec![(parameter(), "item".into())],
                            keywords: vec![],
                        }
                        .into(),
                    ),
                    (
                        "branch".into(),
                        ConstructorFields {
                            common_keywords: 0,
                            positional: vec![(
                                Type::List(Shared::from(Type::Applied(
                                    "Tree".into(),
                                    vec![parameter()].into(),
                                ))),
                                "children".into(),
                            )],
                            keywords: vec![],
                        }
                        .into(),
                    ),
                ]),
            }
            .into(),
        )])
    }
    #[test]
    fn primitives_have_exact_symbols_and_runtime_types() {
        for (ty, expected) in [
            (Type::Int, "type(int(),())"),
            (Type::Rat, "type(rat(),())"),
            (Type::Num, "type(num(),())"),
            (Type::Bool, "type(bool(),())"),
            (Type::Str, "type(str(),())"),
            (Type::Void, "type(void(),())"),
            (Type::Value, "type(value(),())"),
            (Type::Node, "type(node(),())"),
        ] {
            let value = reify(&ty, &Datatypes::new()).unwrap();
            assert_eq!(value.display(), expected);
            assert_eq!(value.ty(), Type::Applied("type".into(), vec![ty].into()));
            let (s, d) = parts(&value);
            assert!(from_parts(s.clone(), d.clone())
                .unwrap()
                .equal(&value)
                .unwrap());
        }
    }
    #[test]
    fn collections_labels_reified_and_function_symbols_round_trip() {
        let tuple = Type::Tuple(
            vec![
                Type::Label(Shared::from(Type::Int), "key".into()),
                Type::Label(Shared::from(Type::Str), "text".into()),
            ]
            .into(),
        );
        let types = [
            Type::List(Shared::from(tuple.clone())),
            Type::Set(Shared::from(tuple.clone())),
            Type::Map(Shared::from(Type::Int), Shared::from(tuple.clone())),
            tuple,
            Type::Applied("type".into(), vec![Type::Int].into()),
            Type::Function(Shared::from(Type::Bool), vec![Type::Int, Type::Str].into()),
            parameter(),
        ];
        for ty in types {
            let value = reify(&ty, &Datatypes::new()).unwrap();
            let (s, d) = parts(&value);
            assert_eq!(symbol_type(s).unwrap(), ty);
            assert!(value
                .equal(&from_parts(s.clone(), d.clone()).unwrap())
                .unwrap());
        }
        assert_eq!(
            reify(
                &Type::Function(Shared::from(Type::Int), vec![Type::Str].into()),
                &Datatypes::new()
            )
            .unwrap()
            .display(),
            "type(func(int(),[str()],[]),())"
        );
    }
    #[test]
    fn recursive_generic_definitions_keep_open_fields() {
        let ty = Type::Applied("Tree".into(), vec![Type::Int].into());
        let value = reify(&ty, &tree()).unwrap();
        let (s, d) = parts(&value);
        assert_eq!(s.display(), "adt(\"Tree\",[int()])");
        let Value::Map(entries) = d else { panic!() };
        assert_eq!(entries.len(), 1);
        let open = symbol(
            "adt",
            vec![
                Value::String("Tree".into()),
                Value::List(
                    vec![symbol(
                        "parameter",
                        vec![Value::String("T".into()), symbol("value", vec![])],
                    )]
                    .into(),
                ),
            ],
        );
        assert!(entries[0].0.equal(&open).unwrap());
        let Value::Data { fields, .. } = &entries[0].1 else {
            panic!()
        };
        let Value::Set(alts) = &fields[1] else {
            panic!()
        };
        assert_eq!(alts.len(), 2);
        let leaf = data(
            "Production",
            "cons",
            vec![
                label("leaf", open),
                Value::List(
                    vec![label(
                        "item",
                        symbol(
                            "parameter",
                            vec![Value::String("T".into()), symbol("value", vec![])],
                        ),
                    )]
                    .into(),
                ),
                Value::List(vec![].into()),
                Value::Set(vec![].into()),
            ],
        );
        assert!(crate::value::contains(alts, &leaf).unwrap());
        assert_eq!(from_parts(s.clone(), d.clone()).unwrap().ty(), value.ty());
    }
    #[test]
    fn mutual_recursion_terminates_and_empty_adts_have_no_definition() {
        let mut declarations = Datatypes::new();
        for (name, other) in [("A", "B"), ("B", "A")] {
            declarations.insert(
                name.into(),
                Datatype {
                    native_origin: None,
                    order: Vec::new(),
                    overloads: BTreeMap::new(),
                    common_keywords: Vec::new(),
                    reification_incomplete: false,
                    parameters: vec![],
                    constructors: BTreeMap::from([(
                        "next".into(),
                        ConstructorFields {
                            common_keywords: 0,
                            positional: vec![(Type::Named(other.into()), "child".into())],
                            keywords: vec![],
                        }
                        .into(),
                    )]),
                }
                .into(),
            );
        }
        let value = reify(&Type::Named("A".into()), &declarations).unwrap();
        let Value::Map(entries) = parts(&value).1 else {
            panic!()
        };
        assert_eq!(entries.len(), 2);
        declarations.insert("Empty".into(), Datatype::default().into());
        assert_eq!(
            reify(&Type::Named("Empty".into()), &declarations)
                .unwrap()
                .display(),
            "type(adt(\"Empty\",[]),())"
        );
    }
    #[test]
    fn keyword_types_are_labeled_and_defaults_are_not_evaluated() {
        use crate::command::{Expr, ExprKind, KeywordParameter};
        let mut declarations = tree();
        declarations
            .get_mut("Tree")
            .unwrap()
            .constructors
            .get_mut("leaf")
            .unwrap()
            .keywords
            .push(KeywordParameter {
                ty: Type::List(Shared::from(parameter())),
                name: "items".into(),
                default: Expr {
                    kind: ExprKind::List(vec![]),
                    span: crate::Span { start: 0, end: 0 },
                },
                span: crate::Span { start: 0, end: 0 },
            });
        let value = reify(
            &Type::Applied("Tree".into(), vec![Type::Int].into()),
            &declarations,
        )
        .unwrap();
        assert!(value
            .display()
            .contains("[label(\"items\",list(parameter(\"T\",value())))]"));
        let (s, d) = parts(&value);
        from_parts(s.clone(), d.clone()).unwrap();
        let leaf = declarations
            .get_mut("Tree")
            .unwrap()
            .constructors
            .get_mut("leaf")
            .unwrap();
        let mut second = leaf.keywords[0].clone();
        second.name = "other".into();
        leaf.keywords.push(second);
        reify(
            &Type::Applied("Tree".into(), vec![Type::Int].into()),
            &declarations,
        )
        .unwrap();
    }
    #[test]
    fn complete_builtin_schemas_reify_without_missing_dependencies() {
        let schemas = schemas();
        assert_eq!(schemas.len(), 7);
        assert_eq!(schemas["Symbol"].constructors.len(), 47);
        assert_eq!(schemas["Production"].constructors.len(), 10);
        assert_eq!(schemas["Attr"].constructors.len(), 3);
        assert_eq!(schemas["type"].parameters, vec![parameter()]);
        for name in ["Symbol", "Production", "Attr"] {
            let value = reify(&Type::Named(name.into()), schemas).unwrap();
            let (s, d) = parts(&value);
            from_parts(s.clone(), d.clone()).unwrap();
        }
    }
    #[test]
    fn malformed_and_unsupported_symbols_return_errors() {
        for s in [
            symbol("int", vec![Value::String("extra".into())]),
            symbol("list", vec![]),
            symbol(
                "alias",
                vec![
                    Value::String("A".into()),
                    Value::List(vec![].into()),
                    symbol("int", vec![]),
                ],
            ),
            symbol(
                "func",
                vec![
                    symbol("int", vec![]),
                    Value::List(vec![].into()),
                    Value::List(vec![label("x", symbol("int", vec![]))].into()),
                ],
            ),
            data("Other", "int", vec![]),
        ] {
            assert!(from_parts(s, Value::Map(vec![].into())).is_err());
        }
        assert!(from_parts(symbol("int", vec![]), Value::List(vec![].into())).is_err());
        assert!(from_parts(
            symbol("int", vec![]),
            Value::Map(vec![(symbol("int", vec![]), symbol("int", vec![]))].into())
        )
        .is_err());
        assert!(reify(&Type::Overloaded(vec![].into()), &Datatypes::new()).is_err());
        assert!(reify(&Type::Named("Alias".into()), &Datatypes::new()).is_err());
        assert!(reify(&Type::Applied("Tree".into(), vec![].into()), &tree()).is_err());
        assert!(reify(&Type::Applied("type".into(), vec![].into()), schemas()).is_err());
    }
    #[test]
    fn tuple_bottom_and_partial_labels_follow_type_factory() {
        let ty = Type::Tuple(vec![Type::Int, Type::Void].into());
        assert_eq!(
            reify(&ty, &Datatypes::new()).unwrap().display(),
            "type(void(),())"
        );
        let partial =
            Type::Tuple(vec![Type::Label(Shared::from(Type::Int), "x".into()), Type::Str].into());
        assert_eq!(
            reify(&partial, &Datatypes::new()).unwrap().display(),
            "type(tuple([int(),str()]),())"
        );
        let labeled = label("x", symbol("int", vec![]));
        let value = from_parts(labeled.clone(), Value::Map(vec![].into())).unwrap();
        assert_eq!(symbol_type(&labeled).unwrap(), Type::Int);
        assert_eq!(value.display(), "type(label(\"x\",int()),())");
        let adt = symbol(
            "adt",
            vec![
                Value::String("Tree".into()),
                Value::List(vec![symbol("void", vec![])].into()),
            ],
        );
        assert_eq!(
            symbol_type(&adt).unwrap(),
            Type::Applied("Tree".into(), vec![Type::Void].into())
        );
        assert!(reify(
            &Type::Function(Shared::from(Type::Int), vec![Type::Void].into()),
            &Datatypes::new()
        )
        .is_err());
    }
    #[test]
    fn maps_and_alternative_sets_use_structural_equality_without_order() {
        let value = reify(
            &Type::Applied("Tree".into(), vec![Type::Int].into()),
            &tree(),
        )
        .unwrap();
        let mut reordered = value.clone();
        let Value::Data { fields, .. } = &mut reordered else {
            panic!()
        };
        let Value::Map(entries) = &mut fields[1] else {
            panic!()
        };
        entries.reverse();
        let Value::Data { fields, .. } = &mut entries[0].1 else {
            panic!()
        };
        let Value::Set(alts) = &mut fields[1] else {
            panic!()
        };
        alts.reverse();
        assert!(value.equal(&reordered).unwrap());
    }
    #[test]
    fn tree_bounded_parameters_keep_general_type_parameter_semantics() {
        let symbol = data(
            "Symbol",
            "parameter",
            vec![
                Value::String("T".into()),
                data(
                    "Symbol",
                    "adt",
                    vec![Value::String("Tree".into()), Value::List(vec![].into())],
                ),
            ],
        );
        assert_eq!(
            symbol_type(&symbol).unwrap(),
            Type::Parameter("T".into(), Shared::from(Type::Named("Tree".into())))
        );
    }
}
