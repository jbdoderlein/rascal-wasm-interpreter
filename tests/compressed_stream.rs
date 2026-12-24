use rascal_wasm_interpreter::Session;

#[test]
fn compressed_streams_use_the_underlying_session_file() {
    let mut session = Session::new();
    let source = "test:///compressed-stream";
    assert!(session.evaluate(source, "import IO;").diagnostic.is_none());
    assert!(session
        .evaluate(source, "import List;")
        .diagnostic
        .is_none());
    for (extension, magic) in [
        ("gz", "[31,139]"),
        ("bz2", "[66,90,104]"),
        ("xz", "[253,55,122,88,90,0]"),
        ("zst", "[40,181,47,253]"),
    ] {
        let result = session.evaluate(
            source,
            &format!(
                r#"{{
                    loc raw = |memory://compression/example.{extension}|;
                    loc stream = raw[scheme="compressed+memory"];
                    writeFileEnc(stream, "UTF-16LE", "Rascal 🌈");
                    list[int] signature = {magic};
                    readFileEnc(stream, "UTF-16LE") == "Rascal 🌈"
                        && readFileBytes(raw)[0..size(signature)] == signature;
                }}"#
            ),
        );
        assert_eq!(
            result.value.as_deref(),
            Some("true"),
            "{extension}: {result:?}"
        );
    }
    let result = session.evaluate(
        source,
        r#"{
            writeFileBytes(|memory://compression/signature|,
                readFileBytes(|memory://compression/example.gz|));
            readFileEnc(|compressed+memory://compression/signature|, "UTF-16LE");
        }"#,
    );
    assert_eq!(result.value.as_deref(), Some("\"Rascal 🌈\""), "{result:?}");
    let result = session.evaluate(
        source,
        r#"{
            writeFile(|memory://compression/broken.xz|, "plain text");
            readFile(|compressed+memory://compression/broken.xz|);
        }"#,
    );
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "IO");
    assert_eq!(error.location.source, source);
}

#[test]
fn rejected_compressed_overwrites_preserve_the_backing_bytes() {
    let source = "test:///compressed-rejected-write";
    let mut session = Session::new();
    assert!(session.evaluate(source, "import IO;").diagnostic.is_none());
    for name in ["backup", "backup.zip", "backup.lzma"] {
        let setup = session.evaluate(
            source,
            &format!(r#"writeFileBytes(|memory://compression/{name}|, [0,255,42]);"#),
        );
        assert!(setup.diagnostic.is_none(), "{setup:?}");
        let overwrite = format!(r#"writeFile(|compressed+memory://compression/{name}|, "new");"#);
        let failure = session.evaluate(source, &overwrite).diagnostic.unwrap();
        let kind = if name.ends_with(".lzma") {
            "UnsupportedOperation"
        } else {
            "IO"
        };
        assert_eq!(failure.kind, kind, "{overwrite}");
        assert_eq!(failure.location.source, source);
        let read = session.evaluate(
            source,
            &format!("readFileBytes(|memory://compression/{name}|);"),
        );
        assert_eq!(read.value.as_deref(), Some("[0,255,42]"), "{read:?}");
    }
}

#[test]
fn compressed_reads_detect_all_four_headers_without_a_file_extension() {
    let source = "test:///compressed-header";
    let mut session = Session::new();
    assert!(session.evaluate(source, "import IO;").diagnostic.is_none());
    for extension in ["gz", "bz", "xz", "zst"] {
        let result = session.evaluate(
            source,
            &format!(
                r#"{{
                    writeFile(|compressed+tmp:///header.{extension}|, "text");
                    writeFileBytes(|tmp:///header|, readFileBytes(|tmp:///header.{extension}|));
                    readFile(|compressed+tmp:///header|);
                }}"#
            ),
        );
        assert_eq!(
            result.value.as_deref(),
            Some("\"text\""),
            "{extension}: {result:?}"
        );
    }
    let failure = session.evaluate(
        source,
        r#"{ writeFileBytes(|tmp:///header|, [1,2,3]); readFile(|compressed+tmp:///header|); }"#,
    ).diagnostic.unwrap();
    assert_eq!(failure.kind, "IO");
    assert_eq!(failure.message, "We cannot decompress this file.");
}
