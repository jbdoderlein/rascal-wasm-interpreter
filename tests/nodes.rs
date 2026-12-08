use rascal_wasm_interpreter::Session;

fn value(s: &mut Session, code: &str, expected: &str) {
    let actual = s.evaluate("test:///node", code);
    assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    assert_eq!(
        actual.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}

#[test]
fn nodes_support_patterns_visits_fields_and_snapshots() {
    let mut s = Session::new();
    for (code, expected) in [
        (
            r#"node root="object"("child"(1),active=true);"#,
            r#""object"("child"(1),active=true)"#,
        ),
        (
            r#"root[0]=="child"(1) && root.active==true && root has active && root is object"#,
            "true",
        ),
        (
            r#"node previous=root;"#,
            r#""object"("child"(1),active=true)"#,
        ),
        (
            r#"root=root[active=false];"#,
            r#""object"("child"(1),active=false)"#,
        ),
        ("previous.active==true && root.active==false", "true"),
        (
            r#""object"(node c,active=bool a):=root && c=="child"(1) && !a"#,
            "true",
        ),
        (r#"object(node c):=root && c=="child"(1)"#, "true"),
        (r#"!("object"(_,missing=_):=root)"#, "true"),
        (
            r#"(visit(root){case int n=>n+1})=="object"("child"(2),active=false)"#,
            "true",
        ),
        (
            r#"(visit(root){case bool b=>!b})=="object"("child"(1),active=true)"#,
            "true",
        ),
        (r#"list[value] fields="point"(1,2,3)[1..];"#, "[2,3]"),
        (
            r#"["point"(1)]==["point"(1)] && ("point"(1):7)["point"(1)]==7"#,
            "true",
        ),
    ] {
        value(&mut s, code, expected);
    }
}

#[test]
fn literal_node_patterns_support_backtracking_and_function_dispatch() {
    let mut s = Session::new();
    for (code, expected) in [
        (
            r#"int count("object"(items=list[int] xs))=(0|it+x|x<-xs);"#,
            "int count(node);",
        ),
        (r#"count("object"(items=[1,2,3]))"#, "6"),
        (
            r#"[<prefix,suffix>|"items"([*int prefix,*int suffix]):="items"([1,2])]==[<[],[1,2]>,<[1],[2]>,<[1,2],[]>]"#,
            "true",
        ),
        (
            r#"[x|"object"(n=int x)<-["object"(n=3),"other"(n=4),"object"()]]"#,
            "[3]",
        ),
    ] {
        value(&mut s, code, expected);
    }
}

#[test]
fn node_library_preserves_varargs_and_removes_nested_keywords() {
    let mut s = Session::new();
    value(&mut s, "import Node;", "void");
    for code in [
        r#"makeNode("f", [1,2], keywordParameters=("kw":3)) == "f"(1,2,kw=3);"#,
        r#"makeNode("f", [1,2], 3) == "f"([1,2],3);"#,
        r#"makeNode("f", [[1,2]]) == "f"([1,2]);"#,
        r#"unsetRec(["n"(k=2),{"n"(k=1),"n"(k=2)}]) == ["n"(),{"n"()}];"#,
        r#"unsetRec(("k"(p=1):1, "k"():2)) == ("k"():1);"#,
        r#"unsetRec("n"(child="x"(remove=1, keep=2), remove=3), "remove") == "n"(child="x"(keep=2));"#,
        r#"delAnnotationsRec("n"("x"(a=1), b=2)) == "n"("x"());"#,
    ] {
        value(&mut s, code, "true");
    }
}
