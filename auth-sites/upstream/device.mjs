// Isolated HU native updater authorization. Published GitHub assets themselves are public.
const enc=new TextEncoder(),hex=b=>Array.from(new Uint8Array(b),n=>n.toString(16).padStart(2,'0')).join(''),now=()=>Math.floor(Date.now()/1000);
const bytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
const hexBytes=s=>Uint8Array.from(s.match(/../g),c=>parseInt(c,16));
const random=()=>hex(crypto.getRandomValues(new Uint8Array(32)));
const SECRET=/^[a-f0-9]{64}$/,SCOPE='hub:update:download',CLIENT='gamestech-hu-native',TTL=300,INTERVAL=5;
const human=()=>Array.from(crypto.getRandomValues(new Uint8Array(12)),n=>'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'[n&31]).join('').match(/.{4}/g).join('-');
const userCode=s=>typeof s==='string'&&/^[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/.test(s)?s:null;
const own=(o,a)=>o&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).sort().join(',')===a.slice().sort().join(',');
const positive=n=>Number.isSafeInteger(n)&&n>0;
const unavailable=()=>({error:'A frissítéshez nincs érvényes jogosultság.'});
const poll=status=>({status,access_token:null});
const strictUrl=s=>typeof s==='string'&&/^https:\/\/github\.com\/hutoczky\/GamesTech-Professional-HU\/releases\/download\/[A-Za-z0-9._-]+\/[A-Za-z0-9._-]+\.zip$/.test(s);
export async function publishedRelease(env){
 if(!SECRET.test(env.UPDATE_PUBLIC_KEY_HEX||'')||typeof env.UPDATE_SIGNED_JSON!=='string'||env.UPDATE_SIGNED_JSON.length>20000)throw Error('release not configured');
 const e=JSON.parse(env.UPDATE_SIGNED_JSON);if(!own(e,['signed','signature']))throw Error('release envelope');
 const raw=bytes(e.signed),signature=bytes(e.signature);
 if(!raw.length||raw.length>10000||signature.length!==64)throw Error('release envelope length');
 const sigKey=await crypto.subtle.importKey('raw',hexBytes(env.UPDATE_PUBLIC_KEY_HEX),{name:'Ed25519'},false,['verify']);
 const prefix=enc.encode('GAMESTECH-HU-UPDATE-v1\0'),msg=new Uint8Array(prefix.length+raw.length);msg.set(prefix);msg.set(raw,prefix.length);
 if(!await crypto.subtle.verify('Ed25519',sigKey,signature,msg))throw Error('release signature');
 const m=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(raw)),a=m.asset;
 if(!own(m,['schema','channel','sequence','version','issued_at','expires_at','published','auth_required','asset'])||m.schema!==1||m.channel!=='stable'||m.published!==true||m.auth_required!==true||!positive(m.sequence)||typeof m.version!=='string'||!m.version||m.version.length>100||!positive(m.issued_at)||!positive(m.expires_at)||m.issued_at>now()+60||m.expires_at<=now()||m.expires_at-m.issued_at>30*86400||m.expires_at<=m.issued_at||!own(a,['url','sha256','tree_sha256','size','unpacked_size','archive_root','launcher_linux','launcher_windows'])||!strictUrl(a.url)||!SECRET.test(a.sha256)||!SECRET.test(a.tree_sha256)||!positive(a.size)||!positive(a.unpacked_size)||![a.archive_root,a.launcher_linux,a.launcher_windows].every(s=>typeof s==='string'&&/^[A-Za-z0-9._-]{1,160}$/.test(s)&&s!=='.'&&s!=='..'))throw Error('release schema');
 return {...m,digest:hex(await crypto.subtle.digest('SHA-256',raw))};
}
export function devicePage(){
 const nonce=random();
 const h={'Content-Type':'text/html; charset=utf-8','Cache-Control':'no-store','Content-Security-Policy':"default-src 'none'; script-src 'nonce-"+nonce+"'; style-src 'nonce-"+nonce+"'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'",'X-Content-Type-Options':'nosniff','Referrer-Policy':'no-referrer','X-Frame-Options':'DENY'};
 const html='<!doctype html><html lang="hu"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>GamesTech HUB – frissítés jóváhagyása</title><style nonce="'+nonce+'">body{font:16px system-ui;background:#111827;color:white;margin:auto;max-width:38rem;padding:1.5rem}label,input,button{display:block;margin:.7rem 0}input,button{font:inherit;padding:.7rem;max-width:100%;box-sizing:border-box}input{width:100%}button{cursor:pointer}a{color:#8edfff}[hidden]{display:none!important}.warning{color:#ffd779}</style><main><h1>GamesTech HUB frissítési engedély</h1><p class="warning">Csak akkor hagyd jóvá, ha te indítottad a frissítést. A HUB előre kitöltheti az ellenőrző kódot; más által küldött kódot ne fogadj el. A helyi böngészőprofil nem központi fiók.</p><form id="login"><label>Központi fiókazonosító<input name=id autocomplete=username required pattern="[a-f0-9]{32}"></label><label>Jelszó<input name=password type=password minlength=12 maxlength=1024 autocomplete=current-password required></label><button>Belépés</button></form><p><a href="https://hutoczky.github.io/GamesTech-Professional-HU/" rel="noopener noreferrer">Új központi fiók vagy jelszó-helyreállítás</a></p><section id="code" hidden><form id="lookup"><label>A HUB-ban látható ellenőrző kód<input name=code autocomplete=off required maxlength=14></label><button>Kérelem ellenőrzése</button></form></section><section id="consent" hidden><p id="release"></p><p>Engedélyezett művelet: a GamesTech magyarítási HUB pontos közzétett frissítőcsomagjának egyszeri letöltése. Más fiókadatokra nem ad jogosultságot.</p><button id="approve">Egyszeri letöltés jóváhagyása</button><button id="deny">Elutasítás</button></section><p id="status" role=status aria-live=polite></p></main><script nonce="'+nonce+'">'+
 'const $=s=>document.querySelector(s),enc=new TextEncoder();const fragment=location.hash;if(fragment){history.replaceState(null,"",location.pathname);if(/^#code=[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/.test(fragment))$("#lookup [name=code]").value=fragment.slice(6)}let token=null,code=null,busy=false;const status=t=>{$("#status").textContent=t};async function api(op,b){const r=await fetch("/v1/"+op,{method:"POST",cache:"no-store",credentials:"omit",redirect:"error",headers:{"Content-Type":"application/json",...(token?{Authorization:"Bearer "+token}:{})},body:JSON.stringify(b)});if(!r.ok)throw Error("A művelet nem hajtható végre.");return r.json()}async function run(fn){if(busy)return;busy=true;try{await fn()}catch{status("Sikertelen vagy lejárt kérelem. Ellenőrizd az adatokat.")}finally{busy=false}}$("#login").onsubmit=e=>{e.preventDefault();run(async()=>{const f=new FormData(e.target),id=String(f.get("id")).trim().toLowerCase(),password=String(f.get("password"));const k=await crypto.subtle.importKey("raw",enc.encode(password),"PBKDF2",false,["deriveBits"]);const b=await crypto.subtle.deriveBits({name:"PBKDF2",hash:"SHA-256",salt:enc.encode("GamesTech-HU-central-auth/v1/"+id),iterations:600000},k,256);const credential=Array.from(new Uint8Array(b),n=>n.toString(16).padStart(2,"0")).join("");e.target.reset();const a=await api("login",{id,credential});token=a.sessionToken;$("#login").hidden=true;$("#code").hidden=false;status("Belépve. Add meg a saját HUB kódodat.")})};$("#lookup").onsubmit=e=>{e.preventDefault();run(async()=>{const c=String(new FormData(e.target).get("code")).trim().toUpperCase(),a=await api("device/inspect",{user_code:c});code=c;$("#release").textContent="Kiadás: "+a.version+" (sorszám: "+a.sequence+")";$("#consent").hidden=false;$("#code").hidden=true;status("Ellenőrizd a kódot és külön hagyd jóvá vagy utasítsd el.")})};for(const decision of ["approve","deny"]){$("#"+decision).onclick=()=>run(async()=>{await api("device/decision",{user_code:code,decision});token=null;code=null;$("#consent").hidden=true;status(decision==="approve"?"A frissítés egyszeri letöltését jóváhagytad. Visszatérhetsz a HUB-hoz.":"A kérelmet elutasítottad.")})}'+
 '</script></html>';
 return new Response(html,{headers:h});
}
export async function handleDevice({req,db,key,env,op,b,mac,session,respond}){
 const at=now(),origin=new URL(req.url).origin;
 const bucket=await mac(key,'device-rate',req.headers.get('CF-Connecting-IP')||'unknown',op);
 const max=op==='device/token'?90:op==='device/code'?8:12;
 const r=await db.prepare('INSERT INTO rate_limits(bucket,window,count) VALUES(?,?,1) ON CONFLICT(bucket) DO UPDATE SET count=CASE WHEN window=excluded.window THEN count+1 ELSE 1 END,window=excluded.window WHERE window<>excluded.window OR count<? RETURNING count').bind(bucket,Math.floor(at/60),max).first();
 if(!r)return respond(unavailable(),429);
 const release=await publishedRelease(env);
 if(op==='device/code'){
  if(!own(b,['client_id','scope','sequence'])||b.client_id!==CLIENT||b.scope!==SCOPE||b.sequence!==release.sequence)return respond(unavailable(),400);
  const d=random(),u=human(),dm=await mac(key,'device-code',d),um=await mac(key,'device-user-code',u);
  const expiry=Math.min(at+TTL,release.expires_at);
  if(expiry-at<30)return respond(unavailable(),503);
  const result=await db.prepare('INSERT INTO device_requests(device_mac,user_mac,client_id,scope,sequence,release_digest,expires_at,next_poll_at,state) VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT DO NOTHING RETURNING device_mac').bind(dm,um,CLIENT,SCOPE,release.sequence,release.digest,expiry,at+INTERVAL,'pending').first();
  return result?respond({device_code:d,user_code:u,verification_uri:origin+'/device',expires_in:expiry-at,interval:INTERVAL}):respond(unavailable(),503);
 }
 if(op==='device/token'){
  if(!own(b,['client_id','device_code'])||b.client_id!==CLIENT||!SECRET.test(b.device_code||''))return respond(poll('expired'));
  const dm=await mac(key,'device-code',b.device_code);
  const row=await db.prepare("SELECT state,expires_at,next_poll_at FROM device_requests WHERE device_mac=? AND client_id=? AND scope=? AND sequence=? AND release_digest=?").bind(dm,CLIENT,SCOPE,release.sequence,release.digest).first();
  if(!row||row.expires_at<=at||row.state==='consumed')return respond(poll('expired'));
  if(row.state==='denied')return respond(poll('denied'));
  if(row.next_poll_at>at)return respond(poll('authorization_pending'));
  const throttled=await db.prepare("UPDATE device_requests SET next_poll_at=? WHERE device_mac=? AND next_poll_at<=? AND expires_at>? AND state IN ('pending','approved') RETURNING state").bind(at+INTERVAL,dm,at,at).first();
  if(!throttled||throttled.state==='pending')return respond(poll('authorization_pending'));
  const token=random(),tm=await mac(key,'device-access',token),expires=Math.min(at+120,release.expires_at,row.expires_at);
  const granted=await db.prepare("UPDATE device_requests SET state='consumed',access_mac=?,access_expires_at=? WHERE device_mac=? AND state='approved' AND expires_at>? AND EXISTS(SELECT 1 FROM accounts a JOIN sessions s ON s.account_id=a.id AND s.generation=a.generation WHERE a.id=device_requests.account_id AND a.generation=device_requests.generation AND s.token_mac=device_requests.session_mac AND s.expires_at>?) RETURNING device_mac").bind(tm,expires,dm,at,at).first();
  return granted?respond({status:'authorized',access_token:token}):respond(poll('expired'));
 }
 if(op==='hub/update/grant'){
  const h=req.headers.get('authorization')||'';
  if(!/^Bearer [a-f0-9]{64}$/.test(h)||!own(b,['sequence','sha256'])||b.sequence!==release.sequence||b.sha256!==release.asset.sha256)return respond(unavailable(),400);
  const tm=await mac(key,'device-access',h.slice(7));
  const result=await db.prepare("UPDATE device_requests SET grant_used=1 WHERE access_mac=? AND state='consumed' AND scope=? AND client_id=? AND sequence=? AND release_digest=? AND grant_used=0 AND access_expires_at>? AND EXISTS(SELECT 1 FROM accounts a JOIN sessions s ON s.account_id=a.id AND s.generation=a.generation WHERE a.id=device_requests.account_id AND a.generation=device_requests.generation AND s.token_mac=device_requests.session_mac AND s.expires_at>?) RETURNING access_expires_at").bind(tm,SCOPE,CLIENT,release.sequence,release.digest,at,at).first();
  return result?respond({url:release.asset.url,sha256:release.asset.sha256,sequence:release.sequence,expires_at:Math.min(at+120,result.access_expires_at,release.expires_at)}):respond(unavailable(),401);
 }
 const a=await session(req,db,key);
 if(!a)return respond(unavailable(),401);
 const u=userCode(b.user_code),um=u?await mac(key,'device-user-code',u):null;
 if(!um)return respond(unavailable(),400);
 if(op==='device/inspect'){
  if(!own(b,['user_code']))return respond(unavailable(),400);
  const row=await db.prepare("UPDATE device_requests SET account_id=?,generation=?,session_mac=? WHERE user_mac=? AND state='pending' AND expires_at>? AND sequence=? AND release_digest=? AND client_id=? AND scope=? AND (account_id IS NULL OR (account_id=? AND generation=? AND session_mac=?)) RETURNING sequence").bind(a.id,a.generation,a.token,um,at,release.sequence,release.digest,CLIENT,SCOPE,a.id,a.generation,a.token).first();
  return row?respond({sequence:release.sequence,version:release.version,scope:SCOPE}):respond(unavailable(),400);
 }
 if(op==='device/decision'){
  if(!own(b,['user_code','decision'])||!['approve','deny'].includes(b.decision))return respond(unavailable(),400);
  const row=await db.prepare("UPDATE device_requests SET state=?,account_id=?,generation=?,session_mac=? WHERE user_mac=? AND state='pending' AND expires_at>? AND sequence=? AND release_digest=? AND client_id=? AND scope=? AND account_id=? AND generation=? AND session_mac=? AND EXISTS(SELECT 1 FROM accounts a JOIN sessions s ON s.account_id=a.id AND s.generation=a.generation WHERE a.id=? AND a.generation=? AND s.token_mac=? AND s.expires_at>?) RETURNING device_mac").bind(b.decision==='approve'?'approved':'denied',a.id,a.generation,a.token,um,at,release.sequence,release.digest,CLIENT,SCOPE,a.id,a.generation,a.token,a.id,a.generation,a.token,at).first();
  return row?respond({ok:true}):respond(unavailable(),400);
 }
 return respond(unavailable(),404);
}
