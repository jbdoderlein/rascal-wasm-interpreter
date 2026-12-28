//! Retain one Content callback and invoke it through the existing evaluator.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPreview {
    pub handle: String,
    pub application_id: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentResponse {
    pub status: String,
    pub mime_type: String,
    pub header: BTreeMap<String, String>,
    pub body: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ContentResult {
    pub response: Option<ContentResponse>,
    pub output: String,
    pub diagnostic: Option<Diagnostic>,
    /// The application can receive the next request, also after an error in its callback.
    pub retained: bool,
}

pub(super) struct Attachment {
    preview: ContentPreview,
    scope: usize,
    environment: modules::ModuleEnvironment,
    source: Arc<Source>,
}

fn diagnostic(kind: &str, message: &str) -> Diagnostic {
    Diagnostic::at(
        &Source::new("content:///request", ""),
        Span { start: 0, end: 0 },
        kind,
        message,
    )
}

impl Session {
    /// Capture a dynamic Content result when the interactive feature is enabled.
    pub fn evaluate_content_with_interrupt(
        &mut self,
        source: &str,
        code: &str,
        workspace: Option<(&str, &[ModuleSource])>,
        interrupt: &dyn Fn() -> bool,
    ) -> WorkspaceEvaluation {
        if !cfg!(feature = "browser-salix") {
            return WorkspaceEvaluation {
                module: None,
                result: Evaluation {
                    preview: None,
                    display: None,
                    value: None,
                    output: String::new(),
                    diagnostic: Some(diagnostic(
                        "UnsupportedFeature",
                        "Interactive Content requires the browser-salix feature.",
                    )),
                },
            };
        }
        self.capture_content = true;
        let result = if let Some((active, sources)) = workspace {
            self.evaluate_workspace_with_interrupt(source, code, active, sources, interrupt)
        } else {
            WorkspaceEvaluation {
                module: None,
                result: self.evaluate_with_interrupt(source, code, interrupt),
            }
        };
        self.capture_content = false;
        result
    }

    pub fn content_preview(&self) -> Option<ContentPreview> {
        self.content_attachment.as_ref().map(|a| a.preview.clone())
    }

    pub(super) fn dispose_current_content(&mut self) {
        self.content_attachment = None;
        self.content_paused = false;
        self.scopes.set_content_root(None);
    }

    /// Remove the host root. Other Rascal references keep their normal ownership.
    pub fn dispose_content(&mut self, handle: &str) -> bool {
        if self
            .content_attachment
            .as_ref()
            .is_none_or(|a| a.preview.handle != handle)
        {
            return false;
        }
        self.dispose_current_content();
        self.scopes.collect();
        true
    }

    pub fn content_request_with_interrupt(
        &mut self,
        handle: &str,
        path: &str,
        parameters: BTreeMap<String, String>,
        interrupt: &dyn Fn() -> bool,
    ) -> ContentResult {
        let failure = |kind, message| ContentResult {
            response: None,
            output: String::new(),
            diagnostic: Some(diagnostic(kind, message)),
            retained: kind == "PreviewPaused",
        };
        if !cfg!(feature = "browser-salix") {
            return failure(
                "UnsupportedFeature",
                "Interactive Content requires the browser-salix feature.",
            );
        }
        let Some(attachment) = &self.content_attachment else {
            return failure("ExpiredPreview", "The preview attachment has expired.");
        };
        if attachment.preview.handle != handle {
            return failure("ExpiredPreview", "The preview attachment has expired.");
        }
        if self.content_paused {
            return failure(
                "PreviewPaused",
                "A failed module load has paused this preview.",
            );
        }
        let scope = attachment.scope;
        let environment = attachment.environment.clone();
        let source = attachment.source.clone();
        let content = self.scopes.get(scope).bindings["content"].clone();
        let saved = self.replace_environment(environment.clone());
        let saved_repl = self.repl_environment.replace(environment);
        let mut e = Evaluator {
            session: self,
            source,
            interrupt,
            scope,
            output: String::new(),
            depth: 0,
            stack_base: stack_address(),
            loops: 0,
            type_bindings: crate::VecMap::new(),
            dynamic_type_bindings: crate::VecMap::new(),
            function_name: None,
            current_span: Span { start: 0, end: 0 },
            literal_span: None,
            accumulators: Vec::new(),
            control_labels: Vec::new(),
            visits: Vec::new(),
        };
        let span = Span { start: 0, end: 0 };
        let mut retained = false;
        let result = (|| {
            e.check(span)?;
            let callback = e.field_result(
                &TypedValue {
                    value: content.value,
                    ty: content.ty,
                },
                "callback",
                span,
            )?;
            let request = e.content_construct(
                "Request",
                "get",
                vec![TypedValue::plain(Value::String(path.into()))],
                crate::VecMap::from([(
                    "parameters".into(),
                    TypedValue::plain(Value::Map(
                        parameters
                            .into_iter()
                            .map(|(k, v)| (Value::String(k), Value::String(v)))
                            .collect(),
                    )),
                )]),
                span,
            )?;
            let response = e.call(callback, vec![request], span);
            // REPLContentServer.serve answers an error of the callback and keeps the application.
            // After an error of the host, the browser has no reply for a completed event.
            retained = response.is_err() && !super::exceptions::stops(&response);
            let response = response?;
            e.source = Arc::new(Source::new("content:///request", ""));
            e.encode_content_response(&response, span)
        })();
        let output = std::mem::take(&mut e.output);
        let error_source = e.source.clone();
        e.session.replace_environment(saved);
        e.session.repl_environment = saved_repl;
        let response = match result {
            Ok(response) => ContentResult {
                response: Some(response),
                output,
                diagnostic: None,
                retained: true,
            },
            Err(error) => {
                if !retained {
                    e.session.dispose_current_content();
                }
                ContentResult {
                    response: None,
                    output,
                    diagnostic: Some(error.into_diagnostic(&error_source)),
                    retained,
                }
            }
        };
        e.session.scopes.collect_after_request();
        response
    }
}

impl Evaluator<'_> {
    pub(super) fn capture_content_value(
        &mut self,
        value: &TypedValue,
    ) -> Result<Option<ContentPreview>, ExecutionError> {
        if !self.session.capture_content {
            return Ok(None);
        }
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = &value.value
        else {
            return Ok(None);
        };
        if datatype != "Content"
            || constructor != "content"
            || fields.len() != 2
            || self
                .session
                .datatypes
                .get("Content")
                .is_none_or(|d| d.native_origin != Some("Content"))
        {
            return Ok(None);
        }
        let span = self.current_span;
        let Value::String(application_id) = &fields[0] else {
            return Err(self.semantic("The Content application ID requires a string.", span));
        };
        let title = self.field_result(value, "title", span)?;
        let Value::String(title) = title.value else {
            return Err(self.semantic("The Content title requires a string.", span));
        };
        let id = self.session.next_content_id;
        self.session.next_content_id = id
            .checked_add(1)
            .ok_or_else(|| self.semantic("The preview token limit was reached.", span))?;
        let preview = ContentPreview {
            handle: format!("p{id}"),
            application_id: application_id.clone(),
            title,
        };
        self.session.dispose_current_content();
        let scope = self.session.scopes.allocate_detached();
        self.session.scopes.get_mut(scope).bindings.insert(
            "content".into(),
            Binding {
                ty: value.ty.clone(),
                value: value.value.clone(),
                inferred: false,
                callable_declaration: false,
            },
        );
        let attachment = Attachment {
            preview: preview.clone(),
            scope,
            environment: self.session.current_environment(),
            source: self.source.clone(),
        };
        self.session.scopes.set_content_root(Some(scope));
        self.session.content_attachment = Some(attachment);
        Ok(Some(preview))
    }

    fn content_string(
        &mut self,
        value: &TypedValue,
        name: &str,
        span: Span,
    ) -> Result<String, ExecutionError> {
        match self.field_result(value, name, span)?.value {
            Value::String(s) => Ok(s),
            _ => Err(self.semantic("A Content response field requires a string.", span)),
        }
    }

    fn encode_content_response(
        &mut self,
        value: &TypedValue,
        span: Span,
    ) -> Result<ContentResponse, ExecutionError> {
        let Value::Data {
            datatype,
            constructor,
            keywords,
            ..
        } = &value.value
        else {
            return Err(self.semantic("The callback did not return a Content Response.", span));
        };
        if datatype != "Response" || !matches!(constructor.as_str(), "response" | "jsonResponse") {
            return Err(self.semantic(
                "This Content response variant is not supported by the browser host.",
                span,
            ));
        }
        let json = constructor == "jsonResponse";
        if json && keywords.contains_key("formatter") {
            return Err(self.semantic(
                "Custom Content JSON formatters are not supported by the browser host.",
                span,
            ));
        }
        if json {
            for (name, expected) in [
                ("explicitConstructorNames", false),
                ("explicitDataTypes", false),
                ("dateTimeAsInt", true),
                ("rationalsAsString", false),
                ("fileLocationsAsPathOnly", true),
            ] {
                if !matches!(self.field_result(value,name,span)?.value,Value::Boolean(b) if b==expected)
                {
                    return Err(self.semantic(
                        "Non-default Content JSON options are not supported by the browser host.",
                        span,
                    ));
                }
            }
            if self.content_string(value, "dateTimeFormat", span)? != "yyyy-MM-dd'T'HH:mm:ss'Z'" {
                return Err(self.semantic(
                    "Non-default Content JSON date formats are not supported by the browser host.",
                    span,
                ));
            }
        }
        let status = self.field_result(value, "status", span)?;
        let Value::Data {
            datatype,
            constructor,
            fields,
            ..
        } = status.value
        else {
            return Err(self.semantic("The response Status is not supported.", span));
        };
        if datatype != "Status" || !fields.is_empty() {
            return Err(self.semantic("The response Status is not supported.", span));
        }
        let header = self.field_result(value, "header", span)?;
        let Value::Map(entries) = header.value else {
            return Err(self.semantic("The response header requires a map.", span));
        };
        let mut header = BTreeMap::new();
        for (key, value) in entries {
            let (Value::String(key), Value::String(value)) = (key, value) else {
                return Err(self.semantic("Response headers require string keys and values.", span));
            };
            header.insert(key, value);
        }
        let (mime_type, body) = if json {
            let payload = self.field_result(value, "val", span)?;
            self.check_content_payload(&payload.value, 0, span)?;
            (
                "application/json".into(),
                self.content_json(&payload.value, span)?,
            )
        } else {
            (
                self.content_string(value, "mimeType", span)?,
                self.content_string(value, "content", span)?,
            )
        };
        Ok(ContentResponse {
            status: constructor.into(),
            mime_type,
            header,
            body,
        })
    }

    fn check_content_payload(
        &self,
        value: &Value,
        depth: usize,
        span: Span,
    ) -> Result<(), ExecutionError> {
        self.check(span)?;
        if depth > 64 {
            return Err(self.semantic("The Content JSON payload exceeds the nesting limit.", span));
        }
        let unsupported = || {
            self.semantic(
                "This Content JSON payload is not supported by the browser host.",
                span,
            )
        };
        match value {
            Value::Integer(n)
                if n.to_i64().is_some_and(|n| {
                    (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(&n)
                }) =>
            {
                Ok(())
            }
            Value::String(_) | Value::Boolean(_) => Ok(()),
            Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => {
                for v in xs {
                    self.check_content_payload(v, depth + 1, span)?;
                }
                Ok(())
            }
            Value::Map(xs) => {
                for (k, v) in xs {
                    if !matches!(k, Value::String(_)) {
                        return Err(unsupported());
                    }
                    self.check_content_payload(v, depth + 1, span)?;
                }
                Ok(())
            }
            Value::Data {
                fields, keywords, ..
            }
            | Value::Node {
                children: fields,
                keywords,
                ..
            } => {
                for v in fields.iter().chain(keywords.values()) {
                    self.check_content_payload(v, depth + 1, span)?;
                }
                Ok(())
            }
            _ => Err(unsupported()),
        }
    }
}

#[cfg(all(test, feature = "browser-salix"))]
mod tests {
    use super::*;

    #[test]
    fn exhausting_preview_tokens_preserves_the_previous_preview() {
        let mut session = Session::new();
        let source = "test:///preview-limit";
        let result = session.evaluate(source, "import Content;");
        assert!(result.diagnostic.is_none(), "{result:?}");

        let capture = |session: &mut Session, code: &str| {
            session
                .evaluate_content_with_interrupt(source, code, None, &|| false)
                .result
        };
        let original = capture(
            &mut session,
            r#"content("first",Response(Request r){return plain("first");});"#,
        );
        assert!(original.diagnostic.is_none(), "{original:?}");
        let preview = original.preview.expect("first preview");

        session.next_content_id = u64::MAX;
        let result = capture(
            &mut session,
            r#"content("second",Response(Request r){return plain("second");});"#,
        );
        assert!(result.preview.is_none(), "{result:?}");
        assert!(result.value.is_some(), "{result:?}");
        let diagnostic = result.diagnostic.expect("preview token limit");
        assert_eq!(diagnostic.message, "The preview token limit was reached.");
        assert_eq!(diagnostic.location.source, source);
        assert_eq!(session.next_content_id, u64::MAX);
        assert_eq!(session.content_preview().unwrap().handle, preview.handle);
        let response = session.content_request_with_interrupt(
            &preview.handle,
            "/",
            Default::default(),
            &|| false,
        );
        assert!(response.diagnostic.is_none(), "{response:?}");
        assert_eq!(response.response.unwrap().body, "first");
    }
}
