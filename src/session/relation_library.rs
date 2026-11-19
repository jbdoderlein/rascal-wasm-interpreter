//! Selected Relation functions. Reference: Relation.rsc and Prelude.indexIterable.
use super::*;

pub(super) fn exports(name: &str) -> bool {
    matches!(
        name,
        "index" | "carrier" | "carrierR" | "carrierX" | "domain" | "range" | "invert" | "ident"
    )
}
impl Evaluator<'_> {
    pub(super) fn relation_library_call(
        &self,
        qualification: Option<&str>,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !self.session.imports.contains("Relation")
            || !matches!(qualification, None | Some("Relation"))
            || !exports(name)
        {
            return None;
        }
        if qualification.is_none() {
            if let Some(first) = args.first() {
                match &first.value {
                    Value::Map(_)
                        if self.session.imports.contains("Map")
                            && matches!(name, "domain" | "range" | "invert") =>
                    {
                        return None
                    }
                    Value::List(_)
                        if (name == "index" && self.session.imports.contains("List"))
                            || (name == "carrier"
                                && self.session.imports.contains("ListRelation")) =>
                    {
                        return None
                    }
                    _ => {}
                }
            }
        }
        Some((|| {
            let fail = || {
                self.runtime_error(
                    span,
                    "CallFailed",
                    "The arguments do not match a supported Relation signature.",
                    vec![Value::List(args.iter().map(|a| a.value.clone()).collect())],
                )
            };
            let filter = matches!(name, "carrierR" | "carrierX");
            if args.len() != if filter { 2 } else { 1 } {
                return Err(fail());
            }
            let Some(input) = args.first() else {
                return Err(fail());
            };
            let (Value::Set(rows), Type::Set(element)) = (&input.value, input.ty.unlabel()) else {
                return Err(fail());
            };
            if name == "ident" {
                let mut result = vec![];
                for value in rows {
                    self.check(span)?;
                    result.push(Value::Tuple(vec![value.clone(), value.clone()].into()));
                }
                return Ok(TypedValue {
                    value: Value::Set(result.into()),
                    ty: Type::Set(Box::new(Type::Tuple(vec![
                        element.unlabel().clone(),
                        element.unlabel().clone(),
                    ]))),
                });
            }
            let fields = match element.unlabel() {
                Type::Tuple(fields) if (2..=5).contains(&fields.len()) => fields
                    .iter()
                    .map(|t| t.unlabel().clone())
                    .collect::<Vec<_>>(),
                Type::Void if rows.is_empty() => vec![Type::Void, Type::Void],
                _ => return Err(fail()),
            };
            if filter {
                let (Value::Set(allowed), Type::Set(allowed_type)) =
                    (&args[1].value, args[1].ty.unlabel())
                else {
                    return Err(fail());
                };
                let common = fields
                    .iter()
                    .fold(allowed_type.unlabel().clone(), |ty, field| ty.lub(field));
                let mut result = vec![];
                for row in rows {
                    self.check(span)?;
                    let Value::Tuple(values) = row else {
                        unreachable!()
                    };
                    let mut keep = true;
                    for value in values {
                        self.check(span)?;
                        let included =
                            contains(allowed, value).map_err(|m| self.semantic(m, span))?;
                        if included != (name == "carrierR") {
                            keep = false;
                            break;
                        }
                    }
                    if keep {
                        result.push(row.clone());
                    }
                }
                return Ok(TypedValue {
                    value: Value::Set(result.into()),
                    ty: Type::Set(Box::new(Type::Tuple(vec![common; fields.len()]))),
                });
            }
            if name == "index" {
                if fields.len() != 2 {
                    return Err(fail());
                }
                let mut result: Vec<(Value, Value)> = vec![];
                for row in rows {
                    self.check(span)?;
                    let Value::Tuple(row) = row else {
                        unreachable!()
                    };
                    if let Some(i) =
                        map_find(&result, &row[0]).map_err(|m| self.semantic(m, span))?
                    {
                        let Value::Set(values) = &mut result[i].1 else {
                            unreachable!()
                        };
                        if !contains(values, &row[1]).map_err(|m| self.semantic(m, span))? {
                            values.push(row[1].clone());
                        }
                    } else {
                        result.push((row[0].clone(), Value::Set(vec![row[1].clone()].into())));
                    }
                }
                return Ok(TypedValue {
                    value: Value::Map(result.into()),
                    ty: Type::Map(
                        Box::new(fields[0].clone()),
                        Box::new(Type::Set(Box::new(fields[1].clone()))),
                    ),
                });
            }
            if name == "carrier" {
                let mut result = vec![];
                for row in rows {
                    self.check(span)?;
                    let Value::Tuple(row) = row else {
                        unreachable!()
                    };
                    for value in row {
                        self.check(span)?;
                        if !contains(&result, value).map_err(|m| self.semantic(m, span))? {
                            result.push(value.clone());
                        }
                    }
                }
                return Ok(TypedValue {
                    value: Value::Set(result.into()),
                    ty: Type::Set(Box::new(
                        fields.iter().fold(Type::Void, |ty, field| ty.lub(field)),
                    )),
                });
            }
            let indices = match name {
                "domain" => vec![0],
                "range" => (1..fields.len()).collect(),
                "invert" => (0..fields.len()).rev().collect(),
                _ => unreachable!(),
            };
            let receiver = TypedValue {
                value: input.value.clone(),
                ty: Type::Set(Box::new(Type::Tuple(fields))),
            };
            self.project_value(&receiver, &indices, span)
        })())
    }
}
