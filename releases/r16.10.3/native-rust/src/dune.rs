use anyhow::{bail,Context,Result};
use std::fs;
use std::path::{Path,PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;
use crate::{fs_tx as f,vdf};
const META_HASH:&str="71ece1e1efa3d724003c7c0b2b7f4b17c3ead6da7a9f62ec6d44554ae29184cb";
const LOC_HASH:&str="331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f";
const OLD_LOC_HASH:&str="21f86f95458af79153102eb65e8a4559c56fbeb0f66a6411afe9b97701742180";
const OLD2_LOC_HASH:&str="29df669e710e3f6496563d776abb33fb27ae2182093fb22e1d8253605cf50d0e";
const NOTICE:&str="Dune 1.6.05.1 / 1.6.05.0 előzetes: az angol forrás azonos (55 515 rekord); játékbeli próba szükséges.";
const BEGIN:&str="; BEGIN GAMESTECH DUNE HU MULTI-SAFE";
const END:&str="; END GAMESTECH DUNE HU MULTI-SAFE";
const LOCP:&str="%GAMEDIR%Content/Localization/HU";
const RELS:[(&str,&str);3]=[
 ("DuneSandbox/Content/Localization/HU/HU.locmeta","HU.locmeta.bak"),
 ("DuneSandbox/Content/Localization/HU/en/HU.locres","HU.locres.bak"),
 ("DuneSandbox/Config/UserGame.ini","UserGame.ini.bak")
];
#[derive(Clone)]
struct Build {build:&'static str,depot:&'static str,archives:Vec<(&'static str,String)>}
#[derive(Clone)]
struct Policy{builds:Vec<Build>,english_size:u64,english_hash:String,meta_hash:String,loc_hash:String}
fn production()->Policy{
    let b0=Build{build:"27415414",depot:"7119258438704774464",archives:vec![
        ("pakchunk0-Windows.utoc","dc48c9453c227db3f0a21bfc5c1dd6fa41cbb0da30aba46835f3e3f757b8ae51".into()),
        ("global.utoc","73564408734b2cbba2aad919e1bb44b1094480fd9ed2381297a08aef33437f63".into())]};
    let b1=Build{build:"27483329",depot:"8832873362826645863",archives:vec![
        ("pakchunk0-Windows.utoc","4f4a2b6bb9bcab205e7ece4c88eb88ff4bde958a07593aa8e9231801503dd4b5".into()),
        ("global.utoc","78f8773bc2fc157404721ad3dd2074d473fbf52290cda75a3580cf317872f7cb".into()),
        ("pakchunk0-Windows.pak","d517f270d8116ce4a917d7c44e9b053d8f7594ad5f4bfeb1e76e2fce3f4adc64".into())]};
    Policy{builds:vec![b0,b1],english_size:7484710,english_hash:"f42d16d65bd8df3f2c714dd7928a966fbaed6927c7b3240388038d58e26764a9".into(),meta_hash:META_HASH.into(),loc_hash:LOC_HASH.into()}
}
fn validate_game(game:&Path)->Result<PathBuf>{
    let g=fs::canonicalize(game).context("Nem található a Dune játékmappa")?;
    f::reject_links(&g.join("DuneSandbox/Content/Paks"))?;
    if !g.join("DuneSandbox/Content/Paks").is_dir(){bail!("Nem érvényes Dune játékmappa.")}
    Ok(g)
}
fn guard(g:&Path,policy:&Policy)->Result<()> {
    let common=g.parent().context("Steam common könyvtár hiányzik")?;
    if !common.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case("common")) {bail!("A Steam build nem ellenőrizhető; a játékfájlok változatlanok.")}
    let mf=common.parent().context("Steam library hiányzik")?.join("appmanifest_1172710.acf");
    if !mf.is_file(){bail!("A Steam build nem ellenőrizhető; a játékfájlok változatlanok.")}
    let a=vdf::appstate(&mf)?;let build=a.text("buildid")?.unwrap_or("");
    let b=policy.builds.iter().find(|x|x.build==build);
    let dir=g.file_name().and_then(|n|n.to_str()).context("Érvénytelen játékmappa név")?;
    if a.text("appid")?!=Some("1172710") || a.text("installdir")?.map_or(true,|x|if cfg!(windows){!x.eq_ignore_ascii_case(dir)}else{x!=dir})||b.is_none(){
        bail!("A magyarítás csak a 27415414 vagy 27483329 Steam buildhez készült. Más buildhez új ellenőrzés szükséges.")
    }
    let b=b.unwrap();if a.text("StateFlags")?!=Some("4"){bail!("A Steam telepítés/frissítés nincs kész (StateFlags).")}
    let dep=a.fields("InstalledDepots")?.context("A Steam telepített depók jegyzéke nem egyértelmű.")?;
    for (id,expected,required) in [("1172711",b.depot,true),("3604191","1970619944737853826",false)]{
        match dep.fields(id)?{
            None if !required=>{},
            Some(v) if v.text("manifest")?==Some(expected)=>{},
            _=>bail!("A telepített Steam depó nem egyezik az ellenőrzött builddel.")
        }
    }
    let en=g.join("DuneSandbox/Content/Localization/Game/en/Game.locres");
    f::reject_links(&en)?;
    if en.exists(){
        if !en.is_file()||fs::metadata(&en)?.len()!=policy.english_size||f::sha_file(&en)?!=policy.english_hash{
            bail!("Az angol nyelvi forrás nem egyezik az ellenőrzött builddel.")
        }
    }else{
        for (n,h) in &b.archives{
            let p=g.join("DuneSandbox/Content/Paks").join(n);f::reject_links(&p)?;
            if !p.is_file()||f::sha_file(&p)?!=*h{bail!("A csomagolt Steam forrás indexe nem egyezik az ellenőrzött kiadással.")}
        }
    }
    Ok(())
}
fn state(g:&Path)->Result<PathBuf>{
    let s=f::path_string(g)?;
    #[cfg(windows)] let s=s.to_lowercase();
    Ok(f::user_state_base()?.join("GamesTech/DuneAwakeningHU").join(&f::sha_bytes(s.as_bytes())[..16]))
}
fn items(g:&Path)->Result<Vec<(PathBuf,String)>>{
    RELS.iter().map(|(r,n)|Ok((f::checked_path(g,Path::new(r))?,n.to_string()))).collect()
}
fn targets(items:&[(PathBuf,String)],state:&Path)->Vec<PathBuf>{let mut r=items.iter().map(|(p,_)|p.clone()).collect::<Vec<_>>();r.push(state.join("installed_ini.sha256"));r}
fn strip_block(text:&str)->String{
    let mut inside=false;let mut lines=vec![];
    for line in text.lines(){
        if line.trim()==BEGIN{inside=true;continue}
        if inside&&line.trim()==END{inside=false;continue}
        if !inside{lines.push(line)}
    }
    let nl=if cfg!(windows){"\r\n"}else{"\n"};
    let joined=lines.join(nl);
    joined.trim_end().to_owned()+nl
}
fn accepted_hu(path:&Path,hashes:&[&str],name:&str)->Result<()> {
    if path.exists(){let got=f::sha_file(path)?;if !hashes.iter().any(|h|got==*h){bail!("A {name} idegen módosítást tartalmaz.")}}
    Ok(())
}
fn install(g:&Path,component:&Path,st:&Path,policy:&Policy)->Result<()> {
    guard(g,policy)?;
    let i=items(g)?;let ts=targets(&i,st);
    let _lock=f::state_lock(st)?;f::recover(st,&ts)?;
    let meta=f::checked_path(component,Path::new("payload/HU.locmeta"))?;
    let loc=f::checked_path(component,Path::new("payload/HU_full.locres"))?;
    if f::sha_file(&meta)?!=policy.meta_hash||f::sha_file(&loc)?!=policy.loc_hash{bail!("Sérült magyarítási payload.")}
    accepted_hu(&i[0].0,&[&policy.meta_hash],"HU.locmeta")?;
    accepted_hu(&i[1].0,&[&policy.loc_hash,OLD_LOC_HASH,OLD2_LOC_HASH],"HU.locres")?;
    let ini=&i[2].0;let txt=if ini.exists(){f::read_text(ini)?}else{String::new()};
    if txt.matches(BEGIN).count()!=txt.matches(END).count(){bail!("Sérült korábbi INI-blokk; leállítva.")}
    let mut txt=strip_block(&txt).trim_end().to_owned();
    let nl=if cfg!(windows){"\r\n"}else{"\n"};
    if !txt.to_ascii_lowercase().ends_with("[internationalization]"){txt.push_str(&format!("{nl}{nl}[Internationalization]"));}
    txt.push_str(&format!("{nl}{BEGIN}{nl}!LocalizationPaths=ClearArray{nl}+LocalizationPaths={LOCP}{nl}{END}{nl}"));
    let data=txt.into_bytes();let marker=f::sha_bytes(&data).into_bytes();
    f::ensure_backups(st,&i,true)?;
    let values=vec![Some(fs::read(meta)?),Some(fs::read(loc)?),Some(data),Some(marker)];
    // Re-check the installed build after staging original backups and before mutation.
    guard(g,policy)?;f::transact(st,&ts,&values)?;
    println!("[OK] Dune 1.6 előzetes telepítve.");println!("[INFO] {NOTICE}");println!("[OK] Fordítás telepítve");Ok(())
}
fn verify(g:&Path,st:&Path,policy:&Policy)->Result<()> {
    guard(g,policy)?;let i=items(g)?;
    if st.join(".native-txn").exists(){bail!("Félbemaradt művelet; telepítés vagy visszaállítás szükséges.")}
    let ini=if i[2].0.is_file(){f::read_text(&i[2].0)?}else{String::new()};
    if !i[0].0.is_file()||!i[1].0.is_file()||f::sha_file(&i[0].0)?!=policy.meta_hash||f::sha_file(&i[1].0)?!=policy.loc_hash||!ini.contains(LOCP)||!ini.contains(BEGIN){
        bail!("A Dune magyarítás fájlellenőrzése hibát talált.")
    }
    println!("[OK] Fájlok sértetlenek, INI bejegyzés megvan.");println!("[INFO] {NOTICE}");Ok(())
}
fn restore(g:&Path,st:&Path,policy:&Policy)->Result<()> {
    let i=items(g)?;let ts=targets(&i,st);let _lock=f::state_lock(st)?;f::recover(st,&ts)?;
    let mut values=f::ensure_backups(st,&i,false)?;
    accepted_hu(&i[0].0,&[&policy.meta_hash],"HU.locmeta")?;
    accepted_hu(&i[1].0,&[&policy.loc_hash,OLD_LOC_HASH,OLD2_LOC_HASH],"HU.locres")?;
    let ini=&i[2].0;
    if ini.exists()&&!f::read_text(ini)?.contains(BEGIN){bail!("Az INI GamesTech blokkja hiányzik; biztonságos visszaállítás szükséges.")}
    let recorded=st.join("installed_ini.sha256");f::reject_links(&recorded)?;
    if recorded.is_file()&&(!ini.is_file()||f::sha_file(ini)?!=f::read_text(&recorded)?.trim()){bail!("A konfiguráció a telepítés után módosult. Az eredeti mentést megtartjuk; automatikus felülírás leállítva.")}
    values.push(None);f::transact(st,&ts,&values)?;f::clear_backups(st,&i)?;
    println!("[OK] Dune eredeti mentett állapota visszaállítva.");Ok(())
}
fn ext(p:&Path)->String{p.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase()}
fn export(g:&Path,st:&Path)->Result<()> {
    let _lock=f::state_lock(st)?;
    let base=st.join("DLC_Extraction");f::reject_links(&base)?;fs::create_dir_all(&base)?;
    let stage=tempfile::Builder::new().prefix(".dune-export-").tempdir_in(&base)?;
    let loose=stage.path().join("loose_localization");fs::create_dir(&loose)?;
    let mut count=0usize;let mut inventory=String::from("relative_path\tsize_bytes\tmtime_epoch\n");
    for roots in ["DuneSandbox/Content/Localization","DuneSandbox/Plugins"]{
        let r=g.join(roots);if !r.is_dir(){continue}f::reject_links(&r)?;
        for e in WalkDir::new(&r).max_depth(9).follow_links(false).into_iter().filter_entry(|e| !["saved","intermediate","deriveddatacache",".git"].contains(&e.file_name().to_string_lossy().to_ascii_lowercase().as_str())){
            let e=e?;if !e.file_type().is_file()||!["locres","locmeta","archive","po","csv","json"].contains(&ext(e.path()).as_str()){continue}
            if crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst){bail!("Megszakítva")}
            let rel=e.path().strip_prefix(g)?.to_string_lossy().replace('\\',"/");if rel.contains("Content/Localization/HU/"){continue}
            let safe=regex::Regex::new("[^A-Za-z0-9._-]+")?.replace_all(&rel,"__").into_owned();
            f::reject_links(e.path())?;fs::copy(e.path(),loose.join(safe))?;count+=1;
        }
    }
    let mut archives=0usize;let pak=g.join("DuneSandbox/Content/Paks");
    for e in WalkDir::new(&pak).max_depth(4).follow_links(false){
        let e=e?;if !e.file_type().is_file()||!["pak","utoc","ucas"].contains(&ext(e.path()).as_str()){continue}
        let rel=e.path().strip_prefix(g)?.to_string_lossy().replace('\\',"/");let meta=e.metadata()?;
        let mt=meta.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        inventory.push_str(&format!("{rel}\t{}\t{mt}\n",meta.len()));archives+=1;if archives>=4096{break}
    }
    f::atomic_write(&stage.path().join("DLC_ARCHIVE_INVENTORY.tsv"),inventory.as_bytes())?;
    let report=format!("GamesTech Dune: Awakening DLC extraction status\n================================================\nDune 1.6 előzetes: a fordítás még nem teljes.\nA HUB továbbra sem talál ki fejlesztői vagy nem lokalizált asset-szöveget.\n\nLaza lokalizációs jelöltek exportálva: {count}\nPAK/UTOC/UCAS archívumok leltározva: {archives}\n\nAz export/leltár funkció a későbbi játékfrissítések új lokalizációs kulcsainak felderítésére maradt meg. A mély asset-feldolgozás USMAP nélkül nem tekinthető teljesnek.\n");
    f::atomic_write(&stage.path().join("DLC_SCAN_REPORT.txt"),report.as_bytes())?;
    let out=base.join("latest");f::reject_links(&out)?;
    // Only owned previous report directory is removed, with fresh report already staged.
    if out.exists(){if !out.is_dir()||!out.join("DLC_SCAN_REPORT.txt").is_file(){bail!("Idegen DLC export mappa; nem írjuk felül.")}fs::remove_dir_all(&out)?;}
    fs::rename(stage.path(),&out)?;
    println!("[INFO] Dune DLC előkészítés: {}",out.display());println!("[INFO] DLC loose jelöltek: {count}; archívumok: {archives}. A fordítás még nem teljes.");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()> {
    let g=validate_game(&game)?;let st=state(&g)?;let p=production();
    match action{
        "install"=>{let c=fs::canonicalize(component)?;install(&g,&c,&st,&p)},
        "diagnostics"=>verify(&g,&st,&p),"restore"=>restore(&g,&st,&p),"extract-dlc"=>export(&g,&st),
        _=>bail!("Ismeretlen Dune művelet: {action}")
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn fixture(t:&Path,build:&Build,tag:&str)->(PathBuf,PathBuf,PathBuf){
        let g=t.join(tag).join("steamapps/common/DuneAwakening");let pak=g.join("DuneSandbox/Content/Paks");fs::create_dir_all(&pak).unwrap();
        let config=g.join("DuneSandbox/Config");fs::create_dir_all(&config).unwrap();fs::write(config.join("UserGame.ini"),b"[Original]\r\nSetting=1\r\n").unwrap();
        let mf=g.parent().unwrap().parent().unwrap().join("appmanifest_1172710.acf");
        fs::write(&mf,format!(r#""AppState"{{"appid" "1172710" "installdir" "DuneAwakening" "buildid" "{}" "StateFlags" "4" "InstalledDepots"{{"1172711"{{"manifest" "{}"}} "3604191"{{"manifest" "1970619944737853826"}}}}}}"#,build.build,build.depot)).unwrap();
        for (n,_) in &build.archives{fs::write(pak.join(n),format!("fixture:{}:{n}",build.build)).unwrap();}
        (g,mf,pak)
    }
    #[test]fn production_rejects_unknown_mixed_and_wrong_archive(){
        let t=tempfile::tempdir().unwrap();let p=production();
        for (i,b) in p.builds.iter().enumerate(){let (g,mf,_)=fixture(t.path(),b,&format!("wrong-{i}"));assert!(guard(&g,&p).is_err());
          let text=fs::read_to_string(&mf).unwrap();fs::write(&mf,text.replace(b.depot,p.builds[1-i].depot)).unwrap();assert!(guard(&g,&p).unwrap_err().to_string().contains("depó"));
          fs::write(&mf,text.replace(b.build,"1")).unwrap();assert!(guard(&g,&p).unwrap_err().to_string().contains("27483329"));}
    }
    #[test]fn both_fixture_builds_install_diagnostics_restore_and_conflict(){
        let t=tempfile::tempdir().unwrap();let c=t.path().join("component");fs::create_dir_all(c.join("payload")).unwrap();
        fs::write(c.join("payload/HU.locmeta"),b"meta").unwrap();fs::write(c.join("payload/HU_full.locres"),b"hu").unwrap();
        let mut p=production();p.meta_hash=f::sha_bytes(b"meta");p.loc_hash=f::sha_bytes(b"hu");
        for i in 0..p.builds.len(){
            let (g,_mf,pak)=fixture(t.path(),&p.builds[i],&format!("correct-{i}"));
            for (name,hash) in &mut p.builds[i].archives{*hash=f::sha_file(&pak.join(name)).unwrap();}
            let st=t.path().join(format!("state-{i}"));let ini=g.join("DuneSandbox/Config/UserGame.ini");let original=fs::read(&ini).unwrap();
            install(&g,&c,&st,&p).unwrap();verify(&g,&st,&p).unwrap();
            assert_eq!(fs::read(g.join("DuneSandbox/Content/Localization/HU/en/HU.locres")).unwrap(),b"hu");
            let patched=fs::read(&ini).unwrap();let mut external=patched.clone();external.extend(b"external");
            fs::write(&ini,external).unwrap();assert!(restore(&g,&st,&p).is_err());
            fs::write(&ini,patched).unwrap();restore(&g,&st,&p).unwrap();assert_eq!(fs::read(&ini).unwrap(),original);
            assert!(!g.join("DuneSandbox/Content/Localization/HU/en/HU.locres").exists());
        }
    }
}
