use std::sync::Arc;

use crate::command::{KeywordParameter, Type};
use crate::grammar_values::SyntaxType;
use crate::session::{ComposedFunction, Function, FunctionCandidate};
use crate::shared::Shared;
use crate::Source;

#[derive(Clone, Debug)]
pub(crate) struct ParserValue {
    pub reified: Value,
    pub options: crate::grammar_values::ParseOptions,
}

#[derive(Clone, Debug)]
pub(crate) struct Constructor {
    pub datatype: crate::name::Name,
    pub declaration_only: bool,
    pub name: crate::name::Name,
    pub type_parameters: Vec<Type>,
    pub fields: Vec<(Type, String)>,
    pub keywords: Vec<KeywordParameter>,
    pub common_keywords: usize,
    pub environment: usize,
    pub source: Arc<Source>,
}

fn datatype_type(name: crate::name::Name, arguments: &[Type]) -> Type {
    if arguments.is_empty() {
        Type::Named(name)
    } else {
        Type::Applied(name, arguments.to_vec().into())
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Value {
    Integer(crate::integer::Integer),
    Rational(Box<crate::rational::Rational>),
    Real(Box<crate::decimal::Decimal>),
    DateTime(Box<crate::datetime::DateTimeValue>),
    Location(Shared<crate::location::SourceLocationValue>),
    Boolean(bool),
    String(String),
    List(Shared<crate::entries::Elements>),
    Set(Shared<crate::entries::Elements>),
    Map(Shared<crate::entries::Entries>),
    Tuple(Shared<crate::entries::Elements>),
    Node {
        name: String,
        children: Shared<crate::entries::Elements>,
        keywords: crate::keywords::Keywords,
    },
    Data {
        datatype: crate::name::Name,
        constructor: crate::name::Name,
        fields: Shared<crate::entries::Elements>,
        arguments: TypeArguments,
        keywords: crate::keywords::Keywords,
        declaration: Option<Arc<Constructor>>,
    },
    Function(Shared<Vec<FunctionCandidate>>),
    Composed(Arc<ComposedFunction>),
    Builtin(String),
    Constructor(Arc<Constructor>),
    Parser(Arc<ParserValue>),
    Uninitialized,
    Void,
}

/// The type arguments of a datatype. Most datatypes have none, and then this costs
/// one empty pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TypeArguments(Option<Shared<Vec<Type>>>);

static NO_ARGUMENTS: Vec<Type> = Vec::new();

impl std::ops::Deref for TypeArguments {
    type Target = Vec<Type>;
    fn deref(&self) -> &Vec<Type> {
        self.0.as_deref().unwrap_or(&NO_ARGUMENTS)
    }
}
impl std::ops::DerefMut for TypeArguments {
    fn deref_mut(&mut self) -> &mut Vec<Type> {
        self.0.get_or_insert_with(Default::default)
    }
}
impl From<Vec<Type>> for TypeArguments {
    fn from(arguments: Vec<Type>) -> Self {
        Self((!arguments.is_empty()).then(|| arguments.into()))
    }
}

impl Value {
    pub fn matches(&self, ty: &Type) -> bool {
        // Type::Void is bottom. A missing value must still fail a value check.
        // Retain recursive checks so nested missing values do not match by type.
        match (self, ty.unlabel()) {
            (Self::Void, Type::Void) => true,
            (Self::Void | Self::Uninitialized, _) => false,
            (_, Type::Value) => true,
            (Self::Location(_), Type::Loc) => true,
            (Self::DateTime(_), Type::DateTime) => true,
            (Self::Real(_), Type::Real | Type::Num)
            | (Self::Rational(_), Type::Rat | Type::Num)
            | (Self::Integer(_), Type::Int | Type::Num)
            | (Self::Boolean(_), Type::Bool)
            | (Self::String(_), Type::Str) => true,
            (Self::List(xs), ty @ Type::List(_)) | (Self::Set(xs), ty @ Type::Set(_)) => {
                xs.matches(ty)
            }
            (Self::Map(xs), ty @ Type::Map(..)) => xs.matches(ty),
            (Self::Tuple(xs), Type::Tuple(ts)) => {
                xs.len() == ts.len() && xs.iter().zip(ts).all(|(x, t)| x.matches(t))
            }
            (Self::Node { .. } | Self::Data { .. }, Type::Node) => true,
            (Self::Data { .. }, Type::Syntax(_)) => self.ty().is_subtype_of(ty),
            (
                Self::Data {
                    datatype,
                    constructor,
                    arguments,
                    ..
                },
                expected @ (Type::Named(_) | Type::Applied(_, _)),
            ) => {
                // appl reports a syntax type or the nominal Tree fallback.
                if datatype == "Tree" && constructor == "appl" {
                    matches!(expected, Type::Named(name) if name == "Tree")
                } else {
                    match expected {
                        Type::Named(name) => arguments.is_empty() && datatype == name,
                        Type::Applied(name, parameters) => {
                            !arguments.is_empty()
                                && datatype == name
                                && arguments.len() == parameters.len()
                                && arguments
                                    .iter()
                                    .zip(parameters)
                                    .all(|(a, b)| a.is_subtype_of(b))
                        }
                        _ => unreachable!(),
                    }
                }
            }
            (Self::Function(functions), Type::Function(result, args)) if functions.len() == 1 => {
                let f = &functions[0];
                Type::function_is_subtype(&f.result, &f.parameter_types, result, args)
            }
            (_, Type::Parameter(_, bound)) => self.matches(bound),
            (
                Self::Function(_)
                | Self::Composed(_)
                | Self::Constructor(_)
                | Self::Builtin(_)
                | Self::Parser(_),
                Type::Function(_, _) | Type::Overloaded(_),
            ) => self.ty().is_subtype_of(ty),
            _ => false,
        }
    }
    pub fn ty(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Int,
            Self::Rational(_) => Type::Rat,
            Self::Real(_) => Type::Real,
            Self::DateTime(_) => Type::DateTime,
            Self::Location(_) => Type::Loc,
            Self::Boolean(_) => Type::Bool,
            Self::String(_) => Type::Str,
            Self::List(xs) => Type::List(Shared::from(element_type(xs.iter()))),
            Self::Set(xs) => Type::Set(Shared::from(element_type(xs.iter()))),
            Self::Map(xs) => Type::Map(
                Shared::from(element_type(xs.iter().map(|p| &p.0))),
                Shared::from(element_type(xs.iter().map(|p| &p.1))),
            ),
            Self::Tuple(xs) => Type::Tuple(xs.iter().map(Self::ty).collect()),
            Self::Node { .. } => Type::Node,
            Self::Data {
                datatype,
                constructor,
                fields,
                declaration,
                ..
            } if datatype == "Tree"
                && constructor == "char"
                && declaration.as_ref().is_none_or(|c| c.declaration_only) =>
            {
                use num_traits::ToPrimitive;
                if let [Self::Integer(code)] = fields.as_slice() {
                    if let Some(c) = code.to_u32().and_then(char::from_u32) {
                        return Type::Syntax(SyntaxType::CharClass(vec![(c, c)]).into());
                    }
                }
                Type::Named("Tree".into())
            }
            Self::Data {
                datatype,
                constructor,
                fields,
                ..
            } if datatype == "Tree" && constructor == "appl" => {
                if let [Self::Data { fields, .. }, Self::List(args)] = fields.as_slice() {
                    if let Some(symbol) = fields.first() {
                        if let Ok(mut ty) = SyntaxType::from_symbol(symbol) {
                            // TreeAdapter.getType uses plus for a nonempty star tree.
                            match &mut ty {
                                SyntaxType::Iter(_, plus) | SyntaxType::Separated(_, _, plus)
                                    if !args.is_empty() =>
                                {
                                    *plus = true;
                                }
                                _ => {}
                            }
                            return Type::Syntax(ty.into());
                        }
                    }
                }
                Type::Named("Tree".into())
            }
            Self::Data {
                datatype,
                constructor,
                fields,
                ..
            } if datatype == "Tree" && constructor == "cycle" => {
                if let [symbol, _] = fields.as_slice() {
                    if let Ok(ty) = SyntaxType::from_symbol(symbol) {
                        return Type::Syntax(ty.into());
                    }
                }
                Type::Named("Tree".into())
            }
            Self::Data {
                datatype,
                constructor,
                fields,
                ..
            } if datatype == "Tree" && constructor == "amb" => {
                // The JVM uses the syntax type of the first alternative.
                if let [Self::Set(alternatives)] = fields.as_slice() {
                    alternatives
                        .first()
                        .map_or(Type::Syntax(SyntaxType::Empty.into()), Self::ty)
                } else {
                    Type::Named("Tree".into())
                }
            }
            Self::Data {
                datatype,
                arguments,
                ..
            } => datatype_type(*datatype, arguments),
            Self::Function(alternatives) => {
                if let [f] = alternatives.as_slice() {
                    return Type::Function(
                        Shared::from(f.result.clone()),
                        f.parameter_types.clone().into(),
                    );
                }
                let types: Vec<_> = alternatives
                    .iter()
                    .map(|f| {
                        Type::Function(
                            Shared::from(f.result.clone()),
                            f.parameter_types.clone().into(),
                        )
                    })
                    .collect();
                Type::Overloaded(types.into())
            }
            Self::Composed(function) => function.ty.clone(),
            Self::Constructor(c) => Type::Function(
                Shared::from(datatype_type(c.datatype, &c.type_parameters)),
                c.fields.iter().map(|(ty, _)| ty.clone()).collect(),
            ),
            Self::Builtin(name)
                if matches!(
                    name.as_str(),
                    "toUpperCase" | "String::toUpperCase" | "toLowerCase" | "String::toLowerCase"
                ) =>
            {
                Type::Function(Shared::from(Type::Str), vec![Type::Str].into())
            }
            Self::Builtin(name) if matches!(name.as_str(), "serve" | "util::Webserver::serve") => {
                Type::Function(
                    Shared::from(Type::Void),
                    vec![
                        Type::Loc,
                        Type::Function(
                            Shared::from(Type::Named("Response".into())),
                            vec![Type::Named("Request".into())].into(),
                        ),
                    ]
                    .into(),
                )
            }
            Self::Builtin(name)
                if matches!(name.as_str(), "shutdown" | "util::Webserver::shutdown") =>
            {
                Type::Function(Shared::from(Type::Void), vec![Type::Loc].into())
            }
            Self::Parser(parser) => {
                let result = match &parser.reified {
                    Self::Data { arguments, .. } => {
                        arguments.first().cloned().unwrap_or(Type::Value)
                    }
                    _ => Type::Value,
                };
                Type::Function(Shared::from(result), vec![Type::Value, Type::Loc].into())
            }
            Self::Builtin(name) => {
                crate::session::content_callable_type(name).unwrap_or(Type::Value)
            }
            Self::Uninitialized | Self::Void => Type::Void,
        }
    }
    pub(crate) fn tree_yield(&self) -> Option<String> {
        if !matches!(self,Self::Data {datatype,..} if datatype=="Tree") {
            return None;
        }
        let mut output = String::new();
        let mut pending = vec![self];
        while let Some(tree) = pending.pop() {
            match tree {
                Self::Data {
                    datatype,
                    constructor,
                    fields,
                    ..
                } if datatype == "Tree" && constructor == "char" => {
                    let [Self::Integer(code)] = fields.as_slice() else {
                        return None;
                    };
                    use num_traits::ToPrimitive;
                    output.push(char::from_u32(code.to_u32()?)?);
                }
                Self::Data {
                    datatype,
                    constructor,
                    fields,
                    ..
                } if datatype == "Tree" && constructor == "appl" => {
                    let [_, Self::List(children)] = fields.as_slice() else {
                        return None;
                    };
                    pending.extend(children.iter().rev());
                }
                // All alternatives of a cluster have the same yield.
                Self::Data {
                    datatype,
                    constructor,
                    fields,
                    ..
                } if datatype == "Tree" && constructor == "amb" => {
                    let [Self::Set(alternatives)] = fields.as_slice() else {
                        return None;
                    };
                    pending.push(alternatives.first()?);
                }
                Self::Data {
                    datatype,
                    constructor,
                    ..
                } if datatype == "Tree" && constructor == "cycle" => {}
                _ => return None,
            }
        }
        Some(output)
    }
    pub fn display(&self) -> String {
        match self {
            Self::Integer(n) => n.to_string(),
            Self::DateTime(value) => value.display(),
            Self::Rational(n) => n.repr(),
            Self::Real(n) => n.repr(),
            Self::Location(location) => location.display(),
            Self::Boolean(v) => v.to_string(),
            Self::String(s) => quote(s),
            Self::List(xs) => format!("[{}]", display_values(xs)),
            Self::Set(xs) => format!("{{{}}}", display_values(xs)),
            Self::Tuple(xs) => format!("<{}>", display_values(xs)),
            Self::Map(xs) => format!(
                "({})",
                xs.iter()
                    .map(|(k, v)| format!("{}:{}", k.display(), v.display()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::Node {
                name,
                children,
                keywords,
            } => {
                let mut parts: Vec<_> = children.iter().map(Self::display).collect();
                parts.extend(
                    keywords
                        .iter()
                        .map(|(name, value)| format!("{name}={}", value.display())),
                );
                format!("{}({})", quote(name), parts.join(","))
            }
            Self::Data {
                constructor,
                fields,
                keywords,
                ..
            } => {
                let mut parts: Vec<_> = fields.iter().map(Self::display).collect();
                parts.extend(
                    keywords
                        .iter()
                        .map(|(name, value)| format!("{name}={}", value.display())),
                );
                // The JVM text writer escapes `loc` and constructor names with `-`, such as
                // \iter-star-seps. Other names, including keywords like `data`, stay plain.
                if constructor == "loc" || constructor.contains('-') {
                    format!("\\{constructor}({})", parts.join(","))
                } else {
                    format!("{constructor}({})", parts.join(","))
                }
            }
            Self::Function(fs) => fs
                .iter()
                .map(|f| f.signature.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Composed(function) => format!(
                "{} '{}' {}",
                function.left.value.display(),
                if function.choice { "+" } else { "o" },
                function.right.value.display()
            ),
            Self::Constructor(c) => c.name.into(),
            Self::Builtin(name) => name.clone(),
            Self::Parser(_) => format!("{};", self.ty().name()),
            Self::Uninitialized => "<uninitialized>".into(),
            Self::Void => "void".into(),
        }
    }
    /// Direct singleton equality uses identity. Overloaded equality compares candidate lists.
    /// Collection keys use the separate structural comparison in `equal`.
    pub fn language_equal(&self, other: &Self) -> Result<bool, &'static str> {
        if matches!(self, Self::Composed(_)) || matches!(other, Self::Composed(_)) {
            return Ok(false);
        }
        if matches!((self, other), (Self::Parser(_), Self::Parser(_))) {
            return Ok(false);
        }
        if let (Self::Function(a), Self::Function(b)) = (self, other) {
            if a.len() == 1 || b.len() == 1 {
                return Ok(a.len() == 1
                    && b.len() == 1
                    && Arc::ptr_eq(&a[0].function, &b[0].function));
            }
            for is_default in [false, true] {
                let mut left = a.iter().filter(|f| f.is_default == is_default);
                let mut right = b.iter().filter(|f| f.is_default == is_default);
                loop {
                    match (left.next(), right.next()) {
                        (Some(f), Some(g)) if callable_equal(f, g) => {}
                        (None, None) => break,
                        _ => return Ok(false),
                    }
                }
            }
            return Ok(true);
        }
        self.equal(other)
    }
    pub fn equal(&self, other: &Self) -> Result<bool, &'static str> {
        Ok(match (self, other) {
            (Self::Composed(a), Self::Composed(b)) => Arc::ptr_eq(a, b),
            (Self::Parser(_), Self::Parser(_)) => {
                return Err("Collection equality for parser functions is not supported yet.");
            }
            (Self::Function(a), Self::Function(b)) => {
                if a.len() != 1 || b.len() != 1 {
                    return Err(
                        "Collection equality for overloaded functions is not supported yet.",
                    );
                }
                // AbstractFunction.equals compares declaration AST and lexical environment.
                callable_equal(&a[0], &b[0])
            }
            (Self::Constructor(a), Self::Constructor(b)) => {
                // ConstructorFunction.equals compares constructor types, without defaults.
                a.datatype == b.datatype
                    && a.name == b.name
                    && a.type_parameters == b.type_parameters
                    && a.fields == b.fields
            }
            (Self::Builtin(_), Self::Builtin(_)) => {
                return Err("Equality between native library functions is not supported yet.");
            }
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Rational(a), Self::Rational(b)) => a == b,
            (Self::Real(a), Self::Real(b)) => a == b,
            (Self::Location(a), Self::Location(b)) => a == b,
            (Self::DateTime(a), Self::DateTime(b)) => a == b,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::List(a), Self::List(b)) | (Self::Tuple(a), Self::Tuple(b)) => {
                equal_values(a, b)?
            }
            (Self::Set(a), Self::Set(b)) => {
                a.ptr_eq(b)
                    || a.len() == b.len()
                        && !a.differs(b)
                        && a.iter()
                            .map(|v| b.holds(v))
                            .collect::<Result<Vec<_>, _>>()?
                            .into_iter()
                            .all(|v| v)
            }
            (Self::Map(a), Self::Map(b)) => {
                if a.ptr_eq(b) {
                    true
                } else if a.len() != b.len() || a.differs(b) {
                    false
                } else {
                    let mut same = true;
                    for (k, v) in a {
                        match b.find(k)? {
                            Some(i) => same &= v.equal(&b[i].1)?,
                            None => same = false,
                        }
                    }
                    same
                }
            }
            (
                Self::Data {
                    datatype: a,
                    constructor: ac,
                    fields: af,
                    keywords: ak,
                    arguments: aa,
                    ..
                },
                Self::Data {
                    datatype: b,
                    constructor: bc,
                    fields: bf,
                    keywords: bk,
                    arguments: ba,
                    ..
                },
            ) => {
                // Implicit defaults differ from explicit keyword values.
                a == b
                    && ac == bc
                    && (a != "type" || aa == ba)
                    && equal_values(af, bf)?
                    && equal_keywords(ak, bk)?
            }
            (
                Self::Node {
                    name: a,
                    children: ac,
                    keywords: ak,
                },
                Self::Node {
                    name: b,
                    children: bc,
                    keywords: bk,
                },
            ) => a == b && ak.len() == bk.len() && equal_values(ac, bc)? && equal_keywords(ak, bk)?,
            // vallang Node.equals requires the same implementation class.
            (Self::Node { .. }, Self::Data { .. }) | (Self::Data { .. }, Self::Node { .. }) => {
                false
            }
            (Self::Void, Self::Void) => true,
            _ => false,
        })
    }
}
pub(crate) fn callable_equal(a: &Function, b: &Function) -> bool {
    a.environment == b.environment && a.syntax == b.syntax
}
fn equal_values(
    a: &Shared<crate::entries::Elements>,
    b: &Shared<crate::entries::Elements>,
) -> Result<bool, &'static str> {
    if a.ptr_eq(b) {
        return Ok(true);
    }
    if a.len() != b.len() || a.differs(b) {
        return Ok(false);
    }
    for (a, b) in a.iter().zip(b) {
        if !a.equal(b)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn equal_keywords(
    a: &crate::keywords::Keywords,
    b: &crate::keywords::Keywords,
) -> Result<bool, &'static str> {
    if a.ptr_eq(b) {
        return Ok(true);
    }
    if a.len() != b.len() {
        return Ok(false);
    }
    // Both maps are sorted by name.
    for ((name, value), (other_name, other)) in a.iter().zip(b.iter()) {
        if name != other_name || !value.equal(other)? {
            return Ok(false);
        }
    }
    Ok(true)
}
pub(crate) fn contains(xs: &[Value], value: &Value) -> Result<bool, &'static str> {
    for x in xs {
        if x.equal(value)? {
            return Ok(true);
        }
    }
    Ok(false)
}
pub(crate) fn map_find(xs: &[(Value, Value)], key: &Value) -> Result<Option<usize>, &'static str> {
    for (i, (k, _)) in xs.iter().enumerate() {
        if k.equal(key)? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}
fn element_type<'a>(xs: impl Iterator<Item = &'a Value>) -> Type {
    xs.fold(Type::Void, |a, v| a.lub(&v.ty()))
}
impl Value {
    /// `new StandardTextWriter(true, 2)`, as in Prelude.iprintToString (vallang 1.1.2).
    pub fn indented_display(&self) -> String {
        let mut out = String::new();
        indented(self, 0, &mut out);
        out
    }
}
/// StandardTextWriter.indented: the dynamic types that put elements on separate lines.
/// A parse tree has a nonterminal type and a reified type value has a reified type.
/// Both are external types, which do not indent.
fn indents(value: &Value) -> bool {
    match value {
        Value::List(_) | Value::Set(_) | Value::Map(_) | Value::Tuple(_) | Value::Location(_) => {
            true
        }
        Value::Node { .. } => true,
        Value::Data { datatype, .. } => datatype != "Tree" && datatype != "type",
        _ => false,
    }
}
fn newline(indent: bool, tab: usize, out: &mut String) {
    if indent {
        out.push('\n');
        out.push_str(&" ".repeat(2 * tab));
    }
}
fn indented_elements(xs: &[Value], indent: bool, tab: usize, out: &mut String) {
    for (i, x) in xs.iter().enumerate() {
        if i > 0 {
            out.push(',');
            newline(indent, tab, out);
        }
        indented(x, tab, out);
    }
}
fn indented(value: &Value, tab: usize, out: &mut String) {
    match value {
        Value::List(xs) => {
            let indent = xs.len() > 1 && xs.iter().any(indents);
            out.push('[');
            newline(indent, tab + 1, out);
            indented_elements(xs, indent, tab + 1, out);
            newline(indent, tab, out);
            out.push(']');
        }
        Value::Set(xs) => {
            // checkIndent(ISet) inspects only the first element.
            let indent = xs.len() > 1 && xs.first().is_some_and(indents);
            out.push('{');
            newline(indent, tab + 1, out);
            indented_elements(xs, indent, tab + 1, out);
            newline(indent, tab, out);
            out.push('}');
        }
        Value::Map(entries) => {
            let indent = entries.len() > 1 && entries.iter().any(|(k, v)| indents(k) || indents(v));
            out.push('(');
            newline(indent, tab + 1, out);
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                    newline(indent, tab + 1, out);
                }
                indented(k, tab + 1, out);
                out.push(':');
                indented(v, tab + 1, out);
            }
            newline(indent, tab, out);
            out.push(')');
        }
        // visitTuple never indents, but its elements can.
        Value::Tuple(xs) => {
            out.push('<');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                indented(x, tab, out);
            }
            out.push('>');
        }
        Value::Node {
            name,
            children,
            keywords,
        } => {
            let indent = children.len() + keywords.len() > 1
                && (children.iter().any(indents) || keywords.values().any(indents));
            out.push_str(&quote(name));
            out.push('(');
            newline(indent, tab + 1, out);
            indented_elements(children, indent, tab + 1, out);
            if !keywords.is_empty() && !children.is_empty() {
                out.push(',');
            }
            for (i, (key, value)) in keywords.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                // visitNode calls indent() here, with the writer setting, which is on.
                newline(true, tab + 1, out);
                out.push_str(key);
                out.push('=');
                indented(value, tab + 1, out);
            }
            out.push(')');
        }
        Value::Data {
            constructor,
            fields,
            keywords,
            ..
        } => {
            let indent = fields.len() + keywords.len() > 1
                && (fields.iter().any(indents) || keywords.values().any(indents));
            if constructor == "loc" || constructor.contains('-') {
                out.push('\\');
            }
            out.push_str(constructor);
            out.push('(');
            newline(indent, tab + 1, out);
            indented_elements(fields, indent, tab + 1, out);
            if !keywords.is_empty() && !fields.is_empty() {
                out.push(',');
                newline(indent, tab + 1, out);
            }
            for (i, (key, value)) in keywords.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                    newline(indent, tab + 1, out);
                }
                out.push_str(key);
                out.push('=');
                indented(value, tab + 1, out);
            }
            // visitConstructor writes no line break before `)`.
            out.push(')');
        }
        other => out.push_str(&other.display()),
    }
}
fn display_values(xs: &[Value]) -> String {
    xs.iter().map(Value::display).collect::<Vec<_>>().join(",")
}
fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        quote_character(&mut out, c);
    }
    out.push('"');
    out
}

pub(crate) fn quote_character(out: &mut String, c: char) {
    match c {
        '"' => out.push_str("\\\""),
        '\'' => out.push_str("\\'"),
        '\\' => out.push_str("\\\\"),
        '<' => out.push_str("\\<"),
        '>' => out.push_str("\\>"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        c if c.is_ascii_control() => out.push_str(&format!("\\a{:02x}", c as u32)),
        c if c.is_control()
            || (c.is_whitespace() && c != ' ')
            || ('\u{fff0}'..='\u{ffff}').contains(&c) =>
        {
            out.push_str(&format!("\\u{:04x}", c as u32))
        }
        c => out.push(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn nodes_keep_quoted_names_keywords_and_distinct_constructor_identity() {
        let node = Value::Node {
            name: "box".into(),
            children: vec![integer(1)].into(),
            keywords: BTreeMap::from([("item".into(), integer(2))]).into(),
        };
        assert_eq!(node.ty(), Type::Node);
        assert!(node.matches(&Type::Node));
        assert!(node.matches(&Type::Value));
        assert!(!node.matches(&Type::Named("Box".into())));
        assert_eq!(node.display(), "\"box\"(1,item=2)");
        assert!(node.equal(&node.clone()).unwrap());
        let constructor = data(BTreeMap::from([("item".into(), integer(2))]).into());
        assert!(!node.equal(&constructor).unwrap());
        assert!(!constructor.equal(&node).unwrap());
        let mut changed = node.clone();
        let Value::Node { keywords, .. } = &mut changed else {
            unreachable!()
        };
        keywords.insert("item".into(), integer(3));
        assert!(!node.equal(&changed).unwrap());
        assert_eq!(
            map_find(&[(node.clone(), integer(7))], &node).unwrap(),
            Some(0)
        );
        assert_eq!(map_find(&[(node, integer(7))], &constructor).unwrap(), None);
        assert_eq!(
            Value::Node {
                name: "a\"\n".into(),
                children: vec![].into(),
                keywords: BTreeMap::new().into(),
            }
            .display(),
            "\"a\\\"\\n\"()"
        );
    }

    fn integer(n: i32) -> Value {
        Value::Integer(n.into())
    }

    #[test]
    fn collection_types_join_tuple_fields_without_dynamic_labels() {
        let values = vec![
            Value::Tuple(vec![integer(1), Value::String("a".into())].into()),
            Value::Tuple(vec![Value::Boolean(true), Value::String("b".into())].into()),
        ];
        let element = Type::Tuple(vec![Type::Value, Type::Str].into());
        assert_eq!(
            Value::List(values.clone().into()).ty(),
            Type::List(Shared::from(element.clone()))
        );
        assert_eq!(
            Value::Set(values.clone().into()).ty(),
            Type::Set(Shared::from(element.clone()))
        );
        assert_eq!(
            Value::Map(
                vec![
                    (integer(1), values[0].clone()),
                    (integer(2), values[1].clone())
                ]
                .into()
            )
            .ty(),
            Type::Map(Shared::from(Type::Int), Shared::from(element))
        );
        assert_eq!(
            values[0].ty(),
            Type::Tuple(vec![Type::Int, Type::Str].into())
        );
    }

    #[test]
    fn empty_collections_keep_void_element_types() {
        assert_eq!(
            Value::List(vec![].into()).ty(),
            Type::List(Shared::from(Type::Void))
        );
        assert_eq!(
            Value::Set(vec![].into()).ty(),
            Type::Set(Shared::from(Type::Void))
        );
        assert_eq!(
            Value::Map(vec![].into()).ty(),
            Type::Map(Shared::from(Type::Void), Shared::from(Type::Void))
        );
        assert!(Value::List(vec![].into()).matches(&Type::List(Shared::from(Type::Int))));
        assert!(Value::Map(vec![].into()).matches(&Type::Map(
            Shared::from(Type::Str),
            Shared::from(Type::Bool)
        )));
    }

    #[test]
    fn matches_preserves_void_and_uninitialized_rules_in_nested_values() {
        let label = Type::Label(Shared::from(Type::Void), "field".into());
        assert!(Value::Void.matches(&Type::Void));
        assert!(Value::Void.matches(&label));
        assert!(!Value::Void.matches(&Type::Value));
        assert!(!Value::Void.matches(&Type::Int));
        for ty in [Type::Void, Type::Value, Type::Int, label] {
            assert!(!Value::Uninitialized.matches(&ty));
        }
        assert!(!Value::List(vec![Value::Uninitialized].into())
            .matches(&Type::List(Shared::from(Type::Int))));
        assert!(
            !Value::Tuple(vec![Value::Void].into()).matches(&Type::Tuple(vec![Type::Value].into()))
        );
        assert!(Value::Tuple(vec![integer(1)].into()).matches(&Type::Tuple(
            vec![Type::Label(Shared::from(Type::Int), "x".into())].into()
        )));
    }

    fn constructor_value(ty: Type) -> Value {
        Value::Constructor(Arc::new(Constructor {
            declaration_only: false,
            datatype: "Tree".into(),
            name: "leaf".into(),
            type_parameters: vec![],
            fields: vec![(ty, "item".into())],
            keywords: vec![],
            common_keywords: 0,
            environment: 0,
            source: Arc::new(Source::new("test:///value", "")),
        }))
    }

    #[test]
    fn constructor_matches_pinned_function_overlap() {
        let constructor = constructor_value(Type::Value);
        assert!(constructor.matches(&Type::Function(
            Shared::from(Type::Value),
            vec![Type::Int].into()
        )));
        assert!(!constructor.matches(&Type::Function(
            Shared::from(Type::Named("Other".into())),
            vec![Type::Int].into()
        )));
        assert!(!constructor.matches(&Type::Function(Shared::from(Type::Value), vec![].into())));
        let narrow = constructor_value(Type::Int);
        assert!(narrow.matches(&Type::Function(
            Shared::from(Type::Value),
            vec![Type::Value].into()
        )));
        assert!(!narrow.matches(&Type::Function(
            Shared::from(Type::Value),
            vec![Type::Bool].into()
        )));
    }
    fn data(keywords: crate::VecMap<Value>) -> Value {
        Value::Data {
            datatype: "Box".into(),
            constructor: "box".into(),
            arguments: vec![Type::Int].into(),
            fields: vec![integer(1)].into(),
            keywords: keywords.into(),
            declaration: None,
        }
    }

    #[test]
    fn generic_data_keeps_runtime_arguments_and_explicit_keywords() {
        let value = data(BTreeMap::from([("item".into(), integer(2))]).into());
        let ty = Type::Applied("Box".into(), vec![Type::Int].into());
        assert_eq!(value.ty(), ty);
        assert!(value.matches(&ty));
        assert!(value.matches(&Type::Node));
        assert!(!value.matches(&Type::Applied("Box".into(), vec![Type::Str].into())));
        assert_eq!(value.display(), "box(1,item=2)");
        assert!(value.equal(&value.clone()).unwrap());
        assert!(!value
            .equal(&data(BTreeMap::from([("item".into(), integer(3))]).into()))
            .unwrap());
    }

    #[test]
    fn callable_equality_applies_to_nested_keyword_values() {
        let callable = constructor_value(Type::Int);
        assert!(callable.equal(&callable).unwrap());
        let value = data(BTreeMap::from([("callback".into(), callable)]).into());
        assert!(value.equal(&value.clone()).unwrap());
        assert_eq!(
            map_find(&[(value.clone(), integer(1))], &value).unwrap(),
            Some(0)
        );
    }
    #[test]
    fn function_types_use_parameter_types_for_every_alternative() {
        use crate::command::{Expr, ExprKind, FunctionBody};
        let first = Arc::new(Function {
            environment: 0,
            code: Arc::new(crate::session::FunctionCode {
                memo: None,
                syntax: "test-function".into(),
                result: Type::Int,
                parameters: vec![],
                parameter_types: vec![Type::Str],
                keywords: vec![],
                guard: vec![],
                is_default: false,
                name: None,
                type_bindings: crate::VecMap::new(),
                dynamic_type_bindings: crate::VecMap::new(),
                body: FunctionBody::Expression(
                    Expr {
                        kind: ExprKind::Integer("1".into()),
                        span: crate::Span { start: 0, end: 1 },
                    }
                    .into(),
                ),
                source: Arc::new(Source::new("test:///value", "1")),
                signature: "int (str);".into(),
                accumulators: vec![],
                property: Default::default(),
                compiled: None,
                plain: false,
            }),
        });
        let mut second = (*first).clone();
        let code = Arc::make_mut(&mut second.code);
        code.result = Type::Bool;
        code.parameter_types = vec![Type::Int];
        code.signature = "bool (int);".into();
        let first_type = Type::Function(Shared::from(Type::Int), vec![Type::Str].into());
        assert_eq!(
            Value::Function(vec![first.clone().into()].into()).ty(),
            first_type
        );
        assert_eq!(
            Value::Function(vec![first.clone().into()].into()).display(),
            "int (str);"
        );
        assert_eq!(
            Value::Function(vec![first.into(), Arc::new(second).into()].into()).ty(),
            Type::Overloaded(
                vec![
                    first_type,
                    Type::Function(Shared::from(Type::Bool), vec![Type::Int].into()),
                ]
                .into()
            )
        );
    }

    #[test]
    fn generic_constructor_type_retains_open_parameters() {
        let parameter = Type::Parameter("T".into(), Shared::from(Type::Value));
        let Value::Constructor(c) = constructor_value(parameter.clone()) else {
            unreachable!()
        };
        let mut declaration = (*c).clone();
        declaration.type_parameters = vec![parameter.clone()];
        assert_eq!(
            Value::Constructor(Arc::new(declaration)).ty(),
            Type::Function(
                Shared::from(Type::Applied("Tree".into(), vec![parameter.clone()].into())),
                vec![parameter].into(),
            )
        );
    }
    #[test]
    fn implicit_and_explicit_keyword_defaults_are_not_equal() {
        // Reference: experiments/reference/salix-prerequisites-results.json.
        let implicit = data(Default::default());
        let explicit = data(BTreeMap::from([("item".into(), integer(1))]).into());
        assert!(!implicit.equal(&explicit).unwrap());
        assert!(!explicit.equal(&implicit).unwrap());
        assert!(explicit.equal(&explicit.clone()).unwrap());
    }
}
