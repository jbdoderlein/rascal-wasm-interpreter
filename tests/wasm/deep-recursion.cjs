'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// A trap would make the runtime unusable. Each shape must give a diagnostic.
module.exports = (request, reset) => {
  const source = 'test:///DeepRecursion.rsc';
  const code = fs.readFileSync(path.join(__dirname, '../fixtures/DeepRecursion.rsc'), 'utf8');
  const evaluate = command => request({source: 'test:///command', code: command, workspace: {active: source, modules: [{source, code}]}});
  let checks = 0;
  reset();
  for (const shape of ['plain', 'block', 'tries', 'nested', 'visits', 'visitTries', 'combined', 'comprehension',
    'closure', 'fieldDefault', 'interpolation', 'reducer', 'guard', 'walk']) {
    assert.equal(evaluate(`${shape}(24);`).value, '24', shape); checks++;
    assert.equal(evaluate(`${shape}(1200);`).diagnostic?.kind, 'ResourceLimit', shape); checks++;
    assert.equal(evaluate('1 + 1;').value, '2', shape); checks++;
  }
  reset();
  return checks;
};
