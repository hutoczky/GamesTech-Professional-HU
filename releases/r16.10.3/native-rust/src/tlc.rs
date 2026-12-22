use anyhow::{bail,Context,Result};
use std::{fs,path::{Path,PathBuf}};
use crate::{fs_tx as f,vdf};
const BUILD:&str="23962331";
const ITEMS:[(&str,&str);3]=[
 ("pakchunk0optional-Windows_HU.pak","b8f1020d24fabc1608664236f4dbb9ffa013301765033704bb72a43c4e8087ba"),
 ("pakchunk0optional-Windows_HU.ucas","21bab2543f9ef6a31cdf12ec12a792589f612466b42789998227a4b30f737149"),
 ("pakchunk0optional-Windows_HU.utoc","4a7d5a635c6c9371b2f5f5cb6a6c0b4229e514bd600ff9a4c95e8f95022b48e8")];
fn paks(g:&Path)->Result<PathBuf>{
    for p in [g.join("Voyage/Content/Paks"),g.join("Content/Paks")]{f::reject_links(&p)?;if p.is_dir(){return Ok(p)}}
    bail!("Nem érvényes The Last Caretaker játékmappa")
}
fn build(g:&Path)->Result<()>{
    let steam=g.ancestors().find(|p|p.file_name().is_some_and(|x|x=="steamapps")).context("Nincs Steam build ellenőrzés; ismeretlen játékverzió.")?;
    let p=steam.join("appmanifest_1783560.acf");let app=vdf::appstate(&p)?;let got=app.text("buildid")?.unwrap_or("");
    if app.text("appid")?!=Some("1783560")||got!=BUILD{bail!("The Last Caretaker ellenőrzött build {BUILD}; található: {got}.")}
    Ok(())
}
fn check_running()->Result<()>{
    #[cfg(windows)]{let out=std::process::Command::new("tasklist").args(["/FI","IMAGENAME eq Voyage-Win64-Shipping.exe","/NH"]).output()?;if !out.status.success(){bail!("Játék futási állapota nem ellenőrizhető")};if String::from_utf8_lossy(&out.stdout).to_ascii_lowercase().contains("voyage-win64-shipping"){bail!("The Last Caretaker fut; zárd be.")}}
    #[cfg(unix)]{for e in fs::read_dir("/proc")?{let e=e?;let name=e.file_name();let n=name.to_string_lossy();if !n.bytes().all(|c|c.is_ascii_digit())||n==std::process::id().to_string(){continue}if let Ok(v)=fs::read(e.path().join("cmdline")){if String::from_utf8_lossy(&v).to_ascii_lowercase().contains("voyage-win64-shipping"){bail!("The Last Caretaker fut; zárd be.")}}}}
    Ok(())
}
fn run_inner(action:&str,g:&Path,c:&Path,st:&Path,check:bool)->Result<()>{
    let p=paks(g)?;let mut vals=vec![];let mut targets=vec![];
    for(n,h)in ITEMS{let src=f::checked_path(&c.join("Payload/TheLastCaretaker"),Path::new(n))?;if f::sha_file(&src)?!=h{bail!("The Last Caretaker payload SHA-256 eltérés")};vals.push(Some(fs::read(src)?));targets.push(f::checked_path(&p,Path::new(n))?);}
    let lock=f::state_lock(st)?;let _=&lock;let meta=st.join("install.meta");let mut all=targets.clone();all.push(meta.clone());f::recover(st,&all)?;
    if action=="diagnostics"{for((_,h),x)in ITEMS.iter().zip(&targets){if !x.is_file()||f::sha_file(x)?!=*h{bail!("The Last Caretaker patch hiányzik vagy eltér")}}println!("[OK] The Last Caretaker 3/3 magyar PAK/UCAS/UTOC hash rendben.");return Ok(())}
    if check{check_running()?;if action=="install"{build(g)?}}
    let mut originals=vec![];
    for((n,h),t)in ITEMS.iter().zip(&targets){let fsd=st.join("files").join(n);f::reject_links(&fsd)?;let recorded=fsd.join("recorded");
        if !recorded.exists(){
            if action=="restore"&&t.exists(){if f::sha_file(t)?!=*h{bail!("Idegen The Last Caretaker patch; nem töröljük.")};bail!("Nincs igazolt saját mentési nyilvántartás")}
            if action=="restore"{originals.push(None);continue}
            // If a target existed, retain its original bytes exactly.
            let before=f::snapshot(t)?;
            if before.as_ref().is_some_and(|b|f::sha_bytes(b)==*h){bail!("Telepített patchhez nincs eredeti mentés.")}
            if fsd.exists(){if fsd.join("original.bin").exists(){bail!("Részleges eredeti mentés; megőrizzük.")}}
            fs::create_dir_all(&fsd)?;f::atomic_write(&fsd.join("target_path.txt"),format!("{}\n",f::path_string(t)?).as_bytes())?;
            if let Some(b)=&before{f::atomic_write(&fsd.join("original.bin"),b)?;f::atomic_write(&fsd.join("had_original.txt"),b"1\n")?;f::atomic_write(&fsd.join("original_sha256.txt"),format!("{}\n",f::sha_bytes(b)).as_bytes())?;}else{f::atomic_write(&fsd.join("had_original.txt"),b"0\n")?;f::atomic_write(&fsd.join("original_sha256.txt"),b"\n")?}
            f::atomic_write(&recorded,b"")?;
        }
        let target_path=f::read_text(&fsd.join("target_path.txt"))?;if target_path.trim()!=f::path_string(t)?{bail!("Más The Last Caretaker telepítés mentése")}
        let orig=match f::read_text(&fsd.join("had_original.txt"))?.trim(){"0"=>None,"1"=>{let b=fs::read(fsd.join("original.bin"))?;if f::sha_bytes(&b)!=f::read_text(&fsd.join("original_sha256.txt"))?.trim(){bail!("Sérült eredeti The Last Caretaker mentés")};Some(b)},_=>bail!("Érvénytelen eredeti mentési állapot")};
        let now=f::snapshot(t)?;if now!=orig&&now.as_ref().is_none_or(|b|f::sha_bytes(b)!=*h){bail!("Külső The Last Caretaker módosítás; megőrizzük a mentést.")}
        originals.push(orig);
    }
    if action=="install"{
        vals.push(Some(format!("version=2.4.1\ngame=The Last Caretaker\nbuild={BUILD}\nroot={}\ninstalled_at={}\n",f::path_string(g)?,chrono::Local::now().to_rfc3339()).into_bytes()));f::transact(st,&all,&vals)?;println!("[OK] Fordítás telepítve");Ok(())
    }else if action=="restore"{originals.push(None);f::transact(st,&all,&originals)?;println!("[OK] The Last Caretaker eredeti állapot visszaállítva.");Ok(())}
    else{bail!("Ismeretlen The Last Caretaker művelet")}
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;let st=std::env::var_os("GT_STATE_ROOT").map(PathBuf::from).unwrap_or(f::user_state_base()?.join("GamesTech/Subnautica2_TheLastCaretaker_HU")).join("tlc");run_inner(action,&g,&c,&st,true)}
#[cfg(test)]mod tests{use super::*;#[test]fn exact_payload_triplet_and_restore(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_TLC")else{return};let c=PathBuf::from(c);let t=tempfile::tempdir().unwrap();let g=t.path().join("game");let p=g.join("Voyage/Content/Paks");fs::create_dir_all(&p).unwrap();let state=t.path().join("state");run_inner("install",&g,&c,&state,false).unwrap();run_inner("diagnostics",&g,&c,&state,false).unwrap();run_inner("restore",&g,&c,&state,false).unwrap();for(n,_)in ITEMS{assert!(!p.join(n).exists())}}}
