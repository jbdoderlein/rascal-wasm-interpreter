'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function checkJsonLibrary(request,reset,setInterrupt) {
  let checks=0;
  reset();
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/json-library-cases.json')));
  for(const test of cases) {
    const source=`test:///repl/${test.name}`;
    const payload={source,code:test.command};
    if(test.workspace)payload.workspace=test.workspace;
    const result=request(payload);
    const error=test.nativeError??test.expectedError;
    if(error) {
      assert.equal(result.diagnostic?.kind,error,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source,source,test.name);
      if(test.nativeSpan) {
        assert.equal(result.diagnostic.location.offset,test.nativeSpan[0],test.name);
        assert.equal(result.diagnostic.location.length,test.nativeSpan[1],test.name);
      }
    } else {
      assert.equal(result.diagnostic,null,JSON.stringify(result));
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  const source='test:///json-wasm';
  const run=code=>request({source,code});
  const ok=(code,expected)=>{
    const result=run(code);assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value??'void',expected);checks++;
  };
  ok('import lang::json::IO;','void');
  ok('int kept=3;','3');
  ok('str input="[]";','"[]"');
  let polls=0;
  setInterrupt(()=>{polls++;return false;});
  assert.equal(run('parseJSON(#list[int],input);').diagnostic,null);checks++;
  setInterrupt(()=>false);
  const baseline=polls;
  const input=JSON.stringify(Array(500).fill(1));
  ok(`input=${JSON.stringify(input)};`,JSON.stringify(input));
  polls=0;setInterrupt(()=>++polls>baseline+50);
  assert.equal(run('parseJSON(#list[int],input);').diagnostic?.kind,'Interrupted');checks++;
  setInterrupt(()=>false);
  ok('kept;','3');
  ok('asJSON([1,2]);','"[1,2]"');
  const deep='['.repeat(70)+'0'+']'.repeat(70);
  assert.equal(run(`parseJSON(#value,${JSON.stringify(deep)});`).diagnostic?.kind,'ResourceLimit');checks++;
  reset();
  assert.equal(run('asJSON(3);').diagnostic?.kind,'UndeclaredVariable');checks++;
  return checks;
};
