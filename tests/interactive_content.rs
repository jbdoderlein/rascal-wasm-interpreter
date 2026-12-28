use rascal_wasm_interpreter::{Evaluation, Session};

const SOURCE: &str = "test:///interactive-content";

fn success(session: &mut Session, code: &str) -> Evaluation {
    let result = session.evaluate(SOURCE, code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result
}

fn imported() -> Session {
    let mut session = Session::new();
    success(&mut session, "import Content;");
    session
}

#[cfg(not(feature = "browser-salix"))]
#[test]
fn disabled_capture_rejects_before_code_or_module_initialization() {
    use rascal_wasm_interpreter::ModuleSource;

    let mut session = imported();
    success(&mut session, "int writes=0;");
    let modules = [ModuleSource {
        source: "test:///DisabledCapture.rsc".into(),
        code: "module DisabledCapture import Content; int initialized=1/0;".into(),
    }];
    for workspace in [None, Some((modules[0].source.as_str(), modules.as_slice()))] {
        let result =
            session.evaluate_content_with_interrupt(SOURCE, "writes+=1;", workspace, &|| false);
        assert_eq!(result.result.diagnostic.unwrap().kind, "UnsupportedFeature");
        assert!(result.result.preview.is_none());
        assert!(result.result.output.is_empty());
        assert!(session.content_preview().is_none());
    }
    assert_eq!(success(&mut session, "writes;").value.as_deref(), Some("0"));
    let result = success(
        &mut session,
        r#"content("ordinary",Response(Request r){writes+=1;return plain(r.path);});"#,
    );
    assert!(result.preview.is_none());
    assert_eq!(success(&mut session, "writes;").value.as_deref(), Some("0"));
}

#[cfg(feature = "browser-salix")]
mod enabled {
    use super::*;
    use rascal_wasm_interpreter::{ContentResult, ModuleSource};
    use serde_json::{json, Value};
    use std::{cell::Cell, collections::BTreeMap};

    fn capture(session: &mut Session, code: &str) -> String {
        let result = session.evaluate_content_with_interrupt(SOURCE, code, None, &|| false);
        assert!(result.result.diagnostic.is_none(), "{code}: {result:?}");
        result
            .result
            .preview
            .expect("dynamic Content preview")
            .handle
    }

    fn request(session: &mut Session, handle: &str, path: &str) -> ContentResult {
        session.content_request_with_interrupt(handle, path, BTreeMap::new(), &|| false)
    }

    fn body(session: &mut Session, handle: &str, path: &str) -> String {
        let result = request(session, handle, path);
        assert!(result.diagnostic.is_none(), "{result:?}");
        result.response.expect("callback response").body
    }

    fn host_error(result: ContentResult, kind: &str) {
        assert!(result.response.is_none(), "{result:?}");
        let diagnostic = result.diagnostic.expect("host diagnostic");
        assert_eq!(diagnostic.kind, kind, "{diagnostic:?}");
        assert_eq!(diagnostic.location.source, "content:///request");
    }

    fn install_factory(session: &mut Session) {
        // Reference: Content.rsc defines dynamic Content and typed Request callbacks.
        success(
            session,
            r#"Content customContent() {
          int count=0;
          return content("app",Response(Request r){count+=1;return plain("<count>:<r.path>");},title="Counter");
        }"#,
        );
    }

    #[test]
    fn captured_factory_survives_commands_and_collection() {
        let mut session = imported();
        install_factory(&mut session);
        let handle = capture(&mut session, "customContent();");
        assert_eq!(handle, "p1");
        let preview = session.content_preview().unwrap();
        assert_eq!(preview.application_id, "app");
        assert_eq!(preview.title, "Counter");
        assert_eq!(
            serde_json::to_value(&preview).unwrap(),
            json!({
                "handle":"p1", "applicationId":"app", "title":"Counter"
            })
        );
        assert_eq!(body(&mut session, &handle, "/"), "1:/");
        for code in ["int local=7;", "[1,2,3];", "local+=1;", "local;"] {
            assert!(success(&mut session, code).preview.is_none());
        }
        assert_eq!(body(&mut session, &handle, "/app/init"), "2:/app/init");
        assert_eq!(success(&mut session, "local;").value.as_deref(), Some("8"));
    }

    #[test]
    fn ordinary_and_static_results_do_not_capture_or_replace() {
        let mut session = imported();
        install_factory(&mut session);
        assert!(success(&mut session, "customContent();").preview.is_none());
        assert!(session.content_preview().is_none());
        let handle = capture(&mut session, "customContent();");
        for code in ["42;", r#"html("static");"#, r#"plainText("static");"#] {
            let result = session.evaluate_content_with_interrupt(SOURCE, code, None, &|| false);
            assert!(result.result.diagnostic.is_none(), "{result:?}");
            assert!(result.result.preview.is_none());
            assert_eq!(session.content_preview().unwrap().handle, handle);
        }
        assert_eq!(body(&mut session, &handle, "/"), "1:/");
    }

    #[test]
    fn replacement_disposal_and_reset_expire_tokens_without_reuse() {
        let mut session = imported();
        success(&mut session, "int calls=0;");
        let factory = r#"content("same",Response(Request r){calls+=1;return plain("called");});"#;
        let first = capture(&mut session, factory);
        let second = capture(&mut session, factory);
        assert_ne!(first, second);
        host_error(request(&mut session, &first, "/"), "ExpiredPreview");
        assert!(!session.dispose_content(&first));
        assert!(session.dispose_content(&second));
        assert!(!session.dispose_content(&second));
        assert!(session.content_preview().is_none());
        host_error(request(&mut session, &second, "/"), "ExpiredPreview");
        assert_eq!(success(&mut session, "calls;").value.as_deref(), Some("0"));
        let before_reset = capture(&mut session, factory);
        session.reset();
        assert!(session.content_preview().is_none());
        host_error(request(&mut session, &before_reset, "/"), "ExpiredPreview");
        success(&mut session, "import Content;");
        let after_reset = capture(
            &mut session,
            r#"content("same",Response(Request r){return plain("new");});"#,
        );
        for expired in [&first, &second, &before_reset] {
            assert_ne!(expired, &after_reset);
            host_error(request(&mut session, expired, "/"), "ExpiredPreview");
        }
        assert_eq!(body(&mut session, &after_reset, "/"), "new");
    }

    #[test]
    fn disposal_preserves_values_reachable_from_repl_bindings() {
        let mut session = imported();
        install_factory(&mut session);
        success(&mut session, "Content saved=customContent();");
        let handle = capture(&mut session, "saved;");
        assert_eq!(body(&mut session, &handle, "/"), "1:/");
        assert!(session.dispose_content(&handle));
        assert_eq!(
            success(&mut session, r#"saved.callback(get("/")).content;"#)
                .value
                .as_deref(),
            Some(r#""2:/""#)
        );
        let renewed = capture(&mut session, "saved;");
        assert_eq!(body(&mut session, &renewed, "/"), "3:/");
    }

    #[test]
    fn typed_request_preserves_parameters_headers_status_and_output() {
        let mut session = imported();
        success(&mut session, "import IO;");
        let handle = capture(
            &mut session,
            r#"content("app",Response(Request r){
          println("callback");
          return response(created(),"text/plain",("X-Test":"yes"),r.parameters["payload"]);
        });"#,
        );
        let payload = "\"; int injected=1; //\n\\<script>é";
        let result = session.content_request_with_interrupt(
            &handle,
            "/app/msg",
            BTreeMap::from([("payload".into(), payload.into())]),
            &|| false,
        );
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.output, "callback\n");
        let response = result.response.unwrap();
        assert_eq!(response.status, "created");
        assert_eq!(response.mime_type, "text/plain");
        assert_eq!(
            response.header,
            BTreeMap::from([("X-Test".into(), "yes".into())])
        );
        assert_eq!(response.body, payload);
        let serialized = serde_json::to_value(&response).unwrap();
        assert_eq!(serialized["mimeType"], "text/plain");
        assert_eq!(
            session
                .evaluate(SOURCE, "injected;")
                .diagnostic
                .unwrap()
                .kind,
            "UndeclaredVariable"
        );
    }

    #[test]
    fn json_response_uses_default_options_and_a_json_body_string() {
        let mut session = imported();
        let handle = capture(
            &mut session,
            r#"content("app",Response(Request r){
          return jsonResponse(ok(),("X-Test":"json"),("text":"quote\"\n", "values":[true, false], "safe":9007199254740991, "negative":-9007199254740991));
        });"#,
        );
        let result = request(&mut session, &handle, "/");
        assert!(result.diagnostic.is_none(), "{result:?}");
        let response = result.response.unwrap();
        assert_eq!(response.status, "ok");
        assert_eq!(response.mime_type, "application/json");
        assert_eq!(response.header["X-Test"], "json");
        assert_eq!(
            serde_json::from_str::<Value>(&response.body).unwrap(),
            json!({
                "text":"quote\"\n", "values":[true,false],
                "safe":9007199254740991_i64, "negative":-9007199254740991_i64
            })
        );
        assert!(serde_json::to_value(&response).unwrap()["body"].is_string());
    }

    #[test]
    fn unsupported_responses_revoke_the_preview_after_completed_writes() {
        // Reference: Content.rsc lists these Response options. D18 limits host encoding.
        let mut failures = Vec::new();
        for response in [
            "response(|file:///not-read.txt|)",
            "jsonResponse(ok(),(),1,formatter=str(value v){return \"custom\";})",
            "jsonResponse(ok(),(),1,dateTimeFormat=\"yyyy\")",
            "jsonResponse(ok(),(),1,explicitConstructorNames=true)",
            "jsonResponse(ok(),(),1,explicitDataTypes=true)",
            "jsonResponse(ok(),(),1,dateTimeAsInt=false)",
            "jsonResponse(ok(),(),1,rationalsAsString=true)",
            "jsonResponse(ok(),(),1,fileLocationsAsPathOnly=false)",
            "jsonResponse(ok(),(),(\"nested\":[1.5]))",
            "jsonResponse(ok(),(),[9007199254740992])",
            "jsonResponse(ok(),(),[ -9007199254740992 ])",
        ] {
            let mut session = imported();
            success(&mut session, "int writes=0;");
            let handle = capture(
                &mut session,
                &format!("content(\"app\",Response(Request r){{writes+=1;return {response};}});"),
            );
            let result = request(&mut session, &handle, "/");
            assert!(result.response.is_none(), "{response}: {result:?}");
            let diagnostic = result.diagnostic.expect("unsupported response diagnostic");
            if diagnostic.kind != "UnsupportedOperation"
                || diagnostic.location.source != "content:///request"
            {
                failures.push(format!("{response}: {diagnostic:?}"));
            }
            assert!(session.content_preview().is_none(), "{response}");
            host_error(request(&mut session, &handle, "/"), "ExpiredPreview");
            assert_eq!(
                success(&mut session, "writes;").value.as_deref(),
                Some("1"),
                "{response}"
            );
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn paths_and_parameters_are_passed_as_data_without_source_interpolation() {
        let mut session = imported();
        success(&mut session, "int calls=0;");
        success(&mut session, "int writes=0;");
        let handle = capture(
            &mut session,
            r#"content("app",Response(Request r){
              calls+=1;assert r.parameters["payload"]==r.path;return plain(r.path);
            });"#,
        );
        for path in [
            "relative",
            "/other/init",
            "\"); writes=99; int injected=1; //\n\\<script>é",
        ] {
            let result = session.content_request_with_interrupt(
                &handle,
                path,
                BTreeMap::from([("payload".into(), path.into())]),
                &|| false,
            );
            assert!(result.diagnostic.is_none(), "{path}: {result:?}");
            assert_eq!(result.response.unwrap().body, path);
        }
        assert_eq!(success(&mut session, "calls;").value.as_deref(), Some("3"));
        assert_eq!(success(&mut session, "writes;").value.as_deref(), Some("0"));
        assert_eq!(
            session
                .evaluate(SOURCE, "injected;")
                .diagnostic
                .unwrap()
                .kind,
            "UndeclaredVariable"
        );
    }

    #[test]
    fn interrupted_callback_preserves_writes_and_revokes_the_preview() {
        for sticky in [false, true] {
            let mut session = imported();
            success(&mut session, "int writes=0;");
            let handle = capture(
                &mut session,
                r#"content("app",Response(Request r){
              writes+=1;while(true){writes+=0;}return plain("");
            });"#,
            );
            let polls = Cell::new(0usize);
            let result =
                session.content_request_with_interrupt(&handle, "/", BTreeMap::new(), &|| {
                    polls.set(polls.get() + 1);
                    if sticky {
                        polls.get() >= 30000
                    } else {
                        polls.get() == 30000
                    }
                });
            assert!(result.response.is_none());
            let diagnostic = result.diagnostic.unwrap();
            assert_eq!(diagnostic.kind, "Interrupted");
            assert_eq!(diagnostic.location.source, SOURCE);
            assert!(diagnostic.location.length > 0);
            assert!(session.content_preview().is_none());
            host_error(request(&mut session, &handle, "/"), "ExpiredPreview");
            assert_eq!(success(&mut session, "writes;").value.as_deref(), Some("1"));
            assert_eq!(success(&mut session, "2+3;").value.as_deref(), Some("5"));
        }
    }

    #[test]
    fn callback_error_keeps_the_application_and_its_original_source() {
        // REPLContentServer.serve answers with the error, and the next request calls the callback.
        let mut session = imported();
        success(&mut session, "int writes=0;");
        let handle = capture(
            &mut session,
            r#"content("app",Response(Request r){
              writes+=1;return plain("<writes/(writes-1)>");
            });"#,
        );
        success(&mut session, "42;");
        let result = request(&mut session, &handle, "/");
        assert!(result.response.is_none());
        assert!(result.retained);
        let diagnostic = result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "ArithmeticException");
        assert_eq!(diagnostic.location.source, SOURCE);
        assert!(diagnostic.location.length > 0);
        assert!(session.content_preview().is_some());
        assert_eq!(body(&mut session, &handle, "/"), "2");
        assert_eq!(success(&mut session, "writes;").value.as_deref(), Some("2"));
    }

    #[test]
    fn callback_with_an_unresolved_break_keeps_the_application() {
        let mut session = imported();
        let handle = capture(
            &mut session,
            r#"content("app",Response(Request r){return plain("<while(true) {break outside;>never<}>");});"#,
        );
        for _ in 0..2 {
            let result = request(&mut session, &handle, "/");
            assert!(result.response.is_none(), "{result:?}");
            let diagnostic = result.diagnostic.expect("break has no target");
            assert_eq!(diagnostic.kind, "UnexpectedControlFlow");
            assert_eq!(diagnostic.location.source, SOURCE);
            assert_eq!(diagnostic.location.offset, 0);
            assert!(session.content_preview().is_some());
        }
    }

    fn modules(count: i32) -> Vec<ModuleSource> {
        vec![ModuleSource {
            source: "test:///PreviewModule.rsc".into(),
            code: format!(
                r#"module PreviewModule
import Content;
int calls={count};
int count()=calls;
Content customContent()=content("app",Response(Request r){{calls+=1;return plain("<calls>");}});
"#
            ),
        }]
    }

    #[test]
    fn successful_reload_disposes_before_the_new_command() {
        let mut session = Session::new();
        let old = modules(0);
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "customContent();",
            Some((&old[0].source, &old)),
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        let handle = result.result.preview.unwrap().handle;
        assert_eq!(body(&mut session, &handle, "/"), "1");
        let new = modules(100);
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "count();",
            Some((&new[0].source, &new)),
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.result.value.as_deref(), Some("100"));
        assert!(session.content_preview().is_none());
        host_error(request(&mut session, &handle, "/"), "ExpiredPreview");
    }

    #[test]
    fn failed_reload_pauses_without_calling_or_losing_the_old_callback() {
        let mut session = Session::new();
        let valid = modules(0);
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "customContent();",
            Some((&valid[0].source, &valid)),
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        let handle = result.result.preview.unwrap().handle;
        assert_eq!(body(&mut session, &handle, "/"), "1");
        let mut broken = modules(100);
        broken[0].code.push_str("\nint broken=1/0;");
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "count();",
            Some((&broken[0].source, &broken)),
            &|| false,
        );
        assert!(result.result.diagnostic.is_some(), "{result:?}");
        host_error(request(&mut session, &handle, "/"), "PreviewPaused");
        assert_eq!(session.content_preview().unwrap().handle, handle);
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "count();",
            Some((&valid[0].source, &valid)),
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.result.value.as_deref(), Some("1"));
        assert_eq!(body(&mut session, &handle, "/"), "2");
    }

    #[test]
    fn original_counter_boot_init_and_one_increment_use_the_host_api() {
        let suite: Value = serde_json::from_str(include_str!(
            "../experiments/content-runtime/counter-source.json"
        ))
        .unwrap();
        let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
        let active = &modules
            .iter()
            .find(|module| module.code.contains("module salix::demo::basic::Counter\n"))
            .expect("original Counter module")
            .source;
        let mut session = Session::new();
        let polls = Cell::new(0usize);
        let interrupt = || {
            polls.set(polls.get() + 1);
            polls.get() > 30_000_000
        };
        let result = session.evaluate_content_with_interrupt(
            SOURCE,
            "counterWebApp();",
            Some((active, &modules)),
            &interrupt,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        let preview = result.result.preview.unwrap();
        assert_eq!(preview.application_id, "root");
        let mut call = |path: &str, parameters| {
            polls.set(0);
            let result = session.content_request_with_interrupt(
                &preview.handle,
                path,
                parameters,
                &interrupt,
            );
            assert!(result.diagnostic.is_none(), "{path}: {result:?}");
            let response = result.response.unwrap();
            assert_eq!(response.status, "ok");
            response
        };
        let page = call("/", BTreeMap::new());
        assert_eq!(page.mime_type, "text/html");
        assert!(page.body.contains("/salix/salix.js"));
        let initial = call("/root/init", BTreeMap::new());
        assert_eq!(initial.mime_type, "application/json");
        let initial: Value = serde_json::from_str(&initial.body).unwrap();
        let expected: Value = serde_json::from_str(include_str!(
            "../experiments/browser-adapter-study/initial.json"
        ))
        .unwrap();
        assert_eq!(initial, expected);
        let handler = &initial["patch"]["patches"][0]["edits"][0]["handler"]["handle"];
        assert_eq!(handler["maps"], json!([]));
        // Reference: Core.toMaps accepts a string. Counter needs no mapper field.
        let payload = json!({"type":"nothing", "id":handler["id"]});
        let changed = call(
            "/root/msg",
            BTreeMap::from([("payload".into(), payload.to_string())]),
        );
        assert_eq!(changed.mime_type, "application/json");
        let changed: Value = serde_json::from_str(&changed.body).unwrap();
        let expected: Value = serde_json::from_str(include_str!(
            "../experiments/browser-adapter-study/increment.json"
        ))
        .unwrap();
        assert_eq!(changed, expected);
    }
}
