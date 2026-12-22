//! Windows native hidden pseudoconsole adapter for the sole approved legacy patcher.
//! A frozen CPython interpreter may ignore PYTHONIOENCODING in redirected pipes.
//! Win32 ConPTY gives it a real Unicode console without showing a console window or
//! changing the system locale/code page, and drains terminal output on a separate thread.
#![cfg(windows)]
use anyhow::{bail,Context,Result};
use std::ffi::c_void;
use std::fs::File;
use std::io::{Read,Write};
use std::os::windows::io::FromRawHandle;
use std::path::Path;
use std::ptr::{null,null_mut};
use std::time::{Duration,Instant};
use windows_sys::Win32::Foundation::{CloseHandle,HANDLE,WAIT_OBJECT_0,WAIT_TIMEOUT};
use windows_sys::Win32::System::Console::{COORD,HPCON};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW,GetProcAddress};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{CreateProcessW,DeleteProcThreadAttributeList,GetExitCodeProcess,InitializeProcThreadAttributeList,UpdateProcThreadAttribute,WaitForSingleObject,TerminateProcess,PROCESS_INFORMATION,STARTUPINFOEXW,LPPROC_THREAD_ATTRIBUTE_LIST,EXTENDED_STARTUPINFO_PRESENT,PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE};
type Create=unsafe extern "system" fn(COORD,HANDLE,HANDLE,u32,*mut HPCON)->i32;
type Close=unsafe extern "system" fn(HPCON);
fn last()->std::io::Error{std::io::Error::last_os_error()}
struct Handle(HANDLE);
impl Handle{fn into_file(self)->File{let h=self.0;std::mem::forget(self);unsafe{File::from_raw_handle(h)}}}
impl Drop for Handle{fn drop(&mut self){if !self.0.is_null(){unsafe{CloseHandle(self.0);}}}}
struct Console{h:HPCON,close:Close}
impl Drop for Console{fn drop(&mut self){unsafe{(self.close)(self.h);}}}
struct Attributes{_buf:Vec<usize>,p:LPPROC_THREAD_ATTRIBUTE_LIST}
impl Drop for Attributes{fn drop(&mut self){unsafe{DeleteProcThreadAttributeList(self.p);}}}
fn pipe()->Result<(Handle,Handle)>{let(mut r,mut w)=(null_mut(),null_mut());if unsafe{CreatePipe(&mut r,&mut w,null(),0)}==0{return Err(last().into())}Ok((Handle(r),Handle(w)))}
fn proc_api()->Result<(Create,Close)>{
    let dll:Vec<u16>="kernel32.dll".encode_utf16().chain(Some(0)).collect();let k=unsafe{GetModuleHandleW(dll.as_ptr())};if k.is_null(){return Err(last().into())}
    let create=unsafe{GetProcAddress(k,b"CreatePseudoConsole\0".as_ptr())}.context("Elite kompatibilitás: Windows 10 1809 vagy újabb beépített Unicode konzolja szükséges")?;
    let close=unsafe{GetProcAddress(k,b"ClosePseudoConsole\0".as_ptr())}.context("Hiányzó Windows natív konzol API")?;
    Ok(unsafe{(std::mem::transmute::<_,Create>(create),std::mem::transmute::<_,Close>(close))})
}
fn attr(h:HPCON)->Result<Attributes>{
    let mut bytes=0usize;unsafe{InitializeProcThreadAttributeList(null_mut(),1,0,&mut bytes);}
    if bytes==0||bytes>1024*1024{bail!("Érvénytelen Win32 konzol attribútumméret")}
    let mut buf=vec![0usize;(bytes+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];let p=buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
    if unsafe{InitializeProcThreadAttributeList(p,1,0,&mut bytes)}==0{return Err(last().into())}
    let a=Attributes{_buf:buf,p};
    if unsafe{UpdateProcThreadAttribute(a.p,0,PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,h as *const c_void,std::mem::size_of::<HPCON>(),null_mut(),null())}==0{return Err(last().into())}Ok(a)
}
fn wide(s:&str)->Result<Vec<u16>>{if s.contains('\0'){bail!("Érvénytelen Win32 útvonal")};Ok(s.encode_utf16().chain(Some(0)).collect())}
fn quote(s:&str)->Result<String>{if s.contains('\0'){bail!("Érvénytelen Win32 argumentum")};let mut out=String::from("\"");let mut back=0;
    for c in s.chars(){if c=='\\'{back+=1;continue}if c=='"'{out.push_str(&"\\".repeat(back*2+1));out.push('"')}else{out.push_str(&"\\".repeat(back));out.push(c)}back=0}
    out.push_str(&"\\".repeat(back*2));out.push('"');Ok(out)
}
#[derive(Default)]struct Vt{state:u8}
impl Vt{fn clean(&mut self,input:&[u8])->Vec<u8>{let mut out=Vec::with_capacity(input.len());for &b in input{
    match self.state{
        0=>if b==0x1b{self.state=1}else if b>=0x20||matches!(b,b'\n'|b'\r'|b'\t'){out.push(b)},
        1=>match b{b'['=>self.state=2,b']'|b'P'|b'^'|b'_'=>self.state=3,_=>self.state=0},
        2=>if(0x40..=0x7e).contains(&b){self.state=0},
        3=>if b==7{self.state=0}else if b==0x1b{self.state=4},
        4=>if b==b'\\'{self.state=0}else{self.state=3},
        _=>self.state=0
    }}out}}
pub struct Output{pub code:u32,pub text:Vec<u8>}
pub fn run(exe:&Path,cwd:&Path,args:&[String],stream:bool,timeout:Option<Duration>)->Result<Output>{
    let (create,close)=proc_api()?;let(ri,wi)=pipe()?;let(ro,wo)=pipe()?;let mut h=0;
    let hr=unsafe{create(COORD{X:240,Y:60},ri.0,wo.0,0,&mut h)};if hr<0||h==0{bail!("Windows Unicode pseudokonzol nem indítható: 0x{:08x}",hr as u32)}
    let console=Console{h,close};let a=attr(h)?;
    let exe_str=crate::fs_tx::path_string(exe)?;let app=wide(&exe_str)?;let dir=wide(&crate::fs_tx::path_string(cwd)?)?;
    let mut argv=vec![quote(&exe_str)?];for v in args{argv.push(quote(v)?)}
    let mut cmd=wide(&argv.join(" "))?;
    let mut si:STARTUPINFOEXW=unsafe{std::mem::zeroed()};si.StartupInfo.cb=std::mem::size_of::<STARTUPINFOEXW>() as u32;si.lpAttributeList=a.p;
    let mut pi:PROCESS_INFORMATION=unsafe{std::mem::zeroed()};
    let mut output=ro.into_file();
    let reader=std::thread::spawn(move ||->Result<Vec<u8>>{
        let mut b=[0u8;8192];let mut text=Vec::new();let mut vt=Vt::default();
        loop{let n=match output.read(&mut b){Ok(0)=>break,Ok(n)=>n,Err(e)if matches!(e.raw_os_error(),Some(109|232))=>break,Err(e)=>return Err(e.into())};
            let clean=vt.clean(&b[..n]);if stream{let mut stdout=std::io::stdout().lock();let _=stdout.write_all(&clean);let _=stdout.flush();}
            // Only a bounded capture is retained; the full output streams to the normal job log.
            if text.len()<2*1024*1024{let n=(2*1024*1024-text.len()).min(clean.len());text.extend_from_slice(&clean[..n]);}
        }Ok(text)
    });
    let ok=unsafe{CreateProcessW(app.as_ptr(),cmd.as_mut_ptr(),null(),null(),0,EXTENDED_STARTUPINFO_PRESENT,null(),dir.as_ptr(),&si.StartupInfo,&mut pi)};
    let start_error=if ok==0{Some(last())}else{None};
    drop(a);drop(ri);drop(wo);
    if let Some(err)=start_error{drop(wi);drop(console);let _=reader.join();return Err(err.into())}
    let process=Handle(pi.hProcess);drop(Handle(pi.hThread));
    let start=Instant::now();let result=(||->Result<u32>{
        loop{match unsafe{WaitForSingleObject(process.0,100)}{
            WAIT_OBJECT_0=>break,WAIT_TIMEOUT=>{if timeout.is_some_and(|t|start.elapsed()>t){unsafe{TerminateProcess(process.0,124);WaitForSingleObject(process.0,5000);}bail!("Legacy Elite konzolpróba időtúllépés")}},
            _=>return Err(last().into())
        }}
        let mut code=0;if unsafe{GetExitCodeProcess(process.0,&mut code)}==0{return Err(last().into())}Ok(code)
    })();
    // Close only after actual child exit or test timeout. The reader continuously
    // drains the pipe, including teardown bytes, on a separate thread.
    drop(wi);drop(console);
    let text=reader.join().map_err(|_|anyhow::anyhow!("Unicode konzol olvasó megszakadt"))??;
    Ok(Output{code:result?,text})
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strips_terminal_controls_without_mangling_utf8(){let mut v=Vt::default();let mut b=v.clean(b"\x1b[?25");b.extend(v.clean("lÁrvíztűrő\x1b[0m\r\n".as_bytes()));assert_eq!(String::from_utf8(b).unwrap(),"Árvíztűrő\r\n")}
}
