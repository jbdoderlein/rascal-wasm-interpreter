//! Immutable UPTR grammar values. Reference: ParseTree.rsc and TypeReifier.java.
//!
//! Support named syntax, lexical, and layout symbols, alternatives, literals,
//! character classes, sequences, repetition, optional symbols, and start wrappers.
//! Support fields, precedence, normalized associativity groups, and parameterized templates.
//! Support label exclusions and selected lexical conditions. Reject character-class difference.
//! Definitions contain no source snapshots or session references.
use crate::{value::Value, Diagnostic, Grammar, Nonterminal, Source, Span};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SyntaxType {
    Sort(String),
    Parameter(String),
    Parameterized(String, Vec<SyntaxType>, bool),
    Lex(String),
    Keywords(String),
    Layouts(String),
    Start(Box<SyntaxType>),
    Iter(Box<SyntaxType>, bool),
    Separated(Box<SyntaxType>, Vec<SyntaxType>, bool),
    Literal(String),
    Optional(Box<SyntaxType>),
    Alternative(Vec<SyntaxType>),
    Sequence(Vec<SyntaxType>),
    CharClass(Vec<(char, char)>),
    Empty,
}
impl SyntaxType {
    pub(crate) fn is_subtype_of(&self, other: &Self) -> bool {
        use SyntaxType::*;
        if self == other {
            return true;
        }
        match (self, other) {
            (Layouts(_), Layouts(_)) => true,
            (
                Sort(a) | Lex(a) | Layouts(a) | Keywords(a),
                Sort(b) | Lex(b) | Layouts(b) | Keywords(b),
            ) => a == b,
            (Parameterized(a, aa, _), Parameterized(b, ba, _)) => {
                a == b && aa.len() == ba.len() && aa.iter().zip(ba).all(|(a, b)| a.is_subtype_of(b))
            }
            (Start(a), Start(b)) | (Optional(a), Optional(b)) => a.is_subtype_of(b),
            (Iter(a, ap), Iter(b, bp)) => (*ap || !*bp) && a.is_subtype_of(b),
            (Separated(a, aseps, ap), Separated(b, bseps, bp)) => {
                (*ap || !*bp)
                    && a.is_subtype_of(b)
                    && aseps.len() == bseps.len()
                    && aseps.iter().zip(bseps).all(|(a, b)| a.is_subtype_of(b))
            }
            _ => false,
        }
    }
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Sort(n) | Self::Lex(n) | Self::Layouts(n) | Self::Keywords(n) => n.clone(),
            Self::Parameter(n) => format!("&{n}"),
            Self::Parameterized(n, args, _) => format!(
                "{n}[{}]",
                args.iter().map(Self::name).collect::<Vec<_>>().join(",")
            ),
            Self::Start(s) => format!("start[{}]", s.name()),
            Self::Iter(s, plus) => format!("{}{}", s.name(), if *plus { "+" } else { "*" }),
            Self::Optional(s) => format!("{}?", s.name()),
            Self::Literal(s) => format!("{s:?}"),
            Self::Alternative(items) => format!(
                "({})",
                items.iter().map(Self::name).collect::<Vec<_>>().join(" | ")
            ),
            Self::Sequence(items) => format!(
                "({})",
                items.iter().map(Self::name).collect::<Vec<_>>().join(" ")
            ),
            Self::CharClass(ranges) => format!("{ranges:?}"),
            Self::Empty => "()".into(),
            Self::Separated(s, seps, plus) => {
                if seps.iter().all(|s| matches!(s, Self::Layouts(_))) {
                    format!("{}{}", s.name(), if *plus { "+" } else { "*" })
                } else {
                    format!(
                        "{{{} {}}}{}",
                        s.name(),
                        seps.iter().map(Self::name).collect::<Vec<_>>().join(" "),
                        if *plus { "+" } else { "*" }
                    )
                }
            }
        }
    }
    pub(crate) fn symbol(&self) -> Value {
        if let Self::Separated(s, seps, plus) = self {
            return sym(
                if *plus { "iter-seps" } else { "iter-star-seps" },
                vec![
                    s.symbol(),
                    Value::List(seps.iter().map(Self::symbol).collect()),
                ],
            );
        }
        let (name, field) = match self {
            Self::Parameter(n) => {
                return sym(
                    "parameter",
                    vec![
                        Value::String(n.clone()),
                        sym(
                            "adt",
                            vec![Value::String("Tree".into()), Value::List(vec![].into())],
                        ),
                    ],
                )
            }
            Self::Parameterized(n, args, lexical) => {
                return sym(
                    if *lexical {
                        "parameterized-lex"
                    } else {
                        "parameterized-sort"
                    },
                    vec![
                        Value::String(n.clone()),
                        Value::List(args.iter().map(Self::symbol).collect()),
                    ],
                )
            }
            Self::Sort(n) => ("sort", Value::String(n.clone())),
            Self::Keywords(n) => ("keywords", Value::String(n.clone())),
            Self::Lex(n) => ("lex", Value::String(n.clone())),
            Self::Layouts(n) => ("layouts", Value::String(n.clone())),
            Self::Start(s) => ("start", s.symbol()),
            Self::Iter(s, plus) => (if *plus { "iter" } else { "iter-star" }, s.symbol()),
            Self::Optional(s) => ("opt", s.symbol()),
            Self::Literal(s) => ("lit", Value::String(s.clone())),
            Self::Alternative(items) => {
                ("alt", Value::Set(items.iter().map(Self::symbol).collect()))
            }
            Self::Sequence(items) => ("seq", Value::List(items.iter().map(Self::symbol).collect())),
            Self::CharClass(ranges) => return class_symbol(ranges),
            Self::Empty => return sym("empty", vec![]),
            Self::Separated(..) => unreachable!(),
        };
        data("Symbol", name, vec![field])
    }
    pub(crate) fn from_symbol(value: &Value) -> Result<Self, String> {
        Self::from_symbol_at(value, 0)
    }
    fn from_symbol_at(value: &Value, depth: usize) -> Result<Self, String> {
        if depth > MAX_DEPTH {
            return Err("The syntax type nesting limit was exceeded.".into());
        }
        let (name, fields) = parts(value, "Symbol")?;
        match (name, fields) {
            ("parameterized-sort" | "parameterized-lex", [Value::String(n), Value::List(args)]) => {
                Ok(Self::Parameterized(
                    n.clone(),
                    args.iter()
                        .map(|a| Self::from_symbol_at(a, depth + 1))
                        .collect::<Result<_, _>>()?,
                    name == "parameterized-lex",
                ))
            }
            ("parameter", [Value::String(n), bound]) if matches!(parts(bound,"Symbol"), Ok(("adt",[Value::String(tree), Value::List(args)])) if tree == "Tree" && args.is_empty()) => {
                Ok(Self::Parameter(n.clone()))
            }
            ("sort", [Value::String(n)]) => Ok(Self::Sort(n.clone())),
            ("keywords", [Value::String(n)]) => Ok(Self::Keywords(n.clone())),
            ("lex", [Value::String(n)]) => Ok(Self::Lex(n.clone())),
            ("layouts", [Value::String(n)]) => Ok(Self::Layouts(n.clone())),
            ("label", [Value::String(_), s]) => Self::from_symbol_at(s, depth + 1),
            ("start", [s]) => Ok(Self::Start(Box::new(Self::from_symbol_at(s, depth + 1)?))),
            ("iter" | "iter-star", [s]) => Ok(Self::Iter(
                Box::new(Self::from_symbol_at(s, depth + 1)?),
                name == "iter",
            )),
            ("iter-seps" | "iter-star-seps", [s, Value::List(seps)]) => Ok(Self::Separated(
                Box::new(Self::from_symbol_at(s, depth + 1)?),
                seps.iter()
                    .map(|s| Self::from_symbol_at(s, depth + 1))
                    .collect::<Result<Vec<_>, _>>()?,
                name == "iter-seps",
            )),
            ("lit", [Value::String(s)]) => Ok(Self::Literal(s.clone())),
            ("alt", [Value::Set(items)]) => {
                let mut alternatives = Vec::new();
                for item in items {
                    match Self::from_symbol_at(item, depth + 1)? {
                        Self::Alternative(nested) => alternatives.extend(nested),
                        item => alternatives.push(item),
                    }
                }
                alternatives.sort();
                alternatives.dedup();
                Ok(Self::Alternative(alternatives))
            }
            ("seq", [Value::List(items)]) => Ok(Self::Sequence(
                items
                    .iter()
                    .map(|item| Self::from_symbol_at(item, depth + 1))
                    .collect::<Result<_, _>>()?,
            )),
            ("char-class", [Value::List(ranges)]) => Ok(Self::CharClass(
                ranges
                    .iter()
                    .map(character_range)
                    .collect::<Result<_, _>>()?,
            )),
            ("empty", []) => Ok(Self::Empty),
            ("conditional", [s, _]) => Self::from_symbol_at(s, depth + 1),
            ("opt", [s]) => Ok(Self::Optional(Box::new(Self::from_symbol_at(
                s,
                depth + 1,
            )?))),
            _ => Err("This syntax type symbol is not supported.".into()),
        }
    }
}
fn data(datatype: &str, constructor: &str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: datatype.into(),
        constructor: constructor.into(),
        fields: fields.into(),
        arguments: vec![],
        keywords: BTreeMap::new().into(),
        declaration: None,
    }
}
fn parts<'a>(v: &'a Value, datatype: &str) -> Result<(&'a str, &'a [Value]), String> {
    match v {
        Value::Data {
            datatype: d,
            constructor,
            fields,
            keywords,
            ..
        } if d == datatype && keywords.is_empty() => Ok((constructor, fields)),
        _ => Err(format!(
            "Expected a {datatype} value without keyword fields."
        )),
    }
}

const MAX_DEFINITIONS: usize = 4096;
const MAX_DEPTH: usize = 256;
const MAX_PRODUCTIONS: usize = 16_384;
const MAX_TREE_NODES: usize = 100_000;
fn checkpoint(interrupt: &dyn Fn() -> bool) -> Result<(), String> {
    if interrupt() {
        Err("Interrupted".into())
    } else {
        Ok(())
    }
}
fn sym(name: &str, fields: Vec<Value>) -> Value {
    data("Symbol", name, fields)
}
fn prod(def: Value, symbols: Vec<Value>) -> Value {
    data(
        "Production",
        "prod",
        vec![def, Value::List(symbols.into()), Value::Set(vec![].into())],
    )
}
fn choice(def: Value, alternatives: Vec<Value>) -> Value {
    data(
        "Production",
        "choice",
        vec![def, Value::Set(alternatives.into())],
    )
}
fn labelled(name: &str, symbol: Value) -> Value {
    sym("label", vec![Value::String(name.into()), symbol])
}
fn same(a: &Value, b: &Value) -> bool {
    a.equal(b).unwrap_or(false)
}
fn add_definition(defs: &mut Vec<(Value, Value)>, def: Value, production: Value) {
    if let Some((_, Value::Data { fields, .. })) = defs.iter_mut().find(|(s, _)| same(s, &def)) {
        if let Value::Set(alternatives) = &mut fields[1] {
            if !alternatives.iter().any(|p| same(p, &production)) {
                alternatives.push(production);
            }
        }
    } else {
        defs.push((def.clone(), choice(def, vec![production])));
    }
}
fn class_symbol(ranges: &[(char, char)]) -> Value {
    let mut ranges: Vec<(u32, u32)> = ranges.iter().map(|(a, b)| (*a as u32, *b as u32)).collect();
    ranges.sort_unstable();
    let mut normalized: Vec<(u32, u32)> = vec![];
    for (a, b) in ranges {
        if let Some(last) = normalized.last_mut() {
            if a <= last.1.saturating_add(1) {
                last.1 = last.1.max(b);
                continue;
            }
        }
        normalized.push((a, b));
    }
    sym(
        "char-class",
        vec![Value::List(
            normalized
                .into_iter()
                .map(|(a, b)| {
                    data(
                        "CharRange",
                        "range",
                        vec![Value::Integer(a.into()), Value::Integer(b.into())],
                    )
                })
                .collect(),
        )],
    )
}

fn character_range(value: &Value) -> Result<(char, char), String> {
    use num_traits::ToPrimitive;
    let ("range", [Value::Integer(a), Value::Integer(b)]) = parts(value, "CharRange")? else {
        return Err("Invalid character range.".into());
    };
    let a = a
        .to_u32()
        .and_then(char::from_u32)
        .ok_or("Invalid character range start.")?;
    let b = b
        .to_u32()
        .and_then(char::from_u32)
        .ok_or("Invalid character range end.")?;
    if a > b {
        return Err("The character range is reversed.".into());
    }
    Ok((a, b))
}

/// Lower a complete pure grammar module to ordinary UPTR definitions.
#[cfg(test)]
pub(crate) fn declarations(
    source: &str,
    code: &str,
    interrupt: &dyn Fn() -> bool,
) -> Result<(BTreeMap<String, SyntaxType>, Value), Diagnostic> {
    declarations_with_contexts(source, code, &[], interrupt)
}

pub(crate) fn declarations_with_contexts(
    source: &str,
    code: &str,
    contexts: &[crate::grammar_module::GrammarContext],
    interrupt: &dyn Fn() -> bool,
) -> Result<(BTreeMap<String, SyntaxType>, Value), Diagnostic> {
    use crate::grammar_module::{read_grammar_definitions_with_contexts, GrammarModuleError};

    let origin = Source::new(source, code);
    let fail = |message: String| diagnostic(&origin, Span { start: 0, end: 0 }, message);
    let module =
        read_grammar_definitions_with_contexts(source.into(), code.into(), contexts, interrupt)
            .map_err(|e| match e {
                GrammarModuleError::Parse(e) => parse_diagnostic(e),
                GrammarModuleError::Definition { message, location } => Diagnostic {
                    kind: "UnsupportedOperation".into(),
                    message,
                    location,
                },
                GrammarModuleError::AmbiguousSource(location) => Diagnostic {
                    kind: "Ambiguity".into(),
                    message: "The grammar source is ambiguous.".into(),
                    location,
                },
                e => fail(e.to_string()),
            })?;
    definition_values(&module, interrupt)
}

pub(crate) fn definition_values(
    module: &crate::grammar_module::GrammarDefinitions,
    interrupt: &dyn Fn() -> bool,
) -> Result<(BTreeMap<String, SyntaxType>, Value), Diagnostic> {
    let fail = |message: String| Diagnostic {
        kind: if message == "Interrupted" {
            "Interrupted"
        } else {
            "UnsupportedOperation"
        }
        .into(),
        message,
        location: module.declarations[0].location.clone(),
    };
    let mut types: BTreeMap<_, _> = module
        .kinds
        .iter()
        .map(|(name, kind)| {
            let ty = match kind.as_str() {
                "lexical" => SyntaxType::Lex(name.clone()),
                "keyword" => SyntaxType::Keywords(name.clone()),
                "layout" => SyntaxType::Layouts(name.clone()),
                _ => SyntaxType::Sort(name.clone()),
            };
            let parameters = &module
                .declarations
                .iter()
                .find(|d| &d.name == name)
                .unwrap()
                .parameters;
            let ty = if parameters.is_empty() {
                ty
            } else {
                SyntaxType::Parameterized(
                    name.clone(),
                    parameters
                        .iter()
                        .cloned()
                        .map(SyntaxType::Parameter)
                        .collect(),
                    kind == "lexical",
                )
            };
            (name.clone(), ty)
        })
        .collect();
    let default_layout = SyntaxType::Layouts("$default$".into()).symbol();
    let mut defs = vec![];
    add_definition(
        &mut defs,
        default_layout.clone(),
        prod(default_layout.clone(), vec![]),
    );
    let empty = sym("empty", vec![]);
    add_definition(&mut defs, empty.clone(), prod(empty, vec![]));
    for declaration in &module.declarations {
        let layout = declaration
            .layout
            .map(|nt| types[module.symbol_name(nt)].symbol())
            .unwrap_or_else(|| default_layout.clone());
        let fail = |message: String| Diagnostic {
            kind: if message == "Interrupted" {
                "Interrupted"
            } else {
                "UnsupportedOperation"
            }
            .into(),
            message,
            location: declaration.location.clone(),
        };
        checkpoint(interrupt).map_err(&fail)?;
        let def = types[&declaration.name].symbol();
        let syntax = matches!(declaration.kind.as_str(), "syntax" | "start");
        let mut levels = vec![];
        for level in &declaration.levels {
            let mut entries: Vec<(Option<usize>, Value)> = vec![];
            for rule in level {
                let symbols = reify_atoms(&rule.atoms, &module, &types, syntax, &layout, interrupt)
                    .map_err(&fail)?;
                let head = if rule.label.is_empty() {
                    def.clone()
                } else {
                    labelled(&rule.label, def.clone())
                };
                let mut production = prod(head, symbols);
                if let Value::Data { fields, .. } = &mut production {
                    let Value::Set(attrs) = &mut fields[2] else {
                        unreachable!()
                    };
                    for (name, value) in &rule.tags {
                        attrs.push(data(
                            "Attr",
                            "tag",
                            vec![Value::Node {
                                name: name.clone(),
                                children: value.iter().map(|s| Value::String(s.clone())).collect(),
                                keywords: BTreeMap::new().into(),
                            }],
                        ));
                    }
                }
                let modifier_assoc = match rule.modifier.as_str() {
                    "assoc" => Some(data("Associativity", "left", vec![])),
                    "left" | "right" | "non-assoc" => {
                        Some(data("Associativity", &rule.modifier, vec![]))
                    }
                    _ => None,
                };
                let attr = if rule.modifier == "bracket" {
                    Some(data("Attr", "bracket", vec![]))
                } else {
                    modifier_assoc
                        .clone()
                        .map(|a| data("Attr", "assoc", vec![a]))
                };
                if let Some(attr) = attr {
                    if let Value::Data { fields, .. } = &mut production {
                        let Value::Set(attrs) = &mut fields[2] else {
                            unreachable!()
                        };
                        attrs.push(attr);
                    }
                }
                let group = rule.group.map(|(id, _)| id);
                let assoc = rule
                    .group
                    .map(|(_, a)| {
                        data(
                            "Associativity",
                            match a {
                                crate::Associativity::Left => "left",
                                crate::Associativity::Right => "right",
                                crate::Associativity::NonAssoc => "non-assoc",
                            },
                            vec![],
                        )
                    })
                    .or(modifier_assoc);
                if let Some(assoc) = assoc {
                    if group.is_some() && entries.last().is_some_and(|(g, _)| *g == group) {
                        let (_, Value::Data { fields, .. }) = entries.last_mut().unwrap() else {
                            unreachable!()
                        };
                        let Value::Set(productions) = &mut fields[2] else {
                            unreachable!()
                        };
                        if !productions.iter().any(|p| same(p, &production)) {
                            productions.push(production);
                        }
                    } else {
                        entries.push((
                            group,
                            data(
                                "Production",
                                "associativity",
                                vec![def.clone(), assoc, Value::Set(vec![production].into())],
                            ),
                        ));
                    }
                } else {
                    entries.push((None, production));
                }
            }
            levels.push(entries.into_iter().map(|(_, p)| p).collect::<Vec<_>>());
        }
        if levels.len() == 1 {
            for p in levels.pop().unwrap() {
                add_definition(&mut defs, def.clone(), p);
            }
        } else {
            let levels = levels
                .into_iter()
                .map(|mut ps| {
                    if ps.len() == 1 {
                        ps.pop().unwrap()
                    } else {
                        choice(def.clone(), ps)
                    }
                })
                .collect();
            add_definition(
                &mut defs,
                def.clone(),
                data(
                    "Production",
                    "priority",
                    vec![def.clone(), Value::List(levels)],
                ),
            );
        }
        if declaration.kind == "start" {
            let start = sym("start", vec![def.clone()]);
            add_definition(
                &mut defs,
                start.clone(),
                prod(
                    start,
                    vec![layout.clone(), labelled("top", def), layout.clone()],
                ),
            );
        }
    }
    if defs.len() > MAX_DEFINITIONS {
        return Err(fail("The grammar has too many definitions.".into()));
    }
    types.retain(|name, _| {
        module
            .declarations
            .iter()
            .any(|d| &d.name == name && d.parameters.is_empty())
    });
    Ok((types, Value::Map(defs.into())))
}

fn reify_atoms(
    atoms: &[crate::grammar_module::Atom],
    module: &crate::grammar_module::GrammarDefinitions,
    types: &BTreeMap<String, SyntaxType>,
    syntax: bool,
    layout: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<Value>, String> {
    let mut symbols = vec![];
    for atom in atoms {
        checkpoint(interrupt)?;
        for condition in &atom.conditions {
            if let crate::Condition::ExcludeKeywords { name, .. } = condition {
                if !matches!(types.get(name), Some(SyntaxType::Keywords(_))) {
                    return Err("The excluded symbol must name a keyword declaration.".into());
                }
            }
        }
        let raw = if let Some(parameter) = &atom.parameter {
            SyntaxType::Parameter(parameter.clone()).symbol()
        } else if let Some((name, args)) = &atom.application {
            let lexical = matches!(
                types.get(name),
                Some(SyntaxType::Lex(_)) | Some(SyntaxType::Parameterized(_, _, true))
            );
            let mut parameters = Vec::new();
            for arg in args {
                parameters.push(
                    reify_atoms(
                        std::slice::from_ref(arg),
                        module,
                        types,
                        false,
                        layout,
                        interrupt,
                    )?
                    .pop()
                    .unwrap(),
                );
            }
            sym(
                if lexical {
                    "parameterized-lex"
                } else {
                    "parameterized-sort"
                },
                vec![Value::String(name.clone()), Value::List(parameters.into())],
            )
        } else if let Some(branches) = &atom.alternatives {
            let mut alternatives = Vec::new();
            for branch in branches {
                checkpoint(interrupt)?;
                let mut symbols = reify_atoms(
                    std::slice::from_ref(branch),
                    module,
                    types,
                    syntax,
                    layout,
                    interrupt,
                )?;
                let symbol = symbols.pop().unwrap();
                let nested = match parts(&symbol, "Symbol")? {
                    ("alt", [Value::Set(items)]) => items.to_vec(),
                    _ => vec![symbol],
                };
                for item in nested {
                    if !alternatives.iter().any(|other| same(other, &item)) {
                        alternatives.push(item);
                    }
                }
            }
            sym("alt", vec![Value::Set(alternatives.into())])
        } else if let Some((element, _)) = &atom.separated {
            reify_atoms(
                std::slice::from_ref(element.as_ref()),
                module,
                types,
                syntax,
                layout,
                interrupt,
            )?
            .pop()
            .unwrap()
        } else if let Some(nested) = &atom.sequence {
            let children = reify_atoms(nested, module, types, syntax, layout, interrupt)?;
            let mut flattened = vec![];
            for child in children {
                if let ("seq", [Value::List(items)]) = parts(&child, "Symbol")? {
                    flattened.extend(items.iter().cloned());
                } else {
                    flattened.push(child);
                }
            }
            sym("seq", vec![Value::List(flattened.into())])
        } else if atom.empty {
            sym("empty", vec![])
        } else {
            match &atom.symbol {
                crate::Symbol::Nonterminal(n) => types[module.symbol_name(*n)].symbol(),
                crate::Symbol::Literal(s) => sym("lit", vec![Value::String(s.clone())]),
                crate::Symbol::CharClass(ranges) => class_symbol(ranges),
            }
        };
        let repeated = if let Some((_, separator)) = &atom.separated {
            let separator = reify_atoms(
                std::slice::from_ref(separator.as_ref()),
                module,
                types,
                syntax,
                layout,
                interrupt,
            )?
            .pop()
            .unwrap();
            let separators = if syntax {
                vec![layout.clone(), separator, layout.clone()]
            } else {
                vec![separator]
            };
            sym(
                if atom.repeat == "+" {
                    "iter-seps"
                } else {
                    "iter-star-seps"
                },
                vec![raw, Value::List(separators.into())],
            )
        } else {
            match atom.repeat.as_str() {
                "" => raw,
                "?" => sym("opt", vec![raw]),
                "+" | "*" if syntax => sym(
                    if atom.repeat == "+" {
                        "iter-seps"
                    } else {
                        "iter-star-seps"
                    },
                    vec![raw, Value::List(vec![layout.clone()].into())],
                ),
                "+" | "*" => sym(
                    if atom.repeat == "+" {
                        "iter"
                    } else {
                        "iter-star"
                    },
                    vec![raw],
                ),
                _ => return Err("This grammar repetition is not supported.".into()),
            }
        };

        let excepts: Vec<_> = atom.before_field.iter().map(condition_value).collect();
        let repeated = if excepts.is_empty() {
            repeated
        } else {
            sym("conditional", vec![repeated, Value::Set(excepts.into())])
        };
        let current = if atom.field.is_empty() {
            repeated
        } else {
            labelled(&atom.field, repeated)
        };
        let checks: Vec<_> = atom.conditions.iter().map(condition_value).collect();
        let current = if checks.is_empty() {
            current
        } else {
            sym("conditional", vec![current, Value::Set(checks.into())])
        };
        let bare = match parts(&current, "Symbol")? {
            ("label", [_, s]) => s,
            _ => &current,
        };
        if syntax
            && !symbols.is_empty()
            && !same(symbols.last().unwrap(), &layout)
            && !same(bare, &layout)
        {
            symbols.push(layout.clone());
        }
        symbols.push(current);
    }
    Ok(symbols)
}

fn association(value: &Value) -> Result<crate::Associativity, String> {
    match parts(value, "Associativity")? {
        ("left", []) => Ok(crate::Associativity::Left),
        ("right", []) => Ok(crate::Associativity::Right),
        ("non-assoc", []) => Ok(crate::Associativity::NonAssoc),
        _ => Err("This associativity is not supported.".into()),
    }
}

#[derive(Clone)]
enum Output {
    Transparent,
    Production(Value),
    Regular { production: Value, tail: bool },
}
/// A parser compiled from ordinary definition values. It retains no source snapshot.
pub(crate) struct PreparedGrammar {
    grammar: Grammar,
    start: Nonterminal,
    outputs: BTreeMap<crate::ProductionId, Output>,
}
struct Compiler<'a> {
    builder: crate::GrammarBuilder,
    definitions: &'a [(Value, Value)],
    symbols: Vec<(Value, Nonterminal)>,
    outputs: BTreeMap<crate::ProductionId, Output>,
    interrupt: &'a dyn Fn() -> bool,
}
impl Compiler<'_> {
    fn rule(
        &mut self,
        head: Nonterminal,
        sequence: Vec<crate::Symbol>,
        output: Output,
    ) -> Result<crate::ProductionId, String> {
        if self.outputs.len() >= MAX_PRODUCTIONS {
            return Err("The grammar has too many productions.".into());
        }
        let label = match &output {
            Output::Production(p) => match parts(p, "Production")?.1.first() {
                Some(def) => match parts(def, "Symbol")? {
                    ("label", [Value::String(label), _]) => label.as_str(),
                    _ => "",
                },
                None => "",
            },
            _ => "",
        };
        let p = self.builder.production(head, label, sequence);
        self.outputs.insert(p, output);
        Ok(p)
    }
    fn production(
        &mut self,
        nt: Nonterminal,
        def: &Value,
        p: &Value,
        depth: usize,
    ) -> Result<Vec<crate::ProductionId>, String> {
        checkpoint(self.interrupt)?;
        if depth > MAX_DEPTH {
            return Err("The grammar production nesting limit was exceeded.".into());
        }
        let (kind, fields) = parts(p, "Production")?;
        let Some(head) = fields.first() else {
            return Err("The production has no head.".into());
        };
        let bare = match parts(head, "Symbol")? {
            ("label", [Value::String(_), s]) => s,
            _ => head,
        };
        if !same(bare, def) {
            return Err("The production head does not match its definition.".into());
        }
        match (kind, fields) {
            ("prod", [_, Value::List(body), Value::Set(attrs)]) => {
                let mut assoc = None;
                for attr in attrs {
                    match parts(attr, "Attr")? {
                        ("bracket", []) | ("tag", [_]) => {}
                        ("assoc", [a]) if assoc.is_none() => assoc = Some(association(a)?),
                        _ => {
                            return Err("This grammar production attribute is not supported.".into())
                        }
                    }
                }
                let mut sequence = vec![];
                let mut conditions = Vec::new();
                for s in body {
                    let (inner, checks) = conditional_parts(s, self.definitions, self.interrupt)?;
                    let position = sequence.len();
                    sequence.push(self.symbol(inner, depth + 1)?);
                    for condition in checks {
                        conditions.push((position, condition));
                    }
                }
                let id = self.rule(nt, sequence, Output::Production(p.clone()))?;
                for (position, condition) in conditions {
                    self.builder.condition(id, position, condition);
                }
                // Attr::assoc remains metadata. Priorities.extract derives filters
                // from Production::associativity, not from these attributes.
                Ok(vec![id])
            }
            ("choice", [_, Value::Set(ps)]) => {
                if ps.is_empty() {
                    return Err("The grammar definition has no alternatives.".into());
                }
                let mut ids = vec![];
                for p in ps {
                    ids.extend(self.production(nt, def, p, depth + 1)?);
                }
                Ok(ids)
            }
            ("priority", [_, Value::List(ps)]) => {
                if ps.len() < 2 {
                    return Err("A grammar priority requires at least two levels.".into());
                }
                let mut levels = vec![];
                for p in ps {
                    levels.push(self.production(nt, def, p, depth + 1)?);
                }
                let all: Vec<_> = levels.iter().flatten().copied().collect();
                self.reject_repeated_recursion(&all, def)?;
                for (i, high) in levels.iter().enumerate() {
                    for low in &levels[i + 1..] {
                        for h in high {
                            for l in low {
                                checkpoint(self.interrupt)?;
                                self.builder.priority(*h, *l);
                            }
                        }
                    }
                }
                Ok(all)
            }
            ("associativity", [_, assoc, Value::Set(ps)]) => {
                let assoc = association(assoc)?;
                if ps.is_empty() {
                    return Err("An associativity group requires a production.".into());
                }
                let mut ids = vec![];
                for p in ps {
                    ids.extend(self.production(nt, def, p, depth + 1)?);
                }
                self.reject_repeated_recursion(&ids, def)?;
                self.builder.associativity(assoc, &ids);
                Ok(ids)
            }
            _ => Err("This grammar production is not supported.".into()),
        }
    }
    fn reject_repeated_recursion(
        &self,
        ids: &[crate::ProductionId],
        def: &Value,
    ) -> Result<(), String> {
        fn repeated(s: &Value, def: &Value, nested: bool) -> bool {
            if same(s, def) {
                return nested;
            }
            let Ok((kind, fields)) = parts(s, "Symbol") else {
                return false;
            };
            match (kind, fields) {
                ("label", [_, s]) => repeated(s, def, nested),
                ("iter" | "iter-star" | "opt", [s]) | ("iter-seps" | "iter-star-seps", [s, _]) => {
                    repeated(s, def, true)
                }
                _ => false,
            }
        }
        for id in ids {
            checkpoint(self.interrupt)?;
            if let Some(Output::Production(Value::Data { fields, .. })) = self.outputs.get(id) {
                if let Value::List(body) = &fields[1] {
                    if body.iter().any(|s| repeated(s, def, false)) {
                        return Err(
                            "Priority on repeated recursive symbols is not supported.".into()
                        );
                    }
                }
            }
        }
        Ok(())
    }
    fn symbol(&mut self, value: &Value, depth: usize) -> Result<crate::Symbol, String> {
        checkpoint(self.interrupt)?;
        if depth > MAX_DEPTH {
            return Err("The grammar symbol nesting limit was exceeded.".into());
        }
        let (name, fields) = parts(value, "Symbol")?;
        match (name, fields) {
            ("label", [Value::String(_), s]) => return self.symbol(s, depth + 1),
            ("lit", [Value::String(s)]) => return Ok(crate::Symbol::Literal(s.clone())),
            ("char-class", [Value::List(ranges)]) => {
                let mut result = vec![];
                for r in ranges {
                    checkpoint(self.interrupt)?;
                    result.push(character_range(r)?);
                }
                return Ok(crate::Symbol::CharClass(result));
            }
            _ => {}
        }
        if let Some((_, n)) = self.symbols.iter().find(|(s, _)| same(s, value)) {
            return Ok((*n).into());
        }
        if self.symbols.len() >= MAX_DEFINITIONS {
            return Err("The grammar has too many symbols.".into());
        }
        if matches!(
            name,
            "sort" | "lex" | "layouts" | "keywords" | "parameterized-sort" | "parameterized-lex"
        ) && !self.definitions.iter().any(|(s, _)| same(s, value))
        {
            if let Ok(requested) = SyntaxType::from_symbol(value) {
                if let Some((actual, _)) = self.definitions.iter().find(|(s, _)| {
                    SyntaxType::from_symbol(s)
                        .ok()
                        .is_some_and(|t| t.is_subtype_of(&requested))
                }) {
                    let actual = actual.clone();
                    return self.symbol(&actual, depth + 1);
                }
            }
        }
        let nt = self
            .builder
            .nonterminal(format!("$value{}", self.symbols.len()));
        self.symbols.push((value.clone(), nt));
        match (name, fields) {
            ("alt", [Value::Set(items)]) => {
                let mut branches = Vec::new();
                for item in items {
                    checkpoint(self.interrupt)?;
                    if branches.iter().any(|other| same(other, item)) {
                        continue;
                    }
                    branches.push(item.clone());
                    let (inner, checks) =
                        conditional_parts(item, self.definitions, self.interrupt)?;
                    let child = self.symbol(inner, depth + 1)?;
                    let id = self.rule(
                        nt,
                        vec![child],
                        Output::Regular {
                            production: data("Production", "regular", vec![value.clone()]),
                            tail: false,
                        },
                    )?;
                    for condition in checks {
                        self.builder.condition(id, 0, condition);
                    }
                }
            }
            ("conditional", [_, Value::Set(_)]) => {
                let (inner, checks) = conditional_parts(value, self.definitions, self.interrupt)?;
                let child = self.symbol(inner, depth + 1)?;
                let id = self.rule(nt, vec![child], Output::Transparent)?;
                for condition in checks {
                    self.builder.condition(id, 0, condition);
                }
            }
            ("empty", []) => {
                self.rule(
                    nt,
                    vec![],
                    Output::Regular {
                        production: data("Production", "regular", vec![value.clone()]),
                        tail: false,
                    },
                )?;
            }
            ("seq", [Value::List(items)]) => {
                let mut body = vec![];
                let mut conditions = vec![];
                for item in items {
                    let (inner, checks) =
                        conditional_parts(item, self.definitions, self.interrupt)?;
                    let position = body.len();
                    body.push(self.symbol(inner, depth + 1)?);
                    conditions.extend(checks.into_iter().map(|c| (position, c)));
                }
                let id = self.rule(
                    nt,
                    body,
                    Output::Regular {
                        production: data("Production", "regular", vec![value.clone()]),
                        tail: false,
                    },
                )?;
                for (position, condition) in conditions {
                    self.builder.condition(id, position, condition);
                }
            }
            ("iter" | "iter-star" | "opt", [inner]) => {
                let child = self.symbol(inner, depth + 1)?;
                let regular = data("Production", "regular", vec![value.clone()]);
                if name != "iter" {
                    self.rule(
                        nt,
                        vec![],
                        Output::Regular {
                            production: regular.clone(),
                            tail: false,
                        },
                    )?;
                }
                self.rule(
                    nt,
                    vec![child.clone()],
                    Output::Regular {
                        production: regular.clone(),
                        tail: false,
                    },
                )?;
                if name != "opt" {
                    // Use a nonempty tail for star. This avoids duplicate derivations.
                    let tail = if name == "iter-star" {
                        self.builder.nonterminal(format!("$tail{}", nt.0))
                    } else {
                        nt
                    };
                    if tail != nt {
                        self.rule(
                            tail,
                            vec![child.clone()],
                            Output::Regular {
                                production: regular.clone(),
                                tail: false,
                            },
                        )?;
                        self.rule(
                            tail,
                            vec![child.clone(), tail.into()],
                            Output::Regular {
                                production: regular.clone(),
                                tail: true,
                            },
                        )?;
                    }
                    self.rule(
                        nt,
                        vec![child, tail.into()],
                        Output::Regular {
                            production: regular,
                            tail: true,
                        },
                    )?;
                }
            }
            ("iter-seps" | "iter-star-seps", [inner, Value::List(separators)]) => {
                let child = self.symbol(inner, depth + 1)?;
                let regular = data("Production", "regular", vec![value.clone()]);
                let tail = if name == "iter-star-seps" {
                    self.builder.nonterminal(format!("$tail{}", nt.0))
                } else {
                    nt
                };
                if tail != nt {
                    self.rule(
                        nt,
                        vec![],
                        Output::Regular {
                            production: regular.clone(),
                            tail: false,
                        },
                    )?;
                }
                self.rule(
                    nt,
                    vec![child.clone()],
                    Output::Regular {
                        production: regular.clone(),
                        tail: false,
                    },
                )?;
                if tail != nt {
                    self.rule(
                        tail,
                        vec![child.clone()],
                        Output::Regular {
                            production: regular.clone(),
                            tail: false,
                        },
                    )?;
                }
                let mut sequence = vec![child];
                for s in separators {
                    sequence.push(self.symbol(s, depth + 1)?);
                }
                sequence.push(tail.into());
                self.rule(
                    nt,
                    sequence.clone(),
                    Output::Regular {
                        production: regular.clone(),
                        tail: true,
                    },
                )?;
                if tail != nt {
                    self.rule(
                        tail,
                        sequence,
                        Output::Regular {
                            production: regular,
                            tail: true,
                        },
                    )?;
                }
            }
            ("sort" | "lex" | "layouts" | "keywords", [Value::String(_)])
            | ("start", [_])
            | ("parameterized-sort" | "parameterized-lex", [Value::String(_), Value::List(_)]) => {
                let definition = self
                    .definitions
                    .iter()
                    .find(|(s, _)| same(s, value))
                    .map(|(_, d)| d.clone())
                    .ok_or("The grammar symbol has no definition.")?;
                self.production(nt, value, &definition, depth + 1)?;
            }
            _ => return Err(format!("Grammar symbol {name:?} is not supported.")),
        }
        Ok(nt.into())
    }
}

fn parameterized(value: &Value) -> Option<(&str, &[Value])> {
    match parts(value, "Symbol").ok()? {
        ("parameterized-sort" | "parameterized-lex", [Value::String(name), Value::List(args)]) => {
            Some((name, args))
        }
        _ => None,
    }
}

fn parameter_uses(
    value: &Value,
    uses: &mut Vec<Value>,
    interrupt: &dyn Fn() -> bool,
    depth: usize,
    remaining: &mut usize,
) -> Result<(), String> {
    checkpoint(interrupt)?;
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err("The grammar parameter expansion limit was exceeded.".into());
    }
    *remaining -= 1;
    if parameterized(value).is_some() && !uses.iter().any(|v| same(v, value)) {
        if uses.len() >= MAX_DEFINITIONS {
            return Err("The grammar has too many parameter instances.".into());
        }
        uses.push(value.clone());
    }
    match value {
        Value::Data {
            fields, keywords, ..
        } => {
            for child in fields {
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
            for child in keywords.values() {
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
        }
        Value::Node {
            children, keywords, ..
        } => {
            for child in children {
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
            for child in keywords.values() {
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
        }
        Value::Map(entries) => {
            for (key, child) in entries {
                parameter_uses(key, uses, interrupt, depth + 1, remaining)?;
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
        }
        Value::List(items) | Value::Set(items) | Value::Tuple(items) => {
            for child in items {
                parameter_uses(child, uses, interrupt, depth + 1, remaining)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn substitute_parameters(
    value: &Value,
    bindings: &[(&Value, &Value)],
    interrupt: &dyn Fn() -> bool,
    depth: usize,
    remaining: &mut usize,
) -> Result<Value, String> {
    checkpoint(interrupt)?;
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err("The grammar parameter expansion limit was exceeded.".into());
    }
    *remaining -= 1;
    if let Ok(("parameter", _)) = parts(value, "Symbol") {
        if let Some((_, actual)) = bindings.iter().find(|(formal, _)| same(formal, value)) {
            return Ok((*actual).clone());
        }
        return Err("A grammar parameter has no actual symbol.".into());
    }
    let mut result = value.clone();
    match &mut result {
        Value::Data {
            fields, keywords, ..
        } => {
            for child in fields.iter_mut() {
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
            for child in keywords.values_mut() {
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
        }
        Value::Node {
            children, keywords, ..
        } => {
            for child in children.iter_mut() {
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
            for child in keywords.values_mut() {
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
        }
        Value::List(items) | Value::Tuple(items) => {
            for child in items.iter_mut() {
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
        }
        Value::Set(items) => {
            let mut unique = Vec::new();
            for child in items.iter() {
                let child =
                    substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
                if !unique.iter().any(|other| same(other, &child)) {
                    unique.push(child);
                }
            }
            *items = unique.into();
        }
        Value::Map(entries) => {
            for (key, child) in entries.iter_mut() {
                *key = substitute_parameters(key, bindings, interrupt, depth + 1, remaining)?;
                *child = substitute_parameters(child, bindings, interrupt, depth + 1, remaining)?;
            }
        }
        _ => {}
    }
    Ok(result)
}

fn expand_parameters(
    definitions: &[(Value, Value)],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<(Value, Value)>, String> {
    if !definitions.iter().any(|(s, _)| parameterized(s).is_some()) {
        return Ok(definitions.to_vec());
    }
    let mut expanded = Vec::new();
    let mut uses = Vec::new();
    let mut remaining = MAX_TREE_NODES;
    for (symbol, production) in definitions {
        checkpoint(interrupt)?;
        if parameterized(symbol).is_none() {
            expanded.push((symbol.clone(), production.clone()));
            parameter_uses(production, &mut uses, interrupt, 0, &mut remaining)?;
        }
    }
    let mut cursor = 0;
    while cursor < uses.len() {
        checkpoint(interrupt)?;
        let actual = uses[cursor].clone();
        cursor += 1;
        let (name, arguments) = parameterized(&actual).unwrap();
        let mut found = false;
        for (formal, production) in definitions {
            let Some((template, parameters)) = parameterized(formal) else {
                continue;
            };
            if template != name {
                continue;
            }
            found = true;
            if parameters.len() != arguments.len() {
                return Err("The number of grammar arguments does not match the template.".into());
            }
            let bindings: Vec<_> = parameters.iter().zip(arguments).collect();
            let head = substitute_parameters(formal, &bindings, interrupt, 0, &mut remaining)?;
            let instance =
                substitute_parameters(production, &bindings, interrupt, 0, &mut remaining)?;
            parameter_uses(&instance, &mut uses, interrupt, 0, &mut remaining)?;
            if expanded.len() >= MAX_DEFINITIONS {
                return Err("The grammar has too many parameter instances.".into());
            }
            add_definition(&mut expanded, head, instance);
        }
        if !found {
            return Err(format!("Grammar template {name:?} has no definition."));
        }
    }
    Ok(expanded)
}

pub(crate) fn compile_module(
    module: &crate::grammar_module::GrammarDefinitions,
    interrupt: &dyn Fn() -> bool,
) -> Result<(Grammar, BTreeMap<String, Nonterminal>), String> {
    let (types, definitions) = definition_values(module, interrupt).map_err(|d| {
        if d.kind == "Interrupted" {
            "Interrupted".into()
        } else {
            d.message
        }
    })?;
    let Value::Map(definitions) = definitions else {
        unreachable!()
    };
    let definitions = expand_parameters(&definitions, interrupt)?;
    let mut c = Compiler {
        builder: crate::GrammarBuilder::new(),
        definitions: &definitions,
        symbols: vec![],
        outputs: BTreeMap::new(),
        interrupt,
    };
    let mut symbols = BTreeMap::new();
    for (name, ty) in types {
        let crate::Symbol::Nonterminal(nt) = c.symbol(&ty.symbol(), 0)? else {
            return Err("A grammar start must be a nonterminal.".into());
        };
        symbols.insert(name, nt);
    }
    let start = module
        .declarations
        .iter()
        .filter(|d| d.parameters.is_empty())
        .find(|d| d.kind == "start")
        .or_else(|| module.declarations.iter().find(|d| d.parameters.is_empty()))
        .and_then(|d| symbols.get(&d.name))
        .copied()
        .ok_or("The grammar module has no closed nonterminal entry.")?;
    checkpoint(interrupt)?;
    let grammar = c.builder.build(start).map_err(|e| e.to_string())?;
    checkpoint(interrupt)?;
    Ok((grammar, symbols))
}

pub(crate) fn prepare(
    symbol: &Value,
    definitions: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<PreparedGrammar, String> {
    checkpoint(interrupt)?;
    let Value::Map(definitions) = definitions else {
        return Err("Grammar definitions require a map.".into());
    };
    if definitions.len() > MAX_DEFINITIONS {
        return Err("The grammar has too many definitions.".into());
    }
    for (i, (key, _)) in definitions.iter().enumerate() {
        checkpoint(interrupt)?;
        if definitions[..i].iter().any(|(s, _)| same(s, key)) {
            return Err("The grammar contains duplicate definition keys.".into());
        }
    }
    let definitions = expand_parameters(definitions, interrupt)?;
    let mut c = Compiler {
        builder: crate::GrammarBuilder::new(),
        definitions: &definitions,
        symbols: vec![],
        outputs: BTreeMap::new(),
        interrupt,
    };
    let start = match c.symbol(symbol, 0)? {
        crate::Symbol::Nonterminal(n) => n,
        _ => return Err("Parsing requires a nonterminal start symbol.".into()),
    };
    checkpoint(interrupt)?;
    let grammar = c.builder.build(start).map_err(|e| e.to_string())?;
    checkpoint(interrupt)?;
    Ok(PreparedGrammar {
        grammar,
        start,
        outputs: c.outputs,
    })
}
fn diagnostic(source: &Source, span: Span, message: String) -> Diagnostic {
    let kind = if message == "Interrupted" {
        "Interrupted"
    } else {
        "UnsupportedOperation"
    };
    Diagnostic::at(source, span, kind, message)
}
fn parse_diagnostic(error: crate::ParseError) -> Diagnostic {
    Diagnostic {
        kind: if error.kind == crate::ParseErrorKind::Interrupted {
            "Interrupted"
        } else {
            "ParseError"
        }
        .into(),
        message: error.to_string(),
        location: error.location,
    }
}

impl PreparedGrammar {
    pub(crate) fn parse(
        &self,
        source: &str,
        input: &str,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Value, Diagnostic> {
        let forest = self
            .grammar
            .parse_start(self.start, source, input, interrupt)
            .map_err(parse_diagnostic)?;
        let mut converter = Converter {
            forest: &forest,
            outputs: &self.outputs,
            interrupt,
            active: vec![false; forest.nodes().len()],
            count: 0,
        };
        converter.tree(forest.root(), 0)
    }
}
struct Converter<'a> {
    forest: &'a crate::ParseForest,
    outputs: &'a BTreeMap<crate::ProductionId, Output>,
    interrupt: &'a dyn Fn() -> bool,
    active: Vec<bool>,
    count: usize,
}
impl Converter<'_> {
    fn error(&self, span: Span, kind: &str, message: &str) -> Diagnostic {
        Diagnostic::at(self.forest.source(), span, kind, message)
    }
    fn tree(&mut self, root: crate::NodeId, _: usize) -> Result<Value, Diagnostic> {
        let mut pending = vec![(root, false, 0usize)];
        let mut values = Vec::new();
        while let Some((id, finish, depth)) = pending.pop() {
            let node = self.forest.node(id);
            if (self.interrupt)() {
                return Err(self.error(
                    node.span,
                    "Interrupted",
                    "Tree conversion was interrupted.",
                ));
            }
            if !finish {
                if depth > 64 || self.count >= MAX_TREE_NODES {
                    return Err(self.error(
                        node.span,
                        "UnsupportedOperation",
                        "The tree conversion limit was exceeded.",
                    ));
                }
                self.count += 1;
                match &node.kind {
                    crate::NodeKind::Character(c) => values.push(data(
                        "Tree",
                        "char",
                        vec![Value::Integer((*c as u32).into())],
                    )),
                    crate::NodeKind::Literal(text) => {
                        let symbols = text.chars().map(|c| class_symbol(&[(c, c)])).collect();
                        let children = text
                            .chars()
                            .map(|c| data("Tree", "char", vec![Value::Integer((c as u32).into())]))
                            .collect();
                        values.push(data(
                            "Tree",
                            "appl",
                            vec![
                                prod(sym("lit", vec![Value::String(text.clone())]), symbols),
                                Value::List(children),
                            ],
                        ));
                    }
                    crate::NodeKind::Nonterminal { alternatives, .. } => {
                        if self.active[id.0] {
                            return Err(self.error(
                                node.span,
                                "UnsupportedOperation",
                                "Cyclic parse trees are not supported.",
                            ));
                        }
                        if alternatives.len() != 1 {
                            return Err(self.error(
                                node.span,
                                "Ambiguity",
                                "The input has more than one parse tree.",
                            ));
                        }
                        self.active[id.0] = true;
                        let alternative = &alternatives[0];
                        let output = &self.outputs[&alternative.production];
                        pending.push((id, true, depth));
                        for (index, child) in alternative.children.iter().enumerate().rev() {
                            let transparent = matches!(output, Output::Transparent)
                                || (matches!(output, Output::Regular { tail: true, .. })
                                    && index + 1 == alternative.children.len());
                            pending.push((*child, false, depth + usize::from(!transparent)));
                        }
                    }
                }
                continue;
            }
            self.active[id.0] = false;
            let alternative = &node.alternatives()[0];
            let mut children = values.split_off(values.len() - alternative.children.len());
            let output = self.outputs[&alternative.production].clone();
            if matches!(output, Output::Transparent) {
                if children.len() != 1 {
                    return Err(self.error(
                        node.span,
                        "UnsupportedGrammar",
                        "A conditional symbol has invalid children.",
                    ));
                }
                values.push(children.pop().unwrap());
                continue;
            }
            let production = match output {
                Output::Production(p) => p,
                Output::Regular { production, tail } => {
                    if tail {
                        let Value::Data { mut fields, .. } = children.pop().unwrap() else {
                            unreachable!()
                        };
                        let Value::List(args) = fields.pop().unwrap() else {
                            unreachable!()
                        };
                        children.extend(args);
                    }
                    production
                }
                Output::Transparent => unreachable!(),
            };
            let mut value = data(
                "Tree",
                "appl",
                vec![production, Value::List(children.into())],
            );
            let location = self.forest.source().location(node.span).unwrap();
            let base = crate::location::SourceLocationValue::parse(self.forest.source().name())
                .map_err(|e| self.error(node.span, e.kind, &e.message))?;
            let int = |n: usize| Value::Integer(n.into());
            let location = base
                .call(&[
                    int(location.offset),
                    int(location.length),
                    Value::Tuple(vec![int(location.begin.line), int(location.begin.column)].into()),
                    Value::Tuple(vec![int(location.end.line), int(location.end.column)].into()),
                ])
                .map_err(|e| self.error(node.span, e.kind, &e.message))?;
            if let Value::Data { keywords, .. } = &mut value {
                keywords.insert("src".into(), Value::Location(Box::new(location)));
            }
            values.push(value);
        }
        Ok(values.pop().expect("A parsed root has a value."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyword_expansion_handles_cycles_and_interruption() {
        use std::cell::Cell;
        let key = sym("keywords", vec![Value::String("Cycle".into())]);
        let definition = data(
            "Production",
            "choice",
            vec![
                key.clone(),
                Value::Set(
                    vec![
                        prod(key.clone(), vec![key.clone()]),
                        prod(
                            key.clone(),
                            vec![sym("lit", vec![Value::String("if".into())])],
                        ),
                    ]
                    .into(),
                ),
            ],
        );
        let definitions = vec![(key.clone(), definition)];
        assert_eq!(
            keyword_exclusions(&key, &definitions, &|| false).unwrap(),
            vec![crate::Condition::Exclude("if".into())]
        );
        let polls = Cell::new(0);
        let error = keyword_exclusions(&key, &definitions, &|| {
            polls.set(polls.get() + 1);
            polls.get() >= 2
        })
        .unwrap_err();
        assert_eq!(error, "Interrupted");
    }
    #[test]
    fn parameter_expansion_stops_during_specialization() {
        use std::cell::Cell;
        let (_, definitions) = declarations("test:///parameter-budget", "module Budget lexical Digit=[0-9]; syntax Grow[&T]=grow: Grow[Grow[&T]]; syntax Root=Grow[Digit];", &||false).unwrap();
        let Value::Map(definitions) = definitions else {
            panic!()
        };
        let polls = Cell::new(0);
        let error = expand_parameters(&definitions, &|| {
            polls.set(polls.get() + 1);
            polls.get() >= 200
        })
        .unwrap_err();
        assert_eq!(error, "Interrupted");
        assert_eq!(polls.get(), 200);
    }
    const EXPR: &str = "module Example lexical IntegerLiteral=[0-9]+; start syntax Exp=number: IntegerLiteral | add: Exp \"+\" Exp;";
    fn load(code: &str, name: &str) -> (Value, Value) {
        let (types, definitions) = declarations("test:///grammar", code, &|| false).unwrap();
        (types[name].symbol(), definitions)
    }
    fn parse(code: &str, name: &str, input: &str) -> Value {
        let (s, d) = load(code, name);
        prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", input, &|| false)
            .unwrap()
    }
    fn fields(v: &Value) -> &[Value] {
        match v {
            Value::Data { fields, .. } => fields,
            _ => panic!("Expected data."),
        }
    }
    fn args(v: &Value) -> &[Value] {
        match &fields(v)[1] {
            Value::List(xs) => xs,
            _ => panic!("Expected tree arguments."),
        }
    }
    fn yield_text(v: &Value) -> String {
        match v {
            Value::Data {
                constructor,
                fields,
                ..
            } if constructor == "char" => {
                use num_traits::ToPrimitive;
                let Value::Integer(n) = &fields[0] else {
                    panic!()
                };
                char::from_u32(n.to_u32().unwrap()).unwrap().to_string()
            }
            _ => args(v).iter().map(yield_text).collect(),
        }
    }
    fn located(production: Value, children: Vec<Value>, offset: usize, length: usize) -> Value {
        let base = crate::location::SourceLocationValue::parse("test:///input").unwrap();
        let int = |n: usize| Value::Integer(n.into());
        let loc = base
            .call(&[
                int(offset),
                int(length),
                Value::Tuple(vec![int(1), int(offset)].into()),
                Value::Tuple(vec![int(1), int(offset + length)].into()),
            ])
            .unwrap();
        let mut tree = data(
            "Tree",
            "appl",
            vec![production, Value::List(children.into())],
        );
        let Value::Data { keywords, .. } = &mut tree else {
            unreachable!()
        };
        keywords.insert("src".into(), Value::Location(Box::new(loc)));
        tree
    }
    #[test]
    fn syntax_type_symbols_round_trip() {
        let types = [
            SyntaxType::Sort("Exp".into()),
            SyntaxType::Lex("Digits".into()),
            SyntaxType::Layouts("WS".into()),
            SyntaxType::Start(Box::new(SyntaxType::Sort("Exp".into()))),
            SyntaxType::Iter(Box::new(SyntaxType::Lex("Digits".into())), true),
            SyntaxType::Iter(Box::new(SyntaxType::Lex("Digits".into())), false),
            SyntaxType::Optional(Box::new(SyntaxType::Sort("Exp".into()))),
        ];
        for ty in types {
            assert_eq!(SyntaxType::from_symbol(&ty.symbol()).unwrap(), ty);
        }
        assert_eq!(
            SyntaxType::from_symbol(&sym("lit", vec![Value::String("x".into())])).unwrap(),
            SyntaxType::Literal("x".into())
        );
    }
    #[test]
    fn declarations_match_jvm_uptr_shape() {
        // Pinned ReferenceProbe: (#Exp).definitions with EXPR declarations.
        let (_, actual) = load(EXPR, "Exp");
        let lex = SyntaxType::Lex("IntegerLiteral".into()).symbol();
        let exp = SyntaxType::Sort("Exp".into()).symbol();
        let layout = SyntaxType::Layouts("$default$".into()).symbol();
        let start = sym("start", vec![exp.clone()]);
        let empty = sym("empty", vec![]);
        let expected = Value::Map(
            vec![
                (
                    lex.clone(),
                    choice(
                        lex.clone(),
                        vec![prod(
                            lex.clone(),
                            vec![sym("iter", vec![class_symbol(&[('0', '9')])])],
                        )],
                    ),
                ),
                (
                    exp.clone(),
                    choice(
                        exp.clone(),
                        vec![
                            prod(labelled("number", exp.clone()), vec![lex]),
                            prod(
                                labelled("add", exp.clone()),
                                vec![
                                    exp.clone(),
                                    layout.clone(),
                                    sym("lit", vec![Value::String("+".into())]),
                                    layout.clone(),
                                    exp.clone(),
                                ],
                            ),
                        ],
                    ),
                ),
                (
                    layout.clone(),
                    choice(layout.clone(), vec![prod(layout.clone(), vec![])]),
                ),
                (
                    empty.clone(),
                    choice(empty.clone(), vec![prod(empty, vec![])]),
                ),
                (
                    start.clone(),
                    choice(
                        start.clone(),
                        vec![prod(
                            start,
                            vec![layout.clone(), labelled("top", exp), layout],
                        )],
                    ),
                ),
            ]
            .into(),
        );
        assert!(same(&actual, &expected), "{}", actual.display());
    }
    #[test]
    fn lexical_tree_matches_jvm_normalization_and_locations() {
        // Pinned ReferenceProbe: parse(#IntegerLiteral,"12",|test:///input|).
        let tree = parse(EXPR, "IntegerLiteral", "12");
        let repeat = sym("iter", vec![class_symbol(&[('0', '9')])]);
        let regular = located(
            data("Production", "regular", vec![repeat.clone()]),
            vec![
                data("Tree", "char", vec![Value::Integer(49.into())]),
                data("Tree", "char", vec![Value::Integer(50.into())]),
            ],
            0,
            2,
        );
        let expected = located(
            prod(
                SyntaxType::Lex("IntegerLiteral".into()).symbol(),
                vec![repeat],
            ),
            vec![regular],
            0,
            2,
        );
        assert!(same(&tree, &expected), "{}", tree.display());
    }
    #[test]
    fn expression_retains_literals_labels_and_empty_layout() {
        let tree = parse(EXPR, "Exp", "12+3");
        assert_eq!(yield_text(&tree), "12+3");
        assert!(same(
            &fields(&fields(&tree)[0])[0],
            &labelled("add", SyntaxType::Sort("Exp".into()).symbol())
        ));
        assert_eq!(args(&tree).len(), 5);
        assert!(args(&args(&tree)[1]).is_empty());
        let literal = &args(&tree)[2];
        let Value::Data { keywords, .. } = literal else {
            panic!()
        };
        assert!(
            keywords.is_empty(),
            "The JVM does not annotate literal trees by default."
        );
        assert_eq!(yield_text(literal), "+");
    }
    #[test]
    fn expression_tree_matches_complete_jvm_value() {
        // Pinned ReferenceProbe: parse(#Exp,"12+3",|test:///input|).
        let exp = SyntaxType::Sort("Exp".into()).symbol();
        let lex = SyntaxType::Lex("IntegerLiteral".into()).symbol();
        let layout = SyntaxType::Layouts("$default$".into()).symbol();
        let repeat = sym("iter", vec![class_symbol(&[('0', '9')])]);
        let number = |text: &str, offset: usize| {
            let chars = text
                .chars()
                .map(|c| data("Tree", "char", vec![Value::Integer((c as u32).into())]))
                .collect();
            let regular = located(
                data("Production", "regular", vec![repeat.clone()]),
                chars,
                offset,
                text.len(),
            );
            let lexical = located(
                prod(lex.clone(), vec![repeat.clone()]),
                vec![regular],
                offset,
                text.len(),
            );
            located(
                prod(labelled("number", exp.clone()), vec![lex.clone()]),
                vec![lexical],
                offset,
                text.len(),
            )
        };
        let literal = sym("lit", vec![Value::String("+".into())]);
        let literal_tree = data(
            "Tree",
            "appl",
            vec![
                prod(literal.clone(), vec![class_symbol(&[('+', '+')])]),
                Value::List(vec![data("Tree", "char", vec![Value::Integer(43.into())])].into()),
            ],
        );
        let expected = located(
            prod(
                labelled("add", exp.clone()),
                vec![
                    exp.clone(),
                    layout.clone(),
                    literal,
                    layout.clone(),
                    exp.clone(),
                ],
            ),
            vec![
                number("12", 0),
                located(prod(layout.clone(), vec![]), vec![], 2, 0),
                literal_tree,
                located(prod(layout, vec![]), vec![], 3, 0),
                number("3", 3),
            ],
            0,
            4,
        );
        assert!(same(&parse(EXPR, "Exp", "12+3"), &expected));
    }
    #[test]
    fn unsupported_declaration_reports_its_own_location() {
        let code = "module M\nsyntax A=Unknown;";
        let error = declarations("test:///grammar", code, &|| false).unwrap_err();
        assert_eq!(error.kind, "UnsupportedOperation");
        assert_eq!(error.location.offset, 18);
        assert_eq!(error.location.begin.line, 2);
    }
    #[test]
    fn long_flat_lists_do_not_use_the_rust_call_stack() {
        let (symbol, defs) = load("module M lexical A=[a]+;", "A");
        let tree = prepare(&symbol, &defs, &|| false)
            .unwrap()
            .parse("test:///input", &"a".repeat(MAX_DEPTH + 1), &|| false)
            .unwrap();
        assert_eq!(yield_text(&tree), "a".repeat(MAX_DEPTH + 1));
    }
    #[test]
    fn explicit_layout_and_start_wrapper_are_preserved() {
        let code = format!("{EXPR} layout WS=[\\ \\t\\n]*;");
        let tree = parse(&code, "Exp", "12 + 3");
        assert_eq!(yield_text(&tree), "12 + 3");
        assert_eq!(yield_text(&args(&tree)[1]), " ");
        let (symbol, defs) = load(&code, "Exp");
        let start = sym("start", vec![symbol]);
        let tree = prepare(&start, &defs, &|| false)
            .unwrap()
            .parse("test:///input", " 12 ", &|| false)
            .unwrap();
        assert_eq!(args(&tree).len(), 3);
        assert_eq!(yield_text(&tree), " 12 ");
        assert!(same(&fields(&fields(&tree)[0])[0], &start));
    }
    #[test]
    fn repetition_and_optional_do_not_expose_engine_helpers() {
        for (op, input, count) in [
            ("+", "aaa", 3),
            ("*", "", 0),
            ("*", "aaa", 3),
            ("?", "", 0),
            ("?", "a", 1),
        ] {
            let code = format!("module M lexical A=[a]{op};");
            let tree = parse(&code, "A", input);
            assert_eq!(yield_text(&tree), input);
            assert_eq!(args(&args(&tree)[0]).len(), count);
            assert_eq!(
                parts(&fields(&args(&tree)[0])[0], "Production").unwrap().0,
                "regular"
            );
        }
        let tree = parse(
            "module M layout WS=[\\ ]*; syntax Word=\"x\"; syntax Words=Word+;",
            "Words",
            "x x x",
        );
        assert_eq!(yield_text(&tree), "x x x");
        assert_eq!(args(&args(&tree)[0]).len(), 5);
    }
    #[test]
    fn character_ranges_are_normalized() {
        let (_, defs) = load("module M lexical A=[cba-cb];", "A");
        let Value::Map(xs) = defs else { panic!() };
        let def = xs
            .iter()
            .find(|(s, _)| same(s, &SyntaxType::Lex("A".into()).symbol()))
            .unwrap();
        let expected = choice(
            def.0.clone(),
            vec![prod(def.0.clone(), vec![class_symbol(&[('a', 'c')])])],
        );
        assert!(same(&def.1, &expected));
    }
    #[test]
    fn reified_environment_retains_unrelated_definitions() {
        // The pinned JVM includes Unrelated in both #Exp and #IntegerLiteral.
        let (_, defs) = load(&format!("{EXPR} syntax Unrelated=\"z\";"), "Exp");
        let Value::Map(xs) = defs else { panic!() };
        assert!(xs
            .iter()
            .any(|(s, _)| same(s, &SyntaxType::Sort("Unrelated".into()).symbol())));
    }
    #[test]
    fn retained_definitions_and_manually_built_definitions_are_executable() {
        let s = SyntaxType::Sort("A".into()).symbol();
        let old = Value::Map(
            vec![(
                s.clone(),
                choice(
                    s.clone(),
                    vec![prod(
                        s.clone(),
                        vec![sym("lit", vec![Value::String("a".into())])],
                    )],
                ),
            )]
            .into(),
        );
        let parser = prepare(&s, &old, &|| false).unwrap();
        let mut newer = match old.clone() {
            Value::Map(xs) => xs,
            _ => unreachable!(),
        };
        add_definition(
            &mut newer,
            s.clone(),
            prod(s.clone(), vec![sym("lit", vec![Value::String("b".into())])]),
        );
        assert!(parser.parse("test:///input", "a", &|| false).is_ok());
        assert_eq!(
            parser
                .parse("test:///input", "b", &|| false)
                .unwrap_err()
                .kind,
            "ParseError"
        );
        assert!(prepare(&s, &Value::Map(newer), &|| false)
            .unwrap()
            .parse("test:///input", "b", &|| false)
            .is_ok());
    }
    #[test]
    fn ambiguity_and_cycles_are_rejected() {
        let (s, d) = load(EXPR, "Exp");
        let error = prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", "1+2+3", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "Ambiguity");
        assert_eq!(error.location.source, "test:///input");
        let (s, d) = load("module M syntax A=A | ;", "A");
        let result = prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", "", &|| false);
        assert!(result.is_err());
    }
    #[test]
    fn errors_keep_input_locations() {
        let (s, d) = load(EXPR, "Exp");
        let error = prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", "12+?", &|| false)
            .unwrap_err();
        assert_eq!(error.kind, "ParseError");
        assert_eq!(error.location.offset, 3);
        assert_eq!(error.location.begin.column, 3);
    }
    #[test]
    fn unsupported_source_forms_and_definition_values_fail_explicitly() {
        for code in ["module M lexical A=[a] @ 2;", "module M syntax A=\"a\" !2;"] {
            assert!(
                declarations("test:///grammar", code, &|| false).is_err(),
                "{code}"
            );
        }
        let s = SyntaxType::Sort("A".into()).symbol();
        assert!(prepare(&s, &Value::Map(vec![].into()), &|| false).is_err());
        assert!(prepare(&s, &Value::List(vec![].into()), &|| false).is_err());
        let d = Value::Map(
            vec![(
                s.clone(),
                choice(
                    s.clone(),
                    vec![data("Production", "regular", vec![s.clone()])],
                ),
            )]
            .into(),
        );
        assert!(prepare(&s, &d, &|| false).is_err());
    }
    #[test]
    fn prepare_parse_declarations_and_conversion_are_interruptible() {
        let (s, d) = load(EXPR, "Exp");
        assert_eq!(prepare(&s, &d, &|| true).err().unwrap(), "Interrupted");
        assert_eq!(
            declarations("test:///grammar", EXPR, &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        let parser = prepare(&s, &d, &|| false).unwrap();
        assert_eq!(
            parser
                .parse("test:///input", "12+3", &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        let calls = std::cell::Cell::new(0usize);
        parser
            .parse("test:///input", "12+3", &|| {
                calls.set(calls.get() + 1);
                false
            })
            .unwrap();
        let total = calls.get();
        calls.set(0);
        let error = parser
            .parse("test:///input", "12+3", &|| {
                calls.set(calls.get() + 1);
                calls.get() >= total
            })
            .unwrap_err();
        assert_eq!(error.kind, "Interrupted");
        assert_eq!(error.message, "Tree conversion was interrupted.");
    }
    #[test]
    fn unicode_tree_locations_count_scalars_and_preserve_lines() {
        let tree = parse("module M lexical A=[\\U01f600\\n]+;", "A", "😀\n😀");
        assert_eq!(yield_text(&tree), "😀\n😀");
        let Value::Data { keywords, .. } = &tree else {
            panic!()
        };
        let Value::Location(location) = &keywords["src"] else {
            panic!()
        };
        assert_eq!(location.display(), "|test:///input|(0,3,<1,0>,<2,1>)");
    }
    #[test]
    fn repeated_declarations_merge_without_duplicate_ambiguity() {
        let tree = parse("module M syntax A=\"a\"; syntax A=\"a\" | \"b\";", "A", "a");
        assert_eq!(yield_text(&tree), "a");
    }
}

fn condition_value(condition: &crate::Condition) -> Value {
    use crate::Condition::*;
    let (name, symbol) = match condition {
        Follow(ranges) => ("follow", Some(class_symbol(ranges))),
        NotFollow(ranges) => ("not-follow", Some(class_symbol(ranges))),
        Precede(ranges) => ("precede", Some(class_symbol(ranges))),
        NotPrecede(ranges) => ("not-precede", Some(class_symbol(ranges))),
        Except(label) => ("except", Some(Value::String(label.clone()))),
        ExcludeKeywords { name, .. } => (
            "delete",
            Some(sym("keywords", vec![Value::String(name.clone())])),
        ),
        ExcludeClass(ranges) => ("delete", Some(class_symbol(ranges))),
        Exclude(text) => (
            "delete",
            Some(sym("lit", vec![Value::String(text.clone())])),
        ),
        FollowText(text) => (
            "follow",
            Some(sym("lit", vec![Value::String(text.clone())])),
        ),
        NotFollowText(text) => (
            "not-follow",
            Some(sym("lit", vec![Value::String(text.clone())])),
        ),
        PrecedeText(text) => (
            "precede",
            Some(sym("lit", vec![Value::String(text.clone())])),
        ),
        NotPrecedeText(text) => (
            "not-precede",
            Some(sym("lit", vec![Value::String(text.clone())])),
        ),
        BeginLine => ("begin-of-line", None),
        EndLine => ("end-of-line", None),
    };
    data("Condition", name, symbol.into_iter().collect())
}
// Keywords.rsc expands only keyword aliases with one-symbol alternatives.
// ParserGenerator.rsc emits deletion filters for literal and class operands.
fn keyword_exclusions(
    initial: &Value,
    definitions: &[(Value, Value)],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<crate::Condition>, String> {
    let mut todo = vec![initial.clone()];
    let mut seen = BTreeSet::new();
    let mut checks = Vec::new();
    let mut remaining = MAX_TREE_NODES;
    while let Some(symbol) = todo.pop() {
        checkpoint(interrupt)?;
        match parts(&symbol, "Symbol")? {
            ("keywords", [Value::String(name)]) => {
                if !seen.insert(name.clone()) {
                    continue;
                }
                if seen.len() > MAX_DEFINITIONS {
                    return Err("The grammar has too many keyword definitions.".into());
                }
                let (_, definition) = definitions
                    .iter()
                    .find(|(key, _)| same(key, &symbol))
                    .ok_or("The excluded keyword symbol has no definition.")?;
                let ("choice", [_, Value::Set(alternatives)]) = parts(definition, "Production")?
                else {
                    return Err("A keyword definition must be a choice production.".into());
                };
                for alternative in alternatives {
                    checkpoint(interrupt)?;
                    if remaining == 0 {
                        return Err("The keyword expansion limit was exceeded.".into());
                    }
                    remaining -= 1;
                    if let ("prod", [_, Value::List(body), Value::Set(_)]) =
                        parts(alternative, "Production")?
                    {
                        if let [child] = body.as_slice() {
                            todo.push(child.clone());
                        }
                    }
                }
            }
            ("lit", [Value::String(text)]) => checks.push(crate::Condition::Exclude(text.clone())),
            ("char-class", [Value::List(ranges)]) => checks.push(crate::Condition::ExcludeClass(
                ranges
                    .iter()
                    .map(character_range)
                    .collect::<Result<_, _>>()?,
            )),
            ("cilit", _) => {
                return Err("Case-insensitive keyword exclusions are not supported.".into())
            }
            // The pinned generator emits no filter for sort, lex, or regular operands.
            _ => {}
        }
    }
    checks.sort();
    checks.dedup();
    Ok(checks)
}

fn conditional_parts<'a>(
    value: &'a Value,
    definitions: &[(Value, Value)],
    interrupt: &dyn Fn() -> bool,
) -> Result<(&'a Value, Vec<crate::Condition>), String> {
    let (kind, fields) = parts(value, "Symbol")?;
    if let ("label", [_, inner]) = (kind, fields) {
        return conditional_parts(inner, definitions, interrupt);
    }
    if let ("conditional", [inner, Value::Set(conditions)]) = (kind, fields) {
        let mut checks = Vec::new();
        for condition in conditions {
            let (name, fields) = parts(condition, "Condition")?;
            if fields.is_empty() && matches!(name, "begin-of-line" | "end-of-line") {
                checks.push(if name == "begin-of-line" {
                    crate::Condition::BeginLine
                } else {
                    crate::Condition::EndLine
                });
                continue;
            }
            let [operand] = fields else {
                return Err("Invalid grammar condition.".into());
            };
            if let ("except", Value::String(label)) = (name, operand) {
                checks.push(crate::Condition::Except(label.clone()));
                continue;
            }
            let (kind, fields) = parts(operand, "Symbol")?;
            let check = match (kind, fields) {
                ("keywords", [Value::String(_)]) if name == "delete" => {
                    checks.extend(keyword_exclusions(operand, definitions, interrupt)?);
                    continue;
                }
                ("lit", [Value::String(text)]) => match name {
                    "follow" => crate::Condition::FollowText(text.clone()),
                    "not-follow" => crate::Condition::NotFollowText(text.clone()),
                    "delete" => crate::Condition::Exclude(text.clone()),
                    "precede" => crate::Condition::PrecedeText(text.clone()),
                    "not-precede" => crate::Condition::NotPrecedeText(text.clone()),
                    _ => return Err("This literal condition is not supported.".into()),
                },
                ("char-class", [Value::List(ranges)]) => {
                    use num_traits::ToPrimitive;
                    let mut result = Vec::new();
                    for range in ranges {
                        let ("range", [Value::Integer(a), Value::Integer(b)]) =
                            parts(range, "CharRange")?
                        else {
                            return Err("Invalid condition range.".into());
                        };
                        result.push((
                            a.to_u32()
                                .and_then(char::from_u32)
                                .ok_or("Invalid range.")?,
                            b.to_u32()
                                .and_then(char::from_u32)
                                .ok_or("Invalid range.")?,
                        ));
                    }
                    match name {
                        "follow" => crate::Condition::Follow(result),
                        "not-follow" => crate::Condition::NotFollow(result),
                        "precede" => crate::Condition::Precede(result),
                        "not-precede" => crate::Condition::NotPrecede(result),
                        "delete" => crate::Condition::ExcludeClass(result),
                        _ => return Err("This class condition is not supported.".into()),
                    }
                }
                _ => return Err("This condition operand is not supported.".into()),
            };
            checks.push(check);
        }
        let (inner, mut more) = conditional_parts(inner, definitions, interrupt)?;
        checks.append(&mut more);
        Ok((inner, checks))
    } else {
        Ok((value, Vec::new()))
    }
}
