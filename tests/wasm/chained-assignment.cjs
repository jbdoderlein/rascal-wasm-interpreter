'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt){
  const directory=path.resolve(__dirname,'../../experiments/chained-assignment');
  const cases=JSON.parse(fs.readFileSync(path.join(directory,'cases.json')));
  const reference=JSON.parse(fs.readFileSync(path.join(directory,'reference-results.json')));
  assert.equal(cases.length,reference.length);
  let checks=0;reset();
  for(let i=0;i<cases.length;i++){
    const test=cases[i],expected=reference[i];
    assert.equal(test.name,expected.name);assert.equal(expected.passed,true);
    if(test.freshSession)reset();
    const source=`test:///repl/${test.name}`;
    const result=request({source,code:test.command});
    if(test.expectedLanguageError){
      assert.equal(result.diagnostic?.kind,test.expectedLanguageError,JSON.stringify(result));
      assert.equal(result.diagnostic.location.source,source);
      const location=test.expectedLanguageRange ?? expected.sourceLocation;
      if(location){
        assert.equal(result.diagnostic.location.offset,location.offset,test.name);
        assert.equal(result.diagnostic.location.length,location.length,test.name);
      }
    }else{
      assert.equal(result.diagnostic,null,JSON.stringify(result));
      assert.equal(result.value ?? 'void',expected.actual,test.name);
    }
    checks++;
  }
  reset();
  for(const code of ['int a=1;','int b=2;'])assert.equal(request({source:'test:///setup',code}).diagnostic,null);
  let polls=0;setInterrupt(()=>++polls>100000);
  assert.equal(request({source:'test:///interrupt-chain',code:'a=b={while(true){int n=1;}}'}).diagnostic?.kind,'Interrupted');checks++;
  setInterrupt(()=>false);
  assert.equal(request({source:'test:///state',code:'<a,b>;'}).value,'<1,2>');checks++;
  assert.equal(request({source:'test:///retry',code:'a=b=3;'}).value,'3');checks++;
  const active='test:///Chain.rsc';
  const workspace={active,modules:[{source:active,code:'module Chain\nimport List;\ndata State=state(set[int] changedModules);\nState compute(list[int] mids){State ms=state({});set[int] topModuleIds;ms.changedModules=topModuleIds=toSet(mids);assert topModuleIds=={1,2};return ms;}'}]};
  const result=request({source:'test:///chain-module',code:'compute([2,1,2]).changedModules=={1,2};',workspace});
  assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value,'true');checks++;
  reset();return checks;
};
