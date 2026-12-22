//! Native Planet Crafter exact TextAsset migration with no runtime interpreter.
use anyhow::{bail,Context,Result};
use std::collections::{BTreeMap,BTreeSet};
use std::fs::{self,File};
use std::io::{BufReader,Read,Seek,SeekFrom,Write};
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::{fs_tx as f,file_tx,vdf};
const OLD:&str="772f2703fdc5fef71c7664ef1fb59b7984090bfc6fac9402baee52db52ca2188";
const HU:&str="d5d33694b7696c62fa280849a7f6cfad6b30bb0362fad5638c94f3db298029e1";
const DB:&str="2678cd10a2c4dc14272f4fb571688f6c379a5b06e4a10db702d49c025274c156";
const NAME:&[u8]=b"LocalizationSpaceCrafter";
struct Reader<'a>{b:&'a[u8],p:usize,be:bool}
impl<'a>Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8]>{let end=self.p.checked_add(n).context("Unity méret túlcsordulás")?;let v=self.b.get(self.p..end).context("Hiányos Unity metadata")?;self.p=end;Ok(v)}
    fn u8(&mut self)->Result<u8>{Ok(self.take(1)?[0])}
    fn u32(&mut self)->Result<u32>{let b=self.take(4)?.try_into()?;Ok(if self.be{u32::from_be_bytes(b)}else{u32::from_le_bytes(b)})}
    fn u64(&mut self)->Result<u64>{let b=self.take(8)?.try_into()?;Ok(if self.be{u64::from_be_bytes(b)}else{u64::from_le_bytes(b)})}
    fn cstr(&mut self)->Result<String>{let n=self.b.get(self.p..).context("Hiányzó Unity név")?.iter().position(|v|*v==0).context("Hiányzó Unity névvég")?;let s=String::from_utf8(self.take(n)?.to_vec())?;self.take(1)?;Ok(s)}
    fn align(&mut self,n:usize)->Result<()>{self.take((n-self.p%n)%n)?;Ok(())}
}
#[derive(Clone)]struct Obj{id:i64,offset:u64,size:u32,slot:usize,class:u32}
struct Parsed{metadata:Vec<u8>,be:bool,offset:u64,len:u64,version:String,target:Obj,objects:Vec<Obj>,script:Vec<u8>,tail:Vec<u8>}
fn patch_num(b:&mut[u8],p:usize,v:&[u8])->Result<()>{b.get_mut(p..p+v.len()).context("Hiányos Unity metadata")?.copy_from_slice(v);Ok(())}
fn number32(n:u32,be:bool)->[u8;4]{if be{n.to_be_bytes()}else{n.to_le_bytes()}}
fn number64(n:u64,be:bool)->[u8;8]{if be{n.to_be_bytes()}else{n.to_le_bytes()}}
fn parse(path:&Path)->Result<Parsed>{
    f::reject_links(path)?;let mut r=BufReader::new(File::open(path)?);let len=fs::metadata(path)?.len();let mut header=[0;48];r.read_exact(&mut header)?;
    if u32::from_be_bytes(header[8..12].try_into()?)!=22{bail!("Nem támogatott Planet Crafter Unity SerializedFile verzió")}
    let be=header[16]!=0;let declared=u64::from_be_bytes(header[24..32].try_into()?);let offset=u64::from_be_bytes(header[32..40].try_into()?);
    if declared!=len||offset<48||offset>len||offset>128*1024*1024{bail!("Érvénytelen Unity fájlméret/metadata offset")}
    let mut metadata=vec![0;offset as usize];r.seek(SeekFrom::Start(0))?;r.read_exact(&mut metadata)?;
    let mut b=Reader{b:&metadata,p:48,be};let version=b.cstr()?;b.u32()?;let tree=b.u8()?!=0;let types=b.u32()?;if types==0||types>=100000{bail!("Érvénytelen Unity típusdarabszám")}
    let mut classes=vec![];for _ in 0..types{let cl=b.u32()?;b.take(3)?;if cl==114{b.take(16)?;}b.take(16)?;
        if tree{let nodes=b.u32()? as usize;let strings=b.u32()? as usize;let size=nodes.checked_mul(32).and_then(|n|n.checked_add(strings)).context("Unity type tree túlcsordulás")?;b.take(size)?;let deps=b.u32()? as usize;if deps>1_000_000{bail!("Unity dependency limit")};b.take(deps*4)?;}classes.push(cl);}
    let n=b.u32()?;if n==0||n>10_000_000{bail!("Érvénytelen Unity objektumszám")}
    let mut objects=vec![];let mut ids=BTreeSet::new();
    for _ in 0..n{b.align(4)?;let slot=b.p;let id=b.u64()?as i64;let rel=b.u64()?;let size=b.u32()?;let typ=b.u32()? as usize;
        let class=*classes.get(typ).context("Érvénytelen Unity object type")?;if !ids.insert(id)||offset.checked_add(rel).and_then(|v|v.checked_add(size as u64)).is_none_or(|v|v>len){bail!("Érvénytelen Unity object tartomány")}
        objects.push(Obj{id,offset:rel,size,slot,class});}
    let mut hits=vec![];
    for o in objects.iter().filter(|o|o.class==49){if o.size<8||o.size>64*1024*1024{continue};r.seek(SeekFrom::Start(offset+o.offset))?;let mut first=[0;4];r.read_exact(&mut first)?;let n=if be{u32::from_be_bytes(first)}else{u32::from_le_bytes(first)};if n as usize!=NAME.len(){continue}
        let mut name=vec![0;n as usize];r.read_exact(&mut name)?;if name!=NAME{continue}let mut raw=vec![0;o.size as usize];r.seek(SeekFrom::Start(offset+o.offset))?;r.read_exact(&mut raw)?;
        let mut br=Reader{b:&raw,p:0,be};let n=br.u32()? as usize;br.take(n)?;br.align(4)?;let n=br.u32()? as usize;let script=br.take(n)?.to_vec();br.align(4)?;let tail=raw[br.p..].to_vec();hits.push((o.clone(),script,tail));
    }
    if hits.len()!=1{bail!("Nem egyedi Planet Crafter LocalizationSpaceCrafter TextAsset")};let(target,script,tail)=hits.pop().unwrap();
    let mut sorted=objects.iter().map(|o|(o.offset,o.offset+o.size as u64)).filter(|(s,e)|s!=e).collect::<Vec<_>>();sorted.sort();if sorted.windows(2).any(|x|x[0].1>x[1].0){bail!("Átfedő Unity objektumok")}
    Ok(Parsed{metadata,be,offset,len,version,target,objects,script,tail})
}
fn rows(script:&[u8])->Result<(csv::StringRecord,Vec<csv::StringRecord>,usize)>{
    let s=script.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(script);let mut r=csv::ReaderBuilder::new().delimiter(b'*').flexible(false).from_reader(s);let header=r.headers()?.clone();let en=header.iter().position(|v|v.trim().eq_ignore_ascii_case("english")).context("Hiányzó English oszlop")?;
    let rows=r.records().collect::<std::result::Result<Vec<_>,_>>()?;Ok((header,rows,en))
}
fn reference(c:&Path)->Result<Vec<u8>>{
    let db=f::checked_path(c,Path::new("data/translation_db.json"))?;if f::sha_file(&db)?!=DB{bail!("Planet Crafter fordítási adatbázis SHA-256 eltérés")}
    let p=f::checked_path(c,Path::new("data/LocalizationSpaceCrafter_HU_v2.210_REFERENCE.txt"))?;let b=fs::read(p)?;if f::sha_bytes(&b)!=HU{bail!("Planet Crafter magyar szöveg SHA-256 eltérés")};Ok(b)
}
fn verify_rows(old:&[u8],hu:&[u8])->Result<usize>{
    let(h,a,en)=rows(old)?;let(h2,b,en2)=rows(hu)?;
    if h!=h2||en!=en2||a.len()!=b.len(){bail!("Planet Crafter CSV szerkezeti eltérés")}
    let braces=regex::Regex::new(r"\{[^{}]+\}")?;let bold=regex::Regex::new(r"(?i)</?b>")?;
    let tokens=|s:&str|{let mut v=braces.find_iter(s).map(|x|x.as_str().to_owned()).chain(bold.find_iter(s).map(|x|x.as_str().to_lowercase())).collect::<Vec<_>>();v.sort();v};
    let mut count=0;let mut lang=false;
    for(a,b)in a.iter().zip(&b){for i in 0..h.len(){if i!=en&&a[i]!=b[i]{bail!("Idegen nyelvi Planet Crafter oszlop módosult")}}if tokens(&a[en])!=tokens(&b[en]){bail!("Planet Crafter helyőrző eltérés")};if a[en]!=b[en]{count+=1}if a.get(0)==Some("LANGUAGE"){lang=&b[en]=="Magyar"}}
    if !lang{bail!("Planet Crafter LANGUAGE nem Magyar")};Ok(count)
}
fn copy_count(r:&mut impl Read,w:&mut impl Write,mut len:u64)->Result<()>{let mut b=[0;256*1024];while len>0{if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")};let n=len.min(b.len()as u64)as usize;r.read_exact(&mut b[..n])?;w.write_all(&b[..n])?;len-=n as u64;}Ok(())}
fn rebuild(src:&Path,out:&Path,p:&Parsed,new:&[u8])->Result<()>{
    let mut raw=number32(NAME.len()as u32,p.be).to_vec();raw.extend_from_slice(NAME);raw.resize((raw.len()+3)/4*4,0);raw.extend_from_slice(&number32(new.len().try_into()?,p.be));raw.extend_from_slice(new);raw.resize((raw.len()+3)/4*4,0);raw.extend_from_slice(&p.tail);
    let span=p.objects.iter().filter(|o|o.offset>p.target.offset).map(|o|o.offset-p.target.offset).min().unwrap_or(p.len-p.offset-p.target.offset);
    if span<p.target.size as u64{bail!("Átfedő Planet Crafter célobjektum")}
    // Preserve all bytes outside the target object, including nonzero inter-object padding.
    let gap=span-p.target.size as u64;let growth=raw.len() as i64-p.target.size as i64;
    let align=(8-growth.rem_euclid(8)).rem_euclid(8) as u64;
    let new_span=(raw.len()as u64).checked_add(gap).and_then(|v|v.checked_add(align)).context("Unity span túlcsordulás")?;
    let delta=i64::try_from(new_span)?.checked_sub(i64::try_from(span)?).context("Unity delta túlcsordulás")?;let mut meta=p.metadata.clone();
    patch_num(&mut meta,p.target.slot+16,&number32(raw.len().try_into()?,p.be))?;
    for o in &p.objects{if o.offset>p.target.offset{let v=o.offset.checked_add_signed(delta).context("Unity object offset túlcsordulás")?;patch_num(&mut meta,o.slot+8,&number64(v,p.be))?}}
    let len=p.len.checked_add_signed(delta).context("Unity file size túlcsordulás")?;patch_num(&mut meta,24,&len.to_be_bytes())?;
    let mut r=BufReader::new(File::open(src)?);let mut w=fs::OpenOptions::new().create_new(true).write(true).open(out)?;
    w.write_all(&meta)?;r.seek(SeekFrom::Start(p.offset))?;copy_count(&mut r,&mut w,p.target.offset)?;w.write_all(&raw)?;w.write_all(&vec![0;align as usize])?;
    let after_object=p.offset+p.target.offset+p.target.size as u64;r.seek(SeekFrom::Start(after_object))?;copy_count(&mut r,&mut w,p.len-after_object)?;w.sync_all()?;drop(w);
    let q=parse(out)?;if q.script!=new||q.target.id!=p.target.id||q.objects.len()!=p.objects.len()||q.tail!=p.tail{bail!("Planet Crafter natív TextAsset visszaolvasás sikertelen")};Ok(())
}
pub fn locate(game:PathBuf)->Result<PathBuf>{
    let p=if game.is_file(){game}else if game.file_name().is_some_and(|x|x=="Planet Crafter_Data"){game.join("resources.assets")}else{game.join("Planet Crafter_Data/resources.assets")};
    f::reject_links(&p)?;if !p.is_file(){bail!("Hiányzó Planet Crafter resources.assets")};Ok(fs::canonicalize(p)?)
}
pub fn detect()->Result<PathBuf>{
    let home=PathBuf::from(std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}).context("Hiányzó felhasználói könyvtár")?);
    let mut roots=vec![home.join(".steam/steam"),home.join(".steam/root"),home.join(".local/share/Steam"),home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")];
    #[cfg(windows)] {for key in ["ProgramFiles(x86)","ProgramFiles","LOCALAPPDATA"]{if let Some(v)=std::env::var_os(key){roots.push(PathBuf::from(v).join("Steam"))}}}
    let re=regex::Regex::new(r#"\"path\"\s+\"([^\"\r\n]+)\""#)?;
    for r in roots.clone(){if let Ok(t)=fs::read_to_string(r.join("steamapps/libraryfolders.vdf")){for cap in re.captures_iter(&t){let p=PathBuf::from(cap[1].replace("\\\\","\\"));if !roots.contains(&p){roots.push(p)}}}}
    let mut found=BTreeSet::new();
    for root in roots{let sp=root.join("steamapps");let mf=sp.join("appmanifest_1284190.acf");if let Ok(a)=vdf::appstate(&mf){if a.text("appid")?!=Some("1284190"){continue}if let Some(n)=a.text("installdir")?{if Path::new(n).components().count()!=1||n==".."||n=="."{continue}if let Ok(p)=locate(sp.join("common").join(n)){found.insert(p);}}}}
    if found.len()!=1{bail!("Nem található egyértelmű Planet Crafter Steam telepítés; tallózd be a játékot.")}
    Ok(found.into_iter().next().unwrap())
}
fn running()->Result<()>{
    #[cfg(windows)] {let o=std::process::Command::new("tasklist.exe").args(["/FI","IMAGENAME eq Planet Crafter.exe","/NH"]).output()?;if !o.status.success(){bail!("Nem ellenőrizhető a játék futása")};if String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("planet crafter.exe"){bail!("A Planet Crafter fut; zárd be.")}}
    #[cfg(unix)] {for e in fs::read_dir("/proc")?{let e=e?;let n=e.file_name();let n=n.to_string_lossy();if !n.bytes().all(|c|c.is_ascii_digit())||n==std::process::id().to_string(){continue}if let Ok(v)=fs::read(e.path().join("cmdline")){if String::from_utf8_lossy(&v).to_ascii_lowercase().contains("planet crafter.exe"){bail!("A Planet Crafter fut; zárd be.")}}}}
    Ok(())
}
fn operate(action:&str,a:&Path,c:&Path,st:&Path,check:bool)->Result<()>{
    let _lock=f::state_lock(st)?;let state=st.join("last_install.json");let targets=[a.to_owned(),state.clone()];file_tx::recover(st,&targets)?;
    let p=parse(a)?;let hash=f::sha_bytes(&p.script);
    if action=="diagnostics"{let(h,rows,en)=rows(&p.script)?;let language=rows.iter().find(|r|&r[0]=="LANGUAGE").map(|r|&r[en]).unwrap_or("");println!("{}",serde_json::to_string_pretty(&serde_json::json!({"asset_path":f::path_string(a)?,"asset_sha256":f::sha_file(a)?,"unity_version":p.version,"serialized_version":22,"textasset_sha256":hash,"textasset_path_id":p.target.id,"rows":rows.len()+1,"columns":h.len(),"language_value":language}))?);return Ok(())}
    if check{running()?;}
    if action=="restore"{
        if hash==OLD{println!("[OK] Eredeti Planet Crafter már jelen van.");return Ok(())}if hash!=HU{bail!("Ismeretlen Planet Crafter lokalizáció; visszaállítás tiltva")}
        let info:serde_json::Value=serde_json::from_slice(&fs::read(&state)?)?;if info["asset_path"].as_str()!=Some(f::path_string(a)?.as_str())||info["after_sha256"].as_str()!=Some(f::sha_file(a)?.as_str()){bail!("Planet Crafter külső módosítás / eltérő mentés; megőrizzük.")}
        let backup=PathBuf::from(info["backup"].as_str().context("Hiányzó Planet Crafter mentés")?);f::reject_links(&backup)?;
        if !backup.starts_with(st.join("backups"))||f::sha_bytes(&parse(&backup)?.script)!=OLD||info["before_sha256"].as_str()!=Some(f::sha_file(&backup)?.as_str()){bail!("Sérült Planet Crafter eredeti mentés")}
        file_tx::transact(st,&targets,&[Some(backup),None])?;println!("[OK] Planet Crafter eredeti állapot visszaállítva.");return Ok(())
    }
    if action!="install"&&action!="dry-run"{bail!("Ismeretlen Planet Crafter művelet")}
    if hash==HU{println!("[OK] Fordítás telepítve, már jelen van.");return Ok(())}
    if hash!=OLD{bail!("Ismeretlen Planet Crafter lokalizáció; játékfájl változatlan.")}
    let new=reference(c)?;let changed=verify_rows(&p.script,&new)?;
    let temp=tempfile::tempdir_in(st)?;let next=temp.path().join("resources.assets");rebuild(a,&next,&p,&new)?;if action=="dry-run"{println!("[OK] DRY RUN: {changed} eltérő magyar szöveg; játékfájl változatlan.");return Ok(())}
    if check{running()?}
    let before=f::sha_file(a)?;let after=f::sha_file(&next)?;let backup_root=st.join("backups");fs::create_dir_all(&backup_root)?;let d=tempfile::Builder::new().prefix("native-").tempdir_in(backup_root)?.keep();let backup=d.join("resources.assets");f::copy_atomic_verified(a,&backup,&before,true)?;
    f::atomic_write(&d.join("backup.json"),&serde_json::to_vec_pretty(&serde_json::json!({"asset_path":f::path_string(a)?,"sha256":before,"bytes":p.len}))?)?;
    let info=temp.path().join("install.json");f::atomic_write(&info,&serde_json::to_vec_pretty(&serde_json::json!({"asset_path":f::path_string(a)?,"before_sha256":before,"after_sha256":after,"backup":f::path_string(&backup)?,"translation_stats":{"output_script_sha256":HU,"changed":changed}}))?)?;
    file_tx::transact(st,&targets,&[Some(next),Some(info)])?;println!("[OK] Fordítás telepítve: Planet Crafter, {changed} eltérő magyar szöveg.");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let a=locate(game)?;let c=fs::canonicalize(component)?;let home=PathBuf::from(std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}).context("Hiányzó home")?);let st=home.join(".local/state/GamesTech/PlanetCrafterHU-27444506");operate(action,&a,&c,&st,true)
}
#[cfg(test)]mod tests{use super::*;#[test]fn serialized_textasset_nonlanguage_bytes_preserved(){
    let t=tempfile::tempdir().unwrap();let src=t.path().join("resources.assets");let out=t.path().join("new.assets");
    let mut a=number32(NAME.len()as u32,false).to_vec();a.extend_from_slice(NAME);a.resize((a.len()+3)/4*4,0);a.extend_from_slice(&number32(3,false));a.extend_from_slice(b"old");a.resize((a.len()+3)/4*4,0);a.extend_from_slice(b"TAIL");
    let gap=b"NONZERO!";let offset2=(a.len()+gap.len()) as u64;let other=b"untouched-data";let trailer=b"UNPARSED-TRAILER";
    let offset=256u64;let len=offset+offset2+other.len()as u64+trailer.len()as u64;
    let mut m=vec![0u8;48];m[8..12].copy_from_slice(&22u32.to_be_bytes());m[24..32].copy_from_slice(&len.to_be_bytes());m[32..40].copy_from_slice(&offset.to_be_bytes());
    m.extend_from_slice(b"2022.3.0f1\0");m.extend_from_slice(&0u32.to_le_bytes());m.push(0);m.extend_from_slice(&2u32.to_le_bytes());for cl in [49u32,1u32]{m.extend_from_slice(&cl.to_le_bytes());m.extend_from_slice(&[0;19]);}m.extend_from_slice(&2u32.to_le_bytes());
    for (id,rel,size,typ) in [(1u64,0u64,a.len()as u32,0u32),(2u64,offset2,other.len()as u32,1u32)]{m.resize((m.len()+3)/4*4,0);m.extend_from_slice(&id.to_le_bytes());m.extend_from_slice(&rel.to_le_bytes());m.extend_from_slice(&size.to_le_bytes());m.extend_from_slice(&typ.to_le_bytes());}
    m.resize(offset as usize,0);m.extend_from_slice(&a);m.extend_from_slice(gap);m.extend_from_slice(other);m.extend_from_slice(trailer);fs::write(&src,&m).unwrap();
    let p=parse(&src).unwrap();assert_eq!(p.script,b"old");rebuild(&src,&out,&p,"Árvíztűrő tükörfúrógép".as_bytes()).unwrap();
    let q=parse(&out).unwrap();assert_eq!(q.script,"Árvíztűrő tükörfúrógép".as_bytes());assert_eq!(q.tail,b"TAIL");let bytes=fs::read(out).unwrap();let at=(q.offset+q.objects.iter().find(|o|o.id==2).unwrap().offset)as usize;assert_eq!(&bytes[at-gap.len()..at],gap);assert_eq!(&bytes[at..at+other.len()],other);assert_eq!(&bytes[at+other.len()..],trailer);
}#[test]fn exact_bundled_reference(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_PLANET")else{return};let b=reference(&PathBuf::from(c)).unwrap();let(_,r,e)=rows(&b).unwrap();assert_eq!(r.iter().find(|x|&x[0]=="LANGUAGE").unwrap().get(e),Some("Magyar"));assert_eq!(f::sha_bytes(&b),HU);}}
