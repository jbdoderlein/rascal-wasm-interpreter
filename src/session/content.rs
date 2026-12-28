//! Content values and in-process callbacks. Browser and server hosts are separate.
use super::*;
use crate::fields::{ConstructorFields, Datatype};
use crate::name::Name;
use crate::standard_library::require;
use crate::value::Constructor;

const STATUSES: &[&str] = &[
    "ok",
    "created",
    "accepted",
    "noContent",
    "partialContent",
    "redirect",
    "notModified",
    "badRequest",
    "unauthorized",
    "forbidden",
    "notFound",
    "rangeNotSatisfiable",
    "internalError",
];
const FUNCTIONS: &[&str] = &[
    "html",
    "plainText",
    "plain",
    "content",
    "response",
    "file",
    "fileResponse",
    "jsonResponse",
    "get",
    "put",
    "post",
    "delete",
    "head",
    "activeViewColumn",
    "besideViewColumn",
    "normalViewColumn",
];
/// The position of a built-in default value. No program text has it.
pub(super) const ZERO: Span = Span { start: 0, end: 0 };
pub(super) fn module(name: &str) -> bool {
    matches!(name, "Content" | "util::Webserver")
}
pub(super) fn exports(name: &str) -> bool {
    FUNCTIONS.contains(&name) || STATUSES.contains(&name)
}
// Content constructors require unqualified names in the pinned reference.
pub(super) fn constructor_only(name: &str) -> bool {
    STATUSES.contains(&name)
        || matches!(
            name,
            "content"
                | "get"
                | "put"
                | "post"
                | "delete"
                | "head"
                | "fileResponse"
                | "jsonResponse"
        )
}
// Keep collection names unqualified when another imported library exports them.
pub(super) fn builtin_name(name: &str, imports: &BTreeSet<String>) -> Option<String> {
    if name.contains("::") || !exports(name) {
        return None;
    }
    let origin = imports.iter().find(|m| module(m))?;
    if imports
        .iter()
        .any(|m| !module(m) && super::library::available(name, &BTreeSet::from([m.clone()])))
    {
        return None;
    }
    Some(format!("{origin}::{name}"))
}

pub(crate) fn callable_type(name: &str) -> Option<Type> {
    let (origin, name) = name.rsplit_once("::")?;
    if !module(origin) || !exports(name) {
        return None;
    }
    let function = |result, parameters| Type::Function(Shared::from(result), parameters);
    let mut alternatives = Vec::new();
    for (datatype, schema) in schemas() {
        for fields in schema.variants(name) {
            alternatives.push(function(
                named(&datatype),
                fields.positional.iter().map(|(ty, _)| ty.clone()).collect(),
            ));
        }
    }
    match name {
        "html" | "plainText" => {
            alternatives.push(function(named("Content"), vec![Type::Str].into()))
        }
        "file" => alternatives.push(function(named("Content"), vec![Type::Loc].into())),
        "plain" => alternatives.push(function(named("Response"), vec![Type::Str].into())),
        "response" => {
            for parameters in [
                vec![Type::Str],
                vec![named("Status"), Type::Str],
                vec![Type::Loc],
                vec![Type::Value],
                vec![Type::Value, function(Type::Str, vec![Type::Value].into())],
            ] {
                alternatives.push(function(named("Response"), parameters.into()));
            }
        }
        "activeViewColumn" | "besideViewColumn" => {
            alternatives.push(function(Type::Int, vec![].into()));
        }
        "normalViewColumn" => alternatives.push(function(Type::Int, vec![Type::Int].into())),
        _ => {}
    }
    match alternatives.as_slice() {
        [] => None,
        [ty] => Some(ty.clone()),
        _ => Some(Type::Overloaded(alternatives.into())),
    }
}
pub(super) fn aliases(module: &str) -> BTreeMap<Name, Shared<Alias>> {
    let mut aliases = BTreeMap::new();
    for (name, ty) in [("Body", body_type()), ("ViewColumn", Type::Int)] {
        for key in [
            name.to_owned(),
            format!("{module}::{name}"),
            format!("Content::{name}"),
        ] {
            aliases.insert(
                key.into(),
                Alias {
                    parameters: vec![],
                    ty: ty.clone(),
                }
                .into(),
            );
        }
    }
    aliases
}
fn expr(kind: ExprKind) -> Expr {
    Expr { kind, span: ZERO }
}
fn string(text: &str) -> Expr {
    expr(ExprKind::String(text.into()))
}
fn integer(n: i32) -> Expr {
    expr(ExprKind::Integer(n.to_string()))
}
fn keyword(name: &str, ty: Type, default: Expr) -> KeywordParameter {
    KeywordParameter {
        name: name.into(),
        ty,
        default,
        span: ZERO,
    }
}
fn string_map() -> Type {
    Type::Map(Shared::from(Type::Str), Shared::from(Type::Str))
}
fn named(name: &str) -> Type {
    Type::Named(name.into())
}
fn body_type() -> Type {
    Type::Function(
        Shared::from(Type::Value),
        vec![Type::Applied("type".into(), vec![Type::Value].into())].into(),
    )
}
fn callback_type() -> Type {
    Type::Function(
        Shared::from(named("Response")),
        vec![named("Request")].into(),
    )
}
fn fields(pos: Vec<(Type, &str)>, keywords: Vec<KeywordParameter>) -> Shared<ConstructorFields> {
    ConstructorFields {
        common_keywords: 0,
        positional: pos.into_iter().map(|(t, n)| (t, n.into())).collect(),
        keywords,
    }
    .into()
}
fn schema(constructors: Vec<(&str, Shared<ConstructorFields>)>) -> Datatype {
    Datatype {
        native_origin: Some("Content"),
        order: Vec::new(),
        constructors: constructors
            .into_iter()
            .map(|(n, f)| (n.into(), f))
            .collect(),
        ..Datatype::default()
    }
}
/// `compiled::FORMATTER` is the compiled code of this function.
fn formatter() -> Expr {
    expr(ExprKind::Lambda {
        syntax: "str(value _){fail;}".into(),
        result: Type::Str,
        parameters: vec![Parameter {
            pattern: crate::command::Pattern {
                kind: crate::command::PatternKind::Typed(Type::Value, "_".into()),
                span: ZERO,
                resolution: Default::default(),
            },
            varargs: false,
            span: ZERO,
        }],
        keywords: vec![],
        guard: vec![],
        is_default: false,
        body: Shared::from(Stmt {
            kind: StmtKind::Block(vec![Stmt {
                kind: StmtKind::Fail(None),
                span: ZERO,
            }]),
            span: ZERO,
        }),
    })
}
pub(super) fn schemas() -> BTreeMap<String, Datatype> {
    let presentation = |title: Expr| {
        vec![
            keyword("title", Type::Str, title),
            keyword("viewColumn", Type::Int, integer(1)),
        ]
    };
    let mut content = schema(vec![(
        "content",
        fields(
            vec![(named("Response"), "response")],
            presentation(string("*static content*")),
        ),
    )]);
    content.overloads.insert(
        "content".into(),
        vec![fields(
            vec![(Type::Str, "id"), (callback_type(), "callback")],
            presentation(expr(ExprKind::Name("id".into()))),
        )],
    );
    // The current reifier does not encode overloaded constructor alternatives.
    content.reification_incomplete = true;
    let common = || {
        ["headers", "parameters", "uploads"]
            .into_iter()
            .map(|n| keyword(n, string_map(), expr(ExprKind::Map(vec![]))))
            .collect()
    };
    let request = schema(vec![
        ("get", fields(vec![(Type::Str, "path")], common())),
        ("head", fields(vec![(Type::Str, "path")], common())),
        ("delete", fields(vec![(Type::Str, "path")], common())),
        (
            "post",
            fields(
                vec![(Type::Str, "path"), (body_type(), "content")],
                common(),
            ),
        ),
        (
            "put",
            fields(
                vec![(Type::Str, "path"), (body_type(), "content")],
                common(),
            ),
        ),
    ]);
    let mut options = vec![
        keyword(
            "dateTimeFormat",
            Type::Str,
            string("yyyy-MM-dd'T'HH:mm:ss'Z'"),
        ),
        keyword(
            "formatter",
            Type::Function(Shared::from(Type::Str), vec![Type::Value].into()),
            formatter(),
        ),
    ];
    for (n, value) in [
        ("explicitConstructorNames", false),
        ("explicitDataTypes", false),
        ("dateTimeAsInt", true),
        ("rationalsAsString", false),
        ("fileLocationsAsPathOnly", true),
    ] {
        options.push(keyword(n, Type::Bool, expr(ExprKind::Boolean(value))));
    }
    let response = schema(vec![
        (
            "response",
            fields(
                vec![
                    (named("Status"), "status"),
                    (Type::Str, "mimeType"),
                    (string_map(), "header"),
                    (Type::Str, "content"),
                ],
                vec![],
            ),
        ),
        (
            "fileResponse",
            fields(
                vec![
                    (Type::Loc, "file"),
                    (Type::Str, "mimeType"),
                    (string_map(), "header"),
                ],
                vec![],
            ),
        ),
        (
            "jsonResponse",
            fields(
                vec![
                    (named("Status"), "status"),
                    (string_map(), "header"),
                    (Type::Value, "val"),
                ],
                options,
            ),
        ),
    ]);
    BTreeMap::from([
        ("Content".into(), content),
        ("Request".into(), request),
        ("Response".into(), response),
        (
            "Status".into(),
            schema(
                STATUSES
                    .iter()
                    .map(|n| (*n, fields(vec![], vec![])))
                    .collect(),
            ),
        ),
    ])
}
fn mime_types() -> Value {
    // Content.rsc exports this table as ordinary data.
    Value::Map(
        [
            ("json", "application/json"),
            ("css", "text/css"),
            ("htm", "text/html"),
            ("html", "text/html"),
            ("xml", "text/xml"),
            ("java", "text/x-java-source, text/java"),
            ("txt", "text/plain"),
            ("asc", "text/plain"),
            ("ico", "image/x-icon"),
            ("gif", "image/gif"),
            ("jpg", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("png", "image/png"),
            ("mp3", "audio/mpeg"),
            ("m3u", "audio/mpeg-url"),
            ("mp4", "video/mp4"),
            ("ogv", "video/ogg"),
            ("flv", "video/x-flv"),
            ("mov", "video/quicktime"),
            ("swf", "application/x-shockwave-flash"),
            ("js", "application/javascript"),
            ("pdf", "application/pdf"),
            ("doc", "application/msword"),
            ("ogg", "application/x-ogg"),
            ("zip", "application/octet-stream"),
            ("exe", "application/octet-stream"),
            ("class", "application/octet-stream"),
        ]
        .into_iter()
        .map(|(k, v)| (Value::String(k.into()), Value::String(v.into())))
        .collect(),
    )
}
fn data(datatype: &'static str, constructor: &'static str, fields: Vec<Value>) -> Value {
    Value::Data {
        datatype: crate::name::Name::fixed(datatype),
        constructor: crate::name::Name::fixed(constructor),
        fields: fields.into(),
        arguments: Default::default(),
        keywords: BTreeMap::new().into(),
        declaration: None,
    }
}
impl Evaluator<'_> {
    pub(super) fn extend_content(&mut self, span: Span) -> Result<TypedValue, ExecutionError> {
        self.import_content("Content", span)?;
        self.session.imports.insert("Content".into());
        for name in FUNCTIONS.iter().chain(STATUSES) {
            self.check(span)?;
            let value = Value::Builtin(format!("Content::{name}"));
            self.insert(
                *name,
                Binding {
                    ty: value.ty(),
                    value,
                    inferred: false,
                    callable_declaration: true,
                },
            );
        }
        if let Some(exports) = &mut self.session.scopes.get_mut(self.scope).exports {
            exports.extend(FUNCTIONS.iter().chain(STATUSES).map(|name| (*name).into()));
            exports.insert("mimeTypes".into());
        }
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn import_content(
        &mut self,
        module: &str,
        span: Span,
    ) -> Result<(), ExecutionError> {
        let ready = self.session.aliases.contains_key("Content::Body");
        let schemas = schemas();
        if !ready {
            for name in schemas
                .keys()
                .map(String::as_str)
                .chain(["Body", "ViewColumn"])
            {
                if (self.session.datatypes.contains_key(name)
                    || self.session.aliases.contains_key(name))
                    && self
                        .session
                        .datatypes
                        .get(name)
                        .is_none_or(|d| d.native_origin != Some("Content"))
                {
                    return Err(self.error(
                        span,
                        "RedeclaredType",
                        format!("Type {name:?} is already declared."),
                    ));
                }
            }
            for name in FUNCTIONS
                .iter()
                .chain(STATUSES)
                .copied()
                .chain(["mimeTypes"])
            {
                if self.exists_here(name) {
                    return Err(self.error(
                        span,
                        "UnsupportedOverloading",
                        format!("Name {name:?} is already declared."),
                    ));
                }
            }
            self.check(span)?;
            self.session.datatypes.extend(
                schemas
                    .iter()
                    .map(|(name, schema)| (name.clone(), schema.clone().into())),
            );
        }
        for name in schemas.keys() {
            self.session.aliases.insert(
                format!("{module}::{name}").into(),
                Alias {
                    parameters: vec![],
                    ty: named(name),
                }
                .into(),
            );
            if let Some(visible) = &mut self.session.visible_types {
                visible.insert(name.into());
            }
        }
        let aliases = aliases(module);
        if let Some(visible) = &mut self.session.visible_types {
            visible.extend(aliases.keys());
        }
        self.session.aliases.extend(aliases);
        for key in ["mimeTypes".to_owned(), format!("{module}::mimeTypes")] {
            self.insert(
                key,
                Binding {
                    ty: string_map(),
                    value: mime_types(),
                    inferred: false,
                    callable_declaration: false,
                },
            );
        }
        Ok(())
    }
    pub(super) fn content_construct(
        &mut self,
        datatype: &str,
        name: &str,
        args: Vec<TypedValue>,
        keywords: crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fields = self
            .session
            .datatypes
            .get(datatype)
            .and_then(|d| d.fields(name, args.len()))
            .cloned()
            .ok_or_else(|| {
                self.error(
                    span,
                    "CallFailed",
                    "The Content constructor signature does not match.",
                )
            })?;
        self.construct(
            Arc::new(Constructor {
                datatype: datatype.into(),
                name: name.into(),
                fields: fields.positional,
                keywords: fields.keywords,
                common_keywords: usize::from(datatype == "Request") * 3,
                type_parameters: vec![],
                declaration_only: false,
                environment: if self.repl_scope() {
                    0
                } else {
                    self.module_scope().unwrap_or(0)
                },
                source: self.source.clone(),
            }),
            args,
            keywords,
            span,
        )
    }
    pub(super) fn content_call(
        &mut self,
        callee: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, name) = crate::scopes::qualification(callee);
        // Resolved native bindings carry their origin when a module re-exports them.
        let available = match qualification {
            Some(origin) => module(origin),
            None => ["Content", "util::Webserver"]
                .iter()
                .any(|name| self.session.imports.contains(*name)),
        };
        if !available {
            return None;
        }
        if matches!(name, "serve" | "shutdown")
            && (qualification == Some("util::Webserver")
                || self.session.imports.contains("util::Webserver"))
        {
            return Some(Err(
                self.semantic("A Webserver host is not implemented.", span)
            ));
        }
        if !exports(name) {
            return None;
        }
        if qualification.is_none()
            && matches!(name, "head" | "delete")
            && args
                .first()
                .is_some_and(|a| matches!(a.value, Value::List(_) | Value::Set(_) | Value::Map(_)))
        {
            return None;
        }
        Some((|| {
            require!(self, "Content", name, span);
            self.content_operation(name, args, keywords, span)
        })())
    }
    fn content_operation(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let fail = |s: &Self| {
            s.runtime_error(
                span,
                "CallFailed",
                "The arguments do not match a supported Content signature.",
                vec![Value::List(args.iter().map(|a| a.value.clone()).collect())],
            )
        };
        let typed = |v| TypedValue::plain(v);
        let empty = || typed(Value::Map(vec![].into()));
        if STATUSES.contains(&name) {
            return self.content_construct("Status", name, args.to_vec(), keywords.clone(), span);
        }
        if matches!(name, "get" | "head" | "delete" | "post" | "put") {
            return self.content_construct("Request", name, args.to_vec(), keywords.clone(), span);
        }
        if matches!(name, "fileResponse" | "jsonResponse") {
            return self.content_construct("Response", name, args.to_vec(), keywords.clone(), span);
        }
        if name == "content" {
            return self.content_construct("Content", name, args.to_vec(), keywords.clone(), span);
        }
        if matches!(
            name,
            "activeViewColumn" | "besideViewColumn" | "normalViewColumn"
        ) {
            if !keywords.is_empty() {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    "ViewColumn helpers have no keyword parameters.",
                ));
            }
            let value = match (name, args) {
                ("activeViewColumn", []) => -1,
                ("besideViewColumn", []) => -2,
                ("normalViewColumn", [v]) if v.matches(&Type::Int) => {
                    let Some(n) = (if let Value::Integer(n) = &v.value {
                        n.to_i32()
                    } else {
                        None
                    }) else {
                        return Err(fail(self));
                    };
                    if !(1..=9).contains(&n) {
                        return Err(fail(self));
                    }
                    n
                }
                _ => return Err(fail(self)),
            };
            return Ok(typed(Value::Integer(value.into())));
        }
        if matches!(name, "html" | "plainText" | "plain" | "file") {
            if args.len() != 1 || !keywords.is_empty() {
                return Err(fail(self));
            }
            let response = if name == "file" {
                if !args[0].matches(&Type::Loc) {
                    return Err(fail(self));
                }
                self.content_operation("response", args, &crate::VecMap::new(), span)?
            } else {
                if !args[0].matches(&Type::Str) {
                    return Err(fail(self));
                }
                let status = typed(data("Status", "ok", vec![]));
                self.content_construct(
                    "Response",
                    "response",
                    vec![
                        status,
                        typed(Value::String(
                            if name == "html" {
                                "text/html"
                            } else {
                                "text/plain"
                            }
                            .into(),
                        )),
                        empty(),
                        args[0].clone(),
                    ],
                    crate::VecMap::new(),
                    span,
                )?
            };
            return if name == "plain" {
                Ok(response)
            } else {
                self.content_construct(
                    "Content",
                    "content",
                    vec![response],
                    crate::VecMap::new(),
                    span,
                )
            };
        }
        if name != "response" {
            return Err(fail(self));
        }
        if args.len() == 4 {
            return self.content_construct(
                "Response",
                "response",
                args.to_vec(),
                keywords.clone(),
                span,
            );
        }
        if keywords.keys().any(|n| n != "header") {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "This response keyword signature is not implemented.",
            ));
        }
        let header = keywords.get("header").cloned().unwrap_or_else(empty);
        if !header.matches(&string_map()) {
            return Err(self.error(
                span,
                "UnexpectedType",
                "The response header requires map[str,str].",
            ));
        }
        let status = typed(data("Status", "ok", vec![]));
        match args {
            [text] if text.matches(&Type::Str) => self.content_construct(
                "Response",
                "response",
                vec![
                    status,
                    typed(Value::String("text/html".into())),
                    header,
                    text.clone(),
                ],
                crate::VecMap::new(),
                span,
            ),
            [s, text] if s.matches(&named("Status")) && text.matches(&Type::Str) => self
                .content_construct(
                    "Response",
                    "response",
                    vec![
                        s.clone(),
                        typed(Value::String("text/plain".into())),
                        header,
                        text.clone(),
                    ],
                    crate::VecMap::new(),
                    span,
                ),
            [file] if file.matches(&Type::Loc) => {
                let extension = self.field_result(file, "extension", span)?;
                let mime = if let Value::Map(entries) = mime_types() {
                    entries
                        .into_iter()
                        .find(|(k, _)| k.equal(&extension.value).unwrap_or(false))
                        .map(|(_, v)| v)
                        .unwrap_or(Value::String("text/plain".into()))
                } else {
                    unreachable!()
                };
                self.content_construct(
                    "Response",
                    "fileResponse",
                    vec![file.clone(), typed(mime), header],
                    crate::VecMap::new(),
                    span,
                )
            }
            [value, format]
                if format.matches(&Type::Function(
                    Shared::from(Type::Str),
                    vec![Type::Value].into(),
                )) =>
            {
                let mut options = crate::VecMap::new();
                options.insert("formatter".into(), format.clone());
                self.content_construct(
                    "Response",
                    "jsonResponse",
                    vec![status, header, value.clone()],
                    options,
                    span,
                )
            }
            [value] => self.content_construct(
                "Response",
                "jsonResponse",
                vec![status, header, value.clone()],
                crate::VecMap::new(),
                span,
            ),
            _ => Err(self.semantic("This Content response signature is not implemented.", span)),
        }
    }
}
pub(super) fn display(value: &Value) -> Option<Display> {
    #[cfg(feature = "browser-content")]
    {
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = value
        else {
            return None;
        };
        if datatype != "Content" || constructor != "content" || fields.len() != 1 {
            return None;
        }
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = &fields[0]
        else {
            return None;
        };
        if datatype != "Response" || constructor != "response" {
            return None;
        }
        let [_, Value::String(mime), _, Value::String(text)] = fields.as_slice() else {
            return None;
        };
        if !matches!(mime.as_str(), "text/html" | "text/plain") {
            return None;
        }
        Some(Display {
            mime_type: mime.clone(),
            content: text.clone(),
        })
    }
    #[cfg(not(feature = "browser-content"))]
    {
        let _ = value;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_exports_accept_typed_callable_bindings() {
        let mut session = Session::new();
        for code in [
            "import Content;",
            "(bool(){Request(str) make=get;return make(\"/\").path==\"/\";})();",
            "(bool(){Response(str) make=plain;return make(\"x\").content==\"x\";})();",
            "(bool(){Request(str,Body) make=post;return make(\"/\",value(type[value] t){return 3;}).content(#int)==3;})();",
            "(bool(){Response(loc,str,map[str,str]) make=fileResponse;return make(|file:///x|,\"custom\",()).mimeType==\"custom\";})();",
            "(bool(){Response(Status,map[str,str],value) make=jsonResponse;return make(ok(),(),3).val==3;})();",
            "(bool(){Content(str) make=html;return make(\"x\").response.content==\"x\";})();",
            "(bool(){int(int) column=normalViewColumn;return column(9)==9;})();",
            "(bool(){Request(str) make=head;return make(\"/\").path==\"/\";})();",
        ] {
            let result = session.evaluate("test:///content-callable", code);
            assert!(result.diagnostic.is_none(), "{code}: {result:?}");
            if !code.starts_with("import ") {
                assert_eq!(result.value.as_deref(), Some("true"), "{code}");
            }
        }
    }

    #[test]
    fn collection_names_keep_their_context() {
        let mut session = Session::new();
        for code in ["import Content;", "import List;", "import Map;"] {
            assert!(session
                .evaluate("test:///content-callable", code)
                .diagnostic
                .is_none());
        }
        for code in [
            "head([1,2])==1;",
            "delete([1,2],0)==[2];",
            "head(\"/\").path==\"/\";",
            "delete(\"/\").path==\"/\";",
        ] {
            let result = session.evaluate("test:///content-callable", code);
            assert!(result.diagnostic.is_none(), "{code}: {result:?}");
            assert_eq!(result.value.as_deref(), Some("true"), "{code}");
        }
    }

    #[test]
    fn native_content_values_have_no_declaration_or_keywords() {
        let value = data("Status", "ok", vec![]);
        assert_eq!(value.display(), "ok()");
        assert_eq!(value.ty(), Type::Named("Status".into()));
        let Value::Data {
            arguments,
            keywords,
            declaration,
            ..
        } = value
        else {
            unreachable!()
        };
        assert!(arguments.is_empty());
        assert!(keywords.is_empty());
        assert!(declaration.is_none());
    }

    #[test]
    fn static_display_keeps_the_existing_payload() {
        let value = data(
            "Content",
            "content",
            vec![data(
                "Response",
                "response",
                vec![
                    data("Status", "ok", vec![]),
                    Value::String("text/html".into()),
                    Value::Map(vec![].into()),
                    Value::String("<p>hello</p>".into()),
                ],
            )],
        );
        #[cfg(feature = "browser-content")]
        {
            let payload = display(&value).unwrap();
            assert_eq!(payload.mime_type, "text/html");
            assert_eq!(payload.content, "<p>hello</p>");
        }
        #[cfg(not(feature = "browser-content"))]
        assert!(display(&value).is_none());
    }
}
