// Deterministic bundle for Sites Worker ESM; exact upstream auth modules remain unchanged.
import {readFile,mkdir,writeFile,cp} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
const root=dirname(fileURLToPath(import.meta.url)),dist=resolve(root,'dist');
const pins={'worker.mjs':'174f4d2aa7d8f8053383c1e5e346d39d8e294bb8','device.mjs':'f40fb96f87945b8b51ea0f9404ea93b68f358855','schema.sql':'bba00094f4e86553b424a5e98a8e067bb3833d6b'};
const git=b=>createHash('sha1').update('blob '+b.length+'\0').update(b).digest('hex');
const sources={};for(const [n,p] of Object.entries(pins)){const b=await readFile(resolve(root,'upstream',n));if(git(b)!==p)throw Error('Upstream blob mismatch: '+n);sources[n]=b.toString('utf8')}
const expected=sources['schema.sql'].split(';').map(x=>x.trim()).filter(Boolean).join(';\n--> statement-breakpoint\n')+';\n';
if(await readFile(resolve(root,'drizzle/0000_auth.sql'),'utf8')!==expected)throw Error('Migration differs from exact upstream schema');
let d=sources['device.mjs'].replace(/^export ((?:async )?function )/gm,'$1');
if(/^export /m.test(d))throw Error('Unexpected upstream export');
let w=sources['worker.mjs'].replace("import {devicePage,handleDevice,publishedRelease} from './device.mjs';",'').replace('export default {','return {');
if(/^(?:import|export) /m.test(w))throw Error('Unexpected upstream module statement');
const adapter=await readFile(resolve(root,'adapter.mjs'),'utf8');
const out='// Exact HU auth PR #11 modules in separate lexical scopes. No external package imports.\nconst __device=(()=>{\n'+d+'\nreturn {devicePage,handleDevice,publishedRelease};\n})();\nconst __worker=(()=>{\nconst {devicePage,handleDevice,publishedRelease}=__device;\n'+w+'\n})();\n'+adapter;
await mkdir(resolve(dist,'server'),{recursive:true});await writeFile(resolve(dist,'server/index.js'),out);
await cp(resolve(root,'drizzle'),resolve(dist,'drizzle'),{recursive:true});
if(!process.argv.includes('--fixture')){
 const m=JSON.parse(await readFile(resolve(root,'.openai/hosting.json'),'utf8'));
 if(typeof m.project_id!=='string'||!m.project_id||m.d1!=='AUTH_DB'||m.static)throw Error('Sites identity/D1 manifest missing');
 await mkdir(resolve(dist,'.openai'),{recursive:true});await writeFile(resolve(dist,'.openai/hosting.json'),JSON.stringify(m,null,2)+'\n');
}
console.log('PASS deterministic exact-module bundle and ordered schema migration, no secrets included');
