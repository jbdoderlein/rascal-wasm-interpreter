'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
module.exports = function(request, reset, setInterrupt) {
  let checks = 0;
  reset();
  const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures/relation-cases.json')));
  for (const test of cases) {
    const source = `test:///repl/${test.name}`;
    const result = request({source, code:test.command});
    const error = test.nativeError ?? test.expectedError;
    if (error) {
      assert.equal(result.diagnostic?.kind, error, `${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.diagnostic.location.source, source);
      assert.ok(result.diagnostic.location.offset + result.diagnostic.location.length <= Array.from(test.command).length);
    } else {
      assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value ?? 'void', test.expected, test.name);
    }
    checks++;
  }
  reset();
  for (const code of ['int kept=7;', 'list[int] xs=[0..1000];']) {
    assert.equal(request({source:'test:///relation-interrupt', code}).diagnostic, null);
    checks++;
  }
  let polls = 0;
  setInterrupt(() => ++polls > 20000);
  const stopped = request({source:'test:///relation-interrupt', code:'xs*xs;'});
  setInterrupt(() => false);
  assert.equal(stopped.diagnostic?.kind, 'Interrupted'); checks++;
  assert.equal(request({source:'test:///relation-interrupt', code:'kept;'}).value, '7'); checks++;
  assert.equal(request({source:'test:///relation-interrupt', code:'xs[999];'}).value, '999'); checks++;
  reset();
  const suite = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures/relation-source.json')));
  for (const test of suite.cases) {
    polls = 0;
    setInterrupt(() => ++polls > 20000000);
    const result = request({source:'test:///relation-source', code:test.code, workspace:{active:suite.active, modules:suite.modules}});
    setInterrupt(() => false);
    assert.equal(result.diagnostic, null, JSON.stringify(result));
    assert.equal(result.value, test.expected); checks++;
  }
  reset();
  return checks;
};
