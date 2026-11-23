'use strict';
const fs = require('node:fs');
const crypto = require('node:crypto');
const path = require('node:path');
const directory = path.join(__dirname, '../../experiments/official-module-trees');
const quote = text => JSON.stringify(text).replaceAll('<', '\\<').replaceAll('>', '\\>');

function fixture() {
  const corpus = JSON.parse(fs.readFileSync(path.join(directory, 'module-corpus.json')));
  const reference = JSON.parse(fs.readFileSync(path.join(directory, 'module-reference-results.json')));
  const manifest = JSON.parse(fs.readFileSync(path.join(directory, 'module-reference-manifest.json')));
  const digest = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
  if (digest(fs.readFileSync(path.join(directory, 'module-corpus.json'))) !== manifest.corpusSha256) throw new Error('Corpus hash changed');
  if (digest(fs.readFileSync(path.join(__dirname, '../../stdlib/lang/rascal/syntax/Rascal.rsc'))) !== manifest.grammarSha256) throw new Error('Grammar hash changed');
  for (const test of corpus) if (digest(test.source) !== test.sourceSha256) throw new Error('Source hash changed');
  const source = 'stdlib:///lang/rascal/syntax/Rascal.rsc';
  const driver = 'workspace:///TreeProbe.rsc';
  const cases = corpus.map((test, index) => {
    const expected = reference[index];
    for (const key of ['name', 'entry', 'uri', 'sourceSha256']) {
      if (test[key] !== expected[key]) throw new Error(`Unaligned ${key}`);
    }
    const call = `${test.entry === 'Module' ? 'parseModule' : 'parseStart'}(${quote(test.source)},|${test.uri}|)`;
    return {
      tree: expected.tree,
      name: `${test.name}:${test.entry}`,
      code: test.accepted ? `${test.entry === 'Module' ? 'renderModule' : 'renderStart'}(${quote(test.source)},|${test.uri}|);` : `${call};`,
      error: test.accepted ? null : expected.exception.children[0].location,
    };
  });
  return {cases, workspace: {active: driver, modules: [
    {source: driver, code: fs.readFileSync(path.join(directory, 'TreeProbe.rsc'), 'utf8')},
    {source, code: fs.readFileSync(path.join(__dirname, '../../stdlib/lang/rascal/syntax/Rascal.rsc'), 'utf8')},
  ]}};
}

// This function also runs in the browser harness. It uses no Node APIs.
function run(request, reset, setInterrupt, data) {
  const observations = [];
  function check(passed, name, actual) {
    observations.push({name, passed});
    if (!passed) throw new Error(`${name}: ${JSON.stringify(actual)}`);
  }
  function evaluate(code) { return request({source: 'test:///official-tree-check', code, workspace: data.workspace}); }
  function location(l) {return `|${l.source}|(${l.offset},${l.length},<${l.begin.line},${l.begin.column}>,<${l.end.line},${l.end.column}>)`;}
  reset();
  let actual = evaluate('import ParseTree;');
  check(!actual.diagnostic, 'import-and-load', actual);
  function normalize(value) {
    if (Array.isArray(value)) return value.map(normalize);
    if (value && typeof value === 'object') {
      const result = {};
      for (const key of Object.keys(value).sort()) {
        result[key] = normalize(value[key]);
        if (key === 'set' || key === 'map') result[key].sort((a,b) => JSON.stringify(a).localeCompare(JSON.stringify(b)));
      }
      return result;
    }
    return value;
  }
  for (const test of data.cases) {
    actual = evaluate(test.code);
    if (test.error) check(actual.diagnostic?.kind === 'ParseError' && location(actual.diagnostic.location) === test.error, test.name, actual);
    else {
      check(!actual.diagnostic, `${test.name}/render`, actual);
      const table = JSON.parse(JSON.parse(actual.value.replace(/\\(['<>])/g, '$1')));
      function expand(index) {
        const record = {...table[index]};
        for (const key of ['children','list','set','tuple']) if (record[key]) record[key] = record[key].map(expand);
        if (record.keywords) record.keywords = Object.fromEntries(Object.entries(record.keywords).map(([key,value]) => [key,expand(value)]));
        return record;
      }
      const tree = expand(0);
      check(JSON.stringify(normalize(tree)) === JSON.stringify(normalize(test.tree)), `${test.name}/tree`, {tree});
    }
  }
  actual = evaluate('int preserved=41;');
  check(!actual.diagnostic, 'preserved-binding', actual);
  let total = 0;
  const parse = 'parseModule("module Tiny",|test:///official-interrupt-input|);';
  setInterrupt(() => {total++; return false;});
  actual = evaluate(parse);
  setInterrupt(() => false);
  check(!actual.diagnostic, 'interruption-control', actual);
  let interrupted = false;
  for (const reserve of [100, 10, 500, 1000]) {
    let polls = 0;
    setInterrupt(() => ++polls >= Math.max(1, total - reserve));
    actual = evaluate(parse);
    setInterrupt(() => false);
    if (actual.diagnostic?.kind === 'Interrupted' && actual.diagnostic.location.source === 'test:///official-interrupt-input') {interrupted = true; break;}
  }
  check(interrupted, 'interrupt-during-official-input', actual);
  actual = evaluate('preserved;');
  check(!actual.diagnostic && actual.value === '41', 'preserved-after-interrupt', actual);
  actual = evaluate('lexical UserDigit=[0-9];');
  check(!actual.diagnostic, 'user-grammar-after-interrupt', actual);
  actual = evaluate('{ Tree t=parse(#UserDigit,"7"); "<t>"=="7"; }');
  check(!actual.diagnostic && actual.value === 'true', 'parse-user-grammar-after-interrupt', actual);
  reset();
  return observations;
}
module.exports = {fixture, run};
