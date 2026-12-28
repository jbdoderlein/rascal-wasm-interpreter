//! Generic declarations and constructor keyword defaults.
use super::concrete::TypeTables;
use super::*;
use crate::command::ConstructorField;
use crate::fields::{ConstructorFields, Datatype};
use crate::grammar_values::SyntaxType;
use crate::hash::FastMap;
use crate::value::Constructor;

fn regular_syntax_symbol(ty: Type) -> Option<SyntaxType> {
    match ty {
        Type::Syntax(symbol) => Some(symbol.into_owned()),
        // SymbolFactory assigns the Tree bound to parameters in syntax symbols.
        Type::Parameter(name, bound) if *bound == Type::Value => Some(SyntaxType::Parameter(name)),
        _ => None,
    }
}

/// The meaning of the type names for each set of type tables. The address and the length
/// of a name identify it.
#[derive(Default)]
pub(super) struct TypeNames(FastMap<[usize; 4], (TypeTables, NameTypes)>);
type NameTypes = FastMap<(usize, usize), Type>;
impl TypeNames {
    fn key(name: Name) -> (usize, usize) {
        let text = name.as_str();
        (text.as_ptr() as usize, text.len())
    }
    fn get(&self, session: &Session, name: Name) -> Option<&Type> {
        let (_, names) = self.0.get(&TypeTables::addresses(session))?;
        names.get(&Self::key(name))
    }
    fn insert(&mut self, session: &Session, name: Name, ty: Type) {
        let tables = TypeTables::addresses(session);
        if !self.0.contains_key(&tables) {
            // Tables that were removed keep their addresses until this point.
            self.0.retain(|_, (tables, _)| tables.are_live());
            let entry = (TypeTables::of(session), FastMap::default());
            self.0.insert(tables, entry);
        }
        let (_, names) = self.0.get_mut(&tables).unwrap();
        names.insert(Self::key(name), ty);
    }
}
/// The defaults start again when they have this number of constructors.
const CONSTRUCTORS: usize = 256;
/// The keyword parameters of a constructor with their types, before the first default that is
/// not a constant. The span is the current span after the evaluation of the default.
///
/// The module of the access and the address of the constructor identify them. The weak reference
/// keeps the address. A change of the declarations removes all entries (`Resolutions::current`):
/// a module can declare defaults for the complete datatype. A new environment of a module, with
/// other imports or types, is also such a change.
#[derive(Debug)]
pub(crate) struct ConstantDefaults {
    _constructor: std::sync::Weak<Constructor>,
    keywords: Arc<[(Type, Value, Span)]>,
}
/// The evaluation has no effect except on the current span, and it has no error.
fn is_constant(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Boolean(_) | ExprKind::Integer(_) | ExprKind::String(_) => true,
        ExprKind::List(items) | ExprKind::Set(items) => items.is_empty(),
        ExprKind::Map(items) => items.is_empty(),
        _ => false,
    }
}
impl Evaluator<'_> {
    pub(super) fn import_reification(&mut self, span: Span) -> Result<(), ExecutionError> {
        let schemas = crate::reification::schemas();
        let mut constructors: BTreeMap<String, Vec<Arc<Constructor>>> = BTreeMap::new();
        for (datatype, schema) in schemas {
            self.session
                .datatypes
                .entry(datatype.clone())
                .or_insert_with(|| schema.clone());
            if datatype == "type" {
                continue;
            }
            for (name, fields) in &schema.constructors {
                constructors
                    .entry(name.clone())
                    .or_default()
                    .push(Arc::new(Constructor {
                        declaration_only: false,
                        datatype: datatype.into(),
                        name: name.into(),
                        type_parameters: schema.parameters.clone(),
                        fields: fields.positional.clone(),
                        keywords: fields.keywords.clone(),
                        common_keywords: fields.common_keywords,
                        environment: {
                            self.session.scopes.capture();
                            self.scope
                        },
                        source: self.source.clone(),
                    }));
            }
        }
        for (name, mut alternatives) in constructors {
            if self.exists_here(&name) {
                continue;
            }
            let value = if alternatives.len() == 1 {
                Value::Constructor(alternatives.pop().unwrap())
            } else {
                Value::Function(
                    alternatives
                        .iter()
                        .map(|constructor| self.constructor_alternative(constructor))
                        .collect(),
                )
            };
            self.insert(
                name,
                Binding {
                    ty: value.ty(),
                    value,
                    inferred: false,
                    callable_declaration: true,
                },
            );
        }
        self.import_type_cast_exception(span)?;
        self.check(span)
    }
    fn type_name_span(&self, name: &str, span: Span) -> Span {
        let Some(text) = self.source.slice(span) else {
            return span;
        };
        let Some(byte) = text.find(name) else {
            return span;
        };
        let start = span.start + text[..byte].chars().count();
        let mut end = start + name.chars().count();
        let rest = &self.source.characters()[end..span.end];
        if rest.first() == Some(&'[') {
            let mut depth = 0;
            for ch in rest {
                end += 1;
                if *ch == '[' {
                    depth += 1;
                }
                if *ch == ']' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
        Span { start, end }
    }
    /// The formal parameters and lexical flag of a parameterized syntax declaration.
    fn syntax_template(&self, name: &str) -> Option<(Vec<SyntaxType>, bool)> {
        self.session
            .grammar_environment
            .definitions
            .iter()
            .filter_map(|(symbol, _)| SyntaxType::from_symbol(symbol).ok())
            .find_map(|symbol| match symbol {
                SyntaxType::Parameterized(base, parameters, lexical)
                    if base == name
                        && parameters
                            .iter()
                            .all(|parameter| matches!(parameter, SyntaxType::Parameter(_))) =>
                {
                    Some((parameters, lexical))
                }
                _ => None,
            })
    }
    fn check_type_visibility(&self, name: &str, span: Span) -> Result<(), ExecutionError> {
        if !name.contains("::")
            && self
                .session
                .visible_types
                .as_ref()
                .is_some_and(|names| !names.contains(name))
        {
            return Err(self.error(
                self.type_name_span(name, span),
                "UndeclaredType",
                format!("Type {name:?} is not declared."),
            ));
        }
        Ok(())
    }
    /// The element or separator type of a regular syntax type. SymbolFactory reads a
    /// parameterized sort there, as `{KeywordArgument[&T] ","}+` in lang::rascal::format::Rascal.
    /// A plain type annotation such as `#Box[Number]` stays a user type (UndeclaredType).
    fn resolve_symbol(&self, ty: &Type, span: Span) -> Result<Type, ExecutionError> {
        let Type::Applied(name, args) = ty else {
            return self.resolve_type(ty, span);
        };
        // The grammar environment keeps templates in its definitions only.
        let Some((parameters, lexical)) = self.syntax_template(name) else {
            return self.resolve_type(ty, span);
        };
        if args.len() != parameters.len() {
            return Err(self.error(
                span,
                "TypeArgumentMismatch",
                "The number of syntax arguments does not match the declaration.",
            ));
        }
        let arguments = args
            .iter()
            .map(|arg| match self.resolve_symbol(arg, span)? {
                Type::Syntax(symbol) => Ok(symbol.into_owned()),
                Type::Parameter(parameter, _) => Ok(SyntaxType::Parameter(parameter)),
                _ => Err(self.error(
                    span,
                    "UnexpectedType",
                    "A syntax argument requires a syntax type.",
                )),
            })
            .collect::<Result<Vec<_>, ExecutionError>>()?;
        Ok(Type::Syntax(
            SyntaxType::Parameterized(name.to_string(), arguments, lexical).into(),
        ))
    }
    /// The meaning of a name depends only on the type tables. The session keeps it.
    fn resolve_type_name(&self, name: Name, span: Span) -> Result<Type, ExecutionError> {
        if let Some(ty) = self.session.type_names.borrow().get(self.session, name) {
            return Ok(ty.clone());
        }
        let ty = self.search_type_name(&name, span)?;
        let mut names = self.session.type_names.borrow_mut();
        names.insert(self.session, name, ty.clone());
        Ok(ty)
    }
    fn search_type_name(&self, name: &Name, span: Span) -> Result<Type, ExecutionError> {
        self.check_type_visibility(name, span)?;
        let syntax = &self.session.grammar_environment.types;
        if syntax.contains_key(name.as_str()) {
            return Ok(Type::Syntax(SyntaxType::Sort(name.to_string()).into()));
        }
        Ok(
            if let Some(alias) = self.session.aliases.get(name.as_str()) {
                let defaults = alias
                    .parameters
                    .iter()
                    .filter_map(|p| {
                        if let Type::Parameter(n, b) = p {
                            Some((n.clone(), (**b).clone()))
                        } else {
                            None
                        }
                    })
                    .collect();
                crate::generics::substitute(&alias.ty, &defaults)
            } else if let Some(data) = self.session.datatypes.get(name.as_str()) {
                if data.parameters.is_empty() {
                    Type::Named(*name)
                } else {
                    Type::Applied(
                        *name,
                        data.parameters
                            .iter()
                            .map(|p| {
                                if let Type::Parameter(_, b) = p {
                                    (**b).clone()
                                } else {
                                    p.clone()
                                }
                            })
                            .collect(),
                    )
                }
            } else {
                return Err(self.error(
                    self.type_name_span(name, span),
                    "UndeclaredType",
                    format!("Type {name:?} is not declared."),
                ));
            },
        )
    }
    pub(super) fn resolve_type(&self, ty: &Type, span: Span) -> Result<Type, ExecutionError> {
        Ok(match ty {
            Type::Applied(name, args)
                if matches!(name.as_str(), "$character-class" | "$complemented-class") =>
            {
                let [Type::Named(text)] = args.as_slice() else {
                    unreachable!("The parser supplies the character class token.");
                };
                let ranges = crate::grammar_module::class_ranges(
                    text,
                    name == "$complemented-class",
                    || self.check(span),
                    |message| self.error(span, "UnsupportedSyntax", message),
                )?;
                Type::Syntax(SyntaxType::CharClass(ranges).into())
            }
            Type::Applied(name, _) if name == "$bag" => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Bag types have no interpreter implementation.",
                ));
            }
            // Type.Variable.typeOf preserves the parameter in declarations and patterns.
            Type::Parameter(name, bound) => {
                Type::Parameter(name.clone(), Shared::from(self.resolve_type(bound, span)?))
            }
            Type::Named(name) => self.resolve_type_name(*name, span)?,
            Type::Applied(name, args) if name == "$syntax-alt" => {
                let mut alternatives = Vec::new();
                for arg in args {
                    let Type::Syntax(symbol) = self.resolve_type(arg, span)? else {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "A syntax alternative requires syntax types.",
                        ));
                    };
                    match symbol.into_owned() {
                        SyntaxType::Alternative(nested) => alternatives.extend(nested),
                        symbol => alternatives.push(symbol),
                    }
                }
                alternatives.sort();
                alternatives.dedup();
                Type::Syntax(SyntaxType::Alternative(alternatives).into())
            }
            Type::Applied(name, args)
                if ["$syntax*", "$syntax+", "$syntax?"].contains(&name.as_str())
                    && args.len() == 1 =>
            {
                let Some(inner) = regular_syntax_symbol(self.resolve_symbol(&args[0], span)?)
                else {
                    return Err(self.error(
                        span,
                        "UnexpectedType",
                        "A regular syntax type requires a syntax element type.",
                    ));
                };
                Type::Syntax(if name == "$syntax?" {
                    crate::grammar_values::SyntaxType::Optional(Box::new(inner)).into()
                } else {
                    // Type.Symbol uses a placeholder layout for ordinary type annotations.
                    crate::grammar_values::SyntaxType::Separated(
                        Box::new(inner),
                        vec![crate::grammar_values::SyntaxType::Layouts(
                            "LAYOUTNAME".into(),
                        )],
                        name == "$syntax+",
                    )
                    .into()
                })
            }
            Type::Applied(name, args)
                if matches!(name.as_str(), "$syntax-seps*" | "$syntax-seps+")
                    && args.len() == 2 =>
            {
                let (Some(inner), Some(separator)) = (
                    regular_syntax_symbol(self.resolve_symbol(&args[0], span)?),
                    regular_syntax_symbol(self.resolve_symbol(&args[1], span)?),
                ) else {
                    return Err(self.error(
                        span,
                        "UnexpectedType",
                        "A separated syntax type requires syntax element and separator types.",
                    ));
                };
                let layout = SyntaxType::Layouts("LAYOUTNAME".into());
                Type::Syntax(
                    SyntaxType::Separated(
                        Box::new(inner),
                        vec![layout.clone(), separator, layout],
                        name == "$syntax-seps+",
                    )
                    .into(),
                )
            }
            Type::Applied(name, args) if name == "start" && args.len() == 1 => {
                let Type::Syntax(symbol) = self.resolve_type(&args[0], span)? else {
                    return Err(self.error(
                        span,
                        "UnexpectedType",
                        "A start type requires a syntax type.",
                    ));
                };
                Type::Syntax(
                    crate::grammar_values::SyntaxType::Start(Box::new(symbol.into_owned())).into(),
                )
            }
            Type::Applied(name, args) if name == "type" => {
                if args.len() != 1 {
                    return Err(self.error(
                        span,
                        "TypeArgumentMismatch",
                        "A reified type requires one type argument.",
                    ));
                }
                Type::Applied(*name, vec![self.resolve_type(&args[0], span)?].into())
            }
            Type::Applied(name, args) => {
                self.check_type_visibility(name, span)?;
                let args = args
                    .iter()
                    .map(|t| self.resolve_type(t, span))
                    .collect::<Result<Vec<_>, _>>()?;
                let parameters = if let Some(a) = self.session.aliases.get(name.as_str()) {
                    &a.parameters
                } else if let Some(d) = self.session.datatypes.get(name.as_str()) {
                    &d.parameters
                } else {
                    return Err(self.error(
                        self.type_name_span(name, span),
                        "UndeclaredType",
                        format!("Type {name:?} is not declared."),
                    ));
                };
                if args.len() != parameters.len() {
                    return Err(self.error(
                        span,
                        "TypeArgumentMismatch",
                        "The number of type arguments does not match the declaration.",
                    ));
                }
                let mut binding = crate::VecMap::new();
                for (p, a) in parameters.iter().zip(&args) {
                    if !crate::generics::match_type(p, a, &mut binding) {
                        return Err(self.error(
                            span,
                            "UnexpectedType",
                            "The type argument exceeds its declared bound.",
                        ));
                    }
                }
                if let Some(a) = self.session.aliases.get(name.as_str()) {
                    crate::generics::substitute(&a.ty, &binding)
                } else {
                    Type::Applied(*name, args.into())
                }
            }
            Type::Label(t, n) => Type::Label(Shared::from(self.resolve_type(t, span)?), *n),
            Type::List(t) => Type::List(Shared::from(self.resolve_type(t, span)?)),
            Type::Set(t) => Type::Set(Shared::from(self.resolve_type(t, span)?)),
            Type::Map(k, v) => Type::Map(
                Shared::from(self.resolve_type(k, span)?),
                Shared::from(self.resolve_type(v, span)?),
            ),
            Type::Tuple(ts) => crate::reification::tuple_type(
                ts.iter()
                    .map(|t| self.resolve_type(t, span))
                    .collect::<Result<_, _>>()?,
            ),
            Type::Function(r, ps) => {
                let result = self.resolve_type(r, span)?;
                let parameters = ps
                    .iter()
                    .map(|t| self.resolve_type(t, span))
                    .collect::<Result<_, _>>()?;
                // FunctionType.java returns the bottom type of the argument tuple.
                match crate::reification::tuple_type(parameters) {
                    Type::Tuple(fields) => Type::Function(Shared::from(result), fields),
                    bottom => bottom,
                }
            }
            Type::Overloaded(ts) => Type::Overloaded(
                ts.iter()
                    .map(|t| self.resolve_type(t, span))
                    .collect::<Result<Vec<_>, _>>()?
                    .into(),
            ),
            _ => ty.clone(),
        })
    }
    pub(super) fn declare_alias(
        &mut self,
        name: String,
        parameters: Vec<Type>,
        ty: Type,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if self.session.aliases.contains_key(name.as_str())
            || self.session.datatypes.contains_key(&name)
        {
            return Err(self.error(
                span,
                "RedeclaredType",
                "This type name is already declared.",
            ));
        }
        let parameters = parameters
            .iter()
            .map(|p| self.resolve_type(p, span))
            .collect::<Result<Vec<_>, _>>()?;
        let ty = self.resolve_type(&ty, span)?;
        if let Some(visible) = &mut self.session.visible_types {
            visible.insert((&name).into());
        }
        self.session
            .aliases
            .insert(name.into(), Alias { parameters, ty }.into());
        Ok(TypedValue::plain(Value::Void))
    }
    pub(super) fn declare_data(
        &mut self,
        name: String,
        parameters: Vec<Type>,
        common: Vec<KeywordParameter>,
        constructors: Vec<(String, Vec<ConstructorField>)>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let Some(visible) = &mut self.session.visible_types {
            visible.insert((&name).into());
        }
        if self.session.aliases.contains_key(name.as_str()) {
            return Err(self.error(span, "RedeclaredType", "An alias already has this name."));
        }
        let parameters = parameters
            .iter()
            .map(|p| self.resolve_type(p, span))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(existing) = self.session.datatypes.get(&name) {
            let normalized = existing
                .parameters
                .iter()
                .map(|p| self.resolve_type(p, span))
                .collect::<Result<Vec<_>, _>>()?;
            self.session.datatypes.get_mut(&name).unwrap().parameters = normalized;
        }
        let data = self
            .session
            .datatypes
            .entry(name.clone())
            .or_insert_with(|| {
                Datatype {
                    native_origin: None,
                    order: Vec::new(),
                    overloads: BTreeMap::new(),
                    common_keywords: Vec::new(),
                    reification_incomplete: false,
                    parameters: parameters.clone(),
                    constructors: BTreeMap::new(),
                }
                .into()
            });
        if data.parameters != parameters {
            return Err(self.error(
                span,
                "RedeclaredType",
                "The datatype parameters do not match its previous declaration.",
            ));
        }
        let common = common
            .into_iter()
            .map(|mut keyword| {
                keyword.ty = self.resolve_type(&keyword.ty, keyword.span)?;
                Ok(keyword)
            })
            .collect::<Result<Vec<_>, ExecutionError>>()?;
        self.session
            .datatypes
            .get_mut(&name)
            .unwrap()
            .merge_common_keywords(&common);
        if !common.is_empty() {
            let defaults = common
                .iter()
                .cloned()
                .map(|parameter| crate::scopes::ScopedKeyword {
                    parameter,
                    source: self.source.clone(),
                })
                .collect();
            self.session
                .scopes
                .get_mut(self.scope)
                .add_datatype_defaults(name.clone(), defaults);
        }
        for (constructor, fields) in constructors {
            let mut positional = Vec::new();
            let mut keywords = common.clone();
            for f in fields {
                let ty = self.resolve_type(&f.ty, f.span)?;
                if let Some(default) = f.default {
                    keywords.push(KeywordParameter {
                        ty,
                        name: f.name.into(),
                        default,
                        span: f.span,
                    });
                } else {
                    // TypeDeclarationEvaluator labels an unnamed field by its position.
                    let name = if f.name.is_empty() {
                        format!("arg{}", positional.len())
                    } else {
                        f.name
                    };
                    positional.push((ty, name));
                }
            }
            for (ty, _) in &positional {
                self.validate_type(ty, span)?;
            }
            let (common, local) = keywords.split_at_mut(common.len());
            // The JVM keeps constructor keywords and datatype keywords in separate maps.
            for group in [&mut *common, &mut *local] {
                let mut names = BTreeSet::new();
                for k in group {
                    k.ty = self.resolve_type(&k.ty, k.span)?;
                    if !names.insert(k.name) {
                        return Err(self.error(
                            k.span,
                            "RedeclaredField",
                            "A constructor field is declared twice.",
                        ));
                    }
                }
            }
            let common_keyword_count = common.len();
            let datatype = &self.session.datatypes[&name];
            if let Some(old) = datatype.variants(&constructor).find(|fields| {
                crate::fields::same_constructor_signature(&fields.positional, &positional)
            }) {
                if old.positional == positional && old.keywords.len() == keywords.len() {
                    continue;
                }
                return Err(self.error(
                    span,
                    "UnsupportedOverloading",
                    "Constructor declarations with identical parameter types conflict.",
                ));
            }
            // TypeStore.checkOverloading rejects distinct comparable field tuples.
            if datatype.variants(&constructor).any(|old| {
                let pair = |a: &[(Type, String)], b: &[(Type, String)]| {
                    a.len() == b.len()
                        && a.iter()
                            .zip(b)
                            .all(|((left, _), (right, _))| left.is_subtype_of(right))
                };
                pair(&old.positional, &positional) || pair(&positional, &old.positional)
            }) {
                return Err(self.error(
                    span,
                    "RedeclaredType",
                    format!("Constructor {constructor:?} has comparable parameter types."),
                ));
            }
            let scope = self.session.scopes.get(self.scope);
            let shadowed = scope
                .bindings
                .get(constructor.as_str().into())
                .is_some_and(|binding| !binding.callable_declaration);
            let old = if shadowed {
                scope
                    .shadowed_constructors
                    .get(&constructor.as_str().into())
            } else {
                scope.bindings.get(constructor.as_str().into())
            };
            let mut alternatives = match old {
                Some(binding) if binding.callable_declaration => match &binding.value {
                    Value::Constructor(old) => {
                        vec![self.constructor_alternative(old)]
                    }
                    Value::Function(old) => old.to_vec(),
                    _ => {
                        return Err(self.error(
                            span,
                            "UnsupportedOverloading",
                            "This constructor name is already in use.",
                        ));
                    }
                },
                Some(_) => {
                    return Err(self.error(
                        span,
                        "UnsupportedOverloading",
                        "This constructor name is already in use.",
                    ));
                }
                None => Vec::new(),
            };
            let declaration = Arc::new(Constructor {
                declaration_only: false,
                datatype: name.as_str().into(),
                name: constructor.as_str().into(),
                type_parameters: parameters.clone(),
                fields: positional.clone(),
                keywords: keywords.clone(),
                common_keywords: common_keyword_count,
                environment: {
                    self.session.scopes.capture();
                    self.scope
                },
                source: self.source.clone(),
            });
            let data = self.session.datatypes.get_mut(&name).unwrap();
            let fields: Shared<ConstructorFields> = ConstructorFields {
                common_keywords: common_keyword_count,
                positional,
                keywords,
            }
            .into();
            match data.constructors.entry(constructor.clone()) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(fields);
                    data.order.push(constructor.clone());
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    data.overloads
                        .entry(constructor.clone())
                        .or_default()
                        .push(fields);
                }
            }
            let value = if alternatives.is_empty() {
                Value::Constructor(declaration)
            } else {
                alternatives.push(self.constructor_alternative(&declaration));
                Value::Function(alternatives.into())
            };
            let binding = Binding {
                ty: value.ty(),
                value,
                inferred: false,
                callable_declaration: true,
            };
            if shadowed {
                self.session
                    .scopes
                    .get_mut(self.scope)
                    .shadowed_constructors
                    .insert(constructor.into(), binding);
            } else {
                self.insert(constructor, binding);
            }
        }
        Ok(TypedValue::plain(Value::Void))
    }
    pub(super) fn construct(
        &mut self,
        c: Arc<Constructor>,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if args.len() != c.fields.len() {
            return Err(self.error(
                span,
                "CallFailed",
                format!(
                    "Constructor {} requires {} arguments, but received {}.",
                    c.name,
                    c.fields.len(),
                    args.len()
                ),
            ));
        }
        let mut bindings = crate::VecMap::new();
        for ((ty, _), value) in c.fields.iter().zip(&args) {
            // The type of a large value is expensive. The value gives the same answer.
            if crate::types::is_first_order(ty) && value.value.matches(ty) {
                continue;
            }
            if !crate::generics::match_type(ty, &value.value.ty(), &mut bindings) {
                return Err(self.error(
                    span,
                    "CallFailed",
                    format!(
                        "Constructor {} expects {}, but the argument has type {}.",
                        c.name,
                        ty.name(),
                        value.value.ty().name()
                    ),
                ));
            }
        }
        for (name, value) in &keywords {
            let Some(p) =
                crate::fields::keyword(&c.datatype, &c.keywords, name, &self.session.datatypes)
            else {
                continue;
            };
            // Expression.CallOrTree checks static keyword types before the call.
            // ConstructorFunction.call infers ADT parameters from positional fields only.
            if !value.ty.is_subtype_of(&p.ty) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    format!(
                        "Keyword {name:?} expects {}, but received {}.",
                        p.ty.name(),
                        value.ty.name()
                    ),
                ));
            }
        }
        if c.declaration_only {
            use num_traits::ToPrimitive;
            if matches!(c.name.as_str(), "char" | "cycle") {
                let index = if c.name == "char" { 0 } else { 1 };
                if let Value::Integer(n) = &args[index].value {
                    if n.to_i32().is_none() {
                        return Err(self.error(
                            span,
                            "UnsupportedOperation",
                            "The tree integer is outside the JVM integer range.",
                        ));
                    }
                }
            }
            if c.name == "amb" {
                if let Value::Set(alternatives) = &args[0].value {
                    if alternatives.len() == 1 {
                        let mut value = alternatives[0].clone();
                        if let Value::Data {
                            keywords: existing, ..
                        } = &mut value
                        {
                            for (name, keyword) in keywords {
                                existing.insert(name, keyword.value);
                            }
                        }
                        return Ok(TypedValue {
                            ty: Type::Named("Tree".into()),
                            value,
                        });
                    }
                }
            }
        }
        let arguments = c
            .type_parameters
            .iter()
            .map(|p| {
                if let Type::Parameter(n, _) = p {
                    bindings.get(n).cloned().unwrap_or(Type::Void)
                } else {
                    p.clone()
                }
            })
            .collect::<Vec<_>>();
        let ty = if arguments.is_empty() {
            Type::Named(c.datatype)
        } else {
            Type::Applied(c.datatype, arguments.clone().into())
        };
        let char_tree = c.declaration_only && c.name == "char";
        let value = Value::Data {
            datatype: c.datatype,
            constructor: c.name,
            arguments: arguments.into(),
            fields: args.into_iter().map(|a| a.value).collect(),
            keywords: keywords.map(|v| v.value).into(),
            declaration: Some(c),
        };
        Ok(TypedValue {
            ty: if char_tree { value.ty() } else { ty },
            value,
        })
    }
    pub(super) fn data_field_type(&self, datatype: &str, arguments: &[Type], ty: &Type) -> Type {
        let bindings = self
            .session
            .datatypes
            .get(datatype)
            .into_iter()
            .flat_map(|d| &d.parameters)
            .zip(arguments)
            .filter_map(|(p, a)| {
                if let Type::Parameter(n, _) = p {
                    Some((n.clone(), a.clone()))
                } else {
                    None
                }
            })
            .collect();
        crate::generics::substitute(ty, &bindings)
    }
    pub(super) fn keyword_default(
        &mut self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let Some(value) = self.constant_default(&value.value, name) {
            self.check_stack(span)?;
            return Ok(value);
        }
        if let Value::Data {
            datatype,
            arguments,
            keywords,
            ..
        } = &value.value
        {
            if let Some((scope, defaults)) =
                self.datatype_default_scope(datatype, name, keywords, span)?
            {
                let bindings = self
                    .session
                    .datatypes
                    .get(datatype.as_str())
                    .into_iter()
                    .flat_map(|schema| &schema.parameters)
                    .zip(arguments.iter())
                    .filter_map(|(parameter, argument)| {
                        if let Type::Parameter(name, _) = parameter {
                            Some((name.clone(), argument.clone()))
                        } else {
                            None
                        }
                    })
                    .collect();
                return self
                    .evaluate_datatype_default(scope, &defaults, bindings, keywords, name, span);
            }
        }
        // The parser builds Tree values directly, without a constructor declaration.
        // Their ParseTree defaults are constant and remain available on bare trees.
        if let Value::Data {
            datatype,
            constructor,
            fields,
            declaration: None,
            ..
        } = &value.value
        {
            if datatype == "Tree" && matches!(name, "src" | "parseError") {
                let default = self
                    .session
                    .datatypes
                    .get(datatype.as_str())
                    .and_then(|schema| schema.fields(constructor, fields.len()))
                    .and_then(|fields| fields.keywords.iter().find(|field| field.name == name))
                    .map(|field| field.default.clone());
                if let Some(default) = default {
                    return self.expr(&default);
                }
            }
        }
        let missing = || {
            self.error(
                span,
                "UndeclaredField",
                format!("Field {name:?} is not available."),
            )
        };
        let Value::Data {
            datatype,
            constructor,
            arguments,
            fields,
            keywords,
            declaration,
        } = &value.value
        else {
            return Err(missing());
        };
        // A value from readTextValueString has no declaration when the reading module does not
        // see the constructor, as in salix::util::SaveLoad. ConstructorResult computes a default
        // from the constructor type in the accessing environment, so use the visible declaration.
        let c = match declaration {
            Some(c) => c.clone(),
            None => match self.qualified_constructor(datatype, constructor, span) {
                Ok(Some(TypedValue {
                    value: Value::Constructor(c),
                    ..
                })) if c.fields.len() == fields.len() => c,
                _ => return Err(missing()),
            },
        };
        let c = &c;
        self.check_stack(span)?;
        let c = c.clone();
        let environment = self.environment_for_scope(c.environment);
        let saved_environment = environment.map(|x| self.session.replace_environment(x));
        let old_scope = self.scope;
        let mark = self.session.scopes.captures.get();
        let default_scope = self.session.scopes.allocate(c.environment);
        self.scope = default_scope;
        let old_source = std::mem::replace(&mut self.source, c.source.clone());
        let mut bindings = crate::VecMap::new();
        for (p, a) in c.type_parameters.iter().zip(arguments.iter()) {
            if let Type::Parameter(n, _) = p {
                bindings.insert(n.clone(), a.clone());
            }
        }
        let old_types = std::mem::replace(&mut self.type_bindings, bindings);
        let old_dynamic_types = std::mem::take(&mut self.dynamic_type_bindings);
        self.depth += 1;
        let result = (|| {
            for ((ty, n), v) in c.fields.iter().zip(fields) {
                let ty = self.resolve_type(ty, span)?;
                self.insert(
                    n.clone(),
                    Binding {
                        ty,
                        value: v.clone(),
                        inferred: false,
                        callable_declaration: false,
                    },
                );
            }
            for p in &c.keywords {
                let ty = self.resolve_type(&p.ty, p.span)?;
                let value = match keywords.get(&p.name) {
                    Some(value) => value.clone(),
                    None => self.expr(&p.default)?.value,
                };
                if !value.matches(&ty) {
                    return Err(self.error(
                        p.span,
                        "UnexpectedType",
                        format!("Keyword {:?} requires {}.", p.name, ty.name()),
                    ));
                }
                if p.name == name {
                    return Ok(TypedValue { value, ty });
                }
                self.insert(
                    p.name,
                    Binding {
                        ty,
                        value,
                        inferred: false,
                        callable_declaration: false,
                    },
                );
            }
            Err(self.error(
                span,
                "UndeclaredField",
                format!("Field {name:?} is not declared."),
            ))
        })();
        self.depth -= 1;
        self.session.scopes.release(default_scope, mark);
        self.scope = old_scope;
        self.source = old_source;
        self.type_bindings = old_types;
        self.dynamic_type_bindings = old_dynamic_types;
        if let Some(x) = saved_environment {
            self.session.replace_environment(x);
        }
        result
    }

    /// The default value of a keyword parameter, if it and the parameters before it have
    /// constant defaults. None: `keyword_default` finds the value or the error.
    fn constant_default(&mut self, value: &Value, name: &str) -> Option<TypedValue> {
        let Value::Data {
            keywords,
            declaration: Some(constructor),
            ..
        } = value
        else {
            return None;
        };
        let caller = self.module_scope().filter(|_| !self.repl_scope())?;
        let scopes = &self.session.scopes;
        let key = (caller, Arc::as_ptr(constructor).addr());
        let declarations = scopes.declarations();
        let known = |e: &Self| {
            let mut resolved = e.session.scopes.resolved.borrow_mut();
            let defaults = resolved.current(declarations).defaults.get(&key)?;
            Some(defaults.keywords.clone())
        };
        let defaults = known(self).or_else(|| {
            let defaults = self.constant_defaults(constructor, caller);
            let keywords = defaults.keywords.clone();
            let known = &mut self.session.scopes.resolved.get_mut().defaults;
            if known.len() == CONSTRUCTORS {
                known.clear();
            }
            known.insert(key, defaults);
            Some(keywords)
        })?;
        let mut last = None;
        for (parameter, (ty, default, end)) in constructor.keywords.iter().zip(&*defaults) {
            let value = keywords.get(&parameter.name);
            if value.is_some_and(|value| !value.matches(ty)) {
                return None;
            }
            if value.is_none() {
                last = Some(*end);
            }
            if parameter.name == name {
                // The evaluation of a default also sets the current span.
                self.current_span = last.unwrap_or(self.current_span);
                let value = value.unwrap_or(default).clone();
                return Some(TypedValue {
                    value,
                    ty: ty.clone(),
                });
            }
        }
        None
    }
    fn constant_defaults(
        &mut self,
        constructor: &Arc<Constructor>,
        caller: usize,
    ) -> ConstantDefaults {
        let environment = self.environment_for_scope(constructor.environment);
        let scope = self.session.scopes.get(caller);
        let mut visible = std::iter::once(&caller).chain(scope.imports.values());
        // A module can also declare defaults for the complete datatype.
        let shared = visible.any(|id| {
            let defaults = &self.session.scopes.get(*id).datatype_defaults;
            defaults.contains_key(constructor.datatype.as_str())
        });
        let saved_environment = environment.map(|x| self.session.replace_environment(x));
        let old_scope = std::mem::replace(&mut self.scope, constructor.environment);
        let old_source = std::mem::replace(&mut self.source, constructor.source.clone());
        let old_span = self.current_span;
        let mut keywords = Vec::new();
        let typed = |(ty, _): &(Type, String)| self.resolve_type(ty, old_span).is_ok();
        if !shared && constructor.fields.iter().all(typed) {
            for parameter in &constructor.keywords {
                if !is_constant(&parameter.default) {
                    break;
                }
                let Ok(ty) = self.resolve_type(&parameter.ty, parameter.span) else {
                    break;
                };
                match self.expr(&parameter.default) {
                    Ok(default) if default.value.matches(&ty) => {
                        keywords.push((ty, default.value, self.current_span));
                    }
                    _ => break,
                }
            }
        }
        self.current_span = old_span;
        self.source = old_source;
        self.scope = old_scope;
        if let Some(x) = saved_environment {
            self.session.replace_environment(x);
        }
        ConstantDefaults {
            _constructor: Arc::downgrade(constructor),
            keywords: keywords.into(),
        }
    }

    fn datatype_default_scope(
        &self,
        datatype: &str,
        name: &str,
        keywords: &crate::VecMap<Value>,
        span: Span,
    ) -> Result<Option<(usize, Vec<crate::scopes::ScopedKeyword>)>, ExecutionError> {
        let repl = self.repl_scope();
        let scope = if repl {
            0
        } else {
            self.module_scope().unwrap_or(self.scope)
        };
        let caller = self.session.scopes.get(scope);
        let mut scopes = Vec::new();
        let visible = std::iter::once(scope).chain(caller.imports.values().copied());
        for id in visible.chain(caller.parent.filter(|_| repl)) {
            if let Some(fields) = self.session.scopes.get(id).datatype_defaults.get(datatype) {
                scopes.push((id, fields));
            }
        }
        scopes.sort_by_key(|(id, _)| *id);
        scopes.dedup_by_key(|(id, _)| *id);
        let mut default: Option<(usize, &[crate::scopes::ScopedKeyword])> = None;
        for (id, fields) in scopes {
            if fields.iter().any(|field| field.parameter.name == name) {
                if let Some((previous_scope, previous_fields)) = default {
                    if !self.equivalent_datatype_defaults(
                        previous_scope,
                        previous_fields,
                        id,
                        fields,
                        name,
                        keywords,
                    ) {
                        return Err(self.error(span, "UnsupportedOperation",
                            format!("More than one visible module declares a default for {datatype}.{name}.")));
                    }
                    continue;
                }
                default = Some((id, fields));
            }
        }
        Ok(default.map(|(scope, defaults)| (scope, defaults.to_vec())))
    }

    // Inherited copies can share a default if every initializer through that
    // field has the same value in both scopes.
    fn equivalent_datatype_defaults(
        &self,
        first: usize,
        first_fields: &[crate::scopes::ScopedKeyword],
        second: usize,
        second_fields: &[crate::scopes::ScopedKeyword],
        name: &str,
        keywords: &crate::VecMap<Value>,
    ) -> bool {
        for (first_field, second_field) in first_fields.iter().zip(second_fields) {
            let parameter = &first_field.parameter;
            let other = &second_field.parameter;
            if parameter.name != other.name || parameter.ty != other.ty {
                return false;
            }
            if keywords.contains_key(&parameter.name) && parameter.name != name {
                continue;
            }
            if !Arc::ptr_eq(&first_field.source, &second_field.source)
                || parameter.span != other.span
            {
                return false;
            }
            match &parameter.default.kind {
                ExprKind::Boolean(_)
                | ExprKind::Integer(_)
                | ExprKind::Real(_)
                | ExprKind::String(_) => {}
                ExprKind::List(items) | ExprKind::Set(items) if items.is_empty() => {}
                ExprKind::Map(items) if items.is_empty() => {}
                ExprKind::Call(callee, args) if args.is_empty() => {
                    let ExprKind::Name(constructor) = &callee.kind else {
                        return false;
                    };
                    let same_constructor = self
                        .constant_constructor(first, constructor)
                        .zip(self.constant_constructor(second, constructor))
                        .is_some_and(|(a, b)| {
                            a.datatype == b.datatype && a.source.name() == b.source.name()
                        });
                    let same_accessor = || {
                        self.default_accessor_value(first, constructor)
                            .zip(self.default_accessor_value(second, constructor))
                            .is_some_and(|(a, b)| a.equal(b).unwrap_or(false))
                    };
                    if !same_constructor && !same_accessor() {
                        return false;
                    }
                }
                _ => return false,
            }
            if parameter.name == name {
                return true;
            }
        }
        false
    }

    fn constant_constructor(&self, scope: usize, name: &str) -> Option<&crate::value::Constructor> {
        let scope = self.session.scopes.get(scope);
        let Value::Constructor(constructor) = &scope.bindings.get(name.into())?.value else {
            return None;
        };
        let constant = |candidate: &crate::value::Constructor| {
            candidate.fields.is_empty()
                && candidate.keywords.is_empty()
                && candidate.type_parameters.is_empty()
                && candidate.datatype == constructor.datatype
                && candidate.source.name() == constructor.source.name()
        };
        if !constant(constructor)
            || scope.imports.values().any(|id| {
                self.session.scopes.get(*id).exported_binding(name.into()).is_some_and(|binding| {
                    !matches!(&binding.value, Value::Constructor(other) if constant(other))
                })
            })
        {
            return None;
        }
        Some(constructor)
    }

    // A nullary accessor can read a global without changing it.
    fn default_accessor_value(&self, id: usize, name: &str) -> Option<&Value> {
        let scope = self.session.scopes.get(id);
        let candidates = scope.bindings.get(name.into()).into_iter().chain(
            scope
                .imports
                .values()
                .filter_map(|id| self.session.scopes.get(*id).exported_binding(name.into())),
        );
        let mut constant: Option<&Value> = None;
        for binding in candidates {
            let Value::Function(functions) = &binding.value else {
                return None;
            };
            if !binding.callable_declaration {
                return None;
            }
            for function in functions {
                if !function.parameters.is_empty()
                    || !function.keywords.is_empty()
                    || !function.guard.is_empty()
                    || function.memo.is_some()
                {
                    return None;
                }
                let FunctionBody::Expression(expr) = &function.body else {
                    return None;
                };
                let ExprKind::Name(variable) = &expr.kind else {
                    return None;
                };
                if variable.contains("::") {
                    return None;
                }
                let value = &self
                    .session
                    .scopes
                    .lookup(function.environment, *variable, true)?
                    .value;
                if !matches!(
                    value,
                    Value::String(_) | Value::Integer(_) | Value::Boolean(_)
                ) || constant.is_some_and(|other| !other.equal(value).unwrap_or(false))
                {
                    return None;
                }
                constant = Some(value);
            }
        }
        constant
    }

    fn evaluate_datatype_default(
        &mut self,
        scope: usize,
        defaults: &[crate::scopes::ScopedKeyword],
        bindings: crate::VecMap<Type>,
        keywords: &crate::VecMap<Value>,
        name: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        self.check_stack(span)?;
        let environment = self.environment_for_scope(scope);
        let saved_environment = environment.map(|x| self.session.replace_environment(x));
        let old_scope = self.scope;
        let old_source = self.source.clone();
        let old_types = std::mem::replace(&mut self.type_bindings, bindings);
        let old_dynamic_types = std::mem::take(&mut self.dynamic_type_bindings);
        let mark = self.session.scopes.captures.get();
        let default_scope = self.session.scopes.allocate(scope);
        self.scope = default_scope;
        self.depth += 1;
        let result = (|| {
            for field in defaults {
                let p = &field.parameter;
                self.source = field.source.clone();
                self.check(p.span)?;
                let ty = self.resolve_type(&p.ty, p.span)?;
                let value = match keywords.get(&p.name) {
                    Some(value) => value.clone(),
                    None => self.expr(&p.default)?.value,
                };
                if !value.matches(&ty) {
                    return Err(self.error(
                        p.span,
                        "UnexpectedType",
                        format!("Keyword {:?} requires {}.", p.name, ty.name()),
                    ));
                }
                if p.name == name {
                    return Ok(TypedValue { value, ty });
                }
                self.insert(
                    p.name,
                    Binding {
                        ty,
                        value,
                        inferred: false,
                        callable_declaration: false,
                    },
                );
            }
            unreachable!("The selected module declares this default.")
        })();
        self.depth -= 1;
        self.session.scopes.release(default_scope, mark);
        self.scope = old_scope;
        self.source = old_source;
        self.type_bindings = old_types;
        self.dynamic_type_bindings = old_dynamic_types;
        if let Some(x) = saved_environment {
            self.session.replace_environment(x);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_default_for_the_datatype_removes_the_known_defaults() {
        let mut session = Session::new();
        let module = crate::ModuleSource {
            source: "workspace:///M.rsc".into(),
            code:
                "module M\ndata D = d(int a = 1);\nint read(D x) = x.a;\nint again() = read(d());"
                    .into(),
        };
        let modules = std::slice::from_ref(&module);
        let call = |session: &mut Session| {
            let code = "again();";
            session
                .evaluate_workspace_with_interrupt("r", code, &module.source, modules, &|| false)
                .result
                .value
        };
        assert_eq!(call(&mut session).as_deref(), Some("1"));
        let is_module = |id: &usize| session.scopes.get(*id).module_name.is_some();
        let id = (1..).find(is_module).unwrap();
        let binding = session.scopes.get(id).bindings.get("d".into()).unwrap();
        let Value::Constructor(constructor) = &binding.value else {
            unreachable!()
        };
        let mut parameter = constructor.keywords[0].clone();
        parameter.default.kind = ExprKind::Integer("7".into());
        let source = constructor.source.clone();
        let constructor = constructor.clone();
        let defaults = vec![crate::scopes::ScopedKeyword { parameter, source }];
        // The end of a command removes the entries. In a command, the counter does it.
        let known = ConstantDefaults {
            _constructor: Arc::downgrade(&constructor),
            keywords: Arc::new([]),
        };
        let before = session.scopes.declarations();
        let resolved = session.scopes.resolved.get_mut();
        resolved.current(before).defaults.insert((id, 0), known);
        let scope = session.scopes.get_mut(id);
        scope.add_datatype_defaults("D".into(), defaults);
        let after = session.scopes.declarations();
        let resolved = session.scopes.resolved.get_mut();
        assert!(resolved.current(after).defaults.is_empty());
        assert_eq!(call(&mut session).as_deref(), Some("7"));
    }
}
