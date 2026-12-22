//! Signed update verification, safe staged extraction and recoverable side-by-side promotion.
//! No production key is embedded in an internal candidate. No unsigned fallback exists.
use anyhow::{bail,Context,Result};
use base64::{engine::general_purpose::STANDARD,Engine};
use ed25519_dalek::{Signature,VerifyingKey};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::fs::{self,File};
use std::io::{Read,Write};
use std::path::{Component,Path,PathBuf};
use url::Url;
use crate::fs_tx as f;
const MANIFEST_URL:&str="https://hutoczky.github.io/GamesTech-Professional-HU/latest-signed.json";
const DOMAIN:&[u8]=b"GAMESTECH-HU-UPDATE-v1\0";
const MAX_MANIFEST:usize=1024*1024;
const MAX_ARCHIVE:u64=2*1024*1024*1024;
const MAX_UNPACKED:u64=4*1024*1024*1024;
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{signed:String,signature:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset{pub url:String,pub sha256:String,pub tree_sha256:String,pub size:u64,pub unpacked_size:u64,pub archive_root:String,pub launcher_linux:String,pub launcher_windows:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest{pub schema:u32,pub channel:String,pub sequence:u64,pub version:String,pub issued_at:i64,pub expires_at:i64,pub published:bool,pub auth_required:bool,pub asset:Asset}
pub struct Verified{pub manifest:Manifest,pub digest:String}
fn hash_valid(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))}
fn hex32(s:&str)->Result<[u8;32]>{
    if !hash_valid(s){bail!("Érvénytelen updater publikus kulcs")}
    let mut b=[0u8;32];for (i,v) in b.iter_mut().enumerate(){*v=u8::from_str_radix(&s[i*2..i*2+2],16)?}Ok(b)
}
fn safe_component(s:&str)->bool{
    if s.is_empty()||s=="."||s==".."||s.ends_with('.')||s.ends_with(' ')||s.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'<'|'>'|'?'|'*'|'|'|'"')){return false}
    let stem=s.split('.').next().unwrap_or("").to_ascii_uppercase();
    !["CON","PRN","AUX","NUL","COM1","COM2","COM3","COM4","COM5","COM6","COM7","COM8","COM9","LPT1","LPT2","LPT3","LPT4","LPT5","LPT6","LPT7","LPT8","LPT9"].contains(&stem.as_str())
}
fn semver(v:&str)->Result<[u32;6]>{
    let re=regex::Regex::new(r"^(\d+)\.(\d+)\.(\d+)-r(\d+)\.(\d+)(?:-(\d+))?(?:-[A-Za-z0-9._-]+)?$")?;
    let caps=re.captures(v).context("Ismeretlen kiadásazonosító")?;let mut result=[0u32;6];
    for(i,n)in result.iter_mut().enumerate(){if let Some(c)=caps.get(i+1){*n=c.as_str().parse()?}}
    Ok(result)
}
fn secure_url(s:&str)->Result<Url>{
    let u=Url::parse(s)?;
    if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some()||u.fragment().is_some(){bail!("Nem biztonságos frissítési HTTPS URL")}
    Ok(u)
}
fn asset_url(s:&str)->Result<Url>{
    let u=secure_url(s)?;
    if u.host_str()!=Some("github.com")||!u.path().starts_with("/hutoczky/GamesTech-Professional-HU/releases/download/")||u.query().is_some(){bail!("Nem engedélyezett kiadási hely")}
    Ok(u)
}
pub fn verify_envelope(bytes:&[u8],key:&[u8;32],now:i64)->Result<Verified>{
    if bytes.len()>MAX_MANIFEST{bail!("Túl nagy aláírt frissítési leíró")}
    let e:Envelope=serde_json::from_slice(bytes)?;
    let signed=STANDARD.decode(e.signed)?;
    if signed.len()>MAX_MANIFEST/2{bail!("Túl nagy aláírt payload")}
    let sig=Signature::from_slice(&STANDARD.decode(e.signature)?)?;
    let mut msg=DOMAIN.to_vec();msg.extend_from_slice(&signed);
    VerifyingKey::from_bytes(key)?.verify_strict(&msg,&sig).context("A frissítés aláírása érvénytelen; nincs telepítés.")?;
    let m:Manifest=serde_json::from_slice(&signed)?;
    if m.schema!=1||m.channel!="stable"||m.sequence==0||!m.published{bail!("Nem közzétett stabil kiadás")}
    if m.issued_at>now+300||m.expires_at<now||m.expires_at<=m.issued_at||m.expires_at-m.issued_at>30*86400{bail!("Lejárt vagy hibás aláírt frissítési időbélyeg")}
    semver(&m.version)?;
    let a=&m.asset;
    asset_url(&a.url)?;
    if !hash_valid(&a.sha256)||!hash_valid(&a.tree_sha256)||a.size==0||a.size>MAX_ARCHIVE||a.unpacked_size==0||a.unpacked_size>MAX_UNPACKED||!safe_component(&a.archive_root)||!safe_component(&a.launcher_linux)||!safe_component(&a.launcher_windows){bail!("Érvénytelen aláírt csomagleíró")}
    Ok(Verified{manifest:m,digest:f::sha_bytes(&signed)})
}
#[derive(Default,Serialize,Deserialize)]
pub struct ReplayState{pub highest_seen:u64,pub seen_digest:String,pub highest_committed:u64}
pub fn check_replay(v:&Verified,current_version:&str,current_sequence:u64,state:&ReplayState)->Result<bool>{
    let m=&v.manifest;
    if m.sequence<current_sequence||m.sequence<state.highest_seen||m.sequence<state.highest_committed||semver(&m.version)?<semver(current_version)?{bail!("Régi vagy visszajátszott kiadás; nincs visszaváltás.")}
    if m.sequence==state.highest_seen&&state.seen_digest!=v.digest{bail!("Azonos sorszámú, eltérő aláírt csomag; biztonsági leállás.")}
    if m.sequence==current_sequence{
        if m.version!=current_version{bail!("Azonos sorszámú, eltérő verzió.")}
        return Ok(false)
    }
    Ok(true)
}
pub fn read_state(path:&Path)->Result<ReplayState>{
    f::reject_links(path)?;
    if path.exists(){Ok(serde_json::from_slice(&fs::read(path)?)?)}else{Ok(ReplayState::default())}
}
pub fn save_state(path:&Path,state:&ReplayState)->Result<()>{f::atomic_write(path,&serde_json::to_vec_pretty(state)?)}
fn request(mut url:Url,asset:bool,timeout:std::time::Duration)->Result<ureq::Response>{
    let agent=ureq::AgentBuilder::new().redirects(0).timeout_connect(std::time::Duration::from_secs(12)).timeout_read(timeout).build();
    for _ in 0..5{
        let host=url.host_str().unwrap_or("");
        if asset{
            if !["github.com","release-assets.githubusercontent.com","objects.githubusercontent.com"].contains(&host){bail!("Nem engedélyezett frissítési átirányítás")}
            if host=="github.com" {asset_url(url.as_str())?;}
        }else if host!="hutoczky.github.io"||url.path()!="/GamesTech-Professional-HU/latest-signed.json"{bail!("Nem engedélyezett manifest cím")}
        let result=agent.get(url.as_str()).set("User-Agent","GamesTech-HU-Native-Updater/1").set("Cache-Control","no-cache").call();
        let resp=match result{Ok(r)=>r,Err(ureq::Error::Status(_,r))=>r,Err(e)=>return Err(e.into())};
        let code=resp.status();
        if (200..300).contains(&code){return Ok(resp)}
        if [301,302,303,307,308].contains(&code){let loc=resp.header("Location").context("Hiányos HTTPS átirányítás")?;url=secure_url(url.join(loc)?.as_str())?;}
        else{bail!("Frissítési HTTP hiba: {code}")}
    }
    bail!("Túl sok frissítési átirányítás")
}
fn download(v:&Verified,dest:&Path,grant:&crate::update_auth::Authorized)->Result<()> {
    if !v.manifest.auth_required{bail!("A HUB kiadás regisztrált hozzáférést igényel.")};grant.check(v)?;
    let a=&v.manifest.asset;
    let r=request(asset_url(&a.url)?,true,std::time::Duration::from_secs(60))?;
    if let Some(size)=r.header("Content-Length").and_then(|s|s.parse::<u64>().ok()){if size!=a.size{bail!("A csomag mérete eltér az aláírt adattól")}}
    let mut reader=r.into_reader();let mut file=fs::OpenOptions::new().write(true).create_new(true).open(dest)?;
    let mut total=0u64;let mut b=[0u8;256*1024];let mut last=0;
    loop{
        if crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst){bail!("Frissítés megszakítva, nincs telepítés")}
        let n=reader.read(&mut b)?;if n==0{break}total=total.checked_add(n as u64).context("Túl nagy csomag")?;if total>a.size{bail!("A csomag mérete eltér")}
        file.write_all(&b[..n])?;
        let progress=total.saturating_mul(100)/a.size;if progress/5>last/5{println!("[FRISSÍTÉS] Letöltés: {progress}%");last=progress;}
    }
    file.sync_all()?;drop(file);if total!=a.size||f::sha_file(dest)?!=a.sha256{bail!("SHA-256 vagy méret eltérés; nincs telepítés.")}
    println!("[FRISSÍTÉS] Aláírás és teljes csomag SHA-256 ellenőrzés sikeres.");Ok(())
}
fn zip_rel(name:&str,root:&str)->Result<PathBuf>{
    let n=name.trim_end_matches('/');
    if n.starts_with('/')||n.contains('\\')||n.contains("//"){bail!("Nem biztonságos ZIP útvonal")}
    let mut components=n.split('/');
    if components.next()!=Some(root){bail!("Eltérő ZIP gyökérkönyvtár")}
    let mut p=PathBuf::new();
    for c in components{if !safe_component(c){bail!("Nem biztonságos ZIP útvonal: {name}")}p.push(c);}
    Ok(p)
}
pub fn verify_tree(root:&Path,v:&Verified)->Result<()> {
    verify_existing_tree(root,&v.manifest.version,&v.manifest.asset.tree_sha256,&v.manifest.asset.launcher_linux,&v.manifest.asset.launcher_windows)
}
pub fn verify_existing_tree(root:&Path,version:&str,tree_sha256:&str,linux:&str,windows:&str)->Result<()> {
    let identity=f::checked_path(root,Path::new("release_manifest.json"))?;
    let m:serde_json::Value=serde_json::from_slice(&fs::read(identity)?)?;
    if m["version"].as_str()!=Some(version){bail!("A kibontott programverzió nem az aláírt kiadás.")}
    let sums_path=f::checked_path(root,Path::new("SHA256SUMS.txt"))?;
    if f::sha_file(&sums_path)?!=tree_sha256{bail!("A staging SHA256SUMS fájl nem egyezik az aláírt faazonosítóval.")}
    let text=f::read_text(&sums_path)?;
    let mut expected=BTreeMap::new();
    for line in text.lines(){
        let (hash,path)=line.split_once("  ").context("Érvénytelen fájl SHA-256 lista")?;
        if !hash_valid(hash)||path=="SHA256SUMS.txt"{bail!("Érvénytelen fájl SHA-256 lista")}
        let rel=Path::new(path);
        if path.contains('\\')||rel.components().any(|c|!matches!(c,Component::Normal(_)))||expected.insert(path.to_owned(),hash.to_owned()).is_some(){bail!("Érvénytelen vagy ismétlődő hash útvonal")}
    }
    let mut found=BTreeSet::new();
    for e in walkdir::WalkDir::new(root).follow_links(false){
        let e=e?;if e.path()==root{continue}f::reject_links(e.path())?;
        if e.file_type().is_dir(){continue}
        if !e.file_type().is_file(){bail!("Nem szabályos fájl a kiadásban")}
        let rel=e.path().strip_prefix(root)?.to_string_lossy().replace('\\',"/");
        if rel=="SHA256SUMS.txt"{continue}
        let hash=expected.get(&rel).context("Nem nyilvántartott fájl a kiadásban")?;
        if f::sha_file(e.path())?!=*hash{bail!("Kibontott fájl SHA-256 eltérés: {rel}")}
        found.insert(rel);
    }
    if found.len()!=expected.len(){bail!("Hiányzó fájl a kiadási hash listából")}
    for exe in [linux,windows]{if !f::checked_path(root,Path::new(exe))?.is_file(){bail!("A natív launcher hiányzik: {exe}")}}
    Ok(())
}
pub(crate) fn extract_verified(zip:&Path,stage:&Path,v:&Verified)->Result<PathBuf>{
    let a=&v.manifest.asset;
    if fs::metadata(zip)?.len()!=a.size||f::sha_file(zip)?!=a.sha256{bail!("Az ellenőrzött csomag megváltozott")}
    f::reject_links(stage)?;if stage.exists(){bail!("A staging mappa már létezik")}
    fs::create_dir(stage)?;
    let mut arc=zip::ZipArchive::new(File::open(zip)?)?;
    if arc.len()>50_000{bail!("Túl sok ZIP elem")}
    let mut seen=BTreeSet::new();let mut total=0u64;
    let root=stage.join(&a.archive_root);fs::create_dir(&root)?;
    for i in 0..arc.len(){
        if crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst){bail!("Megszakított kibontás")}
        let mut item=arc.by_index(i)?;let name=item.name().to_owned();let rel=zip_rel(&name,&a.archive_root)?;
        if rel.as_os_str().is_empty(){if !item.is_dir(){bail!("Érvénytelen ZIP gyökér")};continue}
        let key=rel.to_string_lossy().replace('\\',"/").to_lowercase();
        if !seen.insert(key){bail!("Ismétlődő vagy Windows alatt ütköző ZIP-név")}
        if let Some(mode)=item.unix_mode(){let typ=mode&0o170000;if typ!=0&&typ!=0o100000&&typ!=0o040000{bail!("Nem szabályos ZIP fájl, link vagy eszköz")};if mode&0o7000!=0{bail!("Nem megengedett kiadási jogosultság")}}
        let dest=root.join(rel);f::reject_links(&dest)?;
        if item.is_dir(){fs::create_dir_all(dest)?;continue}
        total=total.checked_add(item.size()).context("Túl nagy ZIP")?;if total>a.unpacked_size||total>MAX_UNPACKED{bail!("Túl nagy kibontott csomag")}
        fs::create_dir_all(dest.parent().context("Hiányzó célmappa")?)?;
        let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&dest)?;
        let expected=item.size();let count=std::io::copy(&mut item,&mut out)?;if count!=expected{bail!("Hiányos ZIP fájl")}
        out.sync_all()?;
        #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;if let Some(mode)=item.unix_mode(){fs::set_permissions(&dest,fs::Permissions::from_mode(mode&0o777))?;}}
    }
    if total!=a.unpacked_size{bail!("A kibontott csomag mérete eltér")}
    verify_tree(&root,v)?;println!("[FRISSÍTÉS] Kibontott fájlok teljes ellenőrzése sikeres.");Ok(root)
}
#[derive(Serialize,Deserialize)]struct SwapPlan{schema:u32,active:String,stage:String,backup:String,failed:String,phase:String}
fn sibling_name(p:&Path,parent:&Path)->Result<String>{if p.parent()!=Some(parent){bail!("A frissítési mappák nem egy meghajtón vannak")};let n=p.file_name().and_then(|n|n.to_str()).context("Érvénytelen frissítési név")?;if !safe_component(n){bail!("Érvénytelen frissítési név")};Ok(n.into())}
fn plan_write(path:&Path,plan:&SwapPlan)->Result<()>{f::atomic_write(path,&serde_json::to_vec_pretty(plan)?)}
fn recover_swap(parent:&Path,journal:&Path)->Result<()> {
    f::reject_links(journal)?;
    if !journal.is_file(){return Ok(())}
    let p:SwapPlan=serde_json::from_slice(&fs::read(journal)?)?;
    if p.schema!=1||!["prepared","backed_up","promoted","committed"].contains(&p.phase.as_str())||[&p.active,&p.stage,&p.backup,&p.failed].iter().any(|n|!safe_component(n))||[&p.active,&p.stage,&p.backup,&p.failed].into_iter().collect::<BTreeSet<_>>().len()!=4{bail!("Érvénytelen frissítési napló")}
    let active=parent.join(&p.active);let backup=parent.join(&p.backup);let failed=parent.join(&p.failed);
    for path in [&active,&backup,&failed]{f::reject_links(path)?;}
    if p.phase=="committed"{if !active.is_dir()||!backup.is_dir(){bail!("A frissítési állapot kézi ellenőrzést igényel.")};f::remove_file_safe(journal)?;return Ok(())}
    if backup.exists(){
        if active.exists(){if failed.exists(){bail!("Visszaállítási cél foglalt; megőrizzük mindkét csomagot.")}fs::rename(&active,&failed)?;}
        fs::rename(&backup,&active)?;
    }
    if !active.is_dir(){bail!("Nem található visszaállítható korábbi program.")}
    f::remove_file_safe(journal)?;println!("[FRISSÍTÉS] Korábbi működő verzió visszaállítva.");Ok(())
}
pub fn recover_exact(active:&Path,staged:&Path,backup:&Path,failed:&Path,journal:&Path)->Result<()>{
    let parent=active.parent().context("Hiányzó frissítési szülő")?;
    if journal.parent()!=Some(parent)||!journal.is_file(){bail!("Nincs függő frissítési napló")}
    let p:SwapPlan=serde_json::from_slice(&fs::read(journal)?)?;
    if p.active!=sibling_name(active,parent)?||p.stage!=sibling_name(staged,parent)?||p.backup!=sibling_name(backup,parent)?||p.failed!=sibling_name(failed,parent)?{bail!("A frissítési napló nem ehhez a telepítéshez tartozik")}
    recover_swap(parent,journal)
}
pub fn promote<F>(active:&Path,staged:&Path,backup:&Path,failed:&Path,journal:&Path,health:F)->Result<()>
where F:FnOnce(&Path)->Result<()>{
    let parent=active.parent().context("Hiányzó telepítési könyvtár")?;
    if journal.parent()!=Some(parent)||[active,staged,backup,failed,journal].into_iter().collect::<BTreeSet<_>>().len()!=5{bail!("Ütköző frissítési mappák")}
    for p in [active,staged,backup,failed,journal]{f::reject_links(p)?;}
    // A previous interrupted promotion is always rolled back before new work.
    recover_swap(parent,journal)?;
    if !active.is_dir()||!staged.is_dir()||backup.exists()||failed.exists(){bail!("Nem biztonságos frissítési staging/mentési állapot")}
    let mut p=SwapPlan{schema:1,active:sibling_name(active,parent)?,stage:sibling_name(staged,parent)?,backup:sibling_name(backup,parent)?,failed:sibling_name(failed,parent)?,phase:"prepared".into()};
    plan_write(journal,&p)?;
    let result=(||->Result<()>{
        fs::rename(active,backup)?;p.phase="backed_up".into();plan_write(journal,&p)?;
        fs::rename(staged,active)?;p.phase="promoted".into();plan_write(journal,&p)?;
        health(active).context("Az új alkalmazás egészségpróbája sikertelen")?;
        p.phase="committed".into();plan_write(journal,&p)?;
        Ok(())
    })();
    match result{Ok(())=>{f::remove_file_safe(journal)?;Ok(())},Err(e)=>{recover_swap(parent,journal)?;Err(e)}}
}
pub fn trust()->Result<([u8;32],u64,&'static str)>{
    let key=hex32(option_env!("GAMESTECH_UPDATE_PUBLIC_KEY_HEX").context("A kiadás aláírási kulcsa nincs biztonságosan konfigurálva; frissítés tiltva.")?)?;
    let seq:u64=option_env!("GAMESTECH_UPDATE_CURRENT_SEQUENCE").context("Hiányzik az aláírt kiadás sorszáma")?.parse()?;
    let version=option_env!("GAMESTECH_UPDATE_CURRENT_VERSION").context("Hiányzik a kiadásazonosító")?;
    Ok((key,seq,version))
}
pub fn state_root()->Result<PathBuf>{Ok(f::user_state_base()?.join("GamesTech/HUHub/update"))}
/// Production update requires a real pinned publisher key and an authenticated central
/// session grant before download. Never install silently or bypass registration.
pub fn prepare(root:PathBuf,platform:&str,parent_pid:u32)->Result<()> {
    if !["linux","windows"].contains(&platform)||((platform=="windows")!=cfg!(windows)){bail!("Eltérő platform")}
    let (key,seq,version)=trust()?;
    let exe=std::env::current_exe()?;let app=fs::canonicalize(root)?;
    if fs::canonicalize(exe.parent().context("Érvénytelen futtatási hely")?)?!=app{bail!("A frissítő csak saját telepítési mappáját módosíthatja.")}
    let state_root=state_root()?;let _lock=f::state_lock(&state_root)?;
    let replay=state_root.join("replay.json");let mut state=read_state(&replay)?;
    let response=request(secure_url(MANIFEST_URL)?,false,std::time::Duration::from_secs(15))?;
    let mut bytes=Vec::new();response.into_reader().take(MAX_MANIFEST as u64+1).read_to_end(&mut bytes)?;
    let v=verify_envelope(&bytes,&key,chrono::Utc::now().timestamp())?;
    if !check_replay(&v,version,seq,&state)?{println!("[OK] Már a legfrissebb verzió fut.");return Ok(())}
    if !v.manifest.auth_required{bail!("A kiadás regisztrált hozzáférése nem ellenőrzött; nincs frissítés.")}
    let grant=crate::update_auth::authorize(&v)?;
    state.highest_seen=v.manifest.sequence;state.seen_digest=v.digest.clone();save_state(&replay,&state)?;
    let parent=app.parent().context("Hiányzó telepítési könyvtár")?;
    let work=tempfile::Builder::new().prefix(".gamestech-update-").tempdir_in(parent)?;
    let archive=work.path().join("update.zip");download(&v,&archive,&grant)?;
    let candidate=extract_verified(&archive,&work.path().join("unpack"),&v)?;
    // Archive and complete tree verified; remove downloaded duplicate before handoff.
    f::remove_file_safe(&archive)?;
    crate::update_handoff::schedule(&app,platform,parent_pid,&v,&bytes,&candidate,work)
}
#[cfg(test)]mod tests{
    use super::*;
    use ed25519_dalek::{SigningKey,Signer};
    fn signed(m:&Manifest,key:&SigningKey)->Vec<u8>{let data=serde_json::to_vec(m).unwrap();let mut message=DOMAIN.to_vec();message.extend(&data);serde_json::to_vec(&Envelope{signed:STANDARD.encode(data),signature:STANDARD.encode(key.sign(&message).to_bytes())}).unwrap()}
    fn manifest()->Manifest{Manifest{schema:1,channel:"stable".into(),sequence:3,version:"2.0.34-r16.10-3-native-rust".into(),issued_at:100,expires_at:200,published:true,auth_required:false,asset:Asset{url:"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/test/test.zip".into(),sha256:"a".repeat(64),tree_sha256:"c".repeat(64),size:1024,unpacked_size:1024,archive_root:"HUB".into(),launcher_linux:"hub-linux".into(),launcher_windows:"hub.exe".into()}}}
    #[test]fn signature_tamper_expiry_downgrade_and_replay(){
        let key=SigningKey::from_bytes(&[7;32]);let m=manifest();let envelope=signed(&m,&key);let v=verify_envelope(&envelope,&key.verifying_key().to_bytes(),150).unwrap();
        assert!(check_replay(&v,"2.0.34-r16.10-2-native-win32-dune-16051",2,&ReplayState::default()).unwrap());
        assert!(check_replay(&v,"2.0.34-r16.10-4-native-rust",4,&ReplayState::default()).is_err());
        let mut e:Envelope=serde_json::from_slice(&envelope).unwrap();let mut body=STANDARD.decode(&e.signed).unwrap();body[10]^=1;e.signed=STANDARD.encode(body);
        assert!(verify_envelope(&serde_json::to_vec(&e).unwrap(),&key.verifying_key().to_bytes(),150).is_err());
        assert!(verify_envelope(&envelope,&key.verifying_key().to_bytes(),201).is_err());
        let mut other=m.clone();other.asset.sha256="b".repeat(64);let v2=verify_envelope(&signed(&other,&key),&key.verifying_key().to_bytes(),150).unwrap();
        let st=ReplayState{highest_seen:3,seen_digest:v.digest.clone(),highest_committed:2};
        assert!(check_replay(&v2,"2.0.34-r16.10-2",2,&st).is_err());assert!(check_replay(&v,"2.0.34-r16.10-2",2,&st).unwrap());
    }
    #[test]fn actual_signed_zip_extract_and_tamper_rejected(){
        let t=tempfile::tempdir().unwrap();let zpath=t.path().join("candidate.zip");
        let mut m=manifest();let files=vec![("release_manifest.json",serde_json::to_vec(&serde_json::json!({"version":m.version.clone()})).unwrap()),("hub-linux",b"native-linux".to_vec()),("hub.exe",b"native-win".to_vec())];
        let sums=files.iter().map(|(n,b)|format!("{}  {n}\n",f::sha_bytes(b))).collect::<String>().into_bytes();
        let size=files.iter().map(|(_,b)|b.len() as u64).sum::<u64>()+sums.len() as u64;
        let mut w=zip::ZipWriter::new(File::create(&zpath).unwrap());
        for (n,b) in &files{w.start_file(format!("HUB/{n}"),zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();w.write_all(b).unwrap();}
        w.start_file("HUB/SHA256SUMS.txt",zip::write::SimpleFileOptions::default()).unwrap();w.write_all(&sums).unwrap();w.finish().unwrap();
        m.asset.size=fs::metadata(&zpath).unwrap().len();m.asset.sha256=f::sha_file(&zpath).unwrap();m.asset.unpacked_size=size;m.asset.tree_sha256=f::sha_bytes(&sums);
        let key=SigningKey::from_bytes(&[9;32]);let v=verify_envelope(&signed(&m,&key),&key.verifying_key().to_bytes(),150).unwrap();
        let stage=t.path().join("stage");
        let root=extract_verified(&zpath,&stage,&v).unwrap();assert_eq!(fs::read(root.join("hub-linux")).unwrap(),b"native-linux");
        // An attacker changing both extracted bytes and the unsigned local list must still fail.
        let replacement=b"tampered native executable";
        fs::write(root.join("hub-linux"),replacement).unwrap();
        let locally_rehashed=files.iter().map(|(n,b)|format!("{}  {n}\n",f::sha_bytes(if *n=="hub-linux"{replacement.as_slice()}else{b}))).collect::<String>();
        fs::write(root.join("SHA256SUMS.txt"),locally_rehashed).unwrap();assert!(verify_tree(&root,&v).is_err());
        let mut corrupt=fs::read(&zpath).unwrap();corrupt[5]^=1;fs::write(&zpath,corrupt).unwrap();
        let bad=t.path().join("bad");assert!(extract_verified(&zpath,&bad,&v).is_err());assert!(!bad.exists());
    }
    #[test]fn interrupted_swap_recovers_old_root(){
        let t=tempfile::tempdir().unwrap();let active=t.path().join("active");let backup=t.path().join("backup");let stage=t.path().join("staged");let failed=t.path().join("failed");let journal=t.path().join("journal.json");
        fs::create_dir(&backup).unwrap();fs::write(backup.join("version"),b"old").unwrap();
        fs::create_dir(&stage).unwrap();fs::write(stage.join("version"),b"new").unwrap();
        let p=SwapPlan{schema:1,active:"active".into(),stage:"staged".into(),backup:"backup".into(),failed:"failed".into(),phase:"prepared".into()};
        plan_write(&journal,&p).unwrap();assert!(recover_exact(&active,&stage,&backup,&t.path().join("wrong"),&journal).is_err());recover_exact(&active,&stage,&backup,&failed,&journal).unwrap();
        assert_eq!(fs::read(active.join("version")).unwrap(),b"old");assert!(stage.exists());assert!(!failed.exists());assert!(!journal.exists());
    }
    #[test]fn unsafe_zip_paths_rejected(){
        for n in ["HUB/../evil","HUB/CON.txt","HUB/foo:bar","HUB/x\\y","/HUB/file","HUB//file","other/file"]{assert!(zip_rel(n,"HUB").is_err(),"{n}")}
        assert_eq!(zip_rel("HUB/data/file.zip","HUB").unwrap(),Path::new("data/file.zip"));
    }
    #[test]fn staged_swap_rolls_back_on_failed_health_and_retains_backup_on_success(){
        let t=tempfile::tempdir().unwrap();let active=t.path().join("active");let staged=t.path().join("staged");let backup=t.path().join("backup");let failed=t.path().join("failed");let journal=t.path().join("journal.json");
        fs::create_dir(&active).unwrap();fs::create_dir(&staged).unwrap();fs::write(active.join("version"),b"old").unwrap();fs::write(staged.join("version"),b"new").unwrap();
        assert!(promote(&active,&staged,&backup,&failed,&journal,|a|{assert_eq!(fs::read(a.join("version")).unwrap(),b"new");bail!("failed launch")}).is_err());
        assert_eq!(fs::read(active.join("version")).unwrap(),b"old");assert_eq!(fs::read(failed.join("version")).unwrap(),b"new");assert!(!backup.exists());
        fs::rename(&failed,&staged).unwrap();promote(&active,&staged,&backup,&failed,&journal,|_|Ok(())).unwrap();
        assert_eq!(fs::read(active.join("version")).unwrap(),b"new");assert_eq!(fs::read(backup.join("version")).unwrap(),b"old");
    }
}
