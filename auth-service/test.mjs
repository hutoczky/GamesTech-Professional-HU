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
   const allowed=['candidate.html','candidate-ui.mjs','client.mjs'];
   if(!allowed.includes(name))return route.abort();
   await route.fulfill({status:200,contentType:name.endsWith('.html')?'text/html':'text/javascript',body:await readFile('auth-service/'+name,'utf8')});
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
 await p.locator('#register-form [name=password]').fill(oldPassword);await p.locator('#register-form button').click();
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
 console.log('PASS: independent real Chromium contexts, D1 emulation, saved identifier+code, no local data, clean-device login and reset, old key/password rejected, atomic replay race, session generation revoked, hashes only, CORS and rate-limit.');
}finally{await chromiumBrowser?.close();await mf.dispose();}
