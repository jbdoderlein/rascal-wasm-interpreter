use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn trace_layout_handles_alignment_and_propagation() {
    let workspace: serde_json::Value = serde_json::from_str(include_str!(
        "../examples/spacetime-ql/sources/modules.json"
    ))
    .unwrap();
    let layout: ModuleSource = serde_json::from_value(
        workspace["modules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| {
                m["code"]
                    .as_str()
                    .unwrap()
                    .contains("module spacetime::view::Layout\n")
            })
            .unwrap()
            .clone(),
    )
    .unwrap();
    let main = ModuleSource {source:"test:///LayoutProbe.rsc".into(), code:
        "module LayoutProbe\nimport spacetime::view::Layout;\nbool alignment() = columnLayout({<0,false,1>,<1,false,2>,<0,true,3>},(3:1),{0,1,2,3}) == (0:0,1:1,2:2,3:1);\nbool propagation() = columnLayout({<0,false,2>,<2,false,1>,<1,false,3>},(),{0,1,2,3}) == (0:0,2:1,1:2,3:3);".into()};
    let mut session = Session::new();
    for code in ["alignment();", "propagation();"] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///layout",
                code,
                &main.source,
                &[main.clone(), layout.clone()],
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}
