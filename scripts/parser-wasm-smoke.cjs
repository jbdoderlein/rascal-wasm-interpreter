'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { performance } = require('node:perf_hooks');

const file = process.argv[2] || path.join(
    __dirname, '../target/wasm32-unknown-unknown/release/examples/parser_probe.wasm',
);
const bytes = fs.readFileSync(file);
const start = performance.now();
const module_ = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(module_).sort((a,b)=>a.name.localeCompare(b.name)), [{module:'host',name:'interrupt_requested',kind:'function'},{module:'host',name:'monotonic_time_ms',kind:'function'},{module:'host',name:'random_bytes',kind:'function'},{module:'host',name:'read_resource',kind:'function'},{module:'host',name:'wall_time_ms',kind:'function'}]);
const probes = new WebAssembly.Instance(module_, {host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
const cases = [
    ['probe_left_recursion', 1],
    ['probe_ambiguity', 1],
    ['probe_empty_alternatives', 1],
    ['probe_binary_nullable_cycle', 1],
    ['probe_invalid_offset', 1],
    ['probe_grammar_source', 1],
    ['probe_restriction_context', 1],
];
let checks = 0;
for (const [name, expected] of cases) {
    assert.equal(typeof probes[name], 'function', `Missing export: ${name}`);
    assert.equal(probes[name](), expected, name);
    checks++;
}
assert.equal(typeof probes.probe_runtime_literal, 'function');
for (const character of ['a', 'λ', '🦀', '\0', '\u{10ffff}']) {
    const codepoint = character.codePointAt(0);
    assert.equal(probes.probe_runtime_literal(codepoint), 7, `Unicode scalar: ${codepoint}`);
    assert.equal(probes.probe_source_runtime_literal(codepoint), 1, `Source grammar scalar: ${codepoint}`);
    checks += 2;
}
for (const codepoint of [0xd800, 0xdfff, 0x110000, 0xffffffff]) {
    assert.equal(probes.probe_runtime_literal(codepoint), 0, `Invalid scalar: ${codepoint}`);
    assert.equal(probes.probe_source_runtime_literal(codepoint), 0, `Invalid source grammar scalar: ${codepoint}`);
    checks += 2;
}
const elapsed = performance.now() - start;
console.log(`Parser Wasm: ${checks} checks passed. Imports=${WebAssembly.Module.imports(module_).length}. Wasm bytes=${bytes.length}.`);
console.log(`Node=${process.version}. Compile, instantiate, and probes=${elapsed.toFixed(3)} ms.`);
console.log('Node validation does not establish browser behavior.');
