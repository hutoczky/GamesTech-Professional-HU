import {apiClient,createAccountId,createRecoveryCode,deriveCredential,formatRecoveryCode,normalizeRecoveryCode} from './client.mjs';
// Explicit test harness only; replace via a reviewed build with verified actual HTTPS origin.
const endpoint=window.GT_HU_CENTRAL_AUTH_ENDPOINT;
const api=endpoint ? apiClient(endpoint) : null;
const hostOrigin=location.origin;
const send=(kind,extra={})=>{if(parent!==window)parent.postMessage({kind,...extra},hostOrigin);};
const q=id=>document.getElementById(id);
const sections=['register','login','recover','account','save'];
let pending=null,token=null,accountId=null;
let busy=false;
function status(s){q('status').textContent=s;}
function clearPending(){pending=null;q('save-id').textContent='';q('save-code').textContent='';q('save-confirm').checked=false;q('activate').disabled=true;}
function show(id){clearPending();for(const section of sections)q(section).hidden=section!==id;status('');}
function save(p){show('save');pending=p;q('save-id').textContent=p.id;q('save-code').textContent=formatRecoveryCode(p.code);}
function data(form){return Object.fromEntries(new FormData(form));}
function run(fn){return async e=>{e.preventDefault();if(busy||!api)return;busy=true;try{await fn(e);}catch(err){status(err.message||'A művelet nem sikerült.');}finally{busy=false;}};}
function requireOk(r){if(!r.ok)throw Error(r.error);return r;}
async function account(){
 const r=requireOk(await api('session',{},token));accountId=r.id;show('account');q('account-name').textContent=r.displayName;q('account-id').textContent=r.id;q('recovery-status').textContent=r.recoveryActive?'Helyreállítási kód aktív.':'Nincs aktív kód – hozz létre újat.';send('gt-auth-session',{token});
}
for(const page of ['register','login','recover'])q('show-'+page).onclick=()=>{if(!busy)show(page);};
q('register-form').onsubmit=run(async e=>{const b=data(e.target);const id=createAccountId(),credential=await deriveCredential(id,b.password);e.target.reset();save({op:'register',id,code:createRecoveryCode(),credential,displayName:b.displayName});});
q('login-form').onsubmit=run(async e=>{const b=data(e.target);const id=b.id.trim().toLowerCase();const credential=await deriveCredential(id,b.password);e.target.reset();const r=requireOk(await api('login',{id,credential}));token=r.sessionToken;await account();status('Sikeres belépés.');});
q('recover-form').onsubmit=run(async e=>{const b=data(e.target);if(b.password!==b.confirm)throw Error('A két jelszó nem egyezik.');const id=b.id.trim().toLowerCase(),newCredential=await deriveCredential(id,b.password);const recoveryCode=normalizeRecoveryCode(b.code);e.target.reset();requireOk(await api('recover',{id,recoveryCode,newCredential}));token=null;accountId=null;send('gt-auth-logout');show('login');q('login-form').elements.id.value=id;status('Új jelszó beállítva. Jelentkezz be, majd készíts új helyreállítási kódot.');});
q('rotate-form').onsubmit=run(async e=>{const b=data(e.target);const credential=await deriveCredential(accountId,b.password);e.target.reset();save({op:'rotate',id:accountId,credential,code:createRecoveryCode()});});
q('save-confirm').onchange=()=>{q('activate').disabled=!q('save-confirm').checked;};
q('cancel').onclick=()=>{if(busy)return;const op=pending?.op;show(op==='rotate'?'account':'register');};
q('activate').onclick=run(async()=>{if(!pending||!q('save-confirm').checked)return;
 const p=pending;
 if(p.op==='register'){requireOk(await api('register',{id:p.id,displayName:p.displayName,credential:p.credential,recoveryCode:p.code,noticeVersion:'hu-privacy-v1'}));show('login');q('login-form').elements.id.value=p.id;status('Központi fiók létrejött. Jelentkezz be.');}
 else{requireOk(await api('recovery-rotate',{credential:p.credential,newRecoveryCode:p.code},token));await account();status('Az új kód aktív. A korábbi kód már nem használható.');}
});
q('logout').onclick=run(async()=>{requireOk(await api('logout',{},token));token=null;accountId=null;send('gt-auth-logout');show('login');status('Kijelentkeztél.');});
show('login');

if(!api){document.querySelector('nav').hidden=true;for(const id of sections)q(id).hidden=true;status('A központi szolgáltatás még nincs engedélyezve. A helyi fiók változatlanul elérhető.');}
if(api && parent!==window){
 window.addEventListener('message',async event=>{
  if(event.origin!==hostOrigin||event.source!==parent)return;
  if(event.data?.kind==='gt-auth-show-recover'){show('recover');return;}
  if(event.data?.kind==='gt-auth-show-register'){show('register');return;}
  if(event.data?.kind!=='gt-auth-resume'||!/^[a-f0-9]{64}$/.test(event.data.token||''))return;
  token=event.data.token;
  try{await account();}catch{token=null;accountId=null;send('gt-auth-logout');show('login');}
 });
 send('gt-auth-ready');
}
