use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::{fs_tx as f,file_tx,vdf,scrap_text};
const APPID:&str="387990";
const VERSION:&str="R14.7-SCRAP-SAFE-POLISH-CONFLICT";
const CACHE:[&str;3]=["Cache/Bundle/core_data.cbo","Cache/Fonts/English/checksum","Cache/Fonts/Polish/checksum"];
#[derive(Clone,Default,Serialize,Deserialize)]struct Rec{original_exists:bool,original_hash:String,installed_hash:String,#[serde(default)]source_rel:String}
#[derive(Clone,Default,Serialize,Deserialize)]struct Setting{original_hash:String,installed_hash:String}
#[derive(Serialize,Deserialize)]struct State{schema:u32,version:String,buildid:String,files:BTreeMap<String,Rec>,settings:BTreeMap<String,Setting>,game:String,#[serde(default)]legacy_migrated:bool,#[serde(default)]installed_at:String,#[serde(default)]restored_at:String,#[serde(default)]files_written:usize,#[serde(default)]changed_strings:usize,#[serde(default)]pending_strings:usize,#[serde(default)]skipped_polish_files:Vec<String>,#[serde(default)]updated_at:String}
fn stamp()->String{chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string()}
fn identity(g:&Path)->Result<String>{let s=f::path_string(g)?;let s=if cfg!(windows){s.to_lowercase().replace('/',"\\")}else{s};Ok(f::sha_bytes(s.as_bytes())[..16].into())}
fn state_dir(g:&Path)->Result<PathBuf>{Ok(f::user_state_base()?.join(if cfg!(windows){"GamesTech/ScrapMechanicHU"}else{"gamestech-scrap-hu"}).join(identity(g)?))}
fn fresh(g:&Path)->Result<State>{Ok(State{schema:2,version:VERSION.into(),buildid:"unknown".into(),files:BTreeMap::new(),settings:BTreeMap::new(),game:f::path_string(g)?,legacy_migrated:false,installed_at:String::new(),restored_at:String::new(),files_written:0,changed_strings:0,pending_strings:0,skipped_polish_files:vec![],updated_at:String::new()})}
fn allowed(rel:&str)->bool{
    let p=Path::new(rel);if p.components().any(|c|!matches!(c,std::path::Component::Normal(_)))||rel.contains('\\')||rel.contains(':'){return false}
    let parts=rel.split('/').collect::<Vec<_>>();parts.len()>=5&&parts[1]=="Gui"&&["Language","Languages"].contains(&parts[2])&&["English","Polish"].contains(&parts[3])&&matches!(p.extension().and_then(|e|e.to_str()).map(str::to_ascii_lowercase).as_deref(),Some("txt"|"json"|"html"|"htm"))&&parts.last()!=Some(&"CacheSettings.json")
}
fn target(g:&Path,rel:&str)->Result<PathBuf>{if !allowed(rel){bail!("Nem engedélyezett Scrap nyelvi cél: {rel}")};f::checked_path(g,Path::new(rel))}
fn bpath(st:&Path,rel:&str)->Result<PathBuf>{if !allowed(rel){bail!("Nem engedélyezett Scrap mentési útvonal")};f::checked_path(&st.join("original"),Path::new(rel))}
fn digest(p:&Path)->Result<String>{f::reject_links(p)?;if p.exists(){f::sha_file(p)}else{Ok(String::new())}}
fn settings_allowed(p:&Path)->bool{
    let n=p.to_string_lossy().replace('\\',"/");let Some((_,tail))=n.rsplit_once("/Axolot Games/Scrap Mechanic/User/")else{return false};
    let mut parts=tail.split('/');parts.next().is_some_and(|x|x.starts_with("User_"))&&parts.next()==Some("settings.json")&&parts.next().is_none()
}
fn load(g:&Path,st:&Path)->Result<State>{
    let p=st.join("state.json");f::reject_links(&p)?;if p.is_file(){let state:State=serde_json::from_slice(&fs::read(&p)?)?;if state.schema!=2||state.game!=f::path_string(g)?{bail!("Másik vagy hibás Scrap telepítési állapot")};return Ok(state)}
    let mut state=fresh(g)?;let legacy=g.join(".GamesTechHU_Scrap/steam_direct");let old=legacy.join("steam_direct_state.json");f::reject_links(&old)?;
    if old.is_file(){let j:serde_json::Value=serde_json::from_slice(&fs::read(old)?)?;state.legacy_migrated=true;state.buildid=j["game_buildid"].as_str().unwrap_or("unknown").into();
        if let Some(files)=j["files"].as_object(){for(rel,r)in files{if CACHE.contains(&rel.as_str()){continue}if !allowed(rel){bail!("Idegen régi Scrap mentési útvonal")}
            let exists=r["original_exists"].as_bool().unwrap_or(false);let dest=bpath(st,rel)?;let mut original=String::new();
            if exists{let src=PathBuf::from(r["original_backup"].as_str().context("Hiányzó régi Scrap eredeti mentés")?);f::reject_links(&src)?;if !src.starts_with(&legacy)||!src.is_file(){bail!("Nem igazolt régi Scrap mentési forrás")};original=f::sha_file(&src)?;if !dest.exists(){f::copy_atomic_verified(&src,&dest,&original,true)?}else if f::sha_file(&dest)?!=original{bail!("Eltérő régi Scrap eredeti mentés")}}
            state.files.insert(rel.clone(),Rec{original_exists:exists,original_hash:original,installed_hash:r["installed_hash"].as_str().unwrap_or("").into(),source_rel:r["source_rel"].as_str().unwrap_or("").into()});
        }}
        if let Some(settings)=j["settings"].as_object(){for(p,r)in settings{let dst=PathBuf::from(p);if !settings_allowed(&dst){bail!("Nem igazolt régi Scrap beállítás cél")};let src=PathBuf::from(r["backup"].as_str().unwrap_or(""));if src.is_file(){f::reject_links(&src)?;if !src.starts_with(&legacy){bail!("Nem igazolt régi Scrap beállítás mentés")};let h=f::sha_file(&src)?;let b=st.join("settings").join(format!("{}.json",f::sha_bytes(p.as_bytes())));if !b.exists(){f::copy_atomic_verified(&src,&b,&h,true)?};state.settings.insert(p.clone(),Setting{original_hash:h,installed_hash:r["installed_hash"].as_str().unwrap_or("").into()});}}}
    }Ok(state)
}
fn steam(g:&Path)->Result<(String,String,bool)>{
    let Some(sp)=g.ancestors().find(|p|p.file_name().is_some_and(|v|v=="steamapps"))else{return Ok(("unknown".into(),"unknown".into(),false))};
    let p=sp.join("appmanifest_387990.acf");if !p.is_file(){return Ok(("unknown".into(),"unknown".into(),false))}
    let a=vdf::appstate(&p)?;if a.text("appid")?!=Some(APPID){bail!("Eltérő Scrap Steam appid")}
    let bid=a.text("buildid")?.unwrap_or("unknown").to_owned();let flags=a.text("StateFlags")?.unwrap_or("unknown").to_owned();
    let smart=bid=="27478613"&&flags=="4"&&a.text("TargetBuildID")?==Some("27478613")&&a.fields("InstalledDepots")?.map(|d|d.fields("387992")).transpose()?.flatten().map(|d|d.text("manifest")).transpose()?.flatten()==Some("7417626138823968754");
    Ok((bid,flags,smart))
}
fn running()->Result<bool>{
    #[cfg(windows)] {let o=std::process::Command::new("tasklist.exe").args(["/FI","IMAGENAME eq ScrapMechanic.exe","/FO","CSV","/NH"]).output()?;if !o.status.success(){bail!("Nem ellenőrizhető a játék állapota")}return Ok(String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("scrapmechanic.exe"))}
    #[cfg(unix)] {for e in fs::read_dir("/proc")?{let e=e?;let n=e.file_name();let n=n.to_string_lossy();if !n.bytes().all(|c|c.is_ascii_digit())||n==std::process::id().to_string(){continue}if let Ok(v)=fs::read(e.path().join("cmdline")){let s=String::from_utf8_lossy(&v).to_ascii_lowercase().replace('\0'," ");if s.contains("scrapmechanic.exe")||s.contains("/scrapmechanic "){return Ok(true)}}}Ok(false)}
}
fn languages(g:&Path)->Result<BTreeMap<String,PathBuf>>{
    let mut out=BTreeMap::new();
    for e in fs::read_dir(g)?{let e=e?;if !e.file_type()?.is_dir(){continue}for sub in ["Gui/Language/English","Gui/Languages/English"]{let r=e.path().join(sub);if !r.is_dir(){continue}f::reject_links(&r)?;
        for x in walkdir::WalkDir::new(&r).follow_links(false).max_depth(32){let x=x?;if x.file_type().is_symlink(){bail!("Scrap nyelvi könyvtárban szimbolikus hivatkozás")};if !x.file_type().is_file(){continue}let rel=x.path().strip_prefix(g)?.to_string_lossy().replace('\\',"/");if allowed(&rel){if out.len()>10000{bail!("Túl sok Scrap nyelvi fájl")};out.insert(rel,x.path().to_owned());}}
    }}if out.is_empty(){bail!("Hiányzó Scrap forrásfájlok")};Ok(out)
}
fn settings(g:&Path)->Result<BTreeSet<PathBuf>>{
    let mut roots=vec![];if let Some(a)=std::env::var_os("APPDATA"){roots.push(PathBuf::from(a).join("Axolot Games/Scrap Mechanic/User"))}
    if let Some(sp)=g.ancestors().find(|p|p.file_name().is_some_and(|v|v=="steamapps")){roots.extend(user_roots(sp)?);}
    if let Some(home)=std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}){let h=PathBuf::from(home);for p in [h.join(".local/share/Steam/steamapps"),h.join(".steam/steam/steamapps"),h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps")]{roots.extend(user_roots(&p)?);}}
    let mut out=BTreeSet::new();for root in roots{if let Ok(it)=fs::read_dir(root){for e in it.flatten().take(1000){let p=e.path().join("settings.json");if p.is_file(){let p=fs::canonicalize(p)?;if settings_allowed(&p){f::reject_links(&p)?;out.insert(p);}}}}}Ok(out)
}
fn user_roots(sp:&Path)->Result<Vec<PathBuf>>{let mut result=vec![];if let Ok(it)=fs::read_dir(sp.join("compatdata/387990/pfx/drive_c/users")){for e in it.flatten().take(256){let p=e.path().join("AppData/Roaming/Axolot Games/Scrap Mechanic/User");if p.is_dir(){result.push(p)}}}Ok(result)}
fn trusted(p:&Path,rec:Option<&Rec>,new:bool)->Result<(bool,bool)>{let cur=digest(p)?;match rec{None=>Ok((true,true)),Some(r)if cur==r.installed_hash||cur==r.original_hash=>Ok((true,false)),Some(_)if new=>Ok((true,true)),_=>Ok((false,false))}}
fn smart_patch(rel:&str,source:&Path,out:&mut Vec<u8>,verified:bool)->Result<usize>{
    if !verified||rel!="Data/Gui/Language/English/InterfaceTags.txt"||f::sha_file(source)?!="2f4fed3affe8d536101055d5f652a9457781d008e00d47964032e892c14aabbe"{return Ok(0)}
    let before=b"MENU_OPTIONS_GAMEPLAY_PHYSICS_SMART Smart\r\n";let after=b"MENU_OPTIONS_GAMEPLAY_PHYSICS_SMART Intelligens\r\n";
    if out.windows(after.len()).any(|x|x==after){return Ok(0)}let hits=out.windows(before.len()).enumerate().filter_map(|(i,x)|(x==before&&(i==0||out[i-1]==b'\n')).then_some(i)).collect::<Vec<_>>();if hits.len()!=1{return Ok(0)}
    out.splice(hits[0]..hits[0]+before.len(),after.iter().copied());Ok(1)
}
#[derive(Clone,Serialize,Deserialize)]enum Location{Game(String),Original(String),Cache(String),Setting(String),SettingBackup(String),State,Pending}
fn path(g:&Path,st:&Path,l:&Location)->Result<PathBuf>{
    match l{
        Location::Game(r) if CACHE.contains(&r.as_str())=>f::checked_path(g,Path::new(r)),
        Location::Game(r)=>target(g,r),Location::Original(r)=>bpath(st,r),
        Location::Cache(r) if CACHE.contains(&r.as_str())=>f::checked_path(&st.join("last-cache"),Path::new(r)),
        Location::Setting(p)=>{let p=PathBuf::from(p);if !settings_allowed(&p){bail!("Nem igazolt Scrap settings cél")};f::reject_links(&p)?;Ok(p)},
        Location::SettingBackup(p)=>{if !settings_allowed(Path::new(p)){bail!("Nem igazolt Scrap settings mentés")};f::checked_path(&st.join("settings"),Path::new(&format!("{}.json",f::sha_bytes(p.as_bytes()))))},
        Location::State=>f::checked_path(st,Path::new("state.json")),Location::Pending=>f::checked_path(st,Path::new("pending_english.txt")),
        _=>bail!("Nem engedélyezett Scrap tranzakció hely")
    }
}
struct Plan{items:Vec<(Location,Option<PathBuf>)>,tmp:tempfile::TempDir}
impl Plan{
    fn new(st:&Path)->Result<Self>{Ok(Self{items:vec![],tmp:tempfile::tempdir_in(st)?})}
    fn bytes(&mut self,l:Location,b:Option<Vec<u8>>)->Result<()>{
        let p=if let Some(b)=b{let p=self.tmp.path().join(format!("{}",self.items.len()));f::atomic_write(&p,&b)?;Some(p)}else{None};self.items.push((l,p));Ok(())
    }
    fn copy(&mut self,l:Location,src:&Path)->Result<()>{
        let p=self.tmp.path().join(format!("{}",self.items.len()));let h=f::sha_file(src)?;f::copy_atomic_verified(src,&p,&h,true)?;self.items.push((l,Some(p)));Ok(())
    }
    fn apply(&self,g:&Path,st:&Path)->Result<()>{
        let list=self.items.iter().map(|(l,_)|l.clone()).collect::<Vec<_>>();let p=st.join("native-paths.json");f::atomic_write(&p,&serde_json::to_vec_pretty(&list)?)?;
        let targets=list.iter().map(|l|path(g,st,l)).collect::<Result<Vec<_>>>()?;let vals=self.items.iter().map(|(_,v)|v.clone()).collect::<Vec<_>>();
        file_tx::transact(st,&targets,&vals)?;f::remove_file_safe(&p)?;Ok(())
    }
}
fn recover(g:&Path,st:&Path)->Result<()> {let p=st.join("native-paths.json");if p.exists(){let list:Vec<Location>=serde_json::from_slice(&fs::read(&p)?)?;let targets=list.iter().map(|l|path(g,st,l)).collect::<Result<Vec<_>>>()?;file_tx::recover(st,&targets)?;f::remove_file_safe(&p)?}Ok(())}
fn install(g:&Path,c:&Path,st:&Path,s:&mut State,automatic:bool,check_process:bool)->Result<bool>{
    let (bid,flags,smart)=steam(g)?;
    if check_process&&running()?{if automatic{return Ok(false)}bail!("A Scrap Mechanic fut; zárd be.")}
    if flags!="unknown"&&flags!="4"{if automatic{return Ok(false)}bail!("Steam frissíti a Scrap Mechanic játékot.")}
    if automatic&&(bid=="unknown"||flags!="4"||s.installed_at.is_empty()){return Ok(false)}
    let new=bid!="unknown"&&flags=="4"&&s.buildid!="unknown"&&s.buildid!=bid;
    let sources=languages(g)?;
    if automatic{
        let mismatch=s.files.iter().any(|(r,v)|!s.skipped_polish_files.contains(r)&&!v.installed_hash.is_empty()&&target(g,r).and_then(|p|digest(&p)).map_or(true,|h|h!=v.installed_hash));
        if !new&&!mismatch&&sources.keys().all(|r|s.files.contains_key(r)){return Ok(false)}
        let before=sources.values().map(|p|fs::metadata(p).and_then(|m|Ok((m.len(),m.modified()?)))).collect::<std::io::Result<Vec<_>>>()?;
        std::thread::sleep(std::time::Duration::from_secs(3));let after=sources.values().map(|p|fs::metadata(p).and_then(|m|Ok((m.len(),m.modified()?)))).collect::<std::io::Result<Vec<_>>>()?;if before!=after{return Ok(false)}
    }
    let learned=f::user_state_base()?.join("scrap-mechanic-hu-auto");let tm=scrap_text::load(c,Some(&learned))?;
    let mut plan=Plan::new(st)?;let mut skipped=vec![];let mut pending=vec![];let mut changed=0;let mut written=0;
    for(rel,source)in &sources{
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        let old=s.files.get(rel);if !trusted(source,old,new)?.0{bail!("Idegen Scrap angol forrás: {rel}")}
        let source_path=if let Some(r)=old{let b=bpath(st,rel)?;if !r.installed_hash.is_empty()&&digest(source)?==r.installed_hash&&b.is_file(){if f::sha_file(&b)?!=r.original_hash{bail!("Sérült Scrap eredeti mentés")};b}else{source.clone()}}else{source.clone()};
        let ext=source_path.extension().and_then(|x|x.to_str()).context("Hiányzó nyelvi fájl kiterjesztés")?.to_lowercase();
        let data=fs::read(&source_path)?;let (mut bytes,mut miss,n)=scrap_text::render(&data,&ext,&tm)?;let d=smart_patch(rel,&source_path,&mut bytes,smart)?;if d>0{miss.retain(|v|v!="Smart")}changed+=n+d;
        for text in miss{pending.push(format!("{rel}\t{text}"))}
        let polish=rel.replace("/English/","/Polish/");
        for name in [rel.as_str(),polish.as_str()]{
            let t=target(g,name)?;let old=s.files.get(name);if name==polish&&t.exists()&&old.is_none(){skipped.push(name.to_owned());continue}
            let (ok,reset)=trusted(&t,old,new&&name==rel)?;if !ok{if name==polish{skipped.push(name.to_owned());continue}bail!("Ismeretlen Scrap módosítás: {name}")}
            let mut r=old.cloned().unwrap_or_default();
            if reset{r.original_exists=t.is_file();r.original_hash=digest(&t)?;r.installed_hash=String::new();if r.original_exists{plan.copy(Location::Original(name.into()),&t)?}else{plan.bytes(Location::Original(name.into()),None)?}}
            else if r.original_exists&&digest(&bpath(st,name)?)?!=r.original_hash{bail!("Hiányzó vagy sérült Scrap eredeti mentés: {name}")}
            r.installed_hash=f::sha_bytes(&bytes);r.source_rel=rel.clone();s.files.insert(name.into(),r);plan.bytes(Location::Game(name.into()),Some(bytes.clone()))?;written+=1;
        }
    }
    if written==0||changed==0{bail!("Nincs igazoltan fordítható Scrap fájl; nincs módosítás.")}
    for p in settings(g)?{
        let key=f::path_string(&p)?;let mut v:serde_json::Value=match serde_json::from_slice(&fs::read(&p)?){Ok(v)=>v,Err(_)=>continue};
        if !v.is_object()||v["Language"]=="English"{continue}
        let old=s.settings.get(&key);if old.is_some_and(|r|!r.installed_hash.is_empty()&&digest(&p).ok().as_ref()!=Some(&r.installed_hash)){println!("[FIGYELEM] Scrap nyelvbeállítás kézzel változott, megőrizzük.");continue}
        let b=path(g,st,&Location::SettingBackup(key.clone()))?;let orig=if b.exists(){f::sha_file(&b)?}else{plan.copy(Location::SettingBackup(key.clone()),&p)?;f::sha_file(&p)?};
        v["Language"]=serde_json::Value::String("English".into());let bytes=serde_json::to_vec_pretty(&v)?;s.settings.insert(key.clone(),Setting{original_hash:orig,installed_hash:f::sha_bytes(&bytes)});plan.bytes(Location::Setting(key),Some(bytes))?;
    }
    for rel in CACHE{let p=f::checked_path(g,Path::new(rel))?;if p.is_file()&&fs::metadata(&p)?.len()<=256*1024*1024{plan.copy(Location::Cache(rel.into()),&p)?;plan.bytes(Location::Game(rel.into()),None)?}}
    s.version=VERSION.into();s.buildid=bid.clone();s.installed_at=stamp();s.updated_at=stamp();s.files_written=written;s.changed_strings=changed;s.pending_strings=pending.len();skipped.sort();skipped.dedup();s.skipped_polish_files=skipped;
    if check_process&&(running()?||steam(g)?.0!=bid){if automatic{return Ok(false)}bail!("Scrap játék vagy Steam állapot közben változott")}
    plan.bytes(Location::State,Some(serde_json::to_vec_pretty(s)?))?;
    plan.bytes(Location::Pending,if pending.is_empty(){None}else{Some(format!("forras\tangol_szoveg\n{}\n",pending.join("\n")).into_bytes())})?;
    plan.apply(g,st)?;
    println!("[OK] Fordítás telepítve: Scrap {written} fájl, {changed} szöveg, {} ismeretlen, {} idegen Polish megőrizve.",pending.len(),s.skipped_polish_files.len());
    Ok(true)
}
fn diagnostics(g:&Path,s:&State)->Result<()>{
    let (bid,flags,_)=steam(g)?;let mut diff=0;
    for(rel,r)in &s.files{if !s.skipped_polish_files.contains(rel)&&!r.installed_hash.is_empty()&&digest(&target(g,rel)?)?!=r.installed_hash{println!("eltérés={rel}");diff+=1}}
    println!("steam_build={bid}\nsteam_allapot={flags}\ntelepitett_verzio={}\neltero_fajlok={diff}\nleforditott_szovegek={}\nmeg_nem_forditott={}\nmegorzott_idegen_polish={}",s.version,s.changed_strings,s.pending_strings,s.skipped_polish_files.len());
    if s.installed_at.is_empty()||diff>0||s.buildid!=bid{bail!("Scrap magyarítás nincs teljesen telepítve vagy frissült")};Ok(())
}
fn restore(g:&Path,st:&Path,s:&mut State,check_process:bool)->Result<()>{
    if check_process&&running()?{bail!("A Scrap Mechanic fut; zárd be.")}
    let mut plan=Plan::new(st)?;let mut restored=0;let mut preserve=0;
    for(rel,r)in &mut s.files{if r.installed_hash.is_empty(){continue}let p=target(g,rel)?;if digest(&p)?!=r.installed_hash{preserve+=1;continue}
        if r.original_exists{let b=bpath(st,rel)?;if f::sha_file(&b)?!=r.original_hash{bail!("Sérült Scrap eredeti mentés: {rel}")};plan.copy(Location::Game(rel.clone()),&b)?}else{plan.bytes(Location::Game(rel.clone()),None)?}
        r.installed_hash.clear();restored+=1;
    }
    for(key,r)in &s.settings{let p=path(g,st,&Location::Setting(key.clone()))?;let b=path(g,st,&Location::SettingBackup(key.clone()))?;if p.is_file()&&b.is_file()&&digest(&p)?==r.installed_hash&&f::sha_file(&b)?==r.original_hash{plan.copy(Location::Setting(key.clone()),&b)?}}
    s.restored_at=stamp();s.installed_at.clear();s.settings.clear();s.updated_at=stamp();plan.bytes(Location::State,Some(serde_json::to_vec_pretty(s)?))?;plan.apply(g,st)?;
    println!("[OK] Scrap visszaállítás: {restored} fájl, {preserve} idegen/frissült megőrizve.");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;if !g.join("Data/Gui/Language/English").is_dir(){bail!("Nem érvényes Scrap Mechanic játék")};let st=state_dir(&g)?;
    let _lock=f::state_lock(&st)?;recover(&g,&st)?;let mut s=load(&g,&st)?;
    match action{
        "install"|"play"|"auto"=>{let changed=install(&g,&c,&st,&mut s,action=="auto",true)?;if changed&&action!="auto"{crate::scrap_watch::setup(&g,&c,&st,&identity(&g)?)?;}if action=="play"{crate::scrap_watch::play()?}Ok(())}
        "diagnostics"=>diagnostics(&g,&s),
        "restore"=>{restore(&g,&st,&mut s,true)?;crate::scrap_watch::stop(&st,&identity(&g)?)?;Ok(())}
        _=>bail!("Ismeretlen Scrap művelet")
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_bundled_scrap_install_restore(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_SCRAP")else{return};let c=PathBuf::from(c);let d=tempfile::tempdir().unwrap();let g=d.path().join("game");let st=d.path().join("state");fs::create_dir(&st).unwrap();let en=g.join("Data/Gui/Language/English");let pl=g.join("Data/Gui/Language/Polish");fs::create_dir_all(&en).unwrap();fs::create_dir_all(&pl).unwrap();let e=en.join("InterfaceTags.txt");let p=pl.join("InterfaceTags.txt");fs::write(&e,b"KEY Sawbot\r\n").unwrap();fs::write(&p,b"foreign Polish").unwrap();let mut state=fresh(&g).unwrap();assert!(install(&g,&c,&st,&mut state,false,false).unwrap());assert_eq!(fs::read(&e).unwrap(),"KEY Fűrészbot\r\n".as_bytes());assert_eq!(fs::read(&p).unwrap(),b"foreign Polish");restore(&g,&st,&mut state,false).unwrap();assert_eq!(fs::read(&e).unwrap(),b"KEY Sawbot\r\n");assert_eq!(fs::read(&p).unwrap(),b"foreign Polish");}
}
