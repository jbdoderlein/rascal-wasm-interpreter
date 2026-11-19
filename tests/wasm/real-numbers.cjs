'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  let checks=0;
  reset();
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/real-number-cases.json')));
  for(const test of cases) {
    const source=`test:///repl/${test.name}`;
    const result=request({source,code:test.command});
    const error=test.nativeError??test.expectedError;
    if(error) {
      assert.equal(result.diagnostic?.kind,error,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source,source,test.name);
      assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
    } else {
      assert.equal(result.diagnostic,null,JSON.stringify(result));
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  assert.equal(request({source:'test:///real-interrupt',code:'real total=0.0;'}).diagnostic,null);checks++;
  let polls=0;setInterrupt(()=>++polls>20000);
  const stopped=request({source:'test:///real-interrupt',code:'while(true){total+=0.1;}'});
  setInterrupt(()=>false);
  assert.equal(stopped.diagnostic?.kind,'Interrupted');checks++;
  assert.equal(request({source:'test:///real-interrupt',code:'total>0.0;'}).value,'true');checks++;
  reset();
  const suite=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/real-source.json')));
  for(const test of suite.cases) {
    let polls=0;setInterrupt(()=>++polls>20000000);
    const result=request({source:'test:///counter',code:test.code,workspace:{active:suite.active,modules:suite.modules}});
    setInterrupt(()=>false);
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value,test.expected);checks++;
  }
  reset();
  return checks;
};
