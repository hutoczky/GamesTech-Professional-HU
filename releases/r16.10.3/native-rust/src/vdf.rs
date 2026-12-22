use anyhow::{bail,Context,Result};
use std::path::Path;
#[derive(Clone,Debug)]
pub enum Value{String(String),Map(Vec<(String,Value)>)}
impl Value{
    pub fn fields(&self,k:&str)->Result<Option<&Value>>{
        let Self::Map(m)=self else{bail!("Érvénytelen Steam manifest objektum")};
        let mut v=m.iter().filter(|(key,_)|key.eq_ignore_ascii_case(k)).map(|(_,v)|v);
        let value=v.next();if v.next().is_some(){bail!("Többszörös Steam manifest mező: {k}")}Ok(value)
    }
    pub fn text(&self,key:&str)->Result<Option<&str>>{
        match self.fields(key)?{None=>Ok(None),Some(Self::String(v))=>Ok(Some(v)),Some(_)=>bail!("Érvénytelen Steam manifest mező: {key}")}
    }
}
enum Token{Open,Close,Str(String)}
fn lex(s:&str)->Result<Vec<Token>>{
    let mut chars=s.trim_start_matches('\u{feff}').chars().peekable();let mut out=Vec::new();
    while let Some(c)=chars.next(){
        match c{
            c if c.is_whitespace()=>{},
            '{'=>out.push(Token::Open),'}'=>out.push(Token::Close),
            '/' if chars.peek()==Some(&'/')=>{chars.next();for x in chars.by_ref(){if x=='\n'{break}}},
            '"'=>{
                let mut v=String::new();let mut closed=false;
                while let Some(x)=chars.next(){if x=='"'{closed=true;break}if x=='\\'{match chars.next(){Some('"')=>v.push('"'),Some('\\')=>v.push('\\'),Some(y)=>{v.push('\\');v.push(y)},None=>bail!("Befejezetlen Steam manifest")}}else{v.push(x)}}
                if !closed{bail!("Befejezetlen Steam manifest szöveg")}out.push(Token::Str(v));
            }
            c=>{let mut v=String::from(c);while let Some(x)=chars.peek(){if x.is_whitespace()||*x=='{'||*x=='}'||*x=='"'{break}v.push(chars.next().unwrap());}out.push(Token::Str(v));}
        }
        if out.len()>100_000{bail!("Túl nagy Steam manifest")}
    }
    Ok(out)
}
fn parse_map(tokens:&mut std::iter::Peekable<std::vec::IntoIter<Token>>,nested:bool,depth:usize)->Result<Value>{
    if depth>64{bail!("Túl mély Steam manifest")}
    let mut map=Vec::new();
    loop {
        match tokens.next(){
            None=>{if nested{bail!("Befejezetlen Steam manifest objektum")}break},
            Some(Token::Close)=>{if !nested{bail!("Érvénytelen Steam manifest zárójel")}break},
            Some(Token::Str(k))=>{let val=match tokens.next(){
                Some(Token::Str(s))=>Value::String(s),
                Some(Token::Open)=>parse_map(tokens,true,depth+1)?,
                _=>bail!("Hiányzó Steam manifest érték: {k}")
            };map.push((k,val));},
            _=>bail!("Érvénytelen Steam manifest szerkezet")
        }
    }
    Ok(Value::Map(map))
}
pub fn parse(s:&str)->Result<Value>{parse_map(&mut lex(s)?.into_iter().peekable(),false,0)}
pub fn appstate(path:&Path)->Result<Value>{
    crate::fs_tx::reject_links(path)?;
    if std::fs::metadata(path)?.len()>8*1024*1024{bail!("Túl nagy Steam manifest")}
    let p=parse(&crate::fs_tx::read_text(path)?)?;
    Ok(p.fields("AppState")?.context("Steam AppState blokk nem található")?.clone())
}
#[cfg(test)]mod tests{
    #[test]fn no_duplicate_fields(){let ok=super::parse("\"AppState\" { \"appid\" \"1172710\" \"InstalledDepots\" { \"1172711\" { \"manifest\" \"42\" }} }").unwrap();let a=ok.fields("AppState").unwrap().unwrap();assert_eq!(a.text("appid").unwrap(),Some("1172710"));assert_eq!(a.fields("InstalledDepots").unwrap().unwrap().fields("1172711").unwrap().unwrap().text("manifest").unwrap(),Some("42"));let bad=super::parse("\"AppState\"{\"appid\"\"1\"\"AppID\"\"2\"}").unwrap();assert!(bad.fields("AppState").unwrap().unwrap().text("appid").is_err());}
}
