'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const directory = path.join(__dirname, '../../experiments/official-module-trees');
module.exports = function checkGrammar(request, reset) {
  let checks = 0;
  for (const prefix of ['names', 'classes', 'alternatives']) {
    reset();
    const cases = JSON.parse(fs.readFileSync(path.join(directory, `${prefix}-cases.json`)));
    const reference = JSON.parse(fs.readFileSync(path.join(directory, `${prefix}-reference-results.json`)));
    assert.equal(cases.length, reference.length);
    for (const [index, test] of cases.entries()) {
      assert.equal(reference[index].passed, true, test.name);
      assert.equal(reference[index].command, test.command, test.name);
      const actual = request({source:`test:///repl/${test.name}`, code:test.command});
      if (test.expectedError) {
        const kind = {Throw:'ParseError', ParseError:'UnsupportedSyntax'}[test.expectedError] ?? test.expectedError;
        assert.equal(actual.diagnostic?.kind, kind, `${test.name}: ${JSON.stringify(actual)}`);
        if (kind === 'ParseError') {
          assert.equal(actual.diagnostic.location.source, 'test:///names-rejected-input');
          assert.equal(actual.diagnostic.location.offset, 0);
        }
      } else {
        assert.equal(actual.diagnostic, null, `${test.name}: ${JSON.stringify(actual)}`);
        assert.equal(actual.value ?? 'void', test.expected, test.name);
      }
      checks++;
    }
  }
  const modules = ['Base','Import','Extend','Comment','String','Ordinary'].map(suffix => {
    const name = `Bootstrap${suffix}`;
    return {source:`workspace:///${name}.rsc`, code:fs.readFileSync(path.join(directory, `bootstrap-${name}.rsc`),'utf8')};
  });
  reset();
  for (const [name,code,expected] of [
    ['Base','answer();','42'], ['Base','explicitParse();','"x"'],['Base','syntax ShellLetter = letter: "x";',null],['Base','((ShellLetter) `x`) is letter;','true'],
    ['Extend','answer();','42'], ['Comment','answer();','43'],
    ['String','getMarker();','"@bootstrapParser"'], ['Ordinary','answer();','44'],
  ]) {
    const actual = request({source:'test:///bootstrap-command',code,workspace:{active:`workspace:///Bootstrap${name}.rsc`,modules}});
    assert.equal(actual.diagnostic,null,JSON.stringify(actual));
    assert.equal(actual.value,expected);
    checks++;
  }
  const marked = {source:'workspace:///Base.rsc',code:'@bootstrapParser module Base syntax Item = item: "x"; Item make()=(Item) `x`;'};
  const workspace = {active:marked.source,modules:[marked]};
  reset();
  assert.equal(request({source:'test:///save',code:'saved=make;',workspace}).diagnostic,null); checks++;
  assert.equal(request({source:'test:///marked',code:'make();',workspace}).diagnostic?.kind,'UnsupportedOperation'); checks++;
  marked.code = marked.code.replace('@bootstrapParser ','');
  const current = request({source:'test:///new',code:'"<make()>";',workspace});
  assert.equal(current.diagnostic,null,JSON.stringify(current));
  assert.equal(current.value,'"x"'); checks++;
  assert.equal(request({source:'test:///retained',code:'saved();'}).diagnostic?.kind,'UnsupportedOperation'); checks++;
  assert.equal(request({source:'test:///recovery',code:'1+1;'}).value,'2'); checks++;
  reset();
  return checks;
};
