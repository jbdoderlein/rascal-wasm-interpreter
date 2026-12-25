'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const bytes = fs.readFileSync(process.argv[2] || path.join(__dirname, '../web/rascal_wasm_interpreter.wasm'));
const module_ = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(module_).sort((a,b)=>a.name.localeCompare(b.name)), [{module:"host",name:"interrupt_requested",kind:"function"},{module:"host",name:"monotonic_time_ms",kind:"function"},{module:"host",name:"random_bytes",kind:"function"},{module:"host",name:"read_resource",kind:"function"},{module:"host",name:"wall_time_ms",kind:"function"}]);
let interrupt = () => false;
// The runtime sends one request for 32 evaluation steps. The checks count steps.
const interruptRequested = () => {
  for (let step = 0; step < 32; step++) if (interrupt()) return 1;
  return 0;
};
const runtime = new WebAssembly.Instance(module_, {host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: interruptRequested}}).exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
function requestBytes(bytes, operation="repl_evaluate") {
  const pointer = runtime.repl_input_resize(bytes.length);
  new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
  const length = runtime[operation]();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
}
function jsonRequest(payload) { return requestBytes(encoder.encode(JSON.stringify(payload))); }
function evaluate(code) { return requestBytes(encoder.encode(JSON.stringify({source: 'test:///wasm', code}))); }
let checks = 0;
function value(code, expected) {
  const result = evaluate(code);
  assert.equal(result.diagnostic, null, JSON.stringify(result));
  assert.equal(result.value, expected, code);
  checks++;
}
value('1+2*3', '7');
value('9223372036854775808+1', '9223372036854775809');
value('int counter=4;', '4');
value('counter+=3;', '7');
value('counter', '7');
value('int square(int n)=n*n;', 'int square(int);');
value('square(12)', '144');
value('int factorial(int n)=n<=1 ? 1 : n*factorial(n-1);', 'int factorial(int);');
value('factorial(10)', '3628800');
assert.equal(evaluate('1/0').diagnostic.kind, 'ArithmeticException'); checks++;
value('counter', '7');
assert.equal(evaluate('import IO;').diagnostic, null); checks++;
assert.equal(evaluate('println("hello");').output, 'hello\n'); checks++;
assert.equal(evaluate('1+').diagnostic.kind, 'UnsupportedOperation'); checks++;
assert.equal(evaluate('1/').diagnostic.kind, 'IncompleteInput'); checks++;
value('false && (1/0==0)', 'false');
value('int loop(int n)=loop(n);', 'int loop(int);');
assert.equal(evaluate('loop(1)').diagnostic.kind, 'ResourceLimit'); checks++;
const before = runtime.memory.buffer.byteLength;
const padded = encoder.encode(' '.repeat(3 * 1024 * 1024) + JSON.stringify({source:'test:///growth',code:'2+2'}));
assert.equal(requestBytes(padded).value, '4');
assert.ok(runtime.memory.buffer.byteLength > before); checks++;
assert.equal(requestBytes(encoder.encode('{bad JSON')).diagnostic.kind, 'InvalidRequest'); checks++;
assert.equal(requestBytes(new Uint8Array([0xff])).diagnostic.kind, 'InvalidRequest'); checks++;
interrupt = () => true;
assert.equal(evaluate('counter=99;').diagnostic.kind, 'Interrupted'); checks++;
interrupt = () => false;
value('counter', '7');
let checkpoints = 0;
interrupt = () => ++checkpoints >= 100000;
const stopped = evaluate('{ println("before"); while(true){counter+=1;} }');
assert.equal(stopped.diagnostic.kind, 'Interrupted');
assert.equal(stopped.output, 'before\n'); checks++;
interrupt = () => false;
value('counter>7', 'true');
value('square(5)', '25');
assert.equal(evaluate('println("after");').output, 'after\n'); checks++;
runtime.repl_reset();
assert.equal(evaluate('counter').diagnostic.kind, 'UndeclaredVariable'); checks++;
assert.equal(evaluate('println(1)').diagnostic.kind, 'UndeclaredVariable'); checks++;
value('2+3', '5');
runtime.repl_reset();
const activeSource='workspace:///workspace/Main.rsc';
const dependencySource='workspace:///workspace/Dependency.rsc';
const activeCode='module workspace::Main import workspace::Dependency; int answer()=number();';
let dependencyCode='module workspace::Dependency int number()=7;';
function workspaceRequest(code) {
  return jsonRequest({source:'repl:///workspace-test',code,workspace:{active:activeSource,modules:[
    {source:activeSource,code:activeCode},
    {source:dependencySource,code:dependencyCode},
    {source:'workspace:///Unused.rsc',code:'module Unused int unused()=99;'},
  ]}});
}
function workspaceValue(code,expected,reloaded) {
  const result=workspaceRequest(code);
  assert.equal(result.diagnostic,null,JSON.stringify(result));
  assert.equal(result.value,expected,code);
  assert.deepEqual(result.module,{name:'workspace::Main',reloaded});checks++;
}
workspaceValue('answer();','7',true);
workspaceValue('int preserved=40;','40',false);
workspaceValue('int() retained=answer;','int answer();',false);
const oldDependency=dependencyCode;
dependencyCode='module workspace::Dependency int number()=9;';
workspaceValue('answer();','9',true);
workspaceValue('retained();','7',false);
const validDependency=dependencyCode;
for(const invalid of [
  'module workspace::Dependency int number()=;',
  'module workspace::Dependency public int broken=1/0; int number()=0;',
]) {
  dependencyCode=invalid;
  const failed=workspaceRequest('preserved+=100;');
  assert.ok(failed.diagnostic,JSON.stringify(failed));
  assert.equal(failed.module,null);
  assert.equal(failed.diagnostic.location.source,dependencySource);checks++;
  const prior=jsonRequest({source:'repl:///workspace-prior',code:'<answer(),preserved,retained()>;'});
  assert.equal(prior.diagnostic,null,JSON.stringify(prior));
  assert.equal(prior.value,'<9,40,7>');checks++;
}
dependencyCode=validDependency;
workspaceValue('answer()+preserved;','49',false);
dependencyCode=oldDependency;
workspaceValue('answer();','7',true);
for(const payload of [
  {source:'test:///bad',code:'1;',module:{source:activeSource,code:activeCode}},
  {source:'test:///bad',code:'1;',workspace:{active:activeSource}},
  {source:'test:///bad',code:'1;',workspace:{active:activeSource,modules:[{source:activeSource}]}},
]) {
  assert.equal(jsonRequest(payload).diagnostic?.kind,'InvalidRequest');checks++;
}
runtime.repl_reset();
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, '../experiments/reference/basic-language-cases.json')));
const reference = JSON.parse(fs.readFileSync(path.join(__dirname, '../experiments/reference/basic-language-results.json')));
runtime.repl_reset();
for (let i=0;i<cases.length;i++) {
  const test=cases[i], expected=reference[i];
  if(test.freshSession)runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  if(expected.error) {
    const kind=expected.error==='Throw'?expected.exceptionValue.split('(')[0]:expected.error;
    assert.equal(result.diagnostic?.kind,kind,test.name);
    if(expected.sourceLocation) {
      assert.equal(result.diagnostic.location.offset,expected.sourceLocation.offset,test.name);
      assert.equal(result.diagnostic.location.length,expected.sourceLocation.length,test.name);
    }
  } else {
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value??'void',expected.actual,test.name);
  }
  checks++;
}
runtime.repl_reset();
value('int() make(int n) { return int() { n+=1; return n; }; }','int () make(int);');
value('list[int()] callbacks=[make(1),make(10)];','[int ();,int ();]');
value('callbacks[0]()','2');
value('callbacks[1]()','11');
value('callbacks[0]()','3');
value('list[int] updated=[1,2];','[1,2]');
value('int change(){updated[1]=8;return 9;}','int change();');
value('updated[0]=change();','[9,8]');
value('int number=1;','1');
value('int changeNumber(){number=10;return 2;}','int changeNumber();');
value('number+=changeNumber();','12');
const collectionCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/collection-expression-cases.json')));
const collectionReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/collection-expression-results.json')));
runtime.repl_reset();
for(let i=0;i<collectionCases.length;i++) {
  const test=collectionCases[i],expected=collectionReference[i];
  if(test.freshSession)runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  if(test.name==='collection-mod-sign')assert.equal(result.diagnostic?.kind,'UnsupportedOperation');
  else if(expected.error) {
    const kind=expected.error==='Throw'?'AssertionFailed':expected.error;
    assert.equal(result.diagnostic?.kind,kind,test.name);
    assert.equal(result.diagnostic.location.source,source,test.name);
    assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
  }else {
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value??'void',expected.actual,test.name);
  }
  checks++;
}
const stringCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/string-generator-cases.json')));
const stringReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/string-generator-results.json')));
for (const test of stringCases) {
  const expected=stringReference.find(r=>r.name===test.name);
  assert.equal(expected.command,test.command,test.name);
  runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  if(test.category==='reference-issue') {
    assert.equal(result.diagnostic?.kind,'NonVoidTypeRequired',test.name);

  } else if(test.expectedError) {
    assert.equal(result.diagnostic?.kind,test.expectedError==='Throw'?expected.exceptionKind:test.expectedError,test.name);
    assert.equal(result.diagnostic.location.source,source,test.name);
    assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
  } else {
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value,expected.actual,test.name);
  }
  checks++;
}
const updateCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/definedness-update-cases.json')));
const updateReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/definedness-update-results.json')));
assert.equal(updateCases.length,updateReference.length);
for(let i=0;i<updateCases.length;i++) {
  const test=updateCases[i],expected=updateReference[i];
  assert.equal(expected.name,test.name);
  assert.equal(expected.command,test.command);
  assert.equal(expected.passed,true);
  runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  const kind=test.category==='reference-issue'?(test.observerOnly?'UnsupportedOperation':'IndexOutOfBounds'):test.expectedLanguageError;
  if(kind) {
    assert.equal(result.diagnostic?.kind,kind,test.name);
    assert.equal(result.diagnostic.location.source,source,test.name);
    assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
    if(test.expectedLocation) {
      assert.equal(result.diagnostic.location.offset,test.expectedLocation.offset,test.name);
      assert.equal(result.diagnostic.location.length,test.expectedLocation.length,test.name);
    }
  } else {
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value,expected.actual,test.name);
  }
  checks++;
}
const fieldCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/field-cases.json')));
const fieldReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/field-results.json')));
assert.equal(fieldCases.length,fieldReference.length);
for(let i=0;i<fieldCases.length;i++) {
  const test=fieldCases[i],expected=fieldReference[i];
  assert.equal(test.name,expected.name);assert.equal(test.command,expected.command);assert.equal(expected.passed,true);
  if(test.freshSession)runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  const kind=test.observerOnly?'UnsupportedOperation':test.expectedLanguageError;
  if(kind) {
    assert.equal(result.diagnostic?.kind,kind,test.name);
    if(test.sourceLocation) {
      const loc=test.sourceLocation;
      assert.deepEqual(result.diagnostic.location,{source:loc.uri,offset:loc.offset,length:loc.length,begin:{line:loc.beginLine,column:loc.beginColumn},end:{line:loc.endLine,column:loc.endColumn}},test.name);
    }
  }else {assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',expected.actual,test.name);}
  checks++;
}
const typedCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/typed-result-cases.json')));
const typedReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/typed-result-results.json')));
for(let i=0;i<typedCases.length;i++) {
  const test=typedCases[i],expected=typedReference[i];
  assert.equal(test.name,expected.name);assert.equal(test.command,expected.command);assert.equal(expected.passed,true);
  if(test.freshSession)runtime.repl_reset();
  const result=evaluate(test.command);
  if(expected.error)assert.equal(result.diagnostic?.kind,expected.error,test.name);
  else {assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',expected.actual,test.name);}
  checks++;
}
runtime.repl_reset();
value('int recursiveBinary(int n)=1+recursiveBinary(n+1);','int recursiveBinary(int);');
assert.equal(evaluate('recursiveBinary(0)').diagnostic?.kind,'ResourceLimit');checks++;
value('list[value] recursiveList(int n)=[recursiveList(n+1)];','list[value] recursiveList(int);');
assert.equal(evaluate('recursiveList(0)').diagnostic?.kind,'ResourceLimit');checks++;
value('1+1','2');
const libraryCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/stdlib-cases.json')));
const libraryReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/stdlib-results.json')));
assert.equal(libraryCases.length,libraryReference.length);
for(let i=0;i<libraryCases.length;i++) {
  const test=libraryCases[i],expected=libraryReference[i];
  assert.equal(test.name,expected.name);assert.equal(test.command,expected.command);assert.equal(expected.passed,true);
  if(test.freshSession)runtime.repl_reset();
  const source=`test:///repl/${test.name}`;
  const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
  const kind=expected.error==='Throw'?test.expectedKind:expected.error;
  if(kind) {
    assert.equal(result.diagnostic?.kind,kind,test.name);
    assert.equal(result.diagnostic.location.source,source,test.name);
    assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(test.command).length,test.name);
  }else {assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',expected.actual,test.name);}
  checks++;
}
runtime.repl_reset();
assert.equal(evaluate('import List;').diagnostic,null);checks++;
value('int recursiveLibrary(int n)=head(mapper([n],int(int x){return recursiveLibrary(x+1);}));','int recursiveLibrary(int);');
assert.equal(evaluate('recursiveLibrary(0)').diagnostic?.kind,'ResourceLimit');checks++;
value('mapper([1,2],int(int n){return n+1;});','[2,3]');
value('int callbackCount=0;','0');
value('int waitingCallback(int n){callbackCount+=1;while(true){callbackCount+=0;}return n;}','int waitingCallback(int);');
let callbackPolls=0;interrupt=()=>++callbackPolls>=20000;
assert.equal(evaluate('mapper([1,2],waitingCallback) ? [];').diagnostic?.kind,'Interrupted');checks++;
interrupt=()=>false;
value('callbackCount;','1');
value('head([3]);','3');
for(const family of ['text-library','collection-library','matching','salix-prerequisites','salix-prerequisites-extra']) {
  const cases=JSON.parse(fs.readFileSync(path.join(__dirname,`../experiments/reference/${family}-cases.json`)));
  const reference=JSON.parse(fs.readFileSync(path.join(__dirname,`../experiments/reference/${family}-results.json`)));
  assert.equal(cases.length,reference.length);
  for(let i=0;i<cases.length;i++) {
    const test=cases[i],expected=reference[i];
    assert.equal(test.name,expected.name);assert.equal(test.command,expected.command);assert.equal(expected.passed,true);
    if(test.freshSession)runtime.repl_reset();
    const source=`test:///repl/${test.name}`;
    const result=requestBytes(encoder.encode(JSON.stringify({source,code:test.command})));
    const kind=test.implementationStatus==='unsupported'?test.expectedNativeError:expected.error==='ClassCastException'?'UnexpectedType':expected.error==='ParseError'?'UnsupportedSyntax':expected.error==='Throw'?(test.expectedKind??test.expectedLanguageError?.split('(')[0]):expected.error;
    if(kind) {
      assert.equal(result.diagnostic?.kind,kind,test.name);
      const declarationSource=family.startsWith('salix-prerequisites')?expected.actual?.match(/^\|([^|]+)\|/)?.[1]:null;
      const diagnosticSource=declarationSource??source;
      assert.equal(result.diagnostic.location.source,diagnosticSource,test.name);
      const diagnosticCode=cases.find(c=>`test:///repl/${c.name}`===diagnosticSource)?.command??test.command;
      assert.ok(result.diagnostic.location.offset+result.diagnostic.location.length<=Array.from(diagnosticCode).length,test.name);
      if(family==='matching' && test.implementationStatus!=='unsupported' && expected.errorSpan) {
        const {uri,...span}=expected.errorSpan;
        assert.deepEqual(result.diagnostic.location,{source:uri,...span},test.name);
      }
    }else {assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',expected.actual,test.name);}
    checks++;
  }
}
runtime.repl_reset();
value('int matchCount=0;','0');
value('bool matchGuard(){matchCount+=1;while(true){matchCount+=0;}return true;}','bool matchGuard();');
let matchPolls=0;interrupt=()=>++matchPolls>20000;
assert.equal(evaluate('[*int a,*int b] := [1,2] && matchGuard();').diagnostic?.kind,'Interrupted');checks++;
interrupt=()=>false;
value('matchCount;','1');
assert.equal(evaluate('a;').diagnostic?.kind,'UndeclaredVariable');checks++;
value('bool recursiveGuard(int n)=true && recursiveGuard(n+1);','bool recursiveGuard(int);');
assert.equal(evaluate('recursiveGuard(0);').diagnostic?.kind,'ResourceLimit');checks++;
value('(int x := 1) <==> true;','true');
assert.equal(evaluate('x;').diagnostic?.kind,'UndeclaredVariable');checks++;
value('[1,*int tail] := [1,2] && tail == [2];','true');
runtime.repl_reset();
const contentCases=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/content-cases.json')));
const contentReference=JSON.parse(fs.readFileSync(path.join(__dirname,'../experiments/reference/content-results.json')));
assert.equal(contentCases.length,contentReference.length);
for(let i=0;i<contentCases.length;i++) {
  const test=contentCases[i],expected=contentReference[i];
  assert.equal(test.name,expected.name);assert.equal(test.command,expected.command);assert.equal(expected.passed,true);
  if(test.freshSession)runtime.repl_reset();
  const result=evaluate(test.command);
  assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value??'void',expected.actual,test.name);
  checks++;
}
const contentEnabled=process.env.BROWSER_CONTENT_EXPECTED==='1';
for(const [code,mime,text] of [['html("hello")','text/html','hello'],['plainText("literal text")','text/plain','literal text']]) {
  const result=evaluate(code);assert.equal(result.diagnostic,null);
  if(contentEnabled)assert.deepEqual(result.display,{mimeType:mime,content:text});
  else assert.ok(!Object.hasOwn(result,'display'));
  checks++;
}
assert.ok(!Object.hasOwn(evaluate('"ordinary string"'),'display'));checks++;
assert.equal(evaluate('Content::content("id",int(int x){return x;})').diagnostic?.kind,'CallFailed');checks++;
assert.equal(evaluate('import List;').diagnostic,null);checks++;
value('head([7]);','7');
checks+=require('../tests/wasm/generic-types.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/reification.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/traversal.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/callable.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/nodes.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/salix-libraries.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/module-tags.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/checker-grammar.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/grammar-parameters.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/grammar-line-start.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/grammar-string-precede.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/grammar-keywords.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/datetime.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/memo.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/benchmark-clocks.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/bootstrap-concrete.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/grammar-repeated-priority.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
{ const suite=require('../tests/wasm/official-module-trees.cjs'); checks+=suite.run(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;},suite.fixture()).length; }
checks+=require('../tests/wasm/json-library.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/module-sequences.cjs')(jsonRequest,()=>runtime.repl_reset(),{label:'terminal',interrupt:fn=>{interrupt=fn;},memory:()=>runtime.memory.buffer.byteLength});
checks+=require('../tests/wasm/real-numbers.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/relations.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/locations.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/salix-diff.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/exceptions.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/regex.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/string-patterns.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/content-runtime.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/interactive-content.cjs')(jsonRequest,payload=>requestBytes(encoder.encode(JSON.stringify(payload)),'content_request'),()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/type-call-borrowing.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/chained-assignment.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
checks+=require('../tests/wasm/deep-recursion.cjs')(jsonRequest,()=>runtime.repl_reset());
checks+=require('../tests/wasm/dsl-prerequisites.cjs')(jsonRequest,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
console.log(`REPL Wasm: ${checks} checks passed. Imports=${WebAssembly.Module.imports(module_).length}. Bytes=${bytes.length}. Node=${process.version}.`);
