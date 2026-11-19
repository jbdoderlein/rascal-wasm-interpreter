'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  let checks=0;
  reset();
  const read=name=>JSON.parse(fs.readFileSync(path.join(__dirname,'../../experiments/exceptions',name)));
  const suite=read('source-checks.json');
  for(const test of read('cases.json')) {
    const result=request({source:`test:///repl/${test.name}`,code:test.command,workspace:{active:suite.active,modules:suite.modules}});
    assert.ok(result.module,JSON.stringify(result));
    const error=test.nativeError??test.expectedError;
    if(error) assert.equal(result.diagnostic?.kind,error,`${test.name}: ${JSON.stringify(result)}`);
    else {
      assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  const value=(code,expected)=>{
    const result=request({source:'test:///exception-stress',code});
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    if(expected!==undefined)assert.equal(result.value,expected);
    checks++;
  };
  value('int counter=0;');
  value('int running(){try{while(true){counter+=1;}}catch:return -1;finally{return -2;}}');
  for(const sticky of [true,false]) {
    let polls=0;setInterrupt(()=>sticky?++polls>=30000:++polls===30000);
    const stopped=request({source:'test:///exception-stress',code:'running();'});
    setInterrupt(()=>false);
    assert.equal(stopped.diagnostic?.kind,'Interrupted');checks++;
    value('counter>0;','true');
  }
  value('int recurse(){try{return recurse();}catch:return 1;finally{return 2;}}');
  assert.equal(request({source:'test:///exception-stress',code:'recurse();'}).diagnostic?.kind,'ResourceLimit');checks++;
  value('2+3;','5');
  value('import Exception;');
  assert.equal(request({source:'test:///exception-stress',code:'#RuntimeException;'}).diagnostic?.kind,'UnsupportedOperation');checks++;
  reset();
  return checks;
};
