'use strict';
const assert=require('node:assert/strict');
module.exports=function(request,reset){
 let checks=0;
 reset();
 function run(code,value){
  const result=request({source:'test:///benchmark-clocks',code});
  assert.equal(result.diagnostic,null,JSON.stringify(result));
  if(value!==undefined) assert.equal(result.value,value,code);
  checks++;
 }
 run('import util::Benchmark;');
 run('realTime() > 1700000000000 && getMilliTime() > 1700000000000;','true');
 run('int before=getNanoTime();');
 run('getNanoTime() >= before;','true');
 run('int calls=0;');
 run('void action(){ calls += 1; }');
 run('realTimeOf(action) >= 0 && calls == 1;','true');
 run('benchmark(("first":action))["first"] >= 0 && calls == 2;','true');
 run('int measured(void() block){ block(); return 7; }');
 run('benchmark(("second":action),measured) == ("second":7) && calls == 3;','true');
 run('void bad(){ throw 7; }');
 assert.equal(request({source:'test:///benchmark-failure',code:'realTimeOf(bad);'}).diagnostic?.kind,'Throw');checks++;
 for(const code of ['cpuTime();','userTime();','systemTime();','getFreeMemory();','getTotalMemory();','getMaxMemory();','getUsedMemory();','getMaxFreeMemory();','heapDump(|memory:///heap|);','heapDump(|memory:///heap|,live=false);','gc();']){
  const result=request({source:'test:///benchmark-unsupported',code});
  assert.equal(result.diagnostic?.kind,'UnsupportedOperation',JSON.stringify(result));checks++;
  run('calls;','3');
 }
 reset();
 return checks;
};
