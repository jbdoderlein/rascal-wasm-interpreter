//! The Rascal `<=` relation on values. Reference: the `lessThanOrEqual*` methods of the
//! interpreter Result classes (BoolResult, TupleResult, ListResult, SetResult, MapResult,
//! StringResult, SourceLocationResult, NodeResult, and the numeric results).
//!
//! `less_equal(left, right)` returns `(less, equal)`, as `LessThanOrEqualResult` does.
//! Neither flag means that `left` is not less than or equal to `right`. Values of different
//! kinds have no order and give `(false, false)`, as the Result defaults do.

use std::cmp::Ordering;

use crate::value::Value;

#[derive(Debug)]
pub(crate) enum OrderError {
    /// The value kinds have no `<=` operation.
    Unsupported,
    Interrupted,
    Message(&'static str),
}

/// The value kind that selects the Result class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Number,
    String,
    Boolean,
    DateTime,
    Location,
    List,
    Set,
    Map,
    Tuple,
    Node,
    Other,
}

pub(crate) fn kind(value: &Value) -> Kind {
    match value {
        Value::Integer(_) | Value::Real(_) | Value::Rational(_) => Kind::Number,
        Value::String(_) => Kind::String,
        Value::Boolean(_) => Kind::Boolean,
        Value::DateTime(_) => Kind::DateTime,
        Value::Location(_) => Kind::Location,
        Value::List(_) => Kind::List,
        Value::Set(_) => Kind::Set,
        Value::Map(_) => Kind::Map,
        Value::Tuple(_) => Kind::Tuple,
        // ConstructorResult extends NodeResult and keeps its order.
        Value::Node { .. } | Value::Data { .. } => Kind::Node,
        _ => Kind::Other,
    }
}

/// ValueResult.lessThanOrEqual compares only comparable runtime types. Constructors of
/// different datatypes are not comparable. Numbers of different kinds compare as numbers.
pub(crate) fn comparable(a: &Value, b: &Value) -> bool {
    match (kind(a), kind(b)) {
        (Kind::Node, Kind::Node) => !matches!(
            (a, b),
            (Value::Data { datatype: x, .. }, Value::Data { datatype: y, .. }) if x != y
        ),
        (x, y) => x == y && x != Kind::Other,
    }
}

fn flags(ordering: Ordering) -> (bool, bool) {
    (ordering == Ordering::Less, ordering == Ordering::Equal)
}

fn equal(a: &Value, b: &Value) -> Result<bool, OrderError> {
    a.equal(b).map_err(OrderError::Message)
}

/// Compare two numbers as the numeric Result classes do. A real operand selects decimal
/// comparison at its precision. A rational operand without a real selects exact comparison.
fn numbers(a: &Value, b: &Value) -> Result<(bool, bool), OrderError> {
    use crate::decimal::Decimal;
    use crate::rational::Rational;
    match (a, b) {
        (Value::Integer(a), Value::Integer(b)) => Ok(flags(a.cmp(b))),
        (Value::Real(r), _) | (_, Value::Real(r)) => {
            let precision = r.precision();
            let decimal = |v: &Value| match v {
                Value::Real(r) => Ok((**r).clone()),
                Value::Rational(r) => r.decimal(precision),
                Value::Integer(n) => Decimal::integer(&n.big()),
                _ => unreachable!("numbers receives numeric values"),
            };
            let a = decimal(a).map_err(OrderError::Message)?;
            let b = decimal(b).map_err(OrderError::Message)?;
            Ok(flags(a.cmp(&b).map_err(OrderError::Message)?))
        }
        _ => {
            let rational = |v: &Value| match v {
                Value::Rational(r) => (**r).clone(),
                Value::Integer(n) => Rational::integer(&n.big()),
                _ => unreachable!("numbers receives integers or rationals here"),
            };
            Ok(flags(
                rational(a)
                    .compare(&rational(b))
                    .map_err(OrderError::Message)?,
            ))
        }
    }
}

fn node_parts(value: &Value) -> (&str, &[Value], &crate::VecMap<Value>) {
    match value {
        Value::Node {
            name,
            children,
            keywords,
        } => (name, children, keywords),
        Value::Data {
            constructor,
            fields,
            keywords,
            ..
        } => (constructor, fields, keywords),
        _ => unreachable!("node_parts receives nodes or constructors"),
    }
}

pub(crate) fn less_equal(
    a: &Value,
    b: &Value,
    interrupt: &dyn Fn() -> bool,
) -> Result<(bool, bool), OrderError> {
    if interrupt() {
        return Err(OrderError::Interrupted);
    }
    match (kind(a), kind(b)) {
        (Kind::Number, Kind::Number) => numbers(a, b),
        (Kind::String, Kind::String) => match (a, b) {
            (Value::String(a), Value::String(b)) => Ok(flags(a.cmp(b))),
            _ => unreachable!(),
        },
        // BoolResult.lessThanOrEqualBool: false < true.
        (Kind::Boolean, Kind::Boolean) => match (a, b) {
            (Value::Boolean(a), Value::Boolean(b)) => Ok((!a && *b, a == b)),
            _ => unreachable!(),
        },
        (Kind::DateTime, Kind::DateTime) => match (a, b) {
            (Value::DateTime(a), Value::DateTime(b)) => Ok(flags(
                a.compare(b).map_err(|_| OrderError::Unsupported)?,
            )),
            _ => unreachable!(),
        },
        (Kind::Location, Kind::Location) => match (a, b) {
            (Value::Location(a), Value::Location(b)) => Ok(a.less_equal(b)),
            _ => unreachable!(),
        },
        // ListResult.lessThanOrEqualList: the left list is an ordered sublist of the right list.
        (Kind::List, Kind::List) => match (a, b) {
            (Value::List(left), Value::List(right)) => {
                if left.is_empty() {
                    return Ok((!right.is_empty(), right.is_empty()));
                }
                if left.len() > right.len() {
                    return Ok((false, false));
                }
                let mut position = 0;
                'outer: for (index, item) in left.iter().enumerate() {
                    position = position.max(index);
                    while position < right.len() {
                        if interrupt() {
                            return Err(OrderError::Interrupted);
                        }
                        if equal(item, &right[position])? {
                            continue 'outer;
                        }
                        position += 1;
                    }
                    return Ok((false, false));
                }
                Ok((left.len() < right.len(), left.len() == right.len()))
            }
            _ => unreachable!(),
        },
        // SetResult.lessThanOrEqualSet: subset.
        (Kind::Set, Kind::Set) => match (a, b) {
            (Value::Set(left), Value::Set(right)) => {
                let mut subset = true;
                for item in left.iter() {
                    if interrupt() {
                        return Err(OrderError::Interrupted);
                    }
                    if !crate::value::contains(right, item).map_err(OrderError::Message)? {
                        subset = false;
                        break;
                    }
                }
                let same = subset && left.len() == right.len();
                Ok((subset && !same, same))
            }
            _ => unreachable!(),
        },
        // MapResult.lessThanOrEqualMap: submap.
        (Kind::Map, Kind::Map) => match (a, b) {
            (Value::Map(left), Value::Map(right)) => {
                let mut submap = true;
                for (key, value) in left.iter() {
                    if interrupt() {
                        return Err(OrderError::Interrupted);
                    }
                    match crate::value::map_find(right, key).map_err(OrderError::Message)? {
                        Some(index) if equal(value, &right[index].1)? => {}
                        _ => {
                            submap = false;
                            break;
                        }
                    }
                }
                let same = submap && left.len() == right.len();
                Ok((submap && !same, same))
            }
            _ => unreachable!(),
        },
        // TupleResult.lessThanOrEqualTuple: the first ordered field decides.
        (Kind::Tuple, Kind::Tuple) => match (a, b) {
            (Value::Tuple(left), Value::Tuple(right)) => {
                for (x, y) in left.iter().zip(right.iter()) {
                    let (less, same) = less_equal(x, y, interrupt)?;
                    if less {
                        return Ok((less, same));
                    }
                    if !same {
                        return Ok((false, false));
                    }
                }
                Ok((left.len() < right.len(), left.len() == right.len()))
            }
            _ => unreachable!(),
        },
        (Kind::Node, Kind::Node) => nodes(a, b, interrupt),
        // Result.lessThanOrEqualString and the other defaults: kinds without an order.
        // The operator reports UnsupportedOperation earlier for incomparable static types.
        _ => Ok((false, false)),
    }
}

/// NodeResult.lessThanOrEqualNode: name, arity, children, then keyword parameters.
fn nodes(a: &Value, b: &Value, interrupt: &dyn Fn() -> bool) -> Result<(bool, bool), OrderError> {
    let (left_name, left, left_keywords) = node_parts(a);
    let (right_name, right, right_keywords) = node_parts(b);
    match left_name.cmp(right_name) {
        Ordering::Less => return Ok((true, false)),
        Ordering::Greater => return Ok((false, false)),
        Ordering::Equal => {}
    }
    if left.len() != right.len() {
        return Ok((left.len() < right.len(), false));
    }
    for (x, y) in left.iter().zip(right.iter()) {
        let (less, same) = less_equal(x, y, interrupt)?;
        if less && !same {
            return Ok((true, false));
        }
        if !same {
            return Ok((false, false));
        }
    }
    match (left_keywords.is_empty(), right_keywords.is_empty()) {
        (true, false) => return Ok((true, false)),
        (false, true) => return Ok((false, false)),
        (true, true) => return Ok((false, true)),
        (false, false) => {}
    }
    if left_keywords.len() != right_keywords.len() {
        return Ok((left_keywords.len() < right_keywords.len(), false));
    }
    let same_names = left_keywords.keys().eq(right_keywords.keys());
    if !same_names {
        // With equal sizes, the reference test for a strict superset of names fails, and its
        // second test `paramsLeft.keySet().containsAll(paramsLeft.keySet())` always holds.
        return Ok((false, false));
    }
    for (name, x) in left_keywords.iter() {
        let (less, same) = less_equal(x, &right_keywords[name], interrupt)?;
        if less && !same {
            return Ok((true, false));
        }
        if !same {
            return Ok((false, false));
        }
    }
    Ok((false, true))
}
