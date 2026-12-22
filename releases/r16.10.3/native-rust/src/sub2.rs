use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::fs::{self,OpenOptions};
use std::io::Write;
use std::path::{Path,PathBuf};
use crate::{fs_tx as f,vdf};
const BASE:&str="Subnautica2/Content/Paks/";
const PATCH:&str="Subnautica2/Content/Paks/pakchunk9999-Windows_P.pak";
const MOD_CFG:&str="Subnautica2/Binaries/Win64/ue4ss/Mods/mods.txt";
const MOD_ENABLED:&str="Subnautica2/Binaries/Win64/ue4ss/Mods/GamesTechHU/enabled.txt";
const MOD_SCRIPT:&str="Subnautica2/Binaries/Win64/ue4ss/Mods/GamesTechHU/Scripts/main.lua";
const LEGACY:[&str;5]=[
 "Subnautica2/Content/Paks/Subnautica2-Windows_HU.pak","Subnautica2/Content/Paks/Subnautica2-Windows_HU.utoc","Subnautica2/Content/Paks/Subnautica2-Windows_HU.ucas",
 "Subnautica2/Content/Paks/~mods/GamesTech_Subnautica2_HU_P.pak","Subnautica2/Content/Paks/GamesTech_Subnautica2_HU_P.pak"];
const SIDE:[(&str,&str);2]=[("Subnautica2/Content/Paks/pakchunk9999-Windows_P.utoc","Subnautica2/Content/Paks/global.utoc"),("Subnautica2/Content/Paks/pakchunk9999-Windows_P.ucas","Subnautica2/Content/Paks/global.ucas")];
const STATE:&str=".gamestech_sub2_r162";
const LOCK:&str=".gamestech_sub2_r162.lock";
struct Policy{originals:[(&'static str,u64);3],side_sizes:[u64;2]}
fn production()->Policy{Policy{originals:[("Subnautica2-Windows.pak",94131859),("Subnautica2-Windows.utoc",12290895),("Subnautica2-Windows.ucas",16638304544)],side_sizes:[950,4065568]}}
#[derive(Deserialize)]struct Qa{pak_sha256:String,translated_different:u64,keys:u64,unresolved:u64}
#[derive(Clone,Serialize,Deserialize)]struct Entry{before:Option<String>,after:Option<String>,backup:Option<String>,new:Option<String>}
#[derive(Serialize,Deserialize)]struct Info{version:u32,game:String,patch_sha:String,phase:String,files:BTreeMap<String,Entry>}
fn allowed(rel:&str)->bool{rel==PATCH||rel==MOD_CFG||rel==MOD_ENABLED||LEGACY.contains(&rel)||SIDE.iter().any(|(a,_)|*a==rel)}
fn target(g:&Path,rel:&str)->Result<PathBuf>{
    if !allowed(rel){bail!("Ismeretlen célútvonal: {rel}")}
    f::checked_path(g,Path::new(rel))
}
fn state(g:&Path)->Result<PathBuf>{let p=g.join(STATE);f::reject_links(&p)?;if p.exists()&&!p.is_dir(){bail!("Érvénytelen GamesTech állapot.")}Ok(p)}
struct Lock(PathBuf);
impl Drop for Lock{fn drop(&mut self){let _=f::remove_file_safe(&self.0);}}
fn lock(g:&Path)->Result<Lock>{let p=g.join(LOCK);f::reject_links(&p)?;let mut file=OpenOptions::new().create_new(true).write(true).open(&p).context("Másik Subnautica2 művelet vagy korábbi megszakított zárolás; kézi ellenőrzés szükséges.")?;if let Err(e)=write!(file,"{}",std::process::id()){let _=f::remove_file_safe(&p);return Err(e.into())};Ok(Lock(p))}
fn buildcheck(g:&Path,p:&Policy)->Result<()> {
    let common=g.parent().context("Steam manifest hiányzik")?;
    let mf=common.parent().context("Steam manifest hiányzik")?.join("appmanifest_1962700.acf");
    if !common.file_name().and_then(|n|n.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("common"))||!mf.is_file(){bail!("Steam manifest hiányzik; WinGDK/Epic build nem igazolt.")}
    let a=vdf::appstate(&mf)?;let dir=g.file_name().and_then(|s|s.to_str()).context("Érvénytelen játékmappa")?;
    if a.text("appid")?!=Some("1962700")||a.text("buildid")?!=Some("26960618")||a.text("installdir")?.map_or(true,|s|!s.eq_ignore_ascii_case(dir))||!["","4"].contains(&a.text("StateFlags")?.unwrap_or("")){bail!("Nem a teljesen telepített 26960618 Steam-build. Friss export szükséges.")}
    for(n,size)in p.originals{let path=g.join(BASE).join(n);f::reject_links(&path)?;if !path.is_file()||fs::metadata(path)?.len()!=size{bail!("Eltérő eredeti játékarchívum: {n}")}}
    Ok(())
}
fn companions(g:&Path,p:&Policy)->Result<BTreeMap<String,Vec<u8>>>{
    let mut r=BTreeMap::new();
    for (i,(dest,src)) in SIDE.iter().enumerate(){let path=f::checked_path(g,Path::new(src))?;
        if !path.is_file()||fs::metadata(&path)?.len()!=p.side_sizes[i]{bail!("Eltérő global IoStore méret: {src}")}
        let bytes=fs::read(path)?;if i==0&&!bytes.starts_with(b"-==--==--==--==-"){bail!("Érvénytelen global UTOC fejléc.")}
        r.insert(dest.to_string(),bytes);
    }
    Ok(r)
}
fn digest(p:&Path,check_cancel:bool)->Result<Option<String>>{
    f::reject_links(p)?;
    if !p.exists(){return Ok(None)}
    if !p.is_file(){bail!("Nem szabályos fájl: {}",p.display())}
    Ok(Some(f::sha_file_mode(p,check_cancel)?))
}
fn load(g:&Path,st:&Path)->Result<Info>{
    let marker=st.join("state.json");f::reject_links(&marker)?;
    let v:Info=serde_json::from_slice(&fs::read(marker)?)?;
    let path=f::path_string(g)?;let same=if cfg!(windows){v.game.eq_ignore_ascii_case(&path)}else{v.game==path};
    if !same||v.version!=1||!["installing","installed","restoring"].contains(&v.phase.as_str())||!v.files.contains_key(PATCH)||v.files.keys().any(|k|!allowed(k)){bail!("Érvénytelen GamesTech állapot.")}
    Ok(v)
}
fn save(st:&Path,info:&Info)->Result<()>{f::atomic_write(&st.join("state.json"),&serde_json::to_vec_pretty(info)?)}
fn backup_file(st:&Path,name:&Option<String>,hash:&Option<String>,check_cancel:bool)->Result<Option<PathBuf>>{
    match(hash,name){
        (None,None)=>Ok(None),
        (Some(h),Some(n))=>{
            if !regex::Regex::new(r"^\d+\.(before|after)$")?.is_match(n){bail!("Érvénytelen mentésnév.")}
            let path=f::checked_path(st,Path::new(n))?;
            if !path.is_file()||f::sha_file_mode(&path,check_cancel)?!=*h{bail!("Sérült mentés: {n}")}
            Ok(Some(path))
        }
        _=>bail!("Hiányos mentési leírás.")
    }
}
fn verify(g:&Path,st:&Path,info:&Info,allow_original:bool,check_cancel:bool)->Result<()> {
    let mut names=BTreeSet::new();
    for (rel,e) in &info.files{
        let actual=digest(&target(g,rel)?,check_cancel)?;
        if actual!=e.after&&(!allow_original||actual!=e.before){bail!("Külső módosítás, nem írjuk felül: {rel}")}
        for (n,h) in [(&e.backup,&e.before),(&e.new,&e.after)]{
            if let Some(name)=n{if !names.insert(name){bail!("Ismétlődő mentésnév")}}
            backup_file(st,n,h,check_cancel)?;
        }
    }
    Ok(())
}
fn apply(g:&Path,st:&Path,info:&Info,original:bool,check_cancel:bool)->Result<()> {
    for(rel,e)in &info.files{
        if check_cancel&&crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst){bail!("Megszakítva")}
        let p=target(g,rel)?;let actual=digest(&p,check_cancel)?;
        if actual!=e.before&&actual!=e.after{bail!("Külső módosítás, nem írjuk felül: {rel}")}
        let (hash,name)=if original{(&e.before,&e.backup)}else{(&e.after,&e.new)};
        if &actual==hash{continue}
        match backup_file(st,name,hash,check_cancel)?{
            None=>f::remove_file_safe(&p)?,
            Some(src)=>f::copy_atomic_verified(&src,&p,hash.as_ref().unwrap(),check_cancel)?
        }
    }
    Ok(())
}
fn cleanup(st:&Path,info:&Info)->Result<()> {
    let mut names=BTreeSet::new();names.insert("state.json".to_owned());
    for e in info.files.values(){for n in [&e.backup,&e.new].into_iter().flatten(){names.insert(n.clone());}}
    for e in fs::read_dir(st)?{let e=e?;let name=e.file_name().to_string_lossy().to_string();let path=e.path();f::reject_links(&path)?;
        if !e.file_type()?.is_file()||!names.contains(&name){bail!("Ismeretlen fájl a mentésben; megőrizzük: {name}")}
    }
    // Game bytes already verified. Move only the owned complete state out of active name before cleanup.
    let parent=st.parent().context("Mentés könyvtár hiányzik")?;
    let temp=tempfile::Builder::new().prefix(".gamestech-sub2-restored-").tempdir_in(parent)?;
    let dst=temp.path().join("old");fs::rename(st,&dst)?;
    // TempDir removes only our state backup after completed exact restore.
    temp.close()?;Ok(())
}
fn make_new(g:&Path,st:&Path,qa:&Qa,data:Vec<u8>,side:BTreeMap<String,Vec<u8>>)->Result<Info>{
    if target(g,PATCH)?.exists(){bail!("A cél PAK már létezik, tulajdonjoga nem igazolt.")}
    let mut changes:BTreeMap<String,Option<Vec<u8>>>=BTreeMap::new();
    for rel in LEGACY{if target(g,rel)?.exists(){changes.insert(rel.into(),None);}}
    let script=f::checked_path(g,Path::new(MOD_SCRIPT))?;
    if script.is_file(){
        let text=fs::read(&script)?;let prefix=String::from_utf8_lossy(&text);let first=prefix.chars().take(400).collect::<String>();
        if !first.contains("GamesTech HU Runtime UI"){bail!("Ismeretlen GamesTechHU futásidejű mod; nem módosítjuk.")}
        if target(g,MOD_ENABLED)?.exists(){changes.insert(MOD_ENABLED.into(),None);}
        let cfg=target(g,MOD_CFG)?;
        if cfg.is_file(){let original=fs::read(cfg)?;let re=regex::bytes::Regex::new(r"(?m)^(\s*GamesTechHU\s*:\s*)1([ \t]*\r?)$")?;let updated=re.replace_all(&original,b"${1}0${2}" as &[u8]).into_owned();if updated!=original{changes.insert(MOD_CFG.into(),Some(updated));}}
    }
    for (rel,value) in side{if target(g,&rel)?.exists(){bail!("Nem igazolt IoStore fájl: {rel}")}changes.insert(rel,Some(value));}
    changes.insert(PATCH.into(),Some(data));
    // Stage state atomically: a killed process before promotion cannot make a partial active backup.
    let stage=tempfile::Builder::new().prefix(".gamestech-sub2-staging-").tempdir_in(g)?;
    let mut info=Info{version:1,game:f::path_string(g)?,patch_sha:qa.pak_sha256.clone(),phase:"installing".into(),files:BTreeMap::new()};
    for (idx,(rel,after)) in changes.into_iter().enumerate(){
        let p=target(g,&rel)?;let before=digest(&p,true)?;
        let mut entry=Entry{before:before.clone(),after:after.as_ref().map(|b|f::sha_bytes(b)),backup:None,new:None};
        if let Some(h)=before{let name=format!("{idx}.before");f::copy_atomic_verified(&p,&stage.path().join(&name),&h,true)?;entry.backup=Some(name);}
        if let Some(b)=after{let name=format!("{idx}.after");f::atomic_write(&stage.path().join(&name),&b)?;entry.new=Some(name);}
        info.files.insert(rel,entry);
    }
    save(stage.path(),&info)?;fs::rename(stage.path(),st)?;Ok(info)
}
fn install(g:&Path,c:&Path,st:&Path,p:&Policy)->Result<()> {
    buildcheck(g,p)?;
    let qa:Qa=serde_json::from_slice(&fs::read(f::checked_path(c,Path::new("TarTrek/qa.json"))?)?)?;
    let data=fs::read(f::checked_path(c,Path::new("TarTrek/pakchunk9999-Windows_P.pak"))?)?;
    if f::sha_bytes(&data)!=qa.pak_sha256{bail!("Sérült magyar PAK.")}
    let mut companions=companions(g,p)?;
    let mut info=if st.exists(){
        let mut info=load(g,st)?;verify(g,st,&info,true,true)?;
        if info.patch_sha!=qa.pak_sha256{bail!("Eltérő kiadás. Előbb visszaállítás szükséges.")}
        if info.phase=="restoring"{bail!("Megszakított visszaállítás. Futtasd a visszaállítást.")}
        let mut missing=Vec::new();
        for(rel,data)in &companions{
            if let Some(e)=info.files.get(rel){if e.after.as_deref()!=Some(f::sha_bytes(data).as_str()){bail!("A global IoStore időközben változott.")}}
            else{if target(g,rel)?.exists(){bail!("Nem igazolt IoStore fájl: {rel}")}missing.push(rel.clone());}
        }
        for(idx,rel)in missing.iter().enumerate(){
            let name=format!("{}.after",1000+idx);let dest=st.join(&name);
            if dest.exists(){bail!("Nem igazolt korábbi IoStore mentés; megőrizzük.")}
            let data=&companions[rel];f::atomic_write(&dest,data)?;
            info.files.insert(rel.clone(),Entry{before:None,after:Some(f::sha_bytes(data)),backup:None,new:Some(name)});
        }
        if !missing.is_empty(){info.phase="installing".into();save(st,&info)?;}info
    }else{make_new(g,st,&qa,data,std::mem::take(&mut companions))?};
    verify(g,st,&info,true,true)?;buildcheck(g,p)?;
    // Native cancellation or write failure rolls every owned target back using exact originals.
    if let Err(e)=(|| -> Result<()> {apply(g,st,&info,false,true)?;verify(g,st,&info,false,true)?;Ok(())})(){
        info.phase="restoring".into();save(st,&info)?;
        apply(g,st,&info,true,false).context("A visszaállítás nem fejeződött be; mentés megmaradt")?;
        for (rel,e) in &info.files{if digest(&target(g,rel)?,false)?!=e.before{bail!("Sikertelen visszaállítás: {rel}")}}
        cleanup(st,&info)?;
        return Err(e);
    }
    info.phase="installed".into();save(st,&info)?;
    println!("[OK] Subnautica 2 R16.3 PAK + UTOC + UCAS telepítve. SHA-256 PASS.");
    println!("[TESZT] Játékbeli betöltés még nem igazolt. A játék nyelve legyen English.");
    println!("[INFO] {}/{} angoltól eltérő szöveg; {} feldolgozatlan. Játékbeli ellenőrzés szükséges.",qa.translated_different,qa.keys,qa.unresolved);
    println!("[INFO] Mentés: {}",st.display());println!("[OK] Fordítás telepítve");Ok(())
}
fn restore(g:&Path,st:&Path)->Result<()> {
    let mut info=load(g,st)?;verify(g,st,&info,true,true)?;
    info.phase="restoring".into();save(st,&info)?;
    apply(g,st,&info,true,false)?;
    for(rel,e)in &info.files{if digest(&target(g,rel)?,false)?!=e.before{bail!("Visszaállítás ellenőrzése sikertelen: {rel}")}}
    cleanup(st,&info)?;println!("[OK] A korábbi fájlok és GamesTech UI állapot visszaállítva.");Ok(())
}
fn diagnostics(g:&Path,st:&Path,p:&Policy)->Result<()> {
    buildcheck(g,p)?;let info=load(g,st)?;
    if info.phase!="installed"{bail!("A telepítés nem fejeződött be.")}
    verify(g,st,&info,false,true)?;
    for(rel,data)in companions(g,p)?{
        if info.files.get(&rel).and_then(|e|e.after.as_deref())!=Some(f::sha_bytes(&data).as_str()){bail!("Eltérő vagy hiányzó IoStore kiegészítő: {rel}")}
    }
    println!("[OK] PAK/UTOC/UCAS, Steam-build és mentések SHA-256 PASS. A játékbeli betöltést ez nem igazolja.");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;if !g.join(BASE).is_dir(){bail!("Érvénytelen játékmappa.")}
    let _lock=lock(&g)?;let st=state(&g)?;let p=production();
    match action{"install"=>install(&g,&c,&st,&p),"restore"=>restore(&g,&st),"diagnostics"=>diagnostics(&g,&st,&p),_=>bail!("Ismeretlen Subnautica2 művelet")}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn paired_sidecars_install_verify_restore_and_conflict(){
        let t=tempfile::tempdir().unwrap();let g=t.path().join("steamapps/common/Subnautica2");let pak=g.join(BASE);fs::create_dir_all(&pak).unwrap();
        let c=t.path().join("component/TarTrek");fs::create_dir_all(&c).unwrap();
        let data=b"translated pak";fs::write(c.join("pakchunk9999-Windows_P.pak"),data).unwrap();
        fs::write(c.join("qa.json"),serde_json::to_vec(&serde_json::json!({"pak_sha256":f::sha_bytes(data),"translated_different":1,"keys":2,"unresolved":1})).unwrap()).unwrap();
        let mut p=production();p.originals=[("Subnautica2-Windows.pak",1),("Subnautica2-Windows.utoc",2),("Subnautica2-Windows.ucas",3)];p.side_sizes=[16,4];
        for (n,size) in p.originals{fs::write(pak.join(n),vec![1u8;size as usize]).unwrap();}
        fs::write(pak.join("global.utoc"),b"-==--==--==--==-").unwrap();fs::write(pak.join("global.ucas"),b"ucas").unwrap();
        let mf=g.parent().unwrap().parent().unwrap().join("appmanifest_1962700.acf");fs::write(mf,r#""AppState"{"appid" "1962700" "buildid" "26960618" "installdir" "Subnautica2" "StateFlags" "4"}"#).unwrap();
        fs::write(g.join(LEGACY[0]),b"old").unwrap();
        let st=state(&g).unwrap();install(&g,c.parent().unwrap(),&st,&p).unwrap();diagnostics(&g,&st,&p).unwrap();
        assert_eq!(fs::read(g.join(PATCH)).unwrap(),data);assert!(!g.join(LEGACY[0]).exists());
        fs::write(g.join(PATCH),b"foreign").unwrap();assert!(restore(&g,&st).is_err());assert!(st.exists());fs::write(g.join(PATCH),data).unwrap();
        restore(&g,&st).unwrap();assert!(!g.join(PATCH).exists());assert_eq!(fs::read(g.join(LEGACY[0])).unwrap(),b"old");assert!(!st.exists());
    }
}
