//! Offline deterministic Scrap Mechanic translation memory and structure-preserving edits.
use anyhow::{bail,Context,Result};
use std::collections::{BTreeMap,BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use crate::fs_tx as f;
type Map=BTreeMap<String,String>;
const ORIGINAL:&str="481101044f1b6d9e2ad03a14af82625f070468c3f0532f3e6189285dff988d19";
const TRANSLATED:&str="ddcb0b5c97d48ce290a2224da47eb59a41188c00e4d320facebec3f12b49f282";
fn patterns()->&'static Vec<regex::Regex>{static R:OnceLock<Vec<regex::Regex>>=OnceLock::new();R.get_or_init(||[r"%[-+0-9.#]*[A-Za-z]",r"\{[^{}]+\}",r"#[0-9A-Fa-f]{6}",r"\\[nrt]",r"\$[A-Za-z_][A-Za-z0-9_]*",r"</?[A-Za-z][A-Za-z0-9]*\s*/?>",r"<[A-Za-z][A-Za-z0-9]*\s+[^<>]*=[^<>]*>"].iter().map(|r|regex::Regex::new(r).unwrap()).collect())}
fn tokens(s:&str)->BTreeMap<String,usize>{
    let mut m=BTreeMap::new();for r in patterns(){for t in r.find_iter(s){*m.entry(t.as_str().to_owned()).or_default()+=1}}
    static SLASH:OnceLock<regex::Regex>=OnceLock::new();let re=SLASH.get_or_init(||regex::Regex::new(r"/[A-Za-z][A-Za-z0-9_-]*").unwrap());for t in re.find_iter(s){if t.start()==0||!s.as_bytes()[t.start()-1].is_ascii_alphanumeric()&&s.as_bytes()[t.start()-1]!=b'_'{*m.entry(t.as_str().to_owned()).or_default()+=1}}
    m
}
fn valid(a:&str,b:&str)->bool{!b.trim().is_empty()&&tokens(a)==tokens(b)&&b.chars().count()<=180usize.max(a.chars().count()*5+80)&&(!b.trim_start().starts_with("\x60\x60\x60")||a.trim_start().starts_with(['{','[']))}
fn alias(a:&str,b:&str)->Vec<(String,String)>{
    let mut v=vec![(a.into(),b.into())];let collapse=|s:&str|s.replace("\\\\n","\\n").replace("\\\\t","\\t").replace("\\\\r","\\r");
    let (a1,b1)=(collapse(a),collapse(b));if (a1.as_str(),b1.as_str())!=(a,b)&&valid(&a1,&b1){v.push((a1.clone(),b1.clone()))}
    let controls=|s:&str|s.replace("\\n","\n").replace("\\t","\t").replace("\\r","\r");let(a2,b2)=(controls(&a1),controls(&b1));if !v.contains(&(a2.clone(),b2.clone()))&&valid(&a2,&b2){v.push((a2,b2))}
    v
}
pub struct Memory{exact:Map,fold:Map}
fn fold(s:&str)->String{s.to_lowercase().replace('ß',"ss").replace('ς',"σ")}
fn load_data(c:&Path)->Result<(String,String)>{
    let p=f::checked_path(c,Path::new("data/ORIGINAL.txt"))?;let q=f::checked_path(c,Path::new("data/TRANSLATED.txt"))?;
    if f::sha_file(&p)?!=ORIGINAL||f::sha_file(&q)?!=TRANSLATED{bail!("Scrap fordítási memória SHA-256 eltérés")}Ok((f::read_text(&p)?,f::read_text(&q)?))
}
pub fn load(c:&Path,learned_root:Option<&Path>)->Result<Memory>{
    let (a,b)=load_data(c)?;let av=a.lines().collect::<Vec<_>>();let bv=b.lines().collect::<Vec<_>>();
    if av.len()!=bv.len(){bail!("Scrap memória sorszám eltérés")}
    let mut order=vec![];let mut grouped=BTreeMap::<String,Vec<String>>::new();
    for(a,b)in av.into_iter().zip(bv){if !a.is_empty()&&!b.is_empty(){if !grouped.contains_key(a){order.push(a.to_owned())}grouped.entry(a.into()).or_default().push(b.into())}}
    let mut selected=vec![];
    for a in order{let values=&grouped[&a];let mut counts=BTreeMap::new();for v in values{*counts.entry(v).or_insert(0usize)+=1}let max=counts.values().max().copied().unwrap_or(0);let chosen=values.iter().rev().find(|v|counts[v]==max).unwrap().clone();selected.push((a,chosen));}
    let fixes=[("Jump","Ugrás"),("Lemonium","Citromium"),("LEMONIUM","CITROMIUM"),("Sawbot","Fűrészbot"),("Craftbot","Barkácsbot"),("Dressbot","Öltöztetőbot"),("Refinebot","Finomítóbot"),("Crushbot","Zúzóbot"),("Prospectorbot","Kutatóbot"),("Lift","Emelő"),("LIMIT","KORLÁT")];
    for(a,b)in fixes{if let Some(row)=selected.iter_mut().find(|(x,_)|x==a){row.1=b.into()}else{selected.push((a.into(),b.into()))}}
    let mut exact=Map::new();let mut order=vec![];
    for(a,b)in selected{for(a,b)in alias(&a,&b){if valid(&a,&b){if !exact.contains_key(&a){order.push(a.clone())}exact.insert(a,b);}}}
    if let Some(root)=learned_root{
        let mut learned=Map::new();for n in ["translation-memory-v4.json","translation-memory-learned.json"]{let p=f::checked_path(root,Path::new(n))?;if p.is_file(){let v:serde_json::Value=serde_json::from_slice(&fs::read(p)?)?;let obj=v.get("translations").unwrap_or(&v).as_object();if let Some(obj)=obj{for(a,b)in obj{if let Some(b)=b.as_str(){if valid(a,b)&&a.trim()!=b.trim(){learned.insert(a.clone(),b.into());}}}}}}
        for(a,b)in learned{if !exact.contains_key(&a){for(a,b)in alias(&a,&b){if !exact.contains_key(&a){order.push(a.clone());exact.insert(a,b);}}}}
    }
    for(a,b)in [("Output Device","Hangkimeneti eszköz"),("No output devices","Nem található hangkimeneti eszköz"),("OUTPUT","KIMENET")]{if !exact.contains_key(a){order.push(a.into())}exact.insert(a.into(),b.into());}
    let mut folded=Map::new();for k in order{folded.insert(fold(&k),exact[&k].clone());}Ok(Memory{exact,fold:folded})
}
fn hint(s:&str)->bool{static R:OnceLock<regex::Regex>=OnceLock::new();R.get_or_init(||regex::Regex::new(r"(?i)\b(?:the|and|or|you|your|to|of|is|are|this|that|press|click|build|use|open|close|new|load|save|exit|settings|inventory|quest|challenge|creative|survival|warehouse|mechanic|craft|connect|start|continue|back|cancel|apply|select|find|reach|deliver|destroy|collect|place|remove|enter|leave|mission|objective|warning|error|failed|enabled|disabled)\b").unwrap()).is_match(s)}
fn pending(s:&str,key:&str)->bool{
    let t=s.trim();if t.chars().count()<2||t.chars().count()>2200||t.chars().any(|c|"áéíóöőúüűÁÉÍÓÖŐÚÜŰ".contains(c))||!t.bytes().any(|c|c.is_ascii_alphabetic()){return false}
    static TECH:OnceLock<Vec<regex::Regex>>=OnceLock::new();let tech=TECH.get_or_init(||[r"^[0-9a-fA-F-]{20,}$",r"(?:^|[/\\])[^ ]+\.[A-Za-z0-9]{1,6}$",r"^[A-Za-z0-9_.:/\\$-]+$"].iter().map(|r|regex::Regex::new(r).unwrap()).collect());
    if tech[0].is_match(t)||tech[1].is_match(t)||tech[2].is_match(t)&&!hint(t){return false}
    let k=key.to_lowercase();if ["uuid","id","guid","path","file","filename","sound","effect","animation","texture","icon","mesh","resource","script","key","tag","type","class","asset","material","shape","joint","color","colour"].contains(&k.as_str()){return false}
    ["text","title","uppercasetitle","description","name","value","caption","label","message","tooltip","hint","question","answer","dialogue","dialog","subtitle","body","objective","task","header","content","reply","response","option","displayname","info","help","notification","prompt","button","placeholder","summary","location","line","bark","speakertext","questtext","objectivetext","display_text","displaytext"].contains(&k.as_str())||hint(t)||t.split_whitespace().count()>=3||t.ends_with(['.','!','?'])&&t.contains(' ')
}
impl Memory{
    fn translate(&self,s:&str,key:&str,missing:&mut BTreeSet<String>)->String{
        if let Some(t)=self.exact.get(s){return t.clone()}
        if let Some(t)=self.fold.get(&fold(s)){let uppercase=s.chars().any(|c|c.is_uppercase())&&!s.chars().any(|c|c.is_lowercase());return if uppercase{t.to_uppercase()}else{t.clone()}}
        if pending(s,key){missing.insert(s.to_owned());}s.into()
    }
}
fn json_tokens(s:&str)->Result<Vec<(usize,usize,String)>>{
    let bytes=s.as_bytes();let mut i=0;let mut out=vec![];
    while i<bytes.len(){
        if bytes[i..].starts_with(b"//"){i=bytes[i..].iter().position(|v|*v==b'\n').map(|x|i+x+1).unwrap_or(bytes.len());continue}
        if bytes[i..].starts_with(b"/*"){i=bytes[i+2..].windows(2).position(|v|v==b"*/").map(|x|i+x+4).unwrap_or(bytes.len());continue}
        if bytes[i]==b'"'{let start=i;i+=1;let mut closed=false;while i<bytes.len(){if bytes[i]==b'\\'{i+=2;continue}if bytes[i]==b'"'{i+=1;closed=true;break}i+=1}
            if !closed{bail!("Hiányos Scrap JSONC string")};let token=&s[start..i];let decoded=serde_json::from_str::<String>(token).unwrap_or_else(|_|token[1..token.len()-1].replace("\\\"","\"").replace("\\n","\n").replace("\\\\","\\"));out.push((start,i,decoded));continue}
        i+=1;
    }Ok(out)
}
fn signature(s:&str)->Result<String>{let mut o=String::new();let mut prev=0;for(start,end,_)in json_tokens(s)?{o.push_str(&s[prev..start]);o.push_str("\"\"");prev=end;}o.push_str(&s[prev..]);Ok(o)}
fn jsonish(s:&str,tm:&Memory,missing:&mut BTreeSet<String>)->Result<(String,usize)>{
    let mut key=String::new();let mut repl=vec![];
    for(start,end,v)in json_tokens(s)?{let after=s[end..].chars().find(|c|!c.is_whitespace());let before=s[..start].chars().rev().find(|c|!c.is_whitespace());if after==Some(':'){key=v;continue}
        if matches!(before,Some(':'|'['|',')){let mut t=tm.translate(&v,&key,missing);if key.eq_ignore_ascii_case("uppercasetitle")&&t!=v{t=t.to_uppercase()}if t!=v{repl.push((start,end,serde_json::to_string(&t)?));}}
    }
    let count=repl.len();let mut out=s.to_owned();for(start,end,v)in repl.into_iter().rev(){out.replace_range(start..end,&v)}if signature(s)?!=signature(&out)?{bail!("Scrap JSONC szerkezet eltérés")}Ok((out,count))
}
fn txt(s:&str,tm:&Memory,missing:&mut BTreeSet<String>)->(String,usize){
    static R:OnceLock<regex::Regex>=OnceLock::new();let re=R.get_or_init(||regex::Regex::new(r"^(\s*)(\S+)(\s+)(.*)$").unwrap());
    let mut out=String::new();let mut count=0;for line in s.split_inclusive('\n'){let core=line.trim_end_matches('\n').strip_suffix('\r').unwrap_or(line.trim_end_matches('\n'));let eol=&line[core.len()..];
        if let Some(cap)=re.captures(core){let key=&cap[2];if !key.starts_with('#')&&!key.starts_with("//")&&!key.starts_with("---"){let v=&cap[4];let t=tm.translate(v,key,missing);if t!=v{count+=1}out.push_str(&cap[1]);out.push_str(key);out.push_str(&cap[3]);out.push_str(&t);out.push_str(eol);continue}}
        out.push_str(line);
    }(out,count)
}
fn html(s:&str,tm:&Memory,missing:&mut BTreeSet<String>)->(String,usize){
    static R:OnceLock<regex::Regex>=OnceLock::new();let re=R.get_or_init(||regex::Regex::new(r">([^<>]+)<").unwrap());let mut count=0;let mut out=String::new();let mut last=0;
    for cap in re.captures_iter(s){let all=cap.get(0).unwrap();out.push_str(&s[last..all.start()]);let raw=&cap[1];let trim=raw.trim();let src=html_escape::decode_html_entities(trim);let t=tm.translate(&src,"text",missing);
        if t!=src{count+=1;out.push('>');out.push_str(&raw[..raw.len()-raw.trim_start().len()]);out.push_str(&html_escape::encode_text(&t));out.push_str(&raw[raw.trim_end().len()..]);out.push('<');}else{out.push_str(all.as_str())}last=all.end();}
    out.push_str(&s[last..]);(out,count)
}
pub fn render(data:&[u8],ext:&str,tm:&Memory)->Result<(Vec<u8>,Vec<String>,usize)>{
    let bom=data.starts_with(&[0xef,0xbb,0xbf]);let text=std::str::from_utf8(if bom{&data[3..]}else{data})?;let mut missing=BTreeSet::new();
    let (out,count)=match ext{ "txt"=>txt(text,tm,&mut missing),"json"=>jsonish(text,tm,&mut missing)?,"html"|"htm"=>html(text,tm,&mut missing),_=>bail!("Nem támogatott Scrap nyelvi fájl")};
    let mut b=if bom{vec![0xef,0xbb,0xbf]}else{vec![]};b.extend_from_slice(out.as_bytes());Ok((b,missing.into_iter().collect(),count))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn placeholders_and_jsonc_structure(){
        assert!(!valid("Press %s {1}","Nyomd meg {2}"));let mem=Memory{exact:Map::from([("New game".into(),"Új játék".into()),("Press %s".into(),"Nyomd meg %s".into())]),fold:Map::new()};
        let raw=b"\xef\xbb\xbf{\n// \"New game\"\n\"title\": \"New game\", \"label\":\"Press %s\"}";let(out,_,n)=render(raw,"json",&mem).unwrap();assert_eq!(n,2);assert!(out.starts_with(&[0xef,0xbb,0xbf]));let t=String::from_utf8(out).unwrap();assert!(t.contains("// \"New game\"")&&t.contains("Új játék")&&t.contains("Nyomd meg %s"));
    }
    #[test]fn exact_bundled_memory(){let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_SCRAP")else{return};let mem=load(&std::path::PathBuf::from(c),None).unwrap();assert_eq!(mem.exact["Sawbot"],"Fűrészbot");assert!(mem.exact.len()>3000);}
}
