'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

module.exports = function(request, reset) {
  const directory = path.join(__dirname, '../../experiments/official-module-trees');
  let checks = 0;
  for (const corpus of ['precede', 'line-start']) {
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
  return checks;
};
