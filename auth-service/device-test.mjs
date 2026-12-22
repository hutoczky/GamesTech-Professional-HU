import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {randomBytes,generateKeyPairSync,sign} from 'node:crypto';
import {Miniflare} from 'miniflare';
import {chromium} from 'playwright';
import {deriveCredential} from './client.mjs';
const web='https://hutoczky.github.io',api='https://auth-candidate.invalid';
const pepper=randomBytes(32).toString('hex'),{privateKey,publicKey}=generateKeyPairSync('ed25519'),pub=publicKey.export({format:'der',type:'spki'}).subarray(-32).toString('hex');
const now=()=>Math.floor(Date.now()/1000),sha=randomBytes(32).toString('hex');
const release={schema:1,channel:'stable',sequence:17,version:'fixture-only-17',issued_at:now()-10,expires_at:now()+1200,published:true,auth_required:true,asset:{url:'https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/fixture/test.zip',sha256:sha,tree_sha256:'a'.repeat(64),size:100,unpacked_size:200,archive_root:'HUB',launcher_linux:'hub-linux',launcher_windows:'hub.exe'}};
const raw=Buffer.from(JSON.stringify(release)),sig=sign(null,Buffer.concat([Buffer.from('GAMESTECH-HU-UPDATE-v1\0'),raw]),privateKey);
const env={AUTH_PEPPER:pepper,AUTH_ORIGIN:api,UPDATE_PUBLIC_KEY_HEX:pub,UPDATE_SIGNED_JSON:JSON.stringify({signed:raw.toString('base64'),signature:sig.toString('base64')})};
const mf=new Miniflare({modules:true,scriptPath:'auth-service/worker.mjs',compatibilityDate:'2026-01-01',d1Databases:['AUTH_DB'],bindings:env});
let browser;
try{
 const db=await mf.getD1Database('AUTH_DB');
 for(const stmt of (await readFile('auth-service/schema.sql','utf8')).split(';').map(s=>s.trim()).filter(Boolean))await db.prepare(stmt).run();
 let ipn=1;
 const post=async(op,b,{origin,token,ip='192.0.2.1'}={})=>{
  const r=await mf.dispatchFetch(api+'/v1/'+op,{method:'POST',headers:{'Content-Type':'application/json','CF-Connecting-IP':ip,...(origin?{Origin:origin}:{}),...(token?{Authorization:'Bearer '+token}:{})},body:JSON.stringify(b)});return {status:r.status,body:await r.json()};
 };
 const cap=await mf.dispatchFetch(api+'/v1/hub/update/capabilities');
 assert.equal(cap.status,200);assert.deepEqual(await cap.json(),{schema:1,channel:'stable',protocol:'device-code-v1',scope:'hub:update:download',public_key_hex:pub,release_ready:true,sequence:17});
 const account=async(name)=>{
  const id=randomBytes(16).toString('hex'),password='fixture-private-password-'+name,credential=await deriveCredential(id,password),code=randomBytes(32).toString('hex');
  const ip='192.0.2.'+(++ipn);
  assert.equal((await post('register',{id,credential,recoveryCode:code,displayName:name},{origin:web,ip})).status,201);
  const a=await post('login',{id,credential},{origin:web,ip});assert.equal(a.status,200);return {id,password,credential,code,token:a.body.sessionToken,ip};
 };
 const a=await account('alpha'),b=await account('beta');
 const req={client_id:'gamestech-hu-native',scope:'hub:update:download',sequence:17};
 const make=async(ip='192.0.2.30')=>{let r=await post('device/code',req,{ip});assert.equal(r.status,200);assert.deepEqual(Object.keys(r.body).sort(),['device_code','expires_in','interval','user_code','verification_uri']);return r.body;};
 const poll=async(d,client=req.client_id,ip='192.0.2.31')=>post('device/token',{client_id:client,device_code:d.device_code},{ip});
 const use=async(token,sequence=17,s=sha,ip='192.0.2.32')=>post('hub/update/grant',{sequence,sha256:s},{token,ip});
 const inspect=async(d,account)=>post('device/inspect',{user_code:d.user_code},{origin:api,token:account?.token,ip:account?.ip});
 const decide=async(d,account,decision='approve')=>post('device/decision',{user_code:d.user_code,decision},{origin:api,token:account?.token,ip:account?.ip});
 assert.equal((await post('device/code',{...req,sequence:18})).status,400);
 assert.equal((await post('device/code',{...req,scope:'admin'})).status,400);
 assert.equal((await post('device/code',req,{origin:web})).status,403);
 assert.equal((await post('device/code',{...req,client_id:'wrong'})).status,400);
 const d=await make();assert.equal(d.verification_uri,api+'/device');assert.equal(d.interval,5);assert.equal(d.expires_in,300);
 assert.match(d.user_code,/^[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/);
 assert.deepEqual((await poll(d)).body,{status:'authorization_pending',access_token:null});
 assert.deepEqual((await poll(d,'wrong')).body,{status:'expired',access_token:null});
 assert.equal((await inspect(d,null)).status,401);assert.equal((await decide(d,a)).status,400);
 // Actual fresh browser worker origin, password-derived central login, explicit second consent.
 browser=await chromium.launch({headless:true});
 const c=await browser.newContext();
 await c.route(api+'/**',async route=>{
  const req=route.request(),headers={...req.headers(),'CF-Connecting-IP':'192.0.2.42'};
  const r=await mf.dispatchFetch(req.url(),{method:req.method(),headers,body:req.postDataBuffer()||undefined});
  await route.fulfill({status:r.status,headers:Object.fromEntries(r.headers),body:Buffer.from(await r.arrayBuffer())});
 });
 const p=await c.newPage();await p.goto(api+'/device#code='+d.user_code);await p.waitForURL(api+'/device');assert.equal(await p.locator('#lookup [name=code]').inputValue(),d.user_code);assert.equal(new URL(p.url()).hash,'');
 await p.locator('#login [name=id]').fill(a.id);await p.locator('#login [name=password]').fill(a.password);
 await p.locator('#login button').click();await p.locator('#code').waitFor({state:'visible'});
 await p.locator('#lookup button').click();await p.locator('#consent').waitFor({state:'visible'});
 assert.match(await p.locator('#release').innerText(),/fixture-only-17/);
 assert.equal((await inspect(d,b)).status,400);assert.equal((await decide(d,b)).status,400);
 assert.deepEqual((await poll(d)).body,{status:'authorization_pending',access_token:null});
 await p.locator('#approve').click();await p.getByText('A frissítés egyszeri letöltését jóváhagytad.',{exact:false}).waitFor();await c.close();
 // Wait actual polling interval; no clock monkey-patching for primary flow.
 await new Promise(r=>setTimeout(r,5100));
 const results=await Promise.all([poll(d),poll(d)]);
 const approved=results.filter(r=>r.body.status==='authorized');assert.equal(approved.length,1);
 const token=approved[0].body.access_token;assert.match(token,/^[a-f0-9]{64}$/);
 assert.equal((await use(token,18)).status,400);assert.equal((await use(token,17,'b'.repeat(64))).status,400);assert.equal((await use(a.token)).status,401);
 let grants=await Promise.all([use(token),use(token)]);const valid=grants.filter(r=>r.status===200);assert.equal(valid.length,1);
 assert.deepEqual(Object.keys(valid[0].body).sort(),['expires_at','sequence','sha256','url']);assert.equal(valid[0].body.url,release.asset.url);assert.equal(valid[0].body.sha256,sha);assert.equal(valid[0].body.sequence,17);assert.ok(valid[0].body.expires_at>now()&&valid[0].body.expires_at<=now()+300);
 assert.equal((await use(token)).status,401);assert.deepEqual((await poll(d)).body,{status:'expired',access_token:null});
 assert.equal((await decide(d,b)).status,400);
 const entries=await db.prepare('SELECT * FROM device_requests').all();for(const row of entries.results){assert.ok(!JSON.stringify(row).includes(d.device_code));assert.ok(!JSON.stringify(row).includes(d.user_code));assert.ok(!JSON.stringify(row).includes(token));}
 console.log('PASS actual fresh browser cleared fragment/pre-fill, central login and explicit scope consent; one-time concurrent poll/grant, wrong user/client/sequence/SHA, no plaintext storage');
 const denied=await make();assert.equal((await inspect(denied,b)).status,200);assert.equal((await decide(denied,b,'deny')).status,200);assert.equal((await poll(denied)).body.status,'denied');
 const expiry=await make();await db.prepare("UPDATE device_requests SET expires_at=? WHERE state='pending'").bind(now()-1).run();assert.equal((await poll(expiry)).body.status,'expired');assert.equal((await inspect(expiry,b)).status,400);
 const revoked=await make();assert.equal((await inspect(revoked,b)).status,200);assert.equal((await decide(revoked,b)).status,200);
 await db.prepare("UPDATE device_requests SET next_poll_at=? WHERE state='approved'").bind(now()-1).run();
 const t=(await poll(revoked)).body.access_token;assert.match(t,/^[a-f0-9]{64}$/);
 const newCred=await deriveCredential(b.id,'new-fixture-private-password');assert.equal((await post('recover',{id:b.id,recoveryCode:b.code,newCredential:newCred},{origin:web,ip:b.ip})).status,200);assert.equal((await use(t)).status,401);
 const loggedOut=await make();assert.equal((await inspect(loggedOut,a)).status,200);assert.equal((await decide(loggedOut,a)).status,200);
 await db.prepare("UPDATE device_requests SET next_poll_at=? WHERE state='approved'").bind(now()-1).run();
 const logoutToken=(await poll(loggedOut)).body.access_token;assert.match(logoutToken,/^[a-f0-9]{64}$/);
 assert.equal((await post('logout',{}, {origin:web,token:a.token,ip:a.ip})).status,200);assert.equal((await use(logoutToken)).status,401);
 const expiredAccess=await make();const fresh=await account('gamma');assert.equal((await inspect(expiredAccess,fresh)).status,200);assert.equal((await decide(expiredAccess,fresh)).status,200);
 await db.prepare("UPDATE device_requests SET next_poll_at=? WHERE state='approved'").bind(now()-1).run();
 const expiresToken=(await poll(expiredAccess)).body.access_token;assert.match(expiresToken,/^[a-f0-9]{64}$/);await db.prepare("UPDATE device_requests SET access_expires_at=? WHERE grant_used=0 AND state='consumed'").bind(now()-1).run();assert.equal((await use(expiresToken)).status,401);
 console.log('PASS denial, code/access expiry, logout and recovery generation revocation of granted device access');
 for(let i=0;i<8;i++)assert.equal((await post('device/code',req,{ip:'198.51.100.55'})).status,200);
 assert.equal((await post('device/code',req,{ip:'198.51.100.55'})).status,429);
 console.log('PASS rate-limited native device requests');
 // Production cannot grant if signed mapping is absent or forged; test separate runtime, no fixture key in source.
 const wrongEnv={...env,UPDATE_SIGNED_JSON:JSON.stringify({signed:raw.toString('base64'),signature:Buffer.alloc(64).toString('base64')})};
 const wrong=new Miniflare({modules:true,scriptPath:'auth-service/worker.mjs',compatibilityDate:'2026-01-01',d1Databases:['AUTH_DB'],bindings:wrongEnv});
 try{const wdb=await wrong.getD1Database('AUTH_DB');for(const stmt of (await readFile('auth-service/schema.sql','utf8')).split(';').map(s=>s.trim()).filter(Boolean))await wdb.prepare(stmt).run();const r=await wrong.dispatchFetch(api+'/v1/hub/update/capabilities');assert.equal((await r.json()).release_ready,false);const q=await wrong.dispatchFetch(api+'/v1/device/code',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(req)});assert.equal(q.status,503);}finally{await wrong.dispose()}
 console.log('PASS invalid Ed25519 release signature fails closed; no production key or service used');
}finally{await browser?.close();await mf.dispose()}
