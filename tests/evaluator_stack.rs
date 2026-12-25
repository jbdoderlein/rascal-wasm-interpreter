use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn deep_calls_and_limit_recovery_use_a_four_mib_thread_stack() {
    std::thread::Builder::new()
        .name("evaluator-depth".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(|| {
            let modules = [ModuleSource {
                source: "test:///EvaluatorStack.rsc".into(),
                code: include_str!("../experiments/evaluator-stack/fixtures/EvaluatorStack.rsc")
                    .into(),
            }];
            let mut session = Session::new();
            for (code, expected) in [
                ("ordinary(47);", "47"),
                ("recursiveClosure(47);", "47"),
                ("generic(47, \"retained\");", "\"retained\""),
                ("loopBlock(47);", "47"),
                ("loopBlock(63);", "63"),
                ("loopBlock(95);", "95"),
                ("constructorDefault(46);", "47"),
            ] {
                // The larger frames of an unoptimized build reach the stack limit.
                if cfg!(debug_assertions) && matches!(code, "loopBlock(63);" | "loopBlock(95);") {
                    continue;
                }
                let result = session
                    .evaluate_workspace_with_interrupt(
                        "test:///deep-call",
                        code,
                        &modules[0].source,
                        &modules,
                        &|| false,
                    )
                    .result;
                assert!(result.diagnostic.is_none(), "{code}: {result:?}");
                assert_eq!(result.value.as_deref(), Some(expected), "{code}");
            }
            let failure = session
                .evaluate_workspace_with_interrupt(
                    "test:///deep-limit",
                    "loopBlock(3000);",
                    &modules[0].source,
                    &modules,
                    &|| false,
                )
                .result
                .diagnostic
                .unwrap();
            assert_eq!(failure.kind, "ResourceLimit");
            assert_eq!(failure.location.source, modules[0].source);
            let recovery = session
                .evaluate_workspace_with_interrupt(
                    "test:///deep-recovery",
                    "ordinary(3);",
                    &modules[0].source,
                    &modules,
                    &|| false,
                )
                .result;
            assert!(recovery.diagnostic.is_none(), "{recovery:?}");
            assert_eq!(recovery.value.as_deref(), Some("3"));
        })
        .unwrap()
        .join()
        .unwrap();
}
