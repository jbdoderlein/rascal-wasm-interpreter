use rascal_wasm_interpreter::{ModuleSource, Session};

fn ok(session: &mut Session, code: &str) -> Option<String> {
    let result = session.evaluate("test:///grammar-repl", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result.value
}

#[test]
fn direct_declarations_and_retained_parser_values() {
    let mut session = Session::new();
    ok(&mut session, "import ParseTree;");
    ok(&mut session, "lexical IntegerLiteral = [0-9]+;");
    ok(&mut session, "start syntax Exp = number: IntegerLiteral;");
    ok(&mut session, "oldType = #Exp;");
    ok(&mut session, "oldParser = parser(oldType);");
    ok(&mut session, "oldTree = parse(oldType,\"123\");");
    ok(&mut session, "syntax Exp = other: \"x\";");
    assert_eq!(ok(&mut session, "oldType != #Exp;"), Some("true".into()));
    assert_eq!(
        ok(&mut session, "oldType.symbol == (#Exp).symbol;"),
        Some("true".into())
    );
    ok(&mut session, "oldParser(\"12\",|memory:///old|);");
    assert!(session
        .evaluate("test:///grammar-repl", "oldParser(\"x\",|memory:///old|);")
        .diagnostic
        .is_some());
    ok(&mut session, "parse(#Exp,\"x\");");
    assert_eq!(ok(&mut session, "oldTree.src.offset;"), Some("0".into()));
    assert_eq!(ok(&mut session, "oldTree.src.length;"), Some("3".into()));
}

#[test]
fn new_grammar_module_loads_in_the_existing_session() {
    let mut session = Session::new();
    ok(&mut session, "int retained=7;");
    let sources = vec![
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main".into(),
        },
        ModuleSource {
            source: "workspace:///MyLanguage.rsc".into(),
            code: "module MyLanguage lexical Digits=[0-9]+; start syntax Number=Digits;".into(),
        },
    ];
    for code in [
        "import MyLanguage;",
        "import ParseTree;",
        "parse(#Number,\"123\");",
        "retained;",
    ] {
        let response = session.evaluate_workspace_with_interrupt(
            "test:///dynamic-grammar",
            code,
            &sources[0].source,
            &sources,
            &|| false,
        );
        assert!(response.result.diagnostic.is_none(), "{code}: {response:?}");
        if code == "retained;" {
            assert_eq!(response.result.value.as_deref(), Some("7"));
        }
    }
}

#[test]
fn repl_start_declarations_keep_layout_and_priorities_across_commands() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        r"layout Spaces = [\ ]*;",
        "lexical Digits = [0-9]+;",
        r#"start syntax Exp = number: Digits | bracket group: "(" Exp inner ")"
              > left multiply: Exp lhs "*" Exp rhs > left add: Exp lhs "+" Exp rhs;"#,
        r#"syntax Other = "x";"#,
    ] {
        ok(&mut session, code);
    }
    for code in [
        r#""<[start[Exp]] " 1 + 2 ">" == " 1 + 2 ";"#,
        r#"parse(#start[Exp], " 1 + 2 ").top is add;"#,
        r#"([Exp] "(1+2)*3").lhs is group;"#,
    ] {
        assert_eq!(ok(&mut session, code).as_deref(), Some("true"));
    }
}

#[test]
fn lexical_case_subtraction_and_column_conditions() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "lexical Greeting = 'hÉ';",
        "lexical Consonant = [a-z] - [aeiou] - [x-z];",
        r#"lexical Marker = "x" @ 1;"#,
        r#"lexical Positioned = "z" Marker;"#,
    ] {
        ok(&mut session, code);
    }
    for code in [
        r#""<[Greeting] "Hé">" == "Hé";"#,
        r#""<[Consonant] "b">" == "b";"#,
        r#""<[Positioned] "zx">" == "zx";"#,
    ] {
        assert_eq!(ok(&mut session, code).as_deref(), Some("true"));
    }
    for code in [
        r#"[Greeting] "He";"#,
        r#"[Consonant] "a";"#,
        r#"[Consonant] "z";"#,
        r#"[Marker] "x";"#,
    ] {
        let result = session.evaluate("test:///lexical", code);
        assert_eq!(result.diagnostic.unwrap().kind, "ParseError", "{code}");
    }
}

#[test]
fn failed_and_interrupted_declarations_preserve_the_grammar() {
    let mut session = Session::new();
    ok(&mut session, "import ParseTree;");
    ok(&mut session, "syntax Exp=\"a\";");
    assert!(session
        .evaluate("test:///bad-grammar", "syntax Exp=Unknown;")
        .diagnostic
        .is_some());
    let interrupted = session.evaluate_with_interrupt(
        "test:///interrupted-grammar",
        "syntax Exp=\"b\";",
        &|| true,
    );
    assert_eq!(interrupted.diagnostic.unwrap().kind, "Interrupted");
    ok(&mut session, "parse(#Exp,\"a\");");
    assert!(session
        .evaluate("test:///bad-input", "parse(#Exp,\"b\");")
        .diagnostic
        .is_some());
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///reset", "#Exp;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredType"
    );
}

#[test]
fn lexical_reification_uses_the_nominal_sort_and_native_names_remain_callable() {
    let mut session = Session::new();
    ok(&mut session, "import ParseTree;");
    ok(&mut session, "lexical Digits=[0-9]+;");
    assert_eq!(
        ok(&mut session, "(#Digits).symbol==sort(\"Digits\");"),
        Some("true".into())
    );
    ok(&mut session, "Digits d=parse(#Digits,\"12\");");
    assert_eq!(ok(&mut session, "\"<d>\"==\"12\";"), Some("true".into()));
    ok(&mut session, "import List;");
    assert_eq!(ok(&mut session, "sort([3,1,2]);"), Some("[1,2,3]".into()));
    assert_eq!(
        ok(&mut session, "sort(\"Digits\")==Symbol::sort(\"Digits\");"),
        Some("true".into())
    );
}

#[test]
fn grammar_diagnostics_use_the_dependency_source_and_original_span() {
    let mut session = Session::new();
    let code = "module Bad\nsyntax Broken = Missing;";
    let sources = vec![
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import Bad;".into(),
        },
        ModuleSource {
            source: "workspace:///Bad.rsc".into(),
            code: code.into(),
        },
    ];
    let response = session.evaluate_workspace_with_interrupt(
        "test:///load",
        "",
        &sources[0].source,
        &sources,
        &|| false,
    );
    let error = response.result.diagnostic.unwrap();
    assert_eq!(error.location.source, "workspace:///Bad.rsc");
    assert_eq!(error.location.offset, code.find("Missing").unwrap());
    assert_eq!(error.location.length, 7);
}

#[test]
fn imported_grammar_edit_replaces_shared_definitions() {
    let source = "workspace:///Main.rsc";
    let mut workspace: Vec<_> = [
        (
            source,
            "module Main import Left; import Right; import Words; import ParseTree; public bool both(str input) = left(input) == input && right(input) == input;",
        ),
        (
            "workspace:///Left.rsc",
            "module Left import Words; public str left(str input) = \"<[Word] input>\";",
        ),
        (
            "workspace:///Right.rsc",
            "module Right import Words; public str right(str input) = \"<[Word] input>\";",
        ),
        (
            "workspace:///Words.rsc",
            "module Words start syntax Word = \"old\";",
        ),
    ]
    .into_iter()
    .map(|(source, code)| ModuleSource {
        source: source.into(),
        code: code.into(),
    })
    .collect();
    let mut session = Session::new();
    let evaluate = |session: &mut Session, workspace: &[ModuleSource], code| {
        session
            .evaluate_workspace_with_interrupt(
                "test:///grammar-reuse",
                code,
                source,
                workspace,
                &|| false,
            )
            .result
    };
    let original = evaluate(&mut session, &workspace, r#"both("old");"#);
    assert!(original.diagnostic.is_none(), "{original:?}");
    assert_eq!(original.value.as_deref(), Some("true"));
    let retained = evaluate(&mut session, &workspace, "oldBoth = both;");
    assert!(retained.diagnostic.is_none(), "{retained:?}");

    workspace[3].code = r#"module Words start syntax Word = "new";"#.into();
    let edited = evaluate(&mut session, &workspace, r#"both("new");"#);
    assert!(edited.diagnostic.is_none(), "{edited:?}");
    assert_eq!(edited.value.as_deref(), Some("true"));
    let retained = evaluate(&mut session, &workspace, r#"oldBoth("old");"#);
    assert!(retained.diagnostic.is_none(), "{retained:?}");
    assert_eq!(retained.value.as_deref(), Some("true"));
    assert_eq!(
        evaluate(&mut session, &workspace, "both(\"old\");")
            .diagnostic
            .unwrap()
            .kind,
        "ParseError"
    );
    workspace[3].code = "module Words start syntax Word = Unknown;".into();
    let result = evaluate(&mut session, &workspace, "true;");
    assert_eq!(
        result.diagnostic.unwrap().location.source,
        workspace[3].source
    );
}

#[test]
fn concrete_tree_indexing_uses_context_free_children() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "import Exception;",
        r"layout Space = [\ ]*;",
        "lexical Digit = [0-9]+;",
        r#"start syntax Range = Digit left "-" 'to' Digit right;"#,
        "syntax Marker = \"!\";",
        r#"Range r = parse(#Range, "11 - TO 22");"#,
        r#"Tree root = parse(#start[Range], " 11 - TO 22 ");"#,
        r#"bool bounds() {
            try { r[2]; }
            catch IndexOutOfBounds(2): return true;
            return false;
        }"#,
        r#"bool empty() {
            try { parse(#Marker, "!")[0]; }
            catch EmptyList(): return true;
            return false;
        }"#,
    ] {
        ok(&mut session, code);
    }

    for code in [
        r#""<r[0]>,<r[1]>,<r[-1]>" == "11,22,22";"#,
        r#"r[0] == r.left && r[1] == r.right && r[0].src == r.left.src;"#,
        r#"root[0] == root.top && root[0][1] == root.top.right;"#,
        "bounds() && empty();",
    ] {
        assert_eq!(ok(&mut session, code).as_deref(), Some("true"), "{code}");
    }

    let result = session.evaluate("test:///wrong-tree-index", r#"r["x"];"#);
    let diagnostic = result.diagnostic.expect("Reject a string index.");
    assert_eq!(diagnostic.kind, "UnexpectedType");
    assert_eq!(diagnostic.location.offset, 2);
}
