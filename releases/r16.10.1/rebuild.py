import copy,hashlib,json,struct,sys,zipfile
from pathlib import Path
src,dst=map(Path,sys.argv[1:3])
def sha(b):return hashlib.sha256(b).hexdigest()
assert sha(src.read_bytes())=="c39a0d8229b2c408cf745c4bb004490668c1c770ca561039b1db6bdfd8fe73ae"
version="2.0.34-r16.10-1-title"
windows_title="GamesTech Professional HU – R16.10.1 • 15 játék"
linux_title=b"GamesTech HU Professional - R16.10.1"
old_titles=[b"GamesTech HU Professional - HUB R16.6 - 15 jatek",b"GamesTech HU Professional - R16.6 - 15 jatek"]
def exactly(b,old,new):
 assert b.count(old)==1,(old,b.count(old))
 return b.replace(old,new)
def patch_linux_title_binary(b):
 assert sha(b)=="9d54b2b64f2245a33a5e6948461bad94f2b346007f5354cab3fa9e0670ebd918"
 # Verify these strings are in a read-only, non-executable ELF section before patching.
 header=struct.unpack_from("<16sHHIQQQIHHHHHH",b)
 assert header[0][:6]==bytes([127,69,76,70,2,1])
 shoff,shentsize,shnum,shstrndx=header[6],header[11],header[12],header[13]
 assert shentsize==64 and 0<shstrndx<shnum
 sections=[struct.unpack_from("<IIQQQQIIQQ",b,shoff+i*shentsize) for i in range(shnum)]
 strs=sections[shstrndx]; names=b[strs[4]:strs[4]+strs[5]]
 rodata=[s for s in sections if names[s[0]:].split(bytes([0]),1)[0]==b".rodata"]
 assert len(rodata)==1 and (rodata[0][2]&5)==0 # neither SHF_WRITE nor SHF_EXECINSTR
 ro=rodata[0]
 spans=[]; out=bytearray(b)
 for title in old_titles:
  assert b.count(title+bytes([0]))==1 and len(linux_title)<len(title)
  offset=b.index(title+bytes([0])); end=offset+len(title)
  assert ro[4]<=offset<end<ro[4]+ro[5]
  out[offset:end]=linux_title.ljust(len(title),bytes([0]))
  spans.append((offset,end))
 assert len(out)==len(b) and all(original==candidate or any(a<=i<z for a,z in spans) for i,(original,candidate) in enumerate(zip(b,out)))
 print("LINUX_ELF_TITLE_ONLY_OFFSETS",spans,"SHA256",sha(out))
 return bytes(out)
legacy_names=['.GamesTech_HU_Professional_Hub_V2.0.34_R14_UI_Windows_x64.exe','.GamesTech_HU_R14.4_Native_Windows_x64.exe','.GamesTech_HU_R14.4_ScrapFix_Native_Windows_x64.exe','GamesTech_HU_Hub_Core_V2.0.33.exe']
legacy={n:'legacy_backups/'+n.lstrip('.')+'.backup' for n in legacy_names}
with zipfile.ZipFile(src) as old:
 root=old.namelist()[0];newroot="GamesTech_HU_Professional_HUB_R16.10.1_WINDOWS_LINUX/"
 assert root=="GamesTech_HU_Professional_HUB_R16.10_WINDOWS_RESPONSIVE_WINDOWS_LINUX/" and all(n.startswith(root) for n in old.namelist())
 assert len(set(old.namelist()))==len(old.namelist())
 ui=old.read(root+"GamesTech_HU_Windows_UI.ps1");assert sha(ui)=="8b231f398c7a17ba4a240cfbd2fbfb66bb61acf2bdcb3d69265548dcf0b43201"
 ui2=exactly(ui,"GamesTech Professional HU – R16.10 • 15 játék".encode(),windows_title.encode())
 ui2=exactly(ui2,"GamesTech HU R16.10 • Windows válaszképességi javítás".encode(),"GamesTech HU R16.10.1 • Windows válaszképességi javítás".encode())
 c=old.read(root+"source/native_ui.c");assert sha(c)=="9af8749daeb7978a9c4cd3b193114b2288aaedc9c6c9029034b6fa8a9961dcfb"
 for t in old_titles:c=exactly(c,t,linux_title)
 linux_names=["GamesTech_HU_Professional_Hub_V2.0.34_Linux","GamesTech_HU_DUPLA_KATT_LINUX"]
 b=old.read(root+linux_names[0]);assert old.read(root+linux_names[1])==b
 b2=patch_linux_title_binary(b)
 changes={"GamesTech_HU_Windows_UI.ps1":ui2,"source/native_ui.c":c,**{name:b2 for name in linux_names}}
 for updater in ["GamesTech_HU_Update_Linux.py","GamesTech_HU_Update_Windows.ps1"]:
  changes[updater]=exactly(old.read(root+updater),b"2.0.34-r16.10-windows-responsive",version.encode())
 bundle=old.read(root+"bundle.zip");assert sha(bundle)=="3033913dc2305880c4ed6fb7bd5d78649120f6208f4964d8ceddd89d2922b923"
 rawm=old.read(root+"release_manifest.json");assert sha(rawm)=="e48047fd98a66e4f65af4a31f6477c628a963e459fc9a4a17116ba3df742bf52"
 manifest=json.loads(rawm);manifest["version"]=version;manifest["name"]="GamesTech HU Professional HUB R16.10.1"
 manifest["r16101_legacy_windows_backups"]={n:{"path":legacy[n],"sha256":sha(old.read(root+n)),"executable_extension_removed":True} for n in legacy_names}
 manifest["r16101_visible_version"]={"windows_caption":windows_title,"linux_caption":linux_title.decode(),"linux_original_sha256":sha(b),"linux_title_only_sha256":sha(b2),"bundle_sha256_unchanged":sha(bundle),"original_release_sha256":sha(src.read_bytes())}
 changes["release_manifest.json"]=(json.dumps(manifest,ensure_ascii=False,indent=2)+"\n").encode()
 changes["R16.10.1_VERSION_README_HU.txt"]=("Az ablak címsorában: R16.10.1 (Windows és Linux). Windows indítás: GamesTech_HU_DUPLA_KATT_WINDOWS.exe vagy GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe. A régi R14/R12 Windows programok változatlan bájtokkal a legacy_backups mappába kerültek .backup végződéssel; ne indítsd őket. A régi R14.4 QA checksum listák történeti állapotot jelentenek. Az aktuális SHA256SUMS.txt a mostani csomaghoz tartozik. A fordítási csomag, a Windows válaszképességi javítás és a buildvédelem változatlan.\nWindows: ha az ablak nem válaszol, jegyezd fel a címsort és a pontos műveletet. A végrehajtási naplók helye: %LOCALAPPDATA%\\GamesTech\\HUHub\\Logs. Ha még nem indult művelet, ez a mappa hiányozhat.\n").encode()
 # Refresh the active checksum manifest (the old R16.9.2 list was stale); leave named historical R14.4 baselines intact.
 sums={}
 for x in old.infolist():
  rel=x.filename[len(root):]
  if not x.is_dir() and rel!="SHA256SUMS.txt":
   sums[legacy.get(rel,rel)]=sha(changes[rel] if rel in changes else old.read(x))
 for rel,data in changes.items():sums[rel]=sha(data)
 changes["SHA256SUMS.txt"]=("".join(f"{h}  {n}"+chr(10) for n,h in sorted(sums.items()))).encode()
 allowed=set(changes)-{"R16.10.1_VERSION_README_HU.txt"}
 with zipfile.ZipFile(dst,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out:
  for entry in old.infolist():
   rel=entry.filename[len(root):]; item=copy.copy(entry);item.filename=newroot+legacy.get(rel,rel)
   out.writestr(item,changes.pop(rel) if rel in changes else old.read(entry))
  for rel,data in changes.items():
   item=zipfile.ZipInfo(newroot+rel,date_time=(2026,12,22,0,0,0));item.compress_type=zipfile.ZIP_DEFLATED;item.external_attr=0o100644<<16
   out.writestr(item,data,compresslevel=6)
 with zipfile.ZipFile(dst) as new:
  assert new.testzip() is None
  actual={x.filename[len(root):] for x in old.infolist() if sha(old.read(x))!=sha(new.read(newroot+legacy.get(x.filename[len(root):],x.filename[len(root):])))}
  assert actual==allowed,actual
  assert sha(new.read(newroot+"bundle.zip"))==sha(bundle)
  for entry in old.infolist():assert entry.external_attr==new.getinfo(newroot+legacy.get(entry.filename[len(root):],entry.filename[len(root):])).external_attr
  assert all(newroot+n not in new.namelist() and old.read(root+n)==new.read(newroot+legacy[n]) for n in legacy_names)
  top_exe={n[len(newroot):] for n in new.namelist() if n.startswith(newroot) and "/" not in n[len(newroot):] and n.lower().endswith(".exe")}
  assert top_exe=={"GamesTech_HU_DUPLA_KATT_WINDOWS.exe","GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe"},top_exe
  assert all(new.read(newroot+x)==old.read(root+x) for x in top_exe)
  for n,h in sums.items():assert sha(new.read(newroot+n))==h,n
  print("LEGACY_WINDOWS_BACKUPS_BYTE_IDENTICAL",len(legacy_names),"OFFICIAL_ROOT_EXE",sorted(top_exe))
  print("UNCHANGED_ORIGINAL_MEMBERS",len(old.infolist())-len(actual),"CHANGED_ONLY",sorted(actual))
  print("UNCHANGED_BUNDLE_SHA256",sha(bundle))
 print("CANDIDATE_SHA256",sha(dst.read_bytes()))
