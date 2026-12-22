//! Single cross-platform native HUB dispatcher. Exact bundle pin, bounded extraction,
//! no interpreter or temporary script fallback.
use anyhow::{bail,Context,Result};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::fs_tx as f;
const GROUPS:[&str;13]=["mainseq","nomad","dune","honeycomb","starfield","subtlc","scrap","myst4","myst5","7dtd","peripeteia","elite","beamng"];
fn safe(name:&str)->bool{
    if name.is_empty()||name=="."||name==".."||name.ends_with('.')||name.ends_with(' ')||name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'<'|'>'|'?'|'*'|'|'|'"')){return false}
    let s=name.split('.').next().unwrap_or("").to_ascii_uppercase();!["CON","PRN","AUX","NUL","COM1","COM2","COM3","COM4","COM5","COM6","COM7","COM8","COM9","LPT1","LPT2","LPT3","LPT4","LPT5","LPT6","LPT7","LPT8","LPT9"].contains(&s.as_str())
}
fn extract_inner(zip:&Path,stage:&Path,group:&str,hash:&str)->Result<PathBuf>{
    if !GROUPS.contains(&group){bail!("Ismeretlen fordítócsomag")}
    if f::sha_file(zip)?!=hash{bail!("A HUB bundle.zip nem egyezik az ellenőrzött kiadással.")}
    let mut z=zip::ZipArchive::new(fs::File::open(zip)?)?;if z.len()>100000{bail!("Túl nagy HUB ZIP")}
    let dir=stage.join(group);fs::create_dir(&dir)?;let mut total=0u64;let mut count=0;let mut seen=BTreeSet::new();
    for i in 0..z.len(){
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        let mut entry=z.by_index(i)?;let name=entry.name().to_owned();
        let Some(rel)=name.strip_prefix(&format!("{group}/"))else{continue};if rel.is_empty(){continue}
        let rel=rel.trim_end_matches('/');if rel.is_empty()||!rel.split('/').all(safe){bail!("Nem biztonságos belső ZIP fájlnév")}
        if let Some(mode)=entry.unix_mode(){let typ=mode&0o170000;if typ!=0&&typ!=0o100000&&typ!=0o040000{bail!("ZIP link/eszköz nem megengedett")}}
        if !seen.insert(rel.to_lowercase()){bail!("Ütköző belső ZIP útvonal")}
        let dest=dir.join(rel);f::reject_links(&dest)?;
        if entry.is_dir(){fs::create_dir_all(dest)?;continue}
        total=total.checked_add(entry.size()).context("HUB kibontási túlcsordulás")?;if total>1024*1024*1024{bail!("Túl nagy HUB komponens")}
        fs::create_dir_all(dest.parent().context("Hiányzó célmappa")?)?;let mut out=fs::OpenOptions::new().create_new(true).write(true).open(&dest)?;
        let size=entry.size();if std::io::copy(&mut entry,&mut out)?!=size{bail!("Hiányos HUB ZIP bejegyzés")}
        out.flush()?;drop(out);
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;if let Some(mode)=entry.unix_mode(){fs::set_permissions(&dest,fs::Permissions::from_mode(mode&0o755))?;}}
        count+=1;
    }
    if count==0{bail!("Hiányzó HUB komponens")}Ok(dir)
}
fn group(id:&str)->&str{match id{"subnautica2"|"tlc"=>"subtlc",_=>id}}
fn native_beam(action:&str,g:&Path,c:&Path)->Result<()>{
    let exe=f::checked_path(c,Path::new(if cfg!(windows){"beamng_windows.exe"}else{"beamng_linux"}))?;
    let hash=if cfg!(windows){"817c5e0b6a95f0c9aa1071b6d43fa36557c405a2c4ebefa9b747877598fbb807"}else{"1b5f3469250e9f4f62bf55a3003bb83a597057c605b40804cb47a83f3ef0aada"};
    if f::sha_file(&exe)?!=hash{bail!("BeamNG változatlan natív komponens SHA eltérés")}
    #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(&exe,fs::Permissions::from_mode(0o700))?;}
    let status=std::process::Command::new(exe).args(["--action",action,"--game"]).arg(g).status()?;
    if !status.success(){bail!("Natív BeamNG backend hibakód: {:?}",status.code())}Ok(())
}
fn execute(id:&str,action:&str,g:PathBuf,c:PathBuf)->Result<()>{
    match id{
        "dune"=>crate::dune::run(action,g,c),"honeycomb"=>crate::honeycomb::run(action,g,c),"subnautica2"=>crate::sub2::run(action,g,c),
        "7dtd"=>crate::seven_days::run(action,g,c),"peripeteia"=>crate::peripeteia::run(action,g,c),"mainseq"=>crate::main_sequence::run(action,g,c),
        "nomad"=>crate::nomad::run(action,g,c),"starfield"=>crate::starfield::run(action,g,c,None),"myst4"=>crate::myst4::run(action,g,c),
        "myst5"=>crate::myst5::run(action,g,c),"tlc"=>crate::tlc::run(action,g,c),"scrap"=>crate::scrap::run(action,g,c),
        "beamng"=>native_beam(action,&g,&c),
        // User-approved sole legacy exception, exact pinned unchanged third-party binary.
        "elite"=>crate::elite::run(action,g,c),
        "aion2"=>bail!("AION 2 telepítés biztonsági zárolás alatt."),
        _=>bail!("Ismeretlen játékprofil")
    }
}
pub fn audit(root:PathBuf)->Result<i32>{
    let root=fs::canonicalize(root)?;let zip=f::checked_path(&root,Path::new("bundle.zip"))?;
    let hash=option_env!("GAMESTECH_BUNDLE_SHA256").context("Hiányzó beépített HUB SHA-256")?;
    if f::sha_file(&zip)?!=hash{bail!("HUB csomag SHA-256 eltérés")}
    let mut z=zip::ZipArchive::new(fs::File::open(zip)?)?;let mut groups=BTreeSet::new();let mut elite_exception=false;
    for i in 0..z.len(){let mut e=z.by_index(i)?;let name=e.name().to_owned();if e.is_dir(){continue}
        if name.ends_with(".py")||name.ends_with(".pyc")||name.ends_with(".pyd"){bail!("Python runtime maradt a belső csomagban")}
        if let Some((g,_))=name.split_once('/'){groups.insert(g.to_owned());}
        if name.ends_with(".exe"){use std::io::Read;let mut b=vec![];e.read_to_end(&mut b)?;if b.windows(8).any(|x|x==b"MEI\x0c\x0b\x0a\x0b\x0e"){if name=="elite/Elite_Dangerous_Magyar.exe"&&f::sha_bytes(&b)=="e2c786635651cf88a18963e8bc20353fc96866601eabce716762b07064688d20"{elite_exception=true}else{bail!("Nem engedélyezett beágyazott PyInstaller runtime")}}}
    }
    for g in GROUPS{if !groups.contains(g){bail!("Hiányzó HUB adatcsoport: {g}")}}
    if !elite_exception{bail!("A jóváhagyott változatlan Elite kivétel hiányzik.")}
    println!("[OK] Jelölt SHA-256 és komponens-adatok; kizárólag az Elite örökölt patcher tartalmaz beágyazott Python 3.11-et.");
    println!("[KORLÁTOZÁS] Elite Windows ANSI CP1250/UTF-8 előfeltétel; egyéb kódlapon nincs játékfájl-módosítás. Támogatott kódlapon játékbeli teszt még szükséges.");
    if option_env!("GAMESTECH_RELEASE_MODE")==Some("production") {
        let (key,seq,version)=crate::updater::trust()?;
        let origin=crate::update_auth::base(option_env!("GAMESTECH_UPDATE_AUTH_ORIGIN").context("Hiányzó hitelesítési origin")?)?;
        let meta:serde_json::Value=serde_json::from_slice(&fs::read(f::checked_path(&root,Path::new("release_manifest.json"))?)?)?;
        let hex=key.iter().map(|b|format!("{b:02x}")).collect::<String>();
        if meta["version"].as_str()!=Some(version)||meta["sequence"].as_u64()!=Some(seq)||meta["public_key_hex"].as_str()!=Some(hex.as_str())||meta["auth_origin"].as_str()!=Some(origin.origin().ascii_serialization().as_str())||meta["release_blocked"].as_bool()!=Some(false){bail!("Eltérő beépített kiadási konfiguráció")}
        println!("[OK] Kiadási mód, csomag és nyilvános bizalmi konfiguráció ellenőrizve; ez nem éles közzététel.");Ok(0)
    }else{println!("[MEGÁLLÍTÁS] Belső jelölt: éles aláírás, hitelesítés és teljes kiadási ellenőrzés hiányzik.");Ok(33)}
}
pub fn run(root:PathBuf,id:&str,action:&str,game:PathBuf)->Result<i32>{
    if !["install","diagnostics","restore"].contains(&action){bail!("Ismeretlen HUB művelet")}
    if id=="aion2"{bail!("AION 2 telepítés zárolva; nincs módosítás.")}
    let root=fs::canonicalize(root)?;let game=fs::canonicalize(game)?;let this=std::env::current_exe()?;
    if fs::canonicalize(this.parent().context("Érvénytelen HUB futtatási hely")?)?!=root{bail!("A HUB csak saját hiteles csomagjából futtatható.")}
    let hash=option_env!("GAMESTECH_BUNDLE_SHA256").context("Hiányzó beépített HUB csomag SHA-256; nincs telepítés")?;
    let zip=f::checked_path(&root,Path::new("bundle.zip"))?;
    let temp=tempfile::Builder::new().prefix("gamestech-hu-component-").tempdir()?;
    let component=extract_inner(&zip,temp.path(),group(id),hash)?;
    let guarded=!["dune","subnautica2","mainseq","beamng"].contains(&id);
    if guarded{
        let mode=if action=="diagnostics"{"status"}else{"check"};
        let code=crate::build_guard::run(mode,id,game.clone(),action)?;
        if code!=0{return Ok(code)}
    }
    execute(id,action,game.clone(),component)?;
    if guarded{let code=crate::build_guard::run("commit",id,game,action)?;if code!=0{return Ok(code)}}
    Ok(0)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn safe_component_extract_and_tamper(){
        let t=tempfile::tempdir().unwrap();let zip=t.path().join("b.zip");let mut w=zip::ZipWriter::new(fs::File::create(&zip).unwrap());w.start_file("dune/data.txt",zip::write::SimpleFileOptions::default()).unwrap();w.write_all(b"test").unwrap();w.finish().unwrap();let hash=f::sha_file(&zip).unwrap();
        let s=t.path().join("stage");fs::create_dir(&s).unwrap();assert_eq!(fs::read(extract_inner(&zip,&s,"dune",&hash).unwrap().join("data.txt")).unwrap(),b"test");assert!(extract_inner(&zip,&s,"dune",&"a".repeat(64)).is_err());
    }
}
