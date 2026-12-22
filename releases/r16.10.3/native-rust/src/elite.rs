//! Isolated compatibility adapter for the explicitly approved, unchanged Elite
//! third-party executable. This is the only embedded interpreter exception.
use anyhow::{bail,Context,Result};
use std::fs;
use std::path::{Path,PathBuf};
use std::process::Command;
use crate::fs_tx as f;
const EXE:&str="Elite_Dangerous_Magyar.exe";
const HASH:&str="e2c786635651cf88a18963e8bc20353fc96866601eabce716762b07064688d20";
const DATA:[(&str,&str);4]=[
("elite-dangerous-odyssey-64/TRANSLATED.txt","299f90d1c4885befd3aa56730d83fa26796f2290c2196e70621fea729fc95948"),
("elite-dangerous-odyssey-64/ORIGINAL.txt","e2f031148180ffe491f1be4a270431bafd477793e486f77c075516e8729d0fa4"),
("elite-dangerous-64/TRANSLATED.txt","ac015a03552534758c6daa50e043c4eb90f471cbbb6745dc0638823c41a09a6c"),
("elite-dangerous-64/ORIGINAL.txt","ca1c775cf739605cb7edac9ea1210f2bd65febbb73c47eb8d63bb7873f3d0a66")];
pub fn verify(c:&Path)->Result<PathBuf>{
    let p=f::checked_path(c,Path::new(EXE))?;if f::sha_file(&p)?!=HASH{bail!("Elite legacy executable SHA-256 eltérés")}
    for(n,h)in DATA{let p=f::checked_path(&c.join("data"),Path::new(n))?;if f::sha_file(&p)?!=h{bail!("Elite fordítási adat SHA-256 eltérés: {n}")}}
    Ok(p)
}
fn mode(action:&str)->Result<&'static str>{match action{"install"=>Ok("patch"),"diagnostics"=>Ok("status"),"restore"=>Ok("restore"),_=>bail!("Ismeretlen Elite művelet")}}
#[cfg(unix)]fn winpath(p:&Path)->Result<String>{let s=f::path_string(p)?;if !s.starts_with('/')||s.contains('\\'){bail!("Érvénytelen Wine játékútvonal")}Ok(format!("Z:{}",s.replace('/',"\\")))}
fn args(action:&str,g:&Path,d:&Path,b:&Path)->Result<Vec<String>>{
    #[cfg(windows)] let path=|p:&Path|f::path_string(p);
    #[cfg(unix)] let path=|p:&Path|winpath(p);
    Ok(vec![mode(action)?.into(),"--game".into(),path(g)?,"--dir".into(),path(d)?,"--backup".into(),path(b)?,"--yes".into()])
}
#[cfg(unix)]
fn executable(name:&str)->Option<PathBuf>{use std::os::unix::fs::PermissionsExt;std::env::var_os("PATH").into_iter().flat_map(|v|std::env::split_paths(&v).collect::<Vec<_>>()).map(|p|p.join(name)).find(|x|fs::metadata(x).is_ok_and(|m|m.is_file()&&m.permissions().mode()&0o111!=0))}
#[cfg(unix)]
fn runtime(exe:&Path,prefix:&Path,home:&Path)->Result<Command>{
    use std::os::unix::fs::PermissionsExt;
    let mut candidates=vec![];
    for (root,filter) in [(home.join(".local/share/Steam/steamapps/common"),true),(home.join(".steam/root/steamapps/common"),true),(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common"),true),(home.join(".steam/root/compatibilitytools.d"),false),(home.join(".local/share/Steam/compatibilitytools.d"),false)]{
        let mut p=vec![];if let Ok(it)=fs::read_dir(root){for e in it.flatten().take(500){if filter&&!e.file_name().to_string_lossy().starts_with("Proton"){continue}let path=e.path().join("proton");if fs::metadata(&path).is_ok_and(|m|m.is_file()&&m.permissions().mode()&0o111!=0){p.push(path)}}}p.sort();candidates.extend(p);
    }
    let proton=if let Some(p)=candidates.pop(){p}else{
        // Already installed Wine remains an existing legacy compatibility route; never install it.
        if let Some(w)=executable("wine64").or_else(||executable("wine")){let mut c=Command::new(w);c.arg(exe).env("WINEPREFIX",prefix).env("WINEDEBUG","-all");return Ok(c)}
        bail!("Az Elite örökölt patcheréhez meglévő Steam Proton kompatibilitási környezet szükséges. A HUB nem telepít külön programot.")
    };
    let steamroot=if home.join(".local/share/Steam").is_dir(){home.join(".local/share/Steam")}else{home.join(".steam/root")};
    let compat=prefix.join("proton");f::reject_links(&compat)?;fs::create_dir_all(&compat)?;
    let mut c=Command::new(proton);c.arg("run").arg(exe).env("STEAM_COMPAT_CLIENT_INSTALL_PATH",steamroot).env("STEAM_COMPAT_DATA_PATH",compat).env("PROTON_LOG","0");Ok(c)
}
#[cfg(windows)]
fn supported_codepage(cp:u32)->bool{matches!(cp,1250|65001)}
#[cfg(windows)]
fn windows_preflight()->Result<u32>{
    let cp=unsafe{windows_sys::Win32::Globalization::GetACP()};
    if !supported_codepage(cp){bail!("Elite Dangerous örökölt patcher: ez a Windows ANSI kódlap ({cp}) nem támogatott. A változatlan külső program csak magyar CP1250 vagy UTF-8 (65001) környezetben próbálható. Nem módosítjuk a rendszert vagy a játékfájlokat. A többi HUB-profil változatlan.")}
    Ok(cp)
}
#[cfg(windows)]
fn legacy_windows_process(exe:&Path,cwd:&Path,args:&[String],cp:u32)->Result<u32>{
    use std::os::windows::process::CommandExt;use std::io::{Read,Write};use std::process::Stdio;
    let mut child=Command::new(exe).args(args).current_dir(cwd).creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    fn drain<R:Read>(mut src:R,cp:u32,err:bool)->Result<()>{
        let mut b=[0u8;8192];loop{let n=src.read(&mut b)?;if n==0{break}
            // CP1250 is single byte. UTF-8 remains raw and therefore split codepoints
            // across pipe reads are not altered. Neither path changes the system locale.
            let decoded=if cp==1250{Some(encoding_rs::WINDOWS_1250.decode_without_bom_handling(&b[..n]).0)}else{None};
            let bytes=decoded.as_ref().map(|s|s.as_bytes()).unwrap_or(&b[..n]);
            if err{let mut o=std::io::stderr().lock();let _=o.write_all(bytes);let _=o.flush();}else{let mut o=std::io::stdout().lock();let _=o.write_all(bytes);let _=o.flush();}
        }Ok(())
    }
    let out=child.stdout.take().context("Hiányzó Elite stdout")?;let err=child.stderr.take().context("Hiányzó Elite stderr")?;
    let a=std::thread::spawn(move||drain(out,cp,false));let b=std::thread::spawn(move||drain(err,cp,true));
    let status=child.wait()?;a.join().map_err(|_|anyhow::anyhow!("Elite stdout megszakadt"))??;b.join().map_err(|_|anyhow::anyhow!("Elite stderr megszakadt"))??;Ok(status.code().unwrap_or(1)as u32)
}
pub fn run(action:&str,game:PathBuf,component:PathBuf)->Result<()>{
    #[cfg(windows)] let cp=windows_preflight()?; // no game, backup or runtime writes before this guard
    let g=fs::canonicalize(game)?;let c=fs::canonicalize(component)?;
    if !f::checked_path(&g,Path::new("EDLaunch.exe"))?.is_file()||!f::checked_path(&g,Path::new("Products"))?.is_dir(){bail!("Nem Elite Dangerous főmappa")}
    let exe=verify(&c)?;let data=f::checked_path(&c,Path::new("data"))?;
    #[cfg(windows)] let backup=PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Hiányzó LOCALAPPDATA")?).join("GamesTech/EliteDangerousHU/Backups");
    #[cfg(unix)] let home=PathBuf::from(std::env::var_os("HOME").context("Hiányzó HOME")?);
    #[cfg(unix)] let backup=std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or(home.join(".local/share")).join("GamesTech/EliteDangerousHU/Backups");
    f::reject_links(&backup)?;fs::create_dir_all(&backup)?;
    let a=args(action,&g,&data,&backup)?;
    #[cfg(unix)] let mut cmd={let prefix=std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or(home.join(".cache")).join("GamesTech/EliteDangerousHU/wineprefix");f::reject_links(&prefix)?;fs::create_dir_all(&prefix)?;runtime(&exe,&prefix,&home)?};
    println!("[INFO] Elite Dangerous: változatlan örökölt patcher, saját beágyazott Python 3.11. Külön Python telepítés nem szükséges.");
    // Preserve the exact existing CLI contract and the original backup directory.
    // The opaque legacy patcher's operation is not claimed to be a native Rust transaction.
    #[cfg(windows)] let code=legacy_windows_process(&exe,&c,&a,cp)?;
    #[cfg(unix)] let code=cmd.args(a).current_dir(&c).env("PYTHONIOENCODING","utf-8").env("PYTHONUTF8","1").status()?.code().unwrap_or(1) as u32;
    if code!=0{bail!("Elite legacy patcher hibakód: {code}")}
    if crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst){bail!("Elite művelet megszakítása kérve; ellenőrizd a korábbi mentést.")}
    println!("[OK] Elite Dangerous {}",match action{"install"=>"Fordítás telepítve","restore"=>"eredeti állapot visszaállítva",_=>"állapotellenőrzés befejezve"});Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_legacy_contract_and_four_data_hashes(){
        let Some(c)=std::env::var_os("GT_NATIVE_FIXTURE_ELITE")else{return};let c=PathBuf::from(c);let p=verify(&c).unwrap();
        let data=fs::canonicalize(c.join("data")).unwrap();let t=tempfile::tempdir().unwrap();let g=fs::canonicalize(t.path()).unwrap();
        let a=args("install",&g,&data,&g).unwrap();assert_eq!(a[0],"patch");assert_eq!(a[1],"--game");assert_eq!(a[3],"--dir");assert_eq!(a[5],"--backup");assert_eq!(a[7],"--yes");
        assert_eq!(mode("diagnostics").unwrap(),"status");assert_eq!(mode("restore").unwrap(),"restore");
        #[cfg(unix)] assert!(a[2].starts_with("Z:\\"));
        #[cfg(windows)] {
            assert!(supported_codepage(1250));assert!(supported_codepage(65001));assert!(!supported_codepage(1252));
            let game=g.join("Árvíz game fixture");let backup=g.join("Őrzött backup fixture");fs::create_dir_all(game.join("Products")).unwrap();fs::create_dir_all(&backup).unwrap();fs::write(game.join("EDLaunch.exe"),b"synthetic-original").unwrap();
            let cp=unsafe{windows_sys::Win32::Globalization::GetACP()};
            if supported_codepage(cp){
                assert_eq!(legacy_windows_process(&p,&c,&["--help".into()],cp).unwrap(),0);
                println!("Elite exact legacy help executed on supported Windows ANSI code page {cp}; gameplay still not verified");
            }else{
                // Previous exact raw help and ConPTY trials both proved this opaque runtime
                // crashes on cp1252 Hungarian text. The guard deliberately does not execute it.
                for action in ["install","diagnostics","restore"]{let e=run(action,game.clone(),c.clone()).unwrap_err().to_string();assert!(e.contains(&cp.to_string())&&e.contains("nem támogatott"));}
                assert_eq!(fs::read(game.join("EDLaunch.exe")).unwrap(),b"synthetic-original");assert_eq!(fs::read_dir(game.join("Products")).unwrap().count(),0);
                println!("LEGACY LIMITATION: Elite Windows ANSI code page {cp} unsupported, all operations rejected before any game or backup writes. This is not a successful Elite patch.");
            }
        }
        #[cfg(unix)] {let _=p;}
    }
}