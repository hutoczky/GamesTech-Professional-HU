use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::path::{Path,PathBuf};
use crate::fs_tx as f;
const MANIFEST:&str="640bb973e5acfe294cf513e480dfda96e0f0865d22e8dbf3b2941593a8c3f3a1";
const VERSION:&str="V11.3.16 PREMIUM VIP STABLE WINDOWS + LINUX";
const CORE:[&str;4]=["spaceshipeditormenu.swf","spaceshipeditormenu.gfx","fonts_en.swf","fonts_en.gfx"];
const LEGACY:[&str;3]=["Interface/fontconfig_en.txt","Interface/GamesTechHU_Fonts.swf","Interface/GamesTechHU_Fonts_DF3.swf"];
#[derive(Deserialize)]struct Entry{path:String,size:u64,sha256:String}
#[derive(Deserialize)]struct Payload{files:Vec<Entry>}
#[derive(Clone,Serialize,Deserialize)]struct Rec{label:String,rel:String,existed:bool}
#[derive(Serialize,Deserialize)]struct Backup{game:String,my_games:String,records:Vec<Rec>}
#[derive(Serialize,Deserialize)]struct Last{game:String,my_games:String,installed:BTreeMap<String,Option<String>>,baseline_backup:String}
type Plan=BTreeMap<String,(PathBuf,Option<Vec<u8>>)>;
fn rel(s:&str)->Result<String>{let s=s.replace('\\',"/");if s.starts_with('/')||s.contains(':')||s.split('/').any(|p|p.is_empty()||p=="."||p==".."){bail!("Nem biztonságos Starfield útvonal")};Ok(s)}
fn manifest(c:&Path)->Result<Payload>{
    let bytes=fs::read(f::checked_path(c,Path::new("payload_manifest.json"))?)?;
    if f::sha_bytes(&bytes)!=MANIFEST{bail!("Starfield payload manifest SHA-256 eltérés")}
    let m:Payload=serde_json::from_slice(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes))?;
    if m.files.len()!=32{bail!("Eltérő Starfield payload fájlszám")}
    let mut seen=BTreeSet::new();for e in &m.files{let n=rel(&e.path)?;if !seen.insert(n.to_lowercase())||!(n.starts_with("Interface/")||n.starts_with("Strings/")||n.starts_with("strings/")){bail!("Eltérő Starfield payload útvonal: {n}")}
        let p=f::checked_path(&c.join("Payload/Data"),Path::new(&n))?;if fs::metadata(&p)?.len()!=e.size||f::sha_file(&p)?!=e.sha256.to_lowercase(){bail!("Starfield payload SHA-256 eltérés: {n}")}}
    let b=fs::read(c.join("Payload/Data/Interface/translate_en.txt"))?;if !b.starts_with(&[0xff,0xfe])||(b.len()-2)%2!=0{bail!("Starfield nem UTF-16 LE")}
    let t=String::from_utf16(&b[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())?;
    let mut keys=BTreeMap::new();let mut count=0;for line in t.lines().filter(|l|!l.trim().is_empty()){let(k,v)=line.split_once('\t').context("Hibás Starfield UI fordítási sor")?;if !k.starts_with('$'){bail!("Hibás Starfield UI kulcs")};keys.insert(k,v);count+=1;}
    if count!=3054||keys.len()!=3051{bail!("Starfield UI sor/kulcs eltérés")}
    for(k,v)in [("$CLASS","OSZT."),("$CONFIRM","MEGERŐSÍT"),("$ShipPower_A","A"),("$ShipPower_B","B"),("$ShipPower_C","C"),("$ShipPower_M","M")]{if keys.get(k)!=Some(&v){bail!("Starfield UI hajóosztály token eltérés")}}
    let font=fs::read_to_string(c.join("Payload/Data/Interface/fontconfig_en.txt"))?;
    for token in ["fontlib \"GamesTechHU_Fonts_DF3\"","map \"$MAIN_Font\" = \"GamesTech HU Sans\" Normal","map \"$MAIN_Font_Bold\" = \"GamesTech HU Sans\" Bold","map \"$NB_Grotesk_Bold\" = \"GamesTech HU Sans\" Bold","map \"$NB_Grotesk_Semibold\" = \"GamesTech HU Sans\" Normal","map \"$Univers_ExtraBlack_Extended\" = \"GamesTech HU Sans\" Bold","validBookChars"]{if !font.contains(token){bail!("Hiányos Starfield HU font mapping")}}
    Ok(m)
}
fn nested(a:&Path,b:&Path)->bool{a.starts_with(b)||b.starts_with(a)}
fn state()->Result<PathBuf>{if let Some(s)=std::env::var_os("GT_STARFIELD_HU_STATE"){return Ok(PathBuf::from(s))}Ok(f::user_state_base()?.join("GamesTech/StarfieldHU"))}
fn canonical_allow_missing(p:&Path)->Result<PathBuf>{
    if p.exists(){return Ok(fs::canonicalize(p)?)}
    let mut r=p;let mut parts=vec![];while !r.exists(){parts.push(r.file_name().context("Érvénytelen My Games mappa")?.to_owned());r=r.parent().context("Érvénytelen My Games mappa")?}
    let mut out=fs::canonicalize(r)?;for part in parts.into_iter().rev(){out.push(part);}Ok(out)
}
fn valid_game(g:&Path)->Result<()> {if !g.join("Starfield.exe").is_file()||!g.join("Data").is_dir(){bail!("Nem érvényes Starfield játékmappa")};f::reject_links(&g.join("Data"))?;Ok(())}
fn discover(g:&Path,st:&Path,explicit:Option<PathBuf>)->Result<PathBuf>{
    if let Some(p)=explicit{let p=canonical_allow_missing(&p)?;if nested(g,&p){bail!("My Games nem lehet a Starfield játékmappa")};return Ok(p)}
    let mut cand=BTreeMap::<PathBuf,i32>::new();
    let mut add=|p:PathBuf,score:i32|{if let Ok(p)=canonical_allow_missing(&p){if !nested(g,&p){let score=score+if p.is_dir(){1200}else{0}+if p.join("StarfieldPrefs.ini").is_file(){1800}else{0}+if p.join("StarfieldCustom.ini").is_file(){500}else{0};cand.entry(p).and_modify(|v|*v=(*v).max(score)).or_insert(score);}}};
    if let Ok(b)=fs::read(st.join("last_install.json")){if let Ok(j)=serde_json::from_slice::<serde_json::Value>(&b){if j["game"].as_str()==Some(f::path_string(g)?.as_str()){if let Some(p)=j["my_games"].as_str(){let p=PathBuf::from(p);if p.is_dir(){add(p,10000)}}}}}
    let mut prefixes=vec![];
    if let Some(p)=g.ancestors().find(|p|p.file_name().is_some_and(|n|n=="drive_c")){if let Some(p)=p.parent(){prefixes.push((p.to_owned(),9000,true))}}
    for env in ["STEAM_COMPAT_DATA_PATH","WINEPREFIX"]{if let Some(x)=std::env::var_os(env){let p=PathBuf::from(x);prefixes.push((if p.join("pfx").is_dir(){p.join("pfx")}else{p},8500,true));}}
    if let Some(sp)=g.ancestors().find(|p|p.file_name().is_some_and(|v|v=="steamapps")){prefixes.push((sp.join("compatdata/1716740/pfx"),8000,true))}
    let home=PathBuf::from(std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}).context("Hiányzó HOME")?);
    #[cfg(windows)] {add(home.join("Documents/My Games/Starfield"),8000);}
    let mut roots=vec![home.join(".steam/steam"),home.join(".local/share/Steam"),home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")];
    let re=regex::Regex::new(r#"\"path\"\s+\"([^\"\r\n]+)\""#)?;
    for s in roots.clone(){if let Ok(t)=fs::read_to_string(s.join("steamapps/libraryfolders.vdf")){for cap in re.captures_iter(&t){let p=PathBuf::from(cap[1].replace("\\\\","\\"));if p.is_dir()&&!roots.contains(&p){roots.push(p)}}}}
    for s in roots{let cr=s.join("steamapps/compatdata");prefixes.push((cr.join("1716740/pfx"),8000,true));if let Ok(entries)=fs::read_dir(cr){for e in entries.flatten().take(250){let p=e.path().join("pfx");if p.is_dir(){prefixes.push((p,5000,false))}}}}
    prefixes.push((home.join(".wine"),4000,false));
    for root in [home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),home.join(".local/share/bottles/bottles")]{if let Ok(it)=fs::read_dir(root){for e in it.flatten().take(250){if e.path().is_dir(){prefixes.push((e.path(),4500,false))}}}}
    for (p,score,create) in prefixes{let users=p.join("drive_c/users");if let Ok(it)=fs::read_dir(users){for e in it.flatten().take(256){let n=e.file_name().to_string_lossy().to_ascii_lowercase();if ["public","all users","default","default user"].contains(&n.as_str()){continue}let d=e.path().join("Documents/My Games/Starfield");if d.is_dir()||create{add(d,score+if n=="steamuser"{100}else{0})}}}}
    let p=cand.into_iter().max_by_key(|(p,s)|(*s,p.clone())).map(|(p,_)|p).context("NEED_MYGAMES: válaszd ki a Proton/Wine Documents/My Games/Starfield mappát.")?;
    f::reject_links(&p)?;Ok(p)
}
fn set_ini(text:&str,section:&str,key:&str,value:&str)->String{
    let normalized=text.replace("\r\n","\n").replace('\r',"\n");let mut lines=if text.is_empty(){vec![]}else{normalized.split('\n').map(str::to_owned).collect::<Vec<_>>()};
    let mut start=None;let mut end=lines.len();for(i,l)in lines.iter().enumerate(){let l=l.trim();if l.starts_with('[')&&l.ends_with(']'){if start.is_some(){end=i;break}if l[1..l.len()-1].eq_ignore_ascii_case(section){start=Some(i)}}}
    if let Some(s)=start{let indexes=(s+1..end).filter(|i|lines[*i].split_once('=').is_some_and(|(k,_)|k.trim().eq_ignore_ascii_case(key))).collect::<Vec<_>>();
        if let Some(first)=indexes.first(){lines[*first]=format!("{key}={value}");for i in indexes.iter().skip(1).rev(){lines.remove(*i);}}else{lines.insert(s+1,format!("{key}={value}"))}
    }else{if lines.last().is_some_and(|v|!v.is_empty()){lines.push(String::new())}lines.push(format!("[{section}]"));lines.push(format!("{key}={value}"));}
    lines.join("\r\n").trim().to_owned()+"\r\n"
}
fn ini(path:&Path)->Result<Vec<u8>>{let t=if path.exists(){f::read_text(path)?}else{String::new()};let t=set_ini(&t,"General","sLanguage","en");let t=set_ini(&t,"Archive","bInvalidateOlderFiles","1");Ok(set_ini(&t,"Archive","sResourceDataDirsFinal","").into_bytes())}
fn core(root:&Path)->Result<Vec<String>>{let d=root.join("Interface");f::reject_links(&d)?;let mut v=vec![];if d.is_dir(){for e in fs::read_dir(d)?{let e=e?;let n=e.file_name().to_string_lossy().into_owned();if CORE.contains(&n.to_ascii_lowercase().as_str()){f::reject_links(&e.path())?;if e.path().is_file(){v.push(format!("Interface/{n}"))}}}}Ok(v)}
fn dest(g:&Path,m:&Path,label:&str,n:&str)->Result<PathBuf>{let n=rel(n)?;match label{
    "GameData"=>f::checked_path(&g.join("Data"),Path::new(&n)),"DocumentsData"=>f::checked_path(&m.join("Data"),Path::new(&n)),
    "RootIni" if n=="Starfield.ini"=>f::checked_path(g,Path::new(&n)),
    "CustomIni" if n=="StarfieldCustom.ini"=>f::checked_path(m,Path::new(&n)),
    "PrefsIni" if n=="StarfieldPrefs.ini"=>f::checked_path(m,Path::new(&n)),
    _=>bail!("Érvénytelen Starfield mentési cél")
}}
fn make_plan(g:&Path,m:&Path,c:&Path,ma:&Payload)->Result<Plan>{
    let mut p=Plan::new();for label in ["GameData","DocumentsData"]{let base=if label=="GameData"{g}else{m};let mut names:BTreeSet<String>=ma.files.iter().map(|e|rel(&e.path)).collect::<Result<_>>()?;names.extend(LEGACY.map(str::to_owned));names.extend(core(&base.join("Data"))?);
        for n in names{let data=if let Some(e)=ma.files.iter().find(|e|e.path.replace('\\',"/")==n){if label=="GameData"||n.starts_with("Interface/"){Some(fs::read(f::checked_path(&c.join("Payload/Data"),Path::new(&n))?)?)}else{None}}else{None};
            p.insert(format!("{label}/{n}"),(dest(g,m,label,&n)?,data));}}
    for(label,n)in [("RootIni","Starfield.ini"),("CustomIni","StarfieldCustom.ini"),("PrefsIni","StarfieldPrefs.ini")]{let d=dest(g,m,label,n)?;let v=if label=="PrefsIni"{f::snapshot(&d)?}else{Some(ini(&d)?)};p.insert(format!("{label}/{n}"),(d,v));}
    Ok(p)
}
fn backup_path(b:&Path,label:&str,n:&str)->Result<PathBuf>{match label{"GameData"|"DocumentsData"=>f::checked_path(&b.join(label),Path::new(&rel(n)?)),_=>f::checked_path(b,Path::new(&rel(n)?))}}
fn backup(st:&Path,g:&Path,m:&Path,p:&Plan)->Result<PathBuf>{
    let base=st.join("Backups");f::reject_links(&base)?;fs::create_dir_all(&base)?;
    let b=tempfile::Builder::new().prefix("native-").tempdir_in(&base)?.keep();
    let mut records=vec![];for(k,(path,_))in p{let(label,n)=k.split_once('/').context("Érvénytelen Starfield terv")?;let before=f::snapshot(path)?;records.push(Rec{label:label.into(),rel:n.into(),existed:before.is_some()});if let Some(v)=before{f::atomic_write(&backup_path(&b,label,n)?,&v)?}}
    let meta=Backup{game:f::path_string(g)?,my_games:f::path_string(m)?,records};f::atomic_write(&b.join("backup.json"),&serde_json::to_vec_pretty(&meta)?)?;
    f::atomic_write(&st.join("latest_backup.txt"),f::path_string(&b)?.as_bytes())?;
    if !st.join("baseline_backup.txt").exists(){f::atomic_write(&st.join("baseline_backup.txt"),f::path_string(&b)?.as_bytes())?}
    Ok(b)
}
fn read_backup(st:&Path,which:&str)->Result<(PathBuf,Backup)>{
    let p=PathBuf::from(f::read_text(&st.join(which))?.trim());let b=fs::canonicalize(&p)?;let expected=fs::canonicalize(st.join("Backups"))?;
    if b.parent()!=Some(&expected){bail!("Starfield mentés nem a saját Backups mappában van")};f::reject_links(&p)?;
    let meta:Backup=serde_json::from_slice(&fs::read(f::checked_path(&b,Path::new("backup.json"))?)?)?;Ok((b,meta))
}
fn restore_plan(g:&Path,m:&Path,b:&Path,meta:&Backup)->Result<Plan>{
    if meta.game!=f::path_string(g)?||meta.my_games!=f::path_string(m)?{bail!("Más Starfield telepítés mentése; nem írjuk felül")}
    let mut p=Plan::new();for r in &meta.records{let d=dest(g,m,&r.label,&r.rel)?;let before=if r.existed{Some(f::snapshot(&backup_path(b,&r.label,&r.rel)?)?.context("Hiányzó eredeti Starfield mentés")?)}else{None};
        let k=format!("{}/{}",r.label,rel(&r.rel)?);if p.insert(k,(d,before)).is_some(){bail!("Ismételt Starfield mentési rekord")}}
    Ok(p)
}
fn verify(g:&Path,m:&Path,ma:&Payload)->Result<()>{
    for e in &ma.files{let n=rel(&e.path)?;let game=dest(g,m,"GameData",&n)?;if !game.is_file()||f::sha_file(&game)?!=e.sha256.to_lowercase(){bail!("Starfield játékfájl hiányzik/eltér: {n}")}
        if n.starts_with("Interface/"){let doc=dest(g,m,"DocumentsData",&n)?;if !doc.is_file()||f::sha_file(&doc)?!=e.sha256.to_lowercase(){bail!("Starfield Documents Interface eltér: {n}")}}}
    for base in [g,m]{if !core(&base.join("Data"))?.is_empty()||base.join("Data/Interface/GamesTechHU_Fonts.swf").exists(){bail!("Régi loose Starfield UI aktív")}}
    for p in [g.join("Starfield.ini"),m.join("StarfieldCustom.ini")]{let t=f::read_text(&p)?;for rx in [r"(?im)^\s*bInvalidateOlderFiles\s*=\s*1\s*$",r"(?im)^\s*sResourceDataDirsFinal\s*=\s*$",r"(?im)^\s*sLanguage\s*=\s*en\s*$"]{if !regex::Regex::new(rx)?.is_match(&t){bail!("Starfield INI eltérés")}}}
    println!("[OK] Starfield dual Interface, EN slot, font és natív hajóosztály-token ellenőrzés sikeres.");Ok(())
}
fn apply(st:&Path,g:&Path,m:&Path,p:&Plan,meta:Option<Vec<u8>>)->Result<()>{
    let list=st.join("native-paths.json");let names=p.keys().cloned().collect::<Vec<_>>();f::atomic_write(&list,&serde_json::to_vec(&names)?)?;
    let mut targets=p.values().map(|(x,_)|x.clone()).collect::<Vec<_>>();targets.push(st.join("native-last.json"));
    let mut vals=p.values().map(|(_,x)|x.clone()).collect::<Vec<_>>();vals.push(meta);
    let _=(g,m);f::transact(st,&targets,&vals)?;f::remove_file_safe(&list)?;Ok(())
}
fn recover(st:&Path,g:&Path,m:&Path)->Result<()>{
    let list=st.join("native-paths.json");if list.exists(){let names:Vec<String>=serde_json::from_slice(&fs::read(&list)?)?;let mut t=vec![];for n in names{let(l,n)=n.split_once('/').context("Sérült Starfield tranzakciós terv")?;t.push(dest(g,m,l,n)?)}t.push(st.join("native-last.json"));f::recover(st,&t)?;f::remove_file_safe(&list)?;}Ok(())
}
fn augment_known_absent_core(p:&mut Plan,g:&Path,m:&Path,meta:&Backup,old_same:bool)->Result<()>{
    for r in &meta.records{
        if !["GameData","DocumentsData"].contains(&r.label.as_str())||(old_same&&r.label=="DocumentsData"){continue}
        let n=rel(&r.rel)?;let Some(name)=n.strip_prefix("Interface/")else{continue};
        if !CORE.contains(&name.to_ascii_lowercase().as_str()){continue}
        let k=format!("{}/{}",r.label,n);
        #[cfg(windows)] if p.keys().any(|s|s.eq_ignore_ascii_case(&k)){continue}
        p.entry(k).or_insert((dest(g,m,&r.label,&n)?,None));
    }Ok(())
}
fn before_record(b:&Path,r:&Rec)->Result<Option<Vec<u8>>>{if r.existed{Ok(Some(f::snapshot(&backup_path(b,&r.label,&r.rel)?)?.context("Hiányzó eredeti V8.5 mentés")?))}else{Ok(None)}}
fn normalized_ini(v:&[u8])->Result<String>{let v=v.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(v);Ok(std::str::from_utf8(v)?.replace("\r\n","\n").replace('\r',"\n").trim_end_matches('\n').to_owned())}
fn known_ini(current:&Option<Vec<u8>>,before:&Option<Vec<u8>>)->Result<bool>{
    if current==before{return Ok(true)}
    let Some(now)=current else{return Ok(false)};
    let base=match before{Some(v)=>normalized_ini(v)?,None=>String::new()};
    let root=set_ini(&set_ini(&set_ini(&base,"General","sLanguage","en"),"Archive","bInvalidateOlderFiles","1"),"Archive","sResourceDataDirsFinal","");
    let custom=set_ini(&set_ini(&set_ini(&base,"Archive","bInvalidateOlderFiles","1"),"Archive","sResourceDataDirsFinal",""),"General","sLanguage","en");
    let actual=normalized_ini(now)?;Ok(actual==normalized_ini(root.as_bytes())?||actual==normalized_ini(custom.as_bytes())?)
}
fn migration_targets(st:&Path,g:&Path)->Vec<PathBuf>{vec![g.join("StarfieldCustom.ini"),g.join("StarfieldPrefs.ini"),st.join("baseline_backup.txt")]}
fn recover_v85(st:&Path,g:&Path)->Result<()>{f::recover(&st.join("native-v85-migration"),&migration_targets(st,g))}
fn migrate_v85(st:&Path,g:&Path,m:&Path,c:&Path,ma:&Payload,b:&Path,old:&Backup)->Result<()>{
    let gs=f::path_string(g)?;let ms=f::path_string(m)?;
    if old.game!=gs||old.my_games!=gs||gs==ms{bail!("Eltérő régi Starfield mentés; nincs automatikus migráció")}
    // Only the positively identified last same-path installation is eligible. A later
    // unknown Documents install could have already changed the new user's baseline.
    let last:serde_json::Value=serde_json::from_slice(&fs::read(st.join("last_install.json"))?)?;
    if last["game"].as_str()!=Some(gs.as_str())||last["my_games"].as_str()!=Some(gs.as_str()){bail!("A V8.5 azonos mappás utolsó telepítés nem igazolt")}
    let mut records=BTreeMap::new();for r in &old.records{let k=format!("{}/{}",r.label,rel(&r.rel)?);if records.insert(k,r).is_some(){bail!("Ismételt V8.5 mentési rekord")}}
    // Both old labels referenced the same Data directory and must contain equal originals.
    for (k,r)in &records{if let Some(n)=k.strip_prefix("DocumentsData/"){let other=records.get(&format!("GameData/{n}")).context("Hiányzó azonos V8.5 GameData rekord")?;if before_record(b,r)?!=before_record(b,other)?{bail!("Eltérő V8.5 kettős Data mentés")}}}
    let mut wrong=vec![];for (label,n) in [("CustomIni","StarfieldCustom.ini"),("PrefsIni","StarfieldPrefs.ini")]{
        let r=records.get(&format!("{label}/{n}")).context("Hiányzó V8.5 INI rekord")?;
        let original=before_record(b,r)?;let current=f::snapshot(&f::checked_path(g,Path::new(n))?)?;
        if !known_ini(&current,&original)?{bail!("V8.5 téves gyökér-INI külső változást tartalmaz: {n}; megőrizzük.")}
        wrong.push(original);
    }
    let mut p=make_plan(g,m,c,ma)?;augment_known_absent_core(&mut p,g,m,old,true)?;
    // Refuse to overwrite any old extra Data file that is not covered by the current
    // known payload plan unless it is already byte-identical to its original.
    for (k,r)in &records{if let Some(n)=k.strip_prefix("GameData/"){if !p.contains_key(k){
        let now=f::snapshot(&f::checked_path(&g.join("Data"),Path::new(n))?)?;
        if now!=before_record(b,r)?{bail!("Ismeretlen régi V8.5 extra fájl: {n}; minden mentés megőrizve.")}
    }}}
    let base=st.join("Backups");let draft=tempfile::Builder::new().prefix("native-v85-baseline-").tempdir_in(&base)?;let migrated=draft.path().to_owned();
    let mut next=vec![];
    for (k,(dst,desired))in &p{
        let (label,n)=k.split_once('/').context("Hibás migrációs terv")?;
        let current=f::snapshot(dst)?;
        let original=if ["GameData","RootIni"].contains(&label){
            if let Some(record)=records.get(k){
                let prior=before_record(b,record)?;
                let verified=if label=="RootIni"{known_ini(&current,&prior)?}else{current==prior||&current==desired};
                if !verified{bail!("Ismeretlen V8.5 aktuális fájl: {k}; nincs módosítás.")}
                prior
            }else{
                // No legacy backup for an already-translated path: original cannot be inferred.
                if current.is_some()&&&current==desired{bail!("V8.5 eredeti mentés hiányzik: {k}")}
                current
            }
        }else{current};
        next.push(Rec{label:label.into(),rel:n.into(),existed:original.is_some()});
        if let Some(bytes)=original{f::atomic_write(&backup_path(&migrated,label,n)?,&bytes)?}
    }
    let meta=Backup{game:gs,my_games:ms,records:next};f::atomic_write(&migrated.join("backup.json"),&serde_json::to_vec_pretty(&meta)?)?;
    // The old baseline remains untouched and independently discoverable.
    f::atomic_write(&migrated.join("legacy-source.txt"),f::path_string(b)?.as_bytes())?;
    let migrated=draft.keep();wrong.push(Some(f::path_string(&migrated)?.into_bytes()));
    let journal=st.join("native-v85-migration");f::reject_links(&journal)?;fs::create_dir_all(&journal)?;
    f::transact(&journal,&migration_targets(st,g),&wrong)?;
    println!("[OK] V8.5 téves My Games gyökér-INI-k ellenőrzött visszaállítása és eredeti mentés migráció. Régi és új mentés megőrizve.");
    Ok(())
}
fn operate(action:&str,g:&Path,m:&Path,c:&Path,st:&Path)->Result<()>{
    valid_game(g)?;if nested(g,m){bail!("My Games nem lehet a játék könyvtára")}f::reject_links(m)?;
    let ma=manifest(c)?;let _lock=f::state_lock(st)?;recover_v85(st,g)?;recover(st,g,m)?;
    if action=="diagnostics"{return verify(g,m,&ma)}
    if action=="restore"{
        let which=if st.join("baseline_backup.txt").exists(){"baseline_backup.txt"}else{"latest_backup.txt"};let (b,old)=read_backup(st,which)?;let p=restore_plan(g,m,&b,&old)?;
        if let Ok(v)=fs::read(st.join("native-last.json")){let last:Last=serde_json::from_slice(&v)?;
            if last.game!=f::path_string(g)?||last.my_games!=f::path_string(m)?{bail!("Másik Starfield telepítés")}
            for(k,h)in last.installed{let(l,n)=k.split_once('/').context("Sérült Starfield állapot")?;let d=dest(g,m,l,n)?;let actual=if d.exists(){Some(f::sha_file(&d)?)}else{None};if actual!=h{bail!("Starfield külső módosítás; mentés megőrizve: {k}")}}
        }else{verify(g,m,&ma).context("Korábbi Starfield telepítés nem igazolt; mentés változatlan.")?}
        apply(st,g,m,&p,None)?;println!("[OK] Starfield eredeti baseline visszaállítva.");return Ok(())
    }
    if !["install","clean","repair","update"].contains(&action){bail!("Ismeretlen Starfield művelet")}
    // Never install over an incompatible legacy baseline: otherwise a successful install
    // would retain an unusable restore pointer. Preserve the existing V8.5 baseline.
    if st.join("baseline_backup.txt").exists(){let (b,prior)=read_backup(st,"baseline_backup.txt")?;
        if prior.game!=f::path_string(g)?||prior.my_games!=f::path_string(m)?{
            migrate_v85(st,g,m,c,&ma,&b,&prior)?;
        }
    }
    let mut p=make_plan(g,m,c,&ma)?;
    if st.join("baseline_backup.txt").exists(){let (_,prior)=read_backup(st,"baseline_backup.txt")?;augment_known_absent_core(&mut p,g,m,&prior,false)?;}
    let b=backup(st,g,m,&p)?;
    let base=f::read_text(&st.join("baseline_backup.txt"))?;
    let installed=p.iter().map(|(k,(_,v))|(k.clone(),v.as_ref().map(|b|f::sha_bytes(b)))).collect();
    let last=Last{game:f::path_string(g)?,my_games:f::path_string(m)?,installed,baseline_backup:base.trim().into()};
    apply(st,g,m,&p,Some(serde_json::to_vec_pretty(&last)?))?;
    f::atomic_write(&st.join("last_install.json"),&serde_json::to_vec_pretty(&serde_json::json!({"version":VERSION,"game":f::path_string(g)?,"my_games":f::path_string(m)?,"payload_files":ma.files.len(),"backup":f::path_string(&b)?,"baseline_backup":base.trim(),"install_strategy":"GAME_DATA + DUAL_INTERFACE + ROOT_INI + CUSTOM_INI + EN_SLOT"}))?)?;
    verify(g,m,&ma)?;println!("[OK] Fordítás telepítve");Ok(())
}
pub fn run(action:&str,game:PathBuf,component:PathBuf,my_games:Option<PathBuf>)->Result<()>{
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;let st=state()?;let m=discover(&g,&st,my_games)?;operate(action,&g,&m,&c,&st)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_v85_same_path_baseline_migration_and_foreign_ini_guard(){
        let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_STARFIELD")else{return};let c=PathBuf::from(c);let d=tempfile::tempdir().unwrap();
        let g=d.path().join("game");let m=d.path().join("Documents/My Games/Starfield");let st=d.path().join("state");fs::create_dir_all(g.join("Data/Interface")).unwrap();fs::create_dir_all(&m).unwrap();fs::create_dir_all(&st).unwrap();
        fs::write(g.join("Starfield.exe"),b"fixture").unwrap();fs::write(g.join("Data/Interface/fonts_en.swf"),b"original font").unwrap();fs::write(g.join("Starfield.ini"),b"[General]\nsLanguage=de\n").unwrap();fs::write(g.join("StarfieldCustom.ini"),b"[Original]\nx=1\n").unwrap();
        fs::write(m.join("StarfieldCustom.ini"),b"[ActualUser]\ny=2\n").unwrap();
        let ma=manifest(&c).unwrap();let old_plan=make_plan(&g,&g,&c,&ma).unwrap();let old=backup(&st,&g,&g,&old_plan).unwrap();
        // Simulate the known exact same-path legacy payload without invoking its old interpreter.
        for(k,(path,v))in &old_plan{if k.starts_with("DocumentsData/"){continue}match v{Some(bytes)=>f::atomic_write(path,bytes).unwrap(),None=>f::remove_file_safe(path).unwrap()}}
        f::atomic_write(&st.join("last_install.json"),&serde_json::to_vec_pretty(&serde_json::json!({"game":f::path_string(&g).unwrap(),"my_games":f::path_string(&g).unwrap(),"version":"V8.5 fixture"})).unwrap()).unwrap();
        let wrong=g.join("StarfieldCustom.ini");let expected=fs::read(&wrong).unwrap();
        fs::write(&wrong,b"foreign modification must survive").unwrap();assert!(operate("install",&g,&m,&c,&st).is_err());assert_eq!(fs::read(&wrong).unwrap(),b"foreign modification must survive");
        assert_eq!(f::read_text(&st.join("baseline_backup.txt")).unwrap(),f::path_string(&old).unwrap());
        fs::write(&wrong,&expected).unwrap();operate("install",&g,&m,&c,&st).unwrap();
        assert_eq!(fs::read(&wrong).unwrap(),b"[Original]\nx=1\n");assert!(old.join("backup.json").is_file());assert_ne!(f::read_text(&st.join("baseline_backup.txt")).unwrap(),f::path_string(&old).unwrap());
        operate("restore",&g,&m,&c,&st).unwrap();assert_eq!(fs::read(g.join("Data/Interface/fonts_en.swf")).unwrap(),b"original font");assert_eq!(fs::read(g.join("Starfield.ini")).unwrap(),b"[General]\nsLanguage=de\n");assert_eq!(fs::read(m.join("StarfieldCustom.ini")).unwrap(),b"[ActualUser]\ny=2\n");
    }
    #[test]fn ini_preserves_other_and_dedupes(){let t=set_ini("[General]\nsLanguage=de\n sLanguage=fr\n[Other]\nfoo=bar","General","sLanguage","en");assert_eq!(t.matches("sLanguage=").count(),1);assert!(t.contains("sLanguage=en"));assert!(t.contains("foo=bar"))}
    #[test]fn exact_bundled_starfield_roundtrip(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_STARFIELD")else{return};let c=PathBuf::from(c);let d=tempfile::tempdir().unwrap();let g=d.path().join("game");let m=d.path().join("Documents/My Games/Starfield");let st=d.path().join("state");fs::create_dir_all(g.join("Data/Interface")).unwrap();fs::create_dir_all(&m).unwrap();fs::write(g.join("Starfield.exe"),b"fixture").unwrap();fs::write(g.join("Data/Interface/fonts_en.swf"),b"old font").unwrap();fs::write(g.join("Starfield.ini"),b"[General]\nsLanguage=de\n").unwrap();operate("install",&g,&m,&c,&st).unwrap();operate("diagnostics",&g,&m,&c,&st).unwrap();assert!(!g.join("Data/Interface/fonts_en.swf").exists());operate("restore",&g,&m,&c,&st).unwrap();assert_eq!(fs::read(g.join("Data/Interface/fonts_en.swf")).unwrap(),b"old font");assert_eq!(fs::read(g.join("Starfield.ini")).unwrap(),b"[General]\nsLanguage=de\n");}
}
