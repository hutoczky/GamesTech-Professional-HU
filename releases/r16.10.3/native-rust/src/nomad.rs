//! Exact known Unity 6000.0.73f1 serialized type-tree layout; refuses any other source.
use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::fs_tx as f;
const BUNDLE:&str="localization-string-tables-english(en)_assets_all.bundle";
const BUNDLE_SHA:&str="a4f8de1e7de367be2796ebb61f4ac30526540494ff0ee8a3fb6696ec2e0b4411";
const CAT_SHA:&str="d20dcc78d41ea44859c3ac02c764c53f61deb413118c022dc9e8e0ccc0685027";
const CAT_HASH_SHA:&str="d1edf6b10c78b42933f8e30cc639d92be079790d5764471018ee9e627660895a";
const TRANS_SHA:&str="ab1f3936344f004fadc94cecde4d023048e339ba66ecbcfd68a473cab6b7a361";
const MANIFEST_SHA:&str="e7ffbe40405c367b3fb2ffffcbfdfb68f8a279397c9c307c4d5aa87ce974451d";
const CRC:u32=0x65678a9f;
const ORIGINAL_SIZE:usize=28792;
const RECORDS:usize=1307;const TABLES:usize=31;
#[derive(Clone,Deserialize)]struct Record{table:String,object_path_id:String,id:String,english:String,hungarian:String}
type Groups=BTreeMap<i64,BTreeMap<i64,Record>>;
fn exact(c:&Path,n:&str,hash:&str)->Result<Vec<u8>>{let p=f::checked_path(c,Path::new(n))?;let b=fs::read(p)?;if f::sha_bytes(&b)!=hash{bail!("Nomad forrás SHA-256 eltérés: {n}")};Ok(b)}
fn groups(c:&Path)->Result<Groups>{
    exact(c,"manifest.json",MANIFEST_SHA)?;
    let records:Vec<Record>=serde_json::from_slice(&exact(c,"translations_by_id.json",TRANS_SHA)?)?;
    if records.len()!=RECORDS{bail!("Nomad fordítási darabszám eltérés")}
    let re=regex::Regex::new(r"\{[^{}]*\}")?;let mut tables=BTreeSet::new();let mut result=Groups::new();
    for r in records{let mut en=re.find_iter(&r.english).map(|m|m.as_str()).collect::<Vec<_>>();let mut hu=re.find_iter(&r.hungarian).map(|m|m.as_str()).collect::<Vec<_>>();en.sort();hu.sort();if en!=hu||r.hungarian.trim().is_empty(){bail!("Eltérő Nomad helyőrző vagy üres fordítás")}
        tables.insert(r.table.clone());let p=r.object_path_id.parse::<i64>()?;let i=r.id.parse::<i64>()?;if result.entry(p).or_default().insert(i,r).is_some(){bail!("Ismételt Nomad kulcs")}
    }
    if result.len()!=TABLES||tables.len()!=TABLES{bail!("Nomad táblaszám eltérés")};Ok(result)
}
fn slice(b:&[u8],p:usize,n:usize)->Result<&[u8]>{b.get(p..p.checked_add(n).context("Unity méret túlcsordulás")?).context("Hiányos Unity bináris adat")}
fn le32(b:&[u8],p:usize)->Result<u32>{Ok(u32::from_le_bytes(slice(b,p,4)?.try_into()?))}
fn le64(b:&[u8],p:usize)->Result<u64>{Ok(u64::from_le_bytes(slice(b,p,8)?.try_into()?))}
fn be32(b:&[u8],p:usize)->Result<u32>{Ok(u32::from_be_bytes(slice(b,p,4)?.try_into()?))}
fn be64(b:&[u8],p:usize)->Result<u64>{Ok(u64::from_be_bytes(slice(b,p,8)?.try_into()?))}
fn align(p:usize,n:usize)->usize{(p+n-1)/n*n}
fn patch_le32(b:&mut[u8],p:usize,n:u32)->Result<()>{b.get_mut(p..p+4).context("Hiányos Unity patch mező")?.copy_from_slice(&n.to_le_bytes());Ok(())}
fn patch_le64(b:&mut[u8],p:usize,n:u64)->Result<()>{b.get_mut(p..p+8).context("Hiányos Unity patch mező")?.copy_from_slice(&n.to_le_bytes());Ok(())}
fn cstr(b:&[u8],p:&mut usize)->Result<Vec<u8>>{let n=b.get(*p..).context("Hiányzó Unity szöveg")?.iter().position(|v|*v==0).context("Hiányzó Unity szövegvég")?;let s=slice(b,*p,n)?.to_vec();*p+=n+1;Ok(s)}
fn unity_string(b:&[u8],p:&mut usize)->Result<String>{let n=le32(b,*p)? as usize;*p+=4;if n>2*1024*1024{bail!("Túl nagy Unity szöveg")};let s=String::from_utf8(slice(b,*p,n)?.to_vec())?;let end=align(*p+n,4);if slice(b,*p+n,end-*p-n)?.iter().any(|v|*v!=0){bail!("Nem nulla Unity igazítás")};*p=end;Ok(s)}
fn write_string(b:&mut Vec<u8>,s:&str){b.extend_from_slice(&(s.len()as u32).to_le_bytes());b.extend_from_slice(s.as_bytes());b.resize(align(b.len(),4),0)}
struct UnityBundle{raw:Vec<u8>,node_name:Vec<u8>}
fn decode(data:&[u8],expected:usize,mode:u32)->Result<Vec<u8>>{
    if expected>512*1024*1024{bail!("UnityFS kibontási limit")}
    let b=match mode{0=>data.to_vec(),2|3=>lz4_flex::block::decompress(data,expected).context("Unity LZ4 kibontás sikertelen")?,_=>bail!("Nem támogatott UnityFS tömörítés")};
    if b.len()!=expected{bail!("UnityFS blokkméret eltérés")}Ok(b)
}
fn unpack(b:&[u8])->Result<UnityBundle>{
    if slice(b,0,8)?!=b"UnityFS\0"||be32(b,8)?!=8{bail!("Nem támogatott UnityFS verzió")};
    let mut p=12;if cstr(b,&mut p)?!=b"5.x.x"||cstr(b,&mut p)?!=b"6000.0.73f1"{bail!("Nem támogatott Unity engine verzió")}
    let total=be64(b,p)? as usize;let ci=be32(b,p+8)? as usize;let ui=be32(b,p+12)? as usize;let flags=be32(b,p+16)?;p+=20;
    // The pinned exact original is a single node/single LZ4 block, header 16-aligned.
    if total!=b.len()||ui>1024*1024||flags&!0x3f!=0x240{bail!("Nem várt UnityFS fejléc")}
    let info_pos=align(p,16);let info=decode(slice(b,info_pos,ci)?,ui,flags&63)?;
    if slice(&info,0,16)?.iter().any(|v|*v!=0)||be32(&info,16)?!=1{bail!("Eltérő UnityFS blokkstruktúra")}
    let rawlen=be32(&info,20)? as usize;let clen=be32(&info,24)? as usize;
    let mode=u16::from_be_bytes(slice(&info,28,2)?.try_into()?) as u32;
    if be32(&info,30)?!=1||be64(&info,34)?!=0||be64(&info,42)?!=rawlen as u64||be32(&info,50)?!=4{bail!("Eltérő UnityFS node")}
    let mut np=54;let node_name=cstr(&info,&mut np)?;if np!=info.len()||node_name!=b"CAB-8029e240d59480a28abd9cbe703140e8"{bail!("Eltérő UnityFS node név")}
    let data_pos=align(info_pos+ci,16);
    if data_pos+clen!=b.len(){bail!("Eltérő UnityFS adatméret")}
    Ok(UnityBundle{raw:decode(slice(b,data_pos,clen)?,rawlen,mode&63)?,node_name})
}
fn pack(raw:&[u8],name:&[u8])->Result<Vec<u8>>{
    let packed=lz4_flex::block::compress(raw);let mut info=vec![0;16];
    info.extend_from_slice(&1u32.to_be_bytes());info.extend_from_slice(&(raw.len() as u32).to_be_bytes());info.extend_from_slice(&(packed.len()as u32).to_be_bytes());info.extend_from_slice(&2u16.to_be_bytes());
    info.extend_from_slice(&1u32.to_be_bytes());info.extend_from_slice(&0u64.to_be_bytes());info.extend_from_slice(&(raw.len()as u64).to_be_bytes());info.extend_from_slice(&4u32.to_be_bytes());info.extend_from_slice(name);info.push(0);
    let compressed_info=lz4_flex::block::compress(&info);
    let mut b=b"UnityFS\0".to_vec();b.extend_from_slice(&8u32.to_be_bytes());b.extend_from_slice(b"5.x.x\0");b.extend_from_slice(b"6000.0.73f1\0");let total_pos=b.len();b.extend_from_slice(&0u64.to_be_bytes());b.extend_from_slice(&(compressed_info.len() as u32).to_be_bytes());b.extend_from_slice(&(info.len() as u32).to_be_bytes());b.extend_from_slice(&0x242u32.to_be_bytes());b.resize(align(b.len(),16),0);b.extend_from_slice(&compressed_info);b.resize(align(b.len(),16),0);b.extend_from_slice(&packed);let len=b.len()as u64;b[total_pos..total_pos+8].copy_from_slice(&len.to_be_bytes());
    let check=unpack(&b)?;if check.raw!=raw{bail!("UnityFS visszaolvasás sikertelen")}Ok(b)
}
struct Object{slot:usize,id:i64,offset:usize,size:usize,typ:i32}
struct Serialized{data_offset:usize,objects:Vec<Object>}
fn serialized(raw:&[u8])->Result<Serialized>{
    if be32(raw,8)?!=22||slice(raw,16,4)?!=[0,0,0,0]||be64(raw,24)?!=raw.len()as u64||be32(raw,20)?!=5529||be64(raw,32)?!=5584{bail!("Nem várt Unity serialized file v22 fejléc")}
    let data_offset=5584usize;let mut p=48;if cstr(raw,&mut p)?!=b"6000.0.73f1"{bail!("Eltérő Unity serialized verzió")};p+=4;if slice(raw,p,1)?!=[1]{bail!("Hiányzó Unity type tree")};p+=1;
    let n=le32(raw,p)?;p+=4;if n!=2{bail!("Eltérő serialized típusok")}
    for expected in [114u32,142u32]{
        let class=le32(raw,p)?;if class!=expected{bail!("Eltérő Unity class ID")};p+=7;if class==114{p+=16}p+=16;
        let nodes=le32(raw,p)? as usize;let strings=le32(raw,p+4)? as usize;p+=8;
        if (class==114&&(nodes!=62||strings!=335))||(class==142&&(nodes!=58||strings!=242)){bail!("Eltérő Unity type tree")}
        p+=nodes*32+strings;let deps=le32(raw,p)? as usize;p+=4+4*deps;
    }
    let count=le32(raw,p)?;p+=4;if count!=32||p!=4576{bail!("Eltérő Unity objektumtábla")}
    let mut objects=vec![];let mut last=0;let mut seen=BTreeSet::new();
    for _ in 0..count{p=align(p,4);let id=le64(raw,p)?as i64;let offset=le64(raw,p+8)? as usize;let size=le32(raw,p+16)? as usize;let typ=le32(raw,p+20)?as i32;
        if !seen.insert(id)||offset!=align(last,16)||data_offset+offset+size>raw.len()||size==0||!matches!(typ,0|1){bail!("Eltérő Unity objektum offset/méret/típus")}
        if slice(raw,data_offset+last,offset-last)?.iter().any(|x|*x!=0){bail!("Ismeretlen Unity padding")}
        objects.push(Object{slot:p,id,offset,size,typ});last=offset+size;p+=24;
    }
    if data_offset+last!=raw.len(){bail!("Ismeretlen Unity objektum utóadat")}
    Ok(Serialized{data_offset,objects})
}
fn row_meta(b:&[u8],p:&mut usize)->Result<()>{let n=le32(b,*p)? as usize;if n>10000{bail!("Túl sok metadata elem")};let len=4+n*8;slice(b,*p,len)?;*p+=len;Ok(())}
fn table(obj:&[u8],recs:&BTreeMap<i64,Record>,verify:bool)->Result<Vec<u8>>{
    let mut p=28;let name=unity_string(obj,&mut p)?;if recs.values().any(|r|r.table!=name){bail!("Nomad táblaazonosító eltérés")};
    if unity_string(obj,&mut p)?!="en"{bail!("Eltérő Nomad locale")};p+=12;row_meta(obj,&mut p)?;
    let count=le32(obj,p)?as usize;p+=4;if count!=recs.len(){bail!("Nomad sor darabszám eltérés")}
    let mut out=slice(obj,0,p)?.to_vec();let mut seen=BTreeSet::new();
    for _ in 0..count{
        let row_start=p;let id=le64(obj,p)?as i64;p+=8;let text=unity_string(obj,&mut p)?;let meta=p;row_meta(obj,&mut p)?;
        let r=recs.get(&id).context("Ismeretlen Nomad sor")?;if !seen.insert(id)||text!=if verify{r.hungarian.as_str()}else{r.english.as_str()}{bail!("Nomad szöveg visszaolvasási eltérés: {name}/{id}")}
        out.extend_from_slice(slice(obj,row_start,8)?);write_string(&mut out,&r.hungarian);out.extend_from_slice(slice(obj,meta,p-meta)?);
    }
    if slice(obj,p,obj.len()-p)?!=[2,0,0,0,0,0,0,0]{bail!("Eltérő Nomad managed reference régió")};
    out.extend_from_slice(&obj[p..]);if verify&&out!=obj{bail!("Nomad magyar tábla byte-visszaolvasás eltérés")};Ok(out)
}
fn patch_serialized(raw:&[u8],groups:&Groups)->Result<Vec<u8>>{
    let s=serialized(raw)?;let mut out=raw[..s.data_offset].to_vec();let mut seen=0;let mut tables=0;
    for o in &s.objects{if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        out.resize(align(out.len()-s.data_offset,16)+s.data_offset,0);let offset=out.len()-s.data_offset;
        let v=slice(raw,s.data_offset+o.offset,o.size)?;
        let data=if let Some(recs)=groups.get(&o.id){if o.typ!=0{bail!("Nomad eltérő objektumosztály")}tables+=1;seen+=recs.len();table(v,recs,false)?}else{if o.id!=1||o.typ!=1{bail!("Ismeretlen Nomad objektum")};v.to_vec()};
        patch_le64(&mut out,o.slot+8,offset as u64)?;patch_le32(&mut out,o.slot+16,data.len()as u32)?;out.extend_from_slice(&data);
    }
    if seen!=RECORDS||tables!=TABLES{bail!("Nomad nem teljes: {seen}/{RECORDS}, {tables}/{TABLES}")}
    let len=out.len()as u64;out[24..32].copy_from_slice(&len.to_be_bytes());
    let verified=serialized(&out)?;for o in &verified.objects{let v=slice(&out,verified.data_offset+o.offset,o.size)?;
        if let Some(recs)=groups.get(&o.id){table(v,recs,true)?;}else{let old=s.objects.iter().find(|x|x.id==o.id).context("Eltérő objektum")?;if v!=slice(raw,s.data_offset+old.offset,old.size)?{bail!("Nem nyelvi Unity objektum módosult")}}
    }Ok(out)
}
fn patch_catalog(b:&[u8],crc:u32,size:u32)->Result<(Vec<u8>,usize)>{
    if b.len()<256||le32(b,0)?!=0x0de38942||le32(b,4)?!=2{bail!("Nem támogatott Addressables katalógus verzió")}
    let needle=b"{UnityEngine.AddressableAssets.Addressables.RuntimePath}\\StandaloneWindows64\\localization-string-tables-english(en)_assets_all.bundle";
    let hits=b.windows(needle.len()).enumerate().filter_map(|(i,x)|(x==needle).then_some(i)).collect::<Vec<_>>();if hits.len()!=1{bail!("Nem egyedi angol bundle hivatkozás")};let off=hits[0]+needle.len();
    if le32(b,off+16)?!=32||!slice(b,off+20,32)?.iter().all(|c|matches!(c,b'0'..=b'9'|b'a'..=b'f'))||le32(b,off+52)?!=off as u32||le32(b,off+56)?!=(off+20)as u32||le32(b,off+60)?!=CRC||le32(b,off+64)?!=ORIGINAL_SIZE as u32{bail!("Eltérő Addressables CRC/méret mező")}
    let mut out=b.to_vec();patch_le32(&mut out,off+60,crc)?;patch_le32(&mut out,off+64,size)?;
    if out==b||out.iter().zip(b).enumerate().any(|(i,(a,b))|a!=b&&!(off+60..off+68).contains(&i)){bail!("Nem célzott katalógus patch")};Ok((out,off+60))
}
struct Prepared{bundle:Vec<u8>,catalog:Vec<u8>,orig:[Vec<u8>;3],new_crc:u32,offset:usize}
fn prepare(c:&Path)->Result<Prepared>{
    let g=groups(c)?;let orig=[exact(c,&format!("original/{BUNDLE}"),BUNDLE_SHA)?,exact(c,"original/catalog.bin",CAT_SHA)?,exact(c,"original/catalog.hash",CAT_HASH_SHA)?];
    let b=unpack(&orig[0])?;if orig[0].len()!=ORIGINAL_SIZE||crc32fast::hash(&b.raw)!=CRC{bail!("Eredeti Unity CRC eltérés")}
    let raw=patch_serialized(&b.raw,&g)?;let new_crc=crc32fast::hash(&raw);if new_crc==CRC{bail!("Unity CRC nem változott")}
    let bundle=pack(&raw,&b.node_name)?;let(catalog,offset)=patch_catalog(&orig[1],new_crc,bundle.len()as u32)?;
    println!("[OK] 1307/1307 szöveg és 31/31 tábla natív visszaolvasása. CRC32 {new_crc:08X}, bundle {} bájt; catalog.hash változatlan.",bundle.len());
    Ok(Prepared{bundle,catalog,orig,new_crc,offset})
}
fn running()->Result<()>{
    #[cfg(windows)] {let o=std::process::Command::new("tasklist").args(["/FI","IMAGENAME eq Nomad Drive.exe","/NH"]).output()?;if !o.status.success(){bail!("Játék futási állapota nem ellenőrizhető")};if String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("nomad drive.exe"){bail!("Nomad Drive fut; zárd be.")}}
    #[cfg(unix)] {for e in fs::read_dir("/proc")?{let e=e?;let n=e.file_name();let n=n.to_string_lossy();if !n.bytes().all(|c|c.is_ascii_digit())||n==std::process::id().to_string(){continue}if let Ok(b)=fs::read(e.path().join("cmdline")){let s=String::from_utf8_lossy(&b).to_ascii_lowercase();if s.contains("nomad drive.exe")&&!s.contains("bash"){bail!("Nomad Drive fut; zárd be.")}}}}
    Ok(())
}
const NAMES:[&str;3]=["bundle","catalog","catalog_hash"];
fn report(g:&Path,p:&Prepared,status:&str)->Result<serde_json::Value>{
    let original=BTreeMap::from([("bundle",BUNDLE_SHA),("catalog",CAT_SHA),("catalog_hash",CAT_HASH_SHA)]);
    let patched=BTreeMap::from([("bundle",f::sha_bytes(&p.bundle)),("catalog",f::sha_bytes(&p.catalog)),("catalog_hash",CAT_HASH_SHA.into())]);
    Ok(serde_json::json!({"game":f::path_string(g)?,"version":"catalog-crc-v3","status":status,"rows":RECORDS,"tables":TABLES,"original_crc32":format!("{CRC:08x}"),"patched_crc32":format!("{:08x}",p.new_crc),"original_bundle_size":ORIGINAL_SIZE,"patched_bundle_size":p.bundle.len(),"catalog_crc_offset":p.offset,"catalog_changed_bytes":p.orig[1].iter().zip(&p.catalog).enumerate().filter_map(|(i,(a,b))|(a!=b).then_some(i)).collect::<Vec<_>>(),"original_sha256":original,"patched_sha256":patched,"catalog_hash_unchanged":true,"native_readback_verified":true,"in_game_verified":false}))
}
fn operate(action:&str,g:&Path,c:&Path,st:&Path,process_check:bool)->Result<()>{
    if !f::checked_path(g,Path::new("Nomad Drive.exe"))?.is_file(){bail!("Nem érvényes Nomad Drive játék")}
    let root=g.join("Nomad Drive_Data/StreamingAssets/aa");f::reject_links(&root)?;
    let paths=[f::checked_path(&root,&Path::new("StandaloneWindows64").join(BUNDLE))?,f::checked_path(&root,Path::new("catalog.bin"))?,f::checked_path(&root,Path::new("catalog.hash"))?];
    let marker=st.join("install-state.json");let _lock=f::state_lock(st)?;let targets=vec![paths[0].clone(),paths[1].clone(),marker.clone()];f::recover(st,&targets)?;
    let orig=[BUNDLE_SHA,CAT_SHA,CAT_HASH_SHA];let cur=paths.iter().map(|p|f::sha_file(p)).collect::<Result<Vec<_>>>()?;
    let old:serde_json::Value=if marker.exists(){serde_json::from_slice(&fs::read(&marker)?)?}else{serde_json::Value::Null};
    if !old.is_null()&& (old["version"]!="catalog-crc-v3"||old["game"].as_str()!=Some(f::path_string(g)?.as_str())){bail!("Idegen Nomad telepítési állapot")}
    let known=(0..3).all(|i|cur[i]==orig[i]||(!old.is_null()&&old["original_sha256"][NAMES[i]].as_str()==Some(orig[i])&&old["patched_sha256"][NAMES[i]].as_str()==Some(cur[i].as_str())));
    if !known||cur[2]!=CAT_HASH_SHA{bail!("Nomad idegen módosítás / játékfrissítés, nincs írás")}
    let all_orig=(0..3).all(|i|cur[i]==orig[i]);let installed=!old.is_null()&&old["status"]=="installed"&&(0..3).all(|i|old["patched_sha256"][NAMES[i]].as_str()==Some(cur[i].as_str()));
    match action{
        "diagnostics"|"report"|"audit"=>{println!("[INFO] Nomad állapot: {}",if installed{"MAGYARÍTOTT"}else if all_orig{"EREDETI"}else{"RÉSZLEGES"});if action=="audit"&&!all_orig{bail!("Nem eredeti Nomad állapot")};if action=="audit"{prepare(c)?;}Ok(())}
        "prepare"=>{if !all_orig{bail!("Nem eredeti Nomad állapot")};let p=prepare(c)?;let stage=st.join("staging");f::atomic_write(&stage.join(BUNDLE),&p.bundle)?;f::atomic_write(&stage.join("catalog.bin"),&p.catalog)?;f::atomic_write(&stage.join("report.json"),&serde_json::to_vec_pretty(&report(g,&p,"prepared")?)?)?;Ok(())}
        "install"=>{
            if process_check{running()?}if installed{println!("[OK] Fordítás telepítve (már jelen van)");return Ok(())}if !all_orig{bail!("Korábbi részleges telepítés; visszaállítás szükséges")}
            let p=prepare(c)?;if process_check{running()?}
            for i in 0..3{if f::sha_file(&paths[i])?!=orig[i]{bail!("Játékfájl közben megváltozott")};let backup=st.join("original-backup").join([BUNDLE,"catalog.bin","catalog.hash"][i]);f::reject_links(&backup)?;if backup.exists(){if f::sha_file(&backup)?!=orig[i]{bail!("Eltérő Nomad eredeti mentés")}}else{f::atomic_write(&backup,&p.orig[i])?}}
            let m=serde_json::to_vec_pretty(&report(g,&p,"installed")?)?;
            f::transact(st,&targets,&[Some(p.bundle),Some(p.catalog),Some(m)])?;
            if f::sha_file(&paths[2])?!=CAT_HASH_SHA{bail!("catalog.hash közben megváltozott")}
            println!("[OK] Fordítás telepítve. Csak fájl-visszaolvasás igazolt; játékbeli teszt külön szükséges.");Ok(())
        }
        "restore"=>{
            if process_check{running()?}if all_orig{println!("[OK] Eredeti Nomad fájlok a helyükön.");return Ok(())}
            if old.is_null(){bail!("Nincs igazolt Nomad telepítési nyilvántartás")}
            let mut origbytes=vec![];for i in 0..2{let b=st.join("original-backup").join([BUNDLE,"catalog.bin"][i]);if f::sha_file(&b)?!=orig[i]{bail!("Eltérő eredeti Nomad mentés")};origbytes.push(Some(fs::read(b)?));}
            let mut m=old;m["status"]=serde_json::Value::String("restored".into());origbytes.push(Some(serde_json::to_vec_pretty(&m)?));f::transact(st,&targets,&origbytes)?;
            println!("[OK] Eredeti Nomad állományok visszaállítva, catalog.hash változatlan.");Ok(())
        }
        _=>bail!("Ismeretlen Nomad művelet")
    }
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;
    let home=std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}).context("Hiányzó felhasználói könyvtár")?;
    let st=PathBuf::from(home).join(".local/share/gamestech-nomad-full-translation/catalog-crc-v3");operate(action,&g,&c,&st,true)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_bundled_nomad_payload_roundtrip_if_fixture_supplied(){
        let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_NOMAD")else{return};let c=PathBuf::from(c);let p=prepare(&c).unwrap();
        let temp=tempfile::tempdir().unwrap();let game=temp.path().join("Nomad Drive");let root=game.join("Nomad Drive_Data/StreamingAssets/aa");fs::create_dir_all(root.join("StandaloneWindows64")).unwrap();fs::write(game.join("Nomad Drive.exe"),b"fixture").unwrap();
        for(i,path)in [root.join("StandaloneWindows64").join(BUNDLE),root.join("catalog.bin"),root.join("catalog.hash")].iter().enumerate(){fs::write(path,&p.orig[i]).unwrap()}
        let st=temp.path().join("state");operate("install",&game,&c,&st,false).unwrap();assert_eq!(f::sha_file(&root.join("catalog.hash")).unwrap(),CAT_HASH_SHA);
        assert_eq!(fs::read(root.join("StandaloneWindows64").join(BUNDLE)).unwrap(),p.bundle);assert_eq!(fs::read(root.join("catalog.bin")).unwrap(),p.catalog);
        operate("install",&game,&c,&st,false).unwrap();operate("restore",&game,&c,&st,false).unwrap();assert_eq!(f::sha_file(&root.join("StandaloneWindows64").join(BUNDLE)).unwrap(),BUNDLE_SHA);assert_eq!(f::sha_file(&root.join("catalog.bin")).unwrap(),CAT_SHA);
        fs::write(root.join("catalog.bin"),b"foreign").unwrap();assert!(operate("install",&game,&c,&st,false).is_err());
    }
}
