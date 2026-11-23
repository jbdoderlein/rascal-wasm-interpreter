'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
module.exports=function(request,reset){
 const directory=path.join(__dirname,'../../experiments/datetime');
 const cases=JSON.parse(fs.readFileSync(path.join(directory,'cases.json'))),reference=JSON.parse(fs.readFileSync(path.join(directory,'reference-results.json')));
 assert.equal(cases.length,reference.length);
 const workspace={active:'workspace:///Shell.rsc',modules:[{source:'workspace:///Shell.rsc',code:'module Shell'},{source:'workspace:///DateTimeCases.rsc',code:fs.readFileSync(path.join(directory,'DateTimeCases.rsc'),'utf8')}]};
 reset();let checks=0;
 for(const [index,test] of cases.entries()){
  assert.equal(reference[index].passed,true,test.name);assert.equal(reference[index].command,test.command);
  const source=`test:///repl/${test.name}`,result=request({source,code:test.command,workspace});
  if(test.expectedError){
   assert.equal(result.diagnostic?.kind,test.expectedError,JSON.stringify(result));
   const [offset,length]=reference[index].errorLocation.split('|(')[1].split(',').map(Number);
   assert.equal(result.diagnostic.location.source,source);assert.equal(result.diagnostic.location.offset,offset,test.name);assert.equal(result.diagnostic.location.length,length,test.name);
  }else{assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',test.expected,test.name);}
  checks++;
 }
 assert.equal(request({source:'test:///default-zone',code:'$2024-02-29T12:34:56.789$;',workspace}).diagnostic?.kind,'UnsupportedOperation');checks++;
 assert.equal(request({source:'test:///date-recovery',code:'1+1;',workspace}).value,'2');checks++;
 reset();return checks;
};
