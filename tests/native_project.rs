#![cfg(not(target_arch = "wasm32"))]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let suffix = getrandom::u64().unwrap();
        let root = std::env::temp_dir().join(format!("rascal-native-{suffix}"));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rascal"))
            .current_dir(&self.0)
            .arg("run")
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn runs_manifest_entry_with_local_dependencies_and_project_resources() {
    let project = Project::new();
    project.write(
        "META-INF/RASCAL.MF",
        "Manifest-Version: 1.0\r\nProject-Name: demo\r\nSource: app,\r\n shared\r\nMain-Module: demo::Main\r\nMain-Function: launch\r\n\r\n",
    );
    project.write(
        "app/demo/Main.rsc",
        r#"module demo::Main
import IO;
import String;
import Helper;
int launch(list[str] args) {
    println(readFile(|project://demo/input.txt|));
    println(readFile(toLocation(args[0])));
    println(args[1]);
    return calculate();
}
"#,
    );
    project.write("shared/Helper.rsc", "module Helper\nextend External;\n");
    project.write(
        "vendor/src/External.rsc",
        "module External\nint calculate() = 7;\n",
    );
    project.write("app/Unrelated.rsc", "invalid source");
    project.write("input.txt", "hello");
    let file = project.0.join("input.txt");
    let absolute = file.to_str().unwrap().replace('\\', "/");
    let file_uri = if absolute.starts_with('/') {
        format!("file://{absolute}")
    } else {
        format!("file:///{absolute}")
    };
    let arg = "quote\" 'slash\\ <1+1> tab\t line\n café 🌍";
    let output = project.run(&["--source", "vendor/src", "--", &file_uri, arg]);
    assert_eq!(
        output.status.code(),
        Some(7),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("hello\nhello\n{arg}\n"),
    );
}

#[test]
fn uses_pom_name_and_reports_module_resolution_errors() {
    let project = Project::new();
    project.write(
        "pom.xml",
        r#"<project xmlns="http://maven.apache.org/POM/4.0.0">
            <parent><artifactId>parent</artifactId></parent>
            <artifactId>demo</artifactId>
            <dependencies><dependency><artifactId>unused</artifactId></dependency></dependencies>
        </project>"#,
    );
    project.write("input.txt", "value");
    project.write(
        "src/main/rascal/Main.rsc",
        "module Main\nimport IO;\nimport Dependency;\nstr custom(list[str] args) = readFile(|project://demo/input.txt|);",
    );
    let args = ["--module", "Main", "--function", "custom"];
    let missing = project.run(&args);
    assert!(!missing.status.success());
    let stderr = String::from_utf8(missing.stderr).unwrap();
    assert!(
        stderr.contains("Module \"Dependency\" was not found"),
        "{stderr}"
    );
    assert!(stderr.contains("Main.rsc:3:"), "{stderr}");

    project.write("src/main/rascal/Dependency.rsc", "module Wrong\n");
    let mismatch = project.run(&args);
    assert!(!mismatch.status.success());
    let stderr = String::from_utf8(mismatch.stderr).unwrap();
    assert!(stderr.contains("ModuleNameMismatch"), "{stderr}");
    assert!(stderr.contains("Dependency.rsc:"), "{stderr}");

    project.write("src/main/rascal/Dependency.rsc", "module Dependency\n");
    let complete = project.run(&args);
    assert!(
        complete.status.success(),
        "{}",
        String::from_utf8_lossy(&complete.stderr)
    );
    assert_eq!(complete.stdout, b"\"value\"\n");
}

#[test]
fn runs_a_single_file_from_its_path_and_forwards_all_arguments() {
    let project = Project::new();
    project.write("META-INF/RASCAL.MF", "This is not a manifest.\n");
    project.write(
        "scripts/My File.rsc",
        "module tool::Standalone\nimport IO;\nint main(list[str] args) { println(args[0]); println(args[1]); return 3; }",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rascal"))
        .current_dir(&project.0)
        .args(["scripts/My File.rsc", "--module", "café <3"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, "--module\ncafé <3\n".as_bytes());
}

#[test]
fn direct_file_reports_local_imports_with_the_source_location() {
    let project = Project::new();
    project.write(
        "Main.rsc",
        "module Main\nimport Local;\nint main(list[str] args) = 0;\n",
    );
    project.write("Local.rsc", "module Local\n");
    let output = Command::new(env!("CARGO_BIN_EXE_rascal"))
        .current_dir(&project.0)
        .arg(project.0.join("Main.rsc"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("Module \"Local\" is unavailable in a direct file run.")
            && stderr.contains("Main.rsc:2:"),
        "{stderr}"
    );
}

#[test]
fn runs_nullary_project_entry_and_reads_from_cwd() {
    let project = Project::new();
    project.write(
        "META-INF/RASCAL.MF",
        "Manifest-Version: 1.0\nProject-Name: demo\nSource: src\n\n",
    );
    project.write(
        "src/today/Main.rsc",
        "module today::Main\nimport IO;\nint setup() { println(\"setup\"); return 0; }\nint init = setup();\nvoid part1() { println(readFile(|cwd:///fixture.txt|)); }\nstr part1(list[str] args) = args[0];\n",
    );
    project.write("fixture.txt", "from project root");
    let no_args = project.run(&["today::Main", "--function", "part1", "--"]);
    assert!(
        no_args.status.success(),
        "{}",
        String::from_utf8_lossy(&no_args.stderr)
    );
    assert_eq!(no_args.stdout, b"setup\nfrom project root\n");

    let args = project.run(&["today::Main", "--function", "part1", "--", "listed"]);
    assert!(
        args.status.success(),
        "{}",
        String::from_utf8_lossy(&args.stderr)
    );
    assert_eq!(args.stdout, b"setup\n\"listed\"\n");
}

#[test]
fn bare_repl_keeps_state_and_loads_project_imports() {
    let project = Project::new();
    project.write(
        "META-INF/RASCAL.MF",
        "Manifest-Version: 1.0\nProject-Name: demo\nSource: app\n\n",
    );
    project.write(
        "app/Increment.rsc",
        "module Increment\nint next(int n) = n + 1;",
    );
    project.write("app/Broken.rsc", "module Wrong\n");
    let output = repl(
        &project,
        &[],
        "int n = 40;\nimport Broken;\nimport Increment;\nint twice(int x) {\n  return next(next(x));\n}\ntwice(n);\n:quit\n999;\n",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stdout.lines().any(|line| line == "42"), "{stdout}");
    assert!(!stdout.contains("999"), "{stdout}");
    assert!(stderr.contains("ModuleNameMismatch"), "{stderr}");
}

#[test]
fn repl_can_import_from_an_extra_source_directory() {
    let project = Project::new();
    project.write(
        "library/ReplGreeting.rsc",
        "module ReplGreeting\nstr greeting() = \"hi\";",
    );
    let output = repl(
        &project,
        &["repl", "--source", "library"],
        "import ReplGreeting;\ngreeting();\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"\"hi\"\n");
}

#[test]
fn repl_recovers_after_runtime_and_syntax_errors() {
    let project = Project::new();
    let output = repl(
        &project,
        &["repl"],
        "int count=7;\n1/0;\nint = ;\n\ncount+1;\n",
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(output.stdout, b"7\n8\n");
    let errors: Vec<_> = stderr.lines().collect();
    assert_eq!(errors.len(), 2, "{stderr}");
    assert!(errors[0].starts_with("ArithmeticException "), "{stderr}");
    assert!(errors[0].ends_with(" at repl:///command/2:1:2"), "{stderr}");
    assert!(errors[1].starts_with("UnsupportedSyntax "), "{stderr}");
    assert!(errors[1].ends_with(" at repl:///command/3:1:4"), "{stderr}");
}

#[test]
fn repl_reports_incomplete_command_at_end_of_input() {
    let project = Project::new();
    let output = repl(&project, &["repl"], "int partial() {\n  return 7;\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(stderr.starts_with("IncompleteInput "), "{stderr}");
    assert!(
        stderr.trim_end().ends_with(" at repl:///command/1:2:11"),
        "{stderr}"
    );
}

fn repl(project: &Project, args: &[&str], input: &str) -> Output {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_rascal"))
        .current_dir(&project.0)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
