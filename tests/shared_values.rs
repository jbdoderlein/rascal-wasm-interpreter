use rascal_wasm_interpreter::Session;

#[test]
fn nested_updates_preserve_other_values_that_share_payloads() {
    let mut session = Session::new();
    let cases = [
        "data Cell = cell(list[int] xs);",
        "Cell original=cell([1,2]);",
        "Cell changed=original;",
        "changed.xs[0]=9;",
        "assert original==cell([1,2]) && changed==cell([9,2]);",
        "map[str,list[Cell]] originalMap=(\"k\":[original]);",
        "map[str,list[Cell]] changedMap=originalMap;",
        "changedMap[\"k\"][0].xs[1]=8;",
        "assert originalMap[\"k\"][0]==cell([1,2]) && changedMap[\"k\"][0]==cell([1,8]);",
        "tuple[Cell left,Cell right] pair=<original,original>;",
        "tuple[Cell left,Cell right] savedPair=pair;",
        "pair.left.xs=[3];",
        "assert pair.left==cell([3]) && pair.right==original && savedPair==<original,original>;",
        "set[int] first={1,2};",
        "set[int] second=first;",
        "second+={3};",
        "assert first=={1,2} && second=={1,2,3};",
        "list[Cell] before=[original];",
        "list[Cell] after=visit(before){case cell(list[int] xs)=>cell(xs+[3])};",
        "assert before==[cell([1,2])] && after==[cell([1,2,3])];",
    ];
    for code in cases {
        let result = session.evaluate("test:///shared-updates", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
}

#[test]
fn shared_containers_retain_closures_after_other_copies_are_updated() {
    let mut session = Session::new();
    for code in [
        "int() make(int n)=int(){n+=1;return n;};",
        "list[int()] original=[make(10)];",
        "list[int()] changed=original;",
        "changed[0]=make(100);",
        "assert original[0]()==11 && changed[0]()==101;",
        "changed=[];",
        "int unrelated=0;",
        "assert original[0]()==12;",
    ] {
        let result = session.evaluate("test:///shared-closures", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
}
