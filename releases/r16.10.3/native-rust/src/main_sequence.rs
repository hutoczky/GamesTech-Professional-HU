use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::io::{BufReader,Cursor};
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::fs_tx as f;
const MOD:&str="pakchunk9999-Windows_P.pak";
const LEGACY:&str="zz_GamesTech_MainSequence_Demo_HU_P.pak";
const SIDES:[&str;2]=["pakchunk9999-Windows_P.utoc","pakchunk9999-Windows_P.ucas"];
const ENTRY:&str="MainSequence/Content/Localization/Game/en/Game.locres";
const MAGIC:[u8;16]=[0x0e,0x14,0x74,0x75,0x67,0x4a,0x03,0xfc,0x4a,0x15,0x90,0x9d,0xc3,0x37,0x7f,0x1b];
const CATALOG_SHA:&str="193077cc29547dcb4d95a4dfa705b56bc365d0461150dc9c134d63b53e3263cd";
struct Reader<'a>{b:&'a[u8],p:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8]>{let end=self.p.checked_add(n).context("LocRes méret túlcsordulás")?;let v=self.b.get(self.p..end).context("Sérült vagy hiányos LocRes")?;self.p=end;Ok(v)}
    fn u32(&mut self)->Result<u32>{Ok(u32::from_le_bytes(self.take(4)?.try_into()?))}
    fn i32(&mut self)->Result<i32>{Ok(i32::from_le_bytes(self.take(4)?.try_into()?))}
    fn i64(&mut self)->Result<i64>{Ok(i64::from_le_bytes(self.take(8)?.try_into()?))}
    fn text(&mut self)->Result<String>{let n=self.i32()?;if n.unsigned_abs()>800000{bail!("Túl hosszú LocRes szöveg")};if n>0{
        let b=self.take(n as usize)?;if b.last()!=Some(&0){bail!("Hiányzó LocRes szövegvég")};Ok(String::from_utf8(b[..b.len()-1].to_vec())?)
    }else if n<0{let b=self.take(n.unsigned_abs() as usize*2)?;let mut v=b.chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>();if v.pop()!=Some(0){bail!("Hiányzó UTF-16 LocRes szövegvég")};Ok(String::from_utf16(&v)?)}else{Ok(String::new())}}
}
#[derive(Clone,Debug,PartialEq,Eq)]struct Row{ns:String,key:String,hash:u32,idx:usize}
struct Locres{pool_pos:usize,table:Vec<(String,i32)>,rows:Vec<Row>}
fn parse(blob:&[u8])->Result<Locres>{
    let mut r=Reader{b:blob,p:0};if r.take(16)?!=MAGIC||r.take(1)?[0]!=3{bail!("Nem támogatott Main Sequence LocRes verzió")}
    let pool_pos=usize::try_from(r.i64()?)?;let entries=r.u32()? as usize;
    if pool_pos<r.p||pool_pos>=blob.len()||entries>400000{bail!("Érvénytelen LocRes táblázat")}
    let mut p=Reader{b:blob,p:pool_pos};let count=p.i32()?;if !(0..=300000).contains(&count){bail!("Érvénytelen LocRes szövegszám")}
    let mut table=vec![];for _ in 0..count{table.push((p.text()?,p.i32()?));}if p.p!=blob.len(){bail!("Ismeretlen LocRes utóadat")}
    let spaces=r.u32()?;if spaces>100000{bail!("Túl sok LocRes névtér")}
    let mut rows=vec![];let mut seen=BTreeSet::new();
    for _ in 0..spaces{r.u32()?;let ns=r.text()?;let n=r.u32()?;if n>400000||rows.len()+n as usize>400000{bail!("Túl sok LocRes kulcs")}
        for _ in 0..n{r.u32()?;let key=r.text()?;let hash=r.u32()?;let idx=usize::try_from(r.i32()?)?;if idx>=table.len()||!seen.insert((ns.clone(),key.clone())){bail!("Hibás vagy ismételt LocRes hivatkozás")};rows.push(Row{ns:ns.clone(),key,hash,idx});}}
    if r.p>pool_pos||rows.len()!=entries{bail!("LocRes kulcstábla eltérés")};Ok(Locres{pool_pos,table,rows})
}
fn encode(v:&str,out:&mut Vec<u8>){
    if v.is_ascii(){out.extend_from_slice(&((v.len()+1)as i32).to_le_bytes());out.extend_from_slice(v.as_bytes());out.push(0)}
    else{let t=v.encode_utf16().chain([0]).collect::<Vec<_>>();out.extend_from_slice(&(-(t.len()as i32)).to_le_bytes());for x in t{out.extend_from_slice(&x.to_le_bytes());}}
}
#[derive(Deserialize)]struct Record{namespace:String,key:String,source_hash:u32,en:String,hu:String}
#[derive(Deserialize)]struct Catalog{steam_appid:u32,records:Vec<Record>}
fn catalog(c:&Path)->Result<Catalog>{
    let b=fs::read(f::checked_path(c,Path::new("translations_by_key.json"))?)?;
    if f::sha_bytes(&b)!=CATALOG_SHA{bail!("Main Sequence fordítási adatbázis SHA-256 eltérés")}
    let ca:Catalog=serde_json::from_slice(&b)?;if ca.steam_appid!=3640620||ca.records.len()!=1439{bail!("Nem érvényes Main Sequence szövegadatbázis")};Ok(ca)
}
fn merge(blob:&[u8],ca:&[Record],min_rows:usize,min_matched:usize)->Result<(Vec<u8>,usize,usize)>{
    let l=parse(blob)?;let records=ca.iter().map(|r|((&r.namespace,&r.key,r.source_hash),r)).collect::<BTreeMap<_,_>>();
    if records.len()!=ca.len(){bail!("Ismételt katalógus kulcs")}
    let mut replacement=BTreeMap::new();let mut matched=0;
    for r in &l.rows{if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        if let Some(hit)=records.get(&(&r.ns,&r.key,r.hash)){if l.table[r.idx].0==hit.en{
            if let Some(old)=replacement.insert(r.idx,&hit.hu){if old!=&hit.hu{bail!("Közös LocRes indexhez eltérő fordítások")}}matched+=1;
        }}
    }
    if l.rows.len()<min_rows||matched<min_matched.max(l.rows.len()*45/100){bail!("Játékfrissítés után túl sok ismeretlen szöveg: {matched}/{}",l.rows.len())}
    // Avoid changing text for unmatched keys that share an index with matched keys.
    for r in &l.rows{if let Some(value)=replacement.get(&r.idx){
        let hit=records.get(&(&r.ns,&r.key,r.hash));if !hit.is_some_and(|x|x.en==l.table[r.idx].0&&&x.hu==*value){bail!("Egyező és nem egyező kulcs közös LocRes indexen; biztonsági leállás")}
    }}
    let mut output=blob[..l.pool_pos].to_vec();output.extend_from_slice(&(l.table.len() as i32).to_le_bytes());
    for (i,(en,refs)) in l.table.iter().enumerate(){encode(replacement.get(&i).map(|v|v.as_str()).unwrap_or(en),&mut output);output.extend_from_slice(&refs.to_le_bytes());}
    let checked=parse(&output)?;if checked.rows!=l.rows||checked.table.len()!=l.table.len(){bail!("LocRes visszaolvasás sikertelen")}
    for(i,(en,refc))in l.table.iter().enumerate(){if checked.table[i].0!=replacement.get(&i).map(|v|v.as_str()).unwrap_or(en)||checked.table[i].1!=*refc{bail!("LocRes tartalom eltérés")}}
    Ok((output,matched,l.rows.len()))
}
fn get_locres(pak:&Path)->Result<Vec<u8>>{
    f::reject_links(pak)?;let mut reader=BufReader::new(fs::File::open(pak)?);let p=repak::PakBuilder::new().reader(&mut reader)?;
    let full=format!("../../../{ENTRY}");let mount=p.mount_point();let rel=full.strip_prefix(mount).context("Eltérő Main Sequence PAK mount point")?;
    let b=p.get(rel,&mut reader)?;if b.len()>7_000_000{bail!("Túl nagy Main Sequence LocRes")};Ok(b)
}
fn pack_locres(bytes:&[u8])->Result<Vec<u8>>{
    let cursor=Cursor::new(Vec::new());
    let mut p=repak::PakBuilder::new().writer(cursor,repak::Version::V11,"../../../".into(),Some(0));
    p.write_file(ENTRY,false,bytes)?;
    let out=p.write_index()?.into_inner();
    let mut check=Cursor::new(&out);let pak=repak::PakBuilder::new().reader(&mut check)?;
    if pak.get(ENTRY,&mut check)?!=bytes{bail!("A PAK szöveg-visszaolvasás nem egyezik")}
    Ok(out)
}
fn game_paks(g:&Path)->Result<PathBuf>{
    for rel in ["Windows/MainSequence/Content/Paks","MainSequence/Content/Paks","WindowsNoEditor/MainSequence/Content/Paks"]{
        let p=g.join(rel);f::reject_links(&p)?;
        if f::checked_path(&p,Path::new("pakchunk0-Windows.pak"))?.is_file()&&f::checked_path(&p,Path::new("pakchunk0-Windows.utoc"))?.is_file(){return Ok(p)}
    }bail!("Nem érvényes Main Sequence Demo játék")
}
fn no_running()->Result<()>{
    #[cfg(windows)] {
        let o=std::process::Command::new("tasklist").args(["/FI","IMAGENAME eq MainSequence-Win64-Shipping.exe","/NH"]).output()?;
        if !o.status.success(){bail!("A játék futási állapota nem ellenőrizhető")}
        if String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("mainsequence-win64-shipping"){bail!("A játék fut; zárd be.")}
    }
    #[cfg(unix)]{
        for e in fs::read_dir("/proc")?{let e=e?;let name=e.file_name();let n=name.to_string_lossy();if !n.bytes().all(|c|c.is_ascii_digit())||n==std::process::id().to_string(){continue}
            if let Ok(b)=fs::read(e.path().join("cmdline")){if String::from_utf8_lossy(&b).to_ascii_lowercase().contains("mainsequence-win64-shipping"){bail!("A játék fut; zárd be.")}}
        }
    }
    Ok(())
}
fn state_file(g:&Path)->Result<PathBuf>{let root=f::user_state_base()?.join(if cfg!(windows){"GamesTech/HUHub/MainSequenceDemo"}else{"gamestech/mainsequence-demo"});Ok(root.join(format!("state_{}.json",&f::sha_bytes(f::path_string(g)?.as_bytes())[..20])))}
fn matches(p:&Path,h:Option<&str>)->Result<bool>{Ok(p.is_file()&&h.is_some_and(|v|v.len()==64)&&f::sha_file(p)?==h.unwrap())}
fn old_legacy_sha(state:&serde_json::Value)->Option<&str>{state["legacy_mod_sha256"].as_str().or_else(||{let s=state["installed_pak"].as_str()?;if s.replace('\\',"/").rsplit('/').next()==Some(LEGACY){state["mod_sha256"].as_str()}else{None}})}
fn guards(p:&Path,s:&serde_json::Value)->Result<()>{
    for (n,h) in [(MOD,s["mod_sha256"].as_str()),(LEGACY,old_legacy_sha(s))]{let t=f::checked_path(p,Path::new(n))?;if t.exists()&&!matches(&t,h)?{bail!("Idegen Main Sequence PAK: {n}")}}
    if let Some(m)=s["sidecar_sha256"].as_object(){for(n,h)in m{if !SIDES.contains(&n.as_str())||!matches(&f::checked_path(p,Path::new(n))?,h.as_str())?{bail!("Hiányzó vagy idegen Main Sequence IoStore: {n}")}}}
    for n in SIDES{let t=f::checked_path(p,Path::new(n))?;if t.exists()&&!matches(&t,s["sidecar_sha256"][n].as_str())?{bail!("Idegen Main Sequence IoStore: {n}")}}
    Ok(())
}
fn verify(g:&Path,p:&Path,s:&serde_json::Value)->Result<()>{
    guards(p,s)?;let m=p.join(MOD);if !matches(&m,s["mod_sha256"].as_str())?{bail!("Nincs igazolt Main Sequence magyarítás")}
    let orig=get_locres(&p.join("pakchunk0-Windows.pak"))?;
    if s["base_game_locres_sha256"].as_str()!=Some(f::sha_bytes(&orig).as_str()){bail!("A játékfrissítés megváltoztatta a lokalizációt.")}
    let loc=get_locres(&m)?;if s["hu_game_locres_sha256"].as_str()!=Some(f::sha_bytes(&loc).as_str()){bail!("Eltérő magyar LocRes a telepített PAK-ban")}
    let parsed=parse(&loc)?;for text in ["Új játék","Beállítások","Visszajelzés küldése"]{if !parsed.table.iter().any(|(s,_)|s==text){bail!("Hiányzó főmenü-felirat: {text}")}}
    println!("[OK] Main Sequence PAK és magyar LocRes ellenőrizve. Játékbeli betöltés külön igazolandó: {}",g.display());Ok(())
}
fn operate(action:&str,g:&Path,c:&Path,sp:&Path)->Result<()>{
    let p=game_paks(g)?;let txn=sp.with_extension("native-transaction");let _lock=f::state_lock(&txn)?;
    let mut targets=[MOD,LEGACY,SIDES[0],SIDES[1]].iter().map(|n|f::checked_path(&p,Path::new(n))).collect::<Result<Vec<_>>>()?;targets.push(sp.to_owned());f::recover(&txn,&targets)?;
    let s:serde_json::Value=if sp.exists(){serde_json::from_slice(&fs::read(sp)?)?}else{serde_json::Value::Null};guards(&p,&s)?;
    match action{
        "install"=>{
            no_running()?;let catalog=catalog(c)?;let source=get_locres(&p.join("pakchunk0-Windows.pak"))?;
            let(compiled,matched,total)=merge(&source,&catalog.records,600,500)?;
            let patch=pack_locres(&compiled)?;if patch.len()<1000{bail!("Túl kicsi Main Sequence PAK")}
            let side_src=["global.utoc","global.ucas"].iter().map(|x|f::checked_path(&p,Path::new(x))).collect::<Result<Vec<_>>>()?;
            let side_ok=side_src.iter().all(|x|fs::metadata(x).is_ok_and(|m|m.is_file()&&m.len()>0&&m.len()<=64*1024*1024));
            if !side_ok&&s["sidecar_sha256"].as_object().is_some_and(|x|!x.is_empty()){bail!("Korábbi IoStore kiegészítő létezik, de a forrás pár hiányos")}
            let sides=if side_ok{vec![Some(fs::read(&side_src[0])?),Some(fs::read(&side_src[1])?)]}else{vec![None,None]};
            let hashes=SIDES.iter().zip(&sides).filter_map(|(n,b)|b.as_ref().map(|b|(*n,f::sha_bytes(b)))).collect::<BTreeMap<_,_>>();
            let state=serde_json::json!({"game_path":f::path_string(g)?,"appid":"3640620","installed_pak":f::path_string(&p.join(MOD))?,"mod_sha256":f::sha_bytes(&patch),"base_game_locres_sha256":f::sha_bytes(&source),"hu_game_locres_sha256":f::sha_bytes(&compiled),"source_buildid":"26097974","patch_build":"R15.3","matched":matched,"total":total,"unknown":total-matched,"install_method":"Unreal _P override + optional IoStore companion","sidecar_sha256":hashes,"iostore_compat":if side_ok{"global sidecar copy (experimental)"}else{"PAK-only"},"game_runtime_verified":false});
            // Test the required menu strings before any game mutation.
            let parsed=parse(&compiled)?;for t in ["Új játék","Beállítások","Visszajelzés küldése"]{if !parsed.table.iter().any(|(s,_)|s==t){bail!("Hiányzó ellenőrző főmenü-felirat: {t}")}}
            let mut values=vec![Some(patch),None];values.extend(sides);values.push(Some(serde_json::to_vec_pretty(&state)?));
            f::transact(&txn,&targets,&values)?;verify(g,&p,&state)?;
            println!("[OK] Fordítás telepítve: {matched}/{total}. A játékbeli betöltés még külön ellenőrzendő.");Ok(())
        }
        "diagnostics"=>verify(g,&p,&s),
        "restore"=>{no_running()?;f::transact(&txn,&targets,&[None,None,None,None,None])?;println!("[OK] Saját Main Sequence magyarítás eltávolítva. Eredeti PAK/UTOC/UCAS változatlan.");Ok(())}
        _=>bail!("Ismeretlen Main Sequence művelet")
    }
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;operate(action,&g,&c,&state_file(&g)?)
}
#[cfg(test)]mod tests{
    use super::*;
    fn blob()->Vec<u8>{
        let mut b=MAGIC.to_vec();b.push(3);b.extend_from_slice(&0i64.to_le_bytes());b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());b.extend_from_slice(&0u32.to_le_bytes());encode("ns",&mut b);
        b.extend_from_slice(&1u32.to_le_bytes());b.extend_from_slice(&0u32.to_le_bytes());encode("key",&mut b);b.extend_from_slice(&42u32.to_le_bytes());b.extend_from_slice(&0i32.to_le_bytes());
        let pool=b.len() as i64;b[17..25].copy_from_slice(&pool.to_le_bytes());b.extend_from_slice(&1i32.to_le_bytes());encode("English",&mut b);b.extend_from_slice(&1i32.to_le_bytes());b
    }
    #[test]fn locres_and_real_pak_roundtrip(){let original=blob();let c=vec![Record{namespace:"ns".into(),key:"key".into(),source_hash:42,en:"English".into(),hu:"Árvíztűrő".into()}];let(hu,m,t)=merge(&original,&c,1,1).unwrap();assert_eq!((m,t),(1,1));assert_eq!(parse(&hu).unwrap().table[0].0,"Árvíztűrő");let p=pack_locres(&hu).unwrap();let temp=tempfile::tempdir().unwrap();let path=temp.path().join(MOD);fs::write(&path,p).unwrap();assert_eq!(get_locres(&path).unwrap(),hu);}
    #[test]fn exact_bundled_locres_native_pak(){
        let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_MAINSEQ")else{return};let c=PathBuf::from(c);let ca=catalog(&c).unwrap();assert_eq!(ca.records.len(),1439);let b=fs::read(c.join("MainSequence_Game_en_HU.locres")).unwrap();assert_eq!(f::sha_bytes(&b),"5cf359a1700c8da6d19dbd66844eab5acd65f94c4772748b5cb085cf1c9dd642");
        let p=parse(&b).unwrap();assert_eq!(p.rows.len(),1439);let packed=pack_locres(&b).unwrap();let temp=tempfile::tempdir().unwrap();let path=temp.path().join(MOD);fs::write(&path,packed).unwrap();assert_eq!(get_locres(&path).unwrap(),b);
    }
    #[test]fn wrong_source_forbidden(){let mut b=blob();let c=vec![Record{namespace:"ns".into(),key:"key".into(),source_hash:43,en:"English".into(),hu:"Más".into()}];assert!(merge(&b,&c,1,1).is_err());b.truncate(10);assert!(parse(&b).is_err());}
}
