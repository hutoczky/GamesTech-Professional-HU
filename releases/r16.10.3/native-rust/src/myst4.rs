use anyhow::{bail,Context,Result};
use serde::Deserialize;
use std::collections::{BTreeMap,BTreeSet};
use std::fs::{self,File};
use std::io::{BufReader,Read,Seek,SeekFrom,Write,Cursor};
use std::path::{Path,PathBuf};
use std::sync::atomic::Ordering;
use crate::{fs_tx as f,file_tx};
const BASE:&str="data/english/data.m4b";const PATCH:&str="data/patch.m4b";
const REPORT:&str="MystIV_HU_v10_100_szazalek_jelentes.json";const MARKER:&str=".myst4_hu_v10_installed";
type Map=BTreeMap<String,String>;
struct Maps{base:Map,patch:Map,ui:Map,keys:Map}
fn map(c:&Path,n:&str,hash:&str)->Result<Map>{let bytes=fs::read(f::checked_path(c,Path::new(n))?)?;if f::sha_bytes(&bytes)!=hash{bail!("Myst IV fordítási adat SHA-256 eltérés: {n}")};Ok(serde_json::from_slice(&bytes)?)}
fn maps(c:&Path)->Result<Maps>{let m=Maps{base:map(c,"base_rows_hu.json","56c944200631d69ff5f434816aa2a36cf5ce3ada137f9ecc8be55a1d6a114ede")?,patch:map(c,"patch_rows_hu.json","abc611fa8afcf75a742cc403b27e7890a45bd5b7c7edd0d526d592ed8b774dfe")?,ui:map(c,"ui_hu.json","a20d2c39d3bd34492d5c0b609b556feea70f9c105e333e83a848b823d45f4958")?,keys:map(c,"ui_key_hu.json","faa90d46cf009bfc0a289f8cef70c712788b1e3800d90ca56bc55dc93eafe8a9")?};if m.base.len()!=864||m.patch.len()!=1118{bail!("Myst IV felirattérkép darabszám eltérés")};Ok(m)}
fn cancelled()->Result<()>{if crate::CANCELLED.load(Ordering::SeqCst){bail!("Megszakítva")}Ok(())}
fn readn(r:&mut impl Read,n:usize)->Result<Vec<u8>>{if n>128*1024*1024{bail!("Túl nagy Myst IV rekord")};let mut b=vec![0;n];r.read_exact(&mut b)?;Ok(b)}
fn u8r(r:&mut impl Read)->Result<u8>{let mut b=[0];r.read_exact(&mut b)?;Ok(b[0])}
fn u32r(r:&mut impl Read)->Result<u32>{let mut b=[0;4];r.read_exact(&mut b)?;Ok(u32::from_le_bytes(b))}
fn w32(w:&mut impl Write,n:u32)->Result<()>{w.write_all(&n.to_le_bytes())?;Ok(())}
fn raw_string(r:&mut impl Read)->Result<Vec<u8>>{let len=u32r(r)? as usize;if len>1024*1024{bail!("Túl hosszú Myst IV név")};readn(r,len)}
fn raw_write(w:&mut impl Write,b:&[u8])->Result<()>{w32(w,b.len().try_into()?)?;w.write_all(b)?;Ok(())}
// Preserve original CP1252 filename bytes exactly. Only decode for matching map keys.
fn name(b:&[u8])->String{let b=b.strip_suffix(&[0]).unwrap_or(b);encoding_rs::WINDOWS_1252.decode(b).0.into_owned()}
fn latin(b:&[u8])->String{b.iter().map(|x|char::from(*x)).collect()}
fn wstr(r:&mut impl Read)->Result<String>{let n=u32r(r)? as usize;let b=readn(r,n.checked_mul(2).context("Myst IV szöveg túlcsordulás")?)?;Ok(String::from_utf16(&b.chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())?)}
fn write_wstr(w:&mut impl Write,s:&str)->Result<()>{let b=s.encode_utf16().collect::<Vec<_>>();w32(w,b.len().try_into()?)?;for x in b{w.write_all(&x.to_le_bytes())?}Ok(())}
#[derive(Clone)]struct Entry{name:Vec<u8>,size:u32,off:u32,replacement:Option<Vec<u8>>}
struct Dir{name:Vec<u8>,dirs:Vec<Dir>,files:Vec<Entry>}
fn dir(r:&mut impl Read,depth:u32,cnt:&mut usize)->Result<Dir>{
    if depth>64{bail!("Túl mély M4B archívum")};let nm=raw_string(r)?;let mut dirs=vec![];for _ in 0..u8r(r)?{dirs.push(dir(r,depth+1,cnt)?)}
    let n=u32r(r)? as usize;*cnt=cnt.checked_add(n).context("M4B fájlszám")?;if *cnt>500000{bail!("Túl sok M4B bejegyzés")}
    let mut files=vec![];for _ in 0..n{let n=raw_string(r)?;if n.is_empty(){bail!("Üres M4B fájlnév")};files.push(Entry{name:n,size:u32r(r)?,off:u32r(r)?,replacement:None})}
    Ok(Dir{name:nm,dirs,files})
}
fn walk_mut<F>(d:&mut Dir,parent:&str,f:&mut F)->Result<()>where F:FnMut(&str,&mut Entry)->Result<()>{
    let n=name(&d.name);let cur=if n.is_empty(){parent.to_owned()}else{format!("{parent}/{n}")};
    for e in &mut d.files{let p=format!("{cur}/{}",name(&e.name));f(p.trim_start_matches('/'),e)?}
    for c in &mut d.dirs{walk_mut(c,&cur,f)?}Ok(())
}
fn parse<R:Read+Seek>(r:&mut R)->Result<Dir>{
    r.seek(SeekFrom::Start(0))?;if name(&raw_string(r)?)!="UBI_BF_SIG"||u32r(r)?!=1{bail!("Nem támogatott Myst IV M4B")}
    let mut d=dir(r,0,&mut 0)?;let start=r.stream_position()?;let end=r.seek(SeekFrom::End(0))?;
    let mut seen=BTreeSet::new();let mut regions=vec![];walk_mut(&mut d,"",&mut|p,e|{
        let p=p.to_lowercase();if !seen.insert(p){bail!("Ismételt M4B archívum útvonal")};
        let off=e.off as u64;let len=e.size as u64;if len>0&&(off<start||off+len>end){bail!("Érvénytelen M4B bejegyzés")}
        if len>0{regions.push((off,off+len))}Ok(())
    })?;regions.sort();if regions.windows(2).any(|x|x[0].1>x[1].0&&x[0]!=x[1]){bail!("Egymásra lógó M4B bejegyzés")};Ok(d)
}
fn ascii(s:&str)->String{s.chars().map(|c|match c{'á'=>'a','é'=>'e','í'=>'i','ó'|'ö'|'ő'=>'o','ú'|'ü'|'ű'=>'u','Á'=>'A','É'=>'E','Í'=>'I','Ó'|'Ö'|'Ő'=>'O','Ú'|'Ü'|'Ű'=>'U',x=>x}).collect()}
#[derive(Default)]struct Stats{files:usize,subtitle:usize,ui:usize,nested:usize}
impl Stats{fn add(&mut self,s:Stats){self.files+=s.files;self.subtitle+=s.subtitle;self.ui+=s.ui;self.nested+=s.nested}}
fn patch_text(key:&str,group:&str,filename:&str,text:&str,m:&Maps)->Option<String>{m.keys.get(&format!("{filename}|{group}|{key}")).or_else(||m.ui.get(text.trim())).map(|t|ascii(t))}
fn locale(b:&[u8],path:&str,rows:&Map,m:&Maps,verify:bool,stats:&mut Stats)->Result<Option<Vec<u8>>>{
    if !b.starts_with(b"ubi/b0-l"){return Ok(None)}
    let mut r=Cursor::new(b);r.set_position(8);let typ=u32r(&mut r)?;
    if typ!=36&&typ!=37{return Ok(None)}
    let unknown=u32r(&mut r)?;let nm=raw_string(&mut r)?;let un1=u32r(&mut r)?;
    let mut w=b"ubi/b0-l".to_vec();w32(&mut w,typ)?;w32(&mut w,unknown)?;raw_write(&mut w,&nm)?;w32(&mut w,un1)?;
    let filename=path.rsplit('/').next().unwrap_or(path);
    let mut changed=false;
    if typ==36{stats.files+=1;let src=raw_string(&mut r)?;raw_write(&mut w,&src)?;let count=u32r(&mut r)?;if count>500000{bail!("Túl sok Myst IV felirat")};w32(&mut w,count)?;
        for i in 0..count{w32(&mut w,u32r(&mut r)?)?;w32(&mut w,u32r(&mut r)?)?;let text=wstr(&mut r)?;
            let out=if text.trim().is_empty(){text}else{let v=rows.get(&format!("{}|{i}",path.to_lowercase())).context(format!("Hiányzó Myst IV felirat: {path}/{i}"))?;stats.subtitle+=1;if verify&&&text!=v{bail!("Myst IV felirat visszaolvasási eltérés")}changed=true;v.clone()};
            write_wstr(&mut w,&out)?;}
    }else{
        let d=u32r(&mut r)?;let g=u32r(&mut r)?;if d>500000||g>100000{bail!("Túl sok Myst IV UI rekord")}w32(&mut w,d)?;w32(&mut w,g)?;
        for _ in 0..d{let k=raw_string(&mut r)?;let text=wstr(&mut r)?;raw_write(&mut w,&k)?;let next=if verify{text}else{match patch_text(&latin(&k),"direct",filename,&text,m){Some(v)=>{stats.ui+=1;changed=true;v},None=>text}};write_wstr(&mut w,&next)?}
        for _ in 0..g{let group=raw_string(&mut r)?;raw_write(&mut w,&group)?;let count=u32r(&mut r)?;if count>500000{bail!("Túl sok Myst IV UI sor")}w32(&mut w,count)?;w32(&mut w,u32r(&mut r)?)?;
            for _ in 0..count{let k=raw_string(&mut r)?;let text=wstr(&mut r)?;raw_write(&mut w,&k)?;let next=if verify{text}else{match patch_text(&latin(&k),&latin(&group),filename,&text,m){Some(v)=>{stats.ui+=1;changed=true;v},None=>text}};write_wstr(&mut w,&next)?}
        }
    }
    if r.position()!=b.len()as u64{bail!("Myst IV BIN ismeretlen utóadat")}
    if verify&&w!=b{bail!("Myst IV BIN byte-visszaolvasás eltérés")}
    Ok(changed.then_some(w))
}
fn patch<R:Read+Seek>(r:&mut R,root:&mut Dir,rows:&Map,m:&Maps,nested:Option<&Map>,verify:bool)->Result<Stats>{
    let mut stats=Stats::default();walk_mut(root,"",&mut|path,e|{
        cancelled()?;let low=path.to_lowercase();let is_nested=low.rsplit('/').next()==Some("english.m4b")&&nested.is_some();
        if !low.ends_with(".bin")&&!is_nested{return Ok(())}
        r.seek(SeekFrom::Start(e.off as u64))?;let b=readn(r,e.size as usize)?;
        if is_nested{let mut nested_r=Cursor::new(b);let mut tree=parse(&mut nested_r)?;let nstats=patch(&mut nested_r,&mut tree,nested.unwrap(),m,None,verify)?;stats.add(nstats);stats.nested+=1;
            if !verify{let mut w=Cursor::new(Vec::new());build(&mut nested_r,&mut w,&mut tree)?;e.replacement=Some(w.into_inner());}
        }else{e.replacement=locale(&b,path,rows,m,verify,&mut stats)?;}
        Ok(())
    })?;Ok(stats)
}
fn serial(w:&mut impl Write,d:&Dir)->Result<()>{
    raw_write(w,&d.name)?;w.write_all(&[u8::try_from(d.dirs.len())?])?;for c in &d.dirs{serial(w,c)?}
    w32(w,d.files.len().try_into()?)?;for e in &d.files{raw_write(w,&e.name)?;w32(w,e.replacement.as_ref().map(|v|v.len()as u32).unwrap_or(e.size))?;w32(w,e.off)?}Ok(())
}
fn build<R:Read+Seek,W:Write+Seek>(r:&mut R,w:&mut W,d:&mut Dir)->Result<()>{
    let mut h=vec![];raw_write(&mut h,b"UBI_BF_SIG\0")?;w32(&mut h,1)?;let mut meta=vec![];serial(&mut meta,d)?;
    w.write_all(&h)?;w.write_all(&meta)?;
    walk_mut(d,"",&mut|_,e|{
        cancelled()?;let position=w.stream_position()?;let old=e.off;e.off=position.try_into().context("M4B offset túl nagy")?;
        if let Some(b)=&e.replacement{w.write_all(b)?;}else{r.seek(SeekFrom::Start(old as u64))?;let mut left=e.size as u64;let mut buffer=[0;256*1024];while left>0{cancelled()?;let n=left.min(buffer.len()as u64)as usize;r.read_exact(&mut buffer[..n])?;w.write_all(&buffer[..n])?;left-=n as u64}}
        Ok(())
    })?;w.seek(SeekFrom::Start(h.len()as u64))?;serial(w,d)?;w.flush()?;Ok(())
}
fn create(src:&Path,out:&Path,rows:&Map,m:&Maps,nested:Option<&Map>,expected:usize)->Result<Stats>{
    let mut r=BufReader::new(File::open(src)?);let mut root=parse(&mut r)?;let stats=patch(&mut r,&mut root,rows,m,nested,false)?;
    if stats.subtitle!=expected||nested.is_some()&&stats.nested!=1{bail!("Myst IV feliratlefedettség eltérés: {}/{}",stats.subtitle,expected)}
    let mut w=fs::OpenOptions::new().create_new(true).write(true).open(out)?;build(&mut r,&mut w,&mut root)?;w.sync_all()?;drop(w);
    let checked=check(out,rows,m,nested,expected)?;if checked!=stats.subtitle{bail!("Myst IV visszaolvasási darabszám eltérés")};Ok(stats)
}
fn check(path:&Path,rows:&Map,m:&Maps,nested:Option<&Map>,expected:usize)->Result<usize>{let mut r=BufReader::new(File::open(path)?);let mut d=parse(&mut r)?;let s=patch(&mut r,&mut d,rows,m,nested,true)?;if s.subtitle!=expected{bail!("Myst IV visszaolvasási darabszám eltérés")};Ok(s.subtitle)}
fn backup(p:&Path,versions:&[&str])->Result<PathBuf>{
    let n=p.file_name().and_then(|n|n.to_str()).context("Érvénytelen M4B fájl")?;
    let target=p.with_file_name(format!("{n}.hu_backup_v10"));f::reject_links(&target)?;if target.is_file(){return Ok(target)}
    let mut src=p.to_owned();for v in versions{let cand=p.with_file_name(format!("{n}.hu_backup{v}"));f::reject_links(&cand)?;if cand.is_file(){src=cand;break}}
    let hash=f::sha_file(&src)?;f::copy_atomic_verified(&src,&target,&hash,true)?;Ok(target)
}
fn choose(g:&Path)->Result<(PathBuf,PathBuf,PathBuf,PathBuf)>{let a=f::checked_path(g,Path::new(BASE))?;let b=f::checked_path(g,Path::new(PATCH))?;if !a.is_file()||!b.is_file(){bail!("Hiányzó Myst IV eredeti archívum")}
    let aa=a.with_file_name("data.m4b.hu_backup_v10");let bb=b.with_file_name("patch.m4b.hu_backup_v10");f::reject_links(&aa)?;f::reject_links(&bb)?;Ok((a,b,aa,bb))}
#[derive(Deserialize)]struct State{base_sha256:String,patch_sha256:String,base_original_sha256:String,patch_original_sha256:String}
fn run_inner(action:&str,g:&Path,c:&Path,st:&Path)->Result<()>{
    let m=maps(c)?;let(a,b,aa,bb)=choose(g)?;let report=f::checked_path(g,Path::new(REPORT))?;let marker=f::checked_path(g,Path::new(MARKER))?;let state=st.join("native-installed.json");let _lock=f::state_lock(st)?;
    let targets=vec![a.clone(),b.clone(),report.clone(),marker.clone(),state.clone()];file_tx::recover(st,&targets)?;
    if action=="diagnostics"{if !report.is_file(){println!("[INFO] Még nincs Myst IV telepítési jelentés.");return Ok(())}check(&a,&m.base,&m,None,864)?;check(&b,&Map::new(),&m,Some(&m.patch),1118)?;println!("{}",f::read_text(&report)?);return Ok(())}
    if action=="restore"{
        if !aa.is_file()||!bb.is_file(){bail!("Hiányzik az eredeti V10 Myst IV mentés")}
        let old:State=if state.exists(){serde_json::from_slice(&fs::read(&state)?)?}else{
            // Legacy installer recorded no hashes; reconstruct exact old patch from the backed-up originals.
            let temp=tempfile::tempdir()?;let sa=temp.path().join("a");let sb=temp.path().join("b");create(&aa,&sa,&m.base,&m,None,864)?;create(&bb,&sb,&Map::new(),&m,Some(&m.patch),1118)?;
            State{base_sha256:f::sha_file(&sa)?,patch_sha256:f::sha_file(&sb)?,base_original_sha256:f::sha_file(&aa)?,patch_original_sha256:f::sha_file(&bb)?}
        };
        if f::sha_file(&aa)?!=old.base_original_sha256||f::sha_file(&bb)?!=old.patch_original_sha256||![&old.base_sha256,&old.base_original_sha256].contains(&&f::sha_file(&a)?)||![&old.patch_sha256,&old.patch_original_sha256].contains(&&f::sha_file(&b)?){bail!("Myst IV idegen fájlmódosítás; mentés megőrizve.")}
        file_tx::transact(st,&targets,&[Some(aa),Some(bb),None,None,None])?;println!("[OK] Myst IV eredeti archívumok visszaállítva.");return Ok(())
    }
    if action!="install"{bail!("Ismeretlen Myst IV művelet")}
    let aa=backup(&a,&["_v09","_v08","_v07",""])?;let bb=backup(&b,&["_v09"])?;
    let temp=tempfile::tempdir_in(st)?;let sa=temp.path().join("a");let sb=temp.path().join("b");
    let base=create(&aa,&sa,&m.base,&m,None,864)?;let patch=create(&bb,&sb,&Map::new(),&m,Some(&m.patch),1118)?;
    let olda=f::sha_file(&aa)?;let oldb=f::sha_file(&bb)?;let newa=f::sha_file(&sa)?;let newb=f::sha_file(&sb)?;
    let cur_a=f::sha_file(&a)?;let cur_b=f::sha_file(&b)?;
    if cur_a!=olda&&cur_a!=newa||cur_b!=oldb&&cur_b!=newb{bail!("Myst IV meglévő archívum nem az eredeti vagy igazolt GamesTech patch; nincs felülírás")}
    let rep=temp.path().join("report");let mark=temp.path().join("marker");let info=temp.path().join("state");
    f::atomic_write(&rep,&serde_json::to_vec_pretty(&serde_json::json!({"base_nonempty":864,"base_translated":864,"patch_nonempty":1118,"patch_translated":1118,"total_nonempty":1982,"total_translated":1982,"total_verified":1982,"coverage_percent":100.0,"ui_rows_translated":base.ui+patch.ui,"ui_mode":"ascii","data_backup":f::path_string(&aa)?,"patch_backup":f::path_string(&bb)?}))?)?;
    f::atomic_write(&mark,&serde_json::to_vec_pretty(&serde_json::json!({"data_backup":f::path_string(&aa)?,"patch_backup":f::path_string(&bb)?,"report":f::path_string(&report)?,"ui_mode":"ascii"}))?)?;
    f::atomic_write(&info,&serde_json::to_vec_pretty(&serde_json::json!({"base_sha256":newa,"patch_sha256":newb,"base_original_sha256":olda,"patch_original_sha256":oldb}))?)?;
    file_tx::transact(st,&targets,&[Some(sa),Some(sb),Some(rep),Some(mark),Some(info)])?;
    println!("[OK] Fordítás telepítve: 1982/1982 felirat visszaellenőrizve.");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;let st=f::user_state_base()?.join("GamesTech/MystIV/native").join(&f::sha_bytes(f::path_string(&g)?.as_bytes())[..16]);run_inner(action,&g,&c,&st)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_bundled_translation_maps(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_MYST4")else{return};let m=maps(&PathBuf::from(c)).unwrap();assert_eq!(m.base.len()+m.patch.len(),1982);assert!(!m.ui.is_empty()&&!m.keys.is_empty())}
    #[test]fn archive_roundtrip_and_utf16(){
        let mut b=b"ubi/b0-l".to_vec();for x in [36,1]{w32(&mut b,x).unwrap()}raw_write(&mut b,b"name").unwrap();w32(&mut b,0).unwrap();raw_write(&mut b,b"source").unwrap();w32(&mut b,1).unwrap();w32(&mut b,10).unwrap();w32(&mut b,20).unwrap();write_wstr(&mut b,"Hello").unwrap();
        let m=Maps{base:Map::from([("foo.bin|0".into(),"Árvíztűrő".into())]),patch:Map::new(),ui:Map::new(),keys:Map::new()};
        let mut d=Dir{name:vec![],dirs:vec![],files:vec![Entry{name:b"foo.bin\0".to_vec(),off:0,size:b.len()as u32,replacement:Some(b)}]};
        let mut out=Cursor::new(Vec::new());build(&mut Cursor::new(vec![]),&mut out,&mut d).unwrap();let mut r=Cursor::new(out.into_inner());let mut tree=parse(&mut r).unwrap();assert_eq!(patch(&mut r,&mut tree,&m.base,&m,None,false).unwrap().subtitle,1);
        let mut w=Cursor::new(Vec::new());build(&mut r,&mut w,&mut tree).unwrap();let mut r=Cursor::new(w.into_inner());let mut tree=parse(&mut r).unwrap();assert_eq!(patch(&mut r,&mut tree,&m.base,&m,None,true).unwrap().subtitle,1);
    }
}
