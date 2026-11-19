'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
module.exports=function(request,reset){
 let checks=0;
 const root=path.resolve(__dirname,'../..');
 const source='test:///OpenResults.rsc';
 const workspace={active:source,modules:[{source,code:fs.readFileSync(path.join(root,'experiments/open-function-results/fixtures/OpenResults.rsc'),'utf8')}]};
 for(const family of ['open-function-results','map-ordering']){
  reset();
  const cases=JSON.parse(fs.readFileSync(path.join(root,'experiments',family,'cases.json')));
  for(const test of cases){
   if(test.freshSession)reset();
   const result=request({source:'test:///generic-types',code:test.command,...(family==='open-function-results'?{workspace}:{})});
   if(test.expectedError){assert.equal(result.diagnostic?.kind,test.expectedError,JSON.stringify({test,result}));assert.equal(result.diagnostic.location.source,source);}
   else{assert.equal(result.diagnostic,null,JSON.stringify({test,result}));assert.equal(result.value||'void',test.expected,test.command);}
   checks++;
  }
 }
 reset();return checks;
};
