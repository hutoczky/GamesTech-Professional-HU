import assert from 'node:assert/strict';
import {readFile,writeFile,rm} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {randomBytes} from 'node:crypto';
import {Miniflare} from 'miniflare';
const run=(file,args=[])=>{const r=spawnSync(process.execPath,[file,...args],{stdio:'inherit'});assert.equal(r.status,0)};
run('auth-sites/build.mjs',['--fixture']);
const a=await readFile('auth-sites/drizzle/0000_auth.sql','utf8'),b=await readFile('auth-sites/drizzle/0001_maintenance.sql','utf8'),sql=(a+'\n'+b).replaceAll('--> statement-breakpoint','');
await writeFile('auth-sites/.fixture-schema.sql',sql);
for(const n of ['test.mjs','device-test.mjs']){
 const p='auth-service/.sites-'+n;
 try{await writeFile(p,(await readFile('auth-service/'+n,'utf8')).replaceAll("auth-service/worker.mjs","auth-sites/dist/server/index.js").replaceAll("auth-service/schema.sql","auth-sites/.fixture-schema.sql"));run(p)}finally{await rm(p,{force:true})}
}
const api='https://auth-candidate.invalid',web='https://hutoczky.github.io',pepper=randomBytes(32).toString('hex');
const mf=new Miniflare({modules:true,scriptPath:'auth-sites/dist/server/index.js',compatibilityDate:'2026-01-01',d1Databases:['AUTH_DB'],bindings:{AUTH_PEPPER:pepper,AUTH_ORIGIN:api,UPDATE_PUBLIC_KEY_HEX:'a'.repeat(64)}});
try{
 const db=await mf.getD1Database('AUTH_DB');
 for(const stmt of sql.split(';').map(s=>s.trim()).filter(Boolean))await db.prepare(stmt).run();
 // Idempotent schema replay only in disposable D1; production migration runner applies once.
 for(const stmt of sql.split(';').map(s=>s.trim()).filter(Boolean))await db.prepare(stmt).run();
 const now=Math.floor(Date.now()/1000),id=randomBytes(16).toString('hex');
 await db.prepare('INSERT INTO accounts(id,display_name,password_mac,created_at) VALUES(?,?,?,?)').bind(id,'synthetic expired session fixture','0'.repeat(64),now).run();
 await db.prepare('INSERT INTO sessions(token_mac,account_id,generation,expires_at) VALUES(?,?,1,?)').bind('a'.repeat(64),id,now-1).run();
 await db.prepare("INSERT INTO device_requests(device_mac,user_mac,client_id,scope,sequence,release_digest,expires_at,next_poll_at,state) VALUES(?,?,?,?,?,?,?,?,?)").bind('b'.repeat(64),'c'.repeat(64),'gamestech-hu-native','hub:update:download',1,'d'.repeat(64),now-1,now-1,'pending').run();
 const root=await mf.dispatchFetch(api+'/');assert.equal(root.status,200);assert.match(await root.text(),/GamesTech HUB/);
 const cap=await mf.dispatchFetch(api+'/v1/hub/update/capabilities');assert.equal(cap.status,200);assert.equal((await cap.json()).release_ready,false);
 const post=async(path,data,headers)=>mf.dispatchFetch(api+'/v1/'+path,{method:'POST',headers:{'Content-Type':'application/json',...headers},body:JSON.stringify(data)});
 const r=await post('session',{}, {Origin:web,'oai-authenticated-user-id':'forged'});assert.equal(r.status,401);
 const reg=await post('register',{id:randomBytes(16).toString('hex'),credential:randomBytes(32).toString('hex'),recoveryCode:randomBytes(32).toString('hex'),displayName:'Synthetic maintenance trigger'},{Origin:web,'CF-Connecting-IP':'192.0.2.1'});assert.equal(reg.status,201);
 for(let i=0;i<40;i++){const k=await db.prepare('SELECT name FROM maintenance_state').first();const expired=await db.prepare('SELECT token_mac FROM sessions WHERE token_mac=?').bind('a'.repeat(64)).first();if(k&&!expired)break;await new Promise(r=>setTimeout(r,25))}
 assert(await db.prepare('SELECT name FROM maintenance_state').first());assert.equal(await db.prepare('SELECT token_mac FROM sessions WHERE token_mac=?').bind('a'.repeat(64)).first(),null);
 assert.equal(await db.prepare('SELECT device_mac FROM device_requests WHERE device_mac=?').bind('b'.repeat(64)).first(),null);
 assert(await db.prepare('SELECT id FROM accounts WHERE id=?').bind(id).first());
 console.log('PASS Sites single-module adapter, ordered idempotent migrations, anonymous landing/capability, no ChatGPT identity bypass, bounded maintenance retains account');
}finally{await mf.dispose();await rm('auth-sites/.fixture-schema.sql',{force:true})}
