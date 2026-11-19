'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function checkTraversal(request,reset,setInterrupt) {
  let checks=0;
  const suite=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/traversal-checks.json')));
  for(const group of suite.groups) {
    reset();
    for(const test of group.cases) {
      const payload={source:`test:///repl/${test.name}`,code:test.code};
      if(group.active)payload.workspace={active:group.active,modules:group.modules};
      const actual=request(payload);
      if(test.errorKinds) {
        assert.ok(test.errorKinds.includes(actual.diagnostic?.kind),`${test.name}: ${JSON.stringify(actual)}`);
        if(test.referenceLocation) {
          const match=/\|\((\d+),(\d+),/.exec(test.referenceLocation);
          assert.equal(actual.diagnostic.location.offset,Number(match[1]),test.name);
          assert.equal(actual.diagnostic.location.length,Number(match[2]),test.name);
          assert.equal(actual.diagnostic.location.source,test.referenceLocation.startsWith('|file:')?group.active:payload.source,test.name);
        }
      } else {
        assert.equal(actual.diagnostic,null,`${test.name}: ${JSON.stringify(actual)}`);
        assert.equal(actual.value,test.value,test.name);
      }
      checks++;
    }
  }
  for(const [name,code] of [
    ['writes','while(true){writes+=1;append writes;}'],
    ['visits','innermost visit([1]){case int n:{visits+=1;insert n;}}'],
  ]) {
    reset();
    assert.equal(request({source:'test:///traversal-interrupt',code:`int ${name}=0;`}).diagnostic,null);checks++;
    let polls=0;setInterrupt(()=>++polls>100000);
    let interrupted;
    try {interrupted=request({source:'test:///traversal-interrupt',code});}
    finally {setInterrupt(()=>false);}
    assert.equal(interrupted.diagnostic?.kind,'Interrupted',JSON.stringify(interrupted));checks++;
    assert.equal(request({source:'test:///traversal-recovery',code:`${name}>0;`}).value,'true');checks++;
    assert.equal(request({source:'test:///traversal-recovery',code:'for(x<-[4,5]) append x;'}).value,'[4,5]');checks++;
  }
  reset();
  for(const [code,value,error] of [
    ['void() saved=(){};','void ();'],
    ['outer: for(x<-[1]){void local(){append outer: x;} saved=local;local();}','[1]'],
    ['saved();',null,'UnsupportedOperation'],
    ['for(x<-[7]) append x;','[7]'],
  ]) {
    const actual=request({source:'test:///captured-accumulator',code});
    if(error)assert.equal(actual.diagnostic?.kind,error,JSON.stringify(actual));
    else {assert.equal(actual.diagnostic,null,JSON.stringify(actual));assert.equal(actual.value,value);}
    checks++;
  }
  reset();
  const definition=request({source:'test:///nested-visit-limit',code:'int recurse(int n)=visit([[[[[[[[n]]]]]]]]){case int m=>recurse(m+1)}[0][0][0][0][0][0][0][0];'});
  assert.equal(definition.diagnostic,null,JSON.stringify(definition));checks++;
  assert.equal(request({source:'test:///nested-visit-limit',code:'recurse(0);'}).diagnostic?.kind,'ResourceLimit');checks++;
  assert.equal(request({source:'test:///nested-visit-limit',code:'visit([1]){case int n=>n+1}'}).value,'[2]');checks++;
  reset();
  return checks;
};
