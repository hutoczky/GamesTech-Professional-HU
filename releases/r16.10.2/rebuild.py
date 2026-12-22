import copy,hashlib,json,os,struct,subprocess,sys,tempfile,zipfile
from pathlib import Path
src,dst=map(Path,sys.argv[1:3])
here=Path(__file__).parent
def sha(b):return hashlib.sha256(b).hexdigest()
assert sha(src.read_bytes())=="12f45a0f042ec62eeea3d6c2841da9afa4c1d62f7c909d3d2310806e9c699f0e"
version="2.0.34-r16.10-2-native-win32"
windows_title="GamesTech Professional HU – R16.10.2 • 15 játék"
linux_old=b"GamesTech HU Professional - R16.10.1";linux_new=b"GamesTech HU Professional - R16.10.2"
def once(b,a,z):assert b.count(a)==1,(a,b.count(a));return b.replace(a,z)
# Cross-build a standalone native GUI with the same Go version as the confirmed working R14.10.
with tempfile.TemporaryDirectory() as td:
 exe=Path(td)/"GamesTechNativeWindows.exe"
 env={**os.environ,"GOOS":"windows","GOARCH":"amd64","CGO_ENABLED":"0"}
 subprocess.run(["go","version"],check=True)
 subprocess.run(["go","build","-trimpath","-buildvcs=false","-ldflags","-H=windowsgui -s -w -buildid=","-o",str(exe),str(here/"native_windows.go")],env=env,check=True)
 windows=exe.read_bytes()
 pe=struct.unpack_from("<I",windows,0x3c)[0]
 assert windows[:2]==b"MZ" and windows[pe:pe+4]==b"PE"+bytes([0,0])
 assert struct.unpack_from("<H",windows,pe+4)[0]==0x8664
 assert struct.unpack_from("<H",windows,pe+24)[0]==0x20b and struct.unpack_from("<H",windows,pe+24+68)[0]==2
 print("NATIVE_WINDOWS_GUI_PE32_PLUS",sha(windows),len(windows))
with zipfile.ZipFile(src) as old:
 root=old.namelist()[0];newroot="GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX/"
 assert root=="GamesTech_HU_Professional_HUB_R16.10.1_WINDOWS_LINUX/" and all(n.startswith(root) for n in old.namelist())
 assert len(set(old.namelist()))==len(old.namelist())
 win_names=["GamesTech_HU_DUPLA_KATT_WINDOWS.exe","GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe"]
 for n in win_names:assert sha(old.read(root+n))=="44d793183a06cb462c334c9f7304c86c81e12aded3692c6aa7861303cd4492f4"
 changes={n:windows for n in win_names}
 changes["source/native_windows.go"]=(here/"native_windows.go").read_bytes()
 changes["gamestech_browse_windows.ps1"]=(here/"gamestech_browse_windows.ps1").read_bytes()
 linux_names=["GamesTech_HU_Professional_Hub_V2.0.34_Linux","GamesTech_HU_DUPLA_KATT_LINUX"]
 b=old.read(root+linux_names[0]);assert sha(b)=="4da55330752821b8e9364185cec6c0faa56278243acdaac3c638501b390eaf5f" and old.read(root+linux_names[1])==b
 assert b.count(linux_old+bytes([0]))==2 and len(linux_old)==len(linux_new)
 b2=b.replace(linux_old+bytes([0]),linux_new+bytes([0]))
 diff=[i for i,(x,y) in enumerate(zip(b,b2)) if x!=y];assert diff==[b.index(linux_old)+len(linux_old)-1,b.index(linux_old,b.index(linux_old)+1)+len(linux_old)-1]
 print("LINUX_TITLE_ONLY_BYTE_OFFSETS",diff)
 for n in linux_names:changes[n]=b2
 c=old.read(root+"source/native_ui.c");assert c.count(linux_old)==2;changes["source/native_ui.c"]=c.replace(linux_old,linux_new)
 for f in ["GamesTech_HU_Update_Linux.py","GamesTech_HU_Update_Windows.ps1"]:changes[f]=once(old.read(root+f),b"2.0.34-r16.10-1-title",version.encode())
 bundle=old.read(root+"bundle.zip");assert sha(bundle)=="3033913dc2305880c4ed6fb7bd5d78649120f6208f4964d8ceddd89d2922b923"
 ui="GamesTech_HU_Windows_UI.ps1";backup="legacy_backups/GamesTech_HU_Windows_UI_R16.10.1.ps1.backup"
 assert old.read(root+ui).count(b"R16.10.1")>=2
 moves={ui:backup}
 m=json.loads(old.read(root+"release_manifest.json"));m["version"]=version;m["name"]="GamesTech HU Professional HUB R16.10.2"
 m["r16102_native_win32"]={"windows_caption":windows_title,"linux_caption":linux_new.decode(),"thread_model":"runtime.LockOSThread before Win32 HWND creation through GetMessage/DispatchMessage; background image decoding and workers; click-only discovery","known_good_r1410_sha256":"667c5e9e153e50e6600551b5ce8cdbf79d45cf5548da192668c611038ce918ca","native_windows_exe_sha256":sha(windows),"bundle_sha256_unchanged":sha(bundle),"prior_winforms_backup":backup}
 changes["release_manifest.json"]=(json.dumps(m,ensure_ascii=False,indent=2)+"\n").encode()
 changes["R16.10.2_NATIVE_WINDOWS_README_HU.txt"]=("Az új Windows GUI natív Win32/Go (R16.10.2); a teljes HWND / üzenetciklus egyetlen rögzített OS-threaden fut. Az automatikus felismerés csak gombnyomásra indul. A keresés, tallózás, kibontás, ellenőrzés és telepítőmotor külön folyamatban fut, a képbetöltés háttérszálon. A fordítási bundle és a buildvédelmi szabályok változatlanok.\nWindows: a teljes ZIP kibontása után GamesTech_HU_DUPLA_KATT_WINDOWS.exe, címsor R16.10.2. A korábbi WinForms script és a régi futtatható programok a legacy_backups mappában nem futtatható .backup állományként maradtak. Napló: %LOCALAPPDATA%\\GamesTech\\HUHub\\Logs .\n").encode()
 sums={}
 for x in old.infolist():
  rel=x.filename[len(root):]
  if not x.is_dir() and rel!="SHA256SUMS.txt":sums[moves.get(rel,rel)]=sha(changes[rel] if rel in changes else old.read(x))
 for rel,data in changes.items():sums[rel]=sha(data)
 changes["SHA256SUMS.txt"]=("".join(f"{h}  {n}"+chr(10) for n,h in sorted(sums.items()))).encode()
 added={"source/native_windows.go","gamestech_browse_windows.ps1","R16.10.2_NATIVE_WINDOWS_README_HU.txt"}
 allowed=set(changes)-added
 with zipfile.ZipFile(dst,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out:
  for entry in old.infolist():
   rel=entry.filename[len(root):];item=copy.copy(entry);item.filename=newroot+moves.get(rel,rel);out.writestr(item,changes.pop(rel) if rel in changes else old.read(entry))
  for rel,data in changes.items():
   item=zipfile.ZipInfo(newroot+rel,date_time=(2026,12,22,0,0,0));item.compress_type=zipfile.ZIP_DEFLATED;item.external_attr=0o100644<<16;out.writestr(item,data,compresslevel=6)
 with zipfile.ZipFile(dst) as new:
  assert new.testzip() is None
  actual={x.filename[len(root):] for x in old.infolist() if sha(old.read(x))!=sha(new.read(newroot+moves.get(x.filename[len(root):],x.filename[len(root):])))}
  assert actual==allowed,actual
  assert sha(new.read(newroot+"bundle.zip"))==sha(bundle)
  for n in ["gamestech_worker_windows.ps1","gamestech_detect_windows.ps1","gamestech_guarded_windows.ps1","START_WINDOWS.cmd"]:assert new.read(newroot+n)==old.read(root+n),n
  assert new.read(newroot+backup)==old.read(root+ui) and newroot+ui not in new.namelist()
  for entry in old.infolist():assert entry.external_attr==new.getinfo(newroot+moves.get(entry.filename[len(root):],entry.filename[len(root):])).external_attr
  for n,h in sums.items():assert sha(new.read(newroot+n))==h,n
  assert {n[len(newroot):] for n in new.namelist() if n.startswith(newroot) and "/" not in n[len(newroot):] and n.lower().endswith(".exe")}==set(win_names)
  print("UNCHANGED_ORIGINAL_MEMBERS",len(old.infolist())-len(actual),"CHANGED_ONLY",sorted(actual))
  print("UNCHANGED_BUNDLE_SHA256",sha(bundle))
 print("CANDIDATE_SHA256",sha(dst.read_bytes()))
