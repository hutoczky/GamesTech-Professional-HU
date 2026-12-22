import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {generateKeyPairSync,sign} from 'node:crypto';
import {CANDIDATE,MODULES,SCHEMA_BLOB,gitBlob,sha,config,verifyEnvelope,checkCapabilities,run} from './deploy-device.mjs';
const wf=await readFile('.github/workflows/hu-auth-manual-deploy.yml','utf8');
assert.match(wf,/workflow_dispatch:/);assert.match(wf,/default: verify-only/);assert.doesNotMatch(wf,/^\s{2}(push|pull_request|schedule|workflow_call):/m);
assert.match(wf,/github\.actor == 'hutoczky'/);assert.match(wf,/environment: hu-auth-deploy/);
const fixtureWf=await readFile('.github/workflows/hu-auth-device-deploy-fixture.yml','utf8');assert.doesNotMatch(fixtureWf,/secrets\.|environment: hu-auth-deploy|node auth-deploy\/deploy-device\.mjs/);
const {privateKey,publicKey}=generateKeyPairSync('ed25519'),pub=publicKey.export({format:'der',type:'spki'}).subarray(-32).toString('hex'),at=Math.floor(Date.now()/1000);
const previous='aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',staged='bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',receipt='cccccccc-cccc-4ccc-8ccc-cccccccccccc',db='dddddddd-dddd-4ddd-8ddd-dddddddddddd',endpoint='https://gamestech-hu-auth.fixture.workers.dev',token='fixture-not-a-real-credential';
const E={GITHUB_REPOSITORY:'hutoczky/GamesTech-Professional-HU',GITHUB_REF:'refs/heads/main',GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_ACTOR:'hutoczky',FREE_PLAN_ACK:'true',FREE_PLAN_CONFIG:'workers-free-confirmed',CF_TOKEN:token,CF_ACCOUNT:'a'.repeat(32),CF_D1_ID:db,EXPECTED_PREVIOUS:previous,CF_ENDPOINT:endpoint,UPDATE_PUBLIC_KEY:pub,SCHEMA_ACK:SCHEMA_BLOB,OPERATION:'verify-only'};
const asset={url:'https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/fixture/test.zip',sha256:'c'.repeat(64),tree_sha256:'d'.repeat(64),size:123,unpacked_size:456,archive_root:'HUB',launcher_linux:'hub-linux',launcher_windows:'hub.exe'};
const m={schema:1,channel:'stable',sequence:17,version:'fixture-only',issued_at:at-10,expires_at:at+600,published:true,auth_required:true,asset};
const makeEnvelope=v=>{const b=Buffer.from(JSON.stringify(v));return JSON.stringify({signed:b.toString('base64'),signature:sign(null,Buffer.concat([Buffer.from('GAMESTECH-HU-UPDATE-v1\0'),b]),privateKey).toString('base64')});};
const raw=makeEnvelope(m),mapped={...E,OPERATION:'bind-signed-release',CONFIRM:'BIND-HU-SIGNED-RELEASE-ONLY',SIGNED_ENVELOPE:raw,RELEASE_ENVELOPE_SHA:sha(Buffer.from(raw)),RELEASE_SEQUENCE:'17',RELEASE_ASSET_SHA:asset.sha256};
assert.equal(verifyEnvelope(raw,pub,at).sequence,17);
for(const [k,v] of [['GITHUB_REF','refs/heads/candidate'],['GITHUB_ACTOR','not-owner'],['FREE_PLAN_ACK','false'],['CF_ENDPOINT','https://formatxsuite.com'],['SCHEMA_ACK','wrong'],['OPERATION','deploy-isolated']])assert.throws(()=>config({...E,[k]:v},at));
assert.throws(()=>config({...mapped,RELEASE_ASSET_SHA:'0'.repeat(64)},at));assert.throws(()=>verifyEnvelope(makeEnvelope({...m,asset:{...asset,url:'https://evil.example/zip'}}),pub,at));assert.throws(()=>verifyEnvelope(makeEnvelope({...m,expires_at:at-1}),pub,at));assert.throws(()=>verifyEnvelope(JSON.stringify({...JSON.parse(raw),signature:Buffer.alloc(64).toString('base64')}),pub,at));
const source={};for(const [name,hash] of Object.entries({...MODULES,'schema.sql':SCHEMA_BLOB})){const r=await fetch('https://raw.githubusercontent.com/hutoczky/GamesTech-Professional-HU/'+CANDIDATE+'/auth-service/'+name,{redirect:'error'});assert(r.ok);source[name]=Buffer.from(await r.arrayBuffer());assert.equal(gitBlob(source[name]),hash)}
const mods=Object.keys(MODULES).map(name=>({name,content_type:'application/javascript+module',content_base64:source[name].toString('base64')}));
const baseBindings=[{type:'d1',name:'AUTH_DB',database_id:db},{type:'secret_text',name:'AUTH_PEPPER'}],newBindings=[...baseBindings,{type:'plain_text',name:'AUTH_ORIGIN',text:endpoint},{type:'plain_text',name:'UPDATE_PUBLIC_KEY_HEX',text:pub}];
function fixture({initialMapped=false,badSmoke=false,badAsset=false,badStaged=false,initialDevice=false}={}){
 let active=previous,body=null;const writes=[],logs=[];
 const previousVersion={id:previous,bindings:initialDevice||initialMapped?[...newBindings,...(initialMapped?[{type:'plain_text',name:'UPDATE_SIGNED_JSON',text:raw}]:[])]:baseBindings,...(initialDevice||initialMapped?{main_module:'worker.mjs',modules:mods}:{})};
 const json=(x,status=200,h={})=>Response.json(x,{status,headers:h}),ok=result=>json({success:true,result});
 const fetcher=async(url,opt={})=>{
  const u=new URL(url),method=opt.method||'GET';if(u.hostname==='raw.githubusercontent.com'){assert(!opt.headers?.Authorization);return new Response(source[u.pathname.split('/').pop()]);}
  if(u.hostname==='api.github.com'){assert(!opt.headers?.Authorization);return json({tag_name:'fixture',draft:false,prerelease:false,assets:[{name:'test.zip',state:'uploaded',browser_download_url:asset.url,size:asset.size,digest:'sha256:'+(badAsset?'0'.repeat(64):asset.sha256)}]});}
  if(u.origin===endpoint){assert(!opt.headers?.Authorization);if(u.pathname.endsWith('/capabilities'))return json({schema:1,channel:'stable',protocol:'device-code-v1',scope:'hub:update:download',public_key_hex:pub,release_ready:!!body?.bindings?.some(b=>b.name==='UPDATE_SIGNED_JSON'),sequence:body?.bindings?.some(b=>b.name==='UPDATE_SIGNED_JSON')?17:null},badSmoke?503:200,{'Cache-Control':'no-store'});if(u.pathname==='/device')return new Response('',{headers:{'Cache-Control':'no-store','Content-Security-Policy':"frame-ancestors 'none'"}});return opt.headers.Origin==='https://hutoczky.github.io'?json({ok:false},401,{'Access-Control-Allow-Origin':opt.headers.Origin,'Cache-Control':'no-store'}):json({ok:false},403);}
  assert.equal(u.hostname,'api.cloudflare.com');assert.equal(opt.headers.Authorization,'Bearer '+token);assert(u.pathname.includes('/gamestech-hu-auth'));
  if(method==='POST'){writes.push(u.pathname);const b=JSON.parse(opt.body);if(u.pathname.endsWith('/versions')){assert.equal(u.search,'?deploy=false');body=b;assert.equal(b.modules.length,2);assert.equal(b.bindings.find(x=>x.name==='AUTH_PEPPER').version_id,previous);assert(!b.bindings.find(x=>x.name==='AUTH_PEPPER').text);return ok({id:staged});}if(u.pathname.endsWith('/deployments')){active=b.versions[0].version_id;return ok({id:receipt});}throw Error('unexpected write');}
  if(u.pathname.endsWith('/script-settings'))return ok({logpush:false,observability:{enabled:false}});
  if(u.pathname.endsWith('/deployments'))return ok({deployments:[{versions:[{version_id:active,percentage:100}]}]});
  if(u.pathname.endsWith('/versions/'+previous))return ok(previousVersion);
  if(u.pathname.endsWith('/versions/'+staged)){const b=body.bindings.map(x=>x.name==='AUTH_PEPPER'?{type:'secret_text',name:'AUTH_PEPPER'}:x);return ok({id:staged,main_module:'worker.mjs',modules:badStaged?[mods[0]]:mods,bindings:b});}
  if(u.pathname.endsWith('/gamestech-hu-auth'))return ok({name:'gamestech-hu-auth'});
  throw Error('unexpected fixture URL');
 };
 return {fetcher,log:x=>logs.push(x),writes,logs,active:()=>active,wait:async()=>{}};
}
let f=fixture();assert.equal((await run(E,{...f,at})).writes,0);assert.equal(f.writes.length,0);
f=fixture();await run({...E,OPERATION:'deploy-isolated',CONFIRM:'DEPLOY-HU-AUTH-ONLY'},{...f,at});assert.equal(f.writes.length,2);assert.equal(f.active(),staged);
f=fixture({initialDevice:true});await run(mapped,{...f,at});assert.equal(f.writes.length,2);assert.equal(f.active(),staged);
f=fixture({initialDevice:true,badAsset:true});await assert.rejects(run(mapped,{...f,at}));assert.equal(f.writes.length,0);
f=fixture({initialMapped:true});await assert.rejects(run(mapped,{...f,at}));assert.equal(f.writes.length,0);
f=fixture({badStaged:true});await assert.rejects(run({...E,OPERATION:'deploy-isolated',CONFIRM:'DEPLOY-HU-AUTH-ONLY'},{...f,at}));assert.equal(f.writes.length,1);assert.equal(f.active(),previous);
f=fixture({badSmoke:true});await assert.rejects(run({...E,OPERATION:'deploy-isolated',CONFIRM:'DEPLOY-HU-AUTH-ONLY'},{...f,at}));assert.equal(f.writes.length,3);assert.equal(f.active(),previous);
assert(!f.logs.join('\n').includes(token));assert.throws(()=>checkCapabilities({schema:1,channel:'stable',protocol:'device-code-v1',scope:'hub:update:download',public_key_hex:pub,release_ready:false,sequence:null},config(mapped,at)));
console.log('PASS owner-only manual workflow; exact pinned modules+schema, verify-only zero writes, explicit isolated staging, signed mapping and ZIP digest, sequence replay refusal, bad staged module refusal, live capability fail closed and exact rollback. No actual Cloudflare request, secret, release, or owner account used.');
