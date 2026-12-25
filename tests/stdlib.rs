use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

fn run(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///stdlib", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}
fn error(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///stdlib", code);
    let diagnostic = result
        .diagnostic
        .clone()
        .unwrap_or_else(|| panic!("{code}: {result:?}"));
    assert_eq!(diagnostic.kind, expected, "{code}");
    assert_eq!(diagnostic.location.source, "test:///stdlib");
    assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
}

#[test]
fn collection_conversions_and_exception_payloads_match_the_pinned_jvm() {
    let mut session = Session::new();
    for (code, expected) in [
        ("import List;", "void"),
        ("import Set;", "void"),
        ("import Map;", "void"),
        ("import Exception;", "void"),
        (
            "permutations([2,1,2]) == {[2,1,2],[2,2,1],[1,2,2]};",
            "true",
        ),
        ("List::toRel([1,2,1,2]) == {<1,2>,<2,1>};", "true"),
        ("Map::toRel((1: [2,2], 3: [])) == {<1,2>};", "true"),
        ("Set::toMap({<1,2>,<1,3>}) == (1: {2,3});", "true"),
        (
            r#"itoString([<[],[1,[]]>,2]) == "[\n  \<[],[\n    1,\n    []\n  ]\>,\n  2\n]";"#,
            "true",
        ),
        (
            r#"itoString(["n"([], a=2), 3]) == "[\n  \"n\"(\n    [],\n    a=2),\n  3\n]";"#,
            "true",
        ),
        (
            r#"bool mapLabels() {
                map[value a,value b] m = ("1":"1",2:2,3:3);
                return (m - ("1":"1")).a == {2,3} && (m & (2:2,3:3)).b == {2,3};
            }"#,
            "bool mapLabels();",
        ),
        ("mapLabels();", "true"),
        (
            r#"bool collectionErrors() {
                int count = 0;
                try { head([1,2],3); } catch IndexOutOfBounds(2): count += 1;
                try { tail([1,2],3); } catch IndexOutOfBounds(1): count += 1;
                try { slice([1,2],1,2); } catch IndexOutOfBounds(3): count += 1;
                try { toMapUnique([<1,10>,<1,20>]); } catch MultipleKey(1,10,20): count += 1;
                return count == 4;
            }"#,
            "bool collectionErrors();",
        ),
        ("collectionErrors();", "true"),
    ] {
        run(&mut session, code, expected);
    }
}

#[test]
fn squeeze_matches_pinned_jvm_character_class_semantics() {
    let mut session = Session::new();
    for (code, expected) in [
        ("import String;", "void"),
        ("import Exception;", "void"),
        (r#"squeeze("Hi 🍝🍝World","🍝");"#, r#""Hi 🍝World""#),
        (
            r#"String::squeeze("Hi 🍝🍝World",#[🍝]);"#,
            r#""Hi 🍝World""#,
        ),
        (r#"squeeze("aa bb cc aaaa","^b");"#, r#""a bb c a""#),
        (r#"squeeze("aa111١١","\\d");"#, r#""aa1١""#),
        (r#"squeeze("aa\n\n\r\r\t\t",#![]);"#, r#""a\n\n\r\r\t""#),
        (r#"squeeze("aa\n\n","\n");"#, r#""aa\n""#),
        (r#"squeeze("aa","") == squeeze("aa",#[]);"#, "true"),
        (
            r#"bool invalidRange() {
                try { squeeze("abc","z-a"); }
                catch Java("PatternSyntaxException", str message):
                    return message == "Illegal character range near index 3\n[z-a]\n   ^";
                return false;
            }"#,
            "bool invalidRange();",
        ),
        ("invalidRange();", "true"),
    ] {
        run(&mut session, code, expected);
    }
    error(&mut session, r#"squeeze("abc",#str);"#, "CallFailed");
    error(
        &mut session,
        r#"squeeze("\a00\a00",#[\a00]);"#,
        "CallFailed",
    );
}

#[test]
fn string_conversions_match_pinned_jvm_edge_cases() {
    let mut session = Session::new();
    for (code, expected) in [
        ("import String;", "void"),
        ("import Exception;", "void"),
        (r#"toUpperCase("ßﬃᾀ");"#, r#""SSFFIἈΙ""#),
        (r#"toReal("+१२.३e1");"#, "123."),
        (r#"deescape("XX\\u0061YY\\u0062ZZ");"#, r#""XXaYYbZZ""#),
        (r#"toBase64("é", charset="ISO-8859-1");"#, r#""6Q==""#),
        (r#"toBase32("a", charset="UTF-16");"#, r#""737QAYI=""#),
        (r#"fromBase32("737QAYI=", charset="UTF-16");"#, r#""a""#),
        (r#"fromBase32("m!e=xx");"#, r#""a""#),
        (r#"fromBase32("A");"#, r#""\a00""#),
        (r#"fromBase64("YR");"#, r#""a""#),
        (r#"fromBase64("8J+YgA==");"#, r#""😀""#),
        (
            r#"bool invalidBase64() {
                try { fromBase64("Y R"); }
                catch Java("IllegalArgumentException", "Illegal base64 character 20"): return true;
                return false;
            }"#,
            "bool invalidBase64();",
        ),
        ("invalidBase64();", "true"),
        (
            r#"bool invalidSubstring() {
                try { substring("abc",1,4); }
                catch IndexOutOfBounds(4): return true;
                return false;
            }"#,
            "bool invalidSubstring();",
        ),
        ("invalidSubstring();", "true"),
        (
            r#"bool invalidEscape() {
                try { deescape("\\U110000"); }
                catch IllegalArgument(1114112, ""): return true;
                return false;
            }"#,
            "bool invalidEscape();",
        ),
        ("invalidEscape();", "true"),
        (
            r#"bool invalidInteger() {
                try { toInt("abc"); }
                catch IllegalArgument("abc", "For input string: \"abc\""): return true;
                return false;
            }"#,
            "bool invalidInteger();",
        ),
        ("invalidInteger();", "true"),
    ] {
        run(&mut session, code, expected);
    }
}

#[test]
fn map_get_one_from_returns_a_key_and_throws_empty_map() {
    let mut session = Session::new();
    for code in [
        "import Map;",
        "import Set;",
        "import List;",
        "import Exception;",
    ] {
        let result = session.evaluate("test:///map-get-one", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    run(
        &mut session,
        r#"Map::getOneFrom(("a":1,"b":2)) in {"a","b"};"#,
        "true",
    );
    run(&mut session, r#"getOneFrom(("a":1));"#, r#""a""#);
    run(
        &mut session,
        "bool emptyMap() {try {getOneFrom(());} catch EmptyMap(): return true; return false;}",
        "bool emptyMap();",
    );
    run(&mut session, "emptyMap();", "true");
    error(&mut session, "Map::getOneFrom(());", "EmptyMap");
}

#[test]
fn collection_and_source_is_empty_overloads_match_the_pinned_jvm() {
    let source = "test:///Mixed.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: r#"module Mixed
import List;
import Map;
import Set;
import String;
data Model = absent() | present();
bool isEmpty(absent()) = true;
default bool isEmpty(Model _) = false;
tuple[bool,bool,bool,bool,bool,bool] mixed()
    = <isEmpty([]),isEmpty((1:2)),isEmpty({}),isEmpty("x"),isEmpty(absent()),isEmpty(present())>;
bool retained() {
    f = isEmpty;
    return f([]) && !f(present());
}

"#
        .into(),
    }];
    let mut session = Session::new();
    for (code, expected) in [
        ("mixed();", "<true,false,true,false,true,false>"),
        ("retained();", "true"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt("test:///stdlib", code, source, &modules, &|| false)
            .result;
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}
#[test]
fn collection_and_source_delete_overloads_match_the_pinned_jvm() {
    let source = "test:///Mixed.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: r#"module Mixed
import List;
import Map;
int delete(loc _) = 7;
bool mixed() {
    map[loc,int] entries = (|memory:///x|:1);
    map[loc,int] empty = ();
    f = delete;
    return f(entries, |memory:///x|) == () && f(empty, |memory:///x|) == ()
        && f([1,2], 0) == [2] && f(|memory:///x|) == 7;
}
"#
        .into(),
    }];
    let result = Session::new()
        .evaluate_workspace_with_interrupt("test:///stdlib", "mixed();", source, &modules, &|| {
            false
        })
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn imports_qualified_calls_and_reset_control_library_visibility() {
    let mut session = Session::new();
    error(&mut session, "reverse([1,2]);", "UndeclaredVariable");
    run(&mut session, "import List;", "void");
    run(&mut session, "List::reverse([1,2]);", "[2,1]");
    error(&mut session, "Map::domain((1:2));", "UndeclaredModule");
    run(&mut session, "import Map;", "void");
    run(&mut session, "import Set;", "void");
    run(&mut session, "Map::domain((1:2))=={1};", "true");
    error(&mut session, "List::size({1,2});", "CallFailed");
    run(&mut session, "Set::size({1,2});", "2");
    session.reset();
    error(&mut session, "List::reverse([1,2]);", "UndeclaredModule");
}
#[test]
fn library_results_keep_labels_immutable_values_and_nested_closures() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "list[tuple[int x]] xs=[<1>,<2>];",
        "[<1>,<2>]",
    );
    run(&mut session, "head(reverse(xs)).x;", "2");
    run(
        &mut session,
        "head(mapper(xs,tuple[int y](tuple[int x] p){return <p.x+1>;})).y;",
        "2",
    );
    run(&mut session, "xs[0].x;", "1");
    run(
        &mut session,
        "functions=mapper([1,2],int (int)(int n){return int(int x){return n+x;};});",
        "[int (int);,int (int);]",
    );
    run(&mut session, "functions[1](3);", "5");
    run(&mut session, "data Item=item(int number);", "void");
    run(
        &mut session,
        "(list[Item](){list[value] xs=[1];return mapper(xs,item);})();",
        "[item(1)]",
    );
}
#[test]
fn library_callbacks_restore_scope_after_interrupt_and_keep_completed_changes() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(&mut session, "int completed=0;", "0");
    run(
        &mut session,
        "int wait(int n){completed+=1;while(true){completed+=0;}return n;}",
        "int wait(int);",
    );
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///stdlib-interrupt",
        "mapper([1,2],wait) ? [];",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 20_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    run(&mut session, "completed;", "1");
    run(
        &mut session,
        "mapper([1,2],int(int n){return n+1;});",
        "[2,3]",
    );
    error(&mut session, "n;", "UndeclaredVariable");
}
#[test]
fn recursive_library_callbacks_reach_resource_guard_and_recover() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "int recurse(int n)=head(mapper([n],int(int x){return recurse(x+1);}));",
        "int recurse(int);",
    );
    let result = session.evaluate("test:///stdlib-call", "recurse(0);");
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    run(&mut session, "head([3]);", "3");
}

#[test]
fn selected_library_functions_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/reference/stdlib-cases.json")).unwrap();
    let observations: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/reference/stdlib-results.json")).unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(observations) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{}", case["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, code);
        let kind = if expected["error"] == "Throw" {
            case["expectedKind"].as_str()
        } else {
            expected["error"].as_str()
        };
        if let Some(kind) = kind {
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
        if let Some(diagnostic) = actual.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}: {diagnostic:?}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn default_sort_handles_large_inputs_and_preserves_values() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(&mut session, "import Set;", "void");
    run(
        &mut session,
        "list[int] descending=[4095..-1];",
        &format!(
            "[{}]",
            (0..4096)
                .rev()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
    );
    run(
        &mut session,
        "List::sort(descending)==[0..4096] && descending==[4095..-1];",
        "true",
    );
    run(&mut session, "List::sort([0..4096])==[0..4096];", "true");
    run(
        &mut session,
        "List::sort([x%7 | x <- [0..4096]])==[x | x <- [0..7], y <- [0..4096], y%7==x];",
        "true",
    );
    run(
        &mut session,
        "List::sort([999999999999999999999999, -999999999999999999999999, 0]);",
        "[-999999999999999999999999,0,999999999999999999999999]",
    );
    run(
        &mut session,
        "List::sort([\"z\",\"é\",\"a\",\"😀\",\"a\"]);",
        "[\"a\",\"a\",\"z\",\"é\",\"😀\"]",
    );
    run(
        &mut session,
        "Set::sort({3,1,2})==[1,2,3] && List::sort([])==[];",
        "true",
    );
    // BoolResult orders false before true (experiments/dramb-gaps order-sort-bools).
    run(&mut session, "List::sort([true,false]);", "[false,true]");
}

#[test]
fn default_sort_interrupts_inside_merge_and_preserves_session() {
    let mut session = Session::new();
    run(&mut session, "import List;", "void");
    run(
        &mut session,
        "list[int] descending=[4095..-1];",
        &format!(
            "[{}]",
            (0..4096)
                .rev()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
    );
    // Measure command preparation separately. The remaining budget reaches sorting.
    let polls = Cell::new(0);
    let missing =
        Session::new().evaluate_with_interrupt("test:///sort", "List::sort(descending);", &|| {
            polls.set(polls.get() + 1);
            false
        });
    assert!(missing.diagnostic.is_some());
    let limit = polls.get() + 10_000;
    polls.set(0);
    let result =
        session.evaluate_with_interrupt("test:///sort", "List::sort(descending);", &|| {
            polls.set(polls.get() + 1);
            polls.get() >= limit
        });
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "Interrupted");
    assert_eq!(diagnostic.location.source, "test:///sort");
    run(
        &mut session,
        "descending==[4095..-1] && List::sort([3,1,2])==[1,2,3];",
        "true",
    );
}

#[test]
fn parse_tree_exposes_extensions_and_qualified_imports() {
    let mut session = Session::new();
    run(&mut session, "import ParseTree;", "void");
    for (code, expected) in [
        ("size([1,2]);", "2"),
        ("ParseTree::reverse([1,2]);", "[2,1]"),
        ("ParseTree::upTill(3);", "[0,1,2]"),
        (
            r#"{ loc f=|memory://parse-tree/visible.txt|; ParseTree::writeFile(f,"text"); ParseTree::readFile(f); }"#,
            "\"text\"",
        ),
        ("typeOf(1) == (#int).symbol;", "true"),
        ("ParseTree::typeOf(1) == (#int).symbol;", "true"),
        ("ParseTree::size({1,2});", "2"),
        ("ParseTree::size((1:2));", "1"),
        ("ParseTree::domain((1:2));", "{1}"),
        ("ParseTree::getChildren(\"x\"());", "[]"),
    ] {
        run(&mut session, code, expected);
    }
    error(&mut session, "List::size([1]);", "UndeclaredModule");
    error(&mut session, "Set::size({1});", "UndeclaredModule");
    error(&mut session, "size({1});", "CallFailed");
    error(&mut session, "domain((1:2));", "UndeclaredVariable");
    error(&mut session, "println(\"hello\");", "UndeclaredVariable");
    run(&mut session, "import List;", "void");
    run(&mut session, "List::size([1,2]);", "2");
    run(&mut session, "size([1,2]);", "2");
}
