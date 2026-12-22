import {createHash,createPublicKey,verify,randomBytes} from 'node:crypto';
import {pathToFileURL} from 'node:url';
export const CANDIDATE='fe4cf52c1c235d9337d3e76bef186fd13707b296';
export const MODULES=Object.freeze({'worker.mjs':'174f4d2aa7d8f8053383c1e5e346d39d8e294bb8','device.mjs':'f40fb96f87945b8b51ea0f9404ea93b68f358855'});
export const SCHEMA_BLOB='bba00094f4e86553b424a5e98a8e067bb3833d6b';
const WORKER='gamestech-hu-auth',REPO='hutoczky/GamesTech-Professional-HU',WEB='https://hutoczky.github.io';
const hex=/^[a-f0-9]{64}$/,uuid=/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i;
const check=(x,msg)=>{if(!x)throw Error(msg)},own=(o,keys)=>o&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).sort().join(',')===keys.slice().sort().join(',');
const positive=n=>Number.isSafeInteger(n)&&n>0;
export const sha=b=>createHash('sha256').update(b).digest('hex');
export const gitBlob=b=>createHash('sha1').update('blob '+b.length+'\0').update(b).digest('hex');
const zipURL=s=>typeof s==='string'&&/^https:\/\/github\.com\/hutoczky\/GamesTech-Professional-HU\/releases\/download\/[A-Za-z0-9._-]+\/[A-Za-z0-9._-]+\.zip$/.test(s);
export function verifyEnvelope(raw,pub,at=Math.floor(Date.now()/1000),allowExpired=false){
 check(typeof raw==='string'&&raw.length<=20000&&hex.test(pub||''),'invalid owner manifest/key');
 const e=JSON.parse(raw);check(own(e,['signed','signature'])&&typeof e.signed==='string'&&typeof e.signature==='string','invalid envelope');
 const b=Buffer.from(e.signed,'base64'),sig=Buffer.from(e.signature,'base64');
 check(b.length>0&&b.length<=10000&&b.toString('base64')===e.signed&&sig.length===64&&sig.toString('base64')===e.signature,'noncanonical envelope');
 const k=createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),Buffer.from(pub,'hex')]),format:'der',type:'spki'});
 check(verify(null,Buffer.concat([Buffer.from('GAMESTECH-HU-UPDATE-v1\0'),b]),k,sig),'signature invalid');
 const m=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(b)),a=m.asset;
 check(own(m,['schema','channel','sequence','version','issued_at','expires_at','published','auth_required','asset'])&&m.schema===1&&m.channel==='stable'&&m.published===true&&m.auth_required===true&&positive(m.sequence)&&typeof m.version==='string'&&m.version.length>0&&m.version.length<=100&&positive(m.issued_at)&&positive(m.expires_at)&&m.issued_at<=at+60&&(allowExpired||m.expires_at>at)&&m.expires_at>m.issued_at&&m.expires_at-m.issued_at<=30*86400,'invalid signed metadata');
 check(own(a,['url','sha256','tree_sha256','size','unpacked_size','archive_root','launcher_linux','launcher_windows'])&&zipURL(a.url)&&hex.test(a.sha256)&&hex.test(a.tree_sha256)&&positive(a.size)&&positive(a.unpacked_size)&&[a.archive_root,a.launcher_linux,a.launcher_windows].every(s=>typeof s==='string'&&/^[A-Za-z0-9._-]{1,160}$/.test(s)&&s!=='.'&&s!=='..'),'invalid signed asset');
 return m;
}
export function config(E,at=Math.floor(Date.now()/1000)){
 check(E.GITHUB_REPOSITORY===REPO&&E.GITHUB_REF==='refs/heads/main'&&E.GITHUB_EVENT_NAME==='workflow_dispatch'&&E.GITHUB_ACTOR==='hutoczky','unexpected workflow identity');
 check(E.FREE_PLAN_ACK==='true'&&E.FREE_PLAN_CONFIG==='workers-free-confirmed','Free plan owner confirmation absent');
 check(typeof E.CF_TOKEN==='string'&&E.CF_TOKEN.length>=20&&/^[a-f0-9]{32}$/i.test(E.CF_ACCOUNT||''),'missing owner token/account');
 check(uuid.test(E.CF_D1_ID||'')&&uuid.test(E.EXPECTED_PREVIOUS||''),'missing dedicated D1 or previous version');
 check(/^https:\/\/gamestech-hu-auth\.[a-z0-9-]+\.workers\.dev\/?$/.test(E.CF_ENDPOINT||''),'dedicated workers.dev endpoint required');
 check(hex.test(E.UPDATE_PUBLIC_KEY||'')&&E.UPDATE_PUBLIC_KEY!=='0'.repeat(64),'missing pinned owner public key');
 check(E.SCHEMA_ACK===SCHEMA_BLOB,'owner exact D1 schema acknowledgement absent');
 check(['verify-only','deploy-isolated','bind-signed-release'].includes(E.OPERATION),'invalid operation');
 if(E.OPERATION==='deploy-isolated')check(E.CONFIRM==='DEPLOY-HU-AUTH-ONLY','explicit isolated deployment confirmation absent');
 if(E.OPERATION==='bind-signed-release')check(E.CONFIRM==='BIND-HU-SIGNED-RELEASE-ONLY','explicit signed mapping confirmation absent');
 let mapping=null;
 if(E.OPERATION==='bind-signed-release'||E.OPERATION==='verify-only'&&E.SIGNED_ENVELOPE){
  check(hex.test(E.RELEASE_ENVELOPE_SHA||'')&&sha(Buffer.from(E.SIGNED_ENVELOPE||''))===E.RELEASE_ENVELOPE_SHA,'owner envelope hash mismatch');
  mapping=verifyEnvelope(E.SIGNED_ENVELOPE,E.UPDATE_PUBLIC_KEY,at);
  check(String(mapping.sequence)===E.RELEASE_SEQUENCE&&mapping.asset.sha256===E.RELEASE_ASSET_SHA,'owner release sequence/SHA mismatch');
 }
 return{endpoint:E.CF_ENDPOINT.replace(/\/$/,''),operation:E.OPERATION,mapping,raw:mapping?E.SIGNED_ENVELOPE:null,pub:E.UPDATE_PUBLIC_KEY,previous:E.EXPECTED_PREVIOUS,db:E.CF_D1_ID,account:E.CF_ACCOUNT,token:E.CF_TOKEN};
}
function bindings(v,c){
 check(Array.isArray(v?.bindings),'version bindings unavailable');const m=new Map(v.bindings.map(b=>[b.name,b]));
 check(m.size===v.bindings.length&&[...m.keys()].every(k=>['AUTH_DB','AUTH_PEPPER','AUTH_ORIGIN','UPDATE_PUBLIC_KEY_HEX','UPDATE_SIGNED_JSON'].includes(k)),'unexpected non-HU binding');
 check(m.get('AUTH_DB')?.type==='d1'&&(m.get('AUTH_DB').database_id||m.get('AUTH_DB').id)===c.db,'dedicated D1 ID mismatch');
 check(m.get('AUTH_PEPPER')?.type==='secret_text','dedicated pepper unavailable');
 for(const k of ['AUTH_ORIGIN','UPDATE_PUBLIC_KEY_HEX','UPDATE_SIGNED_JSON'])if(m.has(k))check(m.get(k).type==='plain_text','unexpected binding type');
 if(m.has('AUTH_ORIGIN'))check(m.get('AUTH_ORIGIN').text===c.endpoint,'existing auth origin mismatch');
 if(m.has('UPDATE_PUBLIC_KEY_HEX'))check(m.get('UPDATE_PUBLIC_KEY_HEX').text===c.pub,'existing public key mismatch; no rotation');
 return m;
}
export function exactModules(v){
 check(v?.main_module==='worker.mjs'&&Array.isArray(v.modules)&&v.modules.length===2,'staged modules missing or unexpected');
 for(const [name,hash] of Object.entries(MODULES)){const a=v.modules.filter(x=>x.name===name);check(a.length===1&&a[0].content_type==='application/javascript+module'&&typeof a[0].content_base64==='string'&&gitBlob(Buffer.from(a[0].content_base64,'base64'))===hash,'staged module digest mismatch');}
}
export function checkStaged(v,c){
 exactModules(v);const m=bindings(v,c);check(m.size===(c.mapping?5:4)&&m.get('AUTH_ORIGIN')?.text===c.endpoint&&m.get('UPDATE_PUBLIC_KEY_HEX')?.text===c.pub&&(c.mapping?m.get('UPDATE_SIGNED_JSON')?.text===c.raw:!m.has('UPDATE_SIGNED_JSON')),'staged binding mismatch');
}
export function checkCapabilities(v,c){
 check(own(v,['schema','channel','protocol','scope','public_key_hex','release_ready','sequence'])&&v.schema===1&&v.channel==='stable'&&v.protocol==='device-code-v1'&&v.scope==='hub:update:download'&&v.public_key_hex===c.pub&&v.release_ready===!!c.mapping&&v.sequence===(c.mapping?.sequence??null),'live capability/key/schema/mapping mismatch');
}
export async function run(E,{fetcher=fetch,log=console.log,at=Math.floor(Date.now()/1000),wait=ms=>new Promise(r=>setTimeout(r,ms))}={}){
 const c=config(E,at),base='https://api.cloudflare.com/client/v4/accounts/'+c.account,worker=base+'/workers/workers/'+WORKER,legacy=base+'/workers/scripts/'+WORKER;
 async function req(url,init={}){
  try{return await fetcher(url,{...init,redirect:'error',signal:AbortSignal.timeout(30000)})}catch{throw Error('request failed (no credential or payload logged)')}
 }
 async function cf(url,method='GET',body){
  const r=await req(url,{method,headers:{Authorization:'Bearer '+c.token,Accept:'application/json',...(body?{'Content-Type':'application/json'}:{})},...(body?{body:JSON.stringify(body)}:{})});
  let v;try{v=await r.json()}catch{throw Error('Cloudflare unexpected response')}
  check(r.ok&&v.success===true,'Cloudflare rejected request');return v.result;
 }
 async function active(){
  const r=await cf(legacy+'/deployments'),d=r?.deployments?.[0];check(Array.isArray(d?.versions)&&d.versions.length===1&&d.versions[0].percentage===100&&uuid.test(d.versions[0].version_id),'expected exactly one active previous version');return d.versions[0].version_id;
 }
 const getVersion=id=>cf(worker+'/versions/'+id+'?include=modules');
 async function privacy(){const ss=await cf(legacy+'/script-settings');check(ss&&ss.logpush!==true&&!ss.tail_consumers?.length&&ss.observability?.enabled!==true&&ss.observability?.logs?.enabled!==true&&ss.observability?.traces?.enabled!==true,'disable logging/tracing on HU Worker');}
 async function sources(){
  const mods=[];for(const [name,hash] of Object.entries({...MODULES,'schema.sql':SCHEMA_BLOB})){
   const r=await req('https://raw.githubusercontent.com/'+REPO+'/'+CANDIDATE+'/auth-service/'+name);check(r.ok,'pinned source unavailable');const b=Buffer.from(await r.arrayBuffer());check(gitBlob(b)===hash,'pinned source digest mismatch');if(name!=='schema.sql')mods.push({name,content_type:'application/javascript+module',content_base64:b.toString('base64')});
  }return mods;
 }
 async function releaseAsset(){
  if(!c.mapping)return;const [,tag,file]=c.mapping.asset.url.match(/\/download\/([^/]+)\/([^/]+)$/);
  const r=await req('https://api.github.com/repos/'+REPO+'/releases/tags/'+encodeURIComponent(tag),{headers:{Accept:'application/vnd.github+json','X-GitHub-Api-Version':'2022-11-28'}});check(r.ok,'signed release not public');
  const v=await r.json(),a=(v.assets||[]).filter(x=>x.name===file);
  check(v.tag_name===tag&&v.draft===false&&v.prerelease===false&&a.length===1&&a[0].state==='uploaded'&&a[0].browser_download_url===c.mapping.asset.url&&a[0].digest==='sha256:'+c.mapping.asset.sha256&&a[0].size===c.mapping.asset.size,'public release asset does not match signed ZIP');
 }
 async function deploy(id){const r=await cf(legacy+'/deployments','POST',{strategy:'percentage',versions:[{version_id:id,percentage:100}]});check(uuid.test(r?.id||''),'deployment receipt missing');}
 async function smoke(){
  const cap=await req(c.endpoint+'/v1/hub/update/capabilities');check(cap.ok&&cap.headers.get('cache-control')?.includes('no-store'),'capabilities smoke unavailable');checkCapabilities(await cap.json(),c);
  const page=await req(c.endpoint+'/device');check(page.ok&&page.headers.get('content-security-policy')?.includes("frame-ancestors 'none'")&&page.headers.get('cache-control')?.includes('no-store'),'device page protection unavailable');
  const b=JSON.stringify({id:randomBytes(16).toString('hex'),credential:'0'.repeat(64)}),opts={method:'POST',headers:{Origin:WEB,'Content-Type':'application/json'},body:b};
  const r=await req(c.endpoint+'/v1/login',opts);check(r.status===401&&r.headers.get('access-control-allow-origin')===WEB&&r.headers.get('cache-control')?.includes('no-store')&&(await r.json()).ok===false,'invalid login smoke failed');
  const bad=await req(c.endpoint+'/v1/login',{...opts,headers:{...opts.headers,Origin:'https://invalid.example'}});check(bad.status===403&&!bad.headers.get('access-control-allow-origin'),'invalid origin smoke failed');
 }
 const w=await cf(worker);check(w?.name===WORKER,'dedicated Worker name mismatch');await privacy();const previous=await active();check(previous===c.previous,'active Worker changed');
 const before=await getVersion(previous);check(before?.id===previous,'version readback mismatch');const m=bindings(before,c),mods=await sources();
 if(m.has('UPDATE_SIGNED_JSON')){
  const old=verifyEnvelope(m.get('UPDATE_SIGNED_JSON').text,c.pub,at,true);check(c.operation!=='deploy-isolated','cannot remove existing signed release');
  if(c.mapping)check(c.operation==='verify-only'?c.mapping.sequence>=old.sequence:c.mapping.sequence>old.sequence,'release sequence would not increase');
 }
 if(c.operation==='bind-signed-release'){exactModules(before);check(m.get('AUTH_ORIGIN')?.text===c.endpoint&&m.get('UPDATE_PUBLIC_KEY_HEX')?.text===c.pub,'deploy isolated exact service before binding release');}
 await releaseAsset();
 log('Dedicated Worker, previous version, pinned module/schema blobs and owner Free-plan confirmation verified. D1 schema application owner-attested only.');
 if(c.operation==='verify-only'){log('Read-only preflight complete. No Cloudflare writes.');return{operation:c.operation,writes:0};}
 const newBindings=[{type:'d1',name:'AUTH_DB',database_id:c.db},{type:'inherit',name:'AUTH_PEPPER',version_id:previous},{type:'plain_text',name:'AUTH_ORIGIN',text:c.endpoint},{type:'plain_text',name:'UPDATE_PUBLIC_KEY_HEX',text:c.pub},...(c.mapping?[{type:'plain_text',name:'UPDATE_SIGNED_JSON',text:c.raw}]:[])];
 const staged=await cf(worker+'/versions?deploy=false','POST',{main_module:'worker.mjs',compatibility_date:'2026-01-01',bindings:newBindings,modules:mods,annotations:{'workers/message':'GamesTech HU isolated device auth '+CANDIDATE,'workers/tag':'hu-device-'+CANDIDATE.slice(0,12)}});
 const version=staged?.id;check(uuid.test(version||'')&&version!==previous,'staged version receipt missing');
 const readback=await getVersion(version);check(readback.id===version,'staged readback mismatch');checkStaged(readback,c);check(await active()===previous,'active Worker changed during staging; no deployment made');
 try{
  await deploy(version);let live=false;for(let i=0;i<5;i++){if(await active()===version){live=true;break;}await wait(2000)}
  check(live,'deployed version not confirmed');await privacy();await smoke();
 }catch{
  if(await active()===version){await deploy(previous);check(await active()===previous,'rollback not confirmed');log('Smoke failed; exact previous dedicated Worker version restored.')}else log('Concurrent or unchanged deployment; no rollback attempted.');
  throw Error('isolated Worker smoke failed; website activation prohibited');
 }
 log(c.mapping?'Signed mapping capability and smoke PASS; live owner account/native E2E and Free CPU still required.':'Isolated modules smoke PASS, release mapping deliberately absent. Website unchanged.');
 log('Previous dedicated Worker version: '+previous+'; new version: '+version);return{operation:c.operation,previous,version};
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url)run(process.env).catch(()=>{console.error('STOP: deployment/preflight failed; no website activation. Review protected workflow and dedicated Worker state.');process.exitCode=1;});
