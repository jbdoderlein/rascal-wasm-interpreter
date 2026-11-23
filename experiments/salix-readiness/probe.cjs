const fs=require('fs');
const path=require('path');
const module_=new WebAssembly.Module(fs.readFileSync(path.join(__dirname,'../../web/rascal_wasm_interpreter.wasm')));
const runtime=new WebAssembly.Instance(module_,{host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
function run(code,module) {
 const bytes=new TextEncoder().encode(JSON.stringify({source:'assessment:///salix',code,module}));
 const ptr=runtime.repl_input_resize(bytes.length);new Uint8Array(runtime.memory.buffer,ptr,bytes.length).set(bytes);
 const length=runtime.repl_evaluate();return JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
const cases=[
 ['cross-module import',['import salix::App;']],
 ['generic alias',['alias Subs[&T] = list[int](&T);']],
 ['keyword constructor',['data ProbeNode = hnode(str tagName="",list[ProbeNode] kids=[]);']],
 ['varargs',['void button(value vals...) {return;}']],
 ['guarded function',['str parse(str v) = v when v != "";']],
 ['overloads',['int render(int x)=x;','int render(int x,int y)=x+y;']],
 ['reification',['#int;']],
 ['visit',['visit ([1,2]) {case int n => n+1};']],
 ['map generator',['[k | str k <- ("a":1)];']],
 ['accumulating loop',['{list[int] edits = for(int i <- [1,2]) append i; edits;}']],
 ['function map key',['int f(int x)=x;','map[value,int] handles=(f:1);','handles[f];']],
 ['positional matching',['data ProbeMsg=inc()|dec();','inc() := inc();']],
 ['retained closure',['int (int) capture(int n)=int(int x){return n+x;};','int(int) callback=capture(2);','callback(3);']],
 ['map and tuple update',['{tuple[int id,map[int,str] from] state=<0,()>;state.id+=1;state.from[state.id]="msg";state.from[1];}']],
];
const results=[];
for (const [name,commands]of cases){runtime.repl_reset();let result,stoppedAt;for(const code of commands){result=run(code);stoppedAt=code;if(result.diagnostic)break;}results.push({name,status:result.diagnostic?result.diagnostic.kind:'passed',value:result.value,stoppedAt,diagnostic:result.diagnostic});}
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify(results,null,2));
for(const r of results)console.log(r.name+': '+r.status+(r.value?' = '+r.value:''));
