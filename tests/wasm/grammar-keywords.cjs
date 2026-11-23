'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

module.exports = function(request, reset) {
  const directory = path.join(__dirname, '../../experiments/official-module-trees');
  let checks = 0;
  for (const corpus of ['keywords']) {
    reset();
    const cases = JSON.parse(fs.readFileSync(path.join(directory, `${corpus}-cases.json`)));
    const reference = JSON.parse(fs.readFileSync(path.join(directory, `${corpus}-reference-results.json`)));
    assert.equal(cases.length, reference.length);
    for (const [index, test] of cases.entries()) {
      assert.equal(reference[index].passed, true, test.name);
      assert.equal(reference[index].command, test.command, test.name);
      const actual = request({source: `test:///repl/${test.name}`, code: test.command});
      if (test.runtimeExpectedError) {
        assert.equal(actual.diagnostic?.kind, test.runtimeExpectedError, JSON.stringify(actual));
        assert.equal(actual.diagnostic.location.source, `test:///repl/${test.name}`);
      } else {
        assert.equal(actual.diagnostic, null, JSON.stringify(actual));
        assert.equal(actual.value ?? 'void', test.expected, test.name);
      }
      checks++;
    }
  }
  reset();
  const source = 'stdlib:///lang/rascal/syntax/Rascal.rsc';
  const code = fs.readFileSync(path.join(__dirname, '../../stdlib/lang/rascal/syntax/Rascal.rsc'), 'utf8');
  const actual = request({source: 'test:///official-initialization', code: '#Module == #Module;', workspace: {active: source, modules: [{source, code}]}});
  assert.equal(actual.diagnostic, null, JSON.stringify(actual));
  assert.equal(actual.value, 'true');
  checks++;
  reset();
  return checks;
};
