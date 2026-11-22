'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  const directory=path.join(__dirname,'../../experiments/official-module-trees');
  const cases=JSON.parse(fs.readFileSync(path.join(directory,'parameters-cases.json')));
  const reference=JSON.parse(fs.readFileSync(path.join(directory,'parameters-reference-results.json')));
  assert.equal(cases.length,reference.length);
  let checks=0;
  reset();
  for(const [index,test] of cases.entries()) {
    assert.equal(reference[index].passed,true,test.name);
    assert.equal(reference[index].command,test.command,test.name);
    const actual=request({source:`test:///repl/${test.name}`,code:test.command});
    if(test.expectedError) {
      assert.equal(actual.diagnostic?.kind,test.expectedError==='UndeclaredNonTerminal'?'UnsupportedGrammar':test.expectedError,`${test.name}: ${JSON.stringify(actual)}`);
    } else {
      assert.equal(actual.diagnostic,null,JSON.stringify(actual));
      assert.equal(actual.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  for(const code of ['import ParseTree;','lexical Digit=[0-9];','syntax Grow[&T]=grow: Grow[Grow[&T]];','syntax Root=Grow[Digit];']) {
    assert.equal(request({source:'test:///parameters-limits',code}).diagnostic,null,code);checks++;
  }
  const bounded=request({source:'test:///parameters-limits',code:'parse(#Root,"1");'});
  assert.equal(bounded.diagnostic?.kind,'UnsupportedGrammar',JSON.stringify(bounded));
  assert.match(bounded.diagnostic.message,/expansion limit/);checks++;
  let polls=0;
  setInterrupt(()=>++polls>=1000);
  const stopped=request({source:'test:///parameters-interrupt',code:'parse(#Root,"1");'});
  setInterrupt(()=>false);
  assert.equal(stopped.diagnostic?.kind,'Interrupted');checks++;
  assert.equal(request({source:'test:///parameters-recovery',code:'1+1;'}).value,'2');checks++;
  reset();
  return checks;
};
