use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::fs_tx as f;
const NAME:&str="zzz_GamesTech_7DTD_HU";
const TESTED:&str="ab543364952d5a22db8dd7112b38625505f9bcac3b29f21d1918857d04b1a565";
const XML_HASH:&str="c8e306ad54ddee7d84115b9220a073109001ec45869483f313fdae5a7bec54b7";
const CSV_HASH:&str="5f14ca403612d20662e6a183ab829b9e21e5efc1bc57f062a70d6f4d5283585f";
const BASE_HASH:&str="1118d8739844ac592edcce7c2b150624da0ef6e0210cd3fb66f44d2c1904148f";
const FILES:[&str;3]=["ModInfo.xml","Config/Localization.csv","GamesTech_HU_manifest.json"];
const LANGS:[&str;13]=["english","german","spanish","french","italian","japanese","koreana","polish","brazilian","russian","turkish","schinese","tchinese"];
#[derive(Serialize,Deserialize)]struct Manifest{
    manager_version:String,baseline_sha256:String,installed_at:String,
    #[serde(default)] installed_csv_sha256:Option<String>,
}
struct Csv{fields:csv::StringRecord,rows:Vec<csv::StringRecord>,key:usize,en:usize}
fn parse_csv(b:&[u8])->Result<Csv>{
    let b=b.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(b);
    let mut r=csv::ReaderBuilder::new().flexible(false).from_reader(b);
    let fields=r.headers()?.clone();let key=fields.iter().position(|v|v=="Key").context("Hiányzik a Key oszlop")?;let en=fields.iter().position(|v|v=="english").context("Hiányzik az english oszlop")?;
    let mut seen=BTreeSet::new();let mut rows=vec![];
    for x in r.records(){let x=x?;if x[key].is_empty()||!seen.insert(x[key].to_owned()){bail!("Üres vagy ismételt 7DTD lokalizációs kulcs")};rows.push(x);}
    Ok(Csv{fields,rows,key,en})
}
fn payload(c:&Path)->Result<(Vec<u8>,Vec<u8>,BTreeMap<String,String>)>{
    let p=c.join("Payload").join(NAME);f::reject_links(&p)?;if !p.is_dir(){bail!("Hiányzó 7DTD payload könyvtár")}
    let xml=fs::read(f::checked_path(&p,Path::new(FILES[0]))?)?;
    let csv=fs::read(f::checked_path(&p,Path::new(FILES[1]))?)?;
    let base=fs::read(f::checked_path(c,Path::new("Data/baseline_key_english.json"))?)?;
    if f::sha_bytes(&xml)!=XML_HASH||f::sha_bytes(&csv)!=CSV_HASH||f::sha_bytes(&base)!=BASE_HASH{bail!("7DTD beépített magyar payload SHA-256 eltérés")}
    Ok((xml,csv,serde_json::from_slice(&base)?))
}
fn delta(cur:&Csv,base:&BTreeMap<String,String>)->(Vec<usize>,usize,usize){
    let mut todo=vec![];let mut new=0;let mut changed=0;let mut found=BTreeSet::new();
    for(i,r)in cur.rows.iter().enumerate(){let key=&r[cur.key];let en=&r[cur.en];found.insert(key);
        match base.get(key){None=>{new+=1;todo.push(i)},Some(v)if v!=en=>{changed+=1;todo.push(i)},_=>{}}
    }
    let removed=base.keys().filter(|k|!found.contains(k.as_str())).count();
    println!("[INFO] Új: {new} | módosult: {changed} | törölt: {removed}");
    (todo,new,changed)
}
fn owned(target:&Path)->Result<()> {
    if !target.exists(){return Ok(())}f::reject_links(target)?;
    for item in walkdir::WalkDir::new(target).follow_links(false){
        let e=item?;let p=e.path();f::reject_links(p)?;
        if p==target{continue}
        let rel=p.strip_prefix(target)?.to_string_lossy().replace('\\',"/");
        if e.file_type().is_dir(){if rel!="Config"{bail!("Idegen 7DTD mod könyvtár; nem töröljük.")}}
        else if !e.file_type().is_file()||!FILES.contains(&rel.as_str()){bail!("Idegen 7DTD mod fájl; nem töröljük: {rel}")}
    }
    let m=target.join(FILES[2]);let xml=target.join(FILES[0]);let csv=target.join(FILES[1]);
    if !m.exists()&&!xml.exists()&&!csv.exists(){return Ok(())}
    if !m.is_file()||!xml.is_file()||!csv.is_file(){bail!("Részleges korábbi 7DTD telepítés; megőrizzük.")}
    let m:Manifest=serde_json::from_slice(&fs::read(m)?)?;
    if m.manager_version!="2.0"||m.baseline_sha256!=TESTED||f::sha_file(&xml)?!=XML_HASH{bail!("Nem igazolt GamesTech mod; nem írjuk felül.")}
    let actual=f::sha_file(&csv)?;
    if actual!=CSV_HASH&&m.installed_csv_sha256.as_ref()!=Some(&actual){bail!("Módosított vagy régi nem ellenőrizhető lokalizáció; mentés szükséges.")}
    Ok(())
}
fn manifest(csv:&[u8])->Result<Vec<u8>>{Ok(serde_json::to_vec_pretty(&Manifest{manager_version:"2.0".into(),baseline_sha256:TESTED.into(),installed_at:chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),installed_csv_sha256:Some(f::sha_bytes(csv))})?)}
fn local_json(route:&str,data:Option<&serde_json::Value>,timeout:u64)->Result<serde_json::Value>{
    // Local Kori/LM Studio only, no redirect, no external service.
    let agent=ureq::AgentBuilder::new().redirects(0).timeout_connect(std::time::Duration::from_secs(3)).timeout_read(std::time::Duration::from_secs(timeout)).build();
    let url=format!("http://127.0.0.1:1234{route}");
    let res=if let Some(d)=data{agent.post(&url).set("Content-Type","application/json").send_string(&serde_json::to_string(d)?)}else{agent.get(&url).call()}?;
    if res.status()!=200{bail!("Helyi modell HTTP hiba")}
    let mut b=vec![];use std::io::Read;res.into_reader().take(2*1024*1024+1).read_to_end(&mut b)?;if b.len()>2*1024*1024{bail!("Túl nagy helyi modell válasz")};Ok(serde_json::from_slice(&b)?)
}
fn model()->Option<String>{
    if let Ok(v)=local_json("/api/v1/models",None,4){
        if let Some(ms)=v.get("models").and_then(|v|v.as_array()).or_else(||v.as_array()){
            for m in ms {if m["type"]!="embedding"&&m["loaded_instances"].as_array().is_some_and(|x|!x.is_empty()){
                if let Some(s)=m["key"].as_str().or_else(||m["id"].as_str()).or_else(||m["name"].as_str()){return Some(s.to_owned())}
            }}
        }
    }
    local_json("/v1/models",None,4).ok()?.get("data")?.as_array()?.first()?.get("id")?.as_str().map(str::to_owned)
}
fn protected_tokens(text:&str,re:&regex::Regex)->Vec<String>{let mut a=re.find_iter(text).map(|m|m.as_str().to_owned()).collect::<Vec<_>>();a.sort();a}
fn translate(en:&str,model:&str)->Result<String>{
    let re=regex::Regex::new(r"(\{[^{}\n]+\}|\[[^\[\]\n]+\]|\\n|<[^<>\n]+>|%\d*\$?[sdif])")?;
    if en.contains("⟦GT"){bail!("A forrás védett jelölésekkel ütközik.")}
    let mut chunks=vec![];
    let p=re.replace_all(en,|c:&regex::Captures|{let n=chunks.len();chunks.push(c[0].to_owned());format!("⟦GT{n}⟧")});
    let v=local_json("/v1/chat/completions",Some(&serde_json::json!({"model":model,"messages":[{"role":"system","content":"Profi magyar játéklokalizátor vagy. Megőrzöd a technikai tokeneket és a jelentést."},{"role":"user","content":format!("Fordítsd magyarra. A ⟦GTn⟧ jelölést karakterpontosan hagyd változatlanul. Csak a fordítást add vissza.\n\n{p}")}],"temperature":0.15,"max_tokens":1200})),75)?;
    let mut hu=v["choices"][0]["message"]["content"].as_str().context("Hiányos fordítási válasz")?.trim().to_owned();
    for (i,c) in chunks.iter().enumerate(){let k=format!("⟦GT{i}⟧");if hu.matches(&k).count()!=1{bail!("Megváltozott helyőrző")};hu=hu.replace(&k,c);}
    if hu.contains("⟦GT")||hu.is_empty()||protected_tokens(en,&re)!=protected_tokens(&hu,&re){bail!("Megváltozott technikai token")};Ok(hu)
}
fn updated(cur:&Csv,base:&BTreeMap<String,String>,existing:&[u8])->Result<Option<Vec<u8>>>{
    let(todo,_,_)=delta(cur,base);if todo.is_empty(){return Ok(None)}
    let existing=parse_csv(existing)?;let mut old=BTreeMap::new();for r in &existing.rows{old.insert(r[existing.key].to_owned(),r[existing.en].to_owned());}
    let no=cur.fields.iter().position(|v|v=="NoTranslate");let requires=|r:&csv::StringRecord|!no.is_some_and(|n|matches!(r[n].trim().to_ascii_lowercase().as_str(),"x"|"true"|"1"));
    let m=if todo.iter().any(|i|requires(&cur.rows[*i])){Some(model().context("Van frissítés, de nincs helyi betöltött nyelvi modell; nincs változtatás.")?)}else{None};
    let mut changes=BTreeMap::new();
    for(i,idx)in todo.iter().enumerate(){
        if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}
        let r=&cur.rows[*idx];let en=&r[cur.en];
        let hu=if requires(r){let mut result=translate(en,m.as_deref().unwrap());for _ in 0..2{if result.is_ok(){break}std::thread::sleep(std::time::Duration::from_secs(1));result=translate(en,m.as_deref().unwrap());}result.with_context(||format!("Helyi delta fordítás: {}",&r[cur.key]))?}else{en.to_owned()};
        changes.insert(r[cur.key].to_owned(),hu);println!("[PROGRESS] {}/{} {}",i+1,todo.len(),&r[cur.key]);
    }
    let mut out=csv::WriterBuilder::new().terminator(csv::Terminator::Any(b'\n')).from_writer(vec![0xef,0xbb,0xbf]);out.write_record(&cur.fields)?;
    for r in &cur.rows{
        let k=&r[cur.key];let en=&r[cur.en];let hu=changes.get(k).or_else(||if base.get(k).is_some_and(|x|x==en){old.get(k)}else{None}).map(String::as_str).unwrap_or(en);
        let row=cur.fields.iter().enumerate().map(|(i,f)|if LANGS.contains(&f){hu}else{&r[i]});
        out.write_record(row)?;
    }
    Ok(Some(out.into_inner()?))
}
fn run_inner(action:&str,g:&Path,c:&Path,st:&Path)->Result<()> {
    let source=f::checked_path(g,Path::new("Data/Config/Localization.csv"))?;
    if !source.is_file(){bail!("Nem érvényes 7DTD játék")}
    let (xml,csv,base)=payload(c)?;let cur=parse_csv(&fs::read(&source)?)?;
    let target=g.join("Mods").join(NAME);f::reject_links(&target)?;
    let targets=FILES.iter().map(|x|f::checked_path(&target,Path::new(x))).collect::<Result<Vec<_>>>()?;
    let _lock=f::state_lock(st)?;f::recover(st,&targets)?;
    if action=="diagnostics"||action=="status"{delta(&cur,&base);println!("Forrás SHA256: {}",f::sha_file(&source)?);println!("Tesztelt V3.2: {}",if f::sha_file(&source)?==TESTED{"IGEN"}else{"NEM / FRISSÜLT"});owned(&target)?;println!("Magyarítás telepítve: {}",if targets[2].is_file(){"IGEN"}else{"NEM"});println!("Helyi modell: {}",model().unwrap_or_else(||"NINCS".into()));return Ok(())}
    owned(&target)?;
    match action{
        "install"|"update"=>{
            let value=if action=="update"{match updated(&cur,&base,&csv)?{Some(v)=>v,None=>{println!("[OK] Nincs fordítandó változás.");return Ok(())}}}else{csv};
            let m=manifest(&value)?;
            f::transact(st,&targets,&[Some(xml),Some(value),Some(m)])?;
            owned(&target)?;println!("[OK] Fordítás telepítve");Ok(())
        }
        "restore"|"uninstall"=>{
            if target.exists(){f::transact(st,&targets,&[None,None,None])?;
                if target.join("Config").is_dir(){fs::remove_dir(target.join("Config"))?}
                fs::remove_dir(&target)?;
            }println!("[OK] GamesTech magyarítás eltávolítva. Más mod nem változott.");Ok(())
        }
        _=>bail!("Ismeretlen 7DTD művelet")
    }
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()> {
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;
    let id=f::path_string(&g)?;let id=if cfg!(windows){id.to_lowercase()}else{id};
    let st=f::user_state_base()?.join("GamesTech/7DTD/native").join(&f::sha_bytes(id.as_bytes())[..16]);run_inner(action,&g,&c,&st)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn csv_bom_quoted_newline_delta(){let cur=parse_csv(b"\xef\xbb\xbfKey,english,NoTranslate\nA,\"Hello,\nworld\",x\nB,new,\n").unwrap();let base=BTreeMap::from([("A".into(),"Hello,\nworld".into()),("C".into(),"old".into())]);assert_eq!(delta(&cur,&base),(vec![1],1,0));assert!(parse_csv(b"Key,english\nA,a\nA,b\n").is_err());}
    #[test]fn exact_bundled_payload_install_restore(){
        let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_7DTD")else{return};let c=PathBuf::from(c);let temp=tempfile::tempdir().unwrap();let game=temp.path().join("7 Days To Die");let source=game.join("Data/Config/Localization.csv");fs::create_dir_all(source.parent().unwrap()).unwrap();fs::write(&source,b"Key,english\nA,hello\n").unwrap();let other=game.join("Mods/other/file");fs::create_dir_all(other.parent().unwrap()).unwrap();fs::write(&other,b"other mod").unwrap();let state=temp.path().join("state");
        run_inner("install",&game,&c,&state).unwrap();let m=game.join("Mods").join(NAME);assert_eq!(f::sha_file(&m.join(FILES[1])).unwrap(),CSV_HASH);assert_eq!(f::sha_file(&m.join(FILES[0])).unwrap(),XML_HASH);run_inner("install",&game,&c,&state).unwrap();
        fs::write(m.join("foreign"),b"keep").unwrap();assert!(run_inner("restore",&game,&c,&state).is_err());assert!(m.join("foreign").exists());fs::remove_file(m.join("foreign")).unwrap();run_inner("restore",&game,&c,&state).unwrap();assert!(!m.exists());assert_eq!(fs::read(other).unwrap(),b"other mod");assert_eq!(fs::read(source).unwrap(),b"Key,english\nA,hello\n");
    }
    #[test]fn token_preservation(){let re=regex::Regex::new(r"\{[^{}]+\}|%[sd]").unwrap();assert_eq!(protected_tokens("A {0} %s",&re),protected_tokens("%s B {0}",&re));}
}
