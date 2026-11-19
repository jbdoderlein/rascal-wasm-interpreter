#!/usr/bin/env python3
"""Build a separate runtime with experimental Salix phase markers."""
from pathlib import Path
import argparse,hashlib,json,shutil,subprocess

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--boundaries-only',action='store_true');args=parser.parse_args()
BUILD=HERE/'build/runtime'
BUILD.mkdir(parents=True,exist_ok=True)
shutil.rmtree(BUILD/'src',ignore_errors=True)
shutil.copytree(ROOT/'src',BUILD/'src')
for name in ['Cargo.toml','Cargo.lock','build.rs']:
    shutil.copyfile(ROOT/name,BUILD/name)
(BUILD/'examples').mkdir(exist_ok=True)
shutil.copyfile(ROOT/'examples/parser_probe.rs',BUILD/'examples/parser_probe.rs')
for name in ['stdlib','libraries']:
    link=BUILD/name
    if not link.exists():link.symlink_to(ROOT/name,target_is_directory=True)
(BUILD/'src/lib.rs').write_text((BUILD/'src/lib.rs').read_text()+'\nmod phase_profile;\n')
(BUILD/'src/phase_profile.rs').write_text('''//! Experimental markers. This file exists only in the profiling build.
#[link(wasm_import_module = "phase_profile")]
extern "C" { fn mark(id:i32, enter:i32); }
pub(crate) struct Guard(i32);
impl Guard { pub(crate) fn enter(id:i32)->Self { if id!=0 {unsafe {mark(id,1)}} Self(id) } }
impl Drop for Guard { fn drop(&mut self) {if self.0!=0 {unsafe {mark(self.0,0)}}} }
pub(crate) fn function(f:&crate::session::Function)->Guard {
    let source=f.source.name();
    let name=f.name.as_deref().unwrap_or("").rsplit("::").next().unwrap_or("");
    let id=if source.ends_with("/salix/Core.rsc") {
        match name {"params2msg"=>1,"execute"=>2,"render"=>3,_=>0}
    } else if source.ends_with("/salix/Diff.rsc") && name=="diff" {4}
    else if source.ends_with("/spacetime/view/View.rsc") && name=="STView" {11}
    else if source.ends_with("/spacetime/view/Cyto.rsc") && name=="lcyto" {12}
    else if source.ends_with("/spacetime/view/Layout.rsc") && name=="skeletonPositions" {13}
    else if source.ends_with("/spacetime/VM.rsc") && name=="STUpdate" {14}
    else if source.ends_with("/spacetime/demo/ql/App.rsc") && name=="update" {15}
    else if source.ends_with("/spacetime/demo/ql/App.rsc") && name=="myView" {16}
    else if source.ends_with("/spacetime/demo/ql/App.rsc") && name=="eval" {17}
    else if source.ends_with("/spacetime/demo/ql/Base.rsc") && name=="evalOp" {21}
    else if source.ends_with("/spacetime/lib/holes/Hole.rsc") && name=="updateFromString" {22}
    else if source.ends_with("/salix/Diff.rsc") && name=="diffMap" {23}
    else if source.ends_with("/salix/Diff.rsc") && name=="diffEventMap" {24}
    else if source.ends_with("/salix/Diff.rsc") && name=="diffExtra" {25}
    else if source.ends_with("/salix/Diff.rsc") && name=="diffKids" {26}
    else if source.ends_with("/salix/util/LCS.rsc") {27}
    else {0};
    Guard::enter(id)
}
''')
def patch(file,old,new):
    path=BUILD/'src'/file;s=path.read_text();assert s.count(old)==1,(file,old,s.count(old));path.write_text(s.replace(old,new))
patch('session/functions.rs','        let call_scope = self.session.scopes.allocate(f.environment);','        let _phase = crate::phase_profile::function(f);\n        let call_scope = self.session.scopes.allocate(f.environment);')
patch('session/interactive_content.rs','    ) -> ContentResult {\n        let failure', '    ) -> ContentResult {\n        let _phase = crate::phase_profile::Guard::enter(9);\n        let failure')
patch('session/interactive_content.rs','        e.session.scopes.collect();','        { let _phase = crate::phase_profile::Guard::enter(7); e.session.scopes.collect(); }')
patch('session/interactive_content.rs','            e.encode_content_response(&response, span)','            { let _phase = crate::phase_profile::Guard::enter(8); e.encode_content_response(&response, span) }')
patch('session/json_library.rs','        let span = self.trim_span(span);','        let _phase = crate::phase_profile::Guard::enter(if name=="asJSON" {5} else {6});\n        let span = self.trim_span(span);')
patch('wasm.rs','pub extern "C" fn content_request() -> usize {','pub extern "C" fn content_request() -> usize {\n    let _phase = crate::phase_profile::Guard::enter(10);')
if not args.boundaries_only:
    patch('session/concrete.rs','    ) -> Result<Template, ExecutionError> {','    ) -> Result<Template, ExecutionError> {\n        let _phase = crate::phase_profile::Guard::enter(18);')
    patch('session/concrete.rs','    ) -> Result<(ResolvedPattern, Type), ExecutionError> {','    ) -> Result<(ResolvedPattern, Type), ExecutionError> {\n        let _phase = crate::phase_profile::Guard::enter(19);')
    patch('restrictions.rs',') -> Result<Nesting, GrammarError> {',') -> Result<Nesting, GrammarError> {\n    let _phase = crate::phase_profile::Guard::enter(20);')
command=['cargo','build','--locked','--release','--manifest-path',str(BUILD/'Cargo.toml'),'--target','wasm32-unknown-unknown','--lib','--features','browser-salix','--target-dir',str(HERE/'build/target')]
if args.boundaries_only:
    profile=BUILD/'src/phase_profile.rs'
    source=profile.read_text();start=source.index('    else if source.ends_with("/spacetime/demo/ql/App.rsc") && name=="eval"');end=source.index('    else {0};',start);profile.write_text(source[:start]+source[end:])
subprocess.run(command,cwd=ROOT,check=True)
wasm=HERE/'build/target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'
info=dict(command=command,boundariesOnly=args.boundaries_only,rustc=subprocess.check_output(['rustc','-Vv'],text=True),productionSha256=hashlib.sha256((ROOT/'web/rascal_wasm_interpreter.wasm').read_bytes()).hexdigest(),instrumentedSha256=hashlib.sha256(wasm.read_bytes()).hexdigest(),sourceHashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [ROOT/'src/session/functions.rs',ROOT/'src/session/interactive_content.rs',ROOT/'src/session/json_library.rs',ROOT/'src/wasm.rs']},scope='Separate copied runtime. Adds only phase marker calls. No Rascal source or production runtime changes.')
(HERE/'build/build.json').write_text(json.dumps(info,indent=2)+'\n')
print(wasm)
