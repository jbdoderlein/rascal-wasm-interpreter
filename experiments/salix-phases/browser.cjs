'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {spawn}=require('node:child_process'),{once}=require('node:events');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..'),output=path.resolve(process.env.PHASE_OUTPUT||path.join(__dirname,'results'));fs.mkdirSync(output,{recursive:true});
const markerCode=`
let phaseEnabled=false,phaseEvents=[];
function phaseMark(id,enter){if(phaseEnabled)phaseEvents.push([id,enter,performance.now()]);}
function exchange(name,request){
 const selected=name==='content_request'&&request.path?.endsWith('/msg');
 phaseEnabled=selected;phaseEvents=[];const start=performance.now();
 try {const result=rawExchange(name,request);const elapsed=performance.now()-start;
 if(selected)console.log('__PHASE__'+JSON.stringify({path:request.path,parameters:request.parameters,totalMs:elapsed,events:phaseEvents,result}));return result;
 }finally{phaseEnabled=false;phaseEvents=[];}
}
`;
async function measure(browser,base,instrumented,run){
 const context=await browser.newContext();const rows=[],errors=[];const page=await context.newPage();
 page.on('pageerror',e=>errors.push(e.message));page.on('console',m=>{const s=m.text();if(s.startsWith('__PHASE__'))rows.push(JSON.parse(s.slice(9)));});
 if(instrumented)await context.route('**/rascal_wasm_interpreter.wasm',route=>route.fulfill({path:path.join(__dirname,'build/target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'),contentType:'application/wasm'}));
 await context.route('**/runtime/runtime-worker.js',async route=>{
  const response=await route.fetch();let code=await response.text();
  assert.equal(code.split('function exchange(name, request) {').length,2);code=code.replace('function exchange(name, request) {','function rawExchange(name, request) {');
  if(instrumented){assert.equal(code.split('    host: {').length,2);code=code.replace('    host: {','    phase_profile: {mark:phaseMark},\n    host: {');}
  await route.fulfill({response,body:code+markerCode});
 });
 await page.goto(base);await page.waitForFunction(()=>!!window.application,{},{timeout:180000});
 const child=page.frames().find(f=>f!==page.mainFrame());
 for(const [index,checked] of [[0,true],[0,false],[2,true],[2,false]]){
  const before=rows.length;await child.locator('input[type=checkbox]').nth(index).setChecked(checked,{timeout:30000});
  while(rows.length===before)await page.waitForTimeout(10);
  await child.waitForFunction(()=>window.$salix&&!$salix.renderRequested,{},{timeout:30000});
  const row=rows.at(-1);row.checkbox=index;row.checked=checked;assert.equal(row.result.diagnostic,null);assert.equal(row.result.response.status,'ok');
 }
 assert.equal(rows.length,4);assert.deepEqual(errors,[]);await page.evaluate(()=>application.close());await context.close();
 const result={run,instrumented,rows,errors};fs.writeFileSync(path.join(output,`${instrumented?'instrumented':'control'}-${run}.json`),JSON.stringify(result,null,2)+'\n');
 console.log(JSON.stringify({run,instrumented,totalMs:rows.map(r=>r.totalMs),markers:rows.map(r=>r.events.length)}));return result;
}
async function main(){
 const server=spawn('python3',[path.join(root,'scripts/serve-standalone.py'),'--example','spacetime-ql','--port','0']);server.stderr.resume();
 const base=await new Promise((resolve,reject)=>{let s='';server.stdout.on('data',c=>{s+=c;const m=s.match(/http:\/\/127\.0\.0\.1:\d+/);if(m)resolve(m[0]);});server.on('error',reject);});
 let browser;try{
  browser=await chromium.launch({headless:true,executablePath:'/usr/bin/chromium',args:['--no-sandbox']});
  const reports=[];
  for(let run=1;run<=3;run++)for(const instrumented of run%2?[false,true]:[true,false])reports.push(await measure(browser,base,instrumented,run));
  fs.writeFileSync(path.join(output,'environment.json'),JSON.stringify({browser:await browser.version(),build:JSON.parse(fs.readFileSync(path.join(__dirname,'build/build.json'))),scope:'Three fresh browser contexts per build. Four real checkbox events per context. Rotating control/instrumented order. Only worker exchange time is reported. No source reloads during events.'},null,2)+'\n');
 }finally{if(browser)await browser.close();server.kill();await once(server,'exit');}
}
main().catch(e=>{console.error(e);process.exitCode=1;});
