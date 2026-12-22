use anyhow::{bail,Context,Result};
use chrono::Utc;
use regex::Regex;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::fs;
use std::path::{Path,PathBuf};
use std::time::UNIX_EPOCH;
use crate::fs_tx as f;
const EXTS:&[&str]=&["pak","utoc","ucas","exe","assets","m4b","json","txt","lua","ini","cbo","dat"];
fn profile(id:&str)->Result<(&'static str,Vec<&'static str>)>{
    Ok(match id{
        "dune"=>("1172710",vec!["DuneSandbox/Content/Paks"]),
        "honeycomb"=>("1510440",vec!["Honeycomb/Content/Paks"]),
        "starfield"=>("1716740",vec!["Starfield.exe","Data/Interface"]),
        "subnautica2"=>("1962700",vec!["Subnautica2/Content/Paks","Subnautica2/Binaries/Win64"]),
        "tlc"=>("1783560",vec!["Voyage/Content/Paks"]),
        "scrap"=>("387990",vec!["Data/Gui/Language/English"]),
        "myst4"=>("",vec!["data/english/data.m4b"]),
        "myst5"=>("",vec!["dat"]),
        "7dtd"=>("251570",vec!["7DaysToDie.exe"]),
        "peripeteia"=>("1437760",vec!["Peripeteia.exe"]),
        "elite"=>("359320",vec!["Products"]),
        "aion2"=>("3393110",vec!["Aion2/Content/Paks"]),
        "nomad"=>("2223980",if cfg!(windows){vec!["Nomad Drive_Data/resources.assets"]}else{vec!["Nomad Drive_Data/globalgamemanagers","Nomad Drive_Data/resources.assets"]}),
        "crossout"=>("386180",vec!["lang"]),
        _=>bail!("Ismeretlen játékazonosító")
    })
}
fn allowed_ext(path:&Path)->bool{
    path.extension().and_then(|s|s.to_str()).map_or(false,|e|if cfg!(windows){EXTS.contains(&e.to_ascii_lowercase().as_str())}else{EXTS.contains(&e)})
}
fn visit(path:&Path,out:&mut Vec<PathBuf>,limit:usize)->Result<()> {
    if out.len()>=limit{return Ok(())}
    f::reject_links(path)?;
    let mut files=Vec::new();let mut dirs=Vec::new();
    for e in fs::read_dir(path)?{let e=e?;let p=e.path();f::reject_links(&p)?;
        if e.file_type()?.is_dir(){if cfg!(windows)||!["Saved","Logs","Cache","ue4ss","Mods"].contains(&e.file_name().to_string_lossy().as_ref()){dirs.push(p)}}
        else if e.file_type()?.is_file()&&allowed_ext(&p){files.push(p)}
    }
    // Python os.walk sorted all files and all child directories at each level.
    files.sort();dirs.sort();
    for p in files{out.push(p);if out.len()>=limit{return Ok(())}}
    for p in dirs{visit(&p,out,limit)?;if out.len()>=limit{return Ok(())}}
    Ok(())
}
fn stamp(game:&Path,id:&str)->Result<Value>{
    let(app,rels)=profile(id)?;
    let mut build="nem ismert".to_owned();let mut branch="public".to_owned();
    if !app.is_empty(){
        if let Some(base)=game.parent().and_then(Path::parent){
            let path=base.join(format!("appmanifest_{app}.acf"));
            f::reject_links(&path)?;
            if path.is_file(){
                let raw=String::from_utf8_lossy(&fs::read(path)?).into_owned();
                let re=Regex::new(r#"(?im)^\s*"buildid"\s+"([^"]+)""#)?;
                if let Some(c)=re.captures(&raw){build=c[1].to_owned()}
                let re=Regex::new(r#"(?i)"betakey"\s+"([^"]+)""#)?;
                if let Some(c)=re.captures(&raw){if !c[1].is_empty(){branch=c[1].to_owned()}}
            }
        }
    }
    let mut parts:Vec<(String,u64,i128)>=Vec::new();
    for rel in rels{
        let p=game.join(rel);f::reject_links(&p)?;
        if !p.exists(){continue}
        let mut files=Vec::new();if p.is_file(){files.push(p)}else{visit(&p,&mut files,4000)?;}
        for p in files{
            let m=fs::metadata(&p)?;let rel=f::path_string(p.strip_prefix(game)?)?;
            #[cfg(windows)] let mt={use std::os::windows::fs::MetadataExt; (m.last_write_time() as i128)+504911232000000000i128};
            #[cfg(not(windows))] let mt=match m.modified()?.duration_since(UNIX_EPOCH){Ok(v)=>v.as_nanos() as i128,Err(e)=>-(e.duration().as_nanos() as i128)};
            parts.push((rel,m.len(),mt));if parts.len()>=4000{break}
        }
        if parts.len()>=4000{break}
    }
    let n=parts.len();
    let mut h=Sha256::new();
    if cfg!(windows){
        let mut rows=parts.into_iter().map(|(r,size,mt)|format!("{r}|{size}|{mt}")).collect::<Vec<_>>();
        rows.sort_by(|x,y|x.encode_utf16().cmp(y.encode_utf16()));h.update(rows.join("\n").as_bytes());
        Ok(json!({"buildid":build,"branch":branch,"fingerprint":format!("{:x}",h.finalize()),"files":n}))
    }else{
        parts.sort();
        for row in parts {
            // Existing Python serialized JSON arrays without whitespace/ASCII escaping.
            // File timestamps fit signed 64-bit nanoseconds on supported systems.
            let mt:i64=row.2.try_into().context("Érvénytelen fájlidő")?;
            h.update(serde_json::to_string(&(row.0,row.1,mt))?.as_bytes());
        }
        Ok(json!({"buildid":build,"branch":branch,"manifest_hash":null,"fingerprint":format!("{:x}",h.finalize()),"files":n,"scan_limited":n>=4000}))
    }
}
fn state_file(game:&Path,id:&str,root:&Path)->Result<PathBuf>{
    let path=f::path_string(game)?;
    let path=if cfg!(windows){path.to_lowercase()}else{path};
    let k=f::sha_bytes(path.as_bytes());
    Ok(root.join(format!("{id}-{}.json",&k[..24])))
}
fn run_with_root(action:&str,id:&str,game:PathBuf,mode:&str,root:&Path)->Result<i32>{
    if !["check","commit","status"].contains(&action)||!["install","diagnostics","restore"].contains(&mode){bail!("Érvénytelen biztonsági művelet")}
    let game=fs::canonicalize(game)?;if !game.is_dir(){bail!("A játék könyvtára nem létezik")}
    let current=stamp(&game,id)?;let state=state_file(&game,id,root)?;f::reject_links(&state)?;
    let game_str=f::path_string(&game)?;
    let mut prior=if state.is_file(){Some(serde_json::from_str::<Value>(&f::read_text(&state)?)?)}else{None};
    if let Some(p)=&prior{
        let same=p["game"].as_str().is_some_and(|s|if cfg!(windows){s.eq_ignore_ascii_case(&game_str)}else{s==game_str});
        if !same||p["id"].as_str()!=Some(id){bail!("A biztonsági nyilvántartás idegen játékra mutat.")}
    }
    let changed=prior.as_ref().is_some_and(|p|if cfg!(windows){
        ["buildid","branch","fingerprint"].iter().any(|k|p["stamp"][*k]!=current[*k])
    }else{p["stamp"]!=current});
    let build=current["buildid"].as_str().unwrap_or("?");let branch=current["branch"].as_str().unwrap_or("?");
    let overlay=["subnautica2","scrap"].contains(&id);
    if current["files"].as_u64().unwrap_or(0)>=4000{println!("[FIGYELEM] A vizsgálat 4000 fájlnál megállt: korlátozott biztonsági ellenőrzés.")}
    match action{
        "status"=>{
            println!("[GAMESTECH] {id}: Steam build={build}, ág={branch}, fájlok={}",current["files"]);
            if changed{println!("[FRISSÍTÉS ÉSZLELVE] A fájlok/Steam-build változtak a korábbi sikeres telepítés óta.")}
            else if prior.is_some(){println!("[OK] Az utoljára regisztrált játékbuild változatlan.")}
            else{println!("[INFO] Ez az első ellenőrzés, nincs korábbi telepítési alapállapot.")}
        }
        "check"=>{
            if mode=="restore"{println!("[GAMESTECH] Visszaállítás engedélyezve; a backend saját mentésellenőrzése érvényes.");return Ok(0)}
            if changed{
                let old=prior.as_ref().and_then(|p|p["stamp"]["buildid"].as_str()).unwrap_or("?");
                println!("[GAMESTECH] Frissítés észlelve: {old} -> {build} ({branch}).");
                if mode=="install"&&!overlay{eprintln!("[MEGÁLLÍTÁS] A korábbi javítás új builddel nincs igazolva. Régi bináris magyarítást nem telepítünk automatikusan.");return Ok(33)}
                if overlay{println!("[GAMESTECH] Csak ellenőrzött, mentett szöveges felülírás engedélyezett. A kompatibilitás nem garantált.")}
            }else if mode=="install"{println!("[GAMESTECH] Játékbuild: {build}, ág: {branch}.")}
            if id=="subnautica2"&&branch.eq_ignore_ascii_case("experimental"){println!("[FIGYELEM] Experimental: az UE4SS betöltőnek ehhez a buildhez kell illeszkednie. A HUB a betöltő DLL-jeit nem cseréli.")}
        }
        "commit"=>{
            let value=if mode=="install"{
                Some(json!({"schema":1,"id":id,"game":game_str,"stamp":current,"installed":true,"saved_utc":Utc::now().to_rfc3339()}))
            }else if mode=="restore"{
                prior.take().map(|mut p|{p["installed"]=Value::Bool(false);if !cfg!(windows){p["restored_utc"]=Value::String(Utc::now().to_rfc3339())}p})
            }else{None};
            if let Some(v)=value{
                let mut data=serde_json::to_vec_pretty(&v)?;data.push(b'\n');f::atomic_write(&state,&data)?;
                if mode=="install"{println!("[GAMESTECH] Sikeres telepítés build-ujjlenyomata elmentve (nem játékfájl).")}
            }
        }
        _=>unreachable!()
    }
    Ok(0)
}
pub fn run(action:&str,id:&str,game:PathBuf,mode:&str)->Result<i32>{
    let root=f::user_state_base()?.join("GamesTech/HUHub/build_safety");run_with_root(action,id,game,mode,&root)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn block_drift_allow_restore_commit(){
        let t=tempfile::tempdir().unwrap();let game=t.path().join("steamapps/common/Starfield");fs::create_dir_all(&game).unwrap();fs::write(game.join("Starfield.exe"),b"before").unwrap();
        let mf=t.path().join("steamapps/appmanifest_1716740.acf");fs::write(&mf,"\"AppState\"\n{\n\"buildid\" \"123\"\n}").unwrap();
        let root=t.path().join("state");
        assert_eq!(run_with_root("check","starfield",game.clone(),"install",&root).unwrap(),0);
        assert_eq!(run_with_root("commit","starfield",game.clone(),"install",&root).unwrap(),0);
        assert_eq!(run_with_root("check","starfield",game.clone(),"install",&root).unwrap(),0);
        fs::write(game.join("Starfield.exe"),b"changed and longer").unwrap();
        assert_eq!(run_with_root("check","starfield",game.clone(),"install",&root).unwrap(),33);
        assert_eq!(run_with_root("check","starfield",game.clone(),"restore",&root).unwrap(),0);
        assert_eq!(run_with_root("commit","starfield",game.clone(),"restore",&root).unwrap(),0);
        let rec=fs::read_dir(root).unwrap().next().unwrap().unwrap().path();
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(rec).unwrap()).unwrap()["installed"],false);
    }
}
