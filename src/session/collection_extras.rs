//! Portable collection operations from List.rsc, Set.rsc, and Prelude.java.

use super::*;

pub(super) fn exports(module: &str, name: &str) -> bool {
    match module {
        "List" => matches!(
            name,
            "sort" | "takeWhile" | "merge" | "mix" | "upTill" | "toMap" | "toMapUnique" | "zip2"
        ),
        "Set" => matches!(
            name,
            "sort" | "power" | "power1" | "toMap" | "toMapUnique"
        ),
        _ => false,
    }
}

fn extra_typed(value: Value, ty: Type) -> TypedValue {
    TypedValue { value, ty }
}
fn extra_list(values: Vec<Value>, element: &Type) -> TypedValue {
    extra_typed(
        Value::List(values.into()),
        Type::List(Box::new(element.clone())),
    )
}

impl Evaluator<'_> {
    pub(super) fn collection_extra(
        &mut self,
        module: &str,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !exports(module, name) || (name == "sort" && args.len() == 1) {
            return None;
        }
        Some(self.collection_extra_result(module, name, args, span))
    }

    fn collection_extra_result(
        &mut self,
        module: &str,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check(span)?;
        if name == "upTill" {
            if args.len() != 1 {
                return Err(self.extra_signature(span));
            }
            let n = self.library_integer(&args[0], span)?;
            // Prelude.java:1913 uses intValue. Do not truncate large integers.
            if n > i32::MAX as i64 || n < i32::MIN as i64 {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This count exceeds the supported integer range.",
                ));
            }
            if n < 0 {
                // The JVM result for a negative count depends on its private cache.
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Negative upTill counts are not supported.",
                ));
            }
            let mut values = Vec::new();
            for i in 0..n {
                self.check(span)?;
                values.push(Value::Integer(i.into()));
            }
            return Ok(extra_list(values, &Type::Int));
        }
        let Some(first) = args.first() else {
            return Err(self.extra_signature(span));
        };
        let (xs, element) = match (&first.value, first.ty.unlabel(), module) {
            (Value::List(xs), Type::List(t), "List") | (Value::Set(xs), Type::Set(t), "Set") => {
                (xs.as_slice(), t.as_ref())
            }
            _ => return Err(self.extra_signature(span)),
        };
        match name {
            "sort" if args.len() == 2 => {
                let Type::Function(_, parameters) = args[1].ty.unlabel() else {
                    return Err(self.extra_signature(span));
                };
                self.extra_bool_callback(&args[1], &[element.clone(), element.clone()], span)?;
                // JavaMethod binds the comparator first, then the collection element type.
                let parameter = Type::Parameter("sort:element".into(), Box::new(Type::Value));
                let mut bindings = BTreeMap::new();
                if !parameters
                    .iter()
                    .rev()
                    .chain(std::iter::once(element))
                    .all(|actual| crate::generics::match_type(&parameter, actual, &mut bindings))
                {
                    return Err(self.extra_signature(span));
                }
                let result_element = crate::generics::substitute(&parameter, &bindings);
                let values = self.extra_sort(xs, element, &args[1], span)?;
                Ok(extra_list(values, &result_element))
            }
            "takeWhile" if args.len() == 2 => {
                self.extra_bool_callback(&args[1], std::slice::from_ref(element), span)?;
                let mut values = Vec::new();
                for x in xs {
                    self.check(span)?;
                    if !self.extra_predicate(
                        &args[1],
                        vec![extra_typed(x.clone(), element.clone())],
                        span,
                    )? {
                        break;
                    }
                    values.push(x.clone());
                }
                Ok(extra_list(values, element))
            }
            "merge" | "mix"
                if (name == "merge" && (2..=3).contains(&args.len()))
                    || (name == "mix" && args.len() == 2) =>
            {
                let (Value::List(ys), Type::List(other)) = (&args[1].value, args[1].ty.unlabel())
                else {
                    return Err(self.extra_signature(span));
                };
                let joined = element.lub(other);
                let callback = args.get(2);
                if let Some(callback) = callback {
                    self.extra_bool_callback(callback, &[joined.clone(), joined.clone()], span)?;
                }
                let mut values = Vec::new();
                let (mut i, mut j) = (0, 0);
                while i < xs.len() && j < ys.len() {
                    self.check(span)?;
                    if name == "mix" {
                        values.push(xs[i].clone());
                        values.push(ys[j].clone());
                        i += 1;
                        j += 1;
                        continue;
                    }
                    let left = extra_typed(xs[i].clone(), joined.clone());
                    let right = extra_typed(ys[j].clone(), joined.clone());
                    let take_left = if let Some(callback) = callback {
                        self.extra_predicate(callback, vec![left, right], span)?
                    } else {
                        matches!(
                            self.binary_typed("<=", left, right, span)?.value,
                            Value::Boolean(true)
                        )
                    };
                    if take_left {
                        values.push(xs[i].clone());
                        i += 1;
                    } else {
                        values.push(ys[j].clone());
                        j += 1;
                    }
                }
                for x in xs[i..].iter().chain(&ys[j..]) {
                    self.check(span)?;
                    values.push(x.clone());
                }
                Ok(extra_list(values, &joined))
            }
            "toMap" | "toMapUnique" if args.len() == 1 => {
                let (key, value) = match element.unlabel() {
                    Type::Tuple(fields) if fields.len() == 2 => {
                        (fields[0].unlabel().clone(), fields[1].unlabel().clone())
                    }
                    Type::Void => (Type::Void, Type::Void),
                    _ => return Err(self.extra_signature(span)),
                };
                let mut entries: Vec<(Value, Value)> = Vec::new();
                for x in xs {
                    self.check(span)?;
                    let Value::Tuple(fields) = x else {
                        return Err(self.extra_signature(span));
                    };
                    if fields.len() != 2 {
                        return Err(self.extra_signature(span));
                    }
                    let mut found = None;
                    for (index, (k, _)) in entries.iter().enumerate() {
                        self.check(span)?;
                        if k.equal(&fields[0]).map_err(|m| self.semantic(m, span))? {
                            found = Some(index);
                            break;
                        }
                    }
                    if let Some(index) = found {
                        if name == "toMapUnique" {
                            // Prelude.toMapUnique throws MultipleKey(key, first, second).
                            return Err(self.runtime_error(
                                span,
                                "MultipleKey",
                                "The collection contains a duplicate map key.",
                                vec![
                                    fields[0].clone(),
                                    entries[index].1.clone(),
                                    fields[1].clone(),
                                ],
                            ));
                        }
                        // Prelude.toMap(ISet) collects a set per key. The tuples of a
                        // relation are distinct, so the values of one key are distinct.
                        let (Value::List(values) | Value::Set(values)) = &mut entries[index].1
                        else {
                            unreachable!()
                        };
                        values.push(fields[1].clone());
                    } else {
                        entries.push((
                            fields[0].clone(),
                            match (name, module) {
                                ("toMap", "Set") => Value::Set(vec![fields[1].clone()].into()),
                                ("toMap", _) => Value::List(vec![fields[1].clone()].into()),
                                _ => fields[1].clone(),
                            },
                        ));
                    }
                }
                let result_value = match (name, module) {
                    ("toMap", "Set") => Type::Set(Box::new(value)),
                    ("toMap", _) => Type::List(Box::new(value)),
                    _ => value,
                };
                Ok(extra_typed(
                    Value::Map(entries.into()),
                    Type::Map(Box::new(key), Box::new(result_value)),
                ))
            }
            // List.rsc zip2(a, b) and zip2(a, defA, b, defB).
            "zip2" if args.len() == 2 || args.len() == 4 => {
                let other = &args[args.len() / 2];
                let (Value::List(ys), Type::List(other_element)) = (&other.value, other.ty.unlabel())
                else {
                    return Err(self.extra_signature(span));
                };
                let (mut left, mut right) = (xs.to_vec(), ys.to_vec());
                let (mut first_type, mut second_type) =
                    (element.clone(), other_element.as_ref().clone());
                if args.len() == 4 {
                    // `&T defA` and `&U defB` pad the shorter list.
                    first_type = first_type.lub(&args[1].ty);
                    second_type = second_type.lub(&args[3].ty);
                    while left.len() < right.len() {
                        self.check(span)?;
                        left.push(args[1].value.clone());
                    }
                    while right.len() < left.len() {
                        self.check(span)?;
                        right.push(args[3].value.clone());
                    }
                } else if left.len() != right.len() {
                    return Err(self.runtime_error(
                        span,
                        "IllegalArgument",
                        "List size mismatch",
                        vec![
                            Value::Tuple(
                                vec![
                                    Value::Integer(left.len().into()),
                                    Value::Integer(right.len().into()),
                                ]
                                .into(),
                            ),
                            Value::String("List size mismatch".into()),
                        ],
                    ));
                }
                let mut values = Vec::with_capacity(left.len());
                for (a, b) in left.into_iter().zip(right) {
                    self.check(span)?;
                    values.push(Value::Tuple(vec![a, b].into()));
                }
                let pair = Type::Tuple(vec![
                    Type::Label(Box::new(first_type), "first".into()),
                    Type::Label(Box::new(second_type), "second".into()),
                ]);
                Ok(extra_list(values, &pair))
            }
            "power" | "power1" if args.len() == 1 => {
                let mut subsets = vec![Value::Set(Vec::new().into())];
                for x in xs {
                    self.check(span)?;
                    let count = subsets.len();
                    for i in 0..count {
                        self.check(span)?;
                        let Value::Set(previous) = &subsets[i] else {
                            unreachable!()
                        };
                        let mut subset = Vec::new();
                        for value in previous {
                            self.check(span)?;
                            subset.push(value.clone());
                        }
                        subset.push(x.clone());
                        subsets.push(Value::Set(subset.into()));
                    }
                }
                if name == "power1" {
                    subsets.remove(0);
                }
                Ok(extra_typed(
                    Value::Set(subsets.into()),
                    Type::Set(Box::new(Type::Set(Box::new(element.clone())))),
                ))
            }
            _ => Err(self.extra_signature(span)),
        }
    }

    fn extra_signature(&self, span: Span) -> ExecutionError {
        self.error(
            span,
            "CallFailed",
            "The arguments do not match a supported collection signature.",
        )
    }

    fn extra_bool_callback(
        &self,
        function: &TypedValue,
        parameters: &[Type],
        span: Span,
    ) -> Result<(), ExecutionError> {
        let result = self.callback_type(function, parameters, span)?;
        if !matches!(result.unlabel(), Type::Bool) {
            return Err(self.extra_signature(span));
        }
        Ok(())
    }

    fn extra_predicate(
        &mut self,
        function: &TypedValue,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        self.check(span)?;
        match self.call(function.clone(), args, span)?.value {
            Value::Boolean(result) => Ok(result),
            _ => Err(self.extra_signature(span)),
        }
    }

    fn extra_sort(
        &mut self,
        xs: &[Value],
        element: &Type,
        callback: &TypedValue,
        span: Span,
    ) -> Result<Vec<Value>, ExecutionError> {
        if let Some(first) = xs.first() {
            if self.extra_predicate(
                callback,
                vec![
                    extra_typed(first.clone(), element.clone()),
                    extra_typed(first.clone(), element.clone()),
                ],
                span,
            )? {
                return Err(self.runtime_error(
                    span,
                    "IllegalArgument",
                    "A sorting comparator must not compare a value as less than itself.",
                    vec![
                        callback.value.clone(),
                        Value::String("A sorting comparator must not compare a value as less than itself.".into()),
                    ],
                ));
            }
        }
        // Merge sorted runs. Each comparison can fail or interrupt evaluation.
        let mut values = xs.to_vec();
        let mut width = 1;
        while width < values.len() {
            self.check(span)?;
            let mut next = Vec::new();
            for start in (0..values.len()).step_by(width.saturating_mul(2)) {
                let middle = (start + width).min(values.len());
                let end = middle.saturating_add(width).min(values.len());
                let (mut i, mut j) = (start, middle);
                while i < middle || j < end {
                    self.check(span)?;
                    let take_right = if i == middle {
                        true
                    } else if j == end {
                        false
                    } else {
                        self.extra_predicate(
                            callback,
                            vec![
                                extra_typed(values[j].clone(), element.clone()),
                                extra_typed(values[i].clone(), element.clone()),
                            ],
                            span,
                        )?
                    };
                    if take_right {
                        next.push(values[j].clone());
                        j += 1;
                    } else {
                        next.push(values[i].clone());
                        i += 1;
                    }
                }
            }
            values = next;
            width = width.saturating_mul(2);
        }
        Ok(values)
    }
}
