use rascal_wasm_interpreter::Session;
fn ok(session: &mut Session, code: &str) -> Option<String> {
    let result = session.evaluate("test:///concrete", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result.value
}
fn session() -> Session {
    let mut s = Session::new();
    for code in [
        "import ParseTree;",
        "layout WS=[\\ \\t\\n]*;",
        "lexical Digits=[0-9]+;",
        "syntax Expr=number: Digits digits;",
        "syntax Block=block: \"{\" Expr* children \"}\";",
    ] {
        ok(&mut s, code);
    }
    s
}

#[test]
fn print_symbol_formats_grammar_and_type_symbols_like_the_jvm() {
    let mut s = Session::new();
    for code in [
        "import ParseTree;",
        r#"Symbol token = sort("Item");"#,
        r#"Symbol ws = layouts("L");"#,
    ] {
        ok(&mut s, code);
    }
    for (code, expected) in [
        (
            r#"<ParseTree::printSymbol(ws,true), printSymbol(ws,false)>;"#,
            r#"<"layout[\"L\"]","">"#,
        ),
        (
            r#"<printSymbol(seq([ws,token,ws]),true), printSymbol(seq([ws,token,ws]),false)>;"#,
            r#"<"( Item layout[\"L\"])","( Item)">"#,
        ),
        (
            r#"<printSymbol(\iter-seps(token,[ws]),true), printSymbol(\iter-seps(token,[ws]),false)>;"#,
            r#"<"{Item layout[\"L\"]}+","Item+">"#,
        ),
        (
            r#"<printSymbol(\iter-star-seps(token,[ws,lit(",")]),true), printSymbol(\iter-star-seps(token,[ws,lit(",")]),false)>;"#,
            r#"<"{Item \",\"}*","{Item \",\"}*">"#,
        ),
        (
            r#"<printSymbol(conditional(token,{\begin-of-line(), \except("a")}),false), printSymbol(conditional(token,{precede(lit("!")),follow(lit("?"))}),true)>;"#,
            r#"<"^ Item!a $","\"!\" \<\< Item \>\> \"?\"">"#,
        ),
        (
            "<printSymbol((#map[str,list[int]]).symbol,false), printSymbol((#int (str)).symbol,false)>;",
            r#"<"map[str,list[int]]","int(str)">"#,
        ),
        (
            r#"<printSymbol(\parameter("T",\value()), false), printSymbol(\alias("Alias",[\int()],\str()), false), printSymbol(\cons(\adt("Type",[]),"make",[\str()]), false)>;"#,
            r#"<"&T","Alias[int]","cons(adt(\"Type\",[]),\"make\",[str()])">"#,
        ),
        (
            r#"printSymbol(\char-class([range(9,10),range(32,32)]),true);"#,
            r#""[\\t-\\n\\ ]""#,
        ),
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some(expected), "{code}");
    }
    let bad_call = s.evaluate("test:///concrete", "printSymbol(token, 1);");
    assert_eq!(bad_call.diagnostic.unwrap().kind, "CallFailed");
}

#[test]
fn quotations_match_typed_holes_and_keep_tree_fields() {
    let mut s = session();
    ok(&mut s, "Expr e=(Expr)`123`;");
    assert_eq!(ok(&mut s, "\"<e.digits>\";"), Some("\"123\"".into()));
    assert_eq!(
        ok(&mut s, "(Expr)`<Digits n>` := e && \"<n>\"==\"123\";"),
        Some("true".into())
    );
    assert_eq!(ok(&mut s, "e is number;"), Some("true".into()));
    assert_eq!(ok(&mut s, "e has digits;"), Some("true".into()));
    ok(&mut s, "Digits d=e.digits;");
    assert_eq!(
        ok(&mut s, "\"<(Expr)`<Digits d>`>\";"),
        Some("\"123\"".into())
    );
}
#[test]
fn syntax_list_captures_enumerate_tree_elements() {
    let mut s = session();
    ok(&mut s, "Block b=(Block)`{1 2 3}`;");
    assert_eq!(
        ok(
            &mut s,
            "(Block)`{<Expr* xs>}` := b && [\"<x>\" | Expr x <- xs]==[\"1\",\"2\",\"3\"];"
        ),
        Some("true".into())
    );
    assert_eq!(
        ok(&mut s, "[\"<x>\" | /Expr x := b]==[\"1\",\"2\",\"3\"];"),
        Some("true".into())
    );
}

#[test]
fn concrete_equality_skips_layout_but_collection_keys_keep_it() {
    let mut s = session();
    ok(&mut s, "syntax Pair=pair: \"a\" \"b\";");
    ok(&mut s, "Pair p=parse(#Pair,\"a b\");");
    ok(&mut s, "Pair q=parse(#Pair,\"a\\nb\");");
    // Different source lines remain part of the tree's keyword parameters.
    assert_eq!(ok(&mut s, "p==q;"), Some("false".into()));
    ok(&mut s, "Pair r=parse(#Pair,\"a\\tb\");");
    assert_eq!(ok(&mut s, "p==r;"), Some("true".into()));
    assert_eq!(ok(&mut s, "p in {r};"), Some("false".into()));
}

#[test]
fn concrete_patterns_match_case_insensitive_literals_by_production() {
    let mut s = Session::new();
    ok(&mut s, "lexical Word = 'if' [a-zA-Z];");
    for (code, expected) in [
        ("(Word) `IFx` := (Word) `ifx`;", "true"),
        ("(Word) `IFx` := (Word) `ifX`;", "false"),
        ("(Word) `IFx` == (Word) `ifx`;", "false"),
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn quotations_keep_source_offsets_and_inserted_tree_locations() {
    let mut s = session();
    for code in [
        "lexical Token = [a-z]+;",
        r#"syntax Pair = Token a "\>" Token b;"#,
        r"Pair p = (Pair) `a \> b`;",
        "Token n = p.a;",
        r"Pair q = (Pair) `<Token n> \> c`;",
        "Token r = (Token) `<Token n>`;",
    ] {
        ok(&mut s, code);
    }
    for code in [
        r"p.src == |test:///concrete|(17,5) && p.b.src == |test:///concrete|(22,1);",
        r"q.src == |test:///concrete|(17,21) && q.b.src == |test:///concrete|(30,1);",
        "q.a.src == p.a.src && r == n;",
        "(Token) `a` != (Token) `a` && (Token) `a` := (Token) `a`;",
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn ambiguity_queries_expose_the_cluster_and_its_descendants() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        r#"syntax A = "e";"#,
        "lexical B = [e];",
        r#"syntax E = A | B | E "+" E;"#,
        "syntax P = E;",
        r#"E tree = parse(#E, "e+e", allowAmbiguity=true);"#,
    ] {
        ok(&mut session, code);
    }
    for code in [
        "/A _ := tree;",
        r#"amb({E _,E _}) := firstAmbiguity(#P, "e");"#,
        r#"firstAmbiguity(#P, "e").src == |unknown:///|;"#,
    ] {
        assert_eq!(ok(&mut session, code).as_deref(), Some("true"), "{code}");
    }
    let rejected = session.evaluate("test:///concrete", r#"firstAmbiguity(#P, "x");"#);
    assert_eq!(rejected.diagnostic.unwrap().kind, "ParseError");
}

#[test]
fn ambiguous_tree_keeps_its_nonterminal_type_through_a_generic_function() {
    let mut s = session();
    ok(&mut s, r#"syntax B = "b" | [b];"#);
    ok(&mut s, "&T <: Tree keep(&T <: Tree tree) = tree;");
    ok(&mut s, r#"B result = keep([B] "b");"#);
    assert_eq!(
        ok(&mut s, "{_,_} := result.alternatives;").as_deref(),
        Some("true")
    );
}

#[test]
fn labeled_syntax_fields_can_be_replaced_by_a_tree_of_the_field_type() {
    let mut s = session();
    ok(&mut s, r#"syntax Pair = Expr left "+" Expr right;"#);
    ok(&mut s, r#"Pair old = [Pair] "1+2";"#);
    ok(&mut s, "Pair updated = old;");
    ok(&mut s, r#"updated.right = [Expr] "3";"#);
    assert_eq!(
        ok(&mut s, r#""<old>;<updated>";"#).as_deref(),
        Some(r#""1+2;1+3""#)
    );
    assert_eq!(
        ok(&mut s, r#""<old[left=[Expr] "4"]>";"#).as_deref(),
        Some(r#""4+2""#)
    );
    let result = s.evaluate("test:///concrete", r#"updated.right = "3";"#);
    assert_eq!(result.diagnostic.unwrap().kind, "UnexpectedType");
}

#[test]
fn regular_syntax_types_use_grammar_entries_and_companion_lists() {
    let mut s = Session::new();
    for code in [
        "import ParseTree;",
        r"layout WS = [\ ]*;",
        r#"syntax A = "a";"#,
        r#"syntax B = "b";"#,
    ] {
        ok(&mut s, code);
    }
    let absent = s.evaluate("test:///concrete", r#"parse(#(A*), "a");"#);
    assert_eq!(absent.diagnostic.unwrap().kind, "UndeclaredNonTerminal");
    for code in [
        "syntax As = A*;",
        "syntax MaybeA = A?;",
        "syntax Either = (A | B);",
        "syntax EmptyPair = () ();",
    ] {
        ok(&mut s, code);
    }
    assert_eq!(
        ok(
            &mut s,
            r#"#(A*).symbol == \iter-star-seps(sort("A"), [layouts("LAYOUTNAME")]);"#
        )
        .as_deref(),
        Some("true")
    );
    for code in [
        r#"A+ _ := parse(#(A*), "a a");"#,
        r#"A* _ := parse(#(A+), "a a");"#,
        r#"(A?) _ := parse(#(A?), "");"#,
        r#"(()) _ := parse(#(), "");"#,
        r#"(A|B) _ := parse(#(B|A), "b");"#,
        "A* _ := (A*) `a a`;",
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn concrete_value_patterns_ignore_layout() {
    let mut session = Session::new();
    for code in [
        r#"layout WS = " "*;"#,
        r#"syntax Item = "b" | "c";"#,
        r#"syntax Pair = "a" Item;"#,
        "Pair pinned = (Pair) `a b`;",
    ] {
        ok(&mut session, code);
    }
    assert_eq!(
        ok(&mut session, "pinned := (Pair) `a  b`;").as_deref(),
        Some("true")
    );
    assert_eq!(
        ok(&mut session, "pinned := (Pair) `a  c`;").as_deref(),
        Some("false")
    );
}

#[test]
fn character_class_types_reify_and_accept_character_trees() {
    let mut session = Session::new();
    ok(&mut session, "import ParseTree;");
    for code in [
        r#"(#[\a41\u0042\U01F600]).symbol == \char-class([range(65,66),range(128512,128512)]);"#,
        r#""<#![]>" == "![]";"#,
        r#"{[A-Z] c = char(65); "<c>" == "A";}"#,
    ] {
        assert_eq!(ok(&mut session, code).as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn tree_constructor_accepts_mixed_tree_and_syntax_children() {
    let mut session = Session::new();
    ok(&mut session, "import ParseTree;");
    let code = r#""<appl(prod(sort("Pair"),[],{}),[char(65),appl(regular(\iter-star(lex("Digits"))),[])])>" == "A";"#;
    assert_eq!(ok(&mut session, code).as_deref(), Some("true"));
}

#[test]
fn generic_regular_types_match_their_element_and_separator_symbols() {
    let mut session = Session::new();
    for code in [
        r#"syntax AB = "a" | "b";"#,
        r#"syntax Seq = {AB ","}* seq;"#,
        "int tally({&E &S}* items) = (0 | it + 1 | _ <- items);",
        "int simple(&E* items) = (0 | it + 1 | _ <- items);",
    ] {
        ok(&mut session, code);
    }
    assert_eq!(
        ok(&mut session, r#"tally(([Seq] "a,b").seq);"#).as_deref(),
        Some("2")
    );
    let rejected = session.evaluate("test:///concrete", r#"simple(([Seq] "a,b").seq);"#);
    assert_eq!(rejected.diagnostic.unwrap().kind, "CallFailed");
}

#[test]
fn regular_syntax_types_in_variable_declarations() {
    let mut s = Session::new();
    for code in [
        r#"syntax A = "a";"#,
        "syntax As = A*;",
        r#"syntax Commas = {A ","}+ items;"#,
        "A* values = (A*) `aa`;",
        r#"{A ","}+ separated = ((Commas) `a,a`).items;"#,
        "int a = 2;",
        "int x = 3;",
    ] {
        ok(&mut s, code);
    }
    assert_eq!(ok(&mut s, "A* _ := values;").as_deref(), Some("true"));
    assert_eq!(
        ok(&mut s, r#"{A ","}+ _ := separated;"#).as_deref(),
        Some("true")
    );
    assert_eq!(ok(&mut s, "a*x;").as_deref(), Some("6"));
}

#[test]
fn syntax_list_holes_split_and_reassemble_with_layout() {
    let mut s = Session::new();
    for code in [
        r"layout L = [\ ]*;",
        r#"syntax A = "a" | "b";"#,
        r#"syntax R = "[" A* items "]";"#,
        r#"syntax S = "[" {A ","}* items "]";"#,
        "R input = (R) `[a b b a]`;",
        "S csv = (S) `[a, b , b, a]`;",
        "A* empty = ((R) `[]`).items;",
        r#"{A ","}* emptyCsv = ((S) `[]`).items;"#,
    ] {
        ok(&mut s, code);
    }
    for (code, expected) in [
        (
            r#"[<"<l>", "<r>"> | (R) `[<A* l> b <A* r>]` := input];"#,
            r#"[<"a","b a">,<"a b","a">]"#,
        ),
        (
            r#"[<"<l>", "<r>"> | (R) `[<A+ l> <A+ r>]` := input];"#,
            r#"[<"a","b b a">,<"a b","b a">,<"a b b","a">]"#,
        ),
        (
            r#"[<"<l>", "<r>"> | (S) `[<{A ","}* l>,b,<{A ","}* r>]` := csv];"#,
            r#"[<"a","b, a">,<"a, b","a">]"#,
        ),
        (
            r#"{ R out = (R) `[a <A* empty> b]`; "<out>"; }"#,
            r#""[ab]""#,
        ),
        (
            r#"{ S out = (S) `[a , <{A ","}* emptyCsv> , b]`; "<out>"; }"#,
            r#""[ab]""#,
        ),
        (
            r#"{ {A ","}* items = ((S) `[a, a]`).items; S out = (S) `[<{A ","}* items>, <{A ","}* items>]`; "<out>"; }"#,
            r#""[a, a, a, a]""#,
        ),
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn optional_syntax_holes_capture_empty_or_single_element() {
    let mut s = Session::new();
    for code in [
        r"layout L = [\ ]*;",
        r#"syntax A = "a";"#,
        r#"syntax R = "[" A? part "]";"#,
    ] {
        ok(&mut s, code);
    }
    for code in [
        r#"[<"<part>", ["<x>" | A x <- part]> | (R) `[<A? part>]` := (R) `[]`] == [<"", []>];"#,
        r#"[<"<part>", ["<x>" | A x <- part]> | (R) `[<A? part>]` := (R) `[a]`] == [<"a", ["a"]>];"#,
        r#"{ part = ((R) `[a]`).part; R out = (R) `[<A? part>]`; "<out>" == "[a]"; }"#,
    ] {
        assert_eq!(ok(&mut s, code).as_deref(), Some("true"), "{code}");
    }
}
