use rascal_wasm_interpreter::Session;

fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///node-values", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(result.value.as_deref(), Some(expected), "{code}");
}
fn error(session: &mut Session, code: &str, kind: &str) {
    let result = session.evaluate("test:///node-values", code);
    let diagnostic = result.diagnostic.expect(code);
    assert_eq!(diagnostic.kind, kind, "{code}");
    assert_eq!(diagnostic.location.source, "test:///node-values");
    assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
}

#[test]
fn general_nodes_keep_immutable_keywords_and_report_field_errors() {
    let mut session = Session::new();
    value(
        &mut session,
        "node original = \"f\"(1, flag=true);",
        "\"f\"(1,flag=true)",
    );
    value(
        &mut session,
        "node changed = original[extra=9];",
        "\"f\"(1,extra=9,flag=true)",
    );
    value(&mut session, "original has extra", "false");
    value(&mut session, "changed has extra", "true");
    value(&mut session, "changed.extra?", "true");
    value(&mut session, "changed.extra", "9");
    value(&mut session, "original.extra?", "false");
    error(&mut session, "original.extra", "NoSuchField");
    error(&mut session, "changed.extra = 10;", "UndeclaredField");
    value(&mut session, "changed.extra", "9");
    value(&mut session, "original", "\"f\"(1,flag=true)");
}

#[test]
fn closures_in_node_children_and_keywords_survive_later_commands() {
    let mut session = Session::new();
    value(
        &mut session,
        "node child(int x) = \"keep\"(int () { x += 1; return x; });",
        "node child(int);",
    );
    value(
        &mut session,
        "node kwClosure(int x) = \"keep\"(callback=int () { x += 1; return x; });",
        "node kwClosure(int);",
    );
    value(&mut session, "node a = child(10);", "\"keep\"(int ();)");
    value(
        &mut session,
        "node b = kwClosure(20);",
        "\"keep\"(callback=int ();)",
    );
    // The typed pattern obtains a callable from a value-typed child or keyword.
    value(
        &mut session,
        "int invoke(int () f) = f();",
        "int invoke(int ());",
    );
    value(&mut session, "invoke(a[0])", "11");
    value(&mut session, "invoke(b.callback)", "21");
    value(&mut session, "invoke(a[0])", "12");
    value(&mut session, "invoke(b.callback)", "22");
}

#[test]
fn node_library_uses_children_and_explicit_keywords_for_nodes_and_adts() {
    let mut session = Session::new();
    session.evaluate("test:///node-values", "import Node;");
    value(&mut session, "Node::arity(\"f\"(1,2,k=3))", "2");
    value(&mut session, "Node::getName(\"f\"(1))", "\"f\"");
    value(&mut session, "Node::getChildren(\"f\"(1,true))", "[1,true]");
    value(
        &mut session,
        "Node::getKeywordParameters(\"f\"(k=3))",
        "(\"k\":3)",
    );
    let result = session.evaluate(
        "test:///node-values",
        "data Box[&T] = box(&T item, int k=0);",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    value(&mut session, "Node::getKeywordParameters(box(1))", "()");
    value(
        &mut session,
        "Node::getKeywordParameters(box(1,k=3))",
        "(\"k\":3)",
    );
    value(&mut session, "Node::getChildren(box(1,k=3))", "[1]");
    value(&mut session, "\"box\"(1,k=3) == box(1,k=3)", "false");
    value(&mut session, "box(1,k=3) == \"box\"(1,k=3)", "false");
}

#[test]
fn unset_removes_explicit_keywords_and_restores_defaults() {
    let mut session = Session::new();
    session.evaluate("test:///node-values", "import Node;");
    value(
        &mut session,
        r#"getKeywordParameters(unset("n"(1,k=2,other=3), "k"))"#,
        r#"("other":3)"#,
    );
    value(
        &mut session,
        r#"Node::unset("n"(1,k=2), {"missing", "k"}) == "n"(1)"#,
        "true",
    );
    let data = session.evaluate("test:///node-values", "data Box = box(int item, int k=0);");
    assert!(data.diagnostic.is_none(), "{data:?}");
    value(&mut session, "Box original = box(1,k=3);", "box(1,k=3)");
    value(&mut session, "unset(original).k", "0");
    value(&mut session, "unset(original, {}) == original", "true");
    value(&mut session, "original.k", "3");
    error(&mut session, "unset(original, {1})", "CallFailed");
}

#[test]
fn node_slice_assignment_preserves_name_keywords_and_the_old_value() {
    let mut session = Session::new();
    value(
        &mut session,
        "node old = \"f\"(0,1,2,3,4,k=true);",
        "\"f\"(0,1,2,3,4,k=true)",
    );
    value(
        &mut session,
        "node changed = old;",
        "\"f\"(0,1,2,3,4,k=true)",
    );
    value(
        &mut session,
        "changed[1..3] = [8];",
        "\"f\"(0,8,8,3,4,k=true)",
    );
    value(&mut session, "changed", "\"f\"(0,8,8,3,4,k=true)");
    value(&mut session, "old[4,2..]", "[4,2,0]");
    value(&mut session, "old", "\"f\"(0,1,2,3,4,k=true)");
    error(&mut session, "changed[0] = 9;", "UnsupportedOperation");
    error(&mut session, "changed[..] = [];", "IndexOutOfBounds");
    value(&mut session, "changed", "\"f\"(0,8,8,3,4,k=true)");
}
