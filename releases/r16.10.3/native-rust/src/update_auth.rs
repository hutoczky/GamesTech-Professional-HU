//! Device authorization client for the dedicated central HUB auth service.
//! The production origin must be configured at build time. No credentials in files or logs.
use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::io::Read;
use std::process::{Command,Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration,Instant};
use url::Url;
use crate::updater::Verified;
const MANAGED_AUTH_ORIGIN:&str="https://gamestech-hu-auth.solidguppy512.chatgpt.site";
const GRANT_PATH:&str="/v1/hub/update/grant";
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
pub(crate) fn base(raw:&str)->Result<Url>{
    let u=Url::parse(raw)?;
    if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some()||u.query().is_some()||u.fragment().is_some()||u.path()!="/"{bail!("Érvénytelen központi hitelesítési origin")}
    // Other managed Sites are never accepted as this dedicated account service.
    if u.host_str().is_some_and(|host|host.ends_with(".chatgpt.site"))&&u.origin().ascii_serialization()!=MANAGED_AUTH_ORIGIN{bail!("Nem ellenőrzött kezelt HUB hitelesítési origin")}
    Ok(u)
}
/// Only the exact managed Sites grant route uses the dedicated app header.
/// The platform consumes its own Authorization header; never send both or retry
/// with an alternate header after a denial. Direct owner-pinned HTTPS remains compatible.
fn grant_auth_header(origin:&Url,path:&str,bearer:Option<&str>)->Result<Option<(&'static str,String)>>{
    match (path,bearer){
        (GRANT_PATH,Some(t))=>{
            if !token(t){bail!("Érvénytelen HUB hozzáférési token")}
            let managed=origin.origin().ascii_serialization()==MANAGED_AUTH_ORIGIN;
            if managed&&(t.len()!=64||!t.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))){bail!("Érvénytelen kezelt HUB hozzáférési token")}
            Ok(Some((if managed{"X-GamesTech-Grant"}else{"Authorization"},format!("Bearer {t}"))))
        }
        (GRANT_PATH,None)=>bail!("Hiányzó HUB hozzáférési token"),
        ("/v1/device/code"|"/v1/device/token",None)=>Ok(None),
        _=>bail!("Nem engedélyezett HUB hitelesítési header/endpoint páros")
    }
}
fn device_valid(d:&Device,origin:&Url)->Result<Url>{
    if !token(&d.device_code)||d.user_code.len()<4||d.user_code.len()>20||!d.user_code.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-')||!(30..=600).contains(&d.expires_in)||!(2..=30).contains(&d.interval){bail!("Érvénytelen HUB hitelesítési kihívás")}
    let uri=Url::parse(&d.verification_uri)?;
    if uri.scheme()!="https"||uri.origin()!=origin.origin()||uri.path()!="/device"||uri.query().is_some()||!uri.username().is_empty()||uri.password().is_some()||uri.fragment().is_some(){bail!("Nem ellenőrzött hitelesítési oldal")}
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
    if let Some((header,value))=grant_auth_header(origin,path,bearer)?{req=req.set(header,&value);}
    let result=req.send_string(&serde_json::to_string(&payload)?);
    let response=match result{Ok(r)=>r,Err(ureq::Error::Status(_,r))=>r,Err(_)=>bail!("Központi HUB hitelesítési kapcsolat sikertelen")};
    if response.status()!=200{bail!("A központi HUB hitelesítés nem engedélyezte a műveletet (HTTP {}).",response.status())}
    let mut b=vec![];response.into_reader().take(64*1024+1).read_to_end(&mut b)?;if b.len()>64*1024{bail!("Túl nagy HUB hitelesítési válasz")};Ok(serde_json::from_slice(&b)?)
}
fn launch_browser(uri:&Url)->Result<()>{
    #[cfg(windows)] {Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler",uri.as_str()]).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;}
    #[cfg(unix)] {Command::new("xdg-open").arg(uri.as_str()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;}
    Ok(())
}
pub struct Authorized{url:String,sha:String,sequence:u64,expires_at:i64}
impl Authorized{
    pub fn check(&self,v:&Verified)->Result<()>{grant_valid(&Grant{url:self.url.clone(),sha256:self.sha.clone(),sequence:self.sequence,expires_at:self.expires_at},v,chrono::Utc::now().timestamp())}
}
pub fn authorize(v:&Verified)->Result<Authorized>{
    let raw=option_env!("GAMESTECH_UPDATE_AUTH_ORIGIN").context("Központi HUB hitelesítés még nincs biztonságosan konfigurálva; nincs letöltés.")?;
    let origin=base(raw)?;
    authorize_with(v,&origin,|path,payload,bearer|post(&origin,path,payload,bearer),launch_browser,|d|std::thread::sleep(d))
}
fn authorize_with<F,L,W>(v:&Verified,origin:&Url,mut send:F,mut launch:L,mut wait:W)->Result<Authorized>
where F:FnMut(&str,serde_json::Value,Option<&str>)->Result<serde_json::Value>,L:FnMut(&Url)->Result<()>,W:FnMut(Duration){
    let d:Device=serde_json::from_value(send("/v1/device/code",serde_json::json!({"client_id":"gamestech-hu-native","scope":"hub:update:download","sequence":v.manifest.sequence}),None)?)?;
    let mut uri=device_valid(&d,origin)?;
    // The short-lived human code is only delivered in the verified browser page fragment.
    // It is never printed to the UI worker log, HTTP query or diagnostics.
    uri.set_fragment(Some(&format!("code={}",d.user_code)));
    println!("[FRISSÍTÉS] Jelentkezz be a megnyitott GamesTech oldalon, és hagyd jóvá a frissítést.");
    launch(&uri)?;
    let start=Instant::now();
    loop{
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakított bejelentkezés")}
        if start.elapsed()>Duration::from_secs(d.expires_in){bail!("A HUB bejelentkezési kérés lejárt.")}
        wait(Duration::from_secs(d.interval));
        if crate::CANCELLED.load(Ordering::SeqCst)||start.elapsed()>Duration::from_secs(d.expires_in){bail!("Megszakított vagy lejárt HUB bejelentkezés")}
        let p:Poll=serde_json::from_value(send("/v1/device/token",serde_json::json!({"client_id":"gamestech-hu-native","device_code":d.device_code}),None)?)?;
        match p.status.as_str(){
            "authorization_pending"=>continue,
            "authorized"=>{let t=p.access_token.context("Hiányzó HUB hozzáférési token")?;if !token(&t){bail!("Érvénytelen HUB hozzáférési token")};let g:Grant=serde_json::from_value(send("/v1/hub/update/grant",serde_json::json!({"sequence":v.manifest.sequence,"sha256":v.manifest.asset.sha256}),Some(&t))?)?;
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
    #[test]fn complete_device_flow_fixture_and_denial(){
        let origin=base("https://example.test/").unwrap();
        let v=Verified{manifest:crate::updater::Manifest{schema:1,channel:"stable".into(),sequence:4,version:"2.0.34-r16.10-4".into(),issued_at:100,expires_at:200,published:true,auth_required:true,asset:crate::updater::Asset{url:"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/tag/file.zip".into(),sha256:"a".repeat(64),tree_sha256:"c".repeat(64),size:1,unpacked_size:1,archive_root:"HUB".into(),launcher_linux:"hub-linux".into(),launcher_windows:"hub.exe".into()}},digest:"b".repeat(64)};
        for denied in [false,true]{
            let mut calls=vec![];let mut polls=0;let mut launch_count=0;let access="t".repeat(32);let device="d".repeat(32);
            let result=authorize_with(&v,&origin,|path,payload,bearer|{
                calls.push(path.to_owned());
                match path{
                    "/v1/device/code"=>{assert!(bearer.is_none());assert_eq!(payload["scope"],"hub:update:download");assert_eq!(payload["sequence"],4);Ok(serde_json::json!({"device_code":device,"user_code":"ABC-123","verification_uri":"https://example.test/device","expires_in":120,"interval":2}))}
                    "/v1/device/token"=>{assert!(bearer.is_none());assert_eq!(payload["device_code"],device);polls+=1;Ok(if polls==1{serde_json::json!({"status":"authorization_pending","access_token":null})}else if denied{serde_json::json!({"status":"denied","access_token":null})}else{serde_json::json!({"status":"authorized","access_token":access})})}
                    "/v1/hub/update/grant"=>{assert!(!denied);assert_eq!(bearer,Some(access.as_str()));assert_eq!(payload["sequence"],4);assert_eq!(payload["sha256"],v.manifest.asset.sha256);Ok(serde_json::json!({"url":v.manifest.asset.url,"sha256":v.manifest.asset.sha256,"sequence":4,"expires_at":chrono::Utc::now().timestamp()+120}))}
                    _=>bail!("Unexpected fixture endpoint")
                }
            },|uri|{assert_eq!(uri.origin(),origin.origin());assert_eq!(uri.path(),"/device");assert_eq!(uri.fragment(),Some("code=ABC-123"));assert!(uri.query().is_none());launch_count+=1;Ok(())},|d|assert_eq!(d,Duration::from_secs(2)));
            assert_eq!(polls,2);assert_eq!(launch_count,1);
            if denied{assert!(result.is_err());assert_eq!(calls.len(),3)}else{result.unwrap().check(&v).unwrap();assert_eq!(calls.len(),4)}
        }
        println!("PASS native complete device-flow state machine and denial using synthetic auth transport; production service remains unconfigured.");
    }
    #[test]fn exact_managed_grant_header_and_direct_compatibility(){
        let managed=base(MANAGED_AUTH_ORIGIN).unwrap();
        let direct=base("https://gamestech-hu-auth.owner.workers.dev").unwrap();
        let custom=base("https://auth.example.test").unwrap();
        let t="a".repeat(64);let value=format!("Bearer {t}");
        assert_eq!(grant_auth_header(&managed,GRANT_PATH,Some(&t)).unwrap(),Some(("X-GamesTech-Grant",value.clone())));
        for origin in [&direct,&custom]{
            assert_eq!(grant_auth_header(origin,GRANT_PATH,Some(&t)).unwrap(),Some(("Authorization",value.clone())));
            assert!(grant_auth_header(origin,GRANT_PATH,Some(&"t".repeat(32))).is_ok());
        }
        for origin in [&managed,&direct,&custom]{
            for path in ["/v1/device/code","/v1/device/token"]{
                assert_eq!(grant_auth_header(origin,path,None).unwrap(),None);
                assert!(grant_auth_header(origin,path,Some(&t)).is_err());
            }
            assert!(grant_auth_header(origin,GRANT_PATH,None).is_err());
            assert!(grant_auth_header(origin,"/v1/hub/update/grant/extra",Some(&t)).is_err());
        }
        for invalid in ["A".repeat(64),"g".repeat(64),"a".repeat(63),format!("{}\r\nAuthorization: x","a".repeat(64))]{
            assert!(grant_auth_header(&managed,GRANT_PATH,Some(&invalid)).is_err());
        }
        for invalid in ["https://other.solidguppy512.chatgpt.site","https://gamestech-hu-auth.solidguppy512.chatgpt.site.evil.test/device","http://gamestech-hu-auth.solidguppy512.chatgpt.site","https://gamestech-hu-auth.solidguppy512.chatgpt.site/?query=evil","https://gamestech-hu-auth.solidguppy512.chatgpt.site:444","https://evil@gamestech-hu-auth.solidguppy512.chatgpt.site"]{
            assert!(base(invalid).is_err());
        }
        // Source mock proves the managed header and legacy direct header are exclusive;
        // post() sends the selected header once with redirects disabled and no fallback.
        println!("PASS exact managed grant header, direct compatibility, no device-route bearer or fallback");
    }
    #[test]fn device_origin_and_grant_binding(){
        let origin=base("https://example.test/").unwrap();
        let d=Device{device_code:"a".repeat(32),user_code:"ABC-123".into(),verification_uri:"https://example.test/device".into(),expires_in:120,interval:3};assert!(device_valid(&d,&origin).is_ok());
        assert!(device_valid(&Device{verification_uri:"https://example.test/device?code=bad".into(),device_code:"a".repeat(32),user_code:"ABC-123".into(),expires_in:120,interval:3},&origin).is_err());
        let malicious=Device{verification_uri:"https://evil.test/device".into(),..d};assert!(device_valid(&malicious,&origin).is_err());assert!(base("http://example.test/").is_err());
        let v=Verified{manifest:crate::updater::Manifest{schema:1,channel:"stable".into(),sequence:4,version:"2.0.34-r16.10-3".into(),issued_at:100,expires_at:200,published:true,auth_required:true,asset:crate::updater::Asset{url:"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/tag/file.zip".into(),sha256:"a".repeat(64),tree_sha256:"c".repeat(64),size:1,unpacked_size:1,archive_root:"HUB".into(),launcher_linux:"hub-linux".into(),launcher_windows:"hub.exe".into()}},digest:"b".repeat(64)};
        let mut grant=Grant{url:v.manifest.asset.url.clone(),sha256:v.manifest.asset.sha256.clone(),sequence:4,expires_at:160};assert!(grant_valid(&grant,&v,150).is_ok());grant.sequence=3;assert!(grant_valid(&grant,&v,150).is_err());grant.sequence=4;grant.expires_at=149;assert!(grant_valid(&grant,&v,150).is_err());
    }
}
