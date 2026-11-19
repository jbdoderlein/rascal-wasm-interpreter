use rascal_wasm_interpreter::{ModuleSource, Session};
fn value(s: &mut Session, code: &str, expected: &str) {
    let r = s.evaluate("test:///salix-library", code);
    assert!(r.diagnostic.is_none(), "{code}: {r:?}");
    assert_eq!(r.value.as_deref().unwrap_or("void"), expected, "{code}");
}
#[test]
fn optional_model_values_and_numeric_patch_bounds_work_without_java() {
    let mut s = Session::new();
    for (code, expected) in [
        ("import util::Maybe;", "void"),
        ("import util::Math;", "void"),
        ("Maybe[int] absent=nothing();", "nothing()"),
        ("Maybe[int] present=just(3);", "just(3)"),
        (
            "present.val==3 && absent is nothing && just(int n):=present && n==3",
            "true",
        ),
        (
            "util::Maybe::just(3)==present && util::Maybe::nothing()==absent",
            "true",
        ),
        ("util::Maybe::Maybe[int] q=just(4);", "just(4)"),
        ("min(4,7)==4 && util::Math::max(4,7)==7", "true"),
        ("(bool(){value n=3;return min(n,7)==3;})();", "true"),
        ("import util::Maybe;", "void"),
        ("present.val==3", "true"),
    ] {
        value(&mut s, code, expected);
    }
}
#[test]
fn type_inspection_and_casts_follow_dynamic_values() {
    let mut s = Session::new();
    value(&mut s, "import Type;", "void");
    for code in [
        "typeOf(3)==(#int).symbol",
        "typeOf([1,2])==(#list[int]).symbol",
        "typeOf(\"object\"(1,k=2))==(#node).symbol",
        "typeCast(#tuple[int first,int second],<1,2>).first==1",
        "(bool(){value v=[1,2];list[int] xs=typeCast(#list[int],v);return xs[0]+xs[1]==3;})();",
    ] {
        value(&mut s, code, "true");
    }
    value(&mut s, "data Term=leaf(int n,int extra=0);", "void");
    value(&mut s, "typeOf(leaf(1))==(#Term).symbol", "true");
    let r = s.evaluate("test:///cast-failure", "typeCast(#str,3);");
    let d = r.diagnostic.unwrap();
    assert_eq!(d.kind, "Throw");
    assert!(d.message.contains("typeCastException"));
    assert!(d.message.contains("int()"));
    assert_eq!(d.location.source, "test:///cast-failure");
    value(&mut s, "1+1", "2");
}
#[test]
fn workspace_dependencies_share_optional_types_and_keep_callbacks_after_reload() {
    let mut s = Session::new();
    let source = "workspace:///Main.rsc";
    let mut modules=vec![ModuleSource{source:source.into(),code:"module Main import util::Maybe; import Type; import Worker; Maybe[int] model=make(3); int answer()=read(model); Symbol info()=typeOf(model);".into()},ModuleSource{source:"workspace:///Worker.rsc".into(),code:"module Worker import util::Maybe; Maybe[int] make(int n)=just(n); int read(Maybe[int] m)=m.val;".into()}];
    for (code, expected) in [
        ("answer()==3 && info().name==\"Maybe\"", "true"),
        ("int() saved=answer;", "int answer();"),
    ] {
        let r = s
            .evaluate_workspace_with_interrupt("test:///libraries", code, source, &modules, &|| {
                false
            })
            .result;
        assert!(r.diagnostic.is_none(), "{r:?}");
        assert_eq!(r.value.as_deref(), Some(expected));
    }
    modules[1].code = modules[1].code.replace("just(n)", "just(n+1)");
    let r = s
        .evaluate_workspace_with_interrupt(
            "test:///libraries",
            "answer()==4 && saved()==3",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert!(r.diagnostic.is_none(), "{r:?}");
    assert_eq!(r.value.as_deref(), Some("true"));
}

#[test]
fn selected_library_cases_match_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/salix-libraries/cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        if case["freshSession"] == true {
            session = Session::new();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if let Some(kind) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, source, "{name}");
            if let Some(span) = case["nativeSpan"].as_array() {
                assert_eq!(
                    diagnostic.location.offset,
                    span[0].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.length,
                    span[1].as_u64().unwrap() as usize,
                    "{name}"
                );
            }
            if let Some(message) = case["nativeMessage"].as_str() {
                assert_eq!(diagnostic.message, message, "{name}");
            }
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["nativeExpected"]
                    .as_str()
                    .or(case["expected"].as_str())
                    .unwrap(),
                "{name}"
            );
        }
    }
}
