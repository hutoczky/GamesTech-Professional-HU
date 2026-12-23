'use strict';
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const fs = require('node:fs/promises');
const http = require('node:http');
const path = require('node:path');
const cryptoNode = require('node:crypto');

const KEY = 'gamestech_member_v2';
const SESSION = 'gamestech_session_v1';
const EMAIL = 'recovery-fixture@example.invalid';
const OLD_PASSWORD = 'fixture-original-42';
const NEW_PASSWORD = 'fixture-new-89';
const INVALID = 'AAAAAAAA-BBBBBBBB-CCCCCCCC-DDDDDDDD';
const GENERIC = 'A jelszó nem állítható vissza a megadott adatokkal. Kizárólag az ebben a böngészőben korábban mentett és aktivált, még fel nem használt kulcs érvényes. Kulcs nélkül a jelszó nem állítható vissza.';
const sha = value => cryptoNode.createHash('sha256').update(value).digest('hex');
const types = {'.html':'text/html; charset=utf-8','.js':'application/javascript; charset=utf-8','.css':'text/css; charset=utf-8','.json':'application/json','.png':'image/png','.svg':'image/svg+xml','.jpg':'image/jpeg','.webp':'image/webp','.woff2':'font/woff2'};
const root = path.resolve(__dirname, '..');

async function serve(){
  const server = http.createServer(async(req,res)=>{
    try{
      const url = new URL(req.url,'http://127.0.0.1');
      const file = path.resolve(root, '.' + decodeURIComponent(url.pathname === '/' ? '/index.html' : url.pathname));
      if (!file.startsWith(root+path.sep)) {res.writeHead(403);res.end();return;}
      const bytes=await fs.readFile(file);res.writeHead(200,{'Content-Type':types[path.extname(file)]||'application/octet-stream'});res.end(bytes);
    }catch{res.writeHead(404);res.end();}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  return server;
}
const stored = page => page.evaluate(key=>JSON.parse(localStorage.getItem(key)),KEY);
const opens = page => page.evaluate(()=>window.__recoveryTestOpened.length);
const authChoice = (page, action) => page.locator('[data-auth-choice="'+action+'"]');
const submit = (page, form) => page.locator('button[form="'+form+'"]');
const waitText = async (page, selector, text) => {
  await page.waitForFunction(({selector,text})=>document.querySelector(selector)?.textContent===text,{selector,text});
};
async function account(page) {await page.locator('.top-join').click();await page.locator('#modal').waitFor({state:'visible'});}
async function loginForm(page) {await account(page);await authChoice(page,'login').click();await page.locator('#login-form').waitFor();}
async function enterLogin(page,password,email=EMAIL){
  await page.locator('#login-email').fill(email);
  await page.locator('#login-password').fill(password);
  await submit(page,'login-form').click();
}
async function logout(page){
  if (!(await page.locator('.logout-member').isVisible())) await account(page);
  await page.locator('.logout-member').click();
  await authChoice(page,'login').waitFor();
}
async function prepareKey(page,password=OLD_PASSWORD){
  await authChoice(page,'recovery-key').click();
  await page.locator('#recovery-current-password').fill(password);
  await submit(page,'recovery-key-form').click();
  await page.locator('#new-recovery-key').waitFor();
  const key=await page.locator('#new-recovery-key').inputValue();
  assert.match(key,/^[0-9A-F]{8}(?:-[0-9A-F]{8}){3}$/);
  return key;
}
async function resetForm(page){
  await authChoice(page,'forgot-password').click();
  await page.locator('#recovery-reset-form').waitFor();
  const txt=await page.locator('#modal-body').textContent();
  assert.match(txt,/E-mailt nem küldünk/);
  assert.match(txt,/ezen a böngészőn/);
  assert.match(txt,/Kulcs nélkül/);
}
async function attemptReset(page,{email=EMAIL,key=INVALID,password=NEW_PASSWORD,confirm=password}={}){
  await page.locator('#reset-email').fill(email);
  await page.locator('#reset-key').fill(key);
  await page.locator('#reset-password').fill(password);
  await page.locator('#reset-confirm').fill(confirm);
  await submit(page,'recovery-reset-form').click();
}
async function checkFailure(page){
  await waitText(page,'#recovery-reset-error',GENERIC);
}
async function createContext(browser,base,viewport){
  const ctx=await browser.newContext({viewport});
  await ctx.addInitScript(()=>{
    window.__recoveryTestOpened=[];
    window.open=(url)=>{window.__recoveryTestOpened.push(String(url));return null;};
  });
  const denied=[];
  // Recovery works fully locally; external release metadata and images are unnecessary.
  await ctx.route('**/*',route=>{
    const url=new URL(route.request().url());
    const b=new URL(base);
    if(url.origin===b.origin)return route.continue();
    denied.push([route.request().method(),url.pathname]);
    return route.abort();
  });
  return {ctx,denied};
}
async function main(){
  const server=await serve();
  const base=process.env.GHU_BASE_URL||'http://127.0.0.1:'+server.address().port+'/';
  const browser=await chromium.launch({headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
  try {
    const {ctx,denied}=await createContext(browser,base,{width:1366,height:850});
    const p=await ctx.newPage();
    const errors=[];
    p.on('pageerror',e=>errors.push(String(e.message)));
    await p.goto(base,{waitUntil:'domcontentloaded'});
    // Anonymous download asks for central registration; a previously saved local account can still open the requested public asset.
    await p.locator('[data-action="games"]').first().click();
    await p.locator('#modal .protected-link').first().click();
    await authChoice(p,'central-register').waitFor();
    assert.equal(await authChoice(p,'central-reset').isVisible(),true,'new account recovery is available on account chooser');
    assert.equal(await opens(p),0,'anonymous download must remain gated');
    // Ordinary signed-out visitors find the recovery function directly,
    // before entering any credentials or creating a fixture account.
    assert.equal(await authChoice(p,'forgot-password').isVisible(),true);
    await resetForm(p);
    assert.equal(await opens(p),0,'opening recovery must not grant access');
    await p.locator('.back-login').click();
    assert.equal(await authChoice(p,'forgot-password').isVisible(),true,'login also exposes recovery');
    const loginText=await p.locator('#modal-body').textContent();
    assert.doesNotMatch(loginText,/statikus verzió|tesztverzió|demó/i);
    await p.locator('.back-auth').click();
    // Simulate the exact legacy local record produced before central registration existed.
    // Legacy recovery must remain functional with the central service enabled, without network.
    await p.evaluate(({key,email,hash})=>localStorage.setItem(key,JSON.stringify({name:'Recovery Fixture',email,passwordHash:hash,registeredAt:'2026-01-01'})),{key:KEY,email:EMAIL,hash:sha(OLD_PASSWORD)});
    await authChoice(p,'login').click();
    await enterLogin(p,OLD_PASSWORD);
    await p.waitForFunction(()=>window.__recoveryTestOpened.length===1);
    assert.equal((await stored(p)).email,EMAIL);
    assert.equal((await stored(p)).passwordHash,sha(OLD_PASSWORD));

    // The local key is only available after password verification and explicit saved confirmation.
    await account(p);
    await authChoice(p,'recovery-key').click();
    await p.locator('#recovery-current-password').fill('incorrect');
    await submit(p,'recovery-key-form').click();
    await waitText(p,'#recovery-key-error','A jelenlegi jelszó ellenőrzése sikertelen.');
    assert.equal((await stored(p)).recoveryKeyHash,undefined);
    await p.locator('#recovery-current-password').fill(OLD_PASSWORD);
    await submit(p,'recovery-key-form').click();
    await p.locator('#new-recovery-key').waitFor();
    const first=await p.locator('#new-recovery-key').inputValue();
    assert.match(first,/^[0-9A-F]{8}(?:-[0-9A-F]{8}){3}$/);
    await submit(p,'recovery-activate-form').click();
    await waitText(p,'#recovery-activate-error','Előbb mentsd el a kulcsot, majd jelöld be a megerősítést.');
    assert.equal((await stored(p)).recoveryKeyHash,undefined);
    await p.locator('#recovery-activate-form input[name=saved]').check();
    await submit(p,'recovery-activate-form').click();
    await authChoice(p,'recovery-key').waitFor();
    const snapshot=await stored(p);
    assert.equal(snapshot.recoveryKeyHash,sha('gamestech-local-recovery-v1:'+first.toLowerCase().replace(/-/g,'')));
    assert.ok(!JSON.stringify(snapshot).includes(first));
    assert.ok(!JSON.stringify(snapshot).includes(first.toLowerCase().replace(/-/g,'')));
    assert.ok(!JSON.stringify(snapshot).includes(OLD_PASSWORD));

    // Canceling a replacement must preserve the previous key. Activating replacement consumes old validity.
    const canceled=await prepareKey(p);
    assert.notEqual(canceled,first);
    await p.locator('.back-auth').click();
    assert.equal((await stored(p)).recoveryKeyHash,snapshot.recoveryKeyHash);
    const valid=await prepareKey(p);
    assert.notEqual(valid,first);
    assert.notEqual(valid,canceled);
    await p.locator('#recovery-activate-form input[name=saved]').check();
    await submit(p,'recovery-activate-form').click();
    await authChoice(p,'recovery-key').waitFor();
    const active=await stored(p);
    assert.notEqual(active.recoveryKeyHash,snapshot.recoveryKeyHash);
    assert.equal(active.recoveryKeyHash,sha('gamestech-local-recovery-v1:'+valid.toLowerCase().replace(/-/g,'')));

    // A second tab with an actual previously valid session must be revoked by password reset.
    const other=await ctx.newPage();
    await other.goto(base,{waitUntil:'domcontentloaded'});
    await loginForm(other);
    await enterLogin(other,OLD_PASSWORD);
    await other.locator('.logout-member').waitFor();
    await logout(p);
    await authChoice(p,'login').click();
    await resetForm(p);
    const networkBefore=denied.length;
    await attemptReset(p,{key:first}); await checkFailure(p);
    await attemptReset(p,{key:canceled}); await checkFailure(p);
    await attemptReset(p,{key:INVALID}); await checkFailure(p);
    await attemptReset(p,{email:'nonexistent@example.invalid',key:valid}); await checkFailure(p);
    await attemptReset(p,{key:valid,confirm:'different-confirmation'});
    await waitText(p,'#recovery-reset-error','A két új jelszó nem egyezik.');
    assert.deepEqual(await stored(p),active,'failed attempts must not mutate the record');
    await attemptReset(p,{key:valid.toLowerCase()});
    await p.locator('#login-form').waitFor();
    const changed=await stored(p);
    assert.equal(changed.passwordHash,sha(NEW_PASSWORD));
    assert.equal(changed.recoveryKeyHash,undefined);
    assert.match(changed.sessionRevision,/^[a-f0-9]{32}$/);
    assert.equal(await p.evaluate(k=>sessionStorage.getItem(k),SESSION),null);
    assert.equal(await opens(p),1,'reset must not grant an automatic download');
    assert.equal(denied.length,networkBefore,'recovery must not make any external requests');
    await other.waitForFunction(()=>!document.querySelector('.top-join').classList.contains('account-active'));
    await other.keyboard.press('Escape');
    await other.locator('[data-action="games"]').first().click();
    await other.locator('#modal .protected-link').first().click();
    await authChoice(other,'login').waitFor();
    assert.equal(await opens(other),0,'old session must not grant download access');
    await other.close();

    // Replay is rejected; old password fails; new password works and only normal login restores access.
    await resetForm(p);
    await attemptReset(p,{key:valid,password:'replay-password-99'});
    await checkFailure(p);
    assert.deepEqual(await stored(p),changed);
    await p.locator('.back-login').click();
    await enterLogin(p,OLD_PASSWORD);
    await waitText(p,'#login-error','Hibás jelszó.');
    await enterLogin(p,NEW_PASSWORD);
    await p.locator('.logout-member').waitFor();
    assert.match(await p.evaluate(k=>sessionStorage.getItem(k),SESSION),/fixture@example\.invalid/);
    const newKey=await prepareKey(p,NEW_PASSWORD);
    assert.notEqual(newKey,valid);
    await p.locator('.back-auth').click();
    assert.equal((await stored(p)).recoveryKeyHash,undefined);
    await p.keyboard.press('Escape');
    await p.locator('[data-action="games"]').first().click();
    await p.locator('#modal .protected-link').first().click();
    await p.waitForFunction(()=>window.__recoveryTestOpened.length===2);
    assert.equal(errors.length,0,errors.join('|'));
    await ctx.close();

    // Existing profile without a key and no account both get the same generic failure.
    const legacy=await createContext(browser,base,{width:390,height:844});
    const l=await legacy.ctx.newPage();
    await l.goto(base,{waitUntil:'domcontentloaded'});
    await account(l);
    assert.equal(await authChoice(l,'forgot-password').isVisible(),true,'mobile recovery is available on public account chooser');
    await resetForm(l);
    await attemptReset(l,{key:INVALID});
    await checkFailure(l);
    assert.equal(await l.evaluate(k=>localStorage.getItem(k),KEY),null);
    await l.evaluate(({key,email,hash})=>localStorage.setItem(key,JSON.stringify({name:'Legacy fixture',email,passwordHash:hash,registeredAt:'2026-01-01'})),{key:KEY,email:EMAIL,hash:sha(OLD_PASSWORD)});
    await attemptReset(l,{key:INVALID});
    await checkFailure(l);
    assert.equal((await stored(l)).passwordHash,sha(OLD_PASSWORD));
    await l.locator('.back-login').click();
    await enterLogin(l,OLD_PASSWORD);
    await l.locator('.logout-member').waitFor();
    const legacyKey=await prepareKey(l);
    assert.match(legacyKey,/^[0-9A-F-]{35}$/);
    await l.keyboard.press('Escape');
    assert.equal(await l.locator('#new-recovery-key').count(),0,'closing must remove plaintext recovery key from hidden DOM');
    assert.equal((await stored(l)).recoveryKeyHash,undefined);
    await legacy.ctx.close();
    console.log('PASS: public desktop/mobile recovery entry, local recovery, explicit save/rotation/cancel, one-time consumption, generic denial, cross-tab session revocation, old password rejection, new password accepted, anonymous and authenticated download gate, mobile legacy profile, no external recovery calls');
  } finally {await browser.close();await new Promise(resolve=>server.close(resolve));}
}
main().catch(e=>{console.error(e.stack||e);process.exitCode=1;});
