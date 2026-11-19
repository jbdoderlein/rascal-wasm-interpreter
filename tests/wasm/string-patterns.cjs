'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  let checks=0;
  const read=name=>JSON.parse(fs.readFileSync(path.join(__dirname,'../../experiments/string-patterns',name)));
  const suite=read('source-checks.json');
  reset();
  for(const test of read('cases.json')) {
    if(test.freshSession)reset();
    const source=`test:///repl/${test.name}`;
    const payload={source,code:test.command};
    if(test.category==='module')payload.workspace={active:suite.active,modules:suite.modules};
    const result=request(payload);
    const expected=test.nativeError??test.expectedError;
    if(expected) {
      assert.equal(result.diagnostic?.kind,expected,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source,source);
      assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length);
    } else {
      assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  for(const sticky of [true,false]) {
    reset();
    for(const code of ['int progress=0;','bool waiting(){return "<while(true){progress+=1;>x<}>" := "";}']) {
      assert.equal(request({source:'test:///string-pattern-interrupt',code}).diagnostic,null);checks++;
    }
    let polls=0;setInterrupt(()=>sticky?++polls>=30000:++polls===30000);
    const result=request({source:'test:///string-pattern-interrupt',code:'waiting();'});
    setInterrupt(()=>false);
    assert.equal(result.diagnostic?.kind,'Interrupted');checks++;
    assert.equal(request({source:'test:///string-pattern-interrupt',code:'progress>0;'}).value,'true');checks++;
    assert.equal(request({source:'test:///string-pattern-interrupt',code:'2+3;'}).value,'5');checks++;
  }
  reset();
  return checks;
};
