//! Field operations for tuples, general nodes, and constructors.
//!
//! Reference: TupleResult and ConstructorResult in the pinned Rascal source.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    command::{KeywordParameter, Type},
    shared::Shared,
    value::Value,
};

#[derive(Clone, Debug)]
pub(crate) struct ConstructorFields {
    /// The keyword vector starts with this many common ADT keywords.
    pub common_keywords: usize,
    pub positional: Vec<(Type, String)>,
    pub keywords: Vec<KeywordParameter>,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Datatype {
    pub native_origin: Option<&'static str>,
    /// Constructor names in declaration order. Built-in schemas leave it empty.
    pub order: Vec<String>,
    pub overloads: BTreeMap<String, Vec<Shared<ConstructorFields>>>,
    pub common_keywords: Vec<KeywordParameter>,
    pub reification_incomplete: bool,
    pub parameters: Vec<Type>,
    pub constructors: BTreeMap<String, Shared<ConstructorFields>>,
}
pub(crate) fn same_constructor_signature(a: &[(Type, String)], b: &[(Type, String)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((left, _), (right, _))| left == right)
}
impl Datatype {
    pub fn variants(&self, name: &str) -> impl Iterator<Item = &ConstructorFields> {
        self.constructors
            .get(name)
            .into_iter()
            .chain(self.overloads.get(name).into_iter().flatten())
            .map(|fields| &**fields)
    }
    pub fn fields(&self, name: &str, arity: usize) -> Option<&ConstructorFields> {
        let mut candidates = self.variants(name).filter(|f| f.positional.len() == arity);
        let result = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        Some(result)
    }
    /// No declaration changed the name that the module graph supplied.
    pub fn is_undeclared(&self) -> bool {
        self.order.is_empty()
            && self.constructors.is_empty()
            && self.overloads.is_empty()
            && self.common_keywords.is_empty()
            && !self.reification_incomplete
    }
    pub fn merge_variants(&mut self, other: &Self) {
        for name in &other.order {
            if !self.order.contains(name) {
                self.order.push(name.clone());
            }
        }
        for (name, fields) in &other.constructors {
            if self.constructors.get(name).is_some_and(|current| {
                !same_constructor_signature(&current.positional, &fields.positional)
            }) {
                self.merge_overload(name, fields);
            } else {
                self.constructors.insert(name.clone(), fields.clone());
            }
        }
        for (name, overloads) in &other.overloads {
            for fields in overloads {
                self.merge_overload(name, fields);
            }
        }
        self.merge_common_keywords(&other.common_keywords);
        self.reification_incomplete |= other.reification_incomplete;
    }
    pub fn merge_common_keywords(&mut self, fields: &[KeywordParameter]) {
        for keyword in fields {
            if let Some(old) = self
                .common_keywords
                .iter_mut()
                .find(|old| old.name == keyword.name)
            {
                *old = keyword.clone();
            } else {
                self.common_keywords.push(keyword.clone());
            }
        }
    }
    fn merge_overload(&mut self, name: &str, fields: &Shared<ConstructorFields>) {
        if self.constructors.get(name).is_some_and(|current| {
            same_constructor_signature(&current.positional, &fields.positional)
        }) {
            return;
        }
        let overloads = self.overloads.entry(name.into()).or_default();
        if let Some(old) = overloads
            .iter_mut()
            .find(|old| same_constructor_signature(&old.positional, &fields.positional))
        {
            *old = fields.clone();
        } else {
            overloads.push(fields.clone());
        }
    }
    /// All constructor alternatives: declared ones in declaration order, then the
    /// others in name order. Each name lists its overloads after its first variant.
    pub fn alternatives(&self) -> Vec<(&str, &ConstructorFields)> {
        let names = self.order.iter().map(String::as_str).chain(
            self.constructors
                .keys()
                .map(String::as_str)
                .filter(|name| !self.order.iter().any(|o| o == name)),
        );
        names
            .flat_map(|name| self.variants(name).map(move |fields| (name, fields)))
            .collect()
    }
    fn all_fields(&self) -> impl Iterator<Item = &ConstructorFields> {
        self.constructors
            .values()
            .chain(self.overloads.values().flatten())
            .map(|fields| &**fields)
    }
}
/// The environments of the modules share the datatypes.
pub(crate) type Datatypes = BTreeMap<String, Shared<Datatype>>;

/// The datatypes that declare each constructor name, for each live `Datatypes` payload.
#[derive(Default)]
pub(crate) struct ConstructorIndex(std::cell::RefCell<crate::hash::FastMap<usize, IndexEntry>>);
type IndexEntry = (
    std::sync::Weak<Datatypes>,
    std::rc::Rc<crate::hash::FastMap<String, Vec<String>>>,
);

impl ConstructorIndex {
    pub fn declaring(
        &self,
        datatypes: &crate::shared::Shared<Datatypes>,
    ) -> std::rc::Rc<crate::hash::FastMap<String, Vec<String>>> {
        let key = datatypes.downgrade();
        let address = key.as_ptr() as usize;
        if let Some((_, index)) = self.0.borrow().get(&address) {
            return index.clone();
        }
        let mut index: crate::hash::FastMap<String, Vec<String>> = Default::default();
        for (datatype, schema) in datatypes.iter() {
            let overload_only = schema
                .overloads
                .keys()
                .filter(|name| !schema.constructors.contains_key(*name));
            for name in schema.constructors.keys().chain(overload_only) {
                index
                    .entry(name.clone())
                    .or_default()
                    .push(datatype.clone());
            }
        }
        let index = std::rc::Rc::new(index);
        let mut entries = self.0.borrow_mut();
        // A dead payload keeps its address reserved until its entry is removed.
        entries.retain(|_, (payload, _)| payload.strong_count() > 0);
        entries.insert(address, (key, index.clone()));
        index
    }
}

#[derive(Debug)]
pub(crate) struct FieldError {
    pub kind: &'static str,
    pub message: String,
}
fn error(kind: &'static str, name: &str) -> FieldError {
    FieldError {
        kind,
        message: format!("Field {name:?} is not available on this value."),
    }
}
pub(crate) fn unlabel(ty: &Type) -> &Type {
    match ty {
        Type::Label(ty, _) => unlabel(ty),
        _ => ty,
    }
}
pub(crate) fn tuple_index(ty: &Type, name: &str) -> Result<usize, FieldError> {
    let Type::Tuple(fields) = unlabel(ty) else {
        return Err(error("UnsupportedOperation", name));
    };
    fields
        .iter()
        .position(|f| matches!(f,Type::Label(_,n) if n==name))
        .ok_or_else(|| error("UndeclaredField", name))
}
type ConstructorFieldView<'a> = (&'a [(Type, String)], &'a [KeywordParameter]);

fn constructor_fields<'a>(
    value: &'a Value,
    definitions: &'a Datatypes,
) -> Option<ConstructorFieldView<'a>> {
    let Value::Data {
        datatype,
        constructor,
        fields,
        declaration,
        ..
    } = value
    else {
        return None;
    };
    let visible = || {
        definitions
            .get(datatype.as_str())?
            .fields(constructor, fields.len())
    };
    if let Some(declaration) = declaration {
        // A binary file reader that does not see a datatype gives its values a
        // declaration without keyword fields. The datatype that is visible here
        // declares them, such as `Tree.src`.
        let seen = (declaration.declaration_only && declaration.keywords.is_empty())
            .then(visible)
            .flatten();
        let keywords = seen.map_or(&declaration.keywords, |seen| &seen.keywords);
        return Some((&declaration.fields, keywords));
    }
    visible().map(|fields| (&fields.positional[..], &fields.keywords[..]))
}

pub(crate) fn keyword<'a>(
    datatype: &str,
    local: &'a [KeywordParameter],
    name: &str,
    definitions: &'a Datatypes,
) -> Option<&'a KeywordParameter> {
    local.iter().find(|field| field.name == name).or_else(|| {
        definitions
            .get(datatype)?
            .common_keywords
            .iter()
            .find(|field| field.name == name)
    })
}

pub(crate) fn keyword_update_type(
    value: &Value,
    name: &str,
    definitions: &Datatypes,
) -> Option<Type> {
    let Value::Data { datatype, .. } = value else {
        return None;
    };
    let (positional, local) = constructor_fields(value, definitions)?;
    if positional.iter().any(|(_, field)| field == name) {
        return None;
    }
    keyword(datatype, local, name, definitions)
        .map(|field| field_type(value, &field.ty, definitions))
}

fn field_type(value: &Value, ty: &Type, definitions: &Datatypes) -> Type {
    let Value::Data {
        datatype,
        arguments,
        ..
    } = value
    else {
        return ty.clone();
    };
    // Most datatypes have no type parameters. Then the search is not necessary.
    let schema = (!arguments.is_empty()).then(|| definitions.get(datatype.as_str()));
    let bindings = schema
        .flatten()
        .into_iter()
        .flat_map(|d| &d.parameters)
        .zip(arguments.iter())
        .filter_map(|(parameter, argument)| {
            if let Type::Parameter(name, _) = unlabel(parameter) {
                Some((name.clone(), argument.clone()))
            } else {
                None
            }
        })
        .collect();
    crate::generics::substitute(ty, &bindings)
}

// ResultFactory.visitAbstractData gives ParseTree.Tree the concrete syntax view.
// Source ADTs with the same spelling retain their own constructor behavior.
pub(crate) fn is_concrete_tree(value: &Value, ty: &Type) -> bool {
    let tree_type = matches!(unlabel(ty), Type::Syntax(_))
        || matches!(unlabel(ty), Type::Named(name) if name == "Tree");
    tree_type
        && matches!(value, Value::Data { datatype, declaration, .. } if datatype == "Tree" && declaration.as_ref().is_none_or(|c| c.declaration_only))
}

pub(crate) fn error_production(production: &Value) -> Option<(&[Value], &crate::integer::Integer)> {
    let Value::Data {
        datatype,
        constructor,
        fields,
        ..
    } = production
    else {
        return None;
    };
    if datatype != "Production" || constructor != "error" {
        return None;
    }
    let [_, Value::Data {
        datatype,
        constructor,
        fields,
        ..
    }, Value::Integer(dot)] = fields.as_slice()
    else {
        return None;
    };
    if datatype != "Production" || constructor != "prod" {
        return None;
    }
    let [_, Value::List(symbols), ..] = fields.as_slice() else {
        return None;
    };
    Some((symbols, dot))
}

// ConcreteSyntaxResult.fieldAccess checks labels before generic Tree fields.
fn tree_label<'a>(
    value: &'a Value,
    name: &str,
) -> Result<Option<(usize, &'a Value, Type)>, FieldError> {
    let Value::Data {
        datatype,
        constructor,
        fields,
        ..
    } = value
    else {
        return Ok(None);
    };
    if datatype != "Tree" || constructor != "appl" {
        return Ok(None);
    }
    let [prod @ Value::Data {
        datatype,
        constructor,
        fields: production,
        ..
    }, Value::List(args)] = fields.as_slice()
    else {
        return Ok(None);
    };
    if datatype != "Production" {
        return Ok(None);
    }
    let (symbols, dot): (&[Value], _) = match (constructor.as_str(), production.as_slice()) {
        ("prod", [_, Value::List(symbols), ..]) => (symbols, None),
        ("error", _) => match error_production(prod) {
            Some((symbols, dot)) => (symbols, Some(dot)),
            None => return Ok(None),
        },
        (
            "regular",
            [Value::Data {
                datatype,
                constructor,
                fields,
                ..
            }],
        ) if datatype == "Symbol" && constructor == "seq" => {
            let [Value::List(symbols)] = fields.as_slice() else {
                return Ok(None);
            };
            (symbols, None)
        }
        _ => return Ok(None),
    };
    for (index, symbol) in symbols.iter().enumerate() {
        let mut symbol = symbol;
        while let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = symbol
        {
            if datatype == "Symbol" && constructor == "conditional" {
                symbol = &fields[0];
            } else {
                break;
            }
        }
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = symbol
        else {
            continue;
        };
        if datatype != "Symbol" || constructor != "label" {
            continue;
        }
        let [Value::String(label), inner] = fields.as_slice() else {
            continue;
        };
        if label != name {
            continue;
        }
        if dot.is_some_and(|dot| *dot <= index.into()) {
            return Err(error("ParseErrorRecovery", name));
        }
        let ty = crate::grammar_values::SyntaxType::from_symbol(inner).map_err(|message| {
            FieldError {
                kind: "UnsupportedOperation",
                message,
            }
        })?;
        let child = args.get(index).ok_or_else(|| error("NoSuchField", name))?;
        return Ok(Some((index, child, Type::Syntax(ty.into()))));
    }
    Ok(None)
}

fn has_tree_label(value: &Value, name: &str) -> Result<bool, FieldError> {
    match tree_label(value, name) {
        Ok(field) => Ok(field.is_some()),
        Err(error) if error.kind == "ParseErrorRecovery" => Ok(false),
        Err(error) => Err(error),
    }
}
pub(crate) fn read(
    value: &Value,
    ty: &Type,
    name: &str,
    definitions: &Datatypes,
) -> Result<(Value, Type), FieldError> {
    if is_concrete_tree(value, ty) {
        if let Some((_, child, ty)) = tree_label(value, name)? {
            return Ok((child.clone(), ty));
        }
    }
    match (value, unlabel(ty)) {
        (Value::DateTime(date), Type::DateTime) => date.field(name).map_err(|e| FieldError {
            kind: e.kind,
            message: e.message,
        }),
        (Value::Data { datatype, .. }, Type::Syntax(_)) if datatype == "Tree" => {
            read(value, &Type::Named("Tree".into()), name, definitions)
        }
        (Value::Location(location), Type::Loc) => location.read(name).map_err(|e| FieldError {
            kind: e.kind,
            message: e.message,
        }),
        (Value::Node { keywords, .. }, Type::Node) => keywords
            .get(name)
            .map(|v| (v.clone(), Type::Value))
            .ok_or_else(|| error("NoSuchField", name)),
        (Value::Tuple(values), Type::Tuple(fields)) => {
            let i = tuple_index(ty, name)?;
            Ok((values[i].clone(), unlabel(&fields[i]).clone()))
        }
        (
            Value::Data {
                datatype,
                fields: values,
                keywords,
                ..
            },
            Type::Named(_) | Type::Applied(_, _) | Type::Node,
        ) => {
            let fields = constructor_fields(value, definitions);
            if matches!(unlabel(ty), Type::Node) {
                if let Some((i, (field, _))) = fields.and_then(|(positional, _)| {
                    positional.iter().enumerate().rfind(|(_, (_, n))| n == name)
                }) {
                    return Ok((values[i].clone(), field_type(value, field, definitions)));
                }
                return keywords
                    .get(name)
                    .map(|v| (v.clone(), Type::Value))
                    .ok_or_else(|| error("NoSuchField", name));
            }
            let (positional, keyword_fields) =
                fields.ok_or_else(|| error("UndeclaredType", datatype))?;
            if let Some(i) = positional.iter().rposition(|(_, n)| n == name) {
                return Ok((
                    values[i].clone(),
                    field_type(value, &positional[i].0, definitions),
                ));
            }
            if let Some(keyword) = keyword(datatype, keyword_fields, name, definitions) {
                return keywords
                    .get(name)
                    .map(|v| (v.clone(), field_type(value, &keyword.ty, definitions)))
                    .ok_or(FieldError {
                        // The caller computes the default.
                        kind: "KeywordDefault",
                        message: String::new(),
                    });
            }
            let declared = definitions.get(datatype.as_str()).is_some_and(|d| {
                d.all_fields().any(|fs| {
                    fs.positional.iter().any(|(_, n)| n == name)
                        || fs.keywords.iter().any(|k| k.name == name)
                })
            });
            Err(error(
                if declared {
                    "NoSuchField"
                } else {
                    "UndeclaredField"
                },
                name,
            ))
        }
        _ => Err(error("UnsupportedOperation", name)),
    }
}
pub(crate) fn has(
    value: &Value,
    ty: &Type,
    name: &str,
    definitions: &Datatypes,
) -> Result<bool, FieldError> {
    if is_concrete_tree(value, ty) && has_tree_label(value, name)? {
        return Ok(true);
    }
    match (value, unlabel(ty)) {
        (Value::Data { datatype, .. }, Type::Syntax(_)) if datatype == "Tree" => {
            has(value, &Type::Named("Tree".into()), name, definitions)
        }
        (Value::Node { keywords, .. }, Type::Node) => Ok(keywords.contains_key(name)),
        (Value::Tuple(_), Type::Tuple(_)) => Ok(tuple_index(ty, name).is_ok()),
        (Value::List(_), Type::List(element)) | (Value::Set(_), Type::Set(element))
            if matches!(element.unlabel(), Type::Tuple(_)) =>
        {
            Ok(tuple_index(element, name).is_ok())
        }
        (
            Value::Data {
                datatype, keywords, ..
            },
            Type::Named(_) | Type::Applied(_, _) | Type::Node,
        ) => {
            // ConstructorResult.has includes declared keyword fields.
            // NodeResult.has includes only positional and explicit keyword fields.
            Ok(constructor_fields(value, definitions).is_some_and(
                |(positional, keyword_fields)| {
                    positional.iter().any(|(_, n)| n == name)
                        || (!matches!(unlabel(ty), Type::Node)
                            && keyword(datatype, keyword_fields, name, definitions).is_some())
                },
            ) || (matches!(unlabel(ty), Type::Node) && keywords.contains_key(name)))
        }
        _ => Err(error("UnsupportedOperation", name)),
    }
}
pub(crate) fn defined(
    value: &Value,
    ty: &Type,
    name: &str,
    definitions: &Datatypes,
) -> Result<bool, FieldError> {
    if matches!(unlabel(ty), Type::List(element) | Type::Set(element) if matches!(element.unlabel(), Type::Tuple(_)))
    {
        return Err(error("UnsupportedOperation", name));
    }
    if matches!((value, unlabel(ty)), (Value::Tuple(_), Type::Tuple(_))) {
        tuple_index(ty, name)?;
    }
    if is_concrete_tree(value, ty) && has_tree_label(value, name)? {
        return Ok(true);
    }
    // A keyword parameter such as src is defined only when the tree sets it.
    // The alternatives of a reference list cluster have no src (experiments/ambiguity listSources).
    if let (Value::Data { keywords, .. }, true) = (value, is_concrete_tree(value, ty)) {
        if constructor_fields(value, definitions)
            .is_some_and(|(_, keyword_fields)| keyword_fields.iter().any(|k| k.name == name))
        {
            return Ok(keywords.contains_key(name));
        }
    }
    // ConstructorResult.isDefined checks positional and explicit keyword fields.
    match (value, unlabel(ty)) {
        (Value::Location(location), Type::Loc) => location.defined(name).map_err(|e| FieldError {
            kind: e.kind,
            message: e.message,
        }),
        (Value::Data { keywords, .. }, Type::Named(_) | Type::Applied(_, _) | Type::Node) => {
            Ok(keywords.contains_key(name)
                || constructor_fields(value, definitions)
                    .is_some_and(|(positional, _)| positional.iter().any(|(_, n)| n == name)))
        }
        _ => has(value, ty, name, definitions),
    }
}
// The caller checks the replacement type and selects the reference error policy.
pub(crate) fn replace(
    value: &Value,
    ty: &Type,
    name: &str,
    replacement: Value,
    definitions: &Datatypes,
) -> Result<Value, FieldError> {
    if is_concrete_tree(value, ty) {
        if let Some((index, _, _)) = tree_label(value, name)? {
            let mut result = value.clone();
            let Value::Data { fields, .. } = &mut result else {
                unreachable!()
            };
            let Value::List(args) = &mut fields[1] else {
                unreachable!()
            };
            args[index] = replacement;
            return Ok(result);
        }
        if matches!(value, Value::Data { constructor, .. } if constructor == "appl")
            && matches!(name, "prod" | "args")
        {
            // ConcreteSyntaxResult.fieldUpdate rejects writes to these raw fields.
            return Err(error("UnsupportedOperation", name));
        }
    }
    match (value, unlabel(ty)) {
        (Value::Data { datatype, .. }, Type::Syntax(_)) if datatype == "Tree" => replace(
            value,
            &Type::Named("Tree".into()),
            name,
            replacement,
            definitions,
        ),
        (Value::Location(location), Type::Loc) => location
            .update(name, &replacement)
            .map(|v| Value::Location(v.into()))
            .map_err(|e| FieldError {
                kind: e.kind,
                message: e.message,
            }),
        (Value::Node { .. } | Value::Data { .. }, Type::Node) => {
            // NodeResult.fieldUpdate changes keywords, including positional field names.
            let mut result = value.clone();
            let (Value::Node { keywords, .. } | Value::Data { keywords, .. }) = &mut result else {
                unreachable!()
            };
            keywords.insert(name.into(), replacement);
            Ok(result)
        }
        (Value::Tuple(values), Type::Tuple(_)) => {
            let i = tuple_index(ty, name)?;
            let mut values = values.clone();
            values[i] = replacement;
            Ok(Value::Tuple(values))
        }
        (Value::Data { datatype, .. }, Type::Named(_) | Type::Applied(_, _)) => {
            if datatype == "type" {
                return Err(error("UnsupportedOperation", name));
            }
            let (positional, keyword_fields) = constructor_fields(value, definitions)
                .ok_or_else(|| error("UndeclaredType", datatype))?;
            let mut result = value.clone();
            let Value::Data {
                fields: values,
                keywords,
                ..
            } = &mut result
            else {
                unreachable!()
            };
            if let Some(i) = positional.iter().rposition(|(_, n)| n == name) {
                values[i] = replacement;
            } else if keyword(datatype, keyword_fields, name, definitions).is_some() {
                keywords.insert(name.into(), replacement);
            } else {
                return Err(error("NoSuchField", name));
            }
            Ok(result)
        }
        _ => Err(error("UnsupportedOperation", name)),
    }
}
pub(crate) fn project(
    value: &Value,
    ty: &Type,
    indices: &[usize],
) -> Result<(Value, Type), FieldError> {
    let (Value::Tuple(values), Type::Tuple(types)) = (value, unlabel(ty)) else {
        return Err(error("UnsupportedOperation", "projection"));
    };
    let ty = projection_type(types, indices)?;
    if let [i] = indices {
        return Ok((values[*i].clone(), ty));
    }
    let values = indices.iter().map(|i| values[*i].clone()).collect();
    Ok((Value::Tuple(values), ty))
}

pub(crate) fn projection_type(types: &[Type], indices: &[usize]) -> Result<Type, FieldError> {
    if indices.iter().any(|i| *i >= types.len()) {
        return Err(error("IndexOutOfBounds", "projection"));
    }
    if let [i] = indices {
        return Ok(unlabel(&types[*i]).clone());
    }
    let mut names = BTreeSet::new();
    let distinct_labels = indices.iter().all(|i| match &types[*i] {
        Type::Label(_, n) => names.insert(n),
        _ => false,
    });
    let types = indices
        .iter()
        .map(|i| {
            if distinct_labels {
                types[*i].clone()
            } else {
                unlabel(&types[*i]).clone()
            }
        })
        .collect();
    Ok(Type::Tuple(types))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn node_updates_add_keywords_without_changing_the_original() {
        let definitions = Datatypes::new();
        let node = Value::Node {
            name: "f".into(),
            children: vec![].into(),
            keywords: BTreeMap::new().into(),
        };
        assert!(!has(&node, &Type::Node, "extra", &definitions).unwrap());
        assert!(!defined(&node, &Type::Node, "extra", &definitions).unwrap());
        assert_eq!(
            read(&node, &Type::Node, "extra", &definitions)
                .unwrap_err()
                .kind,
            "NoSuchField"
        );
        let updated = replace(
            &node,
            &Type::Node,
            "extra",
            Value::Boolean(true),
            &definitions,
        )
        .unwrap();
        assert_eq!(node.display(), "\"f\"()");
        assert_eq!(updated.display(), "\"f\"(extra=true)");
        assert!(has(&updated, &Type::Node, "extra", &definitions).unwrap());
        assert!(defined(&updated, &Type::Node, "extra", &definitions).unwrap());
        assert_eq!(
            read(&updated, &Type::Node, "extra", &definitions)
                .unwrap()
                .1,
            Type::Value
        );
        assert_eq!(
            replace(
                &node,
                &Type::Value,
                "extra",
                Value::Boolean(true),
                &definitions
            )
            .unwrap_err()
            .kind,
            "UnsupportedOperation"
        );
    }

    #[test]
    fn node_projection_updates_keywords_while_positional_reads_keep_precedence() {
        let (data, definitions) = generic_data();
        let updated = replace(
            &data,
            &Type::Node,
            "item",
            Value::String("shadow".into()),
            &definitions,
        )
        .unwrap();
        assert_eq!(data.display(), "box(1)");
        assert_eq!(updated.display(), "box(1,item=\"shadow\")");
        let (value, ty) = read(&updated, &Type::Node, "item", &definitions).unwrap();
        assert_eq!(value.display(), "1");
        assert_eq!(ty, Type::Int);
        let updated = replace(
            &updated,
            &Type::Node,
            "new",
            Value::Boolean(true),
            &definitions,
        )
        .unwrap();
        assert!(has(&updated, &Type::Node, "new", &definitions).unwrap());
    }

    fn tuple() -> (Value, Type) {
        (
            Value::Tuple(vec![Value::Integer(1.into()), Value::Integer(2.into())].into()),
            Type::Tuple(
                vec![
                    Type::Label(Shared::from(Type::Int), "left".into()),
                    Type::Label(Shared::from(Type::Int), "right".into()),
                ]
                .into(),
            ),
        )
    }
    #[test]
    fn projection_retains_distinct_names_and_removes_duplicate_names() {
        let (value, ty) = tuple();
        let definitions = Datatypes::new();
        let (projected, ty) = project(&value, &ty, &[1, 0]).unwrap();
        assert_eq!(
            read(&projected, &ty, "right", &definitions)
                .unwrap()
                .0
                .display(),
            "2"
        );
        let (repeated, ty) = project(&projected, &ty, &[0, 0]).unwrap();
        assert_eq!(repeated.display(), "<2,2>");
        assert!(!has(&repeated, &ty, "right", &definitions).unwrap());
        assert_eq!(
            project(&value, &Type::Value, &[0]).unwrap_err().kind,
            "UnsupportedOperation"
        );
    }
    #[test]
    fn a_single_projection_returns_a_scalar_and_updates_preserve_the_input() {
        let (value, ty) = tuple();
        let (selected, selected_type) = project(&value, &ty, &[0]).unwrap();
        assert_eq!(selected.display(), "1");
        assert_eq!(selected_type, Type::Int);
        let replaced = replace(
            &value,
            &ty,
            "left",
            Value::Integer(9.into()),
            &Datatypes::new(),
        )
        .unwrap();
        assert_eq!(replaced.display(), "<9,2>");
        assert_eq!(value.display(), "<1,2>");
        assert_eq!(
            project(&value, &ty, &[2]).unwrap_err().kind,
            "IndexOutOfBounds"
        );
    }
    #[test]
    fn constructor_field_errors_distinguish_unknown_names_and_other_alternatives() {
        let definitions = Datatypes::from([(
            "Term".into(),
            Datatype {
                native_origin: None,
                order: Vec::new(),
                overloads: BTreeMap::new(),
                common_keywords: Vec::new(),
                reification_incomplete: false,
                parameters: vec![],
                constructors: BTreeMap::from([
                    (
                        "leaf".into(),
                        ConstructorFields {
                            common_keywords: 0,
                            positional: vec![(Type::Int, "number".into())],
                            keywords: vec![],
                        }
                        .into(),
                    ),
                    (
                        "empty".into(),
                        ConstructorFields {
                            common_keywords: 0,
                            positional: vec![],
                            keywords: vec![],
                        }
                        .into(),
                    ),
                ]),
            }
            .into(),
        )]);
        let empty = Value::Data {
            datatype: "Term".into(),
            constructor: "empty".into(),
            fields: vec![].into(),
            arguments: Default::default(),
            keywords: BTreeMap::new().into(),
            declaration: None,
        };
        let ty = Type::Named("Term".into());
        assert_eq!(
            read(&empty, &ty, "number", &definitions).unwrap_err().kind,
            "NoSuchField"
        );
        let unknown = read(&empty, &ty, "other", &definitions).unwrap_err();
        assert_eq!(unknown.kind, "UndeclaredField");
        assert!(unknown.message.contains("other"));
        assert!(!defined(&empty, &ty, "number", &definitions).unwrap());
        assert!(!defined(&empty, &ty, "other", &definitions).unwrap());
        let leaf = Value::Data {
            datatype: "Term".into(),
            constructor: "leaf".into(),
            fields: vec![Value::Integer(1.into())].into(),
            arguments: Default::default(),
            keywords: BTreeMap::new().into(),
            declaration: None,
        };
        let replaced =
            replace(&leaf, &ty, "number", Value::Integer(9.into()), &definitions).unwrap();
        assert_eq!(replaced.display(), "leaf(9)");
        assert_eq!(leaf.display(), "leaf(1)");
    }
    #[test]
    fn tuple_definedness_checks_the_declared_field_names() {
        let (value, ty) = tuple();
        assert!(defined(&value, &ty, "left", &Datatypes::new()).unwrap());
        assert_eq!(
            defined(&value, &ty, "missing", &Datatypes::new())
                .unwrap_err()
                .kind,
            "UndeclaredField"
        );
        assert_eq!(
            read(&value, &Type::Value, "left", &Datatypes::new())
                .unwrap_err()
                .kind,
            "UnsupportedOperation"
        );
    }
    fn generic_data() -> (Value, Datatypes) {
        use crate::command::{Expr, ExprKind};
        let parameter = Type::Parameter("T".into(), Shared::from(Type::Value));
        let keyword = KeywordParameter {
            ty: Type::List(Shared::from(parameter.clone())),
            name: "items".into(),
            default: Expr {
                kind: ExprKind::List(vec![]),
                span: crate::Span { start: 0, end: 0 },
            },
            span: crate::Span { start: 0, end: 0 },
        };
        let definitions = Datatypes::from([(
            "Box".into(),
            Datatype {
                native_origin: None,
                order: Vec::new(),
                overloads: BTreeMap::new(),
                common_keywords: Vec::new(),
                reification_incomplete: false,
                parameters: vec![parameter.clone()],
                constructors: BTreeMap::from([(
                    "box".into(),
                    ConstructorFields {
                        common_keywords: 0,
                        positional: vec![(parameter, "item".into())],
                        keywords: vec![keyword],
                    }
                    .into(),
                )]),
            }
            .into(),
        )]);
        (
            Value::Data {
                datatype: "Box".into(),
                constructor: "box".into(),
                arguments: vec![Type::Int].into(),
                fields: vec![Value::Integer(1.into())].into(),
                keywords: BTreeMap::new().into(),
                declaration: None,
            },
            definitions,
        )
    }

    #[test]
    fn generic_field_reads_substitute_runtime_arguments() {
        let (value, definitions) = generic_data();
        let ty = value.ty();
        let (item, item_type) = read(&value, &ty, "item", &definitions).unwrap();
        assert_eq!(item.display(), "1");
        assert_eq!(item_type, Type::Int);
        let replaced = replace(
            &value,
            &ty,
            "items",
            Value::List(vec![Value::Integer(2.into())].into()),
            &definitions,
        )
        .unwrap();
        assert_eq!(
            read(&replaced, &ty, "items", &definitions).unwrap().1,
            Type::List(Shared::from(Type::Int))
        );
        assert_eq!(replaced.ty(), ty);
        assert_eq!(value.display(), "box(1)");
        assert_eq!(replaced.display(), "box(1,items=[2])");
    }

    #[test]
    fn absent_keyword_reads_request_lazy_defaults_but_are_not_defined() {
        let (value, definitions) = generic_data();
        let ty = value.ty();
        assert_eq!(
            read(&value, &ty, "items", &definitions).unwrap_err().kind,
            "KeywordDefault"
        );
        assert!(has(&value, &ty, "items", &definitions).unwrap());
        assert!(!has(&value, &Type::Node, "items", &definitions).unwrap());
        assert!(!defined(&value, &ty, "items", &definitions).unwrap());
        assert_eq!(
            read(&value, &Type::Node, "items", &definitions)
                .unwrap_err()
                .kind,
            "NoSuchField"
        );
        let replaced = replace(
            &value,
            &ty,
            "items",
            Value::List(vec![].into()),
            &definitions,
        )
        .unwrap();
        assert!(has(&replaced, &ty, "items", &definitions).unwrap());
        assert!(defined(&replaced, &ty, "items", &definitions).unwrap());
        assert_eq!(
            read(&replaced, &Type::Node, "items", &definitions)
                .unwrap()
                .1,
            Type::Value
        );
    }
    #[test]
    fn unknown_explicit_keywords_have_node_visibility_only() {
        let (mut value, definitions) = generic_data();
        let Value::Data { keywords, .. } = &mut value else {
            unreachable!()
        };
        keywords.insert("extra".into(), Value::Integer(9.into()));
        let ty = value.ty();
        assert!(!has(&value, &ty, "extra", &definitions).unwrap());
        assert!(defined(&value, &ty, "extra", &definitions).unwrap());
        assert_eq!(
            read(&value, &ty, "extra", &definitions).unwrap_err().kind,
            "UndeclaredField"
        );
        assert!(has(&value, &Type::Node, "extra", &definitions).unwrap());
        let (field, field_type) = read(&value, &Type::Node, "extra", &definitions).unwrap();
        assert_eq!(field.display(), "9");
        assert_eq!(field_type, Type::Value);
    }

    #[test]
    fn updates_preserve_the_constructor_declaration_and_keywords() {
        use std::sync::Arc;
        let (mut value, definitions) = generic_data();
        let declaration = Arc::new(crate::value::Constructor {
            declaration_only: false,
            datatype: "Box".into(),
            name: "box".into(),
            type_parameters: definitions["Box"].parameters.clone(),
            fields: definitions["Box"].constructors["box"].positional.clone(),
            keywords: definitions["Box"].constructors["box"].keywords.clone(),
            common_keywords: 0,
            environment: 7,
            source: Arc::new(crate::Source::new("test:///fields", "")),
        });
        let Value::Data {
            declaration: retained,
            keywords,
            ..
        } = &mut value
        else {
            unreachable!()
        };
        *retained = Some(declaration.clone());
        keywords.insert(
            "items".into(),
            Value::List(vec![Value::Integer(2.into())].into()),
        );
        let ty = value.ty();
        let result = replace(&value, &ty, "item", Value::Integer(3.into()), &definitions).unwrap();
        assert_eq!(result.display(), "box(3,items=[2])");
        assert_eq!(value.display(), "box(1,items=[2])");
        assert_eq!(result.ty(), ty);
        let Value::Data {
            declaration: Some(retained),
            ..
        } = result
        else {
            unreachable!()
        };
        assert!(Arc::ptr_eq(&retained, &declaration));
    }
}
