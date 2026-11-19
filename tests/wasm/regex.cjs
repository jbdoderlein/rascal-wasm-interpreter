'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt) {
  let checks=0;
  const read=name=>JSON.parse(fs.readFileSync(path.join(__dirname,'../../experiments/regex',name)));
  const suite=read('source-checks.json');
  reset();
  for(const test of read('cases.json')) {
    if(test.freshSession)reset();
    const source=`test:///repl/${test.name}`;
    const payload={source,code:test.command};
    if(test.category==='module')payload.workspace={active:suite.active,modules:suite.modules};
    const result=request(payload);
    const error=test.nativeError??test.expectedError;
    if(error) {
      assert.equal(result.diagnostic?.kind,error,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source,source);
      assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length);
    } else {
      assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value??'void',test.expected,test.name);
    }
    checks++;
  }
  reset();
  const value=(code,expected)=> {
    const result=request({source:'test:///regex-stress',code});
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    if(expected!==undefined)assert.equal(result.value,expected);
    checks++;
  };
  value('str subject="<for(_ <- [0..100000]) {>a<}>";');
  value('int completed=0;');
  value('bool search(){completed+=1;try{return /a+b/ := subject;}catch:return true;finally{return false;}}');
  let polls=0;setInterrupt(()=>{polls++;return false;});
  const exhausted=request({source:'test:///regex-stress',code:'search();'});
  setInterrupt(()=>false);
  assert.equal(exhausted.diagnostic?.kind,'ResourceLimit');checks++;
  const stopAt=polls-100;polls=0;
  setInterrupt(()=>++polls===stopAt);
  const interrupted=request({source:'test:///regex-stress',code:'search();'});
  setInterrupt(()=>false);
  assert.equal(interrupted.diagnostic?.kind,'Interrupted');checks++;
  for(const code of ['/a{1000000}/ := "";','/<subject>/ := "";',`/${'a'.repeat(4097)}/ := "";`]) {
    assert.equal(request({source:'test:///regex-stress',code}).diagnostic?.kind,'ResourceLimit');checks++;
  }
  value('completed;','2');
  value('2+3;','5');
  reset();
  return checks;
};
