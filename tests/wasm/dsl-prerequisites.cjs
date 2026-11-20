'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

module.exports = function(request, reset, setInterrupt) {
  const directory = path.resolve(__dirname, '../../experiments/spacetime-dsls');
  let checks = 0;
  for (const prefix of ['', 'math-', 'grammar-']) {
    reset();
    const cases = JSON.parse(fs.readFileSync(path.join(directory, `${prefix}cases.json`)));
    const reference = JSON.parse(fs.readFileSync(path.join(directory, `${prefix}reference-results.json`)));
    assert.equal(cases.length, reference.length);
    for (let index = 0; index < cases.length; index++) {
      const test = cases[index], expected = reference[index];
      assert.equal(expected.passed, true, JSON.stringify(expected));
      assert.equal(test.command, expected.command);
      if (test.freshSession) reset();
      const source = `test:///repl/${test.name}`;
      const result = request({source, code: test.command});
      if (test.expectedError) {
        assert.equal(result.diagnostic?.kind, test.expectedLanguageError ?? test.expectedError, JSON.stringify(result));
        assert.equal(result.diagnostic.location.source, source);
        assert.ok(result.diagnostic.location.length > 0);
      } else {
        assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
        assert.equal(result.value ?? 'void', expected.actual, test.name);
      }
      checks++;
    }
  }
  reset();
  const source = 'test:///GenericContract.rsc';
  const code = fs.readFileSync(path.join(directory, 'generic-modules/GenericContract.rsc'), 'utf8');
  const committed = request({source:'test:///generic-commit',code:'genericCommit();',
    workspace:{active:source,modules:[{source,code}]}});
  assert.equal(committed.diagnostic, null, JSON.stringify(committed));
  assert.equal(committed.value, '1');
  checks++;
  reset();
  assert.equal(request({source:'test:///setup',code:'int counter=0;'}).diagnostic, null);
  let polls = 0;
  setInterrupt(() => ++polls > 100000);
  assert.equal(request({source:'test:///solve',code:'solve(counter)counter+=1;'}).diagnostic?.kind,'Interrupted');
  setInterrupt(() => false);
  const result = request({source:'test:///after',code:'counter;'});
  assert.equal(result.diagnostic, null);
  assert.ok(Number(result.value) > 0);
  checks += 2;
  reset();
  return checks;
};
