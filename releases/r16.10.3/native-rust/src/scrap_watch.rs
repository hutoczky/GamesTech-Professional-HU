use anyhow::{bail,Context,Result};
use std::fs;
use std::path::{Path,PathBuf};
use std::process::{Command,Stdio};
use std::time::{Duration,Instant};
use crate::fs_tx as f;
fn run(mut c:Command,time:u64)->Result<bool>{
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)] {use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
    let mut child=c.spawn()?;let start=Instant::now();
    loop{if let Some(s)=child.try_wait()?{return Ok(s.success())}if start.elapsed()>Duration::from_secs(time){let _=child.kill();let _=child.wait();bail!("Scrap ütemező időtúllépés")}std::thread::sleep(Duration::from_millis(100));}
}
fn invoke(program:&str,args:&[&str],time:u64)->Result<bool>{let mut c=Command::new(program);c.args(args);run(c,time)}
fn no_watch()->bool{std::env::var_os("GAMESTECH_SCRAP_NO_WATCH").is_some()}
fn basename()->&'static str{if cfg!(windows){"gamestech-hu-native.exe"}else{"gamestech-hu-native"}}
fn argument(s:&str)->Result<String>{if s.chars().any(|c|c.is_control()){bail!("Nem biztonságos Scrap indító útvonal")};Ok(s.into())}
#[cfg(unix)]fn quoted(s:&str)->Result<String>{Ok(format!("\"{}\"",argument(s)?.replace('\\',"\\\\").replace('"',"\\\"").replace('%',"%%").replace('$',"$$")))}
#[cfg(unix)]fn shquote(s:&str)->Result<String>{Ok(format!("'{}'",argument(s)?.replace('\'',"'\"'\"'")))}
#[cfg(windows)]fn winquote(s:&str)->Result<String>{
    let s=argument(s)?;let mut result=String::from("\"");let mut backslashes=0;
    for c in s.chars(){if c=='\\'{backslashes+=1;continue}if c=='"'{result.push_str(&"\\".repeat(backslashes*2+1));result.push('"')}else{result.push_str(&"\\".repeat(backslashes));result.push(c)}backslashes=0;}
    result.push_str(&"\\".repeat(backslashes*2));result.push('"');Ok(result)
}
#[cfg(windows)]fn psquote(s:&str)->Result<String>{Ok(format!("'{}'",argument(s)?.replace('\'',"''")))}
pub fn setup(g:&Path,c:&Path,st:&Path,id:&str)->Result<()>{
    if no_watch(){return Ok(())}
    let runtime=st.join("runtime");f::reject_links(&runtime)?;fs::create_dir_all(runtime.join("data"))?;
    let native=runtime.join(basename());let exe=std::env::current_exe()?;let hash=f::sha_file(&exe)?;
    if !native.exists()||f::sha_file(&native)?!=hash{f::copy_atomic_verified(&exe,&native,&hash,true)?;}
    #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(&native,fs::Permissions::from_mode(0o700))?;}
    for n in ["ORIGINAL.txt","TRANSLATED.txt"]{let p=f::checked_path(c,&Path::new("data").join(n))?;let hash=f::sha_file(&p)?;let dst=f::checked_path(&runtime,&Path::new("data").join(n))?;if p!=dst{f::copy_atomic_verified(&p,&dst,&hash,true)?;}}
    let game=f::path_string(g)?;let root=f::path_string(&runtime)?;let exe=f::path_string(&native)?;
    let auto=[exe.as_str(),"scrap","auto","--game",game.as_str(),"--component",root.as_str()];
    let play=[exe.as_str(),"scrap","play","--game",game.as_str(),"--component",root.as_str()];
    #[cfg(unix)]{
        let home=PathBuf::from(std::env::var_os("HOME").context("Hiányzó HOME")?);
        let unit=format!("gamestech-scrap-hu-{id}");let directory=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or(home.join(".config")).join("systemd/user");f::reject_links(&directory)?;fs::create_dir_all(&directory)?;
        let command=auto.iter().map(|x|quoted(x)).collect::<Result<Vec<_>>>()?.join(" ");
        f::atomic_write(&directory.join(format!("{unit}.service")),format!("[Unit]\nDescription=GamesTech Scrap Mechanic HU automated repair\n[Service]\nType=oneshot\nExecStart={command}\n").as_bytes())?;
        f::atomic_write(&directory.join(format!("{unit}.timer")),b"[Unit]\nDescription=Scrap HU update check\n[Timer]\nOnBootSec=3min\nOnUnitActiveSec=15min\nPersistent=true\n[Install]\nWantedBy=timers.target\n")?;
        let launcher=runtime.join("play.sh");let cmd=play.iter().map(|x|shquote(x)).collect::<Result<Vec<_>>>()?.join(" ");
        f::atomic_write(&launcher,format!("#!/usr/bin/env bash\nexec {cmd}\n").as_bytes())?;
        use std::os::unix::fs::PermissionsExt;fs::set_permissions(&launcher,fs::Permissions::from_mode(0o700))?;
        let apps=std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or(home.join(".local/share")).join("applications");f::atomic_write(&apps.join(format!("{unit}.desktop")),format!("[Desktop Entry]\nType=Application\nName=Scrap Mechanic – GamesTech HU\nComment=Frissítésellenőrzés és magyar játékindítás\nExec={}\nIcon=applications-games\nTerminal=false\nCategories=Game;\n",quoted(&f::path_string(&launcher)?)?).as_bytes())?;
        let manifest=g.ancestors().find(|p|p.file_name().is_some_and(|x|x=="steamapps")).map(|p|p.join("appmanifest_387990.acf"));
        let mut units=vec![format!("{unit}.timer")];
        if let Some(p)=manifest{if p.is_file(){f::atomic_write(&directory.join(format!("{unit}.path")),format!("[Unit]\nDescription=Scrap HU Steam manifest changes\n[Path]\nPathChanged={}\nUnit={unit}.service\n[Install]\nWantedBy=default.target\n",argument(&f::path_string(&p)?)?.replace('%',"%%")).as_bytes())?;units.push(format!("{unit}.path"));}}
        let reload=invoke("systemctl",&["--user","daemon-reload"],10).unwrap_or(false);let mut args=vec!["--user","enable","--now"];args.extend(units.iter().map(String::as_str));
        if reload&&invoke("systemctl",&args,15).unwrap_or(false){println!("[OK] Natív Linux Scrap frissítésfigyelő aktív.")}else{println!("[FIGYELEM] Natív Scrap figyelő fájlok elkészültek, systemd aktiválás nem igazolt.");return Ok(())}
    }
    #[cfg(windows)]{
        let menu=PathBuf::from(std::env::var_os("APPDATA").context("Hiányzó APPDATA")?).join("Microsoft/Windows/Start Menu/Programs");fs::create_dir_all(&menu)?;
        let shortcut=menu.join(format!("GamesTech Scrap Mechanic HU {id}.lnk"));
        let args=play[1..].iter().map(|v|winquote(v)).collect::<Result<Vec<_>>>()?.join(" ");
        let ps=format!("$w=New-Object -ComObject WScript.Shell;$s=$w.CreateShortcut({});$s.TargetPath={};$s.Arguments={};$s.WorkingDirectory={};$s.Description='Scrap Mechanic – GamesTech HU';$s.Save()",psquote(&f::path_string(&shortcut)?)?,psquote(&exe)?,psquote(&args)?,psquote(&root)?);
        if !invoke("powershell.exe",&["-NoProfile","-NonInteractive","-Command",&ps],15).unwrap_or(false){println!("[FIGYELEM] Windows Scrap parancsikon nem igazolt.");}
        let task=format!("GamesTech-ScrapHU-{id}");
        // Windows /TR has a length limit and breaks long non-ASCII Steam paths. The
        // OS-bundled Task Scheduler module stores native executable and arguments separately.
        let args=auto[1..].iter().map(|v|winquote(v)).collect::<Result<Vec<_>>>()?.join(" ");
        let ps=format!("$ErrorActionPreference='Stop';$a=New-ScheduledTaskAction -Execute {} -Argument {} -WorkingDirectory {};$t=New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(3) -RepetitionInterval (New-TimeSpan -Minutes 15);$p=New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited;$s=New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -StartWhenAvailable;Register-ScheduledTask -TaskName {} -Action $a -Trigger $t -Principal $p -Settings $s -Force | Out-Null",psquote(&exe)?,psquote(&args)?,psquote(&root)?,psquote(&task)?);
        if invoke("powershell.exe",&["-NoProfile","-NonInteractive","-Command",&ps],25).unwrap_or(false){println!("[OK] Natív Windows Scrap frissítésfigyelő aktív.")}else{println!("[FIGYELEM] Windows ütemező nem igazolt.");return Ok(())}
    }
    // Remove only the two known legacy executable scripts, after replacement of their scheduled path.
    for n in ["steam_direct.py","translator.py"]{let p=runtime.join(n);if p.is_file(){f::remove_file_safe(&p)?}}
    Ok(())
}
pub fn stop(st:&Path,id:&str)->Result<()>{
    if no_watch(){return Ok(())}
    #[cfg(unix)]{
        let home=PathBuf::from(std::env::var_os("HOME").context("Hiányzó HOME")?);let unit=format!("gamestech-scrap-hu-{id}");
        let directory=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or(home.join(".config")).join("systemd/user");
        let a=format!("{unit}.timer");let b=format!("{unit}.path");
        let _=invoke("systemctl",&["--user","disable","--now",&a,&b],10);
        let app=std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or(home.join(".local/share")).join("applications").join(format!("{unit}.desktop"));f::remove_file_safe(&app)?;
        for ext in ["timer","path","service"]{f::remove_file_safe(&directory.join(format!("{unit}.{ext}")))?;}let _=invoke("systemctl",&["--user","daemon-reload"],10);
    }
    #[cfg(windows)]{
        let menu=PathBuf::from(std::env::var_os("APPDATA").context("Hiányzó APPDATA")?).join("Microsoft/Windows/Start Menu/Programs");
        f::remove_file_safe(&menu.join(format!("GamesTech Scrap Mechanic HU {id}.lnk")))?;
        let task=format!("GamesTech-ScrapHU-{id}");let _=invoke("schtasks.exe",&["/Delete","/F","/TN",&task],15);
    }
    // Avoid recursive deletion of unknown user files; remove known generated wrapper/payload only.
    let runtime=st.join("runtime");for n in [basename(),"steam_direct.py","translator.py","play.sh","data/ORIGINAL.txt","data/TRANSLATED.txt"]{let p=runtime.join(n);if p.is_file(){if f::remove_file_safe(&p).is_err(){println!("[INFO] A futó natív runtime megőrizve; később biztonságosan törölhető.")}}}
    for rel in ["Cache/Bundle/core_data.cbo","Cache/Fonts/English/checksum","Cache/Fonts/Polish/checksum"]{f::remove_file_safe(&st.join("last-cache").join(rel))?;}
    Ok(())
}
pub fn play()->Result<()>{
    let url="steam://rungameid/387990";
    #[cfg(windows)]{Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler",url]).spawn()?;}
    #[cfg(unix)]{if Command::new("steam").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_err(){Command::new("flatpak").args(["run","com.valvesoftware.Steam",url]).spawn()?;}}
    println!("[OK] Steam indítása magyar felülettel.");Ok(())
}
