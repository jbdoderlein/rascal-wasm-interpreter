'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function checkReification(request,reset) {
  let checks=0;
  reset();
  const active='workspace:///deps/Types.rsc';
  const modules=[{source:active,code:fs.readFileSync(path.join(__dirname,'fixtures/ReificationTypes.rsc'),'utf8')}];
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/reification-supported.json')));
  const loaded=request({source:'test:///reification',code:'',workspace:{active,modules}});
  assert.equal(loaded.diagnostic,null,JSON.stringify(loaded));checks++;
  for(const test of cases) {
    const actual=request({source:`test:///reification/${test.name}`,code:test.command,workspace:{active,modules}});
    if(test.error)assert.equal(actual.diagnostic?.kind,test.error,`${test.name}: ${JSON.stringify(actual)}`);
    else {assert.equal(actual.diagnostic,null,`${test.name}: ${JSON.stringify(actual)}`);assert.equal(actual.value,test.value,test.name);}
    checks++;
  }
  const dependencies=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/dependency-modules.json')));
  for(const [imports,command,expected] of [
    ['import deps::Diamond;','diamond() && trace()==["leaf","left","right","diamond"];','true'],
    ['import deps::CycleA;','a()==1 && fromB()==2 && initialA==2;','true'],
    ['import deps::UseShared;','sharedIdentity() && sharedPatterns() && !sameReified();','true'],
    ['import deps::UnrelatedA; import deps::UnrelatedB;','coinA()==coinB() && coinTypeA()==coinTypeB();','true'],
    ['import deps::UnrelatedA; import deps::UnrelatedC;','coinTypeA()!=coinTypeC();','true'],
    ['import deps::TypeBridge;','#deps::TypeLeaf::LeafADT==#deps::TypeLeaf::LeafADT;','true'],
    ['import deps::OverloadUse;','calls();','true'],
  ]) {
    reset();
    const modules=[...dependencies,{source:'workspace:///Main.rsc',code:`module Main ${imports} bool check() { return ${command} }`}];
    const actual=request({source:'test:///dependency-reference',code:'check();',workspace:{active:'workspace:///Main.rsc',modules}});
    assert.equal(actual.diagnostic,null,JSON.stringify(actual));assert.equal(actual.value,expected);checks++;
  }
  reset();
  return checks;
};
