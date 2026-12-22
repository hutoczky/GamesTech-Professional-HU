// Sites-managed adapter. Uses only the app's own auth; never trusts or reads OAI identity as a GamesTech session.
let nextMaintenance=0;
function landing(){
 const html='<!doctype html><html lang="hu"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>GamesTech HU fiók</title><main><h1>GamesTech HUB</h1><p>A magyarítási HUB frissítéséhez a program indítja a központi jóváhagyást. A helyi böngészőprofil nem központi fiók.</p><p><a href="/device">HUB frissítés jóváhagyása</a></p><p><a href="https://hutoczky.github.io/GamesTech-Professional-HU/">GamesTech magyarítások</a></p></main>';
 return new Response(html,{headers:{'Content-Type':'text/html; charset=utf-8','Cache-Control':'no-store','Content-Security-Policy':"default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",'X-Content-Type-Options':'nosniff','Referrer-Policy':'no-referrer'}});
}
async function maintenance(env,at){
 // One claimed hourly cleanup on successful traffic, no schema writes in request handlers.
 const r=await env.AUTH_DB.prepare("INSERT INTO maintenance_state(name,last_run) VALUES('retention',?) ON CONFLICT(name) DO UPDATE SET last_run=excluded.last_run WHERE last_run<=? RETURNING name").bind(at,at-3600).first();
 if(r)await __worker.scheduled(null,env,null);
}
export default {
 async fetch(req,env,ctx){
  const u=new URL(req.url);
  if(req.method==='GET'&&u.pathname==='/'&&!u.search)return landing();
  const r=await __worker.fetch(req,env,ctx);
  const at=Math.floor(Date.now()/1000);
  if(req.method==='POST'&&r.status>=200&&r.status<300&&env.AUTH_DB&&ctx?.waitUntil&&at>=nextMaintenance){
   nextMaintenance=at+3600;
   ctx.waitUntil(maintenance(env,at).catch(()=>{})); // no credential/account/code or raw errors logged
  }
  return r;
 },
 scheduled(controller,env,ctx){return __worker.scheduled(controller,env,ctx);}
};
