'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function(request,reset,setInterrupt){
 const directory=path.join(__dirname,'../../experiments/memo');
 const cases=JSON.parse(fs.readFileSync(path.join(directory,'cases.json')));
 const reference=JSON.parse(fs.readFileSync(path.join(directory,'reference-results.json')));
 assert.equal(cases.length,reference.length);
 let checks=0;
 let workspace={active:'workspace:///Shell.rsc',modules:[{source:'workspace:///Shell.rsc',code:'module Shell'},{source:'workspace:///MemoCases.rsc',code:fs.readFileSync(path.join(directory,'MemoCases.rsc'),'utf8')}]};
 function run(code,value){const result=request({source:'test:///memo-wasm',code,workspace});assert.equal(result.diagnostic,null,JSON.stringify(result));if(value!==undefined)assert.equal(result.value,value,code);checks++;return result;}
 reset();setInterrupt(()=>false);
 for(const [index,test] of cases.entries()){assert.equal(reference[index].passed,true,test.name);assert.equal(reference[index].command,test.command);const result=run(test.command);assert.equal(result.value??'void',test.expected,test.name);}
 reset();
 const changing={source:'workspace:///Changing.rsc',code:'module Changing int calls=0; @memo int f(int x){calls+=1;return calls+0;}'};
 workspace={active:changing.source,modules:[changing]};
 run('saved=f;');run('f(1);','1');run('f(1);','1');
 changing.code=changing.code.replace('calls+0','calls+100');
 run('f(1);','101');run('saved(1);','1');run('saved(2);','2');run('f(1);','101');
 reset();run('f(1);','101');
 assert.equal(request({source:'test:///memo-reset',code:'saved;',workspace}).diagnostic?.kind,'UndeclaredVariable');checks++;
 reset();
 const source='workspace:///MemoInterrupt.rsc';
 workspace={active:source,modules:[{source,code:'module MemoInterrupt int writes=0; bool running=true; @memo int compute(int x){writes+=1;while(running){;} return writes;} int count()=writes; void stop(){running=false;}'}]};
 run('1;','1');let polls=0;setInterrupt(()=>++polls>=50000);
 const interrupted=request({source:'test:///memo-stop',code:'compute(1);',workspace});setInterrupt(()=>false);
 assert.equal(interrupted.diagnostic?.kind,'Interrupted',JSON.stringify(interrupted));checks++;
 run('count();','1');run('stop();');run('compute(1);','2');run('compute(1);','2');run('count();','2');
 reset();return checks;
};
