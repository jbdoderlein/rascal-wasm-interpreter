//! Standard-library functions added under D50. The expected values come from the
//! pinned JVM interpreter (01991b1c25).
use rascal_wasm_interpreter::{ModuleSource, Session};

/// `lub`, `glb`, `comparable`, `equivalent`, and `intersects` for all ordered pairs of
/// the 39 types in `Lattice.rsc`, compared with the pinned JVM table.
/// The upstream property tests do not cover this: a `type[value]` parameter always
/// receives `#value` (ReifiedType.randomValue reifies the declared argument).
#[test]
fn type_lattice_matches_the_jvm_table() {
    let modules = [ModuleSource {
        source: "test:///Lattice.rsc".into(),
        code: include_str!("fixtures/type-lattice/Lattice.rsc").into(),
    }];
    let jvm = include_str!("fixtures/type-lattice/jvm-01991b1c25.txt").trim();
    let mut literal = String::new();
    for c in jvm.chars() {
        if matches!(c, '\\' | '"' | '<' | '>' | '\'') {
            literal.push('\\');
        }
        literal.push(c);
    }
    let mut session = Session::new();
    let mut run = |command: String| {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///repl",
                &command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        result.value.unwrap_or_default()
    };
    run("import Lattice;".into());
    run("import ValueIO;".into());
    run("import List;".into());
    run(format!(
        "jvm = readTextValueString(#lrel[int,int,Symbol,Symbol,bool,bool,bool], \"{literal}\");"
    ));
    assert_eq!(run("size(jvm);".into()), "1521");
    run("native = latticeTable();".into());
    let native = run("size(native);".into());
    assert_eq!(native, "1521");
    let differences = run("[ <n, j> | <n, j> <- zip2(native, jvm), n != j ];".into());
    assert_eq!(differences, "[]");
}

fn check(session: &mut Session, command: &str, expected: Result<&str, &str>) {
    let result = session.evaluate("test:///stdlib-additions", command);
    match expected {
        Ok(value) => {
            assert!(result.diagnostic.is_none(), "{command}: {result:?}");
            if value != "ok" {
                assert_eq!(result.value.as_deref(), Some(value), "{command}");
            }
        }
        Err(kind) => {
            let diagnostic = result.diagnostic.as_ref().expect(command);
            assert_eq!(diagnostic.kind, kind, "{command}: {result:?}");
        }
    }
}

#[test]
fn type_functions_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import Type;", Ok("ok"));
    for (command, expected) in [
        ("eq(1, 1.0);", Ok("false")),
        ("eq([1], [1]);", Ok("true")),
        (
            "lub(#tuple[int,value], #tuple[value,int]);",
            Ok("type(tuple([value(),value()]),())"),
        ),
        (
            "glb(#tuple[int,value], #tuple[value,int]);",
            Ok("type(tuple([int(),int()]),())"),
        ),
        ("glb(#int, #real);", Ok("type(void(),())")),
        ("lub(\\int(), \\real());", Ok("num()")),
        ("glb(#list[num], #list[int]);", Ok("type(list(int()),())")),
        (
            "glb(#int(int), #int(str));",
            Ok("type(func(int(),[value()],[]),())"),
        ),
        ("comparable(#int, #num);", Ok("true")),
        ("equivalent(#int, #num);", Ok("false")),
        (
            "data D = a(bool b) | a(str x, str y) | a(int n, str color = \"blue\");",
            Ok("ok"),
        ),
        (
            "make(#D, \"a\", [3], (\"color\" : \"red\"));",
            Ok("a(3,color=\"red\")"),
        ),
        ("make(#D, \"b\", [3]);", Err("IllegalArgument")),
        ("make(#D, \"a\", [3.0]);", Err("IllegalArgument")),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn collection_functions_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import List;", Ok("ok"));
    check(&mut session, "import Set;", Ok("ok"));
    for (command, expected) in [
        ("shuffle([1..12], 1);", Ok("[6,4,8,3,1,5,7,10,9,2,11]")),
        ("shuffle([1..12], -7);", Ok("[11,2,8,9,7,1,4,3,5,6,10]")),
        (
            "shuffle([1..12], 123456789012345);",
            Ok("[11,7,6,10,1,3,5,2,9,4,8]"),
        ),
        (
            "shuffle([1..12], 4294967296);",
            Ok("[4,2,11,5,7,6,10,9,3,8,1]"),
        ),
        ("isSorted([1,2,2,3]);", Ok("true")),
        ("isSorted([3,1]);", Ok("false")),
        (
            "isSorted([3,2,1], less = bool (int a, int b) { return a > b; });",
            Ok("true"),
        ),
        (
            "group([1,7,3,6,2,9], bool (int a, int b) { return a % 2 == b % 2; });",
            Ok("[[1,7,3],[6,2],[9]]"),
        ),
        (
            "classify({1,2,3,4,5}, int (int x) { return x % 2; }) == (1:{5,1,3},0:{2,4});",
            Ok("true"),
        ),
        (
            "unzip2([<3,\"thirty\">, <1,\"ten\">]);",
            Ok("<[3,1],[\"thirty\",\"ten\"]>"),
        ),
        ("unzip3([<3,\"t\",300>]);", Ok("<[3],[\"t\"],[300]>")),
        ("unzip2([]);", Ok("<[],[]>")),
        ("getSingleFrom({7});", Ok("7")),
        ("top([3,1]);", Ok("3")),
        ("top([]);", Err("CallFailed")),
        ("index({\"elephant\"});", Ok("(\"elephant\":0)")),
        ("getSingleFrom({7,8});", Err("CallFailed")),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn string_and_boolean_functions_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import String;", Ok("ok"));
    check(&mut session, "import Boolean;", Ok("ok"));
    for (command, expected) in [
        (
            "wrap(\"the quick brown fox jumps over the lazy dog\", 10);",
            Ok("\"the quick\\nbrown fox\\njumps over\\nthe lazy\\ndog\""),
        ),
        (
            "wrap(\"abcdefghijklmnop qr\", 5);",
            Ok("\"abcdefghijklmnop\\nqr\""),
        ),
        ("toLocation(\"http://a://b/c\");", Ok("|http://a:/b/c|")),
        ("toLocation(\"document.xml\");", Ok("|cwd:///document.xml|")),
        ("toLocation(\"x\\ny://z\");", Ok("|y://z|")),
        ("toReal(true);", Ok("1.0")),
        ("Boolean::toReal(false);", Ok("0.0")),
    ] {
        check(&mut session, command, expected);
    }
}

/// IO charsets (D52). Each row: charset, bytes after writeFileEnc("aé"), readFile with
/// inference, and bytes after appendToFileEnc("z").
#[test]
fn io_charsets_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import IO;", Ok("ok"));
    for (charset, written, inferred, appended) in [
        ("UTF-8", "[97,195,169]", "\"aé\"", "[97,195,169,122]"),
        (
            "UTF-16",
            "[255,254,97,0,233,0]",
            "\"aé\"",
            "[255,254,97,0,233,0,122,0]",
        ),
        (
            "UTF-16BE",
            "[254,255,0,97,0,233]",
            "\"aé\"",
            "[254,255,0,97,0,233,0,122]",
        ),
        (
            "UTF-16LE",
            "[255,254,97,0,233,0]",
            "\"aé\"",
            "[255,254,97,0,233,0,122,0]",
        ),
        (
            "UTF-32",
            "[0,0,254,255,0,0,0,97,0,0,0,233]",
            "\"aé\"",
            "[0,0,254,255,0,0,0,97,0,0,0,233,0,0,0,122]",
        ),
        (
            "UTF-32LE",
            "[255,254,0,0,97,0,0,0,233,0,0,0]",
            "\"aé\"",
            "[255,254,0,0,97,0,0,0,233,0,0,0,122,0,0,0]",
        ),
        ("US-ASCII", "[97,63]", "\"a?\"", "[97,63,122]"),
        ("ISO-8859-1", "[97,233]", "\"a\\ufffd\"", "[97,233,122]"),
        ("latin1", "[97,233]", "\"a\\ufffd\"", "[97,233,122]"),
    ] {
        let file = format!("|memory://c/{charset}|");
        check(
            &mut session,
            &format!("writeFileEnc({file}, \"{charset}\", \"aé\");"),
            Ok("ok"),
        );
        check(
            &mut session,
            &format!("readFileBytes({file});"),
            Ok(written),
        );
        check(&mut session, &format!("readFile({file});"), Ok(inferred));
        let decoded = if charset == "US-ASCII" {
            "\"a?\""
        } else {
            "\"aé\""
        };
        check(
            &mut session,
            &format!("readFileEnc({file}, \"{charset}\");"),
            Ok(decoded),
        );
        check(
            &mut session,
            &format!("appendToFileEnc({file}, \"{charset}\", \"z\");"),
            Ok("ok"),
        );
        check(
            &mut session,
            &format!("readFileBytes({file});"),
            Ok(appended),
        );
    }
    for (command, expected) in [
        ("writeFileEnc(|memory://c/e|, \"UTF-16\", \"\");", Ok("ok")),
        ("readFileBytes(|memory://c/e|);", Ok("[255,254]")),
        ("readFileEnc(|memory://c/UTF-16LE|, \"UTF-8\");", Err("IO")),
        (
            "readFileEnc(|memory://c/UTF-16LE|, \"UTF-16\");",
            Ok("\"aéz\""),
        ),
        (
            "readFileEnc(|memory://c/UTF-32LE|, \"UTF-16LE\");",
            Ok("\"\\a00a\\a00é\\a00z\\a00\""),
        ),
        (
            "readFileEnc(|memory://c/UTF-8|, \"UTF-16\");",
            Ok("\"懃ꥺ\""),
        ),
        // appendToFile infers the charset of the existing file.
        ("appendToFile(|memory://c/UTF-16BE|, \"q\");", Ok("ok")),
        (
            "readFileBytes(|memory://c/UTF-16BE|);",
            Ok("[254,255,0,97,0,233,0,122,0,113]"),
        ),
        (
            "appendToFile(|memory://c/new|, \"q\");",
            Err("PathNotFound"),
        ),
        (
            "writeFile(|memory://c/v|, 1, [1,\"a\"], \"s\", <1,2>);",
            Ok("ok"),
        ),
        (
            "readFile(|memory://c/v|);",
            Ok("\"1[1,\\\"a\\\"]s\\<1,2\\>\""),
        ),
        (
            "readFileLines(|memory://c/v|);",
            Ok("[\"1[1,\\\"a\\\"]s\\<1,2\\>\"]"),
        ),
        (
            "writeFile(|memory://c/l|, \"a\\nb\\r\\nc\\rd\\n\");",
            Ok("ok"),
        ),
        (
            "readFileLines(|memory://c/l|);",
            Ok("[\"a\",\"b\",\"c\",\"d\"]"),
        ),
        ("readFile(|memory://c/|);", Err("IO")),
    ] {
        check(&mut session, command, expected);
    }
}

/// IO file operations on the memory and tmp schemes (D52).
#[test]
fn io_file_operations_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import IO;", Ok("ok"));
    check(&mut session, "import List;", Ok("ok"));
    for (command, expected) in [
        ("writeFile(|memory://t/long|, \"123456789\");", Ok("ok")),
        ("writeFile(|memory://t/short|, \"321\");", Ok("ok")),
        // MemoryResolver.copyFile replaces the file and then throws.
        (
            "copy(|memory://t/short|, |memory://t/long|, overwrite=true);",
            Err("IO"),
        ),
        ("readFile(|memory://t/long|);", Ok("\"321\"")),
        (
            "copy(|memory://t/short|, |memory://t/long|, overwrite=false);",
            Err("IO"),
        ),
        ("copy(|memory://t/short|, |memory://t/new|);", Ok("ok")),
        ("readFile(|memory://t/new|);", Ok("\"321\"")),
        (
            "sort(listEntries(|memory://t/|));",
            Ok("[\"long\",\"new\",\"short\"]"),
        ),
        ("remove(|memory://t/nothere/x|);", Ok("ok")),
        ("rename(|memory://t/short|, |memory://u/moved|);", Ok("ok")),
        ("readFile(|memory://u/moved|);", Ok("\"321\"")),
        ("exists(|memory://t/short|);", Ok("false")),
        ("isReadable(|memory://u/moved|);", Ok("true")),
        ("isReadable(|memory://u/|);", Err("IO")),
        ("isWritable(|memory://u/nothere|);", Err("IO")),
        (
            "resolveLocation(|memory://u/moved|);",
            Ok("|memory://u/moved|"),
        ),
        (
            "created(|memory://u/moved|) <= lastModified(|memory://u/moved|);",
            Ok("true"),
        ),
        (
            "md5HashFile(|memory://u/moved|);",
            Ok("\"caf1a3dfb505ffed0d024130f58c5cfa\""),
        ),
        ("readBase32(|memory://u/moved|);", Ok("\"GMZDC===\"")),
        (
            "readBase32(|memory://u/moved|, includePadding=false);",
            Ok("\"GMZDC\""),
        ),
        ("readBase64(|memory://u/moved|);", Ok("\"MzIx\"")),
        ("writeBase32(|memory://t/b32|, \"GMZDC\");", Ok("ok")),
        ("readFile(|memory://t/b32|);", Ok("\"321\"")),
        ("writeBase32(|memory://t/b32x|, \"g!m=zz\");", Ok("ok")),
        ("readFileBytes(|memory://t/b32x|);", Ok("[51]")),
        ("writeBase64(|memory://t/b64|, \"MzIx\");", Ok("ok")),
        ("readFile(|memory://t/b64|);", Ok("\"321\"")),
        ("listEntries(|memory://u/moved|);", Err("PathNotFound")),
        ("listEntries(|memory://zz/|);", Ok("[]")),
        (
            "writeFileBytes(|memory://t/bytes|, [256 + 65, -1]);",
            Ok("ok"),
        ),
        ("readFileBytes(|memory://t/bytes|);", Ok("[65,255]")),
        ("mkDirectory(|memory://d/a/b|);", Ok("ok")),
        ("writeFile(|memory://d/a/f|, \"1\");", Ok("ok")),
        ("remove(|memory://d/a|, recursive=false);", Err("IO")),
        ("copy(|memory://d/a|, |memory://e/a|);", Ok("ok")),
        ("sort(listEntries(|memory://e/a|));", Ok("[\"b\",\"f\"]")),
        ("remove(|memory://d/a|);", Ok("ok")),
        ("exists(|memory://d/a/f|);", Ok("false")),
        ("touch(|tmp:///t.txt|);", Ok("ok")),
        ("readFile(|tmp:///t.txt|);", Ok("\"\"")),
        ("isFile(|tmp:///t.txt|);", Ok("true")),
        ("exists(|memory:///t.txt|);", Ok("false")),
        (
            "setLastModified(|tmp:///t.txt|, $2020-01-02T03:04:05.006+00:00$);",
            Ok("ok"),
        ),
        (
            "lastModified(|tmp:///t.txt|);",
            Ok("$2020-01-02T03:04:05.006+00:00$"),
        ),
        (
            "find(\"t.txt\", [|memory:///|, |tmp:///|]);",
            Ok("|tmp:///t.txt|"),
        ),
        ("find(\"x.txt\", [|tmp:///|]);", Err("PathNotFound")),
        (
            "writeFile(|file:///tmp/x|, \"\");",
            Err("UnsupportedOperation"),
        ),
        (
            "registerLocations(\"a\", \"b\", ());",
            Err("UnsupportedOperation"),
        ),
    ] {
        check(&mut session, command, expected);
    }
}

/// Prelude.writeFileEnc with a source range, and writers that use getOutputStream.
/// The expected values come from the pinned JVM interpreter.
#[test]
fn ranged_file_writes_match_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import IO;", Ok("ok"));
    check(&mut session, "import ValueIO;", Ok("ok"));
    check(&mut session, "loc f = |memory://rw/a.txt|;", Ok("ok"));
    check(&mut session, "value t0() { try { writeFile(f, \"abcdef\"); writeFile(f[offset=2][length=2], \"XY\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t1() { try { writeFile(f, \"abcdef\"); writeFile(f[offset=2][length=0], \"XY\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t2() { try { writeFile(f, \"abcdef\"); writeFile(f[offset=4][length=10], \"XY\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t3() { try { writeFile(f, \"abcdef\"); writeFile(f[offset=10][length=1], \"XY\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t4() { try { writeFile(f, \"a😀bc\"); writeFile(f[offset=1][length=1], \"Z\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t5() { try { writeFile(f, \"a😀bc\"); writeFile(f[offset=2][length=1], \"Z\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t6() { try { writeFile(f, \"abcdef\"); appendToFile(f[offset=1][length=2], \"XY\"); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t7() { try { writeFileEnc(f, \"UTF-16\", \"abcdef\"); writeFileEnc(f[offset=2][length=2], \"UTF-16\", \"XY\"); return readFileBytes(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t8() { try { writeFileEnc(f, \"UTF-16\", \"abcdef\"); appendToFileEnc(f[offset=2][length=2], \"UTF-16\", \"XY\"); return readFileBytes(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t9() { try { writeFileEnc(f, \"UTF-16\", \"abcdef\"); appendToFile(f[offset=2][length=2], \"XY\"); return readFileBytes(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t10() { try { writeFile(|memory://rw/none.txt|(0,10), \"x\"); return true; } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t11() { try { writeFile(|memory://rw/none.txt|(200,10), \"x\"); return true; } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t12() { try { touch(|memory://rw/none2.txt|(0,1)); return true; } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t13() { try { writeFile(f, \"abcdef\"); writeFileBytes(f[offset=1][length=1], [65,66]); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t14() { try { writeFile(f, \"abcdef\"); writeTextValueFile(f[offset=1][length=1], 42); return readFile(f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t15() { try { writeFile(f, \"abcdef\"); writeBinaryValueFile(f[offset=1][length=1], 42); return readBinaryValueFile(#int, f); } catch e: return e; }", Ok("ok"));
    check(&mut session, "value t16() { try { appendToFile(|memory://rw/none3.txt|(0,1), \"x\"); return true; } catch e: return e; }", Ok("ok"));
    for (command, expected) in [
        ("t0();", "\"abXYef\""),
        ("t1();", "\"abXYcdef\""),
        ("t2();", "\"abcdXY\""),
        ("t3();", "\"abcdefXY\""),
        ("t4();", "\"aZbc\""),
        ("t5();", "\"a😀Zc\""),
        ("t6();", "\"abcXYdef\""),
        ("t7();", "[255,254,97,0,98,0,88,0,89,0,101,0,102,0]"),
        ("t8();", "[97,0,98,0,99,0,100,0,88,0,89,0,101,0,102,0]"),
        ("t9();", "[97,0,98,0,99,0,100,0,88,0,89,0,101,0,102,0]"),
        ("t10();", "PathNotFound(|memory://rw/none.txt|(0,10))"),
        ("t11();", "PathNotFound(|memory://rw/none.txt|(200,10))"),
        ("t12();", "PathNotFound(|memory://rw/none2.txt|(0,1))"),
        ("t13();", "\"AB\""),
        ("t14();", "\"42\""),
        ("t15();", "42"),
        ("t16();", "PathNotFound(|memory://rw/none3.txt|(0,1))"),
    ] {
        check(&mut session, command, Ok(expected));
    }
}

/// JsonValueWriter for rationals, locations, datetimes, formatters, and writeJSON.
#[test]
fn json_writer_matches_the_jvm() {
    let mut session = Session::new();
    check(&mut session, "import lang::json::IO;", Ok("ok"));
    check(&mut session, "import IO;", Ok("ok"));
    for (command, expected) in [
        ("asJSON(1r3);", Ok(r#""[1,3]""#)),
        ("asJSON(-2r4, rationalsAsString=true);", Ok(r#""\"-1r2\"""#)),
        ("asJSON(|file:///a/b.txt|);", Ok(r#""\"/a/b.txt\"""#)),
        (
            "asJSON(|file:///a/b.txt|, fileLocationsAsPathOnly=false);",
            Ok(r#""\"file:///a/b.txt\"""#),
        ),
        (
            "asJSON(|http://x.org/a%20b/é?q=1#f|);",
            Ok(r#""\"http://x.org/a%20b/%C3%A9?q=1#f\"""#),
        ),
        (
            "asJSON(|memory://m/a|(1,2,<1,0>,<1,2>));",
            Ok(r#""\"|memory://m/a|(1,2,\<1,0\>,\<1,2\>)\"""#),
        ),
        (
            "asJSON(|memory://m/a|(1,2,<1,0>,<1,2>), unpackedLocations=true);",
            Ok(
                r#""{\"scheme\":\"memory\",\"authority\":\"m\",\"path\":\"/a\",\"offset\":1,\"length\":2,\"begin\":[1,0],\"end\":[1,2]}""#,
            ),
        ),
        (
            "asJSON(|http://x.org/p?q=1#f|, unpackedLocations=true);",
            Ok(
                r#""{\"scheme\":\"http\",\"authority\":\"x.org\",\"path\":\"/p\",\"fragment\":\"f\",\"query\":\"q=1\"}""#,
            ),
        ),
        (
            "asJSON($2020-01-02T03:04:05.006+01:00$);",
            Ok(r#""\"2020-01-02T03:04:05+0100\"""#),
        ),
        (
            "asJSON($2020-01-02T03:04:05.006+01:00$, dateTimeAsInt=true);",
            Ok(r#""1577930645006""#),
        ),
        ("asJSON($2020-01-02$);", Err("DateTimePrintingError")),
        (
            "asJSON($2020-01-02T03:04:05.006+00:00$, dateTimeFormat=\"yyyy/MM/dd\");",
            Ok(r#""\"2020/01/02\"""#),
        ),
        (
            "asJSON((|file:///a|: 1), unpackedLocations=true);",
            Ok(r#""[[{\"scheme\":\"file\",\"authority\":\"\",\"path\":\"/a\"},1]]""#),
        ),
        (
            "asJSON([1r2, 0.5], indent=2);",
            Ok(r#""[\n  [\n    1,\n    2\n  ],\n  0.5\n]""#),
        ),
        ("data Prop = T() | F() | and(Prop a, Prop b);", Ok("ok")),
        ("str fmt(T()) = \"t\";", Ok("ok")),
        (
            "asJSON([T(), F(), and(T(), F())], formatter=fmt);",
            Ok(r#""[\"t\",\"F\",{\"a\":\"t\",\"b\":\"F\"}]""#),
        ),
        (
            "writeJSON(|memory://j/x.json|, (\"a\": [1, 2.5]));",
            Ok("ok"),
        ),
        ("readFile(|memory://j/x.json|);", Ok(r#""{\"a\":[1,2.5]}""#)),
        (
            "readJSON(#map[str,list[num]], |memory://j/x.json|);",
            Ok(r#"("a":[1,2.5])"#),
        ),
        ("writeJSON(|memory://j/y.json|, [1], indent=3);", Ok("ok")),
        ("readFile(|memory://j/y.json|);", Ok(r#""[\n   1\n]""#)),
    ] {
        check(&mut session, command, expected);
    }
}

/// The expected values are observations of the pinned JVM interpreter (D53).
#[test]
fn json_reader_matches_the_jvm() {
    let mut session = Session::new();
    for declaration in [
        "import lang::json::IO;",
        "import util::Maybe;",
        "import util::Math;",
        "data E = a() | b();",
        "data P = p(int x, str k = \"d\");",
        "value why(type[&T] t, str s, bool e = false) { try { parseJSON(t, s, explicitConstructorNames=e); } catch ParseError(_, reason=r, path=p): return <r, p>; return <\"\", \"\">; }",
    ] {
        check(&mut session, declaration, Ok("ok"));
    }
    let reason = |arguments: &str| format!("why({arguments});");
    for (command, expected) in [
        (r#"parseJSON(#list[int],"[1,]");"#.to_string(), Ok("[1,-1]")),
        (r#"parseJSON(#int,"1 2");"#.into(), Ok("1")),
        (r#"parseJSON(#Maybe[int],"null");"#.into(), Ok("nothing()")),
        (r#"parseJSON(#node,"null");"#.into(), Ok(r#""null"()"#)),
        (r#"parseJSON(#real,"1");"#.into(), Ok("1.")),
        (r#"parseJSON(#rat,"[2,4]");"#.into(), Ok("1r2")),
        (r#"parseJSON(#rat,"\"2r4\"");"#.into(), Ok("1r2")),
        (r#"parseJSON(#loc,"\"/a/b\"");"#.into(), Ok("|file:///a/b|")),
        (
            r#"parseJSON(#loc,"\"|memory://m/a|(1,2)\"");"#.into(),
            Ok("|memory://m/a|(1,2)"),
        ),
        (
            r#"parseJSON(#loc,"{\"scheme\":\"http\",\"authority\":\"x.org\",\"path\":\"/p\",\"offset\":1,\"length\":2}");"#.into(),
            Ok("|http://x.org/p|(1,2)"),
        ),
        (
            r#"parseJSON(#datetime,"\"2020-01-02T03:04:05+0100\"");"#.into(),
            Ok("$2020-01-02T02:04:05.000+00:00$"),
        ),
        (
            r#"parseJSON(#datetime,"1577930645006");"#.into(),
            Ok("$2020-01-02T02:04:05.006+00:00$"),
        ),
        (r#"parseJSON(#E,"\"b\"");"#.into(), Ok("b()")),
        (r#"parseJSON(#P,"{\"x\":1}");"#.into(), Ok("p(1)")),
        (r#"parseJSON(#P,"{\"x\":1,\"k\":null}");"#.into(), Ok("p(1)")),
        (
            reason(r#"#P,"{}""#),
            Ok(r#"<"Missing argument x to P = p(int x):$","$">"#),
        ),
        (
            reason(r#"#P,"{\"x\":1,\"y\":2}""#),
            Ok(r#"<"Unknown field y:$.y","$.y">"#),
        ),
        (
            r#"parseJSON(#P,"{\"_constructor\":\"p\",\"x\":1}",explicitConstructorNames=true);"#.into(),
            Ok("p(1)"),
        ),
        (
            reason(r#"#P,"{\"x\":1}",e=true"#),
            Ok(r#"<"Missing a _constructor field: $.x","$.x">"#),
        ),
        (
            r#"parseJSON(#P,"{\"_type\":\"P\",\"_constructor\":\"p\",\"x\":1}",explicitConstructorNames=true,explicitDataTypes=true);"#.into(),
            Ok("p(1)"),
        ),
        (
            r#"parseJSON(#node,"{\"_name\":\"f\",\"__arg1\":2,\"__arg0\":1,\"k\":true}");"#.into(),
            Ok(r#""f"(1,2,k=true)"#),
        ),
        (
            r#"parseJSON(#list[node],"\n [ {\"n\" : 1},\n  {\"n\":2}]",trackOrigins=true) == ["object"(src=|unknown:///|(4,9,<2,3>,<2,12>),n=1),"object"(src=|unknown:///|(17,7,<3,2>,<3,9>),n=2)];"#.into(),
            Ok("true"),
        ),
        (
            r#"parseJSON(#P,"{\"x\":1}",trackOrigins=true) == p(1,src=|unknown:///|(0,7,<1,0>,<1,7>));"#.into(),
            Ok("true"),
        ),
        (
            reason(r#"#str,"true""#),
            Ok(r#"<"Expected a string but was BOOLEAN at line 1 column 5 path $\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#unexpected-json-structure","$">"#),
        ),
        (r#"parseJSON(#tuple[int,int],"[1,null]");"#.into(), Ok("<1,-1>")),
        (r#"parseJSON(#int,"null");"#.into(), Ok("-1")),
        (
            r#"parseJSON(#list[str],"[\"a\",null]",nulls=());"#.into(),
            Ok(r#"["a"]"#),
        ),
        (
            r#"parseJSON(#map[str,int],"{\"a\":1} // c");"#.into(),
            Ok(r#"("a":1)"#),
        ),
        (
            r#"parseJSON(#loc,asJSON(|fosh://a/b/%20%09%0A/c|(3,4),unpackedLocations=true));"#.into(),
            Ok("|fosh://a/b/%20%09%0A/c|(3,4)"),
        ),
        (
            r#"parseJSON(#P,asJSON(p(1),explicitDataTypes=true),explicitDataTypes=true);"#.into(),
            Ok("p(1)"),
        ),
        // util::Math::fitDouble, used by JSONIOTests.
        ("fitDouble(1.23456789012345678901234);".into(), Ok("1.2345678901234567")),
        ("fitDouble(100.);".into(), Ok("100.0")),
        ("fitDouble(1e20);".into(), Ok("1.0E+20")),
        ("fitDouble(1e-400);".into(), Ok("0.0")),
        ("fitDouble(1e400);".into(), Err("ArithmeticException")),
    ] {
        check(&mut session, &command, expected);
    }
}
