import {ProjectModules,failure} from './module-loader.js';
import { createResourceReader } from './resource-host.js';
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let runtime;
let initializing = false;
let project;
let active;
let flag;
let sourceBlocked=false;

function exchange(name, request) {
  const input = encoder.encode(JSON.stringify(request));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime[name]();
  const output = new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length).slice();
  return JSON.parse(decoder.decode(output));
}

function fatal(error) {
  runtime = null;
  self.postMessage({ type: 'fatal', message: error instanceof Error ? error.message : String(error) });
}

self.onmessage = ({data}) => {
  if (data.type==='interrupt') {if (active?.id===data.id) active.controller.abort();return;}
  if (data.type==='initialize' && !initializing) {initializing=true;initialize(data).catch(fatal);return;}
  if (!runtime) return;
  if (active) {fatal(new Error('A worker operation is already active.'));return;}
  if (data.type!=='evaluate' && data.type!=='content') {fatal(new Error('The worker operation is invalid.'));return;}
  const operation=active={id:data.id,controller:new AbortController()};
  (async()=>{
    let result;
    if (data.type==='evaluate' && project) {
      try {result=await project.evaluate(data.request,operation.controller.signal);}
      catch(error) {
        if (error instanceof WebAssembly.RuntimeError || (!error.kind && !operation.controller.signal.aborted && Atomics.load(flag,0)===0)) throw error;
        const interrupted=operation.controller.signal.aborted || Atomics.load(flag,0)!==0;
        result={...failure({kind:interrupted?'Interrupted':error.kind||'ModuleFetch',message:interrupted?'Module loading was interrupted.':error.message,
          location:error.location||{source:data.request.source,offset:0,length:0,begin:{line:1,column:0},end:{line:1,column:0}}}),module:null};
      }
      sourceBlocked=project.preparationFailed;
    } else if (data.type==='content' && sourceBlocked && data.request.op==='request') {
      result={response:null,output:'',diagnostic:{kind:'PreviewPaused',message:'The module source load failed. Correct the source and evaluate again.',location:{source:'content:///source-loader',offset:0,length:0,begin:{line:1,column:0},end:{line:1,column:0}}}};
    } else result=exchange(data.type==='evaluate'?'repl_evaluate':'content_request',data.request);
    self.postMessage({type:'result',id:data.id,result});
  })().catch(fatal).finally(()=>{if(active===operation)active=null;});
};

async function loadPreparedModules(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Prepared module load failed: HTTP ${response.status}.`);
  const bytes = new Uint8Array(await response.arrayBuffer());
  const pointer = runtime.repl_input_resize(bytes.length);
  new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
  const length = runtime.module_load_prepared();
  const { error } = JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length).slice()));
  if (error) throw new Error(error);
}

async function initialize({ interruptBuffer, wasmURL, preparedModules, entryModule, moduleRoots = [], projectRoots = {} }) {
  if (!(interruptBuffer instanceof SharedArrayBuffer) || interruptBuffer.byteLength !== 4) {
    throw new Error('Initialization requires a shared interrupt buffer of 4 bytes.');
  }
  flag = new Int32Array(interruptBuffer);
  const response = await fetch(wasmURL);
  if (!response.ok) throw new Error(`Wasm load failed: HTTP ${response.status}.`);
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {
    host: { wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => Atomics.load(flag, 0),
      read_resource: createResourceReader({ exports: () => runtime, flag, roots: projectRoots, post: data => self.postMessage(data) }) },
  });
  runtime = instance.exports;
  if (!(runtime.memory instanceof WebAssembly.Memory)) throw new Error('The Wasm memory export is missing.');
  const loadsModules = entryModule || moduleRoots.length;
  for (const name of ['repl_input_resize', 'repl_output_ptr', 'repl_evaluate', 'content_request', 'resource_result_resize',
    ...(loadsModules ? ['module_prepare'] : []), ...(preparedModules ? ['module_load_prepared'] : [])]) {
    if (typeof runtime[name] !== 'function') throw new Error(`The Wasm export ${name} is missing.`);
  }
  if (preparedModules) await loadPreparedModules(preparedModules);
  if (loadsModules) project=new ProjectModules({entryModule,roots:moduleRoots,exchange,interrupted:()=>Atomics.load(flag,0)!==0});
  const capabilities = exchange('content_request', { op: 'capabilities' });
  if (typeof capabilities.interactiveContent !== 'boolean') throw new Error('The runtime capabilities are invalid.');
  self.postMessage({ type: 'ready', capabilities });
}
