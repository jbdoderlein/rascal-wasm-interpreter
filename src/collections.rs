//! Collection operators and slices for immutable runtime values.
//!
//! Sources in the pinned Rascal checkout:
//! - `rascal/src/org/rascalmpl/interpreter/result/ListResult.java`,
//!   `addList`, `subtractList`, and `intersectList`.
//! - `rascal/src/org/rascalmpl/interpreter/result/SetOrRelationResult.java`,
//!   `addSet`, `subtractSet`, and `intersectSet`.
//! - `rascal/src/org/rascalmpl/interpreter/result/SetResult.java`,
//!   `lessThanOrEqualSet`.
//! - `rascal/src/org/rascalmpl/interpreter/result/MapResult.java`,
//!   `addMap`, `subtractMap`, `intersectMap`, and `lessThanOrEqualMap`.
//!
//! Map operations use vallang `IMap.join`, `IMap.remove`, and `IMap.common`.
//! Removal compares keys. Intersection compares keys and values. The right map wins during addition.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::entries::{Elements, Entries};
use crate::value::{contains, Value};

#[derive(Debug)]
pub(crate) struct CollectionError {
    pub kind: &'static str,
    pub message: String,
}

pub(crate) fn poll(interrupt: &dyn Fn() -> bool) -> Result<(), CollectionError> {
    if interrupt() {
        Err(CollectionError {
            kind: "Interrupted",
            message: "Collection evaluation was interrupted.".into(),
        })
    } else {
        Ok(())
    }
}

fn equality_error(message: &'static str) -> CollectionError {
    CollectionError {
        kind: "UnsupportedOperation",
        message: message.into(),
    }
}

// Limit each search batch so that long searches check for interruption.
pub(crate) fn checked_contains(
    values: &[Value],
    value: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<bool, CollectionError> {
    for batch in values.chunks(64) {
        poll(interrupt)?;
        if contains(batch, value).map_err(equality_error)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn set_insert(
    values: crate::shared::Shared<Elements>,
    element: Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<Value, CollectionError> {
    poll(interrupt)?;
    if values.holds(&element).map_err(equality_error)? {
        return Ok(Value::Set(values));
    }
    let mut values = Elements::with_room(values, 1);
    values.push_new(element);
    Ok(Value::Set(values.into()))
}

pub(crate) fn binary(
    op: &str,
    left: Value,
    right: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<Value, CollectionError> {
    poll(interrupt)?;
    match (op, left, right) {
        // The sum with an empty collection is the other operand.
        ("+", Value::List(left), Value::List(items)) if left.is_empty() => {
            Ok(Value::List(items.clone()))
        }
        ("+", Value::Set(left), Value::Set(items)) if left.is_empty() => {
            Ok(Value::Set(items.clone()))
        }
        ("+", Value::Map(left), Value::Map(items)) if left.is_empty() => {
            Ok(Value::Map(items.clone()))
        }
        ("+", left @ Value::List(_), Value::List(items))
        | ("+", left @ Value::Set(_), Value::Set(items))
            if items.is_empty() =>
        {
            Ok(left)
        }
        ("+", left @ Value::Map(_), Value::Map(items)) if items.is_empty() => Ok(left),
        ("+", Value::List(left), Value::List(right)) => {
            let mut result = Elements::with_room(left, right.len());
            for value in right {
                poll(interrupt)?;
                result.push_new(value.clone());
            }
            Ok(Value::List(result.into()))
        }
        ("-", Value::List(left), Value::List(right)) => {
            let mut result = Vec::new();
            for value in &left {
                poll(interrupt)?;
                result.push(value.clone());
            }
            for value in right {
                poll(interrupt)?;
                for index in 0..result.len() {
                    poll(interrupt)?;
                    if result[index].equal(value).map_err(equality_error)? {
                        result.remove(index);
                        break;
                    }
                }
            }
            Ok(Value::List(result.into()))
        }
        ("&", Value::List(left), Value::List(right)) => {
            let mut result = Vec::new();
            for value in &left {
                poll(interrupt)?;
                if right.holds(value).map_err(equality_error)? {
                    result.push(value.clone());
                }
            }
            Ok(Value::List(result.into()))
        }
        ("+", Value::Set(left), Value::Set(right)) => {
            // The copy keeps the index of the left set.
            let mut result = Elements::with_room(left, right.len());
            for value in right {
                poll(interrupt)?;
                if !result.holds(value).map_err(equality_error)? {
                    result.push_new(value.clone());
                }
            }
            Ok(Value::Set(result.into()))
        }
        ("-" | "&", Value::Set(left), Value::Set(right)) => {
            let mut result = Vec::new();
            for value in &left {
                poll(interrupt)?;
                if right.holds(value).map_err(equality_error)? == (op == "&") {
                    result.push(value.clone());
                }
            }
            Ok(Value::Set(result.into()))
        }
        ("<" | "<=" | ">" | ">=", Value::Set(left), Value::Set(right)) => {
            let (subset, superset) = if op.starts_with('>') {
                (right, &left)
            } else {
                (&left, right)
            };
            let mut included = true;
            for value in subset {
                poll(interrupt)?;
                if !superset.holds(value).map_err(equality_error)? {
                    included = false;
                }
            }
            Ok(Value::Boolean(
                included && (op.len() == 2 || subset.len() != superset.len()),
            ))
        }
        ("+", Value::Map(left), Value::Map(right)) => {
            // The copy keeps the index of the left map.
            let mut result = Entries::with_room(left, right.len());
            for (key, value) in right {
                poll(interrupt)?;
                if let Some(index) = result.find(key).map_err(equality_error)? {
                    result.replace(index, (key.clone(), value.clone()));
                } else {
                    result.push_new((key.clone(), value.clone()));
                }
            }
            Ok(Value::Map(result.into()))
        }
        ("<" | "<=" | ">" | ">=", Value::Map(left), Value::Map(right)) => {
            let (subset, superset) = if op.starts_with('>') {
                (right, &left)
            } else {
                (&left, right)
            };
            for (key, value) in subset {
                poll(interrupt)?;
                let Some(index) = superset.find(key).map_err(equality_error)? else {
                    return Ok(Value::Boolean(false));
                };
                if !value.equal(&superset[index].1).map_err(equality_error)? {
                    return Ok(Value::Boolean(false));
                }
            }
            Ok(Value::Boolean(
                op.len() == 2 || subset.len() != superset.len(),
            ))
        }
        ("-" | "&", Value::Map(left), Value::Map(right)) => {
            let mut result = Vec::new();
            for (key, value) in &left {
                poll(interrupt)?;
                let index = right.find(key).map_err(equality_error)?;
                let keep = if op == "-" {
                    index.is_none()
                } else if let Some(index) = index {
                    value.equal(&right[index].1).map_err(equality_error)?
                } else {
                    false
                };
                if keep {
                    result.push((key.clone(), value.clone()));
                }
            }
            Ok(Value::Map(result.into()))
        }
        _ => Err(CollectionError {
            kind: "UnsupportedOperation",
            message: format!("Operator {op} is not supported for these collection operands."),
        }),
    }
}

/// Apply the pinned `ElementResult.slice` bound rules without integer narrowing.
/// See `rascal/src/org/rascalmpl/interpreter/result/ElementResult.java:216`.
/// The second argument gives a position. Subtract the first position to obtain the step.
/// Negative start and end bounds count from the end, then clamp to `[0, length]`.
/// Negative second positions count from the end without clamping.
/// A zero step produces an empty value.
/// Loop bounds follow `ListOrRelationResult.makeSlice` and `StringResult.makeSlice`.
/// Strings use Unicode code points, as `StringResult.makeSlice` requires.
pub(crate) fn slice(
    value: &Value,
    start: Option<&BigInt>,
    second: Option<&BigInt>,
    end: Option<&BigInt>,
    interrupt: &dyn Fn() -> bool,
) -> Result<Value, CollectionError> {
    poll(interrupt)?;
    let mut characters = Vec::new();
    let length = match value {
        Value::List(values)
        | Value::Node {
            children: values, ..
        }
        | Value::Data { fields: values, .. } => values.len(),
        Value::String(text) => {
            for character in text.chars() {
                poll(interrupt)?;
                characters.push(character);
            }
            characters.len()
        }
        _ => {
            return Err(CollectionError {
                kind: "UnexpectedType",
                message: "A slice requires a list, a string, or a node.".into(),
            });
        }
    };
    let len = BigInt::from(length);
    let normalize = |bound: &BigInt| {
        let index = if bound.is_negative() {
            bound + &len
        } else {
            bound.clone()
        };
        index.max(BigInt::zero()).min(len.clone())
    };
    let mut first_index = start.map(normalize).unwrap_or_default();
    let mut end_index = end.map(normalize).unwrap_or_else(|| len.clone());
    if first_index == len && end_index < first_index {
        first_index = &len - 1;
    }
    let second_index = if let Some(second) = second {
        let index = if second.is_negative() {
            second + &len
        } else {
            second.clone()
        };
        if start.is_some() || end.is_some() {
            if start.is_none() && index > end_index {
                first_index = &len - 1;
            }
            if end.is_none() && index < first_index {
                end_index = BigInt::from(-1);
            }
        }
        index
    } else if first_index <= end_index {
        &first_index + 1
    } else {
        &first_index - 1
    };
    let step = second_index - &first_index;
    let forward = first_index <= end_index;
    let mut values = Vec::new();
    let mut text = String::new();
    if length != 0 && first_index < len && !step.is_zero() {
        let mut index = first_index;
        while !index.is_negative()
            && if forward {
                index < end_index
            } else {
                index > end_index && index < len
            }
        {
            poll(interrupt)?;
            // The loop bounds prove that this index fits the collection length.
            let position = index.to_usize().expect("The slice index fits usize.");
            match value {
                Value::List(items)
                | Value::Node {
                    children: items, ..
                }
                | Value::Data { fields: items, .. } => values.push(items[position].clone()),
                Value::String(_) => text.push(characters[position]),
                _ => unreachable!(),
            }
            index += &step;
        }
    }
    Ok(match value {
        Value::List(_) | Value::Node { .. } | Value::Data { .. } => Value::List(values.into()),
        Value::String(_) => Value::String(text),
        _ => unreachable!(),
    })
}

// Assignable.Slice/SliceStep normalize negative bounds without read-slice clamping.
// IList.replace and StringValue.replace cycle the replacement over selected positions.
pub(crate) fn replace_slice(
    value: &Value,
    start: Option<&BigInt>,
    second: Option<&BigInt>,
    end: Option<&BigInt>,
    replacement: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<Value, CollectionError> {
    poll(interrupt)?;
    match (value, replacement) {
        (Value::List(items), Value::List(replacement)) => Ok(Value::List(
            replace_items(items, start, second, end, replacement, false, interrupt)?.into(),
        )),
        (
            Value::Node {
                name,
                children,
                keywords,
            },
            Value::List(replacement),
        ) => Ok(Value::Node {
            name: name.clone(),
            children: replace_node_children(children, start, second, end, replacement, interrupt)?
                .into(),
            keywords: keywords.clone(),
        }),
        (Value::Node { .. }, _) => Err(CollectionError {
            kind: "UnexpectedType",
            message: "Node slice replacement requires a list.".into(),
        }),
        (Value::String(text), Value::String(replacement)) => {
            let characters = |text: &str| -> Result<Vec<char>, CollectionError> {
                text.chars()
                    .map(|c| {
                        poll(interrupt)?;
                        Ok(c)
                    })
                    .collect()
            };
            let items = characters(text)?;
            let replacement = characters(replacement)?;
            if items.is_empty() {
                if start.is_none_or(|i| i.is_zero()) && end.is_none_or(|i| i.is_zero()) {
                    return Ok(Value::String(replacement.into_iter().collect()));
                }
                return Err(replacement_bounds());
            }
            Ok(Value::String(
                replace_items(&items, start, second, end, &replacement, true, interrupt)?
                    .into_iter()
                    .collect(),
            ))
        }
        (Value::List(_) | Value::String(_), _) => Err(CollectionError {
            kind: "UnexpectedType",
            message: "The replacement must have the receiver's collection type.".into(),
        }),
        _ => Err(CollectionError {
            kind: "UnsupportedSlice",
            message: "Slice assignment requires a list or a string.".into(),
        }),
    }
}
// Reference: Assignable.Slice/SliceStep and vallang 1.1.1 INode.replace.
// Keep this algorithm separate from IList.replace, including equal bounds.
fn replace_node_children(
    children: &[Value],
    start: Option<&BigInt>,
    second: Option<&BigInt>,
    end: Option<&BigInt>,
    replacement: &[Value],
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<Value>, CollectionError> {
    let unsupported = || CollectionError {
        kind: "UnsupportedOperation",
        message: "This node slice exceeds the supported reference integer range.".into(),
    };
    let len = i32::try_from(children.len()).map_err(|_| unsupported())? as i64;
    let normalize = |bound: &BigInt| -> Result<i64, CollectionError> {
        let i = bound.to_i32().ok_or_else(unsupported)? as i64;
        Ok(if i < 0 { i + len } else { i })
    };
    let mut first = start.map(normalize).transpose()?.unwrap_or(0);
    let mut last = end.map(normalize).transpose()?.unwrap_or(len);
    let second = if let Some(second) = second {
        let second = normalize(second)?;
        if start.is_some() || end.is_some() {
            if start.is_none() && second > last {
                first = len - 1;
            }
            if end.is_none() && second < first {
                last = -1;
            }
        }
        second
    } else if first <= last {
        first + 1
    } else {
        first - 1
    };
    let increment = (second - first).abs();
    // These intermediate integers must fit the reference Java arithmetic.
    if increment > i32::MAX as i64 || second > i32::MAX as i64 {
        return Err(unsupported());
    }
    let forward = first < last;
    let direction = if forward { 1 } else { -1 };
    let mut index = if forward { 0 } else { len - 1 };
    let mut result = Vec::new();
    let old = |index: i64| -> Result<Value, CollectionError> {
        usize::try_from(index)
            .ok()
            .and_then(|i| children.get(i))
            .cloned()
            .ok_or_else(replacement_bounds)
    };
    while if forward {
        index < first
    } else {
        index > first
    } {
        poll(interrupt)?;
        result.push(old(index)?);
        index += direction;
    }
    let mut next = 0;
    let mut wrapped = false;
    while if forward { index < last } else { index > last } {
        poll(interrupt)?;
        result.push(
            replacement
                .get(next)
                .cloned()
                .ok_or_else(replacement_bounds)?,
        );
        next += 1;
        if next == replacement.len() {
            next = 0;
            wrapped = true;
        }
        index += direction;
        // INode.replace advances once even when the increment is zero.
        let mut skipped = 1;
        while skipped < increment && if forward { index < last } else { index > last } {
            poll(interrupt)?;
            result.push(old(index)?);
            index += direction;
            skipped += 1;
        }
    }
    if !wrapped {
        for value in &replacement[next..] {
            poll(interrupt)?;
            result.push(value.clone());
        }
    }
    while if forward { index < len } else { index >= 0 } {
        poll(interrupt)?;
        result.push(old(index)?);
        index += direction;
    }
    if !forward {
        result.reverse();
    }
    Ok(result)
}
fn replacement_bounds() -> CollectionError {
    CollectionError {
        kind: "IndexOutOfBounds",
        message: "Slice replacement reached an invalid index.".into(),
    }
}
fn replace_items<T: Clone>(
    items: &[T],
    start: Option<&BigInt>,
    second: Option<&BigInt>,
    end: Option<&BigInt>,
    replacement: &[T],
    string: bool,
    interrupt: &dyn Fn() -> bool,
) -> Result<Vec<T>, CollectionError> {
    let len = BigInt::from(items.len());
    let normalize = |i: &BigInt| if i.is_negative() { i + &len } else { i.clone() };
    let mut first = start.map(normalize).unwrap_or_default();
    let mut end_index = end.map(normalize).unwrap_or_else(|| len.clone());
    let second_index = if let Some(second) = second {
        let second = normalize(second);
        if start.is_some() || end.is_some() {
            if start.is_none() && second > end_index {
                first = &len - 1;
            }
            if end.is_none() && second < first {
                end_index = BigInt::from(-1);
            }
        }
        second
    } else if first <= end_index {
        &first + 1
    } else {
        &first - 1
    };
    let increment = (second_index - &first).abs().max(BigInt::from(1));
    let forward = first < end_index || (string && first == end_index);
    let direction = BigInt::from(if forward { 1 } else { -1 });
    let mut index = if forward { BigInt::zero() } else { &len - 1 };
    let mut result = Vec::new();
    let old = |index: &BigInt| -> Result<T, CollectionError> {
        index
            .to_usize()
            .and_then(|i| items.get(i))
            .cloned()
            .ok_or_else(replacement_bounds)
    };
    while if forward {
        index < first
    } else {
        index > first
    } {
        poll(interrupt)?;
        result.push(old(&index)?);
        index += &direction;
    }
    let mut replacement_index = 0;
    let mut wrapped = false;
    while if forward {
        index < end_index
    } else {
        index > end_index
    } {
        poll(interrupt)?;
        let value = replacement
            .get(replacement_index)
            .cloned()
            .ok_or_else(replacement_bounds)?;
        result.push(value);
        replacement_index += 1;
        if replacement_index == replacement.len() {
            replacement_index = 0;
            wrapped = true;
        }
        index += &direction;
        let mut skipped = BigInt::from(1);
        while skipped < increment
            && if forward {
                index < end_index
            } else {
                index > end_index
            }
        {
            poll(interrupt)?;
            result.push(old(&index)?);
            index += &direction;
            skipped += 1;
        }
    }
    if !wrapped {
        for value in &replacement[replacement_index..] {
            poll(interrupt)?;
            result.push(value.clone());
        }
    }
    while if forward {
        index < len
    } else {
        index >= BigInt::zero()
    } {
        poll(interrupt)?;
        result.push(old(&index)?);
        index += &direction;
    }
    if !forward {
        result.reverse();
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn integers(xs: &[i64]) -> Vec<Value> {
        xs.iter().map(|n| Value::Integer((*n).into())).collect()
    }

    fn list(xs: &[i64]) -> Value {
        Value::List(integers(xs).into())
    }

    fn set(xs: &[i64]) -> Value {
        Value::Set(integers(xs).into())
    }

    fn map(xs: &[(i64, i64)]) -> Value {
        Value::Map(
            xs.iter()
                .map(|(k, v)| (Value::Integer((*k).into()), Value::Integer((*v).into())))
                .collect(),
        )
    }

    fn same(actual: Value, expected: Value) {
        assert!(
            actual.equal(&expected).unwrap(),
            "{actual:?} != {expected:?}"
        );
    }

    fn operation(op: &str, left: &Value, right: &Value) -> Value {
        binary(op, left.clone(), right, &|| false).unwrap()
    }

    fn node() -> Value {
        Value::Node {
            name: "f".into(),
            children: vec![0, 1, 2, 3, 4]
                .into_iter()
                .map(|i| Value::Integer(i.into()))
                .collect(),
            keywords: std::collections::BTreeMap::from([("keep".into(), Value::Boolean(true))])
                .into(),
        }
    }
    #[test]
    fn node_slices_return_children_and_replacements_keep_keywords() {
        let node = node();
        same(sliced(&node, Some(4), Some(2), None), list(&[4, 2, 0]));
        for (first, second, end, replacement, expected) in [
            (
                Some(1),
                None,
                Some(3),
                vec![8],
                "\"f\"(0,8,8,3,4,keep=true)",
            ),
            (
                Some(4),
                Some(2),
                None,
                vec![8, 9],
                "\"f\"(8,1,9,3,8,keep=true)",
            ),
            (
                Some(2),
                None,
                Some(2),
                vec![8, 9],
                "\"f\"(0,1,2,9,8,3,4,keep=true)",
            ),
            (
                Some(1),
                Some(1),
                Some(4),
                vec![8],
                "\"f\"(0,8,8,8,4,keep=true)",
            ),
            (Some(2), None, Some(2), vec![], "\"f\"(0,1,2,3,4,keep=true)"),
        ] {
            let first = first.map(BigInt::from);
            let second = second.map(BigInt::from);
            let end = end.map(BigInt::from);
            let result = replace_slice(
                &node,
                first.as_ref(),
                second.as_ref(),
                end.as_ref(),
                &list(&replacement),
                &|| false,
            )
            .unwrap();
            assert_eq!(result.display(), expected);
        }
        assert_eq!(node.display(), "\"f\"(0,1,2,3,4,keep=true)");
        assert_eq!(
            replace_slice(&node, None, None, None, &list(&[]), &|| false)
                .unwrap_err()
                .kind,
            "IndexOutOfBounds"
        );
        assert_eq!(
            replace_slice(&node, None, None, None, &Value::Boolean(true), &|| false)
                .unwrap_err()
                .kind,
            "UnexpectedType"
        );
        assert_eq!(
            replace_slice(&node, None, None, None, &list(&[8]), &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
    }

    fn sliced(value: &Value, start: Option<i64>, second: Option<i64>, end: Option<i64>) -> Value {
        slice(
            value,
            start.map(BigInt::from).as_ref(),
            second.map(BigInt::from).as_ref(),
            end.map(BigInt::from).as_ref(),
            &|| false,
        )
        .unwrap()
    }

    // Operator cases extend LanguageExercise.listOperations, setOperations, and mapOperations.
    // Duplicate and key/value cases follow the pinned JVM probes and sources cited above.
    #[test]
    fn list_addition_preserves_order_duplicates_and_inputs() {
        let left = list(&[1, 2, 1]);
        same(
            operation("+", &left, &list(&[3, 1])),
            list(&[1, 2, 1, 3, 1]),
        );
        same(left, list(&[1, 2, 1]));
        same(operation("+", &list(&[]), &list(&[1])), list(&[1]));
    }

    #[test]
    fn list_subtraction_removes_one_first_occurrence_per_right_value() {
        same(
            operation("-", &list(&[1, 2, 1, 3, 1]), &list(&[1, 1, 9])),
            list(&[2, 3, 1]),
        );
        same(operation("-", &list(&[1]), &list(&[1, 1])), list(&[]));
    }

    #[test]
    fn list_intersection_keeps_left_duplicates_and_order() {
        for right in [list(&[2, 1]), list(&[1, 2])] {
            same(
                operation("&", &list(&[1, 2, 1, 3, 2]), &right),
                list(&[1, 2, 1, 2]),
            );
        }
        let nested = Value::List(vec![set(&[1, 2]), set(&[3])].into());
        same(
            operation("&", &nested, &Value::List(vec![set(&[2, 1])].into())),
            Value::List(vec![set(&[1, 2])].into()),
        );
    }

    #[test]
    fn set_algebra_uses_semantic_membership() {
        same(
            operation("+", &set(&[2, 1]), &set(&[2, 3])),
            set(&[1, 2, 3]),
        );
        same(operation("-", &set(&[2, 1]), &set(&[2, 3])), set(&[1]));
        same(operation("&", &set(&[2, 1]), &set(&[2, 3])), set(&[2]));
        let left = Value::Set(vec![map(&[(1, 2), (3, 4)])].into());
        let right = Value::Set(vec![map(&[(3, 4), (1, 2)])].into());
        same(operation("+", &left, &right), left);
    }

    #[test]
    fn set_comparisons_distinguish_proper_equal_empty_and_incomparable() {
        for (op, left, right, expected) in [
            ("<", set(&[1]), set(&[1, 2]), true),
            ("<=", set(&[2, 1]), set(&[1, 2]), true),
            ("<", set(&[2, 1]), set(&[1, 2]), false),
            (">", set(&[1, 2]), set(&[1]), true),
            (">=", set(&[2, 1]), set(&[1, 2]), true),
            (">", set(&[2, 1]), set(&[1, 2]), false),
            ("<", set(&[]), set(&[1]), true),
            ("<=", set(&[]), set(&[]), true),
            ("<", set(&[]), set(&[]), false),
            ("<=", set(&[1]), set(&[2]), false),
            (">=", set(&[1]), set(&[2]), false),
        ] {
            same(operation(op, &left, &right), Value::Boolean(expected));
        }
    }

    #[test]
    fn map_addition_uses_right_values_and_semantic_keys() {
        same(
            operation("+", &map(&[(1, 10), (2, 20)]), &map(&[(2, 99), (3, 30)])),
            map(&[(1, 10), (2, 99), (3, 30)]),
        );
        let left = Value::Map(vec![(set(&[1, 2]), list(&[10]))].into());
        let right = Value::Map(vec![(set(&[2, 1]), list(&[20]))].into());
        same(operation("+", &left, &right), right);
    }

    #[test]
    fn map_subtraction_uses_keys_without_comparing_values() {
        same(
            operation("-", &map(&[(1, 10), (2, 20)]), &map(&[(1, 99)])),
            map(&[(2, 20)]),
        );
        let functions =
            Value::Map(vec![(Value::Integer(1.into()), Value::Builtin("f".into()))].into());
        same(operation("-", &functions, &map(&[(1, 99)])), map(&[]));
    }

    #[test]
    fn map_intersection_requires_equal_keys_and_values() {
        same(
            operation(
                "&",
                &map(&[(1, 10), (2, 20)]),
                &map(&[(1, 99), (2, 20), (3, 30)]),
            ),
            map(&[(2, 20)]),
        );
        same(operation("&", &map(&[(1, 10)]), &map(&[(1, 99)])), map(&[]));
        let left = Value::Map(vec![(set(&[1, 2]), set(&[3, 4]))].into());
        let right = Value::Map(vec![(set(&[2, 1]), set(&[4, 3]))].into());
        same(operation("&", &left, &right), left);
    }

    #[test]
    fn invalid_operations_and_function_equality_report_errors() {
        for (op, left, right) in [
            ("&", map(&[]), list(&[])),
            ("*", set(&[1]), set(&[2])),
            ("<", list(&[1]), list(&[2])),
        ] {
            assert_eq!(
                binary(op, left, &right, &|| false).unwrap_err().kind,
                "UnsupportedOperation"
            );
        }
        let functions = Value::List(vec![Value::Builtin("f".into())].into());
        assert_eq!(
            binary("&", functions.clone(), &functions, &|| false)
                .unwrap_err()
                .kind,
            "UnsupportedOperation"
        );
        let functions =
            Value::Map(vec![(Value::Integer(1.into()), Value::Builtin("f".into()))].into());
        assert_eq!(
            binary("&", functions.clone(), &functions, &|| false)
                .unwrap_err()
                .kind,
            "UnsupportedOperation"
        );
        assert_eq!(
            slice(&set(&[1]), None, None, None, &|| false)
                .unwrap_err()
                .kind,
            "UnexpectedType"
        );
    }

    // Slice cases follow ElementResult.slice and the list/string makeSlice methods.
    #[test]
    fn slice_defaults_and_positions_match_language_exercise() {
        let xs = list(&[0, 1, 2, 3, 4, 5]);
        same(sliced(&xs, None, None, None), xs.clone());
        same(sliced(&xs, Some(1), None, Some(4)), list(&[1, 2, 3]));
        same(sliced(&xs, None, None, Some(2)), list(&[0, 1]));
        same(sliced(&xs, Some(4), None, None), list(&[4, 5]));
        same(sliced(&xs, Some(0), Some(2), Some(6)), list(&[0, 2, 4]));
        same(sliced(&list(&[]), Some(4), Some(-2), Some(-10)), list(&[]));
    }

    #[test]
    fn negative_and_large_bounds_normalize_then_clamp() {
        let xs = list(&[0, 1, 2, 3, 4, 5]);
        same(sliced(&xs, Some(-4), None, Some(-1)), list(&[2, 3, 4]));
        same(sliced(&xs, Some(-100), None, Some(100)), xs.clone());
        let huge = BigInt::from(1) << 200;
        same(
            slice(&xs, Some(&(-&huge)), None, Some(&huge), &|| false).unwrap(),
            xs.clone(),
        );
        same(
            slice(&xs, Some(&huge), None, None, &|| false).unwrap(),
            list(&[]),
        );
        // A clamped start at length moves to the last element for reverse slices.
        same(sliced(&xs, Some(100), None, Some(2)), list(&[5, 4, 3]));
    }

    #[test]
    fn reverse_slices_apply_the_reference_default_rules() {
        let xs = list(&[0, 1, 2, 3, 4, 5]);
        same(sliced(&xs, Some(4), None, Some(1)), list(&[4, 3, 2]));
        same(sliced(&xs, Some(5), Some(3), None), list(&[5, 3, 1]));
        same(sliced(&xs, None, Some(4), Some(1)), list(&[5, 4, 3, 2]));
        same(sliced(&xs, Some(-1), Some(-3), None), list(&[5, 3, 1]));
        // When both bounds are absent, the second position does not infer reverse bounds.
        same(sliced(&xs, None, Some(-1), None), list(&[0, 5]));
        same(sliced(&xs, Some(4), Some(5), Some(1)), list(&[4, 5]));
        same(sliced(&xs, Some(1), Some(0), Some(4)), list(&[1, 0]));
    }

    #[test]
    fn strings_slice_unicode_code_points_including_combining_marks() {
        let text = Value::String("a😀e\u{301}𝄞z".into());
        same(
            sliced(&text, Some(1), None, Some(4)),
            Value::String("😀e\u{301}".into()),
        );
        same(
            sliced(&text, Some(-2), None, None),
            Value::String("𝄞z".into()),
        );
        same(
            sliced(&text, Some(5), Some(3), None),
            Value::String("z\u{301}😀".into()),
        );
        same(
            sliced(&Value::String(String::new()), None, None, None),
            Value::String(String::new()),
        );
    }

    #[test]
    fn zero_and_arbitrary_precision_steps_do_not_overflow() {
        let xs = list(&[0, 1, 2, 3]);
        same(sliced(&xs, Some(1), Some(1), Some(3)), list(&[]));
        same(
            sliced(&Value::String("abc".into()), Some(1), Some(1), None),
            Value::String(String::new()),
        );
        let huge = BigInt::from(1) << 200;
        same(
            slice(&xs, None, Some(&huge), None, &|| false).unwrap(),
            list(&[0]),
        );
        same(
            slice(&xs, None, Some(&(-huge)), None, &|| false).unwrap(),
            list(&[0]),
        );
    }

    #[test]
    fn interruption_stops_entry_searches_and_slice_loops() {
        assert_eq!(
            binary("+", list(&[]), &list(&[]), &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        assert_eq!(
            slice(&list(&[]), None, None, None, &|| true)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        let large = list(&(0..1024).collect::<Vec<_>>());
        let calls = Cell::new(0);
        let stop = || {
            calls.set(calls.get() + 1);
            calls.get() == 5
        };
        assert_eq!(
            binary("&", large.clone(), &list(&[-1]), &stop)
                .unwrap_err()
                .kind,
            "Interrupted"
        );
        calls.set(0);
        assert_eq!(
            slice(&large, None, None, None, &stop).unwrap_err().kind,
            "Interrupted"
        );
        calls.set(0);
        let text = Value::String("😀".repeat(1024));
        assert_eq!(
            slice(&text, None, None, None, &stop).unwrap_err().kind,
            "Interrupted"
        );
    }
    #[test]
    fn replacement_checks_interrupts_before_publishing_a_new_collection() {
        let original = list(&[0, 1, 2]);
        let calls = Cell::new(0);
        let stop = || {
            calls.set(calls.get() + 1);
            calls.get() > 64
        };
        assert_eq!(
            replace_slice(
                &original,
                Some(&0.into()),
                None,
                Some(&10000.into()),
                &list(&[9]),
                &stop
            )
            .unwrap_err()
            .kind,
            "Interrupted"
        );
        same(original, list(&[0, 1, 2]));
    }
    #[test]
    fn a_sum_changes_only_an_operand_that_no_other_value_uses() {
        let many: Vec<_> = (0..100).collect();
        let pairs: Vec<_> = many.iter().map(|n| (*n, *n)).collect();
        for (left, original, right) in [
            (list(&many), list(&many), list(&[7, 100])),
            (set(&many), set(&many), set(&[7, 100])),
            (map(&pairs), map(&pairs), map(&[(7, 0), (100, 100)])),
        ] {
            // Make the index and the hash before the change.
            crate::entries::hash_of(&left);
            let copied = operation("+", &left, &right);
            same(left.clone(), original);
            let moved = binary("+", left, &right, &|| false).unwrap();
            assert_eq!(
                crate::entries::hash_of(&copied),
                crate::entries::hash_of(&moved)
            );
            same(copied, moved);
        }
        let sum = operation("+", &set(&many), &set(&[7, 100]));
        same(sum, set(&(0..101).collect::<Vec<_>>()));
        for (empty, full) in [(list(&[]), list(&many)), (set(&[]), set(&many))] {
            same(operation("+", &empty, &full), full.clone());
            same(operation("+", &full, &empty), full.clone());
        }
    }
}
