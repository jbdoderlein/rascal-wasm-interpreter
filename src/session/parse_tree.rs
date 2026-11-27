//! ParseTree declarations and runtime tree support.
use super::*;
use crate::fields::{ConstructorFields, Datatype};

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
                (Type::List(Box::new(tree.clone())), "args"),
            ],
        ),
        (
            "cycle",
            vec![(symbol, "symbol"), (Type::Int, "cycleLength")],
        ),
        ("amb", vec![(Type::Set(Box::new(tree)), "alternatives")]),
        ("char", vec![(Type::Int, "character")]),
    ];
    Datatype {
        native_origin: None,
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
                    },
                )
            })
            .collect(),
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
        for name in ["parse", "parser"] {
            self.insert(
                name.into(),
                Binding {
                    value: Value::Builtin(format!("ParseTree::{name}")),
                    ty: Type::Value,
                    inferred: false,
                    callable_declaration: true,
                },
            );
            exports.insert(name.into());
        }
        if let Some(names) = &mut self.session.scopes.get_mut(self.scope).exports {
            names.extend(exports);
        }
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn import_parse_tree(&mut self, span: Span) -> Result<(), ExecutionError> {
        self.import_reification(span)?;
        self.import_native_adt("ParseTree", "Tree", schema(), span)
    }
    pub(super) fn list_relation_call(
        &self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if name != "carrier"
            || !matches!(qualification, None | Some("ListRelation"))
            || !self.session.imports.contains("ListRelation")
        {
            return None;
        }
        Some((|| {
            let fail = || {
                self.error(
                    span,
                    "CallFailed",
                    "carrier requires a list relation with two through five columns.",
                )
            };
            let [input] = args else {
                return Err(fail());
            };
            let Value::List(rows) = &input.value else {
                return Err(fail());
            };
            let fields = match input.ty.unlabel() {
                Type::List(element) => match element.unlabel() {
                    Type::Tuple(fields) if (2..=5).contains(&fields.len()) => Some(fields),
                    Type::Void if rows.is_empty() => {
                        return Ok(TypedValue {
                            value: Value::List(vec![].into()),
                            ty: Type::List(Box::new(Type::Void)),
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let arity = if let Some(fields) = fields {
                fields.len()
            } else if let Some(Value::Tuple(first)) = rows.first() {
                first.len()
            } else if rows.is_empty() {
                2
            } else {
                return Err(fail());
            };
            if !(2..=5).contains(&arity)
                || rows
                    .iter()
                    .any(|row| !matches!(row,Value::Tuple(values) if values.len()==arity))
            {
                return Err(fail());
            }
            // Static type matching binds &T. A failed match retains its value bound.
            let element = fields.map_or(Type::Value, |fields| {
                fields.iter().fold(Type::Void, |ty, field| ty.lub(field))
            });
            let mut values = Vec::new();
            for row in rows {
                self.check(span)?;
                let Value::Tuple(items) = row else {
                    unreachable!("A list relation contains tuples.")
                };
                for item in items {
                    self.check(span)?;
                    values.push(item.clone());
                }
            }
            Ok(TypedValue {
                value: Value::List(values.into()),
                ty: Type::List(Box::new(element)),
            })
        })())
    }
}
