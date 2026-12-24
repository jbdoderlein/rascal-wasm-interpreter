//! Location evaluation through the existing typed result and interrupt interfaces.
use super::*;
use crate::{
    command::LocationPart,
    location::{LocationError, SourceLocationValue},
};
impl Evaluator<'_> {
    fn location_error(&self, e: LocationError, span: Span) -> ExecutionError {
        self.error(span, e.kind, e.message)
    }
    pub(super) fn location_literal(
        &mut self,
        parts: &[LocationPart],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let mut uri = String::new();
        for part in parts {
            self.check(span)?;
            match part {
                LocationPart::Text(text) => uri.push_str(text),
                LocationPart::Expression(e) => {
                    let value = self.collection_value(e)?;
                    uri.push_str(&match value.value {
                        Value::String(s) => s,
                        other => other.display(),
                    });
                }
            }
        }
        let location = SourceLocationValue::parse(&uri).map_err(|e| {
            if e.kind == "MalFormedURI" {
                let text = if uri.split_once("://").is_some_and(|(scheme, _)| scheme.ends_with(':')) {
                    format!("{uri}:Opaque URI schemes are not supported; the scheme-specific part must start with a / character.")
                } else {
                    uri.clone()
                };
                self.runtime_error(span, e.kind, e.message, vec![Value::String(text)])
            } else {
                self.location_error(e, span)
            }
        })?;
        Ok(TypedValue::plain(Value::Location(location.into())))
    }
    pub(super) fn location_call(
        &self,
        location: &SourceLocationValue,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if args.len() < 2 {
            return Err(self.error(
                span,
                "SyntaxError",
                "A location call requires two or four arguments.",
            ));
        }
        for (i, arg) in args.iter().enumerate() {
            if i == 2 && args.len() != 4 {
                return Err(self.error(
                    span,
                    "SyntaxError",
                    "A location call requires two or four arguments.",
                ));
            }
            let expected = if i < 2 {
                Type::Int
            } else {
                Type::Tuple(vec![Type::Int, Type::Int])
            };
            if !arg.ty.is_subtype_of(&expected) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    "The location argument has an incorrect type.",
                ));
            }
        }
        let values: Vec<_> = args.iter().map(|v| v.value.clone()).collect();
        location
            .call(&values)
            .map(|v| TypedValue::plain(Value::Location(v.into())))
            .map_err(|e| self.location_error(e, span))
    }
    pub(super) fn location_update(
        &self,
        receiver: &TypedValue,
        name: &str,
        rhs: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let Value::Location(location) = &receiver.value else {
            unreachable!()
        };
        if matches!(name, "ls" | "params") {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "This location update is not supported.",
            ));
        }
        if !matches!(
            name,
            "scheme"
                | "authority"
                | "path"
                | "query"
                | "fragment"
                | "uri"
                | "file"
                | "parent"
                | "extension"
                | "top"
                | "host"
                | "user"
                | "port"
                | "offset"
                | "length"
                | "begin"
                | "end"
        ) {
            return Err(self.error(
                span,
                "UndeclaredField",
                format!("Location field {name:?} is not declared."),
            ));
        }
        let expected = match name {
            "offset" | "length" | "port" => Type::Int,
            "begin" | "end" => Type::Tuple(vec![Type::Int, Type::Int]),
            "top" if matches!(rhs.ty.unlabel(), Type::Loc) => Type::Loc,
            _ => Type::Str,
        };
        if !rhs.ty.is_subtype_of(&expected) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The replacement type does not match the location field.",
            ));
        }
        let value = location
            .update(name, &rhs.value)
            .map_err(|e| self.location_error(e, span))?;
        Ok(TypedValue::plain(Value::Location(value.into())))
    }
    pub(super) fn location_binary(
        &self,
        op: &str,
        left: &TypedValue,
        right: &TypedValue,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if let (Value::Location(location), Value::String(child)) = (&left.value, &right.value) {
            if op == "+"
                && matches!(
                    (left.ty.unlabel(), right.ty.unlabel()),
                    (Type::Loc, Type::Str)
                )
            {
                return Some((|| {
                    let (Value::String(parent), _) = location
                        .read("path")
                        .map_err(|e| self.location_error(e, span))?
                    else {
                        unreachable!()
                    };
                    let path = format!(
                        "{}/{}",
                        parent.strip_suffix('/').unwrap_or(&parent),
                        child.strip_prefix('/').unwrap_or(child)
                    );
                    self.location_update(left, "path", TypedValue::plain(Value::String(path)), span)
                })());
            }
        }
        let (Value::Location(a), Value::Location(b)) = (&left.value, &right.value) else {
            return None;
        };
        if !matches!(op, "<" | "<=" | ">" | ">=") {
            return None;
        }
        Some((|| {
            let (a, a_type, b, b_type) = if matches!(op, ">" | ">=") {
                (b, right.ty.unlabel(), a, left.ty.unlabel())
            } else {
                (a, left.ty.unlabel(), b, right.ty.unlabel())
            };
            let inclusive = matches!(op, "<=" | ">=");
            // ElementResult reverses greater comparisons. ValueResult dispatches
            // on both runtime types when it is on the left of the comparison.
            if matches!((a_type, b_type), (Type::Loc, Type::Value)) && inclusive {
                return Ok(TypedValue::plain(Value::Boolean(false)));
            }
            if !matches!(
                (a_type, b_type),
                (Type::Loc, Type::Loc) | (Type::Value, Type::Loc | Type::Value)
            ) {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This location comparison is not defined for the declared operand types.",
                ));
            }
            let (less, equal) = a.less_equal(b);
            Ok(TypedValue::plain(Value::Boolean(
                if inclusive {
                    less || equal
                } else {
                    less && !equal
                },
            )))
        })())
    }
}
