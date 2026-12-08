use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};

const ORIGIN: &str = "test:///qualified-constructors";

#[test]
fn ordinary_function_precedes_a_constructor_with_the_same_name() {
    let mut session = Session::new();
    for code in [
        "data Choice = choose() | choose(int item);",
        "bool choose() = true;",
    ] {
        ok(&mut session, code);
    }
    for code in [
        "choose();",
        "choose(5) == Choice::choose(5);",
        "Choice::choose() is choose;",
    ] {
        value(session.evaluate(ORIGIN, code), "true");
    }
}

fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected), "{result:?}");
}

fn ok(session: &mut Session, code: &str) {
    let result = session.evaluate(ORIGIN, code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
}

fn modules(entries: &[(&str, &str)]) -> Vec<ModuleSource> {
    entries
        .iter()
        .map(|(name, code)| ModuleSource {
            source: format!("workspace:///{name}.rsc"),
            code: (*code).into(),
        })
        .collect()
}

fn run(session: &mut Session, sources: &[ModuleSource], code: &str) -> Evaluation {
    session
        .evaluate_workspace_with_interrupt(ORIGIN, code, "workspace:///Main.rsc", sources, &|| {
            false
        })
        .result
}

#[test]
fn local_constructors_are_typed_callable_values() {
    let mut session = Session::new();
    ok(&mut session, "data Shape = shape(int n, int extra = 7);");
    ok(&mut session, "Shape(int) f = Shape::shape;");
    value(session.evaluate(ORIGIN, "f(3).extra;"), "7");
    value(
        session.evaluate(ORIGIN, "Shape::shape(4, extra=9) == shape(4, extra=9);"),
        "true",
    );
    ok(&mut session, "data Box[&T] = box(&T item);");
    value(session.evaluate(ORIGIN, "Box::box(3) == box(3);"), "true");
    ok(
        &mut session,
        "Shape shadow() { int shape = 9; return Shape::shape(1); }",
    );
    value(session.evaluate(ORIGIN, "shadow().n;"), "1");
}

#[test]
fn multiple_declarations_of_one_constructor_are_explicitly_unsupported() {
    let sources = modules(&[
        (
            "Main",
            "module Main import First; import Second; Shared make()=Shared::shared(1);",
        ),
        (
            "First",
            "module First data Shared=shared(int n, int extra=1);",
        ),
        (
            "Second",
            "module Second data Shared=shared(int n, int extra=2);",
        ),
    ]);
    let mut session = Session::new();
    let error = run(&mut session, &sources, "make();")
        .diagnostic
        .expect("Multiple declarations must not select a default silently.");
    assert_eq!(error.kind, "UnsupportedOverloading", "{error:?}");
}

#[test]
fn missing_members_do_not_fall_through_to_other_datatypes_or_aliases() {
    let mut session = Session::new();
    ok(&mut session, "data Shape = shape(int n);");
    ok(&mut session, "data Box = box(int n);");
    ok(&mut session, "alias Alias = Shape;");
    for (code, kind, length) in [
        ("Shape::absent;", "UndeclaredVariable", 13),
        ("Shape::box(1);", "UndeclaredVariable", 10),
        ("Absent::shape(1);", "UndeclaredModule", 13),
        ("Alias::shape(1);", "UndeclaredModule", 12),
    ] {
        let diagnostic = session.evaluate(ORIGIN, code).diagnostic.unwrap();
        assert_eq!(diagnostic.kind, kind, "{code}: {diagnostic:?}");
        assert_eq!(diagnostic.location.source, ORIGIN);
        assert_eq!(diagnostic.location.offset, 0);
        assert_eq!(diagnostic.location.length, length);
    }
}

#[test]
fn open_msg_constructors_use_own_and_direct_imported_declarations() {
    let sources = modules(&[
        ("Main", "module Main import Root; import Self; import Sub; data Msg = own(); Msg(Msg) retained() = Msg::selfMessage; bool check() = Msg::selfMessage(Msg::subMessage(Msg::own())) == selfMessage(subMessage(own())); bool returned() = retained()(own()) == selfMessage(own());"),
        ("Root", "module Root data Msg = base();"),
        ("Self", "module Self import Root; data Msg = selfMessage(Msg msg);"),
        ("Sub", "module Sub import Root; data Msg = subMessage(Msg msg);"),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &sources, "check();"), "true");
    value(run(&mut session, &sources, "returned();"), "true");
}

#[test]
fn identical_constructor_names_are_selected_by_datatype() {
    let sources = modules(&[
        ("Main", "module Main import LeftModule; import RightModule; bool check() = Left::shared(1) != Right::shared(1); Left(int) leftConstructor() = Left::shared; Right(int) rightConstructor() = Right::shared;"),
        ("LeftModule", "module LeftModule data Left = shared(int n);"),
        ("RightModule", "module RightModule data Right = shared(int n);"),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &sources, "check();"), "true");
    value(
        run(
            &mut session,
            &sources,
            "leftConstructor()(1) != rightConstructor()(1);",
        ),
        "true",
    );
}

#[test]
fn retained_constructor_keeps_its_defining_scope_after_reload() {
    let mut sources = modules(&[
        (
            "Main",
            "module Main import Dependency; Payload(int) factory() = Payload::payload;",
        ),
        (
            "Dependency",
            "module Dependency data Payload = payload(int n, int extra=seed); public int seed=1;",
        ),
    ]);
    let mut session = Session::new();
    let saved = run(&mut session, &sources, "old=factory();");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    sources[1].code = sources[1].code.replace("seed=1", "seed=9");
    value(run(&mut session, &sources, "factory()(0).extra;"), "9");
    value(run(&mut session, &sources, "old(0).extra;"), "1");
    value(run(&mut session, &sources, "old(0).n;"), "0");
}

#[test]
fn overloaded_constructors_keep_defaults_and_deduplicate_an_extended_import() {
    let mut sources = modules(&[
        (
            "Main",
            "module Main extend Dependency; import Dependency; data Payload=payload(int n, int m, int extra=seed);",
        ),
        (
            "Dependency",
            "module Dependency data Payload=payload(int n, int extra=seed); public int seed=1;",
        ),
    ]);
    let mut session = Session::new();
    value(
        run(&mut session, &sources, "Payload::payload(0).extra;"),
        "1",
    );
    let saved = run(&mut session, &sources, "old=Payload::payload;");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    sources[1].code = sources[1].code.replace("seed=1", "seed=9");
    value(
        run(&mut session, &sources, "Payload::payload(0, 0).extra;"),
        "9",
    );
    value(run(&mut session, &sources, "old(0, 0).extra;"), "1");
    value(run(&mut session, &sources, "old(0).extra;"), "1");
}

#[test]
fn module_qualification_works_and_type_collision_has_priority() {
    let sources = modules(&[
        ("Main", "module Main import QCollisionType; import QCollision; import QBasic; int ordinary()=QBasic::ordinary(); QCollision pickType()=QCollision::pick(2); int invalid()=QCollision::ordinary();"),
        ("QCollisionType", "module QCollisionType data QCollision = pick(int n);"),
        ("QCollision", "module QCollision int pick(int n)=999; int ordinary()=42;"),
        ("QBasic", "module QBasic data Shape=shape(int n); int ordinary()=17;"),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &sources, "ordinary();"), "17");
    value(run(&mut session, &sources, "pickType();"), "pick(2)");
    value(run(&mut session, &sources, "QBasic::shape(3);"), "shape(3)");
    let error = run(&mut session, &sources, "invalid();")
        .diagnostic
        .unwrap();
    assert_eq!(error.kind, "UndeclaredVariable");
    assert_eq!(error.location.source, "workspace:///Main.rsc");
    assert_eq!(error.location.length, 20);
}

#[test]
fn indirect_imports_do_not_expose_constructor_namespaces() {
    let sources = modules(&[
        ("Main", "module Main import Indirect; int check()=1;"),
        ("Indirect", "module Indirect import Hidden;"),
        ("Hidden", "module Hidden data Secret=secret();"),
    ]);
    let mut session = Session::new();
    value(run(&mut session, &sources, "check();"), "1");
    let error = run(&mut session, &sources, "Secret::secret();")
        .diagnostic
        .unwrap();
    assert_eq!(error.kind, "UndeclaredModule");
}

#[test]
fn native_namespaces_use_return_datatypes_and_preserve_helpers() {
    let mut session = Session::new();
    ok(&mut session, "import Content;");
    for code in [
        "Request::get(\"/\") == get(\"/\");",
        "Response::jsonResponse(ok(), (), (\"x\":1)) == jsonResponse(ok(), (), (\"x\":1));",
        "Content::content(\"app\", Response(Request r) { return response(\"ok\"); }) is content;",
        "Content::html(\"x\") == html(\"x\");",
        "Response::response(\"x\") == response(\"x\");",
    ] {
        value(session.evaluate(ORIGIN, code), "true");
    }
    ok(
        &mut session,
        "Request(str) requestConstructor = Request::get;",
    );
    value(
        session.evaluate(ORIGIN, "requestConstructor(\"/\") == get(\"/\");"),
        "true",
    );
    for code in [
        "Content::get(\"/\");",
        "Response::get(\"/\");",
        "Content::response(\"x\");",
    ] {
        let diagnostic = session.evaluate(ORIGIN, code).diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "UndeclaredVariable", "{code}");
        assert_eq!(diagnostic.location.source, ORIGIN);
        assert_eq!(diagnostic.location.offset, 0);
        assert_eq!(diagnostic.location.length, code.find('(').unwrap());
    }
}

#[test]
fn native_declaration_constructors_and_returned_builtin_values_work() {
    let mut session = Session::new();
    ok(&mut session, "import util::Maybe;");
    value(
        session.evaluate(ORIGIN, "Maybe::just(3) == just(3);"),
        "true",
    );
    ok(&mut session, "import Content;");
    ok(&mut session, "Request(str) maker() = Request::get;");
    value(
        session.evaluate(ORIGIN, "maker()(\"/\") == get(\"/\");"),
        "true",
    );
}

#[test]
fn unnamed_constructor_fields_receive_the_jvm_positional_labels() {
    let mut session = Session::new();
    ok(&mut session, "data X = xf() | xf(int) | xf(int,int);");
    value(
        session.evaluate(ORIGIN, "xf(3,4).arg0 + xf(3,4).arg1;"),
        "7",
    );
    ok(&mut session, "data Clash = clash(int, int arg0);");
    value(session.evaluate(ORIGIN, "clash(4,5).arg0;"), "5");
    ok(&mut session, "data Explicit = explicit(int n, int n);");
    value(session.evaluate(ORIGIN, "explicit(4,5).n;"), "5");
}
