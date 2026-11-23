use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn original_salix_node_module_loads_without_source_changes() {
    let sources = vec![
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main\nimport salix::Node;".into(),
        },
        ModuleSource {
            source: "workspace:///salix/Node.rsc".into(),
            code: include_str!("../libraries/salix/src/salix/Node.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for code in [
        "1+1==2;",
        r#"propsOf([prop("checked","true"),attr("id","counter")])==("checked":"true");"#,
        r#"attrsOf([attr("id","counter")])==("id":"counter");"#,
        r#"attrsOf([attr("class","first"),attr("class","second"),attr("id","counter")])==("class":"first second","id":"counter");"#,
        r#"toHtml(hnode(txt(),contents="hello"))=="hello";"#,
        r#"toHtml(hnode(element(),tagName="span",kids=[hnode(txt(),contents="1")]))=="\<span \>1\</span\>";"#,
        r#"(bool(){Node n=hnode(element(),tagName="span",props=("value":"x"),extra=("flag":true));Node b=bareHtml(n);return b.tagName=="span" && b.props==() && b.extra==() && n.props==("value":"x");})();"#,
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///salix-node",
                code,
                &sources[1].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn module_tags_preserve_source_locations_and_atomic_reloads() {
    let source = "workspace:///Tagged.rsc";
    let good="@license{outer {nested} \\{quoted\\} }\n@contributor{author}\nmodule Tagged\n@description{A value with {nested} documentation.}\npublic int n=3;\n@doc{fn}\n@description{Read the current value.}\npublic int get()=n;";
    let mut sources = vec![ModuleSource {
        source: source.into(),
        code: good.into(),
    }];
    let mut session = Session::new();
    let result = session
        .evaluate_workspace_with_interrupt("test:///tags", "get()==3", source, &sources, &|| false)
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
    sources[0].code = good.replace("@doc{fn}", "@unsupported");
    let result = session
        .evaluate_workspace_with_interrupt("test:///tags", "n=99;", source, &sources, &|| false)
        .result;
    let d = result.diagnostic.unwrap();
    assert_eq!(d.kind, "UnsupportedOperation");
    assert_eq!(d.location.source, source);
    assert_eq!(
        d.location.offset,
        sources[0].code.find("@unsupported").unwrap()
    );
    sources[0].code = good.into();
    let result = session
        .evaluate_workspace_with_interrupt("test:///tags", "get()==3", source, &sources, &|| false)
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
