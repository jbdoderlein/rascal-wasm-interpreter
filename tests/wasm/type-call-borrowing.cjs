'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset){
  const directory=path.resolve(__dirname,'../../experiments/runtime-performance/d27/reference');
  const cases=JSON.parse(fs.readFileSync(path.join(directory,'cases.json')));
  const reference=JSON.parse(fs.readFileSync(path.join(directory,'results.json')));
  reset();let checks=0;
  for(let i=0;i<cases.length;i++){
    assert.equal(reference[i].name,cases[i].name);
    assert.equal(reference[i].command,cases[i].command);
    assert.equal(reference[i].passed,true);
    const result=request({source:'test:///borrowed-call-types',code:cases[i].command});
    assert.equal(result.diagnostic,null,JSON.stringify(result));checks++;
    assert.equal(result.value,reference[i].actual,cases[i].name);checks++;
  }
  reset();return checks;
};
