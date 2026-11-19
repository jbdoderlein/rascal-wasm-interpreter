'use strict';
// Test browser storage capabilities without adding an interpreter IO interface.
const {spawn} = require('node:child_process');
const path = require('node:path');
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {chromium} = require('playwright');
(async () => {
  const root = path.resolve(__dirname,'../..');
  const server = spawn('python3',[path.join(root,'scripts/serve-repl.py'),'--port','0']);
  server.stderr.resume();
  let browser;
  try {
    const base = await new Promise((resolve,reject) => {
      let log = '';
      server.stdout.on('data',chunk => {log += chunk;const match=log.match(/http:\/\/127\.0\.0\.1:\d+/);if(match)resolve(match[0]);});
      server.on('error',reject);
      server.on('exit',code=>reject(new Error(`Server exited: ${code}`)));
    });
    browser = await chromium.launch({headless:true,executablePath:'/usr/bin/chromium',args:['--no-sandbox']});
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto(base);
    const result = await page.evaluate(async () => {
      const code = `
        self.onmessage = async () => {
          let root;
          let access;
          let created = false;
          try {
            root = await navigator.storage.getDirectory();
            const dir = await root.getDirectoryHandle('rascal-location-probe',{create:true});
            created = true;
            const file = await dir.getFileHandle('probe.txt',{create:true});
            access = await file.createSyncAccessHandle();
            const bytes = new TextEncoder().encode('Rascal browser file: λ');
            const written = access.write(bytes,{at:0});
            access.flush();
            const read = new Uint8Array(access.getSize());
            const count = access.read(read,{at:0});
            access.close();
            access = null;
            const reopened = await (await file.getFile()).text();
            await root.removeEntry('rascal-location-probe',{recursive:true});
            created = false;
            self.postMessage({secure:isSecureContext,isolated:crossOriginIsolated,written,count,text:new TextDecoder().decode(read),reopened,removed:true});
          } catch(error) {
            if(access)access.close();
            if(root && created)await root.removeEntry('rascal-location-probe',{recursive:true});
            self.postMessage({error:String(error)});
          }
        };
      `;
      const url = URL.createObjectURL(new Blob([code],{type:'text/javascript'}));
      const worker = new Worker(url);
      try {
        return await new Promise((resolve,reject) => {
          const timer=setTimeout(()=>reject(new Error('Storage probe timed out.')),20000);
          worker.onmessage = event => {clearTimeout(timer);resolve(event.data);};
          worker.onerror = event => {clearTimeout(timer);reject(new Error(event.message));};
          worker.postMessage(null);
        });
      } finally {worker.terminate();URL.revokeObjectURL(url);}
    });
    assert.equal(result.error,undefined,JSON.stringify(result));
    assert.equal(result.secure,true);
    assert.equal(result.isolated,true);
    assert.equal(result.text,'Rascal browser file: λ');
    assert.equal(result.reopened,result.text);
    assert.equal(result.written,result.count);
    assert.equal(result.removed,true);
    const report={browser:browser.version(),context:'Fresh isolated browser context. Probe file removed.',...result};
    fs.writeFileSync(path.join(__dirname,'browser-storage-results.json'),JSON.stringify(report,null,2)+'\n');
    console.log(JSON.stringify(report,null,2));
    await context.close();
  } finally {
    if(browser)await browser.close();
    server.kill();
  }
})().catch(error=>{console.error(error);process.exitCode=1;});
