//! Isolate native startup or the first Content answer for Valgrind.
use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};
use serde::Deserialize;
use std::{collections::BTreeMap, env, fs, path::PathBuf};
#[derive(Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
    #[serde(rename = "projectRoots")]
    project_roots: BTreeMap<String, PathBuf>,
}
#[derive(Deserialize)]
struct Request {
    path: String,
    #[serde(default)]
    parameters: BTreeMap<String, String>,
}
unsafe extern "C" {
    fn rascal_profile_start();
    fn rascal_profile_stop();
    fn rascal_profile_now_ns() -> u64;
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let phase = &args[1];
    assert!(phase == "startup" || phase == "answer");
    let path = PathBuf::from(&args[2]);
    let workspace: Workspace = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let requests: Vec<Request> =
        serde_json::from_str(&fs::read_to_string(&args[3]).unwrap()).unwrap();
    if phase == "startup" {
        unsafe {
            rascal_profile_start();
        }
    }
    let startup_started_ns = unsafe { rascal_profile_now_ns() };
    let mut session = Session::new();
    let roots = workspace
        .project_roots
        .into_iter()
        .map(|(name, location)| (name, path.parent().unwrap().join(location)))
        .collect();
    session.set_resource_reader(ProjectFileReader::new(roots).unwrap());
    let factory = session.evaluate_content_with_interrupt(
        "test:///profile",
        "main();",
        Some((&workspace.active, &workspace.modules)),
        &|| false,
    );
    let startup_ended_ns = unsafe { rascal_profile_now_ns() };
    if phase == "startup" {
        unsafe {
            rascal_profile_stop();
        }
    }
    assert!(factory.result.diagnostic.is_none(), "{factory:?}");
    let preview = session.content_preview().unwrap();
    let mut output = Vec::new();
    for (index, request) in requests.into_iter().enumerate() {
        if phase == "answer" && index == 2 {
            unsafe {
                rascal_profile_start();
            }
        }
        let started_ns = unsafe { rascal_profile_now_ns() };
        let result = session.content_request_with_interrupt(
            &preview.handle,
            &request.path,
            request.parameters,
            &|| false,
        );
        let ended_ns = unsafe { rascal_profile_now_ns() };
        if phase == "answer" && index == 2 {
            unsafe {
                rascal_profile_stop();
            }
        }
        assert!(result.diagnostic.is_none(), "{result:?}");
        output.push(serde_json::json!({"path":request.path,"result":result,"startedNs":started_ns,"endedNs":ended_ns}));
    }
    println!("{}",serde_json::to_string(&serde_json::json!({"phase":phase,"factory":factory,"requests":output,"startupStartedNs":startup_started_ns,"startupEndedNs":startup_ended_ns})).unwrap());
}
