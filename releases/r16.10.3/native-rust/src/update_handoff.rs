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
    let (_,_,version)=u::trust()?;
    #[cfg(test)] {return schedule_inner(active,platform,parent_pid,verified,envelope,candidate,work,version,None);}
    #[cfg(not(test))] {schedule_inner(active,platform,parent_pid,verified,envelope,candidate,work,version)}
}
fn schedule_inner(active:&Path,platform:&str,parent_pid:u32,verified:&u::Verified,envelope:&[u8],candidate:&Path,work:tempfile::TempDir,version:&str,#[cfg(test)]fixture_state:Option<&Path>)->Result<()>{
    let parent=active.parent().context("Hiányzó telepítési útvonal")?;let nonce=random_nonce()?;let (stage,backup,failed,journal)=pathnames(parent,&nonce);
    for p in [&stage,&backup,&failed,&journal]{f::reject_links(p)?;if p.exists(){bail!("Ütköző frissítési hely")}}
    let watch=ParentWatch::new(parent_pid)?;expected_parent(active,platform,&watch)?;
    // Verify staged package once more, before moving it to a same-volume sibling.
    u::verify_tree(candidate,verified)?;
    fs::rename(candidate,&stage)?;
    let dir=work.keep();let helper=dir.join(if cfg!(windows){"update-helper.exe"}else{"update-helper"});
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
        let mut cmd=Command::new(&helper);
        #[cfg(not(test))] {cmd.arg("update-helper").arg("--plan").arg(&planfile);}
        #[cfg(test)] {if let Some(state)=fixture_state{cmd.args(["--exact","update_handoff::tests::fixture_helper_child","--ignored","--nocapture"]).env("GT_TEST_CHILD_PLAN",&planfile).env("GT_TEST_CHILD_STATE",state);}else{cmd.arg("update-helper").arg("--plan").arg(&planfile);}}
        cmd.current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));hide(&mut cmd);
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
    let (key,seq,version)=u::trust()?;
    helper_inner(plan_path,key,seq,version,u::state_root()?)
}
fn helper_inner(plan_path:PathBuf,key:[u8;32],seq:u64,version:&str,state_root:PathBuf)->Result<()>{
    let work=fs::canonicalize(plan_path.parent().context("Hiányzó frissítő munkamappa")?)?;let self_path=fs::canonicalize(std::env::current_exe()?)?;
    if self_path.parent()!=Some(&work)||!work.file_name().and_then(|x|x.to_str()).is_some_and(|s|s.starts_with(".gamestech-update-"))||plan_path.file_name().and_then(|x|x.to_str())!=Some("handoff.json"){bail!("Nem hiteles frissítő segéd hely")}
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
    let _lock=f::state_lock(&state_root)?;
    let replay=state_root.join("replay.json");let mut state=u::read_state(&replay)?;
    if !u::check_replay(&v,version,seq,&state)?||state.highest_seen!=v.manifest.sequence||state.seen_digest!=v.digest{bail!("Frissítő átadás visszajátszás vagy eltérő csomag")}
    // Last independent verification immediately before moving the old installation.
    u::verify_tree(&stage,&v)?;
    let health=work.join("new-gui.health");let token=random_nonce()?;
    let mut new_gui_pid=0;let result=u::promote(&active,&stage,&backup,&failed,&journal,|new|{
        let exe=f::checked_path(new,Path::new(launcher(&p.platform)?))?;
        let mut cmd=Command::new(exe);cmd.current_dir(new).env("GAMESTECH_UPDATE_HEALTH_PATH",&health).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).env("GAMESTECH_UPDATE_NOTICE","A frissített verzió elindult.").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child=cmd.spawn()?;new_gui_pid=child.id();let result=healthy(&mut child,&health,&token,Duration::from_secs(45));
        if result.is_err(){let _=child.kill();let _=child.wait();}result
    });
    match result{
        Ok(())=>{state.highest_committed=v.manifest.sequence;u::save_state(&replay,&state)?;
            f::atomic_write(&state_root.join("last-result.json"),&serde_json::to_vec_pretty(&serde_json::json!({"success":true,"version":v.manifest.version,"sequence":v.manifest.sequence,"rollback":f::path_string(&backup)?,"gui_pid":new_gui_pid}))?)?;
            let _=f::remove_file_safe(&health);let _=f::remove_file_safe(&parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&p.nonce[..12],if cfg!(windows){"cmd"}else{"sh"})));println!("[OK] Natív GUI egészségpróba, frissítés kész. Korábbi csomag megőrizve.");Ok(())}
        Err(e)=>{
            let restored=u::verify_existing_tree(&active,version,&p.old_tree_sha256,LINUX,WINDOWS).is_ok();
            // Restart only the independently verified old package.
            let restored_pid=if restored{let exe=f::checked_path(&active,Path::new(launcher(&p.platform)?))?;Command::new(exe).current_dir(&active).env("GAMESTECH_UPDATE_NOTICE","Frissítési hiba; a korábbi működő verzió visszaállítva.").spawn().ok().map(|x|x.id())}else{None};
            f::atomic_write(&state_root.join("last-result.json"),&serde_json::to_vec_pretty(&serde_json::json!({"success":false,"error":format!("{e:#}"),"restored":restored,"gui_pid":restored_pid}))?)?;
            if active.is_dir()&&!journal.exists(){let _=f::remove_file_safe(&parent.join(format!("GamesTech_HU_UPDATE_RECOVERY_{}.{}",&p.nonce[..12],if cfg!(windows){"cmd"}else{"sh"})));}Err(e)
        }
    }
}
pub fn recover(plan_path:PathBuf)->Result<()>{
    let (_,_,version)=u::trust()?;
    recover_inner(plan_path,version,u::state_root()?)
}
fn recover_inner(plan_path:PathBuf,version:&str,state_root:PathBuf)->Result<()>{
    let work=fs::canonicalize(plan_path.parent().context("Hiányzó recovery mappa")?)?;
    let self_path=fs::canonicalize(std::env::current_exe()?)?;
    if self_path.parent()!=Some(&work)||!work.file_name().and_then(|x|x.to_str()).is_some_and(|s|s.starts_with(".gamestech-update-"))||plan_path.file_name().and_then(|x|x.to_str())!=Some("handoff.json"){bail!("Nem hiteles recovery hely")}
    let p:Plan=serde_json::from_slice(&fs::read(&plan_path)?)?;
    if p.schema!=1||!valid_nonce(&p.nonce)||(p.platform=="windows")!=cfg!(windows){bail!("Érvénytelen recovery terv")}
    let parent=fs::canonicalize(p.active.parent().context("Hiányzó aktív szülő")?)?;
    if work.parent()!=Some(&parent){bail!("A recovery másik telepítéshez tartozik")}
    let active=parent.join(p.active.file_name().context("Hiányzó aktív név")?);
    let(stage,backup,failed,journal)=pathnames(&parent,&p.nonce);
    let _lock=f::state_lock(&state_root)?;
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

    const OLD_VERSION:&str="2.0.34-r16.10-3-fixture";
    const NEW_VERSION:&str="2.0.34-r16.10-4-fixture";
    fn fixture_key()->ed25519_dalek::SigningKey{ed25519_dalek::SigningKey::from_bytes(&[19;32])}
    #[test]#[ignore="spawned only by the signed handoff fixture"]
    fn fixture_helper_child(){
        let p=PathBuf::from(std::env::var_os("GT_TEST_CHILD_PLAN").expect("fixture child plan"));
        let st=PathBuf::from(std::env::var_os("GT_TEST_CHILD_STATE").expect("fixture child state"));
        // Test-only key path. This function does not exist in the production runtime.
        let result=helper_inner(p,fixture_key().verifying_key().to_bytes(),3,OLD_VERSION,st.clone());
        assert!(st.join("last-result.json").is_file(),"{result:?}");
    }
    fn fixture_files(gui:&Path,version:&str,bad:bool)->Vec<(String,Vec<u8>)>{
        let linux=if cfg!(unix)&&!bad{fs::read(gui).unwrap()}else{b"fixture non-executed or corrupt linux".to_vec()};
        let win=if cfg!(windows)&&!bad{fs::read(gui).unwrap()}else{b"fixture non-executed or corrupt windows".to_vec()};
        let mut files=vec![(LINUX.to_owned(),linux),(WINDOWS.to_owned(),win),("release_manifest.json".to_owned(),serde_json::to_vec(&serde_json::json!({"version":version})).unwrap())];
        let sums=files.iter().map(|(n,b)|format!("{}  {n}\n",f::sha_bytes(b))).collect::<String>().into_bytes();
        files.push(("SHA256SUMS.txt".into(),sums));files
    }
    fn fixture_write(root:&Path,files:&[(String,Vec<u8>)]){fs::create_dir(root).unwrap();for(n,b)in files{fs::write(root.join(n),b).unwrap();
        #[cfg(unix)] if n==LINUX{use std::os::unix::fs::PermissionsExt;fs::set_permissions(root.join(n),fs::Permissions::from_mode(0o755)).unwrap();}
    }}
    fn fixture_envelope_and_zip(zip:&Path,files:&[(String,Vec<u8>)])->(Vec<u8>,u::Verified){
        use std::io::Write;use ed25519_dalek::Signer;use base64::{Engine,engine::general_purpose::STANDARD};
        let mut w=zip::ZipWriter::new(fs::File::create(zip).unwrap());
        for(n,b)in files{w.start_file(format!("HUB/{n}"),zip::write::SimpleFileOptions::default().unix_permissions(if n==LINUX{0o755}else{0o644})).unwrap();w.write_all(b).unwrap()}w.finish().unwrap();
        let now=chrono::Utc::now().timestamp();let m=u::Manifest{schema:1,channel:"stable".into(),sequence:4,version:NEW_VERSION.into(),issued_at:now-5,expires_at:now+600,published:true,auth_required:true,asset:u::Asset{url:"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/fixture/file.zip".into(),sha256:f::sha_file(zip).unwrap(),tree_sha256:f::sha_bytes(&files.last().unwrap().1),size:fs::metadata(zip).unwrap().len(),unpacked_size:files.iter().map(|(_,b)|b.len()as u64).sum(),archive_root:"HUB".into(),launcher_linux:LINUX.into(),launcher_windows:WINDOWS.into()}};
        let body=serde_json::to_vec(&m).unwrap();let mut message=b"GAMESTECH-HU-UPDATE-v1\0".to_vec();message.extend(&body);
        let key=fixture_key();let env=serde_json::to_vec(&serde_json::json!({"signed":STANDARD.encode(body),"signature":STANDARD.encode(key.sign(&message).to_bytes())})).unwrap();
        let v=u::verify_envelope(&env,&key.verifying_key().to_bytes(),now).unwrap();(env,v)
    }
    fn stop_fixture(pid:u64){if pid==0{return}
        #[cfg(windows)] {let _=Command::new("taskkill").args(["/PID",&pid.to_string(),"/F"]).output();}
        #[cfg(unix)] {let _=Command::new("kill").args(["-TERM",&pid.to_string()]).output();}
    }
    #[test]fn full_signed_gui_handoff_success_and_rollback(){
        let Some(gui)=std::env::var_os("GT_NATIVE_FIXTURE_GUI")else{return};let gui=PathBuf::from(gui);
        for bad in [false,true]{
            let t=tempfile::tempdir().unwrap();let parent=fs::canonicalize(t.path()).unwrap();let active=parent.join("installed");let st=parent.join("state");fs::create_dir(&st).unwrap();
            let old=fixture_files(&gui,OLD_VERSION,false);fixture_write(&active,&old);
            let platform=if cfg!(windows){"windows"}else{"linux"};let marker=parent.join("old.health");let token=random_nonce().unwrap();
            let mut child=Command::new(active.join(launcher(platform).unwrap())).current_dir(&active).env("GAMESTECH_UPDATE_HEALTH_PATH",&marker).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).spawn().unwrap();
            let started=healthy(&mut child,&marker,&token,Duration::from_secs(30));if started.is_err(){let _=child.kill();let _=child.wait();started.unwrap();}
            let work=tempfile::Builder::new().prefix(".gamestech-update-").tempdir_in(&parent).unwrap();let zip=work.path().join("update.zip");
            let new=fixture_files(&gui,NEW_VERSION,bad);let (envelope,v)=fixture_envelope_and_zip(&zip,&new);
            crate::update_auth::fixture_grant(&v).unwrap();
            u::save_state(&st.join("replay.json"),&u::ReplayState{highest_seen:4,seen_digest:v.digest.clone(),highest_committed:3}).unwrap();
            let candidate=u::extract_verified(&zip,&work.path().join("unpack"),&v).unwrap();
            let handoff=schedule_inner(&active,platform,child.id(),&v,&envelope,&candidate,work,OLD_VERSION,Some(&st));
            let _=child.kill();let _=child.wait();handoff.unwrap();
            let start=Instant::now();let result=st.join("last-result.json");while !result.is_file()&&start.elapsed()<Duration::from_secs(100){std::thread::sleep(Duration::from_millis(100));}
            let raw=fs::read(&result).unwrap_or_else(|e|panic!("Fixture native helper result missing: {e}; {:?}",std::fs::read_dir(&parent).unwrap().map(|x|x.unwrap().file_name()).collect::<Vec<_>>()));
            let j:serde_json::Value=serde_json::from_slice(&raw).unwrap();let pid=j["gui_pid"].as_u64().unwrap_or(0);
            let installed:serde_json::Value=serde_json::from_slice(&fs::read(active.join("release_manifest.json")).unwrap()).unwrap();
            stop_fixture(pid);
            assert_eq!(j["success"],!bad,"{j}");
            assert_eq!(installed["version"],if bad{OLD_VERSION}else{NEW_VERSION});
            let replay=u::read_state(&st.join("replay.json")).unwrap();assert_eq!(replay.highest_committed,if bad{3}else{4});
            if bad{assert_eq!(j["restored"],true);u::verify_existing_tree(&active,OLD_VERSION,&f::sha_bytes(&old.last().unwrap().1),LINUX,WINDOWS).unwrap();}
            else{u::verify_tree(&active,&v).unwrap();assert!(PathBuf::from(j["rollback"].as_str().unwrap()).join(LINUX).exists());}
            assert!(pid>0,"real GUI process required");
            println!("PASS signed real native GUI handoff, bad={bad}, verified active tree + replay + original rollback");
        }
    }

    #[test]#[ignore="spawned only by the power-interruption recovery fixture"]
    fn fixture_recovery_child(){
        let p=PathBuf::from(std::env::var_os("GT_TEST_CHILD_PLAN").expect("fixture recovery plan"));
        let st=PathBuf::from(std::env::var_os("GT_TEST_CHILD_STATE").expect("fixture recovery state"));
        recover_inner(p,OLD_VERSION,st).unwrap();
    }
    #[test]fn exact_signed_power_interruption_recovery(){
        let Some(gui)=std::env::var_os("GT_NATIVE_FIXTURE_GUI")else{return};let gui=PathBuf::from(gui);
        for promoted in [false,true]{
            let t=tempfile::tempdir().unwrap();let parent=fs::canonicalize(t.path()).unwrap();let active=parent.join("installed");let st=parent.join("state");fs::create_dir(&st).unwrap();
            let old=fixture_files(&gui,OLD_VERSION,false);fixture_write(&active,&old);
            let work=tempfile::Builder::new().prefix(".gamestech-update-").tempdir_in(&parent).unwrap();let zip=work.path().join("update.zip");
            let new=fixture_files(&gui,NEW_VERSION,false);let(envelope,v)=fixture_envelope_and_zip(&zip,&new);crate::update_auth::fixture_grant(&v).unwrap();
            let candidate=u::extract_verified(&zip,&work.path().join("unpack"),&v).unwrap();
            let nonce=random_nonce().unwrap();let(stage,backup,failed,journal)=pathnames(&parent,&nonce);
            fs::rename(candidate,&stage).unwrap();fs::rename(&active,&backup).unwrap();
            if promoted{fs::rename(&stage,&active).unwrap();}
            f::atomic_write(&journal,&serde_json::to_vec_pretty(&serde_json::json!({"schema":1,"active":"installed","stage":stage.file_name().unwrap().to_str().unwrap(),"backup":backup.file_name().unwrap().to_str().unwrap(),"failed":failed.file_name().unwrap().to_str().unwrap(),"phase":if promoted{"promoted"}else{"prepared"}})).unwrap()).unwrap();
            let plan=Plan{schema:1,active:active.clone(),platform:if cfg!(windows){"windows".into()}else{"linux".into()},parent_pid:0,nonce:nonce.clone(),old_tree_sha256:f::sha_bytes(&old.last().unwrap().1)};
            let planfile=work.path().join("handoff.json");f::atomic_write(&planfile,&serde_json::to_vec_pretty(&plan).unwrap()).unwrap();f::atomic_write(&work.path().join("manifest.signed.json"),&envelope).unwrap();
            let helper=work.path().join(if cfg!(windows){"update-helper.exe"}else{"update-helper"});let this=std::env::current_exe().unwrap();f::copy_atomic_verified(&this,&helper,&f::sha_file(&this).unwrap(),true).unwrap();
            #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&helper,fs::Permissions::from_mode(0o700)).unwrap();}
            let result=Command::new(&helper).args(["--exact","update_handoff::tests::fixture_recovery_child","--ignored","--nocapture"]).env("GT_TEST_CHILD_PLAN",&planfile).env("GT_TEST_CHILD_STATE",&st).output().unwrap();
            assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stdout));
            u::verify_existing_tree(&active,OLD_VERSION,&plan.old_tree_sha256,LINUX,WINDOWS).unwrap();assert!(!journal.exists());assert_eq!(failed.exists(),promoted);
            let marker=parent.join("restored.health");let token=random_nonce().unwrap();let mut child=Command::new(active.join(launcher(&plan.platform).unwrap())).current_dir(&active).env("GAMESTECH_UPDATE_HEALTH_PATH",&marker).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).spawn().unwrap();
            let result=healthy(&mut child,&marker,&token,Duration::from_secs(30));let _=child.kill();let _=child.wait();result.unwrap();
            println!("PASS signed fixture power interruption at promoted={promoted}, recovery helper and actual restored GUI");
        }
    }
    #[test]fn nonce_and_paths_distinct(){let nonce=random_nonce().unwrap();assert!(valid_nonce(&nonce));assert_ne!(nonce,random_nonce().unwrap());let t=tempfile::tempdir().unwrap();let(s,b,f,j)=pathnames(t.path(),&nonce);assert_eq!([s,b,f,j].into_iter().collect::<std::collections::BTreeSet<_>>().len(),4);}
    #[test]fn live_gui_process_health_fixture(){let Some(exe)=std::env::var_os("GT_NATIVE_FIXTURE_GUI")else{return};let exe=PathBuf::from(exe);let t=tempfile::tempdir().unwrap();let marker=t.path().join("health");let token=random_nonce().unwrap();let mut child=Command::new(&exe).current_dir(exe.parent().unwrap()).env("GAMESTECH_UPDATE_HEALTH_PATH",&marker).env("GAMESTECH_UPDATE_HEALTH_TOKEN",&token).spawn().unwrap();let result=healthy(&mut child,&marker,&token,Duration::from_secs(20));let _=child.kill();let _=child.wait();result.unwrap();}
}
