'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
module.exports = function(request, reset, setInterrupt) {
  let checks = 0;
  reset();
  const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures/location-cases.json')));
  for (const test of cases) {
    if (test.category === 'acceptance') continue;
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
  for (const code of ['loc saved=|memory:///a|(0,1);','loc cursor=saved;']) {
    assert.equal(request({source:'test:///location-interrupt', code}).diagnostic, null); checks++;
  }
  let polls = 0;
  setInterrupt(() => ++polls > 30000);
  const stopped = request({source:'test:///location-interrupt',code:'while(true){cursor=cursor[offset=cursor.offset+1];}'});
  setInterrupt(() => false);
  assert.equal(stopped.diagnostic?.kind, 'Interrupted'); checks++;
  assert.equal(request({source:'test:///location-interrupt',code:'cursor.offset>0 && saved.offset==0;'}).value, 'true'); checks++;
  reset();
  const suite = JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/location-source.json')));
  for (const test of suite.cases) {
    const result = request({source:'test:///location-source', code:test.code, workspace:{active:suite.active,modules:suite.modules}});
    assert.equal(result.diagnostic, null, JSON.stringify(result));
    assert.equal(result.value, test.expected); checks++;
  }
  reset();
  return checks;
};
