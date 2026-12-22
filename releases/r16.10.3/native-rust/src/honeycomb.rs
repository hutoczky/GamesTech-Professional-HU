use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::fs;
use std::path::{Path,PathBuf};
use crate::fs_tx as f;
#[derive(Deserialize)]struct Loose{path:String,sha256:String,size:u64}
#[derive(Deserialize)]struct Manifest{
    steam_appid:String,patch_filename:String,patch_sha256:String,loose_payload:Vec<Loose>,
    config_marker_begin:String,config_marker_end:String,localization_targets_to_chunk:Vec<String>
}
struct Payload{target:PathBuf,source:PathBuf,sha:String}
fn hash_valid(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_hexdigit())}
fn manifest(c:&Path)->Result<Manifest>{
    let p=f::checked_path(c,Path::new("manifest.json"))?;
    let m:Manifest=serde_json::from_slice(&fs::read(p)?)?;
    if m.steam_appid!="1510440"||m.patch_filename!="pakchunk999-Windows_999_P.pak"||!hash_valid(&m.patch_sha256)||m.loose_payload.len()!=12||
        m.config_marker_begin!="; GamesTech Honeycomb FULL HU V2.1 BEGIN"||m.config_marker_end!="; GamesTech Honeycomb FULL HU V2.1 END"||
        m.localization_targets_to_chunk.iter().map(String::as_str).ne(["Compendium","Construction","Items","Journal","UserInterface"]) {bail!("Érvénytelen Honeycomb payload leíró")}
    Ok(m)
}
fn payloads(g:&Path,c:&Path,m:&Manifest)->Result<Vec<Payload>>{
    let mut result=vec![Payload{target:f::checked_path(g,&Path::new("Honeycomb/Content/Paks").join(&m.patch_filename))?,source:f::checked_path(c,&Path::new("payload").join(&m.patch_filename))?,sha:m.patch_sha256.clone()}];
    let mut seen=std::collections::BTreeSet::new();
    for x in &m.loose_payload{
        if !x.path.ends_with(".locres")||(!x.path.starts_with("Honeycomb/Content/Localization/")&&!x.path.starts_with("Honeycomb/Plugins/XeSS/Content/Localization/"))||!hash_valid(&x.sha256)||!seen.insert(&x.path){bail!("Érvénytelen Honeycomb cél: {}",x.path)}
        let source=f::checked_path(c,&Path::new("payload/loose").join(&x.path))?;
        if !source.is_file()||fs::metadata(&source)?.len()!=x.size{bail!("Hiányos Honeycomb nyelvi payload")}
        result.push(Payload{target:f::checked_path(g,Path::new(&x.path))?,source,sha:x.sha256.clone()});
    }
    Ok(result)
}
fn configs(g:&Path)->Result<Vec<PathBuf>>{
    let mut r=vec![];
    for d in ["Windows","WindowsNoEditor"]{for n in ["Game.ini","GameUserSettings.ini"]{r.push(f::checked_path(g,&Path::new("Honeycomb/Saved/Config").join(d).join(n))?)}}
    Ok(r)
}
fn state(g:&Path)->Result<PathBuf>{
    let s=f::path_string(g)?;let s=if cfg!(windows){s.to_lowercase()}else{s};
    Ok(f::user_state_base()?.join("GamesTech/HoneycombHU").join(&f::sha_bytes(s.as_bytes())[..16]))
}
fn strip(t:&str,m:&Manifest)->Result<String>{
    if t.matches(&m.config_marker_begin).count()!=t.matches(&m.config_marker_end).count(){bail!("Sérült Honeycomb INI blokk.")}
    let mut inside=false;let mut lines=vec![];
    for l in t.lines(){
        if l.trim()==m.config_marker_begin{if inside{bail!("Sérült Honeycomb INI blokk")}inside=true;continue}
        if l.trim()==m.config_marker_end{if !inside{bail!("Sérült Honeycomb INI blokk")}inside=false;continue}
        if !inside{lines.push(l)}
    }
    if inside{bail!("Sérült Honeycomb INI blokk")}
    let nl=if cfg!(windows){"\r\n"}else{"\n"};
    Ok(lines.join(nl).trim_end().to_owned()+nl)
}
fn config_value(p:&Path,m:&Manifest)->Result<Vec<u8>>{
    let text=if p.exists(){strip(&f::read_text(p)?,m)?}else{String::new()};
    let nl=if cfg!(windows){"\r\n"}else{"\n"};
    let mut b=vec![m.config_marker_begin.clone(),"[Internationalization]".into(),"Culture=hu".into(),"Language=hu".into(),"Locale=hu".into()];
    if !cfg!(windows){
        for x in &m.localization_targets_to_chunk{b.push(format!("+LocalizationPaths=%GAMEDIR%Content/Localization/{x}"));}
        b.push("+LocalizationPaths=%GAMEDIR%Plugins/XeSS/Content/Localization/XeSS".into());
    }
    b.push(m.config_marker_end.clone());Ok(format!("{}{nl}{nl}{}{nl}",text.trim_end(),b.join(nl)).into_bytes())
}
fn verify(p:&[Payload],cfg:&[PathBuf],m:&Manifest)->Result<()> {
    for x in p{if !x.target.is_file()||f::sha_file(&x.target)?!=x.sha{bail!("Honeycomb payload eltér: {}",x.target.display())}}
    for x in cfg{let t=f::read_text(x)?;if !t.contains(&m.config_marker_begin)||!t.contains(&m.config_marker_end)||!t.contains("Culture=hu"){bail!("Honeycomb nyelvi konfiguráció hiányos: {}",x.display())}}
    println!("[OK] Honeycomb magyarítás sértetlen.");Ok(())
}
fn items(p:&[Payload],cfg:&[PathBuf])->Vec<(PathBuf,String)>{
    p.iter().map(|x|x.target.clone()).chain(cfg.iter().cloned()).enumerate().map(|(i,p)|(p,format!("{i}.bak"))).collect()
}
fn run_inner(action:&str,g:&Path,c:&Path,st:&Path,m:&Manifest)->Result<()>{
    let p=payloads(g,c,m)?;let cfg=configs(g)?;let i=items(&p,&cfg);let targets=i.iter().map(|(p,_)|p.clone()).collect::<Vec<_>>();
    if action=="diagnostics"{if st.join(".native-txn").exists(){bail!("Félbemaradt natív művelet; visszaállítás szükséges.")}return verify(&p,&cfg,m)}
    let _lock=f::state_lock(st)?;f::recover(st,&targets)?;
    let has_backup=i.iter().any(|(_,n)|st.join(format!("{n}.exists")).exists());
    for x in &p{
        if x.target.exists()&&f::sha_file(&x.target)?!=x.sha{bail!("Idegen Honeycomb fájl; nem írjuk felül: {}",x.target.display())}
    }
    match action{
        "install"=>{
            // A fully applied old version is already installed. No synthetic backups are invented.
            if !has_backup&&p.iter().any(|x|x.target.exists()){
                verify(&p,&cfg,m).context("Részleges korábbi Honeycomb telepítés; előbb visszaállítás szükséges")?;
                println!("[OK] Fordítás telepítve");return Ok(())
            }
            let mut values=Vec::new();for x in &p{
                if f::sha_file(&x.source)?!=x.sha{bail!("Sérült Honeycomb magyar payload")}
                values.push(Some(fs::read(&x.source)?));
            }
            for x in &cfg{values.push(Some(config_value(x,m)?));}
            f::ensure_backups(st,&i,true)?;f::transact(st,&targets,&values)?;verify(&p,&cfg,m)?;
            println!("[OK] Fordítás telepítve");Ok(())
        }
        "restore"=>{
            // Originals from the new runtime are restored byte-exact. Legacy installs had no
            // original backups; remove only known identical translation payloads/owned INI blocks.
            let vals=if has_backup{
                let before=f::ensure_backups(st,&i,false)?;
                for (idx,x) in cfg.iter().enumerate(){if x.exists(){
                    let actual=f::snapshot(x)?;let old=&before[p.len()+idx];
                    let expected=old.as_ref().map(|v|String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
                    let t=f::read_text(x)?;let stripped=strip(&t,m)?.trim_end().to_owned();
                    let old_stripped=strip(expected.trim_start_matches('\u{feff}'),m)?.trim_end().to_owned();
                    if actual!=*old&&stripped!=old_stripped{bail!("A Honeycomb INI külső módosítást tartalmaz; mentés megőrizve.")}
                }else if before[p.len()+idx].is_some(){bail!("A Honeycomb INI a telepítés után eltűnt; mentés megőrizve.")}}
                before
            }else{
                let mut vals=vec![None;p.len()];
                for x in &cfg{if let Some(b)=f::snapshot(x)?{
                    let t=f::read_text(x)?;
                    vals.push(Some(if t.contains(&m.config_marker_begin){strip(&t,m)?.into_bytes()}else{b}));
                }else{vals.push(None)}}
                vals
            };
            f::transact(st,&targets,&vals)?;if has_backup{f::clear_backups(st,&i)?;}
            println!("[OK] Honeycomb magyarítás eltávolítva.");Ok(())
        }
        _=>bail!("Ismeretlen Honeycomb művelet")
    }
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()> {
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;
    let base=g.join("Honeycomb/Content/Paks/Honeycomb-Windows.pak");f::reject_links(&base)?;
    if !base.is_file(){bail!("Nem érvényes Honeycomb játékmappa.")}
    let m=manifest(&c)?;run_inner(action,&g,&c,&state(&g)?,&m)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn install_verify_restore_exact_and_foreign_block(){
        let t=tempfile::tempdir().unwrap();let g=t.path().join("game");let c=t.path().join("component");
        let p=g.join("Honeycomb/Content/Paks");fs::create_dir_all(&p).unwrap();fs::write(p.join("Honeycomb-Windows.pak"),b"base").unwrap();
        fs::create_dir_all(c.join("payload")).unwrap();let fnm="pakchunk999-Windows_999_P.pak";fs::write(c.join("payload").join(fnm),b"patch").unwrap();
        let m=Manifest{steam_appid:"1510440".into(),patch_filename:fnm.into(),patch_sha256:f::sha_bytes(b"patch"),loose_payload:vec![],config_marker_begin:"; marker begin".into(),config_marker_end:"; marker end".into(),localization_targets_to_chunk:vec!["Items".into()]};
        let cfg=configs(&g).unwrap();fs::create_dir_all(cfg[0].parent().unwrap()).unwrap();let original=b"[Original]\r\nSetting=1\r\n";fs::write(&cfg[0],original).unwrap();
        let st=t.path().join("state");
        fs::write(p.join(fnm),b"foreign").unwrap();assert!(run_inner("install",&g,&c,&st,&m).is_err());fs::remove_file(p.join(fnm)).unwrap();
        run_inner("install",&g,&c,&st,&m).unwrap();run_inner("diagnostics",&g,&c,&st,&m).unwrap();
        run_inner("restore",&g,&c,&st,&m).unwrap();assert_eq!(fs::read(&cfg[0]).unwrap(),original);assert!(!p.join(fnm).exists());
    }
}
