//! ParseTree declarations and runtime tree support.
use super::*;
use crate::fields::{ConstructorFields, Datatype};

mod implode;

pub(super) const FUNCTIONS: &[&str] = &[
    "parse",
    "parser",
    "firstAmbiguity",
    "printSymbol",
    "implode",
];

pub(super) fn schema() -> Datatype {
    let span = Span { start: 0, end: 0 };
    let unknown = Expr {
        kind: ExprKind::Location(vec![crate::command::LocationPart::Text(
            "unknown:///".into(),
        )]),
        span,
    };
    let integer = |n: &str| Expr {
        kind: ExprKind::Integer(n.into()),
        span,
    };
    let pair = Expr {
        kind: ExprKind::Tuple(vec![integer("0"), integer("0")]),
        span,
    };
    let error_location = Expr {
        kind: ExprKind::Call(
            Box::new(unknown.clone()),
            vec![
                CallArgument::Positional(integer("0")),
                CallArgument::Positional(integer("0")),
                CallArgument::Positional(pair.clone()),
                CallArgument::Positional(pair),
            ],
        ),
        span,
    };
    let keywords = vec![
        KeywordParameter {
            ty: Type::Loc,
            name: "parseError".into(),
            default: error_location,
            span,
        },
        KeywordParameter {
            ty: Type::Loc,
            name: "src".into(),
            default: unknown,
            span,
        },
    ];
    let tree = Type::Named("Tree".into());
    let symbol = Type::Named("Symbol".into());
    let alternatives = [
        (
            "appl",
            vec![
                (Type::Named("Production".into()), "prod"),
                (Type::List(Shared::from(tree.clone())), "args"),
            ],
        ),
        (
            "cycle",
            vec![(symbol, "symbol"), (Type::Int, "cycleLength")],
        ),
        ("amb", vec![(Type::Set(Shared::from(tree)), "alternatives")]),
        ("char", vec![(Type::Int, "character")]),
    ];
    Datatype {
        native_origin: None,
        order: Vec::new(),
        overloads: BTreeMap::new(),
        common_keywords: Vec::new(),
        reification_incomplete: false,
        parameters: vec![],
        constructors: alternatives
            .into_iter()
            .map(|(name, fields)| {
                (
                    name.into(),
                    ConstructorFields {
                        common_keywords: keywords.len(),
                        positional: fields
                            .into_iter()
                            .map(|(ty, name)| (ty, name.into()))
                            .collect(),
                        keywords: keywords.clone(),
                    }
                    .into(),
                )
            })
            .collect(),
    }
}
pub(super) fn recovery_error_schema() -> Datatype {
    Datatype {
        constructors: BTreeMap::from([(
            "ParseErrorRecovery".into(),
            ConstructorFields {
                common_keywords: 0,
                positional: vec![
                    (Type::Named("RuntimeException".into()), "trigger".into()),
                    (Type::Loc, "src".into()),
                ],
                keywords: vec![],
            }
            .into(),
        )]),
        reification_incomplete: true,
        ..Datatype::default()
    }
}

impl Evaluator<'_> {
    pub(super) fn extend_parse_tree(&mut self, span: Span) -> Result<TypedValue, ExecutionError> {
        self.import_parse_tree(span)?;
        self.session.imports.insert("ParseTree".into());
        let mut exports = schema().constructors.into_keys().collect::<BTreeSet<_>>();
        for (name, datatype) in crate::reification::schemas() {
            if name != "type" {
                exports.extend(datatype.constructors.keys().cloned());
            }
        }
        for &name in FUNCTIONS {
            self.insert(
                name,
                Binding {
                    value: Value::Builtin(format!("ParseTree::{name}")),
                    ty: Type::Value,
                    inferred: false,
                    callable_declaration: true,
                },
            );
            exports.insert(name.into());
        }
        exports.insert("ParseErrorRecovery".into());
        if let Some(names) = &mut self.session.scopes.get_mut(self.scope).exports {
            names.extend(exports);
        }
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn import_parse_tree(&mut self, span: Span) -> Result<(), ExecutionError> {
        self.import_reification(span)?;
        self.import_native_adt("ParseTree", "Tree", schema(), span)?;
        self.import_native_adt(
            "ParseTree",
            "RuntimeException",
            recovery_error_schema(),
            span,
        )
    }
}
