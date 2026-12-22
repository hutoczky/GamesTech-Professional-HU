use anyhow::{anyhow,bail,Context,Result};
use fs2::FileExt;
use sha2::{Digest,Sha256};
use serde::{Deserialize,Serialize};
use std::fs::{self,File,OpenOptions};
use std::io::{BufReader,Read,Write};
use std::path::{Component,Path,PathBuf};
use std::sync::atomic::Ordering;
use tempfile::Builder;

pub fn sha_bytes(bytes:&[u8])->String { format!("{:x}",Sha256::digest(bytes)) }
pub fn sha_file(path:&Path)->Result<String>{sha_file_mode(path,true)}
pub fn sha_file_mode(path:&Path,check_cancel:bool)->Result<String>{
    reject_links(path)?;
    let mut r=BufReader::new(File::open(path).with_context(||format!("Nem olvasható: {}",path.display()))?);
    let mut h=Sha256::new();let mut b=[0u8;256*1024];
    loop { if check_cancel&&crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva");} let n=r.read(&mut b)?;if n==0{break}h.update(&b[..n]); }
    Ok(format!("{:x}",h.finalize()))
}
fn is_link(meta:&fs::Metadata)->bool {
    if meta.file_type().is_symlink(){return true}
    #[cfg(windows)] { use std::os::windows::fs::MetadataExt; if meta.file_attributes()&0x400!=0 {return true} }
    false
}
pub fn reject_links(path:&Path)->Result<()> {
    for p in path.ancestors() {
        if p.as_os_str().is_empty(){continue}
        match fs::symlink_metadata(p) {
            Ok(m) if is_link(&m)=>bail!("Szimbolikus hivatkozás vagy junction a célútvonalon: {}",p.display()),
            Ok(_)=>{},
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e).with_context(||format!("Útvonal nem ellenőrizhető: {}",p.display())),
        }
    }
    Ok(())
}
pub fn checked_path(root:&Path,rel:&Path)->Result<PathBuf>{
    if rel.components().any(|c|!matches!(c,Component::Normal(_))){bail!("Nem biztonságos relatív útvonal: {}",rel.display())}
    let path=root.join(rel);reject_links(&path)?;
    if path.exists()&&!path.is_file(){bail!("Nem fájl típusú telepítési cél: {}",path.display())}
    Ok(path)
}
pub fn snapshot(path:&Path)->Result<Option<Vec<u8>>>{
    reject_links(path)?;
    match fs::read(path) {
        Ok(v)=>Ok(Some(v)),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
        Err(e)=>Err(e).with_context(||format!("Nem olvasható: {}",path.display()))
    }
}
pub fn read_text(path:&Path)->Result<String>{
    let d=fs::read(path)?; Ok(String::from_utf8(d.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&d).to_vec())?)
}
fn sync_dir(parent:&Path) { #[cfg(unix)] { let _=File::open(parent).and_then(|f| f.sync_all()); } #[cfg(not(unix))] { let _=parent; } }
pub fn atomic_write(path:&Path,data:&[u8])->Result<()>{
    reject_links(path)?;
    let parent=path.parent().context("Célmappa hiányzik")?;
    fs::create_dir_all(parent)?;
    reject_links(path)?;
    let mut f=Builder::new().prefix(".gamestech-native-").tempfile_in(parent)?;
    f.write_all(data)?;
    if let Ok(meta)=fs::metadata(path){if !meta.is_file(){bail!("Nem fájl: {}",path.display())}f.as_file().set_permissions(meta.permissions())?;}
    f.as_file().sync_all()?;
    f.persist(path).map_err(|e| anyhow!("Atomi csere sikertelen ({}): {}",path.display(),e.error))?;
    sync_dir(parent);
    Ok(())
}
pub fn copy_atomic_verified(source:&Path,target:&Path,expected:&str,check_cancel:bool)->Result<()> {
    reject_links(source)?;reject_links(target)?;
    let parent=target.parent().context("Célmappa hiányzik")?;
    fs::create_dir_all(parent)?;reject_links(target)?;
    let mut r=BufReader::new(File::open(source)?);
    let mut tmp=Builder::new().prefix(".gamestech-native-copy-").tempfile_in(parent)?;
    let mut b=[0u8;256*1024];let mut h=Sha256::new();
    loop{if check_cancel&&crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}let n=r.read(&mut b)?;if n==0{break}tmp.write_all(&b[..n])?;h.update(&b[..n]);}
    if format!("{:x}",h.finalize())!=expected{bail!("A másolandó fájl ellenőrzőösszege eltér.")}
    if let Ok(meta)=fs::metadata(target){if !meta.is_file(){bail!("Nem fájl típusú cél.")}tmp.as_file().set_permissions(meta.permissions())?;}
    tmp.as_file().sync_all()?;tmp.persist(target).map_err(|e|anyhow!("Atomi fájlcsere hiba: {}",e.error))?;sync_dir(parent);
    if sha_file_mode(target,false)?!=expected{bail!("Írás utáni fájl SHA-256 eltérés!")}
    Ok(())
}

pub fn remove_file_safe(path:&Path)->Result<()> {
    reject_links(path)?;
    match fs::remove_file(path){Ok(())=>{if let Some(p)=path.parent(){sync_dir(p)}Ok(())},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.into())}
}
pub fn user_state_base()->Result<PathBuf>{
    #[cfg(windows)] { if let Some(p)=std::env::var_os("LOCALAPPDATA"){return Ok(PathBuf::from(p))} }
    if let Some(p)=std::env::var_os("XDG_STATE_HOME").filter(|x|!x.is_empty()){return Ok(PathBuf::from(p))}
    let h=std::env::var_os("HOME").or_else(||std::env::var_os("USERPROFILE")).context("Felhasználói állapotmappa hiányzik")?;
    Ok(PathBuf::from(h).join(".local/state"))
}
pub fn path_string(path:&Path)->Result<String>{
    let s=path.to_str().context("A fájlútvonal nem UTF-8")?;
    #[cfg(windows)] {
        if let Some(v)=s.strip_prefix(r"\\?\UNC\"){return Ok(format!(r"\\{v}"))}
        if let Some(v)=s.strip_prefix(r"\\?\"){return Ok(v.to_owned())}
    }
    Ok(s.to_owned())
}
pub fn state_lock(state:&Path)->Result<File>{
    reject_links(state)?;
    fs::create_dir_all(state)?;
    let p=state.join(".native.lock");reject_links(&p)?;
    let f=OpenOptions::new().read(true).write(true).create(true).open(p)?;
    f.try_lock_exclusive().context("Másik GamesTech művelet fut; várd meg a végét")?;
    Ok(f)
}
pub fn ensure_backups(state:&Path,items:&[(PathBuf,String)],create:bool)->Result<Vec<Option<Vec<u8>>>> {
    reject_links(state)?;
    let flags:Vec<PathBuf>=items.iter().map(|(_,n)|state.join(format!("{n}.exists"))).collect();
    for f in &flags{reject_links(f)?;}
    if !flags.iter().any(|f|f.exists()) {
        if !create{bail!("Nincs GamesTech visszaállítási mentés; nem törlünk fájlt.")}
        fs::create_dir_all(state)?;
        let before:Vec<Option<Vec<u8>>>=items.iter().map(|(p,_)|snapshot(p)).collect::<Result<_>>()?;
        for ((_,n),value) in items.iter().zip(&before){
            let path=state.join(n);reject_links(&path)?;
            if let Some(v)=value{atomic_write(&path,v)?;}else if path.exists(){bail!("Idegen, jelölés nélküli mentés: {}",path.display())}
        }
        for (f,v) in flags.iter().zip(&before){atomic_write(f,if v.is_some(){b"1"}else{b"0"})?;}
    }
    let mut out=Vec::new();
    for ((_,n),f) in items.iter().zip(&flags){
        if !f.is_file(){bail!("Hiányos eredeti mentés; semmit nem módosítunk.")}
        match read_text(f)?.trim(){
            "0"=>out.push(None),
            "1"=>out.push(Some(snapshot(&state.join(n))?.context("Hiányos eredeti mentés")?)),
            _=>bail!("Érvénytelen mentési állapot; semmit nem módosítunk.")
        }
    }
    Ok(out)
}
pub fn clear_backups(state:&Path,items:&[(PathBuf,String)])->Result<()>{
    for (_,n) in items{remove_file_safe(&state.join(n))?;remove_file_safe(&state.join(format!("{n}.exists")))?;}
    Ok(())
}
fn apply(path:&Path,data:Option<&[u8]>)->Result<()>{
    match data{Some(v)=>atomic_write(path,v),None=>remove_file_safe(path)}
}
fn optional_digest(v:&Option<Vec<u8>>)->Option<String>{v.as_ref().map(|v|sha_bytes(v))}
#[derive(Serialize,Deserialize)]
struct Entry{path:String,before:Option<String>,after:Option<String>}
#[derive(Serialize,Deserialize)]
struct Journal{schema:u32,entries:Vec<Entry>}
fn journal_dir(state:&Path)->PathBuf{state.join(".native-txn")}
fn remove_journal(dir:&Path,count:usize)->Result<()>{
    for i in 0..count{remove_file_safe(&dir.join(format!("snapshot-{i}")))?;}
    remove_file_safe(&dir.join("journal.json"))?;
    remove_file_safe(&dir.join("committed"))?;
    fs::remove_dir(dir)?;if let Some(p)=dir.parent(){sync_dir(p)}Ok(())
}
pub fn recover(state:&Path,targets:&[PathBuf])->Result<()>{
    let dir=journal_dir(state);reject_links(&dir)?;
    if !dir.exists(){return Ok(())}
    let marker=dir.join("journal.json");reject_links(&marker)?;
    let committed=dir.join("committed");reject_links(&committed)?;
    if committed.is_file() {
        let v=read_text(&committed)?;
        if v!="committed"&&v!="rolled-back"{bail!("Érvénytelen tranzakciós lezárás")}
        // Marker is written only after all target changes or full rollback are durable.
        // Partial snapshot cleanup must not make an already completed action unrecoverable.
        remove_journal(&dir,targets.len())?;
        return Ok(())
    }
    if !marker.exists(){
        // No game mutation can begin before the durable journal is committed.
        // Remove only expected staging snapshot names; unknown files block recovery.
        for item in fs::read_dir(&dir)?{let p=item?.path();reject_links(&p)?;let n=p.file_name().and_then(|n|n.to_str()).unwrap_or("");
            if !n.strip_prefix("snapshot-").is_some_and(|s|s.parse::<usize>().is_ok_and(|i|i<targets.len())){bail!("Ismeretlen tranzakciós fájl: {}",p.display())}
            remove_file_safe(&p)?;
        }
        fs::remove_dir(&dir)?;return Ok(())
    }
    let j:Journal=serde_json::from_slice(&fs::read(&marker)?)?;
    if j.schema!=1||j.entries.len()!=targets.len(){bail!("Sérült tranzakciós napló; kézi ellenőrzés szükséges.")}
    let mut before=Vec::new();
    for (i,(t,e)) in targets.iter().zip(&j.entries).enumerate(){
        if e.path!=path_string(t)?{bail!("A tranzakciós napló idegen célra mutat.")}
        let b=snapshot(&dir.join(format!("snapshot-{i}")))?;
        if optional_digest(&b)!=e.before{bail!("Sérült tranzakciós mentés.")}
        let current=optional_digest(&snapshot(t)?);
        if current!=e.before&&current!=e.after{bail!("A félbemaradt művelet óta külső módosítás történt. Mentés megőrizve.")}
        before.push(b);
    }
    for (p,v) in targets.iter().zip(&before){apply(p,v.as_deref())?;}
    atomic_write(&dir.join("committed"),b"rolled-back")?;
    remove_journal(&dir,targets.len())?;
    println!("[OK] Félbemaradt natív művelet eredeti állapotát visszaállítottuk.");
    Ok(())
}
pub fn transact(state:&Path,targets:&[PathBuf],values:&[Option<Vec<u8>>])->Result<()>{
    if targets.len()!=values.len(){bail!("Érvénytelen tranzakció")}
    recover(state,targets)?;
    if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva, nincs módosítás")}
    let before=targets.iter().map(|p|snapshot(p)).collect::<Result<Vec<_>>>()?;
    let dir=journal_dir(state);fs::create_dir(&dir)?;
    let mut entries=Vec::new();
    for (i,((p,b),v)) in targets.iter().zip(&before).zip(values).enumerate(){
        if let Some(data)=b{atomic_write(&dir.join(format!("snapshot-{i}")),data)?;}
        entries.push(Entry{path:path_string(p)?,before:optional_digest(b),after:optional_digest(v)});
    }
    atomic_write(&dir.join("journal.json"),&serde_json::to_vec(&Journal{schema:1,entries})?)?;
    let result=(||->Result<()>{
        for (p,v) in targets.iter().zip(values){
            if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
            apply(p,v.as_deref())?;
            if optional_digest(&snapshot(p)?)!=optional_digest(v){bail!("A fájl írás utáni SHA-256 ellenőrzése sikertelen: {}",p.display())}
        }
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        Ok(())
    })();
    match result {
        Ok(())=>{atomic_write(&dir.join("committed"),b"committed")?;remove_journal(&dir,targets.len())},
        Err(e)=>{recover(state,targets).context("Visszaállítás nem fejeződött be; napló megőrizve")?;Err(e)}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn transaction_and_backups(){
        let t=tempfile::tempdir().unwrap();let st=t.path().join("state");fs::create_dir(&st).unwrap();let p=t.path().join("a");let q=t.path().join("b");fs::write(&p,b"old").unwrap();
        let items=vec![(p.clone(),"a.bak".into()),(q.clone(),"b.bak".into())];
        let before=ensure_backups(&st,&items,true).unwrap();assert_eq!(before,vec![Some(b"old".to_vec()),None]);
        let targets=vec![p.clone(),q.clone()];let values=vec![Some(b"new".to_vec()),Some(b"new2".to_vec())];
        transact(&st,&targets,&values).unwrap();assert_eq!(fs::read(&p).unwrap(),b"new");
        let orig=ensure_backups(&st,&items,false).unwrap();transact(&st,&targets,&orig).unwrap();
        assert_eq!(fs::read(p).unwrap(),b"old");assert!(!q.exists());
    }
    #[test]fn interrupted_transaction_recovers_and_conflict_blocks(){
        let t=tempfile::tempdir().unwrap();let st=t.path().join("state");fs::create_dir(&st).unwrap();let p=t.path().join("a");fs::write(&p,b"new").unwrap();
        let dir=journal_dir(&st);fs::create_dir(&dir).unwrap();fs::write(dir.join("snapshot-0"),b"old").unwrap();
        let j=Journal{schema:1,entries:vec![Entry{path:path_string(&p).unwrap(),before:Some(sha_bytes(b"old")),after:Some(sha_bytes(b"new"))}]};
        fs::write(dir.join("journal.json"),serde_json::to_vec(&j).unwrap()).unwrap();
        fs::write(&p,b"external").unwrap();assert!(recover(&st,&[p.clone()]).is_err());assert!(dir.exists());
        fs::write(&p,b"new").unwrap();recover(&st,&[p.clone()]).unwrap();assert_eq!(fs::read(p).unwrap(),b"old");assert!(!dir.exists());
    }
}
