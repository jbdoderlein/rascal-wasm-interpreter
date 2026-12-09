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
