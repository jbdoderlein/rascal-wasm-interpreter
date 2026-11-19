'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,host) {
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/module-sequences.json')));
  const results=[];
  let checks=0;
  for(const test of cases) {
    reset();
    let polls=0;
    host.interrupt(()=>++polls>test.budget);
    const start=performance.now();
    const result=request({source:'test:///long',code:test.code,workspace:{active:test.source,modules:test.modules}});
    const elapsedMs=performance.now()-start;
    host.interrupt(()=>false);
    if(test.error) {
      assert.equal(result.diagnostic?.kind,test.error,JSON.stringify(result));
      assert.equal(result.diagnostic.location.source,test.source);
      assert.equal(result.diagnostic.location.offset,test.offset);
      assert.equal(result.diagnostic.location.length,test.length);
    } else {
      assert.equal(result.diagnostic,null,JSON.stringify(result));
      assert.equal(result.value,test.expected);
      assert.equal(result.module.name,test.module);
    }
    results.push({name:test.name,polls,elapsedMs,memoryBytes:host.memory(),diagnostic:result.diagnostic??null});
    checks++;
  }
  reset();
  fs.writeFileSync(path.join(__dirname,`../../experiments/module-sequences/wasm-${host.label}.json`),JSON.stringify(results,null,2)+'\n');
  return checks;
};
