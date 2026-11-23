'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {chromium, firefox} = require('playwright');
const directory = __dirname;
const wasm = path.resolve(process.argv[2] ?? 'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const groups = ['names','classes','alternatives'].map(prefix => ({
  prefix, cases:JSON.parse(fs.readFileSync(path.join(directory,`${prefix}-cases.json`))),
}));
const modules = ['Base','Import','Extend','Comment','String','Ordinary'].map(suffix => {
  const name = `Bootstrap${suffix}`;
  return {source:`workspace:///${name}.rsc`,code:fs.readFileSync(path.join(directory,`bootstrap-${name}.rsc`),'utf8')};
});
const bootstrap = [['Base','answer();','42'],['Base','explicitParse();','"x"'],['Base','syntax ShellLetter = letter: "x";',null],['Base','((ShellLetter) `x`) is letter;','true'],['Extend','answer();','42'],['Comment','answer();','43'],['String','getMarker();','"@bootstrapParser"'],['Ordinary','answer();','44']];
(async () => {
  const server = http.createServer((request,response) => {
    response.setHeader('Cross-Origin-Opener-Policy','same-origin');
    response.setHeader('Cross-Origin-Embedder-Policy','require-corp');
    if (request.url === '/runtime.wasm') {
      response.setHeader('Content-Type','application/wasm');
      fs.createReadStream(wasm).pipe(response);
    } else { response.setHeader('Content-Type','text/html'); response.end('<!doctype html><title>Grammar checks</title>'); }
  });
  await new Promise(resolve => server.listen(0,'127.0.0.1',resolve));
  const records = [];
  try {
    for (const [name,engine] of [['chromium',chromium],['firefox',firefox]]) {
      const browser = await engine.launch({headless:true});
      try {
        const page = await browser.newPage();
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        const result = await page.evaluate(async ({groups,modules,bootstrap}) => {
          const started = performance.now();
          let interrupt = false;
          const {instance} = await WebAssembly.instantiate(await (await fetch('/runtime.wasm')).arrayBuffer(), {
            host:{interrupt_requested:()=>Number(interrupt),read_resource:()=>3,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0]},
          });
          const runtime = instance.exports, encoder = new TextEncoder(), decoder = new TextDecoder();
          function request(payload) {
            const input = encoder.encode(JSON.stringify(payload));
            const pointer = runtime.repl_input_resize(input.length);
            new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
            const length = runtime.repl_evaluate();
            return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
          }
          const observations = [];
          for (const group of groups) {
            runtime.repl_reset();
            for (const test of group.cases) {
              const actual = request({source:`test:///repl/${test.name}`,code:test.command});
              const error = {Throw:'ParseError',ParseError:'UnsupportedSyntax'}[test.expectedError] ?? test.expectedError;
              let passed = error ? actual.diagnostic?.kind === error : !actual.diagnostic && (actual.value ?? 'void') === test.expected;
              if (test.expectedError === 'Throw') passed &&= actual.diagnostic?.location.source === 'test:///names-rejected-input' && actual.diagnostic?.location.offset === 0;
              observations.push({name:`${group.prefix}/${test.name}`,passed,...(!passed ? {actual} : {})});
            }
          }
          runtime.repl_reset();
          for (const [name,code,expected] of bootstrap) {
            const actual = request({source:'test:///bootstrap-command',code,workspace:{active:`workspace:///Bootstrap${name}.rsc`,modules}});
            observations.push({name:`bootstrap/${name}/${code}`,passed:!actual.diagnostic && actual.value===expected,...(actual.diagnostic ? {actual} : {})});
          }
          interrupt = true;
          const stopped = request({source:'test:///stop',code:'1+1;'});
          interrupt = false;
          const recovered = request({source:'test:///recovery',code:'1+1;'});
          observations.push({name:'interrupt-and-recover',passed:stopped.diagnostic?.kind==='Interrupted' && recovered.value==='2'});
          return {observations,elapsedMs:performance.now()-started,memoryBytes:runtime.memory.buffer.byteLength,isolated:crossOriginIsolated};
        },{groups,modules,bootstrap});
        records.push({browser:name,version:browser.version(),...result});
        assert.ok(result.observations.every(result=>result.passed),JSON.stringify(result.observations.filter(result=>!result.passed)));
        console.log(`${name}: ${result.observations.length} checks passed`);
      } finally { await browser.close(); }
    }
  } finally { await new Promise(resolve=>server.close(resolve)); }
  fs.writeFileSync(path.join(directory,'browser-results.json'),JSON.stringify(records,null,2)+'\n');
})().catch(error=>{console.error(error);process.exitCode=1;});
