const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const file = path.join(__dirname, 'target/wasm32-unknown-unknown/release/parser_candidate_probes.wasm');
const bytes = fs.readFileSync(file);
const module_ = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(module_), []);
const {probe_case, probe_runtime_literal, probe_ambiguous_distinct} = new WebAssembly.Instance(module_, {}).exports;
let failures = 0;
for (const candidate of [0, 1]) {
    for (const [caseId, expected] of [[0, 1], [1, 2], [2, 1], [3, 0], [4, 1], [6, 1]]) {
        const actual = probe_case(candidate, caseId);
        console.log(`candidate=${candidate} case=${caseId} expected=${expected} actual=${actual}`);
        if (actual !== expected) failures++;
    }
    console.log(`candidate=${candidate} ambiguous distinct=${probe_ambiguous_distinct(candidate)}`);
    assert.equal(probe_ambiguous_distinct(candidate), 2);
}
assert.equal(probe_case(0, 5), 2);
assert.throws(
    () => new WebAssembly.Instance(module_, {}).exports.probe_case(1, 5),
    WebAssembly.RuntimeError,
);
for (const char of ['a', 'λ', '🦀']) {
    assert.equal(probe_runtime_literal(char.codePointAt(0)), 3);
}
console.log('Omnitool empty alternatives: confirmed trap in a separate instance.');
console.log(`Exported smoke completed. Semantic count failures=${failures}. Zero imports. Wasm bytes=${bytes.length}. Node=${process.version}.`);
process.exitCode = failures ? 1 : 0;
