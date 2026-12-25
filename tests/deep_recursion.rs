//! Unbounded recursion gives a resource diagnostic and keeps the session usable.
use rascal_wasm_interpreter::{ModuleSource, Session};

const SHAPES: [&str; 14] = [
    "plain",
    "block",
    "tries",
    "nested",
    "visits",
    "visitTries",
    "combined",
    "comprehension",
    "closure",
    "fieldDefault",
    "interpolation",
    "reducer",
    "guard",
    "walk",
];

#[test]
fn each_recursion_shape_stops_before_the_thread_stack_ends() {
    let modules = [ModuleSource {
        source: "test:///DeepRecursion.rsc".into(),
        code: include_str!("fixtures/DeepRecursion.rsc").into(),
    }];
    // An unoptimized build uses much larger stack frames.
    let stack = if cfg!(debug_assertions) { 4 } else { 2 } * 1024 * 1024;
    for shape in SHAPES {
        let modules = modules.clone();
        std::thread::Builder::new()
            .name(shape.into())
            .stack_size(stack)
            .spawn(move || {
                let mut session = Session::new();
                let mut evaluate = |code: &str| {
                    session
                        .evaluate_workspace_with_interrupt(
                            "test:///command",
                            code,
                            &modules[0].source,
                            &modules,
                            &|| false,
                        )
                        .result
                };
                let depth = if cfg!(debug_assertions) { 4 } else { 24 };
                let result = evaluate(&format!("{shape}({depth});"));
                assert_eq!(result.value, Some(depth.to_string()), "{shape}: {result:?}");
                let result = evaluate(&format!("{shape}(1200);"));
                let diagnostic = result.diagnostic.expect(shape);
                assert_eq!(diagnostic.kind, "ResourceLimit", "{shape}: {diagnostic:?}");
                assert_eq!(evaluate("1 + 1;").value.as_deref(), Some("2"), "{shape}");
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
