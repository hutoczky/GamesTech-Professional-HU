import {devicePage,handleDevice,publishedRelease} from './device.mjs';
const ORIGIN = 'https://hutoczky.github.io';
const enc = new TextEncoder();
const idOk = x => typeof x === 'string' && /^[a-f0-9]{32}$/.test(x);
const secretOk = x => typeof x === 'string' && /^[a-f0-9]{64}$/.test(x);
const now = () => Math.floor(Date.now()/1000);
const bytes = x => Uint8Array.from(x.match(/../g),s=>parseInt(s,16));
const hex = x => Array.from(new Uint8Array(x),n=>n.toString(16).padStart(2,'0')).join('');
const random = () => hex(crypto.getRandomValues(new Uint8Array(32)));
const equal = (a,b) => {
 if(typeof a !== 'string'||typeof b !== 'string'||a.length!==b.length) return false;
 let d=0; for(let i=0;i<a.length;i++) d|=a.charCodeAt(i)^b.charCodeAt(i); return d===0;
};
const fail = {ok:false, error:'A művelet nem hajtható végre. Ellenőrizd a megadott adatokat.'};
function response(data,status=200,origin=ORIGIN) {
 return Response.json(data,{status,headers:{
  'Cache-Control':'no-store','Content-Security-Policy':"default-src 'none'",'X-Content-Type-Options':'nosniff',
  'Referrer-Policy':'no-referrer','Vary':'Origin',...(origin===ORIGIN?{'Access-Control-Allow-Origin':ORIGIN}: {})
 }});
}
async function body(req) {
 if(!/^application\/json(?:;|$)/i.test(req.headers.get('content-type')||'')) throw Error('body');
 const reader=req.body?.getReader(); if(!reader) throw Error('body'); const chunks=[]; let n=0;
 while(true){const {done,value}=await reader.read();if(done)break;n+=value.length;if(n>4096){await reader.cancel();throw Error('body');}chunks.push(value);}
 const data=new Uint8Array(n);let offset=0;for(const c of chunks){data.set(c,offset);offset+=c.length;}
 const b=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(data));if(!b||typeof b!=='object'||Array.isArray(b))throw Error('body');return b;
}
async function macKey(env) {
 if(!secretOk(env.AUTH_PEPPER))throw Error('missing_config');
 return crypto.subtle.importKey('raw',bytes(env.AUTH_PEPPER),{name:'HMAC',hash:'SHA-256'},false,['sign']);
}
async function mac(key,purpose,...parts) {
 return hex(await crypto.subtle.sign('HMAC',key,enc.encode(JSON.stringify(['gt-hu-auth-v1',purpose,...parts]))));
}
async function rate(db,key,req,id,op) {
 const minute=Math.floor(now()/60);
 // CF-Connecting-IP is supplied by Cloudflare; never trust a client XFF value.
 const ip=req.headers.get('CF-Connecting-IP') || 'unknown';
 const scopes=op==='register'?[[await mac(key,'register-ip',ip),5]]:[[await mac(key,'ip',ip),35]];
 if(idOk(id)&&op!=='register') scopes.push([await mac(key,'account-attempt',id),10]);
 for(const [bucket,max] of scopes) {
  const r=await db.prepare('INSERT INTO rate_limits(bucket,window,count) VALUES(?,?,1) ON CONFLICT(bucket) DO UPDATE SET count=CASE WHEN window=excluded.window THEN count+1 ELSE 1 END,window=excluded.window WHERE window<>excluded.window OR count<? RETURNING count').bind(bucket,minute,max).first();
  if(!r)return false;
 }
 return true;
}
async function session(req,db,key) {
 const h=req.headers.get('authorization')||''; if(!/^Bearer [a-f0-9]{64}$/.test(h))return null;
 const token=await mac(key,'session',h.slice(7));
 const row=await db.prepare('SELECT a.id,a.display_name,a.password_mac,a.generation,a.recovery_mac FROM sessions s JOIN accounts a ON a.id=s.account_id AND a.generation=s.generation WHERE s.token_mac=? AND s.expires_at>?').bind(token,now()).first();
 return row?{...row,token}:null;
}
export default {
 async fetch(req,env,ctx){
  const origin=req.headers.get('origin')||'',url=new URL(req.url),op=url.pathname.replace(/^\/v1\//,'');
  const nativeOps=['device/code','device/token','hub/update/grant'],deviceBrowserOps=['device/inspect','device/decision'];
  const deviceOrigin=typeof env.AUTH_ORIGIN==='string'&&/^https:\/\/[A-Za-z0-9.-]+$/.test(env.AUTH_ORIGIN)&&env.AUTH_ORIGIN===url.origin;
  const native=nativeOps.includes(op),browserDevice=deviceBrowserOps.includes(op);
  if(req.method==='GET'&&deviceOrigin&&url.pathname==='/device'&&!url.search)return devicePage();
  if(req.method==='GET'&&deviceOrigin&&url.pathname==='/v1/hub/update/capabilities'&&!url.search){
   if(!secretOk(env.AUTH_PEPPER)||!secretOk(env.UPDATE_PUBLIC_KEY_HEX)||!env.AUTH_DB)return response(fail,503,'');
   let release=null;try{await env.AUTH_DB.prepare('SELECT device_mac FROM device_requests LIMIT 0').all();await env.AUTH_DB.prepare('SELECT id FROM accounts LIMIT 0').all();release=await publishedRelease(env)}catch{}
   return response({schema:1,channel:'stable',protocol:'device-code-v1',scope:'hub:update:download',public_key_hex:env.UPDATE_PUBLIC_KEY_HEX,release_ready:!!release,sequence:release?.sequence??null},200,'');
  }
  if(native||browserDevice){
   if(!deviceOrigin||url.search||native&&origin!==''||browserDevice&&origin!==env.AUTH_ORIGIN)return response(fail,403,'');
  }else if(origin!==ORIGIN&&!(deviceOrigin&&origin===env.AUTH_ORIGIN&&op==='login'))return response(fail,403,'');
  if(req.method==='OPTIONS')return new Response(null,{status:204,headers:{'Access-Control-Allow-Origin':ORIGIN,'Access-Control-Allow-Methods':'POST, OPTIONS','Access-Control-Allow-Headers':'Content-Type, Authorization','Access-Control-Max-Age':'600','Vary':'Origin','Cache-Control':'no-store'}});
  if(req.method!=='POST')return response(fail,405);
  if(!native&&!browserDevice&&!['register','login','recover','session','logout','recovery-rotate'].includes(op))return response(fail,404);
  try{
   const b=await body(req); const db=env.AUTH_DB;const key=await macKey(env);const id=b.id;
   if(native||browserDevice)return await handleDevice({req,db,key,env,op,b,mac,session,respond:(x,status=200)=>response(x,status,'')});
   if(!await rate(db,key,req,id,op))return response(fail,429);
   if(op==='register'){
    if(!idOk(id)||!secretOk(b.credential)||!secretOk(b.recoveryCode)||typeof b.displayName!=='string'||!b.displayName.trim()||b.displayName.length>100)return response(fail,400);
    const p=await mac(key,'password',id,b.credential), r=await mac(key,'recovery',id,b.recoveryCode);
    const record=await db.prepare('INSERT INTO accounts(id,display_name,password_mac,recovery_mac,created_at) VALUES(?,?,?,?,?) ON CONFLICT(id) DO NOTHING RETURNING id').bind(id,b.displayName.trim(),p,r,now()).first();
    return record?response({ok:true,id},201):response(fail,400);
   }
   if(op==='login'){
    if(!idOk(id)||!secretOk(b.credential))return response(fail,400);
    const p=await mac(key,'password',id,b.credential);
    const a=await db.prepare('SELECT id,password_mac,generation FROM accounts WHERE id=?').bind(id).first();
    if(!equal(a?.password_mac||'0'.repeat(64),p)||!a)return response(fail,401);
    const token=random(),t=await mac(key,'session',token),expires=now()+7*86400;
    const record=await db.prepare('INSERT INTO sessions(token_mac,account_id,generation,expires_at) SELECT ?,id,generation,? FROM accounts WHERE id=? AND generation=? AND password_mac=? RETURNING account_id').bind(t,expires,id,a.generation,p).first();
    return record?response({ok:true,sessionToken:token,expiresAt:expires}):response(fail,401);
   }
   if(op==='recover'){
    if(!idOk(id)||!secretOk(b.recoveryCode)||!secretOk(b.newCredential))return response(fail,400);
    const r=await mac(key,'recovery',id,b.recoveryCode),p=await mac(key,'password',id,b.newCredential);
    const done=await db.prepare('UPDATE accounts SET password_mac=?,recovery_mac=NULL,generation=generation+1 WHERE id=? AND recovery_mac=? RETURNING id').bind(p,id,r).first();
    return done?response({ok:true}):response(fail,401);
   }
   const a=await session(req,db,key); if(!a)return response(fail,401);
   if(op==='session')return response({ok:true,id:a.id,displayName:a.display_name,recoveryActive:!!a.recovery_mac});
   if(op==='logout'){await db.prepare('DELETE FROM sessions WHERE token_mac=?').bind(a.token).run();return response({ok:true});}
   if(op==='recovery-rotate'){
    if(!secretOk(b.credential)||!secretOk(b.newRecoveryCode))return response(fail,400);
    const p=await mac(key,'password',a.id,b.credential),r=await mac(key,'recovery',a.id,b.newRecoveryCode);
    if(!equal(p,a.password_mac))return response(fail,401);
    const done=await db.prepare('UPDATE accounts SET recovery_mac=? WHERE id=? AND generation=? AND password_mac=? AND EXISTS(SELECT 1 FROM sessions WHERE token_mac=? AND expires_at>?) RETURNING id').bind(r,a.id,a.generation,p,a.token,now()).first();
    return done?response({ok:true}):response(fail,401);
   }
   return response(fail,404);
  }catch{return response({ok:false,error:'A szolgáltatás átmenetileg nem elérhető.'},503);}
 },
 async scheduled(controller,env,ctx){
  // bounded retention maintenance; never delete active account records
  const db=env.AUTH_DB;await db.batch([
    db.prepare('DELETE FROM sessions WHERE token_mac IN (SELECT token_mac FROM sessions WHERE expires_at<? LIMIT 1000)').bind(now()),
    db.prepare('DELETE FROM device_requests WHERE device_mac IN (SELECT device_mac FROM device_requests WHERE expires_at<? LIMIT 1000)').bind(now()),
    db.prepare('DELETE FROM rate_limits WHERE bucket IN (SELECT bucket FROM rate_limits WHERE window<? LIMIT 1000)').bind(Math.floor(now()/60)-1440)
  ]);
 }
};
