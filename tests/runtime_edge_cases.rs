use rascal_wasm_interpreter::{ModuleSource, Session};

const SOURCE: &str = "test:///runtime-edge-cases";

fn check(session: &mut Session, command: &str, expected: &str) {
    let result = session.evaluate(SOURCE, command);
    assert!(result.diagnostic.is_none(), "{command}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{command}"
    );
}

#[test]
fn json_locations_keep_uri_and_span_fields() {
    let mut session = Session::new();
    check(&mut session, "import lang::json::IO;", "void");
    for command in [
        r#"parseJSON(#loc,"{\"scheme\":\"http\",\"authority\":\"example.org\",\"path\":\"/p\",\"query\":\"q=1\",\"fragment\":\"f\",\"offset\":9,\"length\":5,\"start\":[2,1],\"end\":[3,2]}") == |http://example.org/p?q=1#f|(9,5,<2,1>,<3,2>);"#,
        r#"parseJSON(#loc,"{\"path\":\"folder/file\",\"offset\":2,\"length\":3,\"begin\":[1,2]}") == |file:///folder/file|(2,3);"#,
        r#"parseJSON(#loc,asJSON(|memory:///p?q=1#f|(9,5,<2,1>,<3,2>),unpackedLocations=true)) == |memory:///p?q=1#f|(9,5,<2,1>,<3,2>);"#,
        r#"parseJSON(#loc,"{\"scheme\":\"memory\",\"path\":\"/p\",\"query\":\"q=1\",\"fragment\":\"f\"}") == |memory:///p?q=1#f|;"#,
    ] {
        check(&mut session, command, "true");
    }
}

#[test]
fn json_location_error_identifies_the_bad_field() {
    let mut session = Session::new();
    check(&mut session, "import lang::json::IO;", "void");
    check(
        &mut session,
        r#"value badLocation() { try { parseJSON(#loc,"{\"path\":\"p\",\"extra\":1}"); } catch ParseError(_,reason=r,path=p): return <r,p>; return <"","">; }"#,
        "value badLocation();",
    );
    check(
        &mut session,
        "badLocation();",
        r#"<"unexpected property name extra :$.extra","$.extra">"#,
    );
    check(
        &mut session,
        r#"parseJSON(#loc,"{\"path\":\"p\"}") == |file:///p|;"#,
        "true",
    );
}

#[test]
fn json_nulls_distinguish_list_elements_from_required_values() {
    let mut session = Session::new();
    check(&mut session, "import lang::json::IO;", "void");
    check(
        &mut session,
        r#"parseJSON(#list[int],"[1,null,2]",nulls=());"#,
        "[1,2]",
    );
    for (command, message) in [
        (
            r#"parseJSON(#int,"null",nulls=());"#,
            "null occurred outside an optionality context and without a registered representation.",
        ),
        (
            r#"parseJSON(#tuple[int,str],"[1,null]",nulls=());"#,
            "Tuples can not have null elements.",
        ),
    ] {
        let result = session.evaluate(SOURCE, command);
        let diagnostic = result.diagnostic.expect("JSON parse error");
        assert_eq!(diagnostic.kind, "ParseError");
        assert_eq!(diagnostic.message, message);
        assert_eq!(diagnostic.location.source, SOURCE);
        assert_eq!(diagnostic.location.offset, 0);
    }
}

#[test]
fn json_parser_falls_back_to_enum_and_preserves_a_parse_error() {
    let mut session = Session::new();
    for (command, expected) in [
        ("import Exception;", "void"),
        ("import lang::json::IO;", "void"),
        ("data Signal = red() | green();", "void"),
        (
            r#"value signalParser(type[value] t, str s) {
                if (s == "go") return green();
                if (s == "stop") throw ParseError(|test:///signal|(0,4));
                throw "unrecognized";
            }"#,
            "value signalParser(type[value], str);",
        ),
        (
            r#"parseJSON(#Signal,"\"go\"",parser=signalParser);"#,
            "green()",
        ),
        (
            r#"parseJSON(#Signal,"\"red\"",parser=signalParser);"#,
            "red()",
        ),
        (
            r#"loc signalFailure() {
                try { parseJSON(#Signal,"\"stop\"",parser=signalParser); }
                catch ParseError(loc p): return p;
                return |unknown:///|;
            }"#,
            "loc signalFailure();",
        ),
        ("signalFailure();", "|test:///signal|(0,4)"),
    ] {
        check(&mut session, command, expected);
    }
    let result = session.evaluate(
        SOURCE,
        r#"parseJSON(#Signal,"\"missing\"",parser=signalParser);"#,
    );
    let diagnostic = result.diagnostic.expect("JSON parse error");
    assert_eq!(diagnostic.kind, "ParseError");
    assert!(diagnostic
        .message
        .contains(r#"parser failed to recognize "missing""#));
}

#[test]
fn binary_value_io_round_trips_rationals_and_date_time_variants() {
    let mut session = Session::new();
    check(&mut session, "import ValueIO;", "void");
    check(&mut session, "import DateTime;", "void");
    let original = session.evaluate(
        SOURCE,
        "tuple[rat,datetime,datetime,datetime] original = <-22r7, createDate(2020,2,29), createTime(3,4,5,6,-3,-30), createDateTime(2024,2,29,4,5,6,7,5,30)>;",
    );
    assert!(original.diagnostic.is_none(), "{original:?}");
    check(
        &mut session,
        "writeBinaryValueFile(|memory:///edge-values.rv|, original, compression=false);",
        "void",
    );
    check(
        &mut session,
        "readBinaryValueFile(#tuple[rat,datetime,datetime,datetime], |memory:///edge-values.rv|) == original;",
        "true",
    );
    check(
        &mut session,
        "readBinaryValueFile(|memory:///edge-values.rv|) == original;",
        "true",
    );
}

#[test]
fn binary_value_io_restores_overloaded_constructor_defaults() {
    let mut session = Session::new();
    for (command, expected) in [
        ("import ValueIO;", "void"),
        (
            r#"data Tagged = item(int number, int scale=1) | item(str text, str style="plain");"#,
            "void",
        ),
        (
            r#"writeBinaryValueFile(|memory:///tags.rv|, [item(7),item("hi")], compression=false);"#,
            "void",
        ),
        (
            "list[Tagged] restored=readBinaryValueFile(#list[Tagged], |memory:///tags.rv|);",
            r#"[item(7),item("hi")]"#,
        ),
        (
            "<restored[0].number, restored[0].scale, restored[1].text, restored[1].style>;",
            r#"<7,1,"hi","plain">"#,
        ),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn collection_order_checks_subset_and_subsequence_rules() {
    let mut session = Session::new();
    for (command, expected) in [
        (
            "<[] < [1], [1,2] <= [1], [2,1] <= [1,2]>;",
            "<true,false,false>",
        ),
        ("<[2,2] <= [2,2], [2,2] <= [1,2,2]>;", "<true,true>"),
        (
            "<{1} < {1,2}, {2} <= {1}, {1,2} <= {2,1}>;",
            "<true,false,true>",
        ),
        (
            "<(1:2) < (1:2,2:3), (1:0) <= (1:2,2:3), (1:2) <= (2:2)>;",
            "<true,false,false>",
        ),
        (
            "<<1,3> < <2,0>, <1,3> <= <1,2>, <1> < <1,2>>;",
            "<true,false,true>",
        ),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn ordered_lists_match_the_pinned_jvm_duplicate_case() {
    let mut session = Session::new();
    check(
        &mut session,
        "<[2,2] <= [1,2], [1,2] <= [2,2], [2,2] == [1,2]>;",
        "<true,false,false>",
    );
}

#[test]
fn mixed_numeric_order_keeps_rational_and_real_directions() {
    let mut session = Session::new();
    check(
        &mut session,
        "<1r2 <= 0.5, 0.5 <= 1r2, 1 < 3r2, 3r2 < 2.0, $2020-02-29$ < $2020-03-01$>;",
        "<true,true,true,true,true>",
    );
}

#[test]
fn node_order_checks_name_children_and_keywords() {
    let mut session = Session::new();
    for (command, expected) in [
        (
            r#"<"a"(9) < "b"(), "b"() <= "a"(9), "a"() < "a"(0)>;"#,
            "<true,false,true>",
        ),
        (
            r#"<"a"(1,9) < "a"(2,0), "a"(2,0) <= "a"(1,9)>;"#,
            "<true,false>",
        ),
        (
            r#"<"a"() < "a"(x=0), "a"(x=0) <= "a"(), "a"(x=0) < "a"(x=0,y=0)>;"#,
            "<true,false,true>",
        ),
        (
            r#"<"a"(x=1) < "a"(x=2), "a"(x=2) <= "a"(x=1), "a"(x=1) <= "a"(y=1)>;"#,
            "<true,false,false>",
        ),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn string_encodings_handle_byte_order_and_replacement() {
    let mut session = Session::new();
    check(&mut session, "import String;", "void");
    for (command, expected) in [
        (
            r#"toBase64("A😀",charset="UTF-16LE",includePadding=false);"#,
            r#""QQA92ADe""#,
        ),
        (r#"toBase64("A😀",charset="UTF-16BE");"#, r#""AEHYPd4A""#),
        (
            r#"fromBase64("//5BAD3YAN4=",charset="UTF-16");"#,
            r#""A😀""#,
        ),
        (r#"fromBase64("QQA92ADe",charset="UTF-16LE");"#, r#""A😀""#),
        (r#"fromBase64("AEEA",charset="UTF-16BE") == "A�";"#, "true"),
        (r#"fromBase64("6YA=",charset="US-ASCII") == "��";"#, "true"),
        (
            r#"fromBase64("6YA=",charset="ISO-8859-1") == "é\u0080";"#,
            "true",
        ),
    ] {
        check(&mut session, command, expected);
    }
}

#[test]
fn implode_reports_tree_locations_for_incompatible_types() {
    let modules = [ModuleSource {
        source: "workspace:///ImplodeEdges.rsc".into(),
        code: r#"module ImplodeEdges
import ParseTree;
import Exception;
lexical D = [0-9]+;
syntax Digits = {D ","}*;
syntax OptionalDigit = D?;
loc badList() {
    try { implode(#int,parse(#Digits,"1,22",|test:///digits|)); }
    catch IllegalArgument(Tree tree, _): return tree.src;
    return |unknown:///|;
}
loc badOptional() {
    try { implode(#int,parse(#OptionalDigit,"22",|test:///optional|)); }
    catch IllegalArgument(Tree tree, _): return tree.src;
    return |unknown:///|;
}
bool goodList() = implode(#list[int],parse(#Digits,"1,22")) == [1,22];
"#
        .into(),
    }];
    let mut session = Session::new();
    for (command, expected) in [
        ("badList();", "|test:///digits|(0,4,<1,0>,<1,4>)"),
        ("badOptional();", "|test:///optional|(0,2,<1,0>,<1,2>)"),
        ("goodList();", "true"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                SOURCE,
                command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{command}");
    }
}
