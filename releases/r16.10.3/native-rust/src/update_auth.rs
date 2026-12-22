//! Device authorization client for the dedicated central HUB auth service.
//! The production origin must be configured at build time. No credentials in files or logs.
use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::io::Read;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration,Instant};
use url::Url;
use crate::updater::Verified;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Device{device_code:String,user_code:String,verification_uri:String,expires_in:u64,interval:u64}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Poll{status:String,access_token:Option<String>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant{url:String,sha256:String,sequence:u64,expires_at:i64}
fn token(s:&str)->bool{(20..=512).contains(&s.len())&&s.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'-'|b'_'|b'.'|b'~'))}
fn base(raw:&str)->Result<Url>{let u=Url::parse(raw)?;if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some()||u.query().is_some()||u.fragment().is_some()||u.path()!="/"{bail!("Érvénytelen központi hitelesítési origin")};Ok(u)}
fn device_valid(d:&Device,origin:&Url)->Result<Url>{
    if !token(&d.device_code)||d.user_code.len()<4||d.user_code.len()>20||!d.user_code.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-')||!(30..=600).contains(&d.expires_in)||!(2..=30).contains(&d.interval){bail!("Érvénytelen HUB hitelesítési kihívás")}
    let uri=Url::parse(&d.verification_uri)?;
    if uri.scheme()!="https"||uri.origin()!=origin.origin()||uri.path()!="/device"||!uri.username().is_empty()||uri.password().is_some()||uri.fragment().is_some(){bail!("Nem ellenőrzött hitelesítési oldal")}
    Ok(uri)
}
fn grant_valid(g:&Grant,v:&Verified,now:i64)->Result<()>{
    if g.url!=v.manifest.asset.url||g.sha256!=v.manifest.asset.sha256||g.sequence!=v.manifest.sequence||g.expires_at<now||g.expires_at>now+300{bail!("A HUB letöltési engedély másik csomagra mutat vagy lejárt")}
    Ok(())
}
fn post(origin:&Url,path:&str,payload:serde_json::Value,bearer:Option<&str>)->Result<serde_json::Value>{
    if !["/v1/device/code","/v1/device/token","/v1/hub/update/grant"].contains(&path){bail!("Érvénytelen HUB hitelesítési endpoint")}
    let u=origin.join(path)?;
    let agent=ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(15)).build();
    let mut req=agent.post(u.as_str()).set("Content-Type","application/json").set("Cache-Control","no-store").set("User-Agent","GamesTech-HU-Native-Updater/1");
    if let Some(t)=bearer{if !token(t){bail!("Érvénytelen HUB hozzáférési token")};req=req.set("Authorization",&format!("Bearer {t}"));}
    let result=req.send_string(&serde_json::to_string(&payload)?);
    let response=match result{Ok(r)=>r,Err(ureq::Error::Status(_,r))=>r,Err(_)=>bail!("Központi HUB hitelesítési kapcsolat sikertelen")};
    if response.status()!=200{bail!("A központi HUB hitelesítés nem engedélyezte a műveletet (HTTP {}).",response.status())}
    let mut b=vec![];response.into_reader().take(64*1024+1).read_to_end(&mut b)?;if b.len()>64*1024{bail!("Túl nagy HUB hitelesítési válasz")};Ok(serde_json::from_slice(&b)?)
}
fn launch_browser(uri:&Url)->Result<()>{
    #[cfg(windows)] {Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler",uri.as_str()]).spawn()?;}
    #[cfg(unix)] {Command::new("xdg-open").arg(uri.as_str()).spawn()?;}
    Ok(())
}
pub struct Authorized{url:String,sha:String,sequence:u64,expires_at:i64}
impl Authorized{
    pub fn check(&self,v:&Verified)->Result<()>{grant_valid(&Grant{url:self.url.clone(),sha256:self.sha.clone(),sequence:self.sequence,expires_at:self.expires_at},v,chrono::Utc::now().timestamp())}
}
pub fn authorize(v:&Verified)->Result<Authorized>{
    let raw=option_env!("GAMESTECH_UPDATE_AUTH_ORIGIN").context("Központi HUB hitelesítés még nincs biztonságosan konfigurálva; nincs letöltés.")?;
    let origin=base(raw)?;
    let d:Device=serde_json::from_value(post(&origin,"/v1/device/code",serde_json::json!({"client_id":"gamestech-hu-native","scope":"hub:update:download","sequence":v.manifest.sequence}),None)?)?;
    let uri=device_valid(&d,&origin)?;
    println!("[FRISSÍTÉS] Jelentkezz be a GamesTech oldalon; ellenőrző kód: {}",d.user_code);
    launch_browser(&uri)?;
    let start=Instant::now();
    loop{
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakított bejelentkezés")}
        if start.elapsed()>Duration::from_secs(d.expires_in){bail!("A HUB bejelentkezési kérés lejárt.")}
        std::thread::sleep(Duration::from_secs(d.interval));
        let p:Poll=serde_json::from_value(post(&origin,"/v1/device/token",serde_json::json!({"client_id":"gamestech-hu-native","device_code":d.device_code}),None)?)?;
        match p.status.as_str(){
            "authorization_pending"=>continue,
            "authorized"=>{let t=p.access_token.context("Hiányzó HUB hozzáférési token")?;let g:Grant=serde_json::from_value(post(&origin,"/v1/hub/update/grant",serde_json::json!({"sequence":v.manifest.sequence,"sha256":v.manifest.asset.sha256}),Some(&t))?)?;
                grant_valid(&g,v,chrono::Utc::now().timestamp())?;println!("[OK] Regisztrált HUB hozzáférés ellenőrizve.");return Ok(Authorized{url:g.url,sha:g.sha256,sequence:g.sequence,expires_at:g.expires_at})}
            "denied"|"expired"=>bail!("A HUB bejelentkezés elutasítva vagy lejárt"),
            _=>bail!("Ismeretlen HUB hitelesítési állapot")
        }
    }
}
#[cfg(test)]
pub(crate) fn fixture_grant(v:&Verified)->Result<()> {
    // Fixture-only simulated server response; actual grant verifier is unchanged.
    let now=chrono::Utc::now().timestamp();
    let g=Grant{url:v.manifest.asset.url.clone(),sha256:v.manifest.asset.sha256.clone(),sequence:v.manifest.sequence,expires_at:now+120};
    grant_valid(&g,v,now)?;
    let bad=Grant{sequence:g.sequence+1,..g};if grant_valid(&bad,v,now).is_ok(){bail!("Fixture grant substitution accepted")}
    Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn device_origin_and_grant_binding(){
        let origin=base("https://example.test/").unwrap();
        let d=Device{device_code:"a".repeat(32),user_code:"ABC-123".into(),verification_uri:"https://example.test/device".into(),expires_in:120,interval:3};assert!(device_valid(&d,&origin).is_ok());
        let malicious=Device{verification_uri:"https://evil.test/device".into(),..d};assert!(device_valid(&malicious,&origin).is_err());assert!(base("http://example.test/").is_err());
        let v=Verified{manifest:crate::updater::Manifest{schema:1,channel:"stable".into(),sequence:4,version:"2.0.34-r16.10-3".into(),issued_at:100,expires_at:200,published:true,auth_required:true,asset:crate::updater::Asset{url:"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/tag/file.zip".into(),sha256:"a".repeat(64),tree_sha256:"c".repeat(64),size:1,unpacked_size:1,archive_root:"HUB".into(),launcher_linux:"hub-linux".into(),launcher_windows:"hub.exe".into()}},digest:"b".repeat(64)};
        let mut grant=Grant{url:v.manifest.asset.url.clone(),sha256:v.manifest.asset.sha256.clone(),sequence:4,expires_at:160};assert!(grant_valid(&grant,&v,150).is_ok());grant.sequence=3;assert!(grant_valid(&grant,&v,150).is_err());grant.sequence=4;grant.expires_at=149;assert!(grant_valid(&grant,&v,150).is_err());
    }
}
