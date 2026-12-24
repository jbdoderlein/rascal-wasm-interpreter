use rascal_wasm_interpreter::{ModuleSource, Session};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let module = ModuleSource {
        source: "test:///B.rsc".into(),
        code: std::fs::read_to_string(&args[1]).unwrap(),
    };
    let modules = [module, ModuleSource { source: "test:///Main.rsc".into(), code: "module Main".into() }];
    let mut session = Session::new();
    let run = |session: &mut Session, i: usize, code: &str| {
        let r = session.evaluate_workspace_with_interrupt(&format!("test:///repl{i}"), code, "test:///Main.rsc", &modules, &|| false).result;
        if let Some(d) = r.diagnostic { println!("FAIL {code}: {} {}", d.kind, d.message); std::process::exit(1); }
        r.value.unwrap_or_default()
    };
    run(&mut session, 0, "import B;");
    let t = std::time::Instant::now();
    let v = run(&mut session, 1, &format!("{}();", args[2]));
    println!("{}: {} ms = {}", args[2], t.elapsed().as_millis(), v.chars().take(40).collect::<String>());
}
