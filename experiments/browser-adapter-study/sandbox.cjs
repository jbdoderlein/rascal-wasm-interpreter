'use strict';
// Browser capability probe only. This is not the application adapter.
const assert=require('node:assert/strict');
const http=require('node:http');
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'../..');
const {chromium}=require('playwright');
async function main() {
  const requests=[];
  const server=http.createServer((req,res)=>{
    requests.push(req.url);
    res.writeHead(200,{'Content-Type':'text/html','Cross-Origin-Opener-Policy':'same-origin','Cross-Origin-Embedder-Policy':'require-corp'});
    res.end('<!doctype html><title>Sandbox capability probe</title>');
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  let browser;
  try {
    browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
    const page=await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    const facts=await page.evaluate(async()=>{
      const isolatedBefore=crossOriginIsolated;
      const nonce=crypto.randomUUID().replaceAll('-','');
      const frame=document.createElement('iframe');
      frame.setAttribute('sandbox','allow-scripts');
      const connected=new Promise((resolve,reject)=>{
        const timeout=setTimeout(()=>reject(Error('Frame handshake timed out')),10000);
        window.addEventListener('message',function ready(event){
          if(event.source!==frame.contentWindow||event.data?.nonce!==nonce)return;
          window.removeEventListener('message',ready);
          const channel=new MessageChannel();
          channel.port1.onmessage=event=>{
            if(event.data.type==='facts'){
              clearTimeout(timeout);
              resolve({...event.data,originIsOpaque:event.data.origin==='null',messageOrigin:event.data.messageOrigin,isolatedBefore,isolatedAfter:crossOriginIsolated});
              channel.port1.close();frame.remove();
            }
          };
          frame.contentWindow.postMessage({nonce},'*',[channel.port2]);
        });
      });
      frame.srcdoc=`<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-${nonce}'; style-src 'unsafe-inline'; connect-src 'none'; img-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"></head><body>
<button id="button" onclick="window.inlineHandlerRan=true">+</button>
<script>window.untrustedScriptRan=true;<\/script>
<script nonce="${nonce}">
window.addEventListener('message',async(event)=>{
 if(event.source!==parent||event.data.nonce!==${JSON.stringify(nonce)}||event.ports.length!==1)return;
 const port=event.ports[0];
 let parentDenied=false,networkDenied=false;
 try{parent.document.body;}catch(error){parentDenied=error.name==='SecurityError';}
 try{await fetch(event.origin+'/must-not-reach-server');}catch(error){networkDenied=true;}
 document.getElementById('button').addEventListener('click',()=>{
  port.postMessage({type:'facts',trustedBootstrapRan:true,origin:self.origin,messageOrigin:event.origin,parentDenied,networkDenied,untrustedScriptRan:!!window.untrustedScriptRan,inlineHandlerRan:!!window.inlineHandlerRan});
 });
 document.getElementById('button').click();
},{once:true});
parent.postMessage({nonce:${JSON.stringify(nonce)}},'*');
<\/script></body></html>`;
      document.body.append(frame);
      return connected;
    });
    assert.equal(facts.trustedBootstrapRan,true);
    assert.equal(facts.parentDenied,true);
    assert.equal(facts.networkDenied,true);
    assert.equal(facts.untrustedScriptRan,false);
    assert.equal(facts.inlineHandlerRan,false);
    assert.equal(facts.originIsOpaque,true);
    assert.equal(facts.isolatedBefore,true);
    assert.equal(facts.isolatedAfter,true);
    assert.ok(!requests.includes('/must-not-reach-server'));
    const report={checks:9,browser:await browser.version(),facts,requests,scope:'Independent browser capability probe. No interpreter or preview integration.'};
    fs.writeFileSync(path.join(__dirname,'sandbox-results.json'),JSON.stringify(report,null,2)+'\n');
    console.log(JSON.stringify(report,null,2));
  } finally {
    if(browser)await browser.close();
    await new Promise(resolve=>server.close(resolve));
  }
}
main().catch(error=>{console.error(error);process.exitCode=1;});
