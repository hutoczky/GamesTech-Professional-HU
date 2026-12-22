import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {randomBytes} from 'node:crypto';
import {Miniflare} from 'miniflare';
import {chromium} from 'playwright';
import {deriveCredential,normalizeRecoveryCode} from './client.mjs';
const origin='https://hutoczky.github.io',api='https://auth-candidate.invalid';
const pepper=randomBytes(32).toString('hex');
const mf=new Miniflare({modules:true,scriptPath:'auth-service/worker.mjs',compatibilityDate:'2026-01-01',d1Databases:['AUTH_DB'],bindings:{AUTH_PEPPER:pepper}});
let chromiumBrowser; const issuedTokens=[];
try {
 const db=await mf.getD1Database('AUTH_DB');
 const sql=await readFile('auth-service/schema.sql','utf8');
 for(const stmt of sql.split(';').map(s=>s.trim()).filter(Boolean))await db.prepare(stmt).run();
 chromiumBrowser=await chromium.launch({headless:true});
 const context=async ip=>{
  const c=await chromiumBrowser.newContext();
  await c.route(origin+'/**',async route=>{
   const name=new URL(route.request().url()).pathname.split('/').pop();
   const allowed=['candidate.html','candidate-ui.mjs','client.mjs','config.js'];
   if(!allowed.includes(name))return route.abort();
   await route.fulfill({status:200,contentType:name.endsWith('.html')?'text/html':'text/javascript',body:name==='config.js'?"Object.defineProperty(window,'GT_HU_CENTRAL_AUTH_ENDPOINT',{value:'https://auth-candidate.invalid/',writable:false,configurable:false});":await readFile('auth-service/'+name,'utf8')});
  });
  await c.route(api+'/**',async route=>{
   const req=route.request(),headers={...req.headers(),'CF-Connecting-IP':ip};
   const result=await mf.dispatchFetch(req.url(),{method:req.method(),headers,body:req.postDataBuffer()||undefined});
   const payload=Buffer.from(await result.arrayBuffer()); if(req.url().endsWith('/v1/login')&&result.status===200)issuedTokens.push(JSON.parse(payload.toString()).sessionToken); await route.fulfill({status:result.status,headers:Object.fromEntries(result.headers),body:payload});
  });
  const page=await c.newPage();await page.goto(origin+'/auth-service/candidate.html');await page.locator('#login').waitFor({state:'visible'});return {c,page};
 };
 const a=await context('192.0.2.1'); const p=a.page;
 const oldPassword='candidate-only-old-password',newPassword='candidate-only-new-password';
 await p.locator('#show-register').click();await p.locator('#register-form [name=displayName]').fill('Candidate Test');
 await p.locator('#register-form [name=password]').fill(oldPassword);await p.locator('#register-form [name=consent]').check();await p.locator('#register-form button').click();
 await p.locator('#save').waitFor({state:'visible'});
 const id=await p.locator('#save-id').innerText();const code=await p.locator('#save-code').innerText();
 assert.match(id,/^[a-f0-9]{32}$/);assert.match(normalizeRecoveryCode(code),/^[a-f0-9]{64}$/);assert.equal(await p.locator('#activate').isEnabled(),false);
 assert.equal((await db.prepare('SELECT count(*) n FROM accounts').first()).n,0);
 await p.locator('#save-confirm').check();await p.locator('#activate').click();
 await p.getByText('Központi fiók létrejött. Jelentkezz be.',{exact:true}).waitFor();
 const login=async(page,password)=>{await page.locator('#show-login').click();await page.locator('#login-form [name=id]').fill(id);await page.locator('#login-form [name=password]').fill(password);await page.locator('#login-form button').click();await page.locator('#account').waitFor({state:'visible'});};
 await login(p,oldPassword);
 const b=await context('192.0.2.2'); await login(b.page,oldPassword);
 const c=await context('192.0.2.3'); const fresh=c.page;
 assert.equal(await fresh.evaluate(()=>localStorage.length+sessionStorage.length),0);
 await fresh.locator('#show-recover').click();const form=fresh.locator('#recover-form');
 async function recover(k){await form.locator('[name=id]').fill(id);await form.locator('[name=code]').fill(k);await form.locator('[name=password]').fill(newPassword);await form.locator('[name=confirm]').fill(newPassword);await form.locator('button').click();}
 await recover('0'.repeat(64));await fresh.getByText('A művelet nem hajtható végre.',{exact:false}).waitFor();
 await recover(code);await fresh.getByText('Új jelszó beállítva.',{exact:false}).waitFor();await login(fresh,newPassword);
 assert.equal(await fresh.locator('#recovery-status').innerText(),'Nincs aktív kód – hozz létre újat.');
 const request=async(op,data,token,ip='192.0.2.4',o=origin)=>{
  const response=await mf.dispatchFetch(api+'/v1/'+op,{method:'POST',headers:{Origin:o,'Content-Type':'application/json','CF-Connecting-IP':ip,...(token?{Authorization:'Bearer '+token}:{})},body:JSON.stringify(data)});return {status:response.status,body:await response.json()};
 };
 const stored=await db.prepare('SELECT * FROM accounts WHERE id=?').bind(id).first();
 assert.equal(stored.recovery_mac,null);assert.notEqual(stored.password_mac,await deriveCredential(id,newPassword));assert.equal(stored.generation,2);
 const revoked=(await db.prepare('SELECT count(*) n FROM sessions s JOIN accounts a ON a.id=s.account_id AND a.generation<>s.generation').first()).n;assert.ok(revoked>=2);
 for(const t of issuedTokens.slice(0,2)){assert.equal((await request('session',{},t)).status,401);}
 const prev=await request('login',{id,credential:await deriveCredential(id,oldPassword)});assert.equal(prev.status,401);
 const replay=await request('recover',{id,recoveryCode:normalizeRecoveryCode(code),newCredential:await deriveCredential(id,oldPassword)});assert.equal(replay.status,401);assert.deepEqual(replay.body,prev.body);
 const missing=await request('recover',{id:'1'.repeat(32),recoveryCode:normalizeRecoveryCode(code),newCredential:await deriveCredential(id,oldPassword)});assert.deepEqual(missing,replay);
 const cors=await request('login',{id,credential:await deriveCredential(id,newPassword)},null,'192.0.2.4','https://evil.invalid');assert.equal(cors.status,403);
 await fresh.locator('#rotate-form [name=password]').fill(newPassword);await fresh.locator('#rotate-form button').click();await fresh.locator('#save').waitFor({state:'visible'});const newCode=normalizeRecoveryCode(await fresh.locator('#save-code').innerText());await fresh.locator('#save-confirm').check();await fresh.locator('#activate').click();await fresh.getByText('Az új kód aktív.',{exact:false}).waitFor();
 const credential=await deriveCredential(id,oldPassword);
 const concurrent=await Promise.all([request('recover',{id,recoveryCode:newCode,newCredential:credential},null,'192.0.2.5'),request('recover',{id,recoveryCode:newCode,newCredential:credential},null,'192.0.2.6')]);assert.deepEqual(concurrent.map(x=>x.status).sort(),[200,401]);
 const invalidId='2'.repeat(32);let limited;
 for(let i=0;i<11;i++)limited=await request('login',{id:invalidId,credential:'0'.repeat(64)},null,'192.0.2.7');
 assert.equal(limited.status,429);

// Integration with the actual HU web page, not just standalone auth fixture.
// Test config injected only by this isolated browser harness; repo config remains null.
const sitePath='/GamesTech-Professional-HU/';
const expectedReleaseUrl=JSON.parse(await readFile('latest.json','utf8')).url;
async function siteContext(ip,enabled=true){
 const cx=await chromiumBrowser.newContext({viewport:{width:1280,height:800}});
 await cx.addInitScript(()=>{window.__downloads=[];window.open=(url)=>{if(url==='about:blank')return {opener:window,location:{replace:(dest)=>window.__downloads.push(dest)},close:()=>{}};window.__downloads.push(String(url));return null;};});
 await cx.route('**/*',async route=>{
  const req=route.request(),u=new URL(req.url());
  if(u.origin===api){const result=await mf.dispatchFetch(req.url(),{method:req.method(),headers:{...req.headers(),'CF-Connecting-IP':ip},body:req.postDataBuffer()||undefined});return route.fulfill({status:result.status,headers:Object.fromEntries(result.headers),body:Buffer.from(await result.arrayBuffer())});}
  if(u.origin!==origin||!u.pathname.startsWith(sitePath))return route.abort();
  let path=u.pathname.slice(sitePath.length)||'index.html';
  if(path.includes('..'))return route.abort();
  const ext=path.split('.').pop(),types={html:'text/html',js:'text/javascript',mjs:'text/javascript',css:'text/css',json:'application/json',svg:'image/svg+xml',webp:'image/webp',png:'image/png',jpg:'image/jpeg'};
  try{
   const body=path==='auth-service/config.js'&&enabled?"Object.defineProperty(window,'GT_HU_CENTRAL_AUTH_ENDPOINT',{value:'https://auth-candidate.invalid/',writable:false,configurable:false});":await readFile(path);
   return route.fulfill({status:200,contentType:types[ext]||'application/octet-stream',body});
  }catch{return route.fulfill({status:404,body:''});}
 });
 const p=await cx.newPage();await p.goto(origin+sitePath,{waitUntil:'domcontentloaded'});
 return {cx,p};
}
const gate=async p=>{await p.locator('[data-action="games"]').first().click();await p.locator('#modal .protected-link').first().click();};
const count=p=>p.evaluate(()=>window.__downloads.length);
const disabled=await siteContext('192.0.2.10',false);
await gate(disabled.p);await disabled.p.locator('[data-auth-choice="register"]').waitFor();assert.equal(await disabled.p.locator('[data-auth-choice="central"]').count(),0);assert.equal(await count(disabled.p),0);
await disabled.cx.close();
const first=await siteContext('192.0.2.11'), fp=first.p;
await gate(fp);await fp.locator('[data-auth-choice="central"]').click();
const ff=fp.frameLocator('#central-auth-frame');
await ff.locator('#show-register').click();
await ff.locator('#register-form [name=displayName]').fill('Integrated synthetic');
await ff.locator('#register-form [name=password]').fill(oldPassword);
await ff.locator('#register-form [name=consent]').check();await ff.locator('#register-form button').click();
await ff.locator('#save').waitFor({state:'visible'});const integratedId=await ff.locator('#save-id').innerText();const integratedCode=await ff.locator('#save-code').innerText();assert.match(integratedId,/^[a-f0-9]{32}$/);assert.match(normalizeRecoveryCode(integratedCode),/^[a-f0-9]{64}$/);await ff.locator('#save-confirm').check();await ff.locator('#activate').click();
await ff.getByText('Központi fiók létrejött. Jelentkezz be.',{exact:true}).waitFor();
await ff.locator('#login-form [name=password]').fill(oldPassword);await ff.locator('#login-form button').click();await fp.locator('.top-join.account-active').waitFor();
assert.equal(await count(fp),0);await fp.locator('.continue-protected').click();
await fp.waitForFunction(()=>window.__downloads.length===1);
assert.equal(await fp.evaluate(()=>window.__downloads[0]),expectedReleaseUrl);
assert.equal(await fp.evaluate(()=>localStorage.getItem('gamestech_member_v2')),null);
const second=await siteContext('192.0.2.12'),sp=second.p;
await gate(sp);await sp.locator('[data-auth-choice="central-reset"]').click();const sf=sp.frameLocator('#central-auth-frame');
await sf.locator('#recover').waitFor({state:'visible'});await sf.locator('#recover-form [name=id]').fill(integratedId);await sf.locator('#recover-form [name=code]').fill(integratedCode);
await sf.locator('#recover-form [name=password]').fill(newPassword);await sf.locator('#recover-form [name=confirm]').fill(newPassword);await sf.locator('#recover-form button').click();
await sf.getByText('Új jelszó beállítva.',{exact:false}).waitFor();
assert.equal(await count(sp),0);assert.equal(await sp.locator('.top-join.account-active').count(),0);
await sf.locator('#login-form [name=password]').fill(newPassword);await sf.locator('#login-form button').click();await sp.locator('.top-join.account-active').waitFor();
await sp.locator('.continue-protected').click();await sp.waitForFunction(()=>window.__downloads.length===1);
assert.equal(await sp.evaluate(()=>window.__downloads[0]),expectedReleaseUrl);
await gate(fp);await fp.locator('[data-auth-choice="login"]').waitFor();assert.equal(await count(fp),1,'revoked prior session must not open another download');
assert.equal(await fp.locator('.top-join.account-active').count(),0);

const legacy=await siteContext('192.0.2.13'),lp=legacy.p;await gate(lp);
await lp.locator('[data-auth-choice="register"]').click();
await lp.locator('#reg-name').fill('Legacy Test');await lp.locator('#reg-email').fill('legacy@example.invalid');await lp.locator('#reg-password').fill(oldPassword);await lp.locator('#registration-form [name=consent]').check();await lp.locator('button[form=registration-form]').click();
await lp.waitForFunction(()=>window.__downloads.length===1);
const legacyBefore=await lp.evaluate(()=>localStorage.getItem('gamestech_member_v2'));assert.ok(legacyBefore);
await lp.locator('.top-join').click();await lp.locator('[data-auth-choice="central"]').click();await lp.frameLocator('#central-auth-frame').locator('#login').waitFor({state:'visible'});
await lp.locator('.back-auth').click();await lp.locator('[data-auth-choice="recovery-key"]').waitFor();assert.equal(await lp.evaluate(()=>localStorage.getItem('gamestech_member_v2')),legacyBefore);
await legacy.cx.close();

await first.cx.close();await second.cx.close();
console.log('PASS: real HU site integration, disabled config, no anonymous download, explicit central enrollment, clean-browser reset then login, current exact R16.10.2 Dune-compatible pointer, revoked session denied.');

 console.log('PASS: independent real Chromium contexts, D1 emulation, saved identifier+code, no local data, clean-device login and reset, old key/password rejected, atomic replay race, session generation revoked, hashes only, CORS and rate-limit.');
}finally{await chromiumBrowser?.close();await mf.dispose();}
