//! Send recorded requests to an application in a native program. See ../../README.md.
//!
//! Usage: speed RECORD.json [EVENTS]
//! `content.cjs record` writes the file. The answers must be equal to the recorded answers.
//! Callgrind counts only `measured_events`.
#[cfg(feature = "standalone")]
use rascal_wasm_interpreter::Application;
use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(serde::Deserialize)]
struct Record {
    source: String,
    expression: String,
    #[cfg_attr(feature = "standalone", allow(dead_code))]
    active: String,
    #[cfg_attr(feature = "standalone", allow(dead_code))]
    modules: Vec<ModuleSource>,
    projects: BTreeMap<String, PathBuf>,
    /// The first two requests are the document and `init`.
    requests: Vec<Request>,
}
#[derive(serde::Deserialize)]
struct Request {
    handle: String,
    path: String,
    parameters: BTreeMap<String, String>,
    answer: serde_json::Value,
}

fn send(session: &mut Session, request: &Request) -> Vec<u8> {
    let result = session.content_request_with_interrupt(
        &request.handle,
        &request.path,
        request.parameters.clone(),
        &|| false,
    );
    serde_json::to_vec(&result).unwrap()
}
#[inline(never)]
#[no_mangle]
fn measured_events(session: &mut Session, requests: &[Request]) -> Vec<(f64, Vec<u8>)> {
    let event = |request| {
        let start = Instant::now();
        let answer = send(session, request);
        (start.elapsed().as_secs_f64() * 1e3, answer)
    };
    requests.iter().map(event).collect()
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().expect("Usage: speed RECORD.json [EVENTS]");
    let events: usize = arguments.next().map_or(200, |n| n.parse().unwrap());
    let record: Record = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let reader = ProjectFileReader::new(record.projects).unwrap();

    #[cfg(feature = "standalone")]
    let mut application = Application::new(
        include_bytes!(concat!(env!("RASCAL_STANDALONE"), "/image.bin")),
        include_str!(concat!(env!("RASCAL_STANDALONE"), "/application.txt")),
    );
    #[cfg(feature = "standalone")]
    let session = {
        application.session().set_resource_reader(reader);
        let started = application.start(&record.source, &record.expression, true, &|| false);
        assert!(started.result.diagnostic.is_none());
        application.session()
    };
    #[cfg(not(feature = "standalone"))]
    let mut interpreter = Session::new();
    #[cfg(not(feature = "standalone"))]
    let session = {
        interpreter.set_resource_reader(reader);
        let started = interpreter.evaluate_content_with_interrupt(
            &record.source,
            &record.expression,
            Some((&record.active, &record.modules)),
            &|| false,
        );
        assert!(started.result.diagnostic.is_none());
        &mut interpreter
    };

    let check = |request: &Request, answer: &[u8]| {
        let answer: serde_json::Value = serde_json::from_slice(answer).unwrap();
        assert_eq!(answer, request.answer, "{}", request.path);
    };
    for request in &record.requests[..2] {
        check(request, &send(session, request));
    }
    let requests = &record.requests[2..][..events];
    let answers = measured_events(session, requests);
    for (request, (_, answer)) in requests.iter().zip(&answers) {
        check(request, answer);
    }
    let mut times: Vec<_> = answers.iter().map(|(time, _)| *time).collect();
    let total: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    println!("median {:.4} ms, total {total:.2} ms", times[times.len() / 2]);
}
