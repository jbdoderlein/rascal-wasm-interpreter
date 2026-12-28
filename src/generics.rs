//! Pure type parameter binding and substitution.

use crate::shared::Shared;
use std::collections::BTreeSet;

use crate::command::Type;
use crate::types::overload_type;

/// Substitute known parameters. Preserve unknown parameters and their bounds.
/// Callers must supply bound bindings when they need bound substitution.
pub(crate) fn substitute(ty: &Type, bindings: &crate::VecMap<Type>) -> Type {
    if is_plain(ty) {
        return ty.clone();
    }
    substitute_inner(ty, bindings, &mut BTreeSet::new())
}

fn substitute_inner(
    ty: &Type,
    bindings: &crate::VecMap<Type>,
    active: &mut BTreeSet<String>,
) -> Type {
    use Type::*;
    match ty {
        Parameter(name, bound) => {
            // A caller can retain an open parameter as its own binding.
            if !active.insert(name.clone()) {
                return ty.clone();
            }
            let result = match bindings.get(name) {
                Some(value) if value != ty => substitute_inner(value, bindings, active),
                _ => Parameter(
                    name.clone(),
                    Shared::from(substitute_inner(bound, bindings, active)),
                ),
            };
            active.remove(name);
            result
        }
        Label(inner, name) => Label(
            Shared::from(substitute_inner(inner, bindings, active)),
            *name,
        ),
        List(inner) => List(Shared::from(substitute_inner(inner, bindings, active))),
        Set(inner) => Set(Shared::from(substitute_inner(inner, bindings, active))),
        Map(key, value) => Map(
            Shared::from(substitute_inner(key, bindings, active)),
            Shared::from(substitute_inner(value, bindings, active)),
        ),
        Tuple(fields) => Tuple(
            fields
                .iter()
                .map(|t| substitute_inner(t, bindings, active))
                .collect(),
        ),
        Applied(name, args) => Applied(
            *name,
            args.iter()
                .map(|t| substitute_inner(t, bindings, active))
                .collect(),
        ),
        Function(result, args) => Function(
            Shared::from(substitute_inner(result, bindings, active)),
            args.iter()
                .map(|t| substitute_inner(t, bindings, active))
                .collect(),
        ),
        Overloaded(types) => Overloaded(
            types
                .iter()
                .map(|t| substitute_inner(t, bindings, active))
                .collect(),
        ),
        _ => ty.clone(),
    }
}

/// Empty substitutions still normalize overloaded signatures.
pub(crate) fn has_overloads(ty: &Type) -> bool {
    match ty {
        Type::Overloaded(_) => true,
        Type::Label(inner, _)
        | Type::List(inner)
        | Type::Set(inner)
        | Type::Parameter(_, inner) => has_overloads(inner),
        Type::Map(key, value) => has_overloads(key) || has_overloads(value),
        Type::Tuple(fields) | Type::Applied(_, fields) => fields.iter().any(has_overloads),
        Type::Function(result, args) => has_overloads(result) || args.iter().any(has_overloads),
        _ => false,
    }
}

pub(crate) fn has_parameters(ty: &Type) -> bool {
    match ty {
        Type::Parameter(..) => true,
        Type::Label(inner, _) | Type::List(inner) | Type::Set(inner) => has_parameters(inner),
        Type::Map(key, value) => has_parameters(key) || has_parameters(value),
        Type::Tuple(fields) | Type::Applied(_, fields) => fields.iter().any(has_parameters),
        Type::Overloaded(types) => types.iter().any(has_parameters),
        Type::Function(result, args) => has_parameters(result) || args.iter().any(has_parameters),
        _ => false,
    }
}

/// The type has no type parameter and no overloaded function type. Then a call does not
/// change it, and a match of it does not bind a type parameter.
pub(crate) fn is_plain(ty: &Type) -> bool {
    match ty {
        Type::Parameter(..) | Type::Overloaded(_) => false,
        Type::Label(inner, _) | Type::List(inner) | Type::Set(inner) => is_plain(inner),
        Type::Map(key, value) => is_plain(key) && is_plain(value),
        Type::Tuple(fields) | Type::Applied(_, fields) => fields.iter().all(is_plain),
        Type::Function(result, args) => is_plain(result) && args.iter().all(is_plain),
        _ => true,
    }
}

/// Infer a formal parameter's bindings from the value type.
pub(crate) fn match_dynamic_type(
    formal: &Type,
    value: &crate::value::Value,
    bindings: &mut crate::VecMap<Type>,
) -> bool {
    if !has_parameters(formal) {
        return true;
    }
    let mut actual = value.ty();
    if has_parameters(&actual) {
        // TypedVariablePattern.next renames open argument types before inference.
        let open = parameters(&actual);
        let mut used: BTreeSet<_> = open.keys().chain(bindings.keys()).cloned().collect();
        used.extend(parameters(formal).into_keys());
        for bound in bindings.values() {
            used.extend(parameters(bound).into_keys());
        }
        let mut renamings = crate::VecMap::new();
        for (name, bound) in open {
            let mut fresh = format!("{name}:dynamic");
            while !used.insert(fresh.clone()) {
                fresh.push(':');
            }
            renamings.insert(name, Type::Parameter(fresh.into(), Shared::from(bound)));
        }
        actual = substitute(&actual, &renamings);
    }
    let mut inferred = bindings.clone();
    if !match_type(formal, &actual, &mut inferred) {
        return false;
    }
    *bindings = inferred;
    true
}

/// Collect parameter names and their declared bounds, including nested bounds.
pub(crate) fn parameters(ty: &Type) -> crate::VecMap<Type> {
    let mut result = crate::VecMap::new();
    collect_parameters(ty, &mut result);
    result
}

fn collect_parameters(ty: &Type, result: &mut crate::VecMap<Type>) {
    use Type::*;
    match ty {
        Parameter(name, bound) => {
            result.insert(name.clone(), bound.as_ref().clone());
            collect_parameters(bound, result);
        }
        Label(inner, _) | List(inner) | Set(inner) => collect_parameters(inner, result),
        Map(key, value) => {
            collect_parameters(key, result);
            collect_parameters(value, result);
        }
        Tuple(fields) | Applied(_, fields) => {
            for field in fields {
                collect_parameters(field, result);
            }
        }
        Overloaded(types) => {
            for ty in types.iter() {
                collect_parameters(ty, result);
            }
        }
        Function(value, args) => {
            collect_parameters(value, result);
            for arg in args {
                collect_parameters(arg, result);
            }
        }
        _ => {}
    }
}

/// Match actual static types against formal types. Join repeated bindings.
/// Return false for a type mismatch. Failed matches can retain partial bindings.
/// Resolve aliases before this call. Applied types identify ADT instances here.
/// Source: vallang 1.1.1 Type.match and the structural type overrides.
pub(crate) fn match_type(formal: &Type, actual: &Type, bindings: &mut crate::VecMap<Type>) -> bool {
    use Type::*;
    let formal = formal.unlabel();
    let actual = actual.unlabel();
    if let Overloaded(types) = formal {
        return match_type(&overload_type(types), actual, bindings);
    }
    if let Overloaded(types) = actual {
        return match_type(formal, &overload_type(types), bindings);
    }
    // FunctionType.match has its own argument checks, without a subtype precheck.
    if let Function(result, args) = formal {
        return match actual {
            Void => match_fields_void(args, bindings) && match_type(result, &Void, bindings),
            Function(actual_result, actual_args) if args.len() == actual_args.len() => {
                match_function_arguments(result, args, actual_result, actual_args, actual, bindings)
            }
            _ => false,
        };
    }
    if !actual.is_subtype_of(formal) {
        return false;
    }
    match (formal, actual) {
        (Parameter(name, bound), _) => {
            if let Some(previous) = bindings.get(name).cloned() {
                // ParameterType.match can infer variables in an open actual type.
                if !matches!(actual, Parameter(_, _)) && !parameters(actual).is_empty() {
                    let mut inferred = bindings.clone();
                    if match_type(actual, &previous, &mut inferred) {
                        if inferred.len() > bindings.len() {
                            bindings.insert(name.clone(), substitute(actual, &inferred));
                            bindings.extend(inferred);
                        }
                        return true;
                    }
                }
                let joined = actual.lub(&previous);
                if !joined.is_subtype_of(bound) {
                    return false;
                }
                bindings.insert(name.clone(), joined);
            } else {
                bindings.insert(name.clone(), actual.clone());
            }
            // The reference retains this binding even if bound matching fails.
            let _ = match_type(bound, actual, bindings);
            true
        }
        (List(formal), List(actual)) | (Set(formal), Set(actual)) => {
            match_type(formal, actual, bindings)
        }
        (Map(fk, fv), Map(ak, av)) => match_type(fk, ak, bindings) && match_type(fv, av, bindings),
        (Tuple(formals), Tuple(actuals)) | (Applied(_, formals), Applied(_, actuals)) => {
            match_fields(formals, actuals, bindings)
        }
        (List(inner) | Set(inner), Void) => match_type(inner, &Void, bindings),
        (Map(key, value), Void) => {
            match_type(key, &Void, bindings) && match_type(value, &Void, bindings)
        }
        (Tuple(fields) | Applied(_, fields), Void) => match_fields_void(fields, bindings),
        _ => true,
    }
}

fn match_fields(formals: &[Type], actuals: &[Type], bindings: &mut crate::VecMap<Type>) -> bool {
    formals.len() == actuals.len()
        && formals
            .iter()
            .zip(actuals)
            .rev()
            .all(|(f, a)| match_type(f, a, bindings))
}

fn match_fields_void(formals: &[Type], bindings: &mut crate::VecMap<Type>) -> bool {
    formals
        .iter()
        .rev()
        .all(|f| match_type(f, &Type::Void, bindings))
}

fn match_function_arguments(
    result: &Type,
    args: &[Type],
    actual_result: &Type,
    actual_args: &[Type],
    actual_function: &Type,
    bindings: &mut crate::VecMap<Type>,
) -> bool {
    let Some((arg, rest)) = args.split_last() else {
        return match_type(result, actual_result, bindings);
    };
    let (actual_arg, actual_rest) = actual_args.split_last().unwrap();
    let mut saved = bindings.clone();
    if match_type(arg, actual_arg, bindings) {
        match_function_arguments(
            result,
            rest,
            actual_result,
            actual_rest,
            actual_function,
            bindings,
        )
    } else {
        // FunctionType.match uses the whole actual function in this branch.
        // The saved map becomes local. Later bindings do not escape to the caller.
        match_type(actual_arg, actual_function, &mut saved)
            && match_function_arguments(
                result,
                rest,
                actual_result,
                actual_rest,
                actual_function,
                &mut saved,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Type::*;

    fn parameter(name: &str) -> Type {
        Parameter(name.into(), Shared::from(Value))
    }
    fn list(ty: Type) -> Type {
        List(Shared::from(ty))
    }
    fn function(result: Type, args: Vec<Type>) -> Type {
        Function(Shared::from(result), args.into())
    }
    fn label(ty: Type, name: &str) -> Type {
        Label(Shared::from(ty), name.into())
    }

    #[test]
    fn map_and_tuple_binding_preserves_actual_field_types() {
        let formal = Map(
            Shared::from(parameter("K")),
            Shared::from(Tuple(vec![label(parameter("T"), "formal")].into())),
        );
        let actual = Map(
            Shared::from(Str),
            Shared::from(Tuple(vec![label(list(Int), "actual")].into())),
        );
        let mut bindings = crate::VecMap::new();
        assert!(match_type(&formal, &actual, &mut bindings));
        assert_eq!(
            bindings,
            crate::VecMap::from([("K".into(), Str), ("T".into(), list(Int))])
        );
        assert_eq!(
            substitute(&formal, &bindings),
            Map(
                Shared::from(Str),
                Shared::from(Tuple(vec![label(list(Int), "formal")].into()))
            )
        );
    }

    #[test]
    fn repeated_parameter_uses_lub_in_nested_collections() {
        let mut bindings = crate::VecMap::new();
        assert!(match_type(
            &Tuple(vec![parameter("T"), list(parameter("T"))].into()),
            &Tuple(vec![Int, list(Str)].into()),
            &mut bindings
        ));
        assert_eq!(bindings["T"], Value);
        let mut bindings = crate::VecMap::new();
        assert!(match_type(&parameter("T"), &list(Int), &mut bindings));
        assert!(match_type(&parameter("T"), &list(Str), &mut bindings));
        assert_eq!(bindings["T"], list(Value));
    }

    #[test]
    fn bounded_mismatch_returns_false_without_replacing_binding() {
        let n = Parameter("N".into(), Shared::from(Num));
        let mut bindings = crate::VecMap::new();
        assert!(!match_type(&n, &Str, &mut bindings));
        assert!(bindings.is_empty());
        assert!(match_type(&n, &Int, &mut bindings));
        assert!(match_type(&n, &Num, &mut bindings));
        assert_eq!(bindings["N"], Num);
        assert!(!match_type(&n, &Bool, &mut bindings));
        assert_eq!(bindings["N"], Num);
        let t = Parameter("T".into(), Shared::from(list(parameter("E"))));
        assert!(match_type(&t, &list(Str), &mut bindings));
        assert_eq!(bindings["E"], Str);
    }

    #[test]
    fn repeated_binding_checks_join_against_bound() {
        // Parameter LUB can exceed the bound although both inputs fit it.
        let t = Parameter("T".into(), Shared::from(Num));
        let first = Parameter("U".into(), Shared::from(Int));
        let mut bindings = crate::VecMap::new();
        assert!(match_type(&t, &first, &mut bindings));
        assert!(!match_type(&t, &Int, &mut bindings));
        assert_eq!(bindings["T"], first);
    }

    #[test]
    fn nested_function_substitution_retains_labels_and_alternatives() {
        let ty = Overloaded(
            vec![function(
                parameter("R"),
                vec![function(
                    list(parameter("T")),
                    vec![Tuple(vec![label(parameter("T"), "item")].into())],
                )],
            )]
            .into(),
        );
        let bindings = crate::VecMap::from([("R".into(), Bool), ("T".into(), Int)]);
        let expected = Overloaded(
            vec![function(
                Bool,
                vec![function(
                    list(Int),
                    vec![Tuple(vec![label(Int, "item")].into())],
                )],
            )]
            .into(),
        );
        assert_eq!(substitute(&ty, &bindings), expected);
        assert_eq!(
            parameters(&ty),
            crate::VecMap::from([("R".into(), Value), ("T".into(), Value)])
        );
    }

    #[test]
    fn unknown_parameters_remain_open_and_explicit_bounds_close_them() {
        let ty = Parameter("T".into(), Shared::from(list(parameter("E"))));
        assert_eq!(substitute(&ty, &crate::VecMap::new()), ty);
        let bindings = crate::VecMap::from([("E".into(), Int)]);
        assert_eq!(
            substitute(&ty, &bindings),
            Parameter("T".into(), Shared::from(list(Int)))
        );
        assert_eq!(substitute(&ty, &parameters(&ty)), list(Value));
        let t = parameter("T");
        assert_eq!(
            substitute(&t, &crate::VecMap::from([("T".into(), t.clone())])),
            t
        );
    }

    #[test]
    fn applied_adt_binding_checks_identity_and_arity() {
        let formal = Applied("Maybe".into(), vec![parameter("T")].into());
        let mut bindings = crate::VecMap::new();
        assert!(match_type(
            &formal,
            &Applied("Maybe".into(), vec![list(Int)].into()),
            &mut bindings
        ));
        assert_eq!(bindings["T"], list(Int));
        assert_eq!(
            substitute(&formal, &bindings),
            Applied("Maybe".into(), vec![list(Int)].into())
        );
        assert!(!match_type(
            &formal,
            &Applied("Other".into(), vec![Int].into()),
            &mut bindings
        ));
        assert!(!match_type(
            &formal,
            &Applied("Maybe".into(), vec![].into()),
            &mut bindings
        ));
    }

    #[test]
    fn empty_collections_bind_parameters_to_void() {
        let mut bindings = crate::VecMap::new();
        let ty = Map(
            Shared::from(parameter("K")),
            Shared::from(list(parameter("V"))),
        );
        assert!(match_type(&ty, &Void, &mut bindings));
        assert_eq!(bindings["K"], Void);
        assert_eq!(bindings["V"], Void);
        assert!(match_type(&parameter("K"), &Str, &mut bindings));
        assert_eq!(bindings["K"], Str);
    }

    #[test]
    fn function_matching_follows_reference_fallback() {
        let mut bindings = crate::VecMap::new();
        assert!(match_type(
            &function(parameter("T"), vec![list(parameter("T"))]),
            &function(Int, vec![list(Str)]),
            &mut bindings
        ));
        assert_eq!(bindings["T"], Value);
        assert!(match_type(
            &function(Int, vec![Value]),
            &function(Int, vec![Int]),
            &mut crate::VecMap::new()
        ));
        assert!(match_type(
            &function(Int, vec![Int]),
            &function(Int, vec![Value]),
            &mut crate::VecMap::new()
        ));
        // Function subtyping uses overlap. Function matching is more restrictive.
        assert!(function(Int, vec![list(Int)]).is_subtype_of(&function(Int, vec![list(Bool)])));
        assert!(!match_type(
            &function(Int, vec![list(Int)]),
            &function(Int, vec![list(Bool)]),
            &mut crate::VecMap::new()
        ));
        assert!(!match_type(
            &function(Int, vec![Int]),
            &function(Int, vec![]),
            &mut crate::VecMap::new()
        ));
    }

    #[test]
    fn overload_matching_uses_the_exposed_join() {
        let actual = Overloaded(vec![function(Int, vec![Int]), function(Str, vec![Int])].into());
        let mut bindings = crate::VecMap::new();
        assert!(match_type(
            &function(parameter("T"), vec![Int]),
            &actual,
            &mut bindings
        ));
        assert_eq!(bindings["T"], Value);
        assert!(!match_type(
            &function(Int, vec![Int]),
            &actual,
            &mut crate::VecMap::new()
        ));
    }

    #[test]
    fn function_fallback_keeps_later_bindings_local() {
        // JVM probe: &T(int).match(int(value), bindings) returns true and {}.
        let mut bindings = crate::VecMap::new();
        assert!(match_type(
            &function(parameter("T"), vec![Int]),
            &function(Int, vec![Value]),
            &mut bindings
        ));
        assert!(bindings.is_empty());
    }

    #[test]
    fn parameter_inference_uses_the_supplied_static_type() {
        let mut bindings = crate::VecMap::new();
        assert!(match_type(&parameter("T"), &Value, &mut bindings));
        assert_eq!(bindings["T"], Value);
        assert!(!match_type(&Int, &Value, &mut bindings));
    }

    #[test]
    fn open_actual_can_refine_a_previous_parameter_binding() {
        let mut bindings = crate::VecMap::from([("T".into(), list(Int))]);
        assert!(match_type(
            &parameter("T"),
            &list(parameter("U")),
            &mut bindings
        ));
        assert_eq!(bindings["T"], list(Int));
        assert_eq!(bindings["U"], Int);
    }
}
