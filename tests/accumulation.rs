use rascal_wasm_interpreter::Session;
use std::cell::Cell;

fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///accumulation", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}

#[test]
fn maps_enumerate_keys_through_existing_search() {
    let mut session = Session::new();
    for code in [
        "{k | k <- (1:10,2:20)} == {1,2};",
        "{n | int n <- (1:10,\"x\":20)} == {1};",
        "all(k <- (1:10,2:20), k in {1,2});",
        "(0 | it+k | k <- (1:10,2:20)) == 3;",
        "(bool(){map[int,int] m=(1:10,2:20);set[int] seen={};for(k<-m){seen+={k};m=(9:0);}return seen=={1,2};})();",
    ] {value(&mut session,code,"true");}
}

#[test]
fn loops_accumulate_nested_values_and_labeled_appends() {
    let mut session = Session::new();
    value(&mut session, "for(x<-[1,2]) append x*2;", "[2,4]");
    value(
        &mut session,
        "outer: for(x<-[1,2]) {for(y<-[3,4]) append outer: <x,y>;}",
        "[<1,3>,<1,4>,<2,3>,<2,4>]",
    );
    value(&mut session, "for(x<-[1,2]) append [x];", "[[1],[2]]");
    value(
        &mut session,
        "(list[int](){int n=0;return while(n<3){n+=1;append n;}})();",
        "[1,2,3]",
    );
    value(
        &mut session,
        "(list[int](){int n=0;return do {n+=1;append n;}while(n<2);})();",
        "[1,2]",
    );
    value(&mut session, "{for(x<-[1,2]) append x*3;}", "[3,6]");
}

#[test]
fn labeled_control_and_failure_keep_completed_appends() {
    let mut session = Session::new();
    value(
        &mut session,
        "out: for(x<-[1,2,3]) {append x;if(x==2) break out;}",
        "[1,2]",
    );
    value(
        &mut session,
        "out: for(x<-[1,2,3]) {if(x==2) continue out;append x;}",
        "[1,3]",
    );
    value(
        &mut session,
        "out: for(x<-[1,2,3]) {append x;if(x==2) fail out;append x*10;}",
        "[1,10,2,3,30]",
    );
    value(&mut session,"(int(){int result=0;choice: if(x<-[1,2,3]){if(x<3) fail choice;result=x;}return result;})();","3");
}

#[test]
fn closures_retain_the_defining_append_target_and_collector_handles_cycles() {
    let mut session = Session::new();
    value(&mut session, "void() saved=(){};", "void ();");
    value(
        &mut session,
        "outer: for(x<-[1,2]) {void local(){append outer: x;}saved=local;local();}",
        "[1,2]",
    );
    let result = session.evaluate("test:///closed-accumulator", "saved();");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(
        &mut session,
        "outer: for(x<-[1]) {void local(){append outer: 7;}saved=local;}",
        "[]",
    );
    value(&mut session, "saved();", "void");
    value(&mut session, "saved();", "void");
    value(
        &mut session,
        "for(x<-[1]) append int(int n){return x+n;};",
        "[int (int);]",
    );
    value(&mut session, "1+1;", "2");
}

#[test]
fn interruption_discards_active_results_and_preserves_completed_ordinary_writes() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    let calls = Cell::new(0usize);
    let result = session.evaluate_with_interrupt(
        "test:///interrupt-accumulation",
        "while(true){count+=1;append count;}",
        &|| {
            calls.set(calls.get() + 1);
            calls.get() > 100_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let count = session.evaluate("test:///after-accumulation", "count>0;");
    assert_eq!(count.value.as_deref(), Some("true"));
    value(&mut session, "for(x<-[4,5]) append x;", "[4,5]");
    let outside = session.evaluate("test:///outside-accumulation", "append 9;");
    assert_eq!(outside.diagnostic.unwrap().kind, "UnguardedAppend");
}
