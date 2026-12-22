//! Streaming multi-file transaction with crash-safe rollback for large original archives.
use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::fs;
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::fs_tx as f;
#[derive(Serialize,Deserialize)]struct Item{target:String,before:Option<String>,after:Option<String>}
#[derive(Serialize,Deserialize)]struct Journal{schema:u32,items:Vec<Item>}
fn snap_dir(s:&Path)->PathBuf{s.join(".native-stream-txn")}
fn digest(p:&Path,cancel:bool)->Result<Option<String>>{f::reject_links(p)?;if p.exists(){Ok(Some(f::sha_file_mode(p,cancel)?))}else{Ok(None)}}
fn clean(d:&Path,count:usize)->Result<()>{
    for i in 0..count{f::remove_file_safe(&d.join(format!("snapshot-{i}")))?;}
    f::remove_file_safe(&d.join("journal.json"))?;f::remove_file_safe(&d.join("committed"))?;fs::remove_dir(d)?;Ok(())
}
pub fn recover(s:&Path,targets:&[PathBuf])->Result<()>{
    let d=snap_dir(s);f::reject_links(&d)?;if !d.exists(){return Ok(())}
    let journal=d.join("journal.json");let marker=d.join("committed");
    if marker.is_file(){let v=f::read_text(&marker)?;if v!="committed"&&v!="rolled-back"{bail!("Érvénytelen stream tranzakció állapot")}return clean(&d,targets.len())}
    if !journal.is_file(){
        for e in fs::read_dir(&d)?{let p=e?.path();f::reject_links(&p)?;let n=p.file_name().and_then(|n|n.to_str()).unwrap_or("");if !n.strip_prefix("snapshot-").is_some_and(|s|s.parse::<usize>().is_ok_and(|i|i<targets.len())){bail!("Ismeretlen stream mentés; megőrizzük.")}f::remove_file_safe(&p)?;}
        fs::remove_dir(d)?;return Ok(())
    }
    let j:Journal=serde_json::from_slice(&fs::read(&journal)?)?;
    if j.schema!=1||j.items.len()!=targets.len(){bail!("Érvénytelen stream tranzakció napló")}
    for(i,(t,e))in targets.iter().zip(&j.items).enumerate(){
        if e.target!=f::path_string(t)?{bail!("Idegen stream tranzakció cél")}
        if digest(&d.join(format!("snapshot-{i}")),false)?!=e.before{bail!("Sérült eredeti stream mentés")}
        let now=digest(t,false)?;if now!=e.before&&now!=e.after{bail!("Külső módosítás; stream mentés megőrizve.")}
    }
    for(i,(t,e))in targets.iter().zip(&j.items).enumerate(){if let Some(h)=&e.before{f::copy_atomic_verified(&d.join(format!("snapshot-{i}")),t,h,false)?}else{f::remove_file_safe(t)?}}
    f::atomic_write(&marker,b"rolled-back")?;clean(&d,targets.len())
}
pub fn transact(s:&Path,targets:&[PathBuf],values:&[Option<PathBuf>])->Result<()>{
    if targets.len()!=values.len()||targets.iter().collect::<std::collections::BTreeSet<_>>().len()!=targets.len(){bail!("Érvénytelen stream tranzakció terv")}
    recover(s,targets)?;if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
    let d=snap_dir(s);fs::create_dir(&d)?;
    let mut items=vec![];
    for(i,(t,v))in targets.iter().zip(values).enumerate(){
        let before=digest(t,true)?;let after=if let Some(v)=v{Some(f::sha_file(v)?)}else{None};
        if let Some(h)=&before{f::copy_atomic_verified(t,&d.join(format!("snapshot-{i}")),h,true)?}
        items.push(Item{target:f::path_string(t)?,before,after});
    }
    f::atomic_write(&d.join("journal.json"),&serde_json::to_vec_pretty(&Journal{schema:1,items:items.iter().map(|x|Item{target:x.target.clone(),before:x.before.clone(),after:x.after.clone()}).collect()})?)?;
    let result=(||->Result<()>{
        for(t,e)in targets.iter().zip(&items){if digest(t,true)?!=e.before{bail!("A célfájl közben megváltozott")}}
        for((t,v),e)in targets.iter().zip(values).zip(&items){if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
            if let Some(v)=v{f::copy_atomic_verified(v,t,e.after.as_deref().context("Hiányzó célhash")?,true)?}else{f::remove_file_safe(t)?}
            if digest(t,true)?!=e.after{bail!("Stream tranzakció visszaellenőrzés sikertelen")}
        }
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")};Ok(())
    })();
    match result{Ok(())=>{f::atomic_write(&d.join("committed"),b"committed")?;clean(&d,targets.len())},Err(e)=>{recover(s,targets)?;Err(e)}}
}
#[cfg(test)]mod tests{use super::*;#[test]fn file_replace_and_restore(){let t=tempfile::tempdir().unwrap();let st=t.path().join("state");fs::create_dir(&st).unwrap();let p=t.path().join("a");let q=t.path().join("new");fs::write(&p,b"old").unwrap();fs::write(&q,b"new").unwrap();transact(&st,&[p.clone()],&[Some(q)]).unwrap();assert_eq!(fs::read(&p).unwrap(),b"new");transact(&st,&[p.clone()],&[None]).unwrap();assert!(!p.exists())}}
