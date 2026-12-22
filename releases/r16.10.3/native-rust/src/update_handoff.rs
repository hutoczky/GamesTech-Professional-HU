//! Native update handoff outside the running package directory. The old GUI exits only
//! after the helper pins its process identity. New launcher must paint and process messages.
use anyhow::{bail,Context,Result};
use serde::{Deserialize,Serialize};
use std::fs;
use std::path::{Path,PathBuf};
use std::process::{Child,Command,Stdio};
use std::time::{Duration,Instant};
use crate::{fs_tx as f,updater as u};
const LINUX:&str="GamesTech_HU_Professional_Hub_V2.0.34_Linux";
const WINDOWS:&str="GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe";
const READY:&str="GAMESTECH_UPDATE_HANDOFF_READY";
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan{schema:u32,active:PathBuf,platform:String,parent_pid:u32,nonce:String,old_tree_sha256:String}
fn random_nonce()->Result<String>{let mut b=[0u8;32];getrandom::fill(&mut b).map_err(|e|anyhow::anyhow!("Nem elérhető a biztonságos véletlenszám: {e}"))?;Ok(b.iter().map(|v|format!("{v:02x}")).collect())}
fn valid_nonce(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))}
fn launcher(platform:&str)->Result<&'static str>{match platform{"linux"=>Ok(LINUX),"windows"=>Ok(WINDOWS),_=>bail!("Érvénytelen frissítési platform")}}
fn hide(c:&mut Command){#[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}#[cfg(unix)]{let _=c;}}
#[cfg(unix)]struct ParentWatch{pid:u32,start:String,exe:PathBuf}
#[cfg(unix)]impl ParentWatch{
    fn start(pid:u32)->Result<Option<String>>{let p=PathBuf::from(format!("/proc/{pid}/stat"));let s=match fs::read_to_string(p){Ok(s)=>s,Err(e)if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.into())};let end=s.rfind(')').context("Sérült folyamat állapot")?;let st=s.get(end+1..).context("Sérült folyamat állapot")?.split_whitespace().nth(19).context("Hiányzó folyamat indítási azonosító")?;Ok(Some(st.into()))}
    fn new(pid:u32)->Result<Self>{let start=Self::start(pid)?.context("A régi GUI már nem fut")?;let exe=fs::canonicalize(format!("/proc/{pid}/exe"))?;if Self::start(pid)?.as_ref()!=Some(&start){bail!("A GUI PID közben megváltozott")};Ok(Self{pid,start,exe})}
    fn finished(&self)->Result<bool>{Ok(Self::start(self.pid)?.as_ref()!=Some(&self.start))}
}
#[cfg(windows)]struct ParentWatch{handle:windows_sys::Win32::Foundation::HANDLE,exe:PathBuf}
#[cfg(windows)]impl ParentWatch{
    fn new(pid:u32)->Result<Self>{
        use windows_sys::Win32::System::Threading::{OpenProcess,QueryFullProcessImageNameW,PROCESS_QUERY_LIMITED_INFORMATION,PROCESS_SYNCHRONIZE};
        use windows_sys::Win32::Foundation::CloseHandle;
        let h=unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_SYNCHRONIZE,0,pid)};if h.is_null(){bail!("A régi GUI folyamat nem ellenőrizhető")}
        let mut b=vec![0u16;32768];let mut n=b.len()as u32;
        let ok=unsafe{QueryFullProcessImageNameW(h,0,b.as_mut_ptr(),&mut n)};
        if ok==0{unsafe{CloseHandle(h)};bail!("A régi GUI futtatási útvonala nem ellenőrizhető")}
        let name=String::from_utf16(&b[..n as usize])?;let exe=match fs::canonicalize(name){Ok(p)=>p,Err(e)=>{unsafe{CloseHandle(h)};return Err(e.into())}};
        Ok(Self{handle:h,exe})
    }
    fn finished(&self)->Result<bool>{use windows_sys::Win32::System::Threading::WaitForSingleObject;use windows_sys::Win32::Foundation::{WAIT_OBJECT_0,WAIT_TIMEOUT};match unsafe{WaitForSingleObject(self.handle,0)}{WAIT_OBJECT_0=>Ok(true),WAIT_TIMEOUT=>Ok(false),_=>bail!("A régi GUI leállása nem ellenőrizhető")}}
}
#[cfg(windows)]impl Drop for ParentWatch{fn drop(&mut self){unsafe{windows_sys::Win32::Foundation::CloseHandle(self.handle);}}}
fn expected_parent(active:&Path,platform:&str,watch:&ParentWatch)->Result<()>{
    let p=f::checked_path(active,Path::new(launcher(platform)?))?;
    let wanted=fs::canonicalize(p)?;
    if wanted!=watch.exe {
        if platform!="linux"{bail!("Frissítést csak a futó GamesTech GUI indíthat.")}
        let alias=f::checked_path(active,Path::new("GamesTech_HU_DUPLA_KATT_LINUX"))?;
        if fs::canonicalize(&alias)?!=watch.exe||f::sha_file(&alias)?!=f::sha_file(&wanted)?{bail!("Frissítést csak a futó GamesTech GUI indíthat.")}
    }Ok(())
}
fn wait_parent(w:&ParentWatch,timeout:Duration)->Result<()>{
    let start=Instant::now();loop{if w.finished()?{return Ok(())}if start.elapsed()>timeout{bail!("A futó GUI nem zárult be; nincs telepítés.")}std::thread::sleep(Duration::from_millis(100))}
}
fn pathnames(parent:&Path,nonce:&str)->(PathBuf,PathBuf,PathBuf,PathBuf){
    (parent.join(format!(".gamestech-stage-{nonce}")),parent.join(format!(".gamestech-rollback-{nonce}")),parent.join(format!(".gamestech-failed-{nonce}")),parent.join(format!(".gamestech-swap-{nonce}.json")))
}
fn healthy(child:&mut Child,health:&Path,nonce:&str,timeout:Duration)->Result<()>{
    let start=Instant::now();let expected=format!("{nonce}\n{}\n",child.id());let mut observed=None;
    loop{
        if child.try_wait()?.is_some(){bail!("Az új grafikus alkalmazás az indítás után leállt.")}
        f::reject_links(health)?;
        if health.exists(){let actual=f::read_text(health)?;if actual!=expected{bail!("Érvénytelen grafikus egészségpróba token")};let first=*observed.get_or_insert_with(Instant::now);if first.elapsed()>=Duration::from_secs(2){return Ok(())}}
        if start.elapsed()>timeout{bail!("Az új GUI nem adott valódi indulási visszajelzést időben.")}
        std::thread::sleep(Duration::from_millis(100));
    }
}
pub fn schedule(active:&Path,platform:&str,parent_pid:u32,verified:&u::Verified,envelope:&[u8],candidate:&Path,work:tempfile::TempDir)->Result<()>{
    let parent=active.parent().context("Hiányzó telepítési útvonal")?;let nonce=random_nonce()?;let (stage,backup,failed,journal)=pathnames(parent,&nonce);
    for p in [&stage,&backup,&failed,&journal]{f::reject_links(p)?;if p.exists(){bail!("Ütköző frissítési hely")}}
    let watch=ParentWatch::new(parent_pid)?;expected_parent(active,platform,&watch)?;
    // Verify staged package once more, before moving it to a same-volume sibling.
    u::verify_tree(candidate,verified)?;
    fs::rename(candidate,&stage)?;
    let dir=work.keep();let helper=dir.join(if cfg!(windows){"update-helper.exe"}else{"update-helper"});
    let (_,_,version)=u::trust()?;
    let old_tree_sha256=f::sha_file(&active.join("SHA256SUMS.txt"))?;
    u::verify_existing_tree(active,version,&old_tree_sha256,LINUX,WINDOWS)?;
    let plan=Plan{schema:1,active:active.to_owned(),platform:platform.into(),parent_pid,nonce:nonce.clone(),old_tree_sha256};
    let result=(||->Result<()>{
        let this=std::env::current_exe()?;let hash=f::sha_file(&this)?;f::copy_atomic_verified(&this,&helper,&hash,true)?;
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(&helper,fs::Permissions::from_mode(0o700))?;}
        let planfile=dir.join("handoff.json");f::atomic_write(&planfile,&serde_json::to_vec_pretty(&plan)?)?;f::atomic_write(&dir.join("manifest.signed.json"),envelope)?;
        // A reboot/power interruption cannot erase this sibling recovery entry point.
        let name=dir.file_name().and_then(|v|v.to_str()).context("Érvénytelen recovery mappa")?;
        if !name.bytes().all(|v|v.is_ascii_alphanumeric()||v==b'.'||v==b'-'){bail!("Érvénytelen recovery mappanév")}
        let wrapper=parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&nonce[..12],if cfg!(windows){"cmd"}else{"sh"}));
        let body=if cfg!(windows){format!("@echo off\r\n\"%~dp0{name}\\update-helper.exe\" update-recover --plan \"%~dp0{name}\\handoff.json\"\r\npause\r\n")}else{format!("#!/bin/sh\nset -eu\ncd -- \"$(dirname -- \"$0\")\"\nexec ./{name}/update-helper update-recover --plan ./{name}/handoff.json\n")};
        if wrapper.exists(){bail!("Recovery launcher ütközés")}f::atomic_write(&wrapper,body.as_bytes())?;
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(&wrapper,fs::Permissions::from_mode(0o700))?;}
        let log=fs::OpenOptions::new().create_new(true).write(true).open(dir.join("update-helper.log"))?;
        let mut cmd=Command::new(&helper);cmd.arg("update-helper").arg("--plan").arg(&planfile).current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));hide(&mut cmd);
        let mut child=cmd.spawn()?;let start=Instant::now();let ready=dir.join("helper.ready");
        loop{
            if child.try_wait()?.is_some(){bail!("A natív frissítő segéd nem indult.")}
            if ready.is_file()&&f::read_text(&ready)?==nonce{println!("{READY}");return Ok(())}
            if start.elapsed()>Duration::from_secs(15){let _=child.kill();let _=child.wait();bail!("A frissítő segéd nem állt készen.")}
            std::thread::sleep(Duration::from_millis(50));
        }
    })();
    if result.is_err(){
        // No promotion has been requested yet. Retain the checked staged candidate and log.
        println!("[FRISSÍTÉS] A korábbi alkalmazás változatlan; staging megőrizve további ellenőrzésre.")
    }
    result
}
pub fn helper(plan_path:PathBuf)->Result<()>{
    let work=fs::canonicalize(plan_path.parent().context("Hiányzó frissítő munkamappa")?)?;let self_path=fs::canonicalize(std::env::current_exe()?)?;
    if self_path.parent()!=Some(&work)||!work.file_name().and_then(|x|x.to_str()).is_some_and(|s|s.starts_with(".gamestech-update-"))||plan_path.file_name().and_then(|x|x.to_str())!=Some("handoff.json"){bail!("Nem hiteles frissítő segéd hely")}
    let (key,seq,version)=u::trust()?;
    let p:Plan=serde_json::from_slice(&fs::read(&plan_path)?)?;
    if p.schema!=1||!valid_nonce(&p.nonce)||(p.platform=="windows")!=cfg!(windows){bail!("Érvénytelen frissítő átadási terv")}
    let active=fs::canonicalize(&p.active)?;let parent=active.parent().context("Hiányzó aktív telepítési szülő")?;if work.parent()!=Some(parent){bail!("Frissítés nem azonos meghajtón")}
    let (stage,backup,failed,journal)=pathnames(parent,&p.nonce);for x in [&active,&stage,&backup,&failed,&journal]{f::reject_links(x)?}
    let bytes=fs::read(work.join("manifest.signed.json"))?;let v=u::verify_envelope(&bytes,&key,chrono::Utc::now().timestamp())?;
    if v.manifest.asset.launcher_linux!=LINUX||v.manifest.asset.launcher_windows!=WINDOWS{bail!("Eltérő aláírt natív launcher név")}
    u::verify_tree(&stage,&v)?;
    let watch=ParentWatch::new(p.parent_pid)?;expected_parent(&active,&p.platform,&watch)?;
    f::atomic_write(&work.join("helper.ready"),p.nonce.as_bytes())?;
    wait_parent(&watch,Duration::from_secs(45))?;
    u::verify_existing_tree(&active,version,&p.old_tree_sha256,LINUX,WINDOWS)?;
    let state_root=u::state_root()?;let _lock=f::state_lock(&state_root)?;
    let replay=state_root.join("replay.json");let mut state=u::read_state(&replay)?;
    if !u::check_replay(&v,version,seq,&state)?||state.highest_seen!=v.manifest.sequence||state.seen_digest!=v.digest{bail!("Frissítő átadás visszajátszás vagy eltérő csomag")}
    // Last independent verification immediately before moving the old installation.
    u::verify_tree(&stage,&v)?;
    let health=work.join("new-gui.health");let token=random_nonce()?;
    let result=u::promote(&active,&stage,&backup,&failed,&journal,|new|{
        let exe=f::checked_path(new,Path::new(launcher(&p.platform)?))?;
        let mut cmd=Command::new(exe);cmd.current_dir(new).env("GAMESTECH_UPDATE_HEALTH_PATH",&health).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).env("GAMESTECH_UPDATE_NOTICE","A frissített verzió elindult.").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child=cmd.spawn()?;let result=healthy(&mut child,&health,&token,Duration::from_secs(45));
        if result.is_err(){let _=child.kill();let _=child.wait();}result
    });
    match result{
        Ok(())=>{state.highest_committed=v.manifest.sequence;u::save_state(&replay,&state)?;
            f::atomic_write(&state_root.join("last-result.json"),&serde_json::to_vec_pretty(&serde_json::json!({"success":true,"version":v.manifest.version,"sequence":v.manifest.sequence,"rollback":f::path_string(&backup)?}))?)?;
            let _=f::remove_file_safe(&health);let _=f::remove_file_safe(&parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&p.nonce[..12],if cfg!(windows){"cmd"}else{"sh"})));println!("[OK] Natív GUI egészségpróba, frissítés kész. Korábbi csomag megőrizve.");Ok(())}
        Err(e)=>{
            f::atomic_write(&state_root.join("last-result.json"),&serde_json::to_vec_pretty(&serde_json::json!({"success":false,"error":format!("{e:#}"),"restored":active.is_dir()}))?)?;
            // Restart the known-good prior launcher, not a partially updated binary.
            if active.is_dir(){let exe=f::checked_path(&active,Path::new(launcher(&p.platform)?))?;let _=Command::new(exe).current_dir(&active).env("GAMESTECH_UPDATE_NOTICE","Frissítési hiba; a korábbi működő verzió visszaállítva.").spawn();}
            if active.is_dir()&&!journal.exists(){let _=f::remove_file_safe(&parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&p.nonce[..12],if cfg!(windows){"cmd"}else{"sh"})));}Err(e)
        }
    }
}
pub fn recover(plan_path:PathBuf)->Result<()>{
    let work=fs::canonicalize(plan_path.parent().context("Hiányzó recovery mappa")?)?;
    let self_path=fs::canonicalize(std::env::current_exe()?)?;
    if self_path.parent()!=Some(&work)||!work.file_name().and_then(|x|x.to_str()).is_some_and(|s|s.starts_with(".gamestech-update-"))||plan_path.file_name().and_then(|x|x.to_str())!=Some("handoff.json"){bail!("Nem hiteles recovery hely")}
    let (_,_,version)=u::trust()?;
    let p:Plan=serde_json::from_slice(&fs::read(&plan_path)?)?;
    if p.schema!=1||!valid_nonce(&p.nonce)||(p.platform=="windows")!=cfg!(windows){bail!("Érvénytelen recovery terv")}
    let parent=fs::canonicalize(p.active.parent().context("Hiányzó aktív szülő")?)?;
    if work.parent()!=Some(&parent){bail!("A recovery másik telepítéshez tartozik")}
    let active=parent.join(p.active.file_name().context("Hiányzó aktív név")?);
    let(stage,backup,failed,journal)=pathnames(&parent,&p.nonce);
    let state_root=u::state_root()?;let _lock=f::state_lock(&state_root)?;
    let old=if backup.exists(){&backup}else{&active};
    u::verify_existing_tree(old,version,&p.old_tree_sha256,LINUX,WINDOWS)?;
    // Recovery may only run after all GUI instances have closed. Never move a live package.
    #[cfg(windows)] {let filter=format!("IMAGENAME eq {}",launcher(&p.platform)?);let out=Command::new("tasklist").args(["/FI",&filter,"/FO","CSV","/NH"]).output()?;if !out.status.success()||String::from_utf8_lossy(&out.stdout).to_ascii_lowercase().contains(&launcher(&p.platform)?.to_ascii_lowercase()){bail!("Zárd be a GamesTech GUI-t a helyreállítás előtt.")}}
    #[cfg(unix)] {for e in fs::read_dir("/proc")?{let e=e?;if let Ok(exe)=fs::read_link(e.path().join("exe")){if exe.file_name().is_some_and(|n|n==LINUX||n=="GamesTech_HU_DUPLA_KATT_LINUX"){bail!("Zárd be a GamesTech GUI-t a helyreállítás előtt.")}}}}
    u::recover_exact(&active,&stage,&backup,&failed,&journal)?;
    let _=f::remove_file_safe(&parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&p.nonce[..12],if cfg!(windows){"cmd"}else{"sh"})));
    println!("[OK] A függő frissítési napló biztonságosan rendezve. Indítsd újra a GamesTech alkalmazást.");
    Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn nonce_and_paths_distinct(){let nonce=random_nonce().unwrap();assert!(valid_nonce(&nonce));assert_ne!(nonce,random_nonce().unwrap());let t=tempfile::tempdir().unwrap();let(s,b,f,j)=pathnames(t.path(),&nonce);assert_eq!([s,b,f,j].into_iter().collect::<std::collections::BTreeSet<_>>().len(),4);}
    #[test]fn live_gui_process_health_fixture(){let Some(exe)=std::env::var_os("GT_NATIVE_FIXTURE_GUI")else{return};let exe=PathBuf::from(exe);let t=tempfile::tempdir().unwrap();let marker=t.path().join("health");let token=random_nonce().unwrap();let mut child=Command::new(&exe).current_dir(exe.parent().unwrap()).env("GAMESTECH_UPDATE_HEALTH_PATH",&marker).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).spawn().unwrap();let result=healthy(&mut child,&marker,&token,Duration::from_secs(20));let _=child.kill();let _=child.wait();result.unwrap();}
}
