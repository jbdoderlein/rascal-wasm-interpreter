use rascal_wasm_interpreter::{ResourceError, ResourceReader, ResourceRequest, Session};

const EXPECTED: &str =
    r#"<-17,123456789012345678901,"π😀",[true,1.25],|memory:///Example.rsc|(7,4,<2,1>,<2,5>)>"#;

struct JvmFixtures;

impl ResourceReader for JvmFixtures {
    fn read(
        &self,
        request: &ResourceRequest,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        let bytes: &[u8] = match request.path.join("/").as_str() {
            "plain.rv" => include_bytes!("fixtures/binary-value/jvm-tuple.rv"),
            "zstd.rv" => include_bytes!("fixtures/binary-value/jvm-tuple-zstd.rv"),
            "gzip.rv" => include_bytes!("fixtures/binary-value/jvm-tuple-gzip.rv"),
            "shared.rv" => include_bytes!("fixtures/binary-value/jvm-shared.rv"),
            "truncated.rv" => &include_bytes!("fixtures/binary-value/jvm-tuple.rv")[..20],
            _ => return Err(ResourceError::NotFound),
        };
        Ok(bytes.to_vec())
    }
}

fn new_session() -> Session {
    let mut session = Session::new();
    session.set_resource_reader(JvmFixtures);
    value(&mut session, "import ValueIO;", None);
    session
}

fn value(session: &mut Session, code: &str, expected: Option<&str>) {
    let result = session.evaluate("test:///binary-value", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(result.value.as_deref(), expected, "{code}");
}

#[test]
fn reads_jvm_values_with_gzip_zstandard_and_without_compression() {
    let mut session = new_session();
    for name in ["plain.rv", "gzip.rv", "zstd.rv"] {
        value(
            &mut session,
            &format!("readBinaryValueFile(#tuple[int,int,str,list[value],loc], |project://test/{name}|);"),
            Some(EXPECTED),
        );
    }
    for command in [
        "readBinaryValueFile(#str, |project://test/plain.rv|);",
        "readBinaryValueFile(|project://test/truncated.rv|);",
    ] {
        let result = session.evaluate("test:///binary-value", command);
        assert_eq!(
            result.diagnostic.as_ref().map(|error| error.kind.as_str()),
            Some("IO"),
            "{result:?}"
        );
    }
}

/// The JVM at the D44 revision wrote this file with `optimizeSharing=true` (vallang `StrongWithSharing`).
#[test]
fn reads_jvm_values_written_with_maximal_sharing() {
    let mut session = new_session();
    value(
        &mut session,
        "data Model = model(int count, str title=\"default\", list[Model] kids = []);",
        None,
    );
    let declaration = session.evaluate(
        "test:///binary-value",
        concat!(
            "value shared = { t = <-17,123456789012345678901,\"π😀\",[true,1.25],|memory:///Example.rsc|(7,4,<2,1>,<2,5>)>; ",
            "m = model(7, title=\"π\", kids=[model(1), model(1)]); ",
            "[t, t, \"f\"(t, t, k=t), {t, m}, (t: m), m, m, [m, m]]; };"
        ),
    );
    assert!(declaration.diagnostic.is_none(), "{declaration:?}");
    value(
        &mut session,
        "readBinaryValueFile(|project://test/shared.rv|) == shared;",
        Some("true"),
    );
}

#[test]
fn round_trips_constructor_types_keywords_and_collections() {
    let mut session = new_session();
    value(
        &mut session,
        "data Model = model(int count, str title=\"default\");",
        None,
    );
    value(
        &mut session,
        "Model original = model(7, title=\"π\");",
        Some("model(7,title=\"π\")"),
    );
    for keyword in ["", ", compression=false", ", optimizeSharing=true"] {
        value(
            &mut session,
            &format!("writeBinaryValueFile(|memory:///model.tpl|, original{keyword});"),
            None,
        );
        value(
            &mut session,
            "readBinaryValueFile(#Model, |memory:///model.tpl|) == original;",
            Some("true"),
        );
        value(
            &mut session,
            "readBinaryValueFile(#Model, |memory:///model.tpl|).count;",
            Some("7"),
        );
        value(&mut session, &format!("writeBinaryValueFile(|memory:///fixture.rv|, readBinaryValueFile(|project://test/zstd.rv|){keyword});"), None);
        value(
            &mut session,
            "readBinaryValueFile(|memory:///fixture.rv|);",
            Some(EXPECTED),
        );
    }
}

#[test]
fn binary_values_restore_the_represented_type() {
    let mut session = new_session();
    value(
        &mut session,
        "writeBinaryValueFile(|memory:///type.rv|, #map[str,int]);",
        None,
    );
    value(
        &mut session,
        "readBinaryValueFile(#type[map[str,int]], |memory:///type.rv|) == #map[str,int];",
        Some("true"),
    );
}
