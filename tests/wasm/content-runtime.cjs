'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  let checks=0;
  const root=path.join(__dirname,'../../experiments/content-runtime');
  const cases=JSON.parse(fs.readFileSync(path.join(root,'cases.json')));
  const source='test:///ContentRuntimeFixture.rsc';
  const modules=[{source,code:fs.readFileSync(path.join(root,'modules/ContentRuntimeFixture.rsc'),'utf8').replace('extend Content;','import Content;')}];
  reset();
  for(const test of cases) {
    if(test.freshSession)reset();
    const origin=`test:///repl/${test.name}`;
    const result=request({source:origin,code:test.command,workspace:{active:source,modules}});
    const expected=test.nativeError??(test.expectedError==='Throw'?(test.name.startsWith('view-normal')?'CallFailed':'NoSuchField'):test.expectedError);
    if(expected) {
      assert.equal(result.diagnostic?.kind,expected,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source,origin);
    } else {
      assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  const value=(code,expected,workspace)=>{
    const result=request({source:'test:///content-runtime',code,...(workspace?{workspace}:{})});
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    if(expected!==undefined)assert.equal(result.value,expected,code);
    checks++;
    return result;
  };
  value('import Content;');
  const active='test:///ContentAdapter.rsc';
  const original='module ContentAdapter\nimport Content;\nint count=0;\nContent make()=content("counter",Response(Request r){count+=1;return plain("<count>:<r.path>");});';
  const workspace={active,modules:[{source:active,code:original}]};
  value('Content saved=make();',undefined,workspace);
  value('saved.callback(get("/old")).content;','"1:/old"',workspace);
  workspace.modules[0].code=original.replace('count=0','count=100');
  value('saved.callback(get("/old")).content;','"2:/old"',workspace);
  value('make().callback(get("/new")).content;','"101:/new"',workspace);
  workspace.modules[0].code='module ContentAdapter int n=1;';
  value('import Content;',undefined,workspace);
  value('content("local",Response(Request r){return plain(r.path);}).callback(get("/")).content;','"/"',workspace);
  value('content("local",Response(Request r){return plain(r.path);}).title;','"local"',workspace);
  workspace.modules[0].code='module ContentAdapter import Content; bool aliases(){Body body=value(type[value] t){return 3;};ViewColumn column=besideViewColumn();return body(#int)==3 && column == -2;}';
  value('aliases();','true',workspace);
  for(const sticky of [true,false]) {
    reset();value('import Content;');value('int count=0;');
    const result=value('Content busy=content("busy",Response(Request r){count+=1;while(true){count+=0;}return plain("");});');
    assert.ok(!Object.hasOwn(result,'display'));checks++;
    let polls=0;setInterrupt(()=>sticky?++polls>=30000:++polls===30000);
    const stopped=request({source:'test:///content-stop',code:'busy.callback(get("/"));'});
    setInterrupt(()=>false);
    assert.equal(stopped.diagnostic?.kind,'Interrupted');checks++;
    value('count;','1');value('2+3;','5');
  }
  reset();
  value('import util::Webserver;');
  assert.equal(request({source:'test:///server',code:'shutdown(|http://localhost:1|);'}).diagnostic?.kind,'UnsupportedOperation');checks++;
  reset();
  const suite=JSON.parse(fs.readFileSync(path.join(root,'counter-source.json')));
  let polls=0;setInterrupt(()=>++polls>30000000);
  const counter=request({source:'test:///content-counter',code:'cycle();',workspace:{active:suite.active,modules:suite.modules}});
  setInterrupt(()=>false);
  assert.equal(counter.diagnostic,null,JSON.stringify(counter));
  assert.equal(counter.value,'true');checks++;
  polls=0;setInterrupt(()=>++polls>30000000);
  const content=request({source:'test:///content-counter',code:'contentRoundtrip();',workspace:{active:suite.active,modules:suite.modules}});
  setInterrupt(()=>false);
  assert.equal(content.diagnostic,null,JSON.stringify(content));assert.equal(content.value,'true');checks++;

  reset();
  return checks;
};
