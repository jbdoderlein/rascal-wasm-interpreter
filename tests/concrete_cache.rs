use rascal_wasm_interpreter::{ModuleSource, Session, WorkspaceEvaluation};
use std::cell::Cell;

const ACTIVE: &str = "workspace:///Main.rsc";
fn module() -> Vec<ModuleSource> {
    vec![ModuleSource {
        source: ACTIVE.into(),
        code: r#"module Main
import ParseTree;
lexical Digits=[0-9]+;
syntax Expr=number: Digits;
Expr firstInput=parse(#Expr,"12");
Expr secondInput=parse(#Expr,"34");
str select(Expr e){
  if ((Expr)`<Digits n>` := e) return "<n>";
  return "missing";
}
str first()=select(firstInput);
str second()=select(secondInput);
"#
        .into(),
    }]
}
fn run(
    session: &mut Session,
    sources: &[ModuleSource],
    code: &str,
    polls: &Cell<usize>,
    limit: usize,
) -> WorkspaceEvaluation {
    session.evaluate_workspace_with_interrupt(
        "test:///concrete-cache",
        code,
        ACTIVE,
        sources,
        &|| {
            polls.set(polls.get() + 1);
            polls.get() >= limit
        },
    )
}
fn value(result: WorkspaceEvaluation, expected: &str) {
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref(), Some(expected));
}
#[test]
fn repeated_module_patterns_reuse_preparation_and_bind_current_values() {
    let mut session = Session::new();
    let sources = module();
    let polls = Cell::new(0);
    value(
        run(&mut session, &sources, "true;", &polls, usize::MAX),
        "true",
    );
    polls.set(0);
    value(
        run(&mut session, &sources, "first();", &polls, usize::MAX),
        "\"12\"",
    );
    let cold = polls.get();
    polls.set(0);
    value(
        run(&mut session, &sources, "first();", &polls, usize::MAX),
        "\"12\"",
    );
    let warm = polls.get();
    assert!(cold > warm, "cold={cold}, warm={warm}");
    value(
        run(&mut session, &sources, "second();", &polls, usize::MAX),
        "\"34\"",
    );
    // A command with a different parse tree must still bind its current capture.
    value(
        run(&mut session, &sources, "first();", &polls, usize::MAX),
        "\"12\"",
    );
}
#[test]
fn retained_patterns_keep_their_grammar_after_reload_and_failed_initialization() {
    let mut session = Session::new();
    let old = module();
    let polls = Cell::new(0);
    value(
        run(&mut session, &old, "first();", &polls, usize::MAX),
        "\"12\"",
    );
    value(
        run(&mut session, &old, "retained=first;", &polls, usize::MAX),
        "str first();",
    );
    let mut new = old.clone();
    new[0].code = new[0]
        .code
        .replace("[0-9]+", "[a-z]+")
        .replace("\"12\"", "\"ab\"")
        .replace("\"34\"", "\"cd\"");
    value(
        run(&mut session, &new, "first();", &polls, usize::MAX),
        "\"ab\"",
    );
    value(
        run(&mut session, &new, "retained();", &polls, usize::MAX),
        "\"12\"",
    );
    value(
        run(&mut session, &new, "second();", &polls, usize::MAX),
        "\"cd\"",
    );
    let mut invalid = new.clone();
    invalid[0].code.push_str("int broken=missing;");
    let failed = run(
        &mut session,
        &invalid,
        "retained=first;",
        &polls,
        usize::MAX,
    );
    let diagnostic = failed.result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "UndeclaredVariable");
    assert_eq!(diagnostic.location.source, ACTIVE);
    value(
        run(&mut session, &new, "retained();", &polls, usize::MAX),
        "\"12\"",
    );
    value(
        run(&mut session, &new, "first();", &polls, usize::MAX),
        "\"ab\"",
    );
    session.reset();
    value(
        run(&mut session, &new, "second();", &polls, usize::MAX),
        "\"cd\"",
    );
}

#[test]
fn cached_pattern_loops_interrupt_and_preserve_completed_writes() {
    let mut session = Session::new();
    let mut sources = module();
    sources[0].code.push_str(
        "public int completed=0; void spin(){while(true){select(firstInput);completed+=1;}}",
    );
    let polls = Cell::new(0);
    value(
        run(&mut session, &sources, "first();", &polls, usize::MAX),
        "\"12\"",
    );
    polls.set(0);
    let interrupted = run(&mut session, &sources, "spin();", &polls, 50_000);
    let diagnostic = interrupted.result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "Interrupted");
    assert_eq!(diagnostic.location.source, ACTIVE);
    assert!(
        diagnostic.location.offset + diagnostic.location.length <= sources[0].code.chars().count()
    );
    value(
        run(&mut session, &sources, "completed>0;", &polls, usize::MAX),
        "true",
    );
    value(
        run(&mut session, &sources, "second();", &polls, usize::MAX),
        "\"34\"",
    );
}
