use rascal_wasm_interpreter::{
    ResourceError, ResourceReader, ResourceRequest, Session, MAX_RESOURCE_BYTES,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

struct Files {
    calls: Rc<RefCell<Vec<ResourceRequest>>>,
    files: BTreeMap<String, Vec<u8>>,
}
impl ResourceReader for Files {
    fn read(
        &self,
        request: &ResourceRequest,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        self.calls.borrow_mut().push(request.clone());
        self.files
            .get(&request.path.join("/"))
            .cloned()
            .ok_or(ResourceError::NotFound)
    }
}
fn session() -> (Session, Rc<RefCell<Vec<ResourceRequest>>>) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut session = Session::new();
    session.set_resource_reader(Files {
        calls: calls.clone(),
        files: [
            ("hello.txt".into(), "hello".as_bytes().to_vec()),
            ("a b.txt".into(), "A😀B\r\n".as_bytes().to_vec()),
            ("bom.txt".into(), b"\xef\xbb\xbfhello".to_vec()),
            ("empty.txt".into(), vec![]),
            ("bad.txt".into(), b"123".to_vec()),
            ("invalid.txt".into(), vec![0xff]),
            ("huge.txt".into(), vec![b'x'; MAX_RESOURCE_BYTES + 1]),
        ]
        .into(),
    });
    (session, calls)
}
fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///resources", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(result.value.as_deref(), Some(expected), "{code}");
}
fn setup(session: &mut Session) {
    for code in ["import IO;", "import Exception;"] {
        assert!(session.evaluate("test:///setup", code).diagnostic.is_none());
    }
}

#[test]
fn memory_files_match_reference_io_and_reset() {
    let reference: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/checker-feasibility/checker-memory-jvm.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in reference["ioCases"].as_array().unwrap() {
        let command = case["command"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        let result = session.evaluate("test:///memory", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            expected,
            "{command}"
        );
    }
    value(
        &mut session,
        "!exists(|memory://other/src/sub/Tiny.rsc|);",
        "true",
    );
    value(
        &mut session,
        r#"{loc f=|memory://checker-io/deep/dir/Tiny.rsc|; writeFile(f, "A", "😀", "B"); readFile(f(1,1)) == "😀" && isDirectory(f.parent);}"#,
        "true",
    );
    session.reset();
    setup(&mut session);
    value(
        &mut session,
        "isDirectory(|memory://checker-io/|) && !exists(|memory://checker-io/src|);",
        "true",
    );
}

#[test]
fn bundled_source_reads_use_the_module_location_and_region() {
    let (mut session, calls) = session();
    setup(&mut session);
    let source = include_str!("../stdlib/lang/rascal/tests/concrete/Locations.rsc");
    let heading = "module lang::rascal::tests::concrete::Locations";
    let start = source.find(heading).unwrap();
    let offset = source[..start].chars().count();
    value(
        &mut session,
        &format!(
            "readFile(|stdlib:///lang/rascal/tests/concrete/Locations.rsc|({offset},{}));",
            heading.len()
        ),
        &format!("{heading:?}"),
    );
    value(
        &mut session,
        "(bool(){try {readFile(|stdlib:///missing.rsc|);} catch PathNotFound(loc at): return at == |stdlib:///missing.rsc|; return false;})();",
        "true",
    );
    assert!(calls.borrow().is_empty());
}

#[test]
fn project_text_is_read_on_demand_with_decoded_paths_and_regions() {
    let (mut session, calls) = session();
    setup(&mut session);
    assert!(calls.borrow().is_empty());
    value(&mut session, "str path = \"a b.txt\";", "\"a b.txt\"");
    value(
        &mut session,
        "readFile(|project://sample/| + path) == \"A😀B\\r\\n\";",
        "true",
    );
    assert_eq!(calls.borrow()[0].path, ["a b.txt"]);
    assert_eq!(calls.borrow()[0].uri, "project://sample/a%20b.txt");
    value(
        &mut session,
        "readFile(|project://sample/a%20b.txt|(1,1)) == \"😀\";",
        "true",
    );
    value(
        &mut session,
        "readFile(|project://sample/bom.txt|, charset=\"UTF-8\", inferCharset=false);",
        "\"hello\"",
    );
    value(
        &mut session,
        "readFile(|project://sample/empty.txt|);",
        "\"\"",
    );
    session.reset();
    setup(&mut session);
    value(
        &mut session,
        "readFile(|project://sample/hello.txt|);",
        "\"hello\"",
    );
}

#[test]
fn file_parsing_keeps_project_and_explicit_origin_locations() {
    let (mut session, _) = session();
    setup(&mut session);
    for code in [
        "import ParseTree;",
        "lexical Word = [a-z]+;",
        "start syntax Text = Word;",
    ] {
        let result = session.evaluate("test:///grammar", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    value(
        &mut session,
        "parse(#Text,|project://sample/hello.txt|).src.top == |project://sample/hello.txt|;",
        "true",
    );
    value(
        &mut session,
        "\"<parse(#Text,|project://sample/hello.txt|)>\";",
        "\"hello\"",
    );
    value(&mut session, "parser(#Text)(|project://sample/hello.txt|, |project://sample/hello.txt|).src.top == |project://sample/hello.txt|;", "true");
    value(&mut session, "(bool(){try {parse(#Text,|project://sample/bad.txt|);} catch ParseError(loc at): return at.top == |project://sample/bad.txt|; return false;})();", "true");
    value(&mut session, "(bool(){try {parse(#Text,|project://sample/missing.txt|);} catch IO(str _): return true; return false;})();", "true");
    let result = session.evaluate(
        "test:///badparse",
        "parse(#Text,|project://sample/bad.txt|);",
    );
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "ParseError");
    assert_eq!(error.location.source, "project://sample/bad.txt");
    assert_eq!(error.location.offset, 0);
}

#[test]
fn missing_files_are_catchable_and_invalid_paths_do_not_read() {
    let (mut session, calls) = session();
    setup(&mut session);
    value(&mut session, "(bool(){try {readFile(|project://sample/missing.txt|);} catch PathNotFound(loc at): return at == |project://sample/missing.txt|; return false;})();", "true");
    let before = calls.borrow().len();
    for code in [
        "readFile(|project://sample/../secret|);",
        "readFile(|project://sample/%2e%2e/secret|);",
        "readFile(|project://sample/a%2Fb/../secret|);",
        "readFile(|https://example.org/file|);",
        "readFile(|project://sample/a?x=1|);",
    ] {
        let result = session.evaluate("test:///invalid", code);
        assert_eq!(
            result.diagnostic.unwrap().kind,
            "UnsupportedOperation",
            "{code}"
        );
    }
    assert_eq!(calls.borrow().len(), before);
    assert_eq!(
        session
            .evaluate("test:///bounded", "readFile(|project://sample/huge.txt|);")
            .diagnostic
            .unwrap()
            .kind,
        "ResourceLimit"
    );
}

#[test]
fn interrupted_read_keeps_prior_effects_without_replaying() {
    struct Stop(Rc<Cell<bool>>);
    impl ResourceReader for Stop {
        fn read(
            &self,
            _: &ResourceRequest,
            _: &dyn Fn() -> bool,
        ) -> Result<Vec<u8>, ResourceError> {
            self.0.set(true);
            Err(ResourceError::Interrupted)
        }
    }
    let stopped = Rc::new(Cell::new(false));
    let mut session = Session::new();
    setup(&mut session);
    session.set_resource_reader(Stop(stopped.clone()));
    value(&mut session, "int before=0;", "0");
    value(&mut session, "int after=0;", "0");
    let result = session.evaluate_with_interrupt(
        "test:///interrupt",
        "{before+=1; println(\"before\"); readFile(|project://sample/hello.txt|); after+=1;}",
        &|| stopped.get(),
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(result.output, "before\n");
    stopped.set(false);
    value(&mut session, "<before,after>;", "<1,0>");
}

#[test]
fn selected_file_reads_match_the_pinned_jvm_values_and_exception_payloads() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("experiments/project-resources/reference");
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(directory.join("cases.json")).unwrap())
            .unwrap();
    let fixture = directory.join("fixtures");
    let source = "test:///ResourceGrammar.rsc";
    let modules = [rascal_wasm_interpreter::ModuleSource {
        source: source.into(),
        code: std::fs::read_to_string(fixture.join("ResourceGrammar.rsc")).unwrap(),
    }];
    let mut session = Session::new();
    session.set_resource_reader(
        rascal_wasm_interpreter::ProjectFileReader::new(
            [("resource-reference".into(), fixture)].into(),
        )
        .unwrap(),
    );
    for command in ["import IO;", "import Exception;", "import ParseTree;"] {
        let result = session.evaluate_workspace_with_interrupt(
            "test:///setup",
            command,
            source,
            &modules,
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
    }
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let command = case["command"].as_str().unwrap().trim_end_matches(';');
        let code = if let Some(expected) = case["expected"].as_str() {
            format!("(bool(){{try {{value actual={command}; return actual=={expected};}} catch RuntimeException caught: return caught=={expected};}})();")
        } else if let Some(constructor) = case["expectedConstructor"].as_str() {
            format!("(bool(){{try {{{command}; return false;}} catch RuntimeException caught: return caught is {constructor};}})();")
        } else {
            command.into()
        };
        // General schemes remain unsupported, not approximate reads.
        if matches!(name, "read-unsupported" | "parse-unsupported") {
            let result = session.evaluate("test:///unsupported", command);
            assert_eq!(
                result.diagnostic.unwrap().kind,
                "UnsupportedOperation",
                "{name}"
            );
        } else if let Some(error) = case["expectedError"].as_str() {
            let result = session.evaluate("test:///reference-error", &code);
            assert_eq!(result.diagnostic.unwrap().kind, error, "{name}");
        } else {
            value(&mut session, &code, "true");
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_files_use_the_host_when_the_session_enables_access() {
    use std::{fs, path::PathBuf, time::SystemTime};

    struct TempDirectory(PathBuf);

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let nonce = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let directory = TempDirectory(std::env::temp_dir().join(format!(
        "rascal-native-files-{}-{nonce}",
        std::process::id()
    )));
    fs::create_dir(&directory.0).unwrap();
    let path = directory
        .0
        .to_str()
        .unwrap()
        .replace('\\', "/")
        .replace(' ', "%20");
    let slash = if path.starts_with('/') { "" } else { "/" };
    let root = format!("file://{slash}{path}");
    let file = format!("|{root}/sub/some%20file.txt|");

    let mut session = Session::new();
    setup(&mut session);
    let result = session.evaluate("test:///native-files", &format!("readFile({file});"));
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");

    session.set_native_file_access(true);
    value(
        &mut session,
        &format!("{{ loc file = {file}; writeFile(file, \"A😀B\"); appendToFile(file, \"C\"); readFile(file(1,2)); }}"),
        "\"😀B\"",
    );
    let on_disk = fs::read(directory.0.join("sub/some file.txt")).unwrap();
    assert!(on_disk.ends_with("A😀BC".as_bytes()));

    value(
        &mut session,
        &format!("{{ loc dir = |{root}/sub|; exists(dir) && isDirectory(dir) && isFile({file}) && dir.ls? && dir.ls == [{file}] && listEntries(dir) == [\"some file.txt\"]; }}"),
        "true",
    );
    value(
        &mut session,
        &format!("{{ setLastModified({file}, $2024-01-02T03:04:05.000+00:00$); lastModified({file}) == $2024-01-02T03:04:05.000+00:00$; }}"),
        "true",
    );

    for code in ["import ValueIO;", "import lang::json::IO;"] {
        assert!(session
            .evaluate("test:///native-files", code)
            .diagnostic
            .is_none());
    }
    value(
        &mut session,
        &format!("{{ loc f = |{root}/value.rv|; writeBinaryValueFile(f, [1,2,3]); readBinaryValueFile(#list[int], f); }}"),
        "[1,2,3]",
    );
    value(
        &mut session,
        &format!(
            "{{ loc f = |{root}/value.json|; writeJSON(f, [1,2,3]); readJSON(#list[int], f); }}"
        ),
        "[1,2,3]",
    );

    session.reset();
    setup(&mut session);
    value(&mut session, &format!("readFile({file});"), "\"A😀BC\"");
    value(
        &mut session,
        &format!("{{ remove(|{root}/sub|); !exists({file}); }}"),
        "true",
    );
    assert!(!directory.0.join("sub").exists());
    let missing = session.evaluate("test:///native-files", &format!("readFile({file});"));
    assert_eq!(missing.diagnostic.unwrap().kind, "PathNotFound");

    session.set_native_file_access(false);
    let disabled = session.evaluate(
        "test:///native-files",
        &format!("writeFile({file}, \"denied\");"),
    );
    assert_eq!(disabled.diagnostic.unwrap().kind, "UnsupportedOperation");
    assert!(!directory.0.join("sub").exists());
}
