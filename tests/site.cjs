'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const {chromium, firefox} = require('playwright');

(async () => {
  const root = path.resolve(__dirname, '..');
  const dist = path.join(root, 'dist/site');
  const prefix = '/rascal-wasm-interpreter/';
  let workerVersion = 1, browser;
  const server = http.createServer((request, response) => {
    response.setHeader('Access-Control-Allow-Origin', '*');
    const name = decodeURIComponent(new URL(request.url, 'http://localhost').pathname);
    if (!name.startsWith(prefix)) { response.writeHead(404).end(); return; }
    const file = path.resolve(dist, name.slice(prefix.length) + (name.endsWith('/') ? 'index.html' : ''));
    if (!file.startsWith(dist + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) { response.writeHead(404).end(); return; }
    const types = {'.html':'text/html', '.js':'text/javascript', '.css':'text/css', '.json':'application/json', '.wasm':'application/wasm'};
    response.setHeader('Content-Type', types[path.extname(file)] || 'text/plain');
    if (name.endsWith('/isolation-worker.js')) response.end(fs.readFileSync(file, 'utf8') + `\n// Test revision ${workerVersion}\n`);
    else response.end(fs.readFileSync(file));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    browser = process.argv.includes('--firefox') ? await firefox.launch({headless:true})
      : await chromium.launch({headless:true,args:['--no-sandbox'],...(process.env.CHROMIUM_PATH ? {executablePath:process.env.CHROMIUM_PATH} : {})});
    const page = await browser.newPage({viewport:{width:1360,height:1024}});
    const errors = [], requests = []; let navigations = 0;
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => requests.push(request.url()));
    page.on('framenavigated', frame => { if (frame === page.mainFrame()) navigations++; });
    const base = `http://127.0.0.1:${server.address().port}${prefix}`;
    const ready = () => page.waitForFunction(() => document.getElementById('status')?.textContent === 'Ready', null, {timeout:60000});
    const submit = async code => {
      await page.locator('#command').fill(code);
      await page.locator('#command').press('Enter');
      await ready();
      return {value:await page.locator('.entry').last().locator('.value').allTextContents(),
        diagnostic:await page.locator('.entry').last().locator('.diagnostic').allTextContents()};
    };
    await page.goto(base); await ready();
    await page.locator('.logo-loader').waitFor({state:'detached'});
    assert.equal(navigations,2);
    assert.equal(await page.evaluate(() => crossOriginIsolated),true);
    assert.equal(requests.some(url => url.includes('/examples/') || url.includes('/assets/salix/')),false);
    assert.deepEqual(await submit('[n*n | n <- [1..6]];'), {value:['[1,4,9,16,25]'],diagnostic:[]});
    await page.locator('[data-code]').filter({hasText:'Closures'}).click();
    await page.locator('#command').press('Enter'); await ready();
    assert.equal(await page.locator('.value').last().textContent(),'42');
    await submit('int kept=42;');
    await page.locator('#command').fill('while(true){;}');
    await page.locator('#command').press('Enter');
    await page.waitForFunction(() => document.getElementById('status').textContent==='Running');
    await page.locator('#command').press('Control+c'); await ready();
    assert.match(await page.locator('.diagnostic').last().textContent(),/Interrupted/);
    assert.deepEqual(await submit('kept;'),{value:['42'],diagnostic:[]});
    await page.locator('#command').press('ArrowUp');
    assert.equal(await page.locator('#command').inputValue(),'kept;');
    await page.locator('#command').fill('int increment(int n) {');
    await page.locator('#command').press('Enter'); await ready();
    assert.equal(await page.locator('#command').inputValue(),'int increment(int n) {\n');
    await submit('int increment(int n) { return n+1; }');
    assert.deepEqual(await submit('increment(41);'),{value:['42'],diagnostic:[]});
    await submit('int marker=73;');
    workerVersion++;
    await page.evaluate(async () => {
      const registration = await navigator.serviceWorker.getRegistration();
      await new Promise(async (resolve,reject) => {
        const timer=setTimeout(()=>reject(Error('Worker update timed out.')),15000);
        navigator.serviceWorker.addEventListener('controllerchange',()=>{clearTimeout(timer);resolve();},{once:true});
        try { await registration.update(); } catch(error) { clearTimeout(timer);reject(error); }
      });
    });
    assert.equal(navigations,2);
    assert.deepEqual(await submit('marker;'),{value:['73'],diagnostic:[]});
    fs.mkdirSync(path.join(root,'tests/artifacts'),{recursive:true});
    await page.screenshot({path:path.join(root,'tests/artifacts/site-home.png'),fullPage:true});
    await page.setViewportSize({width:390,height:844});
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
    await page.screenshot({path:path.join(root,'tests/artifacts/site-mobile.png'),fullPage:true});
    await page.setViewportSize({width:1360,height:1024});
    await page.locator('#reset').click(); await ready();
    assert.match((await submit('kept;')).diagnostic.join(),/UndeclaredVariable/);
    await page.locator('.menu summary').click();
    await page.getByRole('link',{name:'SpaceTime DSLs',exact:true}).click();
    await page.waitForFunction(()=>window.applications?.has('QL'),null,{timeout:180000});
    const frame = page.frameLocator('#panel-ql iframe');
    await frame.locator('input[type=checkbox]').first().check();
    await page.waitForTimeout(300);
    await frame.locator('#cyto_trace').evaluate(node=>new Promise((resolve,reject)=>{
      const deadline=performance.now()+30000;
      function poll() {
        if(node._cyreg?.cy.nodes().filter(n=>!n.hasClass('box')).length>=2) return resolve();
        if(performance.now()>deadline) return reject(Error('The QL answer did not update its trace.'));
        requestAnimationFrame(poll);
      }
      poll();
    }));
    assert.equal(await page.locator('[role=alert]').count(),0);
    await page.screenshot({path:path.join(root,'tests/artifacts/site-gallery.png'),fullPage:true});
    await page.getByRole('link',{name:'← Home',exact:true}).click(); await ready();
    assert.equal(new URL(page.url()).pathname,prefix);
    const repeatNavigations=navigations;
    await page.reload(); await ready();
    assert.equal(navigations,repeatNavigations+1);
    assert.deepEqual(await submit('1+2;'),{value:['3'],diagnostic:[]});
    const direct = await browser.newPage();
    direct.on('pageerror',error=>errors.push(error.message));
    await direct.goto(base+'examples/spacetime/#kata');
    await direct.waitForFunction(()=>window.applications?.has('Kata'),null,{timeout:180000});
    assert.equal(await direct.evaluate(()=>crossOriginIsolated),true);
    assert.deepEqual(await direct.evaluate(()=>[...applications.keys()]),['Kata']);
    assert.equal(await direct.locator('[role=alert]').count(),0);
    const doctor = await browser.newPage();
    doctor.on('pageerror',error=>errors.push(error.message));
    await doctor.goto(base+'examples/drambiguity/');
    await doctor.locator('iframe').first().contentFrame().getByText('Diagnosis',{exact:true}).waitFor({timeout:180000});
    assert.equal(await doctor.evaluate(()=>crossOriginIsolated),true);
    assert.equal(await doctor.locator('[role=alert]').count(),0);
    await doctor.getByRole('link',{name:'← Home',exact:true}).click();
    await doctor.waitForURL(url=>new URL(url).pathname===prefix);
    assert.deepEqual(errors,[]);
    console.log('Runtime Pages: first/repeat visits, REPL, interruption, reset, worker update, mobile layout, QL event, direct gallery entry, and Dr Ambiguity pass.');
  } finally { await browser?.close(); await new Promise(resolve=>server.close(resolve)); }
})().catch(error=>{console.error(error);process.exitCode=1;});
