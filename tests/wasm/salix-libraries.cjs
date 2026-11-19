'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function checkSalixLibraries(request,reset) {
  let checks=0;
  reset();
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/salix-libraries-cases.json')));
  for(const test of cases) {
    if(test.freshSession)reset();
    const source=`test:///repl/${test.name}`;
    const result=request({source,code:test.command});
    const error=test.nativeError??test.expectedError;
    if(error) {
      assert.equal(result.diagnostic?.kind,error,test.name);
      assert.equal(result.diagnostic.location.source,source,test.name);
      if(test.nativeSpan) {
        assert.equal(result.diagnostic.location.offset,test.nativeSpan[0],test.name);
        assert.equal(result.diagnostic.location.length,test.nativeSpan[1],test.name);
      }
      if(test.nativeMessage)assert.equal(result.diagnostic.message,test.nativeMessage,test.name);
      assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
    } else {
      assert.equal(result.diagnostic,null,JSON.stringify(result));
      assert.equal(result.value??'void',test.nativeExpected??test.expected,test.name);
    }
    checks++;
  }
  reset();
  const active='workspace:///OptionalApp.rsc';
  let modules=[
    {source:active,code:'module OptionalApp import util::Maybe; import Type; import OptionalWorker; Maybe[int] model=make(3); int answer()=read(model); Symbol info()=typeOf(model);'},
    {source:'workspace:///OptionalWorker.rsc',code:'module OptionalWorker import util::Maybe; Maybe[int] make(int n)=just(n); int read(Maybe[int] m)=m.val;'}
  ];
  for(const [command,expected] of [['answer()==3 && info().name=="Maybe";','true'],['int() saved=answer;','int answer();']]) {
    const result=request({source:'test:///optional-workspace',code:command,workspace:{active,modules}});
    assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value,expected);checks++;
  }
  modules[1].code=modules[1].code.replace('just(n)','just(n+1)');
  const result=request({source:'test:///optional-workspace',code:'answer()==4 && saved()==3;',workspace:{active,modules}});
  assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value,'true');checks++;
  reset();return checks;
};
