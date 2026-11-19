'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),http=require('node:http'),crypto=require('node:crypto');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
const read=file=>fs.readFileSync(path.join(__dirname,file),'utf8');
const nonce=crypto.randomUUID().replaceAll('-','');
const script=code=>`<script nonce="${nonce}">${code.replace(/<\/script/gi,'<\\/script')}</script>`;
const csp=`default-src 'none'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; connect-src 'none'; img-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'`;
const html=fs.readFileSync(path.join(__dirname,'reference-boot-html.html'),'utf8');
const initial=JSON.parse(fs.readFileSync(path.join(__dirname,'reference-init-json.json'),'utf8'));
const frame=`<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="${csp}"><style nonce="${nonce}">${read('assets/spacetime.css')}</style>${script(read('assets/cytoscape-3.23.0.umd.js'))}${script(read('assets/layout.js'))}</head><body>${script(read('prototype.js')+`\nprototypeBootstrap(${JSON.stringify(html)},${JSON.stringify(initial)},${JSON.stringify(nonce)});`)}</body></html>`;
const parent=`<!doctype html><meta charset="utf-8"><title>SpaceTime frame capability probe</title><style>body{margin:0}iframe{display:block;width:100%;height:800px;border:0}</style><body>${script(`window.received=[];window.frameReady=new Promise(resolve=>{window.addEventListener('message',function connect(event){if(event.source!==frame.contentWindow||event.data?.type!=='prototype-ready'||event.data.nonce!==${JSON.stringify(nonce)})return;window.removeEventListener('message',connect);const channel=new MessageChannel();window.channel=channel.port1;channel.port1.onmessage=({data})=>{if(data.type==='connected')resolve();else if(data.type==='event')received.push(data.payload);};frame.contentWindow.postMessage({nonce:${JSON.stringify(nonce)}},'*',[channel.port2]);});});const frame=document.createElement('iframe');frame.sandbox='allow-scripts';frame.srcdoc=${JSON.stringify(frame)};document.body.append(frame);` )}`;
async function main(){
 const requests=[],checks=[],errors=[];
 const timeout=setTimeout(()=>{console.error('The prototype watchdog expired.',errors);process.exit(1);},45000);
 const server=http.createServer((req,res)=>{requests.push(req.url);if(req.url!=='/'){res.writeHead(404).end();return;}res.setHeader('Content-Type','text/html; charset=utf-8');res.end(parent);});
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage({viewport:{width:1100,height:820}});page.on('pageerror',error=>errors.push(error.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForFunction(()=>window.frameReady!==undefined);await page.evaluate(()=>Promise.race([frameReady,new Promise((_,reject)=>setTimeout(()=>reject(new Error('The prototype handshake timed out.')),10000))]));
  const child=page.frames().find(frame=>frame!==page.mainFrame());
  async function check(name,fn){await fn();checks.push({name,passed:true});}
  await check('real-cytoscape-and-initial-state',async()=>{
   const value=await child.evaluate(()=>({version:cytoscape.version,nodes:probe.cy.nodes().map(n=>n.id()),classes:probe.cy.getElementById('0').classes(),canvas:document.querySelectorAll('canvas').length}));
   assert.equal(value.version,'3.23.0');assert.deepEqual(value.nodes,['0']);assert.ok(['safe','head','current'].every(c=>value.classes.includes(c)));assert.ok(value.canvas>0);
  });
  await check('opaque-frame-and-blocked-document-scripts',async()=>{
   assert.equal(await page.evaluate(()=>{try{return document.querySelector('iframe').contentWindow.document===null;}catch(error){return error.name==='SecurityError';}}),true);
   assert.deepEqual(await child.evaluate(()=>({salix:typeof window.Salix,appScript:typeof window.$cytorender_trace,inline:document.querySelectorAll('[onclick]').length})),{salix:'undefined',appScript:'undefined',inline:0});
  });
  await check('stylesheet-and-structured-inline-style',async()=>{
   const value=await child.evaluate(()=>({display:getComputedStyle(document.querySelector('.st-app')).display,width:document.querySelector('#cyto_trace').getBoundingClientRect().width,height:document.querySelector('#cyto_trace').getBoundingClientRect().height}));
   assert.equal(value.display,'flex');assert.ok(value.width>500);assert.ok(value.height>100);
  });
  await check('panel-toggle-stays-local',async()=>{
   const button=child.locator('.st-toggle').first();await button.click();assert.equal(await button.getAttribute('aria-expanded'),'false');
   assert.equal(await button.evaluate(n=>n.closest('.st-panel').classList.contains('st-collapsed')),true);
   await button.click();assert.equal(await button.getAttribute('aria-expanded'),'true');assert.deepEqual(await page.evaluate(()=>received),[]);
  });
  await check('gutter-drag-and-reset-stay-local',async()=>{
   const gutter=child.locator('[data-st-gutter="col"]').first();const box=await gutter.boundingBox();
   const before=await gutter.evaluate(n=>n.previousElementSibling.getBoundingClientRect().width);
   await page.mouse.move(box.x+box.width/2,box.y+20);await page.mouse.down();await page.mouse.move(box.x+80,box.y+20,{steps:8});await page.mouse.up();
   const after=await gutter.evaluate(n=>n.previousElementSibling.getBoundingClientRect().width);assert.ok(after>before+30,{before,after});
   await gutter.dblclick();assert.equal(await gutter.evaluate(n=>n.previousElementSibling.style.flex),'');assert.deepEqual(await page.evaluate(()=>received),[]);
  });
  await check('real-canvas-click-uses-content-message-shape',async()=>{
   const box=await child.locator('#cyto_trace').boundingBox();const position=await child.evaluate(()=>{probe.cy.resize();probe.cy.fit();return probe.cy.getElementById('0').renderedPosition();});
   await page.mouse.click(box.x+position.x,box.y+position.y);await page.waitForFunction(()=>received.length===1);
   assert.deepEqual(await page.evaluate(()=>received[0]),{id:12,maps:'',type:'string',value:'0'});
   await page.evaluate(()=>channel.postMessage({type:'ack'}));await child.waitForFunction(()=>!probe.inFlight);
  });
  await check('captured-widget-queue-and-latest-handler',async()=>{
   await page.evaluate(()=>{received.length=0;});
   await child.evaluate(()=>{probe.cy.getElementById('0').emit('click');probe.cy.getElementById('0').emit('click');probe.patchExtra([{type:'setExtra',name:'handler',extra:JSON.stringify({name:'targetValue',handle:{id:19,maps:[6]}})}]);});
   await page.waitForFunction(()=>received.length===1);assert.equal(await page.evaluate(()=>received[0].id),12);
   await page.evaluate(()=>channel.postMessage({type:'ack'}));await page.waitForFunction(()=>received.length===2);assert.equal(await page.evaluate(()=>received[1].id),12);
   await child.evaluate(()=>probe.cy.getElementById('0').emit('click'));await page.evaluate(()=>channel.postMessage({type:'ack'}));await page.waitForFunction(()=>received.length===3);
   assert.deepEqual(await page.evaluate(()=>received[2]),{id:19,maps:'6',type:'string',value:'0'});
   await page.evaluate(()=>channel.postMessage({type:'ack'}));await child.waitForFunction(()=>!probe.inFlight);
  });
  await check('real-graph-update-parents-positions-and-highlight',async()=>{
   const value=await child.evaluate(()=>{
    probe.patchExtra(Object.entries({nodes:['0','1'],graph:[['0','step','1']],nodeclasses:[['0','safe'],['1','head']],positions:[['0',0,0],['1',1,2]],labels:[['0','start'],['1','next']],boxes:[['group','states','']],parents:[['1','group']],highlight:'1'}).map(([name,extra])=>({type:'setExtra',name,extra})));
    return{nodes:probe.cy.nodes().map(n=>n.id()),edges:probe.cy.edges().map(e=>e.id()),parent:probe.cy.getElementById('1').parent().id(),position:probe.cy.getElementById('1').position(),current:probe.cy.getElementById('1').hasClass('current'),label:probe.cy.getElementById('1').data('label')};
   });
   assert.deepEqual(value.nodes.sort(),['0','1','group']);assert.deepEqual(value.edges,['e0_1']);assert.equal(value.parent,'group');assert.deepEqual(value.position,{x:80,y:120});assert.equal(value.current,true);assert.equal(value.label,'next');
  });
  await check('non-topology-edits-preserve-viewport',async()=>{
   const value=await child.evaluate(()=>{probe.cy.zoom(1.3);probe.cy.pan({x:41,y:57});probe.patchExtra([{type:'setExtra',name:'labels',extra:[['0','start'],['1','changed']]}]);return{zoom:probe.cy.zoom(),pan:probe.cy.pan()};});
   assert.equal(value.zoom,1.3);assert.deepEqual(value.pan,{x:41,y:57});
  });
  await check('box-clicks-and-repeated-patches-add-no-listeners',async()=>{
   await child.evaluate(()=>{for(let i=0;i<6;i++)probe.patchExtra([{type:'setExtra',name:'highlight',extra:'1'}]);probe.cy.getElementById('group').emit('click');});
   assert.equal(await page.evaluate(()=>received.length),3);
   await child.evaluate(()=>probe.cy.getElementById('1').emit('click'));await page.waitForFunction(()=>received.length===4);
   assert.deepEqual(await page.evaluate(()=>received[3]),{id:19,maps:'6',type:'string',value:'1'});
  });
  await page.screenshot({path:path.join(__dirname,'prototype.png'),fullPage:true});
  await check('disposal-destroys-renderer',async()=>{assert.equal(await child.evaluate(()=>{probe.dispose();return probe.cy.destroyed();}),true);});
  await check('no-external-assets-or-page-errors',async()=>{assert.deepEqual(errors,[]);assert.ok(requests.every(url=>['/','/favicon.ico'].includes(url)),JSON.stringify(requests));});
  fs.writeFileSync(path.join(__dirname,'results.json'),JSON.stringify({scope:'Isolated opaque-frame capability probe. Recorded JVM boot/init from the proposed source specimens. Graph edits are explicit test data. No Wasm application or Content callback is executed.',browser:await browser.version(),checks,requests,errors,passed:true},null,2)+'\n');
  console.log(`${checks.length} isolated SpaceTime frame checks passed.`);
 }finally{clearTimeout(timeout);if(browser)await browser.close();await new Promise(resolve=>server.close(resolve));}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
