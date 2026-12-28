//! Collection composition, joins, relation projections, and relation selection.
//! Reference: MapResult, RelationResult, and ListRelationResult.

use super::*;

impl Evaluator<'_> {
    pub(super) fn relation_closure(
        &self,
        input: &TypedValue,
        reflexive: bool,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let unsupported = || {
            self.error(
                span,
                "UnsupportedOperation",
                "Closure requires a declared binary relation or list relation.",
            )
        };
        let (rows, element, list) = match (&input.value, input.ty.unlabel()) {
            (Value::Set(rows), Type::Set(element)) => (rows, element, false),
            (Value::List(rows), Type::List(element)) => (rows, element, true),
            _ => return Err(unsupported()),
        };
        match element.unlabel() {
            Type::Void => {}
            Type::Tuple(fields) if rows.is_empty() || fields.len() == 2 => {}
            Type::Tuple(_) => {
                return Err(self.error(span, "Arity", "Relation closure requires two fields."))
            }
            _ => return Err(unsupported()),
        }
        self.check(span)?;
        if rows.len() > 100_000 {
            return Err(self.error(
                span,
                "ResourceLimit",
                "The closure result limit was reached.",
            ));
        }
        let result = if list {
            self.list_closure(rows, reflexive, span)?
        } else {
            self.set_closure(rows, reflexive, span)?
        };
        let value = if list {
            Value::List(result.into())
        } else {
            Value::Set(result.into())
        };
        let actual = value.ty();
        if !actual.is_subtype_of(&input.ty) {
            return Err(self.error(
                span,
                "UnexpectedType",
                format!("Expected {}, but got {}.", input.ty.name(), actual.name()),
            ));
        }
        Ok(TypedValue {
            value,
            ty: input.ty.clone(),
        })
    }

    fn closure_node(
        &self,
        nodes: &mut Vec<Value>,
        value: &Value,
        span: Span,
    ) -> Result<usize, ExecutionError> {
        for (index, node) in nodes.iter().enumerate() {
            self.check(span)?;
            if node.equal(value).map_err(|m| self.semantic(m, span))? {
                return Ok(index);
            }
        }
        nodes.push(value.clone());
        Ok(nodes.len() - 1)
    }

    fn set_closure(
        &self,
        rows: &[Value],
        reflexive: bool,
        span: Span,
    ) -> Result<Vec<Value>, ExecutionError> {
        let mut nodes = vec![];
        let mut edges = vec![];
        for row in rows {
            self.check(span)?;
            let Value::Tuple(row) = row else {
                unreachable!()
            };
            let from = self.closure_node(&mut nodes, &row[0], span)?;
            let to = self.closure_node(&mut nodes, &row[1], span)?;
            edges.push((from, to));
        }
        let mut adjacency = vec![vec![]; nodes.len()];
        for (from, to) in edges {
            adjacency[from].push(to);
        }
        let mut result = vec![];
        for source in 0..nodes.len() {
            self.check(span)?;
            let mut seen = vec![false; nodes.len()];
            let mut pending = Vec::new();
            if reflexive {
                seen[source] = true;
                pending.push(source);
            }
            for &target in &adjacency[source] {
                if !seen[target] {
                    seen[target] = true;
                    pending.push(target);
                }
            }
            let mut cursor = 0;
            while cursor < pending.len() {
                self.check(span)?;
                let node = pending[cursor];
                cursor += 1;
                if result.len() >= 100_000 {
                    return Err(self.error(
                        span,
                        "ResourceLimit",
                        "The closure result limit was reached.",
                    ));
                }
                result.push(Value::Tuple(
                    vec![nodes[source].clone(), nodes[node].clone()].into(),
                ));
                for &target in &adjacency[node] {
                    self.check(span)?;
                    if !seen[target] {
                        seen[target] = true;
                        pending.push(target);
                    }
                }
            }
        }
        Ok(result)
    }

    // The reference keeps existing duplicates, then appends new pairs by composition round.
    fn list_closure(
        &self,
        rows: &[Value],
        reflexive: bool,
        span: Span,
    ) -> Result<Vec<Value>, ExecutionError> {
        let mut nodes = vec![];
        let mut pairs = vec![];
        for row in rows {
            self.check(span)?;
            let Value::Tuple(row) = row else {
                unreachable!()
            };
            let from = self.closure_node(&mut nodes, &row[0], span)?;
            let to = self.closure_node(&mut nodes, &row[1], span)?;
            pairs.push((from, to));
        }
        let mut known: BTreeSet<_> = pairs.iter().copied().collect();
        loop {
            let mut added = vec![];
            for &(from, middle) in &pairs {
                for &(next, to) in &pairs {
                    self.check(span)?;
                    if middle == next && known.insert((from, to)) {
                        if pairs.len() + added.len() >= 100_000 {
                            return Err(self.error(
                                span,
                                "ResourceLimit",
                                "The closure result limit was reached.",
                            ));
                        }
                        added.push((from, to));
                    }
                }
            }
            if added.is_empty() {
                break;
            }
            pairs.extend(added);
        }
        if reflexive {
            for node in (0..nodes.len()).rev() {
                self.check(span)?;
                if pairs.len() >= 100_000 {
                    return Err(self.error(
                        span,
                        "ResourceLimit",
                        "The closure result limit was reached.",
                    ));
                }
                pairs.push((node, node));
            }
        }
        let mut result = Vec::with_capacity(pairs.len());
        for (from, to) in pairs {
            self.check(span)?;
            result.push(Value::Tuple(
                vec![nodes[from].clone(), nodes[to].clone()].into(),
            ));
        }
        Ok(result)
    }

    // Reference: MapResult.composeMap, RelationResult.composeRelation,
    // and ListRelationResult.composeListRelation.
    pub(super) fn collection_composition(
        &self,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let (Type::Map(ak, av), Type::Map(bk, bv), Value::Map(a), Value::Map(b)) = (
            left.ty.unlabel(),
            right.ty.unlabel(),
            &left.value,
            &right.value,
        ) {
            if !av.is_subtype_of(bk) && !bk.is_subtype_of(av) {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Map composition requires comparable value and key types.",
                ));
            }
            let mut result = Vec::new();
            for (key, middle) in a {
                self.check(span)?;
                for (next, value) in b {
                    self.check(span)?;
                    if middle.equal(next).map_err(|m| self.semantic(m, span))? {
                        result.push((key.clone(), value.clone()));
                        break;
                    }
                }
            }
            return Ok(TypedValue {
                value: Value::Map(result.into()),
                ty: Type::Map(ak.clone(), bv.clone()),
            });
        }
        let (at, bt, a, b, set) = match (left.ty.unlabel(), right.ty.unlabel(), &left.value, &right.value) {
            (Type::Set(at), Type::Set(bt), Value::Set(a), Value::Set(b)) => (at, bt, a, b, true),
            (Type::List(at), Type::List(bt), Value::List(a), Value::List(b)) => (at, bt, a, b, false),
            _ => return Err(self.error(span, "UnsupportedOperation", "Composition requires two maps, two binary relations, or two binary list relations.")),
        };
        let fields = |ty: &Type| -> Result<Vec<Type>, ExecutionError> {
            match ty.unlabel() {
                Type::Void => Ok(vec![]),
                Type::Tuple(fields) if fields.len() == 2 => Ok(fields.to_vec()),
                Type::Tuple(_) => {
                    Err(self.error(span, "Arity", "Relation composition requires two fields."))
                }
                _ => Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Composition requires relation operands.",
                )),
            }
        };
        let af = fields(at)?;
        let bf = fields(bt)?;
        let mut result = crate::entries::Elements::default();
        for x in a {
            for y in b {
                self.check(span)?;
                let (Value::Tuple(x), Value::Tuple(y)) = (x, y) else {
                    unreachable!()
                };
                if x[1].equal(&y[0]).map_err(|m| self.semantic(m, span))? {
                    let value = Value::Tuple(vec![x[0].clone(), y[1].clone()].into());
                    if !set || !result.holds(&value).map_err(|m| self.semantic(m, span))? {
                        result.push_new(value);
                    }
                }
            }
        }
        let element = Shared::from(if af.is_empty() || bf.is_empty() {
            Type::Void
        } else {
            Type::Tuple(vec![af[0].clone(), bf[1].clone()].into())
        });
        Ok(TypedValue {
            value: if set {
                Value::Set(result.into())
            } else {
                Value::List(result.into())
            },
            ty: if set {
                Type::Set(element)
            } else {
                Type::List(element)
            },
        })
    }

    pub(super) fn collection_join(
        &self,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let unsupported = || {
            self.error(
                span,
                "UnsupportedOperation",
                format!(
                    "join not supported on {} and {}.",
                    left.ty.name(),
                    right.ty.name()
                ),
            )
        };
        let operand = |input: &TypedValue| match (&input.value, input.ty.unlabel()) {
            (Value::Set(_), Type::Set(element)) => Some((element.as_ref().unlabel().clone(), true)),
            (Value::List(_), Type::List(element)) => {
                Some((element.as_ref().unlabel().clone(), false))
            }
            _ => None,
        };
        let (at, a_set) = operand(left).ok_or_else(unsupported)?;
        let (bt, b_set) = operand(right).ok_or_else(unsupported)?;
        let a_relation = matches!(at, Type::Tuple(_) | Type::Void);
        let b_relation = matches!(bt, Type::Tuple(_) | Type::Void);
        if a_set != b_set && !(a_set && !a_relation && b_relation) {
            return Err(unsupported());
        }
        if !a_set && !a_relation && b_relation {
            return Err(unsupported());
        }
        if !a_relation && !b_relation {
            return self
                .collection_product(left, right, span)
                .ok_or_else(unsupported)?;
        }
        let (Value::List(a) | Value::Set(a)) = &left.value else {
            unreachable!()
        };
        let (Value::List(b) | Value::Set(b)) = &right.value else {
            unreachable!()
        };
        if a_set && !a_relation && b_relation && !b.is_empty() {
            // The JVM uses an out-of-bounds tuple index in joinSet.
            return Err(unsupported());
        }
        // The JVM uses each relation value's arity. Empty relation values have arity zero.
        let fields = |element: Type, empty: bool| match element {
            Type::Tuple(fields) if !empty => {
                fields.into_iter().map(|ty| ty.unlabel().clone()).collect()
            }
            Type::Tuple(_) | Type::Void => vec![],
            element => vec![element],
        };
        let mut types = fields(at, a.is_empty());
        types.extend(fields(bt, b.is_empty()));
        let element = Shared::from(Type::Tuple(types.into()));
        let mut rows = Vec::new();
        for x in a {
            for y in b {
                self.check(span)?;
                let mut row = Vec::new();
                for (value, relation) in [(x, a_relation), (y, b_relation)] {
                    if let (true, Value::Tuple(values)) = (relation, value) {
                        row.extend(values.iter().cloned());
                    } else {
                        row.push(value.clone());
                    }
                }
                rows.push(Value::Tuple(row.into()));
            }
        }
        Ok(if a_set {
            TypedValue {
                value: Value::Set(rows.into()),
                ty: Type::Set(element),
            }
        } else {
            TypedValue {
                value: Value::List(rows.into()),
                ty: Type::List(element),
            }
        })
    }

    pub(super) fn collection_product(
        &self,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (a, b, at, bt, is_set) = match (
            &left.value,
            &right.value,
            left.ty.unlabel(),
            right.ty.unlabel(),
        ) {
            (Value::List(a), Value::List(b), Type::List(at), Type::List(bt)) => {
                (a, b, at, bt, false)
            }
            (Value::Set(a), Value::Set(b), Type::Set(at), Type::Set(bt)) => (a, b, at, bt, true),
            _ => return None,
        };
        Some((|| {
            let mut values = Vec::new();
            for x in a {
                for y in b {
                    self.check(span)?;
                    values.push(Value::Tuple(vec![x.clone(), y.clone()].into()));
                }
            }
            let element = Shared::from(Type::Tuple(
                vec![at.unlabel().clone(), bt.unlabel().clone()].into(),
            ));
            Ok(TypedValue {
                value: if is_set {
                    Value::Set(values.into())
                } else {
                    Value::List(values.into())
                },
                ty: if is_set {
                    Type::Set(element)
                } else {
                    Type::List(element)
                },
            })
        })())
    }

    pub(super) fn project_value(
        &self,
        receiver: &TypedValue,
        indices: &[usize],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        // MapResult.fieldSelect projects the binary relation of map entries.
        if let (Value::Map(entries), Type::Map(key, value)) =
            (&receiver.value, receiver.ty.unlabel())
        {
            let fields = [(**key).clone(), (**value).clone()];
            if indices
                .iter()
                .enumerate()
                .any(|(position, index)| indices[..position].contains(index))
            {
                return Err(self.semantic(
                    "Repeated map projection fields are not supported by the pinned evaluator.",
                    span,
                ));
            }
            if let Some(index) = indices.iter().find(|index| **index > 1) {
                return Err(self.runtime_error(
                    span,
                    "IndexOutOfBounds",
                    "The map projection index must be zero or one.",
                    vec![Value::Integer((*index).into())],
                ));
            }
            let element = crate::fields::projection_type(&fields, indices)
                .map_err(|error| self.error(span, error.kind, error.message))?;
            let mut result = crate::entries::Elements::default();
            for (key, value) in entries {
                self.check(span)?;
                let field = |index: usize| if index == 0 { key } else { value };
                let projected = if let [index] = indices {
                    field(*index).clone()
                } else {
                    Value::Tuple(indices.iter().map(|index| field(*index).clone()).collect())
                };
                if !result
                    .holds(&projected)
                    .map_err(|message| self.semantic(message, span))?
                {
                    result.push_new(projected);
                }
            }
            return Ok(TypedValue {
                value: Value::Set(result.into()),
                ty: Type::Set(Shared::from(element)),
            });
        }
        let (items, element, is_set) = match (&receiver.value, receiver.ty.unlabel()) {
            (Value::List(items), Type::List(element)) => (items, element, false),
            (Value::Set(items), Type::Set(element)) => (items, element, true),
            _ => {
                return crate::fields::project(&receiver.value, &receiver.ty, indices)
                    .map(|(value, ty)| TypedValue { value, ty })
                    .map_err(|e| self.error(span, e.kind, e.message));
            }
        };
        let Type::Tuple(fields) = element.unlabel() else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Field selection requires a relation type.",
            ));
        };
        let projected_element = crate::fields::projection_type(fields, indices)
            .map_err(|e| self.error(span, e.kind, e.message))?;
        let result = if let Some(known) = items.projected(indices) {
            known.clone()
        } else {
            let mut result = crate::entries::Elements::default();
            for item in items {
                self.check(span)?;
                let (value, _) = crate::fields::project(item, element, indices)
                    .map_err(|e| self.error(span, e.kind, e.message))?;
                if !is_set || !result.holds(&value).map_err(|e| self.semantic(e, span))? {
                    result.push_new(value);
                }
            }
            let result = Shared::from(result);
            items.keep_projected(indices, &result);
            result
        };
        Ok(TypedValue {
            value: if is_set {
                Value::Set(result)
            } else {
                Value::List(result)
            },
            ty: if is_set {
                Type::Set(Shared::from(projected_element))
            } else {
                Type::List(Shared::from(projected_element))
            },
        })
    }

    pub(super) fn subscript_keys(
        &mut self,
        indices: &[Expr],
    ) -> Result<Vec<Option<TypedValue>>, ExecutionError> {
        indices
            .iter()
            .map(|index| {
                if matches!(&index.kind, ExprKind::Name(name) if name == "_") {
                    Ok(None)
                } else {
                    self.expr(index).map(Some)
                }
            })
            .collect()
    }

    pub(super) fn single_subscript<'a>(
        &self,
        keys: &'a [Option<TypedValue>],
        span: Span,
    ) -> Result<&'a TypedValue, ExecutionError> {
        if keys.len() != 1 {
            return Err(self.error(
                span,
                "UnsupportedSubscriptArity",
                "This value requires one index.",
            ));
        }
        keys[0].as_ref().ok_or_else(|| {
            self.error(
                span,
                "UnsupportedOperation",
                "This value does not support a wildcard index.",
            )
        })
    }

    pub(super) fn relation_keys_defined(
        &self,
        receiver: &TypedValue,
        count: usize,
        span: Span,
    ) -> Option<Result<bool, ExecutionError>> {
        let arity = match (&receiver.value, receiver.ty.unlabel()) {
            (Value::List(items), Type::List(element)) => match element.unlabel() {
                Type::Tuple(fields) => {
                    if items.is_empty() {
                        0
                    } else {
                        fields.len()
                    }
                }
                _ => return None,
            },
            (Value::Set(_), Type::Set(element)) => match element.unlabel() {
                Type::Tuple(fields) => fields.len(),
                _ => return None,
            },
            _ => return None,
        };
        // The reference checks arity only. It does not validate key types or search rows.
        Some(if count >= arity {
            Err(self.error(
                span,
                "UnsupportedSubscriptArity",
                "Selection must leave at least one relation field.",
            ))
        } else {
            Ok(true)
        })
    }

    pub(super) fn relation_select(
        &self,
        receiver: &TypedValue,
        keys: &[Option<&TypedValue>],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (items, element, is_set) = match (&receiver.value, receiver.ty.unlabel()) {
            (Value::List(items), Type::List(element)) => (items, element, false),
            (Value::Set(items), Type::Set(element)) => (items, element, true),
            _ => return None,
        };
        let Type::Tuple(fields) = element.unlabel() else {
            return None;
        };
        // A single integer indexes a list relation by position.
        if !is_set
            && keys.len() == 1
            && keys[0]
                .as_ref()
                .is_some_and(|key| matches!(key.ty.unlabel(), Type::Int))
        {
            return None;
        }
        Some((|| {
            if keys.len() >= fields.len() {
                return Err(self.error(
                    span,
                    "UnsupportedSubscriptArity",
                    "Selection must leave at least one relation field.",
                ));
            }
            if !is_set && keys.len() == 1 && keys[0].is_none() {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "A single wildcard on a list relation is not supported.",
                ));
            }
            let mut set_keys = Vec::with_capacity(keys.len());
            for (field, key) in fields.iter().zip(keys) {
                let comparable = |ty: &Type| field.is_subtype_of(ty) || ty.is_subtype_of(field);
                set_keys.push(match key {
                    None => false,
                    Some(key) => match key.ty.unlabel() {
                        Type::Set(element) if comparable(element) => true,
                        ty if comparable(ty) => false,
                        _ => {
                            return Err(self.error(
                                span,
                                "UnexpectedType",
                                "The key type does not match the relation field.",
                            ))
                        }
                    },
                });
            }
            let mut selected = Vec::new();
            for item in items {
                self.check(span)?;
                let Value::Tuple(values) = item else {
                    unreachable!("Relation values contain tuples.");
                };
                let mut matches = true;
                for (index, key) in keys.iter().enumerate() {
                    self.check(span)?;
                    let Some(key) = key else { continue };
                    let equal = if set_keys[index] {
                        let Value::Set(keys) = &key.value else {
                            unreachable!()
                        };
                        keys.holds(&values[index])
                    } else {
                        values[index].equal(&key.value)
                    }
                    .map_err(|e| self.semantic(e, span))?;
                    if !equal {
                        matches = false;
                        break;
                    }
                }
                if matches {
                    selected.push(item.clone());
                }
            }
            let selected = TypedValue {
                value: if is_set {
                    Value::Set(selected.into())
                } else {
                    Value::List(selected.into())
                },
                ty: receiver.ty.clone(),
            };
            let indices: Vec<_> = (keys.len()..fields.len()).collect();
            let mut result = self.project_value(&selected, &indices, span)?;
            // The reference builds result field types without labels.
            let tail: Vec<_> = fields[keys.len()..]
                .iter()
                .map(|ty| ty.unlabel().clone())
                .collect();
            let element = if tail.len() == 1 {
                tail[0].clone()
            } else {
                Type::Tuple(tail.into())
            };
            result.ty = if is_set {
                Type::Set(Shared::from(element))
            } else {
                Type::List(Shared::from(element))
            };
            Ok(result)
        })())
    }
}
