use rascal_wasm_interpreter::Session;

#[test]
fn recovery_resumes_at_the_second_error_with_longer_skips_pending() {
    let mut session = Session::new();
    let source = "test:///multiple-errors";
    for code in [
        "import ParseTree;",
        "import util::ParseErrorRecovery;",
        r"layout Layout = [\ ]* !>> [\ ];",
        "syntax AB = 'a' 'b';",
        r#"syntax End = "$";"#,
        "syntax T = AB AB AB End;",
        "syntax S = T;",
        r#"list[tuple[int,str,int]] errors(int attempts) {
            S tree = parse(#S, "acacab$", allowRecovery=true, allowAmbiguity=true,
                           maxRecoveryAttempts=attempts);
            return [<getErrorDot(e), getErrorText(e), e.parseError.offset>
                    | e <- findBestParseErrors(tree)];
        }"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }

    for (code, expected) in [
        ("errors(1);", r#"[<0,"acacab$",1>]"#),
        ("errors(2);", r#"[<2,"c",1>,<2,"c",3>]"#),
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn nested_pico_recovery_keeps_the_inner_list_alternatives() {
    let mut session = Session::new();
    let source = "test:///pico-recovery";
    for code in [
        r"import lang::pico::\syntax::Main;",
        "import ParseTree;",
        "import util::ParseErrorRecovery;",
        "import Exception;",
        r#"Program program = parse(#Program, "begin declare;\n  while input do\n    input x= 14;\n    output := 0\n  od\nend", allowRecovery=true, allowAmbiguity=true);"#,
        r#"list[Tree] assignments = [stat | /(Statement)stat := program, appl(error(_, _, _), _) := stat, "<stat>" == "input x= 14"];"#,
        r#"bool missingIndex() {
            try { assignments[0][1]; }
            catch ParseErrorRecovery(IndexOutOfBounds(1), loc origin): {
                return origin == assignments[0].src;
            }
            return false;
        }"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }

    for code in [
        "[getErrorDot(stat) | stat <- assignments] == [1,2];",
        "missingIndex();",
        r#"{ getErrorSymbol(t).name | t <- findAllParseErrors(program) } == {"assign", "loop"};"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn recovered_tree_access_uses_the_original_production_and_source() {
    let source = "test:///recovery-fields";
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "import Exception;",
        r#"Symbol p = label("pair", sort("Pair"));"#,
        r#"Symbol word = sort("Word");"#,
        r#"Production original = prod(p,[label("lhs",word),layouts("L"),label("rhs",word)],{});"#,
        "Tree terminal = appl(prod(word,[],{}),[char(97)]);",
        r"Tree skippedTree = appl(\skipped(word),[char(120)]);",
        r"Tree repaired = appl(\error(p,original,1),[terminal,skippedTree],src=|test:///tree|(0,2));",
        r#"bool fieldError() {
            try { repaired.rhs; }
            catch ParseErrorRecovery(NoSuchField("rhs"), loc where): { return where == repaired.src; }
            return false;
        }"#,
        r#"bool indexError() {
            try { repaired[1]; }
            catch ParseErrorRecovery(IndexOutOfBounds(1), loc where): { return where == repaired.src; }
            return false;
        }"#,
        r#"bool boundsError() {
            try { repaired[100]; }
            catch IndexOutOfBounds(100): { return true; }
            return false;
        }"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    for (code, expected) in [
        (
            "<repaired has lhs, repaired has rhs, repaired.lhs?, repaired.rhs?, repaired is pair>;",
            "<true,false,true,false,false>",
        ),
        (
            r#"<"<repaired.lhs>", "<repaired[0]>", "<repaired[-1]>">;"#,
            r#"<"a","a","a">"#,
        ),
        ("fieldError() && indexError() && boundsError();", "true"),
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn recovered_productions_keep_the_prefix_and_skipped_source() {
    let mut session = Session::new();
    let source = "test:///recovery";
    for code in [
        "import ParseTree;",
        "import util::ParseErrorRecovery;",
        r"layout Layout = [\ ]* !>> [\ ];",
        r#"syntax ABC = "a" "b" "c";"#,
        r#"syntax End = "$";"#,
        "syntax S = ABC End;",
        r#"S first = parse(#S, "a b x $", |test:///recovery|, allowRecovery=true, allowAmbiguity=true);"#,
        r#"S second = parse(#S, "a x c $", |test:///recovery|, allowRecovery=true);"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }

    for (tree, expected) in [
        (
            "first",
            r#"[<4,"x ",|test:///recovery|(0,6,<1,0>,<1,6>),|test:///recovery|(4,2,<1,4>,<1,6>),|test:///recovery|(4,1,<1,4>,<1,5>)>]"#,
        ),
        (
            "second",
            r#"[<2,"x c",|test:///recovery|(0,5,<1,0>,<1,5>),|test:///recovery|(2,3,<1,2>,<1,5>),|test:///recovery|(2,1,<1,2>,<1,3>)>]"#,
        ),
    ] {
        let code = format!(
            "[<getErrorDot(e), getErrorText(e), e.src, getSkipped(e).src, e.parseError> | e <- findBestParseErrors({tree})];"
        );
        let result = session.evaluate(source, &code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{tree}");
    }

    for code in [
        r#"parse(#S, "a b x $");"#,
        r#"parse(#S, "a b x $", allowRecovery=true, maxRecoveryAttempts=0);"#,
        r#"parse(#S, "a b x $", allowRecovery=true, maxRecoveryTokens=0);"#,
        r#"parse(#S, "a b", allowRecovery=true);"#,
    ] {
        let result = session.evaluate(source, code);
        assert_eq!(
            result.diagnostic.map(|d| d.kind).as_deref(),
            Some("ParseError"),
            "{code}: {:?}",
            result.value
        );
    }
}

#[test]
fn recovery_helpers_match_the_pinned_jvm_on_constructed_trees() {
    let mut session = Session::new();
    let source = "test:///error-recovery";
    for code in [
        "import ParseTree;",
        "import util::ParseErrorRecovery;",
        "import Exception;",
        r#"Symbol e = sort("E");"#,
        "Production p = prod(e, [], {});",
        r"Tree shortSkip = appl(\skipped(e), [char(120)]);",
        r"Tree longSkip = appl(\skipped(e), [char(120),char(121)]);",
        r"Tree shortErr = appl(\error(e,p,0), [shortSkip]);",
        r"Tree longErr = appl(\error(e,p,0), [longSkip]);",
        "Tree a = appl(p, [char(97)]);",
        "Tree b = appl(p, [char(98)]);",
        r"Tree outer = appl(\error(e,p,0), [shortErr, shortErr, longSkip]);",
        "Tree cluster = amb({a,b});",
        "Tree emptyAmb = amb({});",
        r#"bool rejected(Tree t) {
            try { disambiguateParseErrors(t, allowAmbiguity=false); }
            catch Java("Ambiguous", str m): { return m == "Ambiguous code (internal error), a"; }
            return false;
        }"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }

    for (code, expected) in [
        (
            "<hasParseErrors(a), hasParseErrors(shortSkip), hasParseErrors(shortErr), findAllParseErrors(outer)==[outer,shortErr]>;",
            "<false,false,true,true>",
        ),
        (
            "<disambiguateParseErrors(amb({shortErr, longErr}))==shortErr, disambiguateParseErrors(amb({a,shortErr}))==a>;",
            "<true,true>",
        ),
        ("hasParseErrors(amb({a,shortErr}));", "true"),
        ("findAllParseErrors(amb({a,shortErr}))==[shortErr];", "true"),
        (
            "findBestParseErrors(amb({longErr,shortErr}))==[shortErr];",
            "true",
        ),
        (
            "getSkipped(shortErr)==shortSkip && getErrorDot(shortErr)==0;",
            "true",
        ),
        (r#"getErrorText(longErr)=="xy";"#, "true"),
        ("pruneAmbiguities(cluster,maxDepth=1)==cluster;", "true"),
        ("pruneAmbiguities(cluster,maxDepth=-1)==cluster;", "true"),
        ("pruneAmbiguities(cluster,maxDepth=0) in {a,b};", "true"),
        ("pruneAmbiguities(emptyAmb,maxDepth=1)==emptyAmb;", "true"),
        ("rejected(amb({a,a[src=|test:///other|]}));", "true"),
        (
            "size(findAllParseErrors(appl(p,[shortErr[src=|test:///first|],shortErr[src=|test:///second|]])));",
            "2",
        ),
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }

    for code in [
        "pruneAmbiguities(emptyAmb,maxDepth=0);",
        "disambiguateParseErrors(emptyAmb);",
        "pruneAmbiguities(cluster,maxDepth=2147483648);",
    ] {
        let result = session.evaluate(source, code);
        assert_eq!(result.diagnostic.unwrap().kind, "Java", "{code}");
    }
}
