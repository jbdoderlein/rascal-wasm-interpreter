//! Type operations for the supported Rascal types.

use crate::command::Type;
use crate::shared::Shared;

/// The type has no type parameter and no function type. Then `match_type` is a subtype test.
pub(crate) fn is_first_order(ty: &Type) -> bool {
    match ty {
        Type::Parameter(..) | Type::Overloaded(_) | Type::Function(..) => false,
        Type::Label(inner, _) | Type::List(inner) | Type::Set(inner) => is_first_order(inner),
        Type::Map(key, value) => is_first_order(key) && is_first_order(value),
        Type::Tuple(fields) | Type::Applied(_, fields) => fields.iter().all(is_first_order),
        _ => true,
    }
}

impl Type {
    pub(crate) fn unlabel(&self) -> &Type {
        match self {
            Self::Label(ty, _) => ty.unlabel(),
            _ => self,
        }
    }

    pub(crate) fn is_subtype_of(&self, expected: &Type) -> bool {
        let actual = self.unlabel();
        let expected = expected.unlabel();
        if actual == expected || matches!(actual, Self::Void) || matches!(expected, Self::Value) {
            return true;
        }
        match (actual, expected) {
            // ParameterType has no isSubtypeOfFunction override.
            (Self::Parameter(_, _), Self::Function(_, _)) => false,
            // vallang ParameterType uses bound comparability on the left.
            (Self::Parameter(_, bound), _) => {
                bound.is_subtype_of(expected) || expected.is_subtype_of(bound)
            }
            (_, Self::Parameter(_, bound)) => actual.is_subtype_of(bound),
            (Self::Overloaded(types), _) => overload_type(types).is_subtype_of(expected),
            (_, Self::Overloaded(types)) => actual.is_subtype_of(&overload_type(types)),
            (Self::Syntax(a), Self::Syntax(b)) => a.is_subtype_of(b),
            (Self::Syntax(_), Self::Named(name)) if name == "Tree" => true,
            (Self::Syntax(_), Self::Node) => true,
            (Self::Int | Self::Rat | Self::Real, Self::Num) => true,
            (Self::Named(_) | Self::Applied(_, _), Self::Node) => true,
            (Self::Applied(a, ap), Self::Applied(b, bp)) => {
                a == b && ap.len() == bp.len() && ap.iter().zip(bp).all(|(a, b)| a.is_subtype_of(b))
            }
            (Self::List(a), Self::List(b)) | (Self::Set(a), Self::Set(b)) => a.is_subtype_of(b),
            (Self::Map(ak, av), Self::Map(bk, bv)) => ak.is_subtype_of(bk) && av.is_subtype_of(bv),
            // vallang 1.1.1: TupleType.isSubtypeOfTuple ignores field names.
            (Self::Tuple(a), Self::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.is_subtype_of(b))
            }
            (Self::Function(ar, ap), Self::Function(br, bp)) => {
                Self::function_is_subtype(ar, ap, br, bp)
            }
            _ => false,
        }
    }

    // Compare an existing signature without constructing a Function type.
    pub(crate) fn function_is_subtype(
        actual_result: &Type,
        actual_args: &[Type],
        expected_result: &Type,
        expected_args: &[Type],
    ) -> bool {
        (actual_result == expected_result && actual_args == expected_args)
            || (actual_result.is_subtype_of(expected_result)
                && actual_args.len() == expected_args.len()
                && actual_args.iter().zip(expected_args).all(|(a, b)| {
                    // FunctionType.isSubtypeOfFunction uses overlap, not variance.
                    matches!(a.unlabel(), Self::Void)
                        || matches!(b.unlabel(), Self::Void)
                        || a.intersects(b)
                }))
    }

    pub(crate) fn lub(&self, other: &Type) -> Type {
        let a = self.unlabel();
        let b = other.unlabel();
        if a == b || matches!(b, Self::Void) {
            return a.clone();
        }
        if matches!(a, Self::Void) {
            return b.clone();
        }
        match (a, b) {
            (Self::Syntax(a), Self::Syntax(b)) => {
                use crate::grammar_values::SyntaxType::CharClass;
                if let (CharClass(a), CharClass(b)) = (&**a, &**b) {
                    let ranges = a.iter().chain(b).copied().collect();
                    let ranges = crate::grammar_module::normalize_class(ranges);
                    Self::Syntax(CharClass(ranges).into())
                } else if a.is_subtype_of(b) {
                    Self::Syntax(b.clone())
                } else if b.is_subtype_of(a) {
                    Self::Syntax(a.clone())
                } else {
                    Self::Named("Tree".into())
                }
            }
            // NonTerminalType.lubWithAbstractData, lubWithConstructor, and lubWithNode:
            // Tree for the Tree datatype, node for another datatype or node.
            (Self::Syntax(_), Self::Named(name)) | (Self::Named(name), Self::Syntax(_))
                if name == "Tree" =>
            {
                Self::Named("Tree".into())
            }
            (Self::Syntax(_), Self::Node | Self::Named(_) | Self::Applied(_, _))
            | (Self::Node | Self::Named(_) | Self::Applied(_, _), Self::Syntax(_)) => Self::Node,
            // ParameterType.lub is asymmetric. Do not erase the left parameter.
            (Self::Parameter(_, bound), _) => {
                if b.is_subtype_of(bound) {
                    a.clone()
                } else {
                    bound.lub(b)
                }
            }
            // Concrete.lub(parameter) dispatches to inherited ValueType methods.
            (_, Self::Parameter(_, _)) => Self::Value,
            (Self::Overloaded(types), _) => overload_type(types).lub(b),
            (_, Self::Overloaded(types)) => a.lub(&overload_type(types)),
            (
                Self::Int | Self::Rat | Self::Real | Self::Num,
                Self::Int | Self::Rat | Self::Real | Self::Num,
            ) => Self::Num,
            (Self::Applied(an, ap), Self::Applied(bn, bp)) if an == bn && ap.len() == bp.len() => {
                // AbstractDataType double dispatch reverses the parameter tuples.
                Self::Applied(
                    *an,
                    join_fields(
                        &bp.iter().collect::<Vec<_>>(),
                        &ap.iter().collect::<Vec<_>>(),
                    )
                    .into(),
                )
            }
            // vallang double dispatch reverses the recursive operands.
            (Self::List(a), Self::List(b)) => Self::List(Shared::from(b.lub(a))),
            (Self::Set(a), Self::Set(b)) => Self::Set(Shared::from(b.lub(a))),
            (Self::Map(ak, av), Self::Map(bk, bv)) => {
                // An empty map has void field types. Its field tuple is void,
                // so TupleType LUB preserves the other map's field names.
                if matches!((ak.unlabel(), av.unlabel()), (Self::Void, Self::Void)) {
                    return b.clone();
                }
                if matches!((bk.unlabel(), bv.unlabel()), (Self::Void, Self::Void)) {
                    return a.clone();
                }
                // MapType.lubWithMap joins the field tuples in reverse order.
                let fields = join_fields(&[bk.as_ref(), bv.as_ref()], &[ak.as_ref(), av.as_ref()]);
                Self::Map(
                    Shared::from(fields[0].clone()),
                    Shared::from(fields[1].clone()),
                )
            }
            (Self::Tuple(a), Self::Tuple(b)) if a.len() == b.len() => Self::Tuple(
                join_fields(&a.iter().collect::<Vec<_>>(), &b.iter().collect::<Vec<_>>()).into(),
            ),
            (Self::Function(ar, ap), Self::Function(br, bp)) if ap.len() == bp.len() => {
                // vallang 1.1.1 FunctionType.lubWithFunction joins both parts.
                // Double dispatch reverses the return and parameter tuple operands.
                Self::Function(
                    Shared::from(br.lub(ar)),
                    join_fields(
                        &bp.iter().collect::<Vec<_>>(),
                        &ap.iter().collect::<Vec<_>>(),
                    )
                    .into(),
                )
            }
            // vallang AbstractDataType.lubWithAbstractData and NodeType.
            (
                Self::Named(_) | Self::Applied(_, _) | Self::Node,
                Self::Named(_) | Self::Applied(_, _) | Self::Node,
            ) => Self::Node,
            _ => Self::Value,
        }
    }

    /// The greatest lower bound. Source: vallang 1.1.2 `glb` and `glbWith*` in
    /// ValueType, VoidType, DefaultSubtypeOfValue, the number types, ListType, SetType,
    /// MapType, TupleType, NodeType, AbstractDataType, FunctionType, and ParameterType.
    pub(crate) fn glb(&self, other: &Type) -> Type {
        let a = self.unlabel();
        let b = other.unlabel();
        if a == b {
            return a.clone();
        }
        match (a, b) {
            (Self::Void, _) | (_, Self::Void) => Self::Void,
            (Self::Value, other) | (other, Self::Value) => other.clone(),
            (Self::Overloaded(types), _) => overload_type(types).glb(b),
            (_, Self::Overloaded(types)) => a.glb(&overload_type(types)),
            (Self::Parameter(_, bound), _) => {
                if bound.is_subtype_of(b) {
                    a.clone()
                } else {
                    bound.glb(b)
                }
            }
            // A concrete type dispatches to `glbWithParameter` of the default class.
            (_, Self::Parameter(_, bound)) => a.glb(bound),
            (Self::Num, number @ (Self::Int | Self::Rat | Self::Real))
            | (number @ (Self::Int | Self::Rat | Self::Real), Self::Num) => number.clone(),
            (Self::List(x), Self::List(y)) => Self::List(Shared::from(x.glb(y))),
            (Self::Set(x), Self::Set(y)) => Self::Set(Shared::from(x.glb(y))),
            // MapType.glbWithMap: mapTypeFromTuple of the field tuple glb.
            (Self::Map(ak, av), Self::Map(bk, bv)) => {
                match glb_fields(&[ak.as_ref(), av.as_ref()], &[bk.as_ref(), bv.as_ref()]) {
                    Self::Tuple(mut fields) => {
                        let value = fields.pop().unwrap();
                        Self::Map(Shared::from(fields.pop().unwrap()), Shared::from(value))
                    }
                    _ => Self::Map(Shared::from(Self::Void), Shared::from(Self::Void)),
                }
            }
            (Self::Tuple(x), Self::Tuple(y)) if x.len() == y.len() => {
                glb_fields(&x.iter().collect::<Vec<_>>(), &y.iter().collect::<Vec<_>>())
            }
            (Self::Node, data @ (Self::Named(_) | Self::Applied(_, _)))
            | (data @ (Self::Named(_) | Self::Applied(_, _)), Self::Node) => data.clone(),
            // AbstractDataType.glbWithAbstractData builds the type from the parameter tuple
            // glb. A void parameter makes that tuple void, and the ADT loses its parameters.
            (Self::Applied(x, xp), Self::Applied(y, yp)) if x == y && xp.len() == yp.len() => {
                match glb_fields(
                    &xp.iter().collect::<Vec<_>>(),
                    &yp.iter().collect::<Vec<_>>(),
                ) {
                    Self::Tuple(fields) => Self::Applied(*x, fields),
                    _ => Self::Named(*x),
                }
            }
            // FunctionType.glbWithFunction: glb of the results, lub of the parameters.
            (Self::Function(ar, ap), Self::Function(br, bp)) if ap.len() == bp.len() => {
                Self::Function(
                    Shared::from(ar.glb(br)),
                    join_fields(
                        &ap.iter().collect::<Vec<_>>(),
                        &bp.iter().collect::<Vec<_>>(),
                    )
                    .into(),
                )
            }
            (Self::Syntax(_), _) | (_, Self::Syntax(_)) => {
                if a.is_subtype_of(b) {
                    a.clone()
                } else if b.is_subtype_of(a) {
                    b.clone()
                } else {
                    Self::Void
                }
            }
            _ => Self::Void,
        }
    }

    // Source: vallang 1.1.1 intersectsWith* in DefaultSubtypeOfValue,
    // ListType, SetType, MapType, TupleType, FunctionType, and NodeType.
    pub(crate) fn intersects(&self, other: &Type) -> bool {
        let a = self.unlabel();
        let b = other.unlabel();
        if let Self::Overloaded(types) = a {
            return overload_type(types).intersects(b);
        }
        if let Self::Overloaded(types) = b {
            return a.intersects(&overload_type(types));
        }
        if matches!(a, Self::Void) || matches!(b, Self::Void) {
            return false;
        }
        if matches!(a, Self::Value) || matches!(b, Self::Value) {
            return true;
        }
        match (a, b) {
            (Self::Int, Self::Int)
            | (Self::Rat, Self::Rat)
            | (Self::Real, Self::Real)
            | (Self::Loc, Self::Loc)
            | (Self::DateTime, Self::DateTime) => true,
            (Self::Parameter(_, bound), _) => a == b || bound.intersects(b),
            (_, Self::Parameter(_, bound)) => a.intersects(bound),
            (Self::Int | Self::Rat | Self::Real, Self::Num)
            | (Self::Num, Self::Int | Self::Rat | Self::Real | Self::Num) => true,
            (Self::Bool, Self::Bool) | (Self::Str, Self::Str) => true,
            (Self::Syntax(a), Self::Syntax(b)) => a.is_subtype_of(b) || b.is_subtype_of(a),
            // NonTerminalType intersects the built-in Tree ADT.
            (Self::Syntax(_), Self::Named(name)) | (Self::Named(name), Self::Syntax(_)) => {
                name == "Tree"
            }
            (Self::Named(a), Self::Named(b)) => a == b,
            (Self::Applied(a, ap), Self::Applied(b, bp)) => {
                a == b && ap.len() == bp.len() && ap.iter().zip(bp).all(|(a, b)| a.intersects(b))
            }
            (Self::Node, Self::Node | Self::Named(_) | Self::Applied(_, _))
            | (Self::Named(_) | Self::Applied(_, _), Self::Node) => true,
            // Empty collections belong to both types, even with disjoint elements.
            (Self::List(_), Self::List(_))
            | (Self::Set(_), Self::Set(_))
            | (Self::Map(_, _), Self::Map(_, _)) => true,
            (Self::Tuple(a), Self::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.intersects(b))
            }
            (Self::Function(ar, ap), Self::Function(br, bp)) => {
                ap.len() == bp.len()
                    && ((matches!(ar.unlabel(), Self::Void) && matches!(br.unlabel(), Self::Void))
                        || ar.intersects(br))
                    && ap.iter().zip(bp).all(|(a, b)| a.intersects(b))
            }
            _ => false,
        }
    }
}

// Source: Rascal OverloadedFunction.lub exposes the join of candidate types.
pub(crate) fn overload_type(types: &[Type]) -> Type {
    types.iter().fold(Type::Void, |ty, next| ty.lub(next))
}

// Source: vallang 1.1.1 TupleType.lubWithTuple and
// TupleTypeWithFieldNames.lubWithTuple/lubNamedTupleTypes, inspected with javap.
// Double dispatch makes mixed labels depend on operand order:
// named.lub(unnamed) removes labels. unnamed.lub(named) retains the names.
/// vallang 1.1.2 `a.glb(b)` for tuple fields: `b.glbWithTuple(a)`. The labels remain
/// only when both tuples have the same labels (TupleTypeWithFieldNames.glbNamedTupleTypes).
/// A void field makes the whole tuple void (TypeFactory.tupleType).
fn glb_fields(a: &[&Type], b: &[&Type]) -> Type {
    let labels = |fields: &[&Type]| -> Option<Vec<crate::name::Name>> {
        fields
            .iter()
            .map(|t| match t {
                Type::Label(_, name) => Some(*name),
                _ => None,
            })
            .collect()
    };
    let names = match (labels(a), labels(b)) {
        (Some(x), Some(y)) if !x.is_empty() && x == y => Some(x),
        _ => None,
    };
    let mut fields = Vec::with_capacity(a.len());
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        let ty = b.glb(a);
        if matches!(ty, Type::Void) {
            return Type::Void;
        }
        fields.push(match &names {
            Some(names) => Type::Label(Shared::from(ty), names[i]),
            None => ty,
        });
    }
    Type::Tuple(fields.into())
}

fn join_fields(a: &[&Type], b: &[&Type]) -> Vec<Type> {
    let named_a = !a.is_empty() && a.iter().all(|t| matches!(t, Type::Label(_, _)));
    let named_b = !b.is_empty() && b.iter().all(|t| matches!(t, Type::Label(_, _)));
    let keep_names = named_b
        && (!named_a
            || a.iter()
                .zip(b)
                .all(|(a, b)| matches!((a, b), (Type::Label(_, x), Type::Label(_, y)) if x == y)));
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            let ty = b.lub(a);
            match b {
                Type::Label(_, name) if keep_names => Type::Label(Shared::from(ty), *name),
                _ => ty,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Type::*;

    fn label(ty: Type, name: &str) -> Type {
        Label(Shared::from(ty), name.into())
    }

    fn list(ty: Type) -> Type {
        List(Shared::from(ty))
    }

    fn set(ty: Type) -> Type {
        Set(Shared::from(ty))
    }

    fn map(key: Type, value: Type) -> Type {
        Map(Shared::from(key), Shared::from(value))
    }

    fn function(result: Type, parameters: Vec<Type>) -> Type {
        Function(Shared::from(result), parameters.into())
    }

    fn samples() -> Vec<Type> {
        vec![
            Void,
            Int,
            Bool,
            Str,
            Value,
            Node,
            Named("Tree".into()),
            Named("Other".into()),
            list(Void),
            list(Int),
            list(Value),
            set(Int),
            set(Value),
            map(Void, Void),
            map(Int, Str),
            map(Value, Value),
            Tuple(vec![].into()),
            Tuple(vec![Int].into()),
            Tuple(vec![Value].into()),
            Tuple(vec![label(Int, "x")].into()),
            Tuple(vec![label(Value, "y")].into()),
            function(Int, vec![Value]),
            function(Value, vec![Int]),
            function(Bool, vec![Str]),
            function(Int, vec![]),
            function(Value, vec![list(Value)]),
        ]
    }

    #[test]
    fn void_is_bottom_and_value_is_top() {
        for ty in samples() {
            assert!(Void.is_subtype_of(&ty), "{ty:?}");
            assert!(ty.is_subtype_of(&Value), "{ty:?}");
            assert!(ty.is_subtype_of(&ty), "{ty:?}");
            assert_eq!(Void.lub(&ty), ty);
            assert_eq!(ty.lub(&Void), ty);
            assert_eq!(ty.lub(&Value), Value);
            assert_eq!(Value.lub(&ty), Value);
        }
        assert!(!Value.is_subtype_of(&Int));
        assert!(!Int.is_subtype_of(&Void));
        assert!(!Int.is_subtype_of(&Bool));
        assert!(!Str.is_subtype_of(&Int));
    }

    #[test]
    fn unlabel_borrows_the_underlying_type() {
        let ty = label(label(list(Int), "inner"), "outer");
        let Label(outer, _) = &ty else { unreachable!() };
        let Label(inner, _) = outer.as_ref() else {
            unreachable!()
        };
        assert!(std::ptr::eq(ty.unlabel(), inner.as_ref()));
        assert!(ty.is_subtype_of(&list(Value)));
        assert!(Int.is_subtype_of(&label(Value, "field")));
        assert_eq!(label(Int, "a").lub(&label(Bool, "b")), Value);
    }

    #[test]
    fn containers_are_covariant_at_each_position() {
        for (actual, expected) in [
            (list(Int), list(Value)),
            (set(Int), set(Value)),
            (map(Int, Str), map(Value, Value)),
            (list(map(Str, set(Int))), list(map(Value, set(Value)))),
            (list(Void), list(Str)),
            (map(Void, Void), map(Int, Str)),
        ] {
            assert!(
                actual.is_subtype_of(&expected),
                "{actual:?} <: {expected:?}"
            );
            assert!(!expected.is_subtype_of(&actual));
        }
        assert!(!list(Int).is_subtype_of(&set(Int)));
        assert!(!map(Int, Str).is_subtype_of(&map(Str, Value)));
        assert!(!map(Int, Str).is_subtype_of(&map(Value, Bool)));
    }

    #[test]
    fn tuple_subtyping_ignores_names_but_checks_arity_and_fields() {
        let a = Tuple(vec![label(Int, "x"), label(Str, "y")].into());
        let b = Tuple(vec![label(Int, "other"), Str].into());
        assert!(a.is_subtype_of(&b));
        assert!(b.is_subtype_of(&a));
        assert!(a.is_subtype_of(&Tuple(vec![Value, Value].into())));
        assert!(!a.is_subtype_of(&Tuple(vec![Int].into())));
        assert!(!a.is_subtype_of(&Tuple(vec![Bool, Str].into())));
    }

    #[test]
    fn function_parameters_use_overlap_and_results_are_covariant() {
        let actual = function(Int, vec![Value, list(Value)]);
        let expected = function(Value, vec![Int, list(Int)]);
        assert!(actual.is_subtype_of(&expected));
        assert!(!expected.is_subtype_of(&actual));
        assert!(function(Int, vec![Int]).is_subtype_of(&function(Int, vec![Value])));
        assert!(function(Int, vec![Value]).is_subtype_of(&function(Int, vec![Int])));
        assert!(!function(Int, vec![Int]).is_subtype_of(&function(Int, vec![Bool])));
        assert!(function(Int, vec![list(Int)]).is_subtype_of(&function(Int, vec![list(Bool)])));
        assert!(function(Int, vec![set(Int)]).is_subtype_of(&function(Int, vec![set(Bool)])));
        assert!(
            function(Int, vec![map(Int, Str)]).is_subtype_of(&function(Int, vec![map(Bool, Int)]))
        );
        assert!(!function(Value, vec![Value]).is_subtype_of(&function(Int, vec![Int])));
        assert!(!function(Int, vec![]).is_subtype_of(&function(Int, vec![Int])));
        assert!(function(Void, vec![Value]).is_subtype_of(&function(Int, vec![Void])));
    }

    #[test]
    fn named_types_retain_nominal_identity() {
        let tree = Named("Tree".into());
        let other = Named("Other".into());
        assert!(tree.is_subtype_of(&tree));
        assert!(!tree.is_subtype_of(&other));
        assert!(!tree.is_subtype_of(&Str));
        assert_eq!(tree.lub(&tree), tree);
        assert!(tree.is_subtype_of(&Node));
        assert!(!Node.is_subtype_of(&tree));
        assert!(Node.is_subtype_of(&Value));
        assert_eq!(tree.lub(&other), Node);
        assert_eq!(tree.lub(&Node), Node);
        assert_eq!(Node.lub(&tree), Node);
    }

    #[test]
    fn numeric_supertype_and_parameter_bounds_follow_reference() {
        let t = Parameter("T".into(), Shared::from(Value));
        let n = Parameter("N".into(), Shared::from(Num));
        assert!(Int.is_subtype_of(&Num));
        assert!(!Num.is_subtype_of(&Int));
        assert_eq!(Int.lub(&Num), Num);
        assert_eq!(Num.lub(&Int), Num);
        assert!(Int.intersects(&Num));
        assert!(Rat.is_subtype_of(&Num));
        assert!(Rat.intersects(&Num));
        assert!(!Rat.intersects(&Int));
        assert!(!Real.intersects(&Rat));
        assert_eq!(Int.lub(&Rat), Num);
        assert_eq!(Rat.lub(&Real), Num);
        assert!(!Num.intersects(&Str));
        assert!(Int.is_subtype_of(&n));
        assert!(n.is_subtype_of(&Int));
        assert!(!Str.is_subtype_of(&n));
        assert!(!n.is_subtype_of(&Str));
        assert!(t.is_subtype_of(&Int));
        assert!(!t.is_subtype_of(&function(Int, vec![Int])));
        assert_eq!(t.lub(&Int), t);
        assert_eq!(Int.lub(&t), Value);
        assert_eq!(n.lub(&Int), n);
        assert_eq!(Int.lub(&n), Value);
        assert!(n.intersects(&Int));
        assert!(!n.intersects(&Str));
    }

    #[test]
    fn applied_types_join_parameters_and_preserve_nominal_identity() {
        let a = Applied("Maybe".into(), vec![Int].into());
        let b = Applied("Maybe".into(), vec![Bool].into());
        let wide = Applied("Maybe".into(), vec![Value].into());
        assert!(a.is_subtype_of(&wide));
        assert!(!wide.is_subtype_of(&a));
        assert_eq!(a.lub(&b), wide);
        assert!(!a.intersects(&b));
        assert!(a.intersects(&wide));
        assert!(a.is_subtype_of(&Node));
        assert!(Node.intersects(&a));
        assert_eq!(a.lub(&Node), Node);
        let other = Applied("Other".into(), vec![Int].into());
        assert!(!a.is_subtype_of(&other));
        assert!(!a.intersects(&other));
        assert_eq!(a.lub(&other), Node);
        assert!(!a.is_subtype_of(&Applied("Maybe".into(), vec![].into())));
        let named = Applied(
            "Maybe".into(),
            vec![Tuple(vec![label(Int, "x")].into())].into(),
        );
        let unnamed = Applied("Maybe".into(), vec![Tuple(vec![Int].into())].into());
        assert_eq!(named.lub(&unnamed), unnamed);
        assert_eq!(unnamed.lub(&named), named);
    }

    #[test]
    fn overload_type_operations_use_candidate_join() {
        let overloaded =
            Overloaded(vec![function(Int, vec![Int]), function(Str, vec![Int])].into());
        let exposed = function(Value, vec![Int]);
        assert!(overloaded.is_subtype_of(&exposed));
        assert!(exposed.is_subtype_of(&overloaded));
        assert_eq!(overloaded.lub(&function(Int, vec![Int])), exposed);
        assert!(overloaded.intersects(&function(Str, vec![Int])));
        assert!(!overloaded.intersects(&function(Str, vec![Bool])));
        assert!(Overloaded(vec![].into()).is_subtype_of(&Int));
        assert!(!Overloaded(vec![].into()).intersects(&Value));
    }

    #[test]
    fn lub_preserves_container_and_tuple_structure() {
        assert_eq!(list(Int).lub(&list(Str)), list(Value));
        assert_eq!(set(list(Int)).lub(&set(list(Bool))), set(list(Value)));
        assert_eq!(
            map(Int, list(Str)).lub(&map(Bool, list(Str))),
            map(Value, list(Str))
        );
        assert_eq!(
            Tuple(vec![Int, Str].into()).lub(&Tuple(vec![Bool, Str].into())),
            Tuple(vec![Value, Str].into())
        );
        assert_eq!(
            Tuple(vec![Int].into()).lub(&Tuple(vec![Int, Str].into())),
            Value
        );
        assert_eq!(list(Int).lub(&set(Int)), Value);
    }

    #[test]
    fn tuple_lub_keeps_identical_names_and_removes_all_names_on_conflict() {
        let a = Tuple(vec![label(Int, "x"), label(Str, "y")].into());
        let b = Tuple(vec![label(Bool, "x"), label(Str, "y")].into());
        let c = Tuple(vec![label(Bool, "x"), label(Str, "z")].into());
        assert_eq!(
            a.lub(&b),
            Tuple(vec![label(Value, "x"), label(Str, "y")].into())
        );
        assert_eq!(a.lub(&c), Tuple(vec![Value, Str].into()));
        assert_eq!(c.lub(&a), Tuple(vec![Value, Str].into()));
    }

    #[test]
    fn mixed_tuple_names_follow_pinned_double_dispatch() {
        // JVM probe: named/unnamed yields tuple[int,str].
        // The reverse order yields tuple[int x,str y].
        let named = Tuple(vec![label(Int, "x"), label(Str, "y")].into());
        let unnamed = Tuple(vec![Int, Str].into());
        assert_eq!(named.lub(&unnamed), unnamed);
        assert_eq!(unnamed.lub(&named), named);
        let nested_named = Tuple(vec![named.clone()].into());
        let nested_unnamed = Tuple(vec![unnamed.clone()].into());
        assert_eq!(nested_named.lub(&nested_unnamed), nested_named);
        assert_eq!(nested_unnamed.lub(&nested_named), nested_unnamed);
        assert_eq!(
            list(named.clone()).lub(&list(unnamed.clone())),
            list(named.clone())
        );
        assert_eq!(set(named.clone()).lub(&set(unnamed.clone())), set(named));
    }

    #[test]
    fn map_lub_uses_reference_field_tuple_names() {
        let named = map(label(Int, "key"), label(Str, "item"));
        let unnamed = map(Int, Str);
        assert_eq!(named.lub(&unnamed), named);
        assert_eq!(unnamed.lub(&named), unnamed);
        assert_eq!(map(Void, Void).lub(&named), named);
        assert_eq!(named.lub(&map(Void, Void)), named);
        assert_eq!(
            named.lub(&map(label(Bool, "key"), label(Str, "other"))),
            map(Value, Str)
        );
    }

    #[test]
    fn function_lub_joins_parameters_and_results() {
        assert_eq!(
            function(Int, vec![Value]).lub(&function(Bool, vec![Int])),
            function(Value, vec![Value])
        );
        assert_eq!(
            function(Int, vec![Int]).lub(&function(Int, vec![Bool])),
            function(Int, vec![Value])
        );
        assert_eq!(
            function(Int, vec![list(Int)]).lub(&function(Int, vec![list(Bool)])),
            function(Int, vec![list(Value)])
        );
        assert_eq!(
            function(Int, vec![map(Int, Str)]).lub(&function(Int, vec![map(Bool, Str)])),
            function(Int, vec![map(Value, Str)])
        );
        assert_eq!(
            function(Int, vec![Tuple(vec![Int, Str].into())])
                .lub(&function(Int, vec![Tuple(vec![Bool, Str].into())])),
            function(Int, vec![Tuple(vec![Value, Str].into())])
        );
        assert_eq!(function(Int, vec![]).lub(&function(Int, vec![Int])), Value);
        let a = function(Int, vec![function(Int, vec![Int])]);
        let b = function(Int, vec![function(Int, vec![Bool])]);
        assert_eq!(a.lub(&b), function(Int, vec![function(Int, vec![Value])]));
    }

    #[test]
    fn each_lub_is_an_upper_bound_and_is_semantically_commutative() {
        let types = samples();
        for a in &types {
            for b in &types {
                let ab = a.lub(b);
                let ba = b.lub(a);
                assert!(a.is_subtype_of(&ab), "{a:?} <: {ab:?}");
                assert!(b.is_subtype_of(&ab), "{b:?} <: {ab:?}");
                // Labels can differ by operand order. Subtyping ignores them.
                assert!(
                    ab.is_subtype_of(&ba) && ba.is_subtype_of(&ab),
                    "{ab:?} vs {ba:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod signature_tests {
    use super::*;

    #[test]
    fn intermediate_bottom_signature_keeps_exact_type_equality() {
        let args = vec![Type::Tuple(vec![Type::Void].into())];
        assert!(Type::function_is_subtype(
            &Type::Void,
            &args,
            &Type::Void,
            &args
        ));
        // A different tuple remains subject to the ordinary overlap check.
        assert!(!Type::function_is_subtype(
            &Type::Void,
            &args,
            &Type::Void,
            &[Type::Tuple(vec![Type::Int].into())]
        ));
    }
}
