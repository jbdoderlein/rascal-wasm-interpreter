//! Immutable UPTR grammar values. Reference: ParseTree.rsc and TypeReifier.java.
//!
//! Support named syntax, lexical, and layout symbols, alternatives, literals,
//! character classes, sequences, repetition, optional symbols, and start wrappers.
//! Support fields, precedence, normalized associativity groups, and parameterized templates.
//! Support label exclusions and selected lexical conditions. Reject character-class difference.
//! Definitions contain no source snapshots or session references.
use crate::{value::Value, Diagnostic, Grammar, Nonterminal, Source, Span};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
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
            // NonTerminalType.isSubtypeOfNonTerminal checks the parameter bound, `Tree`.
            (_, Parameter(_)) => true,
            (CharClass(a), CharClass(b)) => a
                .iter()
                .all(|&(from, to)| b.iter().any(|&(first, last)| first <= from && to <= last)),
            (Layouts(_), Layouts(_)) => true,
            (
                Sort(a) | Lex(a) | Layouts(a) | Keywords(a),
                Sort(b) | Lex(b) | Layouts(b) | Keywords(b),
            ) => a == b,
            // NonTerminalType.isSubtypeOfNonTerminal compares parameterized sorts with SymbolAdapter.isEqual.
            (Parameterized(a, aa, _), Parameterized(b, ba, _)) => a == b && aa == ba,
            (Start(a), Start(b)) | (Optional(a), Optional(b)) => a.is_subtype_of(b),
            (Iter(a, ap), Iter(b, bp)) => (*ap || !*bp) && a.is_subtype_of(b),
            (Separated(a, aseps, ap), Separated(b, bseps, bp)) => {
                // NonTerminalType compares the explicit separator when layout surrounds it.
                let asep = aseps.get(usize::from(aseps.len() == 3));
                let bsep = bseps.get(usize::from(bseps.len() == 3));
                (*ap || !*bp)
                    && a.is_subtype_of(b)
                    && match (asep, bsep) {
                        (Some(a), Some(b)) => a.is_subtype_of(b),
                        (None, None) => true,
                        _ => false,
                    }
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
            Self::CharClass(ranges) => print_symbol(&class_symbol(ranges), false),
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
                );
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
                );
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
fn data(datatype: &'static str, constructor: &'static str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: crate::name::Name::fixed(datatype),
        constructor: crate::name::Name::fixed(constructor),
        fields: fields.into(),
        arguments: Default::default(),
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
const MAX_TREE_NODES: usize = 1_000_000;
fn checkpoint(interrupt: &dyn Fn() -> bool) -> Result<(), String> {
    if interrupt() {
        Err("Interrupted".into())
    } else {
        Ok(())
    }
}
fn sym(name: &'static str, fields: Vec<Value>) -> Value {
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
        checkpoint(interrupt).map_err(fail)?;
        let def = types[&declaration.name].symbol();
        let syntax = matches!(declaration.kind.as_str(), "syntax" | "start");
        let mut levels = vec![];
        for level in &declaration.levels {
            let mut entries: Vec<(Option<usize>, Value)> = vec![];
            for rule in level {
                // Productions.rsc converts a sole unmodified empty symbol to an empty body.
                let symbols = if matches!(rule.atoms.as_slice(), [atom] if atom.empty && atom.unmodified())
                {
                    vec![]
                } else {
                    reify_atoms(&rule.atoms, &module, &types, syntax, &layout, interrupt)
                        .map_err(fail)?
                };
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
                    "assoc" | "left" => Some(data("Associativity", "left", vec![])),
                    "right" => Some(data("Associativity", "right", vec![])),
                    "non-assoc" => Some(data("Associativity", "non-assoc", vec![])),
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

fn is_layout_symbol(symbol: &Value) -> bool {
    matches!(parts(symbol, "Symbol"), Ok(("layouts", _)))
}

fn separator_has_layout(separator: &Value) -> bool {
    if let Ok(("seq", [Value::List(items)])) = parts(separator, "Symbol") {
        if let [first, _, last] = items.as_slice() {
            return is_layout_symbol(first) || is_layout_symbol(last);
        }
    }
    is_layout_symbol(separator)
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
                crate::Symbol::Literal(s) => sym(
                    if atom.case_insensitive {
                        "cilit"
                    } else {
                        "lit"
                    },
                    vec![Value::String(s.clone())],
                ),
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
            // Layout.rsc keeps a separator with explicit layout at its boundary.
            let separators = if syntax && !separator_has_layout(&separator) {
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
        if syntax
            && symbols
                .last()
                .is_some_and(|symbol| !is_layout_symbol(symbol))
            && !is_layout_symbol(&current)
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
    Literal(Value),
    Production(Value),
    Regular { production: Value, tail: bool },
}

impl Output {
    fn recovery_role(&self) -> crate::parser::RecoveryRole {
        use crate::parser::RecoveryRole;
        match self {
            Self::Transparent => RecoveryRole::Other,
            Self::Literal(_) => RecoveryRole::Literal,
            Self::Regular { .. } => RecoveryRole::Expandable,
            Self::Production(production) => {
                let Ok((_, [head, ..])) = parts(production, "Production") else {
                    return RecoveryRole::Other;
                };
                let head = match parts(head, "Symbol") {
                    Ok(("label", [_, inner])) => inner,
                    _ => head,
                };
                match parts(head, "Symbol") {
                    Ok(("sort" | "parameterized-sort", _)) => RecoveryRole::Sort,
                    Ok(("layouts", _)) => RecoveryRole::Layout,
                    _ => RecoveryRole::Other,
                }
            }
        }
    }
}

fn opposite_case(c: char) -> char {
    use crate::case_tables::{CASE_INSENSITIVE_EXCEPTIONS, LOWER, UPPER};
    let cp = c as u32;
    let lookup = |table: &[(u32, u32)]| {
        table
            .binary_search_by_key(&cp, |&(from, _)| from)
            .ok()
            .map(|index| table[index].1)
    };
    let mapped =
        lookup(CASE_INSENSITIVE_EXCEPTIONS).or_else(|| match (lookup(UPPER), lookup(LOWER)) {
            (Some(other), None) | (None, Some(other)) => Some(other),
            _ => None,
        });
    mapped.and_then(char::from_u32).unwrap_or(c)
}
/// A parser compiled from ordinary definition values. It retains no source snapshot.
pub(crate) struct PreparedGrammar {
    grammar: Grammar,
    start: Nonterminal,
    outputs: BTreeMap<crate::ProductionId, Output>,
    symbols: Vec<(Value, Nonterminal)>,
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
                            return Err(
                                "This grammar production attribute is not supported.".into()
                            );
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
                self.builder.associativity(assoc, &ids);
                Ok(ids)
            }
            _ => Err("This grammar production is not supported.".into()),
        }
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
            ("cilit", [Value::String(text)]) => {
                let mut matcher = Vec::new();
                let mut symbols = Vec::new();
                for c in text.chars() {
                    checkpoint(self.interrupt)?;
                    let opposite = opposite_case(c);
                    let mut ranges = vec![(c, c)];
                    if opposite != c {
                        ranges.push((opposite, opposite));
                    }
                    matcher.push(crate::Symbol::CharClass(ranges));

                    // Literals.rsc records both cases for ASCII letters only.
                    let mut ranges = vec![(c, c)];
                    if c.is_ascii_alphabetic() {
                        ranges.push((opposite, opposite));
                    }
                    symbols.push(class_symbol(&ranges));
                }
                self.rule(nt, matcher, Output::Literal(prod(value.clone(), symbols)))?;
            }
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
                    // Use a nonempty helper for star. This avoids duplicate derivations.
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
                            vec![tail.into(), child.clone()],
                            Output::Regular {
                                production: regular.clone(),
                                tail: true,
                            },
                        )?;
                    }
                    self.rule(
                        nt,
                        vec![tail.into(), child],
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
                let mut sequence = vec![tail.into()];
                for s in separators {
                    sequence.push(self.symbol(s, depth + 1)?);
                }
                sequence.push(child);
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

pub(crate) fn expand_parameters(
    definitions: &[(Value, Value)],
    roots: &[Value],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<(Value, Value)>, String> {
    let is_template = |symbol: &Value| {
        parameterized(symbol).is_some_and(|(_, args)| {
            args.iter()
                .all(|arg| matches!(parts(arg, "Symbol"), Ok(("parameter", _))))
        })
    };
    if !definitions.iter().any(|(symbol, _)| is_template(symbol)) {
        return Ok(definitions.to_vec());
    }
    let mut expanded = Vec::new();
    let mut uses = Vec::new();
    let mut remaining = MAX_TREE_NODES;
    for root in roots {
        parameter_uses(root, &mut uses, interrupt, 0, &mut remaining)?;
    }
    for (symbol, production) in definitions {
        checkpoint(interrupt)?;
        if !is_template(symbol) {
            expanded.push((symbol.clone(), production.clone()));
            parameter_uses(production, &mut uses, interrupt, 0, &mut remaining)?;
        }
    }
    let mut cursor = 0;
    while cursor < uses.len() {
        checkpoint(interrupt)?;
        let actual = uses[cursor].clone();
        cursor += 1;
        if expanded.iter().any(|(symbol, _)| same(symbol, &actual)) {
            continue;
        }
        let (name, arguments) = parameterized(&actual).unwrap();
        let mut found = false;
        for (formal, production) in definitions {
            let Some((template, parameters)) = parameterized(formal) else {
                continue;
            };
            if template != name || !is_template(formal) {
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
    let definitions = expand_parameters(&definitions, &[], interrupt)?;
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

pub(crate) const MISSING_REGULAR_ENTRY: &str = "The grammar does not declare this regular symbol.";

fn regular_entry(
    requested: &Value,
    definitions: &[(Value, Value)],
    interrupt: &dyn Fn() -> bool,
) -> Result<Option<Value>, String> {
    use SyntaxType::*;
    let Ok(
        expected @ (Iter(..) | Separated(..) | Optional(_) | Alternative(_) | Sequence(_) | Empty),
    ) = SyntaxType::from_symbol(requested)
    else {
        return Ok(None);
    };
    let equivalent = |ty: &SyntaxType| ty.is_subtype_of(&expected) && expected.is_subtype_of(ty);
    let mut pending: Vec<_> = definitions
        .iter()
        .map(|(_, production)| production)
        .collect();
    let mut entry = None;
    while let Some(value) = pending.pop() {
        checkpoint(interrupt)?;
        match value {
            Value::Data {
                datatype,
                constructor,
                fields,
                ..
            } if datatype == "Production" => {
                // Regular.rsc generates entries from the right-hand side of each production.
                if constructor == "prod" {
                    pending.extend(fields.get(1));
                } else {
                    pending.extend(fields);
                }
            }
            Value::Data {
                datatype,
                constructor,
                fields,
                ..
            } if datatype == "Symbol" => {
                if matches!(
                    constructor.as_str(),
                    "iter"
                        | "iter-star"
                        | "iter-seps"
                        | "iter-star-seps"
                        | "opt"
                        | "seq"
                        | "alt"
                        | "empty"
                ) {
                    if let Ok(actual) = SyntaxType::from_symbol(value) {
                        let candidate = if equivalent(&actual) {
                            Some(value.clone())
                        } else {
                            let companion = match constructor.as_str() {
                                "iter" => "iter-star",
                                "iter-star" => "iter",
                                "iter-seps" => "iter-star-seps",
                                "iter-star-seps" => "iter-seps",
                                _ => "",
                            };
                            if companion.is_empty() {
                                None
                            } else {
                                let symbol = sym(companion, fields.to_vec());
                                SyntaxType::from_symbol(&symbol)
                                    .ok()
                                    .filter(equivalent)
                                    .map(|_| symbol)
                            }
                        };
                        if let Some(candidate) = candidate {
                            if entry.as_ref().is_some_and(|entry| !same(entry, &candidate)) {
                                return Err(
                                    "The grammar has multiple entries for this regular symbol."
                                        .into(),
                                );
                            }
                            entry = Some(candidate);
                        }
                    }
                }
                pending.extend(fields);
            }
            Value::List(items) | Value::Set(items) => pending.extend(items),
            _ => {}
        }
    }
    entry.map(Some).ok_or_else(|| MISSING_REGULAR_ENTRY.into())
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
    let definitions = expand_parameters(definitions, std::slice::from_ref(symbol), interrupt)?;
    let regular = regular_entry(symbol, &definitions, interrupt)?;
    let symbol = regular.as_ref().unwrap_or(symbol);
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
        symbols: c.symbols,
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

/// Options of `ParseTree::parse` that change tree construction.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParseOptions {
    pub allow_ambiguity: bool,
    /// The remaining nesting of ambiguity clusters. `i64::MAX` has no limit.
    pub max_amb_depth: i64,
    pub recovery: Option<RecoveryOptions>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RecoveryOptions {
    pub max_attempts: i32,
    pub max_tokens: i32,
}
impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            allow_ambiguity: false,
            max_amb_depth: 2,
            recovery: None,
        }
    }
}

/// The payload of a Rascal `Ambiguity(loc, str, str)` exception.
#[derive(Clone, Debug)]
pub(crate) struct AmbiguityReport {
    /// `None` when the cluster alternatives have no source location.
    pub location: Option<Value>,
    pub nonterminal: String,
    pub sentence: String,
    /// `amb(alternatives)` without `src`, as UPTRNodeFactory passes it to `Ambiguous`.
    /// `firstAmbiguity` returns this tree.
    pub tree: Value,
}

/// A parse failure. An ambiguity without `allowAmbiguity` also has an exception payload.
#[derive(Clone, Debug)]
pub(crate) struct ParseFailure {
    pub diagnostic: Box<Diagnostic>,
    pub ambiguity: Option<Box<AmbiguityReport>>,
}
impl From<Diagnostic> for ParseFailure {
    fn from(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic: Box::new(diagnostic),
            ambiguity: None,
        }
    }
}

/// A syntax hole: an extra alternative of `target` that matches only `marker`.
pub(crate) struct GrammarHole {
    pub target: Value,
    pub marker: String,
    pub production: Value,
}
impl PreparedGrammar {
    /// The nonterminal of `symbol`. A regular symbol can need its own entry rules.
    pub(crate) fn entry(&self, symbol: &Value) -> Option<Nonterminal> {
        if !matches!(
            parts(symbol, "Symbol"),
            Ok(("sort" | "lex" | "layouts" | "keywords", _))
        ) {
            return None;
        }
        let (_, id) = self.symbols.iter().find(|(s, _)| same(s, symbol))?;
        Some(*id)
    }
    pub(crate) fn start(&self) -> Nonterminal {
        self.start
    }
    /// Parse a concrete syntax fragment. The holes exist only during this call.
    pub(crate) fn parse_fragment(
        &mut self,
        start: Nonterminal,
        source: &str,
        input: &str,
        holes: Vec<GrammarHole>,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Value, ParseFailure> {
        let mut added = Vec::new();
        for hole in holes {
            // A target that the start symbol does not reach cannot match.
            if let Some((_, head)) = self.symbols.iter().find(|(s, _)| same(s, &hole.target)) {
                let id = self.grammar.push_literal(*head, hole.marker);
                self.outputs.insert(id, Output::Production(hole.production));
                added.push(id);
            }
        }
        let own = std::mem::replace(&mut self.start, start);
        let result = self.parse(source, input, ParseOptions::default(), interrupt);
        self.start = own;
        for id in added.iter().rev() {
            self.grammar.pop_literal();
            self.outputs.remove(id);
        }
        result
    }
    pub(crate) fn parse(
        &self,
        source: &str,
        input: &str,
        options: ParseOptions,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Value, ParseFailure> {
        let forest = if let Some(recovery) = options
            .recovery
            .filter(|recovery| recovery.max_attempts > 0)
        {
            let roles = self
                .outputs
                .values()
                .map(Output::recovery_role)
                .collect::<Vec<_>>();
            self.grammar.parse_start_recovering(
                self.start,
                source,
                input,
                interrupt,
                crate::parser::RecoveryGrammar {
                    roles: &roles,
                    max_attempts: recovery.max_attempts,
                    max_tokens: recovery.max_tokens,
                },
            )
        } else {
            self.grammar
                .parse_start(self.start, source, input, interrupt)
        }
        .map_err(parse_diagnostic)?;
        let recovered = options.recovery.is_some()
            && forest
                .nodes()
                .iter()
                .any(|node| matches!(node.kind, crate::NodeKind::Skipped { .. }));
        let mut converter = Converter {
            forest: &forest,
            outputs: &self.outputs,
            interrupt,
            allow_ambiguity: options.allow_ambiguity,
            recovered,
            active: vec![None; forest.nodes().len()],
            cycle_count: 0,
            count: 0,
            converted: BTreeMap::new(),
        };
        converter.convert(forest.root(), options.max_amb_depth, 0)
    }
}

/// The predecessor links of the items in one list, as in the reference list flattener.
struct ListGraph {
    production: Value,
    empty: bool,
    starts: BTreeSet<crate::NodeId>,
    predecessors: BTreeMap<crate::NodeId, Vec<crate::NodeId>>,
    lasts: Vec<crate::NodeId>,
    nullable_elements: BTreeSet<crate::NodeId>,
}

#[derive(Clone)]
enum ListItem {
    Node(crate::NodeId, i64),
    Cycle(Value),
}

/// Convert a parse forest to Rascal Tree values.
/// The rules follow the pinned reference flatteners in parser/gtd/result/out:
/// SortContainerNodeFlattener for productions and ListContainerNodeFlattener for lists.
struct Converter<'a> {
    forest: &'a crate::ParseForest,
    outputs: &'a BTreeMap<crate::ProductionId, Output>,
    interrupt: &'a dyn Fn() -> bool,
    allow_ambiguity: bool,
    recovered: bool,
    active: Vec<Option<usize>>,
    cycle_count: usize,
    count: usize,
    converted: BTreeMap<(crate::NodeId, i64), Value>,
}
fn literal_tree(production: Value, text: &str) -> Value {
    let children = text
        .chars()
        .map(|c| data("Tree", "char", vec![Value::Integer((c as u32).into())]))
        .collect();
    data("Tree", "appl", vec![production, Value::List(children)])
}

impl Converter<'_> {
    fn error(&self, span: Span, kind: &str, message: &str) -> ParseFailure {
        Diagnostic::at(self.forest.source(), span, kind, message).into()
    }
    fn location(&self, span: Span) -> Result<Value, ParseFailure> {
        let location = self.forest.source().location(span).unwrap();
        let base = crate::location::SourceLocationValue::parse(self.forest.source().name())
            .map_err(|e| self.error(span, e.kind, &e.message))?;
        let int = |n: usize| Value::Integer(n.into());
        let value = base
            .call(&[
                int(location.offset),
                int(location.length),
                Value::Tuple(vec![int(location.begin.line), int(location.begin.column)].into()),
                Value::Tuple(vec![int(location.end.line), int(location.end.column)].into()),
            ])
            .map_err(|e| self.error(span, e.kind, &e.message))?;
        Ok(Value::Location(value.into()))
    }
    fn located(&self, mut value: Value, span: Span) -> Result<Value, ParseFailure> {
        let location = self.location(span)?;
        if let Value::Data { keywords, .. } = &mut value {
            keywords.insert("src".into(), location);
        }
        Ok(value)
    }
    fn is_list(output: &Output) -> bool {
        let Output::Regular { production, .. } = output else {
            return false;
        };
        let Ok(("regular", [symbol])) = parts(production, "Production") else {
            return false;
        };
        matches!(
            parts(symbol, "Symbol"),
            Ok(("iter" | "iter-star" | "iter-seps" | "iter-star-seps", _))
        )
    }

    fn convert(
        &mut self,
        id: crate::NodeId,
        budget: i64,
        depth: usize,
    ) -> Result<Value, ParseFailure> {
        let node = self.forest.node(id);
        if (self.interrupt)() {
            return Err(self.error(node.span, "Interrupted", "Tree conversion was interrupted."));
        }
        if depth > 64 || self.count >= MAX_TREE_NODES {
            return Err(self.error(
                node.span,
                "UnsupportedOperation",
                "The tree conversion limit was exceeded.",
            ));
        }
        self.count += 1;
        let alternatives = match &node.kind {
            crate::NodeKind::Character(c) => {
                return Ok(data(
                    "Tree",
                    "char",
                    vec![Value::Integer((*c as u32).into())],
                ));
            }
            crate::NodeKind::Literal(text) => {
                let symbols = text.chars().map(|c| class_symbol(&[(c, c)])).collect();
                return Ok(literal_tree(
                    prod(sym("lit", vec![Value::String(text.clone())]), symbols),
                    text,
                ));
            }
            crate::NodeKind::Skipped { .. } => {
                let symbol = sym("iter-star", vec![class_symbol(&[('\u{1}', '\u{10ffff}')])]);
                let production = data("Production", "skipped", vec![symbol]);
                return self.located(
                    literal_tree(production, self.forest.source().slice(node.span).unwrap()),
                    node.span,
                );
            }
            crate::NodeKind::Nonterminal { alternatives, .. } => alternatives,
        };
        let output = &self.outputs[&alternatives[0].production];
        if let Some(ancestor_depth) = self.active[id.0] {
            let production = match output {
                Output::Production(p) | Output::Regular { production: p, .. } => p,
                Output::Transparent | Output::Literal(_) => {
                    return Err(self.error(
                        node.span,
                        "UnsupportedGrammar",
                        "A token or condition cannot define a cycle.",
                    ));
                }
            };
            let tree = cycle_tree(production, depth - ancestor_depth);
            self.cycle_count += 1;
            let (_, [symbol, ..]) = parts(production, "Production").unwrap() else {
                unreachable!("The cyclic production has a definition symbol.");
            };
            // Layout cycles do not carry a source range in the JVM.
            if matches!(parts(symbol, "Symbol"), Ok(("layouts", _))) {
                return Ok(tree);
            }
            return self.located(tree, node.span);
        }
        if let Some(value) = self.converted.get(&(id, budget)) {
            return Ok(value.clone());
        }
        self.active[id.0] = Some(depth);
        let cycle_count = self.cycle_count;
        let value = if let Output::Literal(production) = output {
            Ok(literal_tree(
                production.clone(),
                self.forest.source().slice(node.span).unwrap(),
            ))
        } else if matches!(output, Output::Transparent) {
            if alternatives.len() != 1 || alternatives[0].children.len() != 1 {
                return Err(self.error(
                    node.span,
                    "UnsupportedGrammar",
                    "A conditional symbol has invalid children.",
                ));
            }
            self.convert(alternatives[0].children[0], budget, depth)
        } else if Self::is_list(output) {
            self.list(id, budget, depth)
        } else {
            self.production(id, budget, depth)
        };
        self.active[id.0] = None;
        let value = value?;
        // A cycle marker refers to an ancestor at this particular stack depth.
        if cycle_count == self.cycle_count {
            self.converted.insert((id, budget), value.clone());
        }
        Ok(value)
    }

    /// SortContainerNodeFlattener.convertToUPTR: one reference alternative is one production and last child.
    /// Below the depth limit, only the alternatives of the first group remain.
    fn production(
        &mut self,
        id: crate::NodeId,
        budget: i64,
        depth: usize,
    ) -> Result<Value, ParseFailure> {
        let node = self.forest.node(id);
        let alternatives = node.alternatives();
        let group = |a: &crate::Alternative| (a.production, a.children.last().copied());
        let first = group(&alternatives[0]);
        let ambiguous = alternatives.iter().any(|a| group(a) != first);
        let child_budget = if ambiguous && budget != 0 {
            budget.saturating_sub(1)
        } else {
            budget
        };
        let mut values: Vec<Value> = Vec::new();
        for alternative in alternatives {
            if ambiguous && budget <= 0 && group(alternative) != first {
                continue;
            }
            let mut production = match &self.outputs[&alternative.production] {
                Output::Production(p) | Output::Regular { production: p, .. } => p.clone(),
                Output::Transparent | Output::Literal(_) => unreachable!(),
            };
            let mut children = Vec::with_capacity(alternative.children.len());
            for child in &alternative.children {
                children.push(self.convert(*child, child_budget, depth + 1)?);
            }
            let skipped =
                alternative
                    .children
                    .last()
                    .and_then(|id| match self.forest.node(*id).kind {
                        crate::NodeKind::Skipped { error_offset } => Some(error_offset),
                        _ => None,
                    });
            if skipped.is_some() {
                let (_, [head, ..]) = parts(&production, "Production").unwrap() else {
                    unreachable!("The recovered production has a definition symbol.");
                };
                production = data(
                    "Production",
                    "error",
                    vec![
                        head.clone(),
                        production,
                        Value::Integer((children.len() - 1).into()),
                    ],
                );
            }
            let mut value = data(
                "Tree",
                "appl",
                vec![production, Value::List(children.into())],
            );
            if let Some(error_offset) = skipped {
                let location = self.location(Span {
                    start: error_offset,
                    end: error_offset + usize::from(error_offset < self.forest.source().len()),
                })?;
                let Value::Data { keywords, .. } = &mut value else {
                    unreachable!()
                };
                keywords.insert("parseError".into(), location);
            }
            insert_unique(&mut values, self.located(value, node.span)?);
        }
        self.cluster(values, Some(node.span), true)
    }

    /// Build an `amb` cluster, or throw its reference exception without `allowAmbiguity`.
    /// A cluster with a span gets `src`. `alternatives_located` states whether the alternatives carry `src`.
    fn cluster(
        &self,
        mut values: Vec<Value>,
        span: Option<Span>,
        alternatives_located: bool,
    ) -> Result<Value, ParseFailure> {
        if values.len() == 1 {
            return Ok(values.pop().unwrap());
        }
        let located = span.is_some();
        let span = span.unwrap_or(Span { start: 0, end: 0 });
        let mut clean = Vec::new();
        if !self.allow_ambiguity && self.recovered {
            for value in &values {
                if self.has_clean_tree(value, span)? {
                    clean.push(value.clone());
                }
            }
        }
        if !self.allow_ambiguity && (!self.recovered || clean.len() > 1) {
            let values = if self.recovered { clean } else { values };
            let mut failure =
                self.error(span, "Ambiguity", "The input has more than one parse tree.");
            failure.ambiguity = Some(Box::new(AmbiguityReport {
                location: if alternatives_located {
                    Some(self.location(span)?)
                } else {
                    None
                },
                nonterminal: print_symbol(&tree_type(&values[0]), false),
                sentence: values[0].tree_yield().unwrap_or_default(),
                tree: data("Tree", "amb", vec![Value::Set(values.into())]),
            }));
            return Err(failure);
        }
        let cluster = data("Tree", "amb", vec![Value::Set(values.into())]);
        if located {
            self.located(cluster, span)
        } else {
            Ok(cluster)
        }
    }

    fn has_clean_tree(&self, tree: &Value, span: Span) -> Result<bool, ParseFailure> {
        if (self.interrupt)() {
            return Err(self.error(span, "Interrupted", "Tree conversion was interrupted."));
        }
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = tree
        else {
            return Ok(true);
        };
        debug_assert_eq!(datatype, "Tree");
        match (constructor.as_str(), fields.as_slice()) {
            ("appl", [production, Value::List(children)]) => {
                if matches!(
                    parts(production, "Production"),
                    Ok(("error" | "skipped", _))
                ) {
                    return Ok(false);
                }
                for child in children {
                    if !self.has_clean_tree(child, span)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            ("amb", [Value::Set(alternatives)]) => {
                for alternative in alternatives {
                    if self.has_clean_tree(alternative, span)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Ok(true),
        }
    }

    /// ListContainerNodeFlattener.convertToUPTR. The forest stores lists as recursive helper chains.
    /// This method rebuilds the predecessor links of the reference list nodes from those chains.
    fn list(
        &mut self,
        id: crate::NodeId,
        budget: i64,
        depth: usize,
    ) -> Result<Value, ParseFailure> {
        let span = self.forest.node(id).span;
        let graph = self.list_graph(id)?;
        let mut gathered = Vec::new();
        if graph.empty {
            gathered.push(Vec::new());
        }
        let mut cache = BTreeMap::new();
        for last in graph.lasts.clone() {
            self.gather(
                &graph,
                last,
                vec![ListItem::Node(last, budget)],
                budget,
                depth,
                BTreeSet::new(),
                true,
                &mut cache,
                &mut gathered,
            )?;
        }
        let mut values = Vec::new();
        for children in gathered {
            let value = data(
                "Tree",
                "appl",
                vec![graph.production.clone(), Value::List(children.into())],
            );
            insert_unique(&mut values, value);
        }
        if values.len() == 1 {
            return self.located(values.pop().unwrap(), span);
        }
        // The reference adds no location to the alternatives of a list cluster.
        self.cluster(values, Some(span), false)
    }

    fn list_graph(&self, root: crate::NodeId) -> Result<ListGraph, ParseFailure> {
        let mut graph = ListGraph {
            production: Value::Void,
            empty: false,
            starts: BTreeSet::new(),
            predecessors: BTreeMap::new(),
            lasts: Vec::new(),
            nullable_elements: BTreeSet::new(),
        };
        let link = |graph: &mut ListGraph, from: crate::NodeId, to: crate::NodeId| {
            let entry = graph.predecessors.entry(to).or_default();
            if !entry.contains(&from) {
                entry.push(from);
            }
        };
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(list) = pending.pop() {
            if !visited.insert(list) {
                continue;
            }
            let node = self.forest.node(list);
            if (self.interrupt)() {
                return Err(self.error(
                    node.span,
                    "Interrupted",
                    "Tree conversion was interrupted.",
                ));
            }
            for alternative in node.alternatives() {
                let Output::Regular { production, tail } = &self.outputs[&alternative.production]
                else {
                    return Err(self.error(
                        node.span,
                        "UnsupportedGrammar",
                        "A list has invalid children.",
                    ));
                };
                if matches!(graph.production, Value::Void) {
                    graph.production = production.clone();
                }
                let children = &alternative.children;
                if children.is_empty() {
                    graph.empty |= list == root;
                    continue;
                }
                // With `tail`, the first child is the list before the last items.
                let (rest, items) = if *tail {
                    (Some(children[0]), &children[1..])
                } else {
                    (None, &children[..])
                };
                let (first, last) = (items[0], items[items.len() - 1]);
                let element = self.forest.node(first).span;
                if element.start == element.end {
                    graph.nullable_elements.insert(first);
                }
                for pair in items.windows(2) {
                    link(&mut graph, pair[0], pair[1]);
                }
                // The root holds the end of the list. The alternative without a
                // rest holds the start.
                if list == root && !graph.lasts.contains(&last) {
                    graph.lasts.push(last);
                }
                if rest.is_none() {
                    graph.starts.insert(first);
                }
                let Some(rest) = rest else { continue };
                for alternative in self.forest.node(rest).alternatives() {
                    link(&mut graph, *alternative.children.last().unwrap(), first);
                }
                pending.push(rest);
            }
        }
        // Repairs with equal scores keep this order, so it must not depend on
        // the recursion of the list rules. The JVM uses the order of a hash set.
        let late_first = |id: &crate::NodeId| std::cmp::Reverse(self.forest.node(*id).span.start);
        for items in graph.predecessors.values_mut() {
            items.sort_by_key(late_first);
        }
        graph.lasts.sort_by_key(late_first);
        Ok(graph)
    }

    /// ListContainerNodeFlattener.gatherProduction. `postfix` holds items in reverse order.
    #[allow(clippy::too_many_arguments)]
    fn gather(
        &mut self,
        graph: &ListGraph,
        mut item: crate::NodeId,
        mut postfix: Vec<ListItem>,
        mut budget: i64,
        depth: usize,
        mut blocked: BTreeSet<(crate::NodeId, crate::NodeId)>,
        mut last: bool,
        cache: &mut BTreeMap<(Vec<crate::NodeId>, i64), Vec<Value>>,
        out: &mut Vec<Vec<Value>>,
    ) -> Result<(), ParseFailure> {
        loop {
            let span = self.forest.node(item).span;
            if (self.interrupt)() {
                return Err(self.error(span, "Interrupted", "Tree conversion was interrupted."));
            }
            if graph.nullable_elements.contains(&item) {
                if let Some(path) = self.list_cycle(graph, item, &blocked)? {
                    // Cut the edge that would repeat the first element of the cycle.
                    blocked.insert((*path.last().unwrap(), item));
                    let mut nodes = path.iter().rev().copied().collect::<Vec<_>>();
                    if path.len() > 1 {
                        nodes.insert(0, item);
                    }
                    let children = nodes
                        .into_iter()
                        .map(|child| self.convert(child, budget, depth + 1))
                        .collect::<Result<_, _>>()?;
                    let once = data(
                        "Tree",
                        "appl",
                        vec![graph.production.clone(), Value::List(children)],
                    );
                    let cycle =
                        self.cluster(vec![cycle_tree(&graph.production, 1), once], None, false)?;
                    if path.len() > 1 && last {
                        // The original last element precedes the separated cycle.
                        postfix.insert(0, ListItem::Cycle(cycle));
                    } else {
                        *postfix.last_mut().unwrap() = ListItem::Cycle(cycle);
                    }
                }
            }
            let starts = graph.starts.contains(&item);
            let predecessors = graph.predecessors.get(&item).map_or(&[][..], Vec::as_slice);
            // A start link and cycle links still count when the JVM prunes prefixes.
            let ambiguous = predecessors.len() + usize::from(starts) > 1;
            let prefixes: Vec<_> = predecessors
                .iter()
                .copied()
                .filter(|prefix| !blocked.contains(&(item, *prefix)))
                .collect();
            if prefixes.is_empty() {
                if !starts {
                    return Ok(());
                }
                out.push(self.build(Vec::new(), &postfix, depth)?);
                return Ok(());
            }
            if starts {
                out.push(self.build(Vec::new(), &postfix, depth)?);
                if budget <= 0 {
                    return Ok(());
                }
            }
            if !ambiguous || budget <= 0 {
                item = prefixes[0];
                postfix.push(ListItem::Node(item, budget));
                last = false;
                continue;
            }
            budget = budget.saturating_sub(1);
            let key = (prefixes.clone(), budget);
            let prefix = match blocked.is_empty().then(|| cache.get(&key)).flatten() {
                Some(prefix) => prefix.clone(),
                None => {
                    let mut alternatives = Vec::new();
                    for p in &prefixes {
                        self.gather(
                            graph,
                            *p,
                            vec![ListItem::Node(*p, budget)],
                            budget,
                            depth,
                            blocked.clone(),
                            false,
                            cache,
                            &mut alternatives,
                        )?;
                    }
                    if alternatives.is_empty() {
                        return Ok(());
                    }
                    let prefix = if alternatives.len() == 1 {
                        alternatives.pop().unwrap()
                    } else {
                        let mut values = Vec::new();
                        for children in alternatives {
                            let value = data(
                                "Tree",
                                "appl",
                                vec![graph.production.clone(), Value::List(children.into())],
                            );
                            insert_unique(&mut values, value);
                        }
                        // The reference adds no location to a sublist cluster or its alternatives.
                        vec![self.cluster(values, None, false)?]
                    };
                    if blocked.is_empty() {
                        cache.insert(key, prefix.clone());
                    }
                    prefix
                }
            };
            out.push(self.build(prefix, &postfix, depth)?);
            return Ok(());
        }
    }

    fn list_cycle(
        &self,
        graph: &ListGraph,
        element: crate::NodeId,
        blocked: &BTreeSet<(crate::NodeId, crate::NodeId)>,
    ) -> Result<Option<Vec<crate::NodeId>>, ParseFailure> {
        let span = self.forest.node(element).span;
        let mut pending = vec![vec![element]];
        let mut visited = BTreeSet::from([element]);
        while let Some(path) = pending.pop() {
            let item = *path.last().unwrap();
            if (self.interrupt)() {
                return Err(self.error(span, "Interrupted", "Tree conversion was interrupted."));
            }
            for &prefix in graph.predecessors.get(&item).into_iter().flatten() {
                if blocked.contains(&(item, prefix)) {
                    continue;
                }
                if prefix == element {
                    return Ok(Some(path));
                }
                if self.forest.node(prefix).span == span && visited.insert(prefix) {
                    let mut next = path.clone();
                    next.push(prefix);
                    pending.push(next);
                }
            }
        }
        Ok(None)
    }

    fn build(
        &mut self,
        mut children: Vec<Value>,
        postfix: &[ListItem],
        depth: usize,
    ) -> Result<Vec<Value>, ParseFailure> {
        for item in postfix.iter().rev() {
            children.push(match item {
                ListItem::Node(id, budget) => self.convert(*id, *budget, depth + 1)?,
                ListItem::Cycle(value) => value.clone(),
            });
        }
        Ok(children)
    }
}

fn insert_unique(values: &mut Vec<Value>, value: Value) {
    if !values.iter().any(|v| v.equal(&value).unwrap_or(false)) {
        values.push(value);
    }
}

/// TreeAdapter.getType: the production symbol without its label. A nonempty star list has its plus type.
fn tree_type(tree: &Value) -> Value {
    // Converted trees carry src, so this match ignores keyword fields.
    let tree_parts = match tree {
        Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } if datatype == "Tree" => Ok((constructor.as_str(), &fields[..])),
        _ => Err(()),
    };
    match tree_parts {
        Ok(("appl", [production, Value::List(args)])) => {
            let symbol = match parts(production, "Production") {
                Ok(("prod", [def, ..])) => def.clone(),
                Ok(("regular", [def])) => def.clone(),
                _ => return Value::Void,
            };
            let symbol = match parts(&symbol, "Symbol") {
                Ok(("label", [_, inner])) => inner.clone(),
                _ => symbol,
            };
            match parts(&symbol, "Symbol") {
                Ok(("iter-star", fields)) if !args.is_empty() => sym("iter", fields.to_vec()),
                Ok(("iter-star-seps", fields)) if !args.is_empty() => {
                    sym("iter-seps", fields.to_vec())
                }
                _ => symbol,
            }
        }
        Ok(("amb", [Value::Set(alternatives)])) => {
            alternatives.first().map(tree_type).unwrap_or(Value::Void)
        }
        Ok(("cycle", [symbol, _])) => symbol.clone(),
        _ => Value::Void,
    }
}

fn cycle_tree(production: &Value, depth: usize) -> Value {
    let (_, [symbol, ..]) = parts(production, "Production").unwrap() else {
        unreachable!("The cyclic production has a definition symbol.");
    };
    data(
        "Tree",
        "cycle",
        vec![symbol.clone(), Value::Integer(depth.into())],
    )
}

/// SymbolAdapter.toString at the pinned reference revision.
pub(crate) fn print_symbol(symbol: &Value, with_layout: bool) -> String {
    let Ok((name, fields)) = parts(symbol, "Symbol") else {
        return String::new();
    };
    let print = |value: &Value| print_symbol(value, with_layout);
    let is_layout = |value: &Value| matches!(parts(value, "Symbol"), Ok(("layouts", _)));
    let list = |items: &[Value], separator: &str| {
        let Some((first, rest)) = items.split_first() else {
            return String::new();
        };
        // The JVM always suppresses layout in the first member.
        let mut out = print_symbol(first, false);
        for item in rest.iter().filter(|item| with_layout || !is_layout(item)) {
            out.push_str(separator);
            out.push_str(&print(item));
        }
        out
    };
    match (name, fields) {
        ("label", [Value::String(label), inner]) => format!("{} {label}", print(inner)),
        ("sort" | "lex" | "keywords", [Value::String(n)]) => n.clone(),
        ("empty", []) => "()".into(),
        ("char-class", [Value::List(ranges)]) => print_class(ranges),
        ("iter-seps" | "iter-star-seps", [inner, Value::List(seps)]) => {
            let plus = name == "iter-seps";
            let quantifier = if plus { "+" } else { "*" };
            if !with_layout && seps.len() == 1 && is_layout(&seps[0]) {
                return format!("{}{quantifier}", print(inner));
            }
            let mut out = format!("{{{}", print(inner));
            for sep in seps.iter().filter(|sep| plus || !is_layout(sep)) {
                out.push(' ');
                out.push_str(&print(sep));
            }
            out.push('}');
            out + quantifier
        }
        ("iter", [inner]) => format!("{}+", print(inner)),
        ("iter-star", [inner]) => format!("{}*", print(inner)),
        ("opt", [inner]) => format!("{}?", print(inner)),
        ("seq", [Value::List(items)]) => format!("({})", list(items, " ")),
        // The reference never sets its first-element flag, so it prints no alternative separator.
        ("alt", [Value::Set(items)]) => {
            format!("({})", items.iter().map(print).collect::<String>())
        }
        ("layouts", [layout]) if with_layout => format!("layout[{}]", layout.display()),
        ("layouts", _) => String::new(),
        ("lit", [Value::String(s)]) => format!("\"{s}\""),
        ("cilit", [Value::String(s)]) => format!("'{s}'"),
        ("parameterized-sort" | "parameterized-lex", [Value::String(n), Value::List(ps)]) => {
            format!("{n}[{}]", list(ps, ","))
        }
        ("start", [inner]) => format!("start[{}]", print(inner)),
        ("parameter", [Value::String(name), _]) => format!("&{name}"),
        (
            "int" | "str" | "real" | "bool" | "rat" | "node" | "value" | "void" | "num"
            | "datetime" | "loc",
            [],
        ) => name.to_string(),
        ("set" | "list" | "bag", [inner]) => format!("{name}[{}]", print(inner)),
        ("reified", [inner]) => format!("type[{}]", print(inner)),
        ("rel" | "lrel" | "tuple", [Value::List(items)]) => format!("{name}[{}]", list(items, ",")),
        ("map", [key, value]) => format!("map[{},{}]", print(key), print(value)),
        ("conditional", [inner, Value::Set(conditions)]) => {
            print_conditional(inner, conditions, with_layout)
        }
        ("adt" | "alias", [Value::String(name), Value::List(params), ..]) => {
            if params.is_empty() {
                name.clone()
            } else {
                format!("{name}[{}]", list(params, ","))
            }
        }
        ("func", [result, Value::List(params), _]) => {
            format!("{}({})", print(result), list(params, ","))
        }
        // SymbolAdapter falls through to the constructor text for remaining symbols.
        _ => symbol.display(),
    }
}

fn print_conditional(inner: &Value, conditions: &[Value], with_layout: bool) -> String {
    let print = |value| print_symbol(value, with_layout);
    let mut out = String::new();
    for condition in conditions {
        match parts(condition, "Condition") {
            Ok(("precede", [symbol])) => out.push_str(&format!("{} << ", print(symbol))),
            Ok(("not-precede", [symbol])) => out.push_str(&format!("{} !<< ", print(symbol))),
            Ok(("begin-of-line", [])) => out.push_str("^ "),
            _ => {}
        }
    }
    out.push_str(&print(inner));
    for condition in conditions {
        match parts(condition, "Condition") {
            Ok(("follow", [symbol])) => out.push_str(&format!(" >> {}", print(symbol))),
            Ok(("not-follow", [symbol])) => out.push_str(&format!(" !>> {}", print(symbol))),
            Ok(("delete", [symbol])) => out.push_str(&format!(" \\ {}", print(symbol))),
            // The JVM's except case includes the end-of-line suffix.
            Ok(("except", [Value::String(label)])) => out.push_str(&format!("!{label} $")),
            Ok(("end-of-line", [])) => out.push_str(" $"),
            _ => {}
        }
    }
    out
}

/// SymbolAdapter.charClassToString with its shorter-complement rule.
fn print_class(ranges: &[Value]) -> String {
    let ranges: Vec<(u32, u32)> = ranges
        .iter()
        .filter_map(|r| character_range(r).ok())
        .map(|(a, b)| (a as u32, b as u32))
        .collect();
    let mut complement = Vec::new();
    let mut next = 1u32;
    for &(from, to) in &ranges {
        if from > next {
            complement.push((next, from - 1));
        }
        next = next.max(to + 1);
    }
    if next <= 0x10FFFF {
        complement.push((next, 0x10FFFF));
    }
    let text = |ranges: &[(u32, u32)]| {
        let escape = |c: u32| match char::from_u32(c) {
            Some(' ') => "\\ ".to_string(),
            Some(c) => {
                let quoted = Value::String(c.to_string()).display();
                quoted[1..quoted.len() - 1].to_string()
            }
            None => format!("\\u{c:04x}"),
        };
        let mut out = String::from("[");
        for &(from, to) in ranges {
            out.push_str(&escape(from));
            if from != to {
                out.push('-');
                out.push_str(&escape(to));
            }
        }
        out + "]"
    };
    if complement.len() >= ranges.len() {
        text(&ranges)
    } else {
        format!("!{}", text(&complement))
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
        let error = expand_parameters(&definitions, &[], &|| {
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
            .parse("test:///input", input, ParseOptions::default(), &|| false)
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
        keywords.insert("src".into(), Value::Location(loc.into()));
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
            .parse(
                "test:///input",
                &"a".repeat(MAX_DEPTH + 1),
                ParseOptions::default(),
                &|| false,
            )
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
            .parse("test:///input", " 12 ", ParseOptions::default(), &|| false)
            .unwrap();
        assert_eq!(args(&tree).len(), 3);
        assert_eq!(yield_text(&tree), " 12 ");
        assert!(same(&fields(&fields(&tree)[0])[0], &start));
    }

    #[test]
    fn manual_layout_takes_the_place_of_automatic_layout() {
        let code = r#"module M
            layout Manual = @manual "***";
            layout Auto = [\ ]*;
            syntax B = "a" Manual "b" "c";
            syntax D = {"a" (Manual "," Manual)}*;"#;
        for (sort, input, padded) in [
            ("B", "a***b c", "a ***b c"),
            ("D", "a***,***a", "a ***,***a"),
        ] {
            let (symbol, defs) = load(code, sort);
            let grammar = prepare(&symbol, &defs, &|| false).unwrap();
            let tree = grammar
                .parse("test:///input", input, ParseOptions::default(), &|| false)
                .unwrap();
            assert_eq!(yield_text(&tree), input);
            assert!(grammar
                .parse("test:///input", padded, ParseOptions::default(), &|| false)
                .is_err());
        }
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
        assert!(parser
            .parse("test:///input", "a", ParseOptions::default(), &|| false)
            .is_ok());
        assert_eq!(
            parser
                .parse("test:///input", "b", ParseOptions::default(), &|| false)
                .unwrap_err()
                .diagnostic
                .kind,
            "ParseError"
        );
        assert!(prepare(&s, &Value::Map(newer), &|| false)
            .unwrap()
            .parse("test:///input", "b", ParseOptions::default(), &|| false)
            .is_ok());
    }
    #[test]
    fn ambiguity_requires_permission_and_cycles_have_a_finite_marker() {
        let (s, d) = load(EXPR, "Exp");
        let error = prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", "1+2+3", ParseOptions::default(), &|| false)
            .unwrap_err()
            .diagnostic;
        assert_eq!(error.kind, "Ambiguity");
        assert_eq!(error.location.source, "test:///input");
        let (s, d) = load("module M syntax A=A | ;", "A");
        let grammar = prepare(&s, &d, &|| false).unwrap();
        let result = grammar.parse("test:///input", "", ParseOptions::default(), &|| false);
        assert_eq!(result.unwrap_err().diagnostic.kind, "Ambiguity");
        let tree = grammar
            .parse(
                "test:///input",
                "",
                ParseOptions {
                    allow_ambiguity: true,
                    ..ParseOptions::default()
                },
                &|| false,
            )
            .unwrap();
        assert_eq!(
            tree.display(),
            r#"amb({appl(prod(sort("A"),[],{}),[],src=|test:///input|(0,0,<1,0>,<1,0>)),appl(prod(sort("A"),[sort("A")],{}),[cycle(sort("A"),1,src=|test:///input|(0,0,<1,0>,<1,0>))],src=|test:///input|(0,0,<1,0>,<1,0>))},src=|test:///input|(0,0,<1,0>,<1,0>))"#
        );
    }

    #[test]
    fn nullable_list_cycles_keep_the_input_yield() {
        let (symbol, defs) = load(
            r#"module M lexical E = "e"; lexical F = "f";
               lexical Es = {E ","}*; lexical Fs = F*; lexical EFs = (Es | Fs)*;"#,
            "EFs",
        );
        let grammar = prepare(&symbol, &defs, &|| false).unwrap();
        for max_amb_depth in [2, i64::MAX] {
            let options = ParseOptions {
                allow_ambiguity: true,
                max_amb_depth,
                ..ParseOptions::default()
            };
            let tree = grammar
                .parse("test:///input", "eefef", options, &|| false)
                .unwrap();
            assert_eq!(tree.tree_yield().as_deref(), Some("eefef"));
            // The display escapes the `iter-star` constructor name, as the JVM does.
            assert!(tree.display().contains(r"cycle(\iter-star("));
        }
    }
    #[test]
    fn errors_keep_input_locations() {
        let (s, d) = load(EXPR, "Exp");
        let error = prepare(&s, &d, &|| false)
            .unwrap()
            .parse("test:///input", "12+?", ParseOptions::default(), &|| false)
            .unwrap_err()
            .diagnostic;
        assert_eq!(error.kind, "ParseError");
        assert_eq!(error.location.offset, 3);
        assert_eq!(error.location.begin.column, 3);
    }
    #[test]
    fn unsupported_source_forms_and_definition_values_fail_explicitly() {
        assert!(declarations("test:///grammar", "module M syntax A=\"a\" !2;", &|| false).is_err());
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
                .parse("test:///input", "12+3", ParseOptions::default(), &|| true)
                .unwrap_err()
                .diagnostic
                .kind,
            "Interrupted"
        );
        let calls = std::cell::Cell::new(0usize);
        parser
            .parse("test:///input", "12+3", ParseOptions::default(), &|| {
                calls.set(calls.get() + 1);
                false
            })
            .unwrap();
        let total = calls.get();
        calls.set(0);
        let error = parser
            .parse("test:///input", "12+3", ParseOptions::default(), &|| {
                calls.set(calls.get() + 1);
                calls.get() >= total
            })
            .unwrap_err()
            .diagnostic;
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
    let insensitive = |text: &String| Some(sym("cilit", vec![Value::String(text.clone())]));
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
        FollowInsensitive(text) => ("follow", insensitive(text)),
        NotFollowInsensitive(text) => ("not-follow", insensitive(text)),
        PrecedeInsensitive(text) => ("precede", insensitive(text)),
        NotPrecedeInsensitive(text) => ("not-precede", insensitive(text)),
        ExcludeInsensitive(text) => ("delete", insensitive(text)),
        BeginLine => ("begin-of-line", None),
        EndLine => ("end-of-line", None),
        AtColumn(column) => ("at-column", Some(Value::Integer((*column).into()))),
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
            ("cilit", [Value::String(text)]) => {
                checks.push(crate::Condition::ExcludeInsensitive(text.clone()))
            }
            ("char-class", [Value::List(ranges)]) => checks.push(crate::Condition::ExcludeClass(
                ranges
                    .iter()
                    .map(character_range)
                    .collect::<Result<_, _>>()?,
            )),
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
            if let ("at-column", Value::Integer(column)) = (name, operand) {
                use num_traits::ToPrimitive;
                checks.push(crate::Condition::AtColumn(
                    column.to_usize().ok_or("Invalid column.")?,
                ));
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
                ("cilit", [Value::String(text)]) => match name {
                    "follow" => crate::Condition::FollowInsensitive(text.clone()),
                    "not-follow" => crate::Condition::NotFollowInsensitive(text.clone()),
                    "delete" => crate::Condition::ExcludeInsensitive(text.clone()),
                    "precede" => crate::Condition::PrecedeInsensitive(text.clone()),
                    "not-precede" => crate::Condition::NotPrecedeInsensitive(text.clone()),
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
