'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const directory = path.join(__dirname, '../../experiments/official-module-trees');
module.exports = function(request, reset, setInterrupt) {
  const cases = JSON.parse(fs.readFileSync(path.join(directory, 'bootstrap-concrete-cases.json')));
  const reference = JSON.parse(fs.readFileSync(path.join(directory, 'bootstrap-concrete-reference-results.json')));
  assert.equal(cases.length,reference.length);
  const modules = ['FixedQuotes','IsolatedQuote','QuoteImport','QuoteExtend'].map(name => ({source:`workspace:///${name}.rsc`,code:fs.readFileSync(path.join(directory,`bootstrap-concrete-${name}.rsc`),'utf8')}));
  const shell = {source:'workspace:///Shell.rsc',code:'module Shell'};
  const workspace = {active:shell.source,modules:[shell,...modules]};
  let checks=0;
  reset();
  for (const [index,test] of cases.entries()) {
    assert.equal(reference[index].command,test.command);
    assert.equal(reference[index].passed,true,test.name);
    const actual=request({source:`test:///repl/${test.name}`,code:test.command,workspace});
    assert.equal(actual.diagnostic,null,`${test.name}: ${JSON.stringify(actual)}`);
    assert.equal(actual.value??'void',test.expected,test.name);
    checks++;
  }
  reset();
  const isolated={active:'workspace:///IsolatedQuote.rsc',modules};
  function run(code) {return request({source:'test:///bootstrap-recovery',code,workspace:isolated});}
  assert.equal(run('int preserved=41;').diagnostic,null);checks++;
  let polls=0;
  setInterrupt(()=>++polls>=5000);
  const stopped=run('fixedQuote();');
  setInterrupt(()=>false);
  assert.equal(stopped.diagnostic?.kind,'Interrupted',JSON.stringify(stopped));checks++;
  assert.equal(run('preserved;').value,'41');checks++;
  let actual=run('fixedPattern();');
  assert.equal(actual.diagnostic,null,JSON.stringify(actual));assert.equal(actual.value,'true');checks++;
  reset();
  actual=run('fixedPattern();');
  assert.equal(actual.diagnostic,null,JSON.stringify(actual));assert.equal(actual.value,'true');checks++;
  assert.equal(run('preserved;').diagnostic?.kind,'UndeclaredVariable');checks++;
  reset();
  const changing={source:'workspace:///ChangingQuote.rsc',code:'@bootstrapParser module ChangingQuote import ParseTree; syntax Expression=local:"@@"; Expression make()=(Expression) `1 + 2`;'};
  const changingWorkspace={active:changing.source,modules:[changing]};
  function change(code) {return request({source:'test:///bootstrap-reload',code,workspace:changingWorkspace});}
  assert.equal(change('saved=make;').diagnostic,null);checks++;
  assert.equal(change('make() is addition;').value,'true');checks++;
  changing.code=changing.code.replace('@bootstrapParser ','').replace('`1 + 2`','`@@`');
  assert.equal(change('make() is local;').value,'true');checks++;
  assert.equal(request({source:'test:///retained-bootstrap',code:'saved() is addition;'}).value,'true');checks++;
  reset();
  return checks;
};
