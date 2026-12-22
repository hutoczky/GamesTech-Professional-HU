use anyhow::{bail,Context,Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path,PathBuf};
use crate::fs_tx as f;
const MANIFEST:&str="51595b002ff02b30219adc0213fca161c8bf401df75786ccec889f1c31a8d192";
fn list(c:&Path)->Result<Vec<(String,String)>>{
    let p=f::checked_path(c,Path::new("patch_sha256.tsv"))?;if f::sha_file(&p)?!=MANIFEST{bail!("Myst V SHA-256 manifest eltérés")}
    let mut list=vec![];let mut seen=BTreeSet::new();
    for line in f::read_text(&p)?.lines(){if line.trim().is_empty(){continue}let(h,n)=line.split_once('\t').context("Érvénytelen Myst V manifest")?;
        if h.len()!=64||!h.bytes().all(|c|c.is_ascii_hexdigit())||n.contains('/')||n.contains('\\')||!(n.ends_with(".loc")||n.ends_with(".sub"))||!seen.insert(n.to_lowercase()){bail!("Érvénytelen Myst V célfájl")}
        let src=f::checked_path(&c.join("patch/dat"),Path::new(n))?;if f::sha_file(&src)?!=h.to_lowercase(){bail!("Myst V payload SHA-256 eltérés: {n}")};list.push((n.into(),h.to_lowercase()));
    }if list.len()!=21{bail!("Myst V nem teljes payload")}Ok(list)
}
fn run_inner(action:&str,g:&Path,c:&Path,st:&Path)->Result<()>{
    let entries=list(c)?;let base=st.join("baseline");let _lock=f::state_lock(st)?;
    let targets=entries.iter().map(|(n,_)|f::checked_path(&g.join("dat"),Path::new(n))).collect::<Result<Vec<_>>>()?;
    f::recover(st,&targets)?;
    if action=="diagnostics"{for((n,h),p)in entries.iter().zip(&targets){if !p.is_file()||f::sha_file(p)?!=*h{bail!("Myst V fájl hiányzik vagy eltér: {n}")}}println!("[OK] Myst V 21/21 magyar fájl SHA-256 helyes. Játék nyelve: Polish.");return Ok(())}
    if action=="install"{
        let mut values=vec![];
        for ((n,h),t)in entries.iter().zip(&targets){if !t.is_file(){bail!("Hiányzó eredeti Myst V fájl: {n}")};let b=f::checked_path(&base,Path::new(n))?;let current=f::sha_file(t)?;
            if b.exists(){let original=f::sha_file(&b)?;if current!=original&&current!=*h{bail!("Myst V külső módosítás; mentés megőrizve: {n}")}}
            else{if current==*h{bail!("Myst V magyarított fájlhoz nincs eredeti mentés: {n}")};f::copy_atomic_verified(t,&b,&current,true)?;}
            values.push(Some(fs::read(f::checked_path(&c.join("patch/dat"),Path::new(n))?)?));
        }f::transact(st,&targets,&values)?;println!("[OK] Fordítás telepítve: Myst V 21/21. A játék szövegnyelve Polish.");Ok(())
    }else if action=="restore"{
        let mut values=vec![];for((n,h),t)in entries.iter().zip(&targets){let b=f::checked_path(&base,Path::new(n))?;if !b.is_file(){bail!("Hiányzó Myst V eredeti mentés: {n}")};let orig=f::sha_file(&b)?;let now=f::sha_file(t)?;if now!=orig&&now!=*h{bail!("Myst V külső módosítás: {n}")};values.push(Some(fs::read(b)?));}
        f::transact(st,&targets,&values)?;println!("[OK] Myst V eredeti állapot visszaállítva.");Ok(())
    }else{bail!("Ismeretlen Myst V művelet")}
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;if !g.join("dat").is_dir(){bail!("Nem érvényes Myst V mappa")};run_inner(action,&g,&c,&g.join(".GamesTechHU_MystV"))
}
#[cfg(test)]mod tests{use super::*;#[test]fn exact_bundled_myst5_install_restore(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_MYST5")else{return};let c=PathBuf::from(c);let d=tempfile::tempdir().unwrap();let g=d.path().join("game");let st=g.join(".GamesTechHU_MystV");fs::create_dir_all(g.join("dat")).unwrap();for(n,_)in list(&c).unwrap(){fs::write(g.join("dat").join(&n),format!("original {n}")).unwrap()}run_inner("install",&g,&c,&st).unwrap();run_inner("diagnostics",&g,&c,&st).unwrap();run_inner("restore",&g,&c,&st).unwrap();for(n,_)in list(&c).unwrap(){assert_eq!(fs::read(g.join("dat").join(&n)).unwrap(),format!("original {n}").as_bytes())}}}
