import copy,hashlib,io,json,os,struct,subprocess,sys,tempfile,zipfile
from pathlib import Path
src,dst=map(Path,sys.argv[1:3]); here=Path(__file__).parent
def sha(b):return hashlib.sha256(b).hexdigest()
assert sha(src.read_bytes())=="0c3d62d29a3b367b407667a4ef42f69710734ddfc75f41420cc1bc34800617bf"
OLD='2.0.34-r16.10-2-native-win32'
REV='2.0.34-r16.10-2-native-win32-dune-16051'
builds=['27415414','27483329']
payload_hash='331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f'
meta_hash='71ece1e1efa3d724003c7c0b2b7f4b17c3ead6da7a9f62ec6d44554ae29184cb'
def once(b,a,z):assert b.count(a)==1,(a,b.count(a));return b.replace(a,z)
def rebuild_bundle(raw):
 assert sha(raw)=='3033913dc2305880c4ed6fb7bd5d78649120f6208f4964d8ceddd89d2922b923'
 modified={'dune/backend_linux.py':(here/'dune_backend_linux.py').read_bytes(),'dune/backend_windows.ps1':(here/'dune_backend_windows.ps1').read_bytes()}
 out=io.BytesIO()
 with zipfile.ZipFile(io.BytesIO(raw)) as z:
  assert sha(z.read('dune/backend_linux.py'))=='9512c4a98ee2382dab621806ea8eaa16ec4ec6015a0e08777e1cde4c6266f60e'
  assert sha(z.read('dune/backend_windows.ps1'))=='f8c33a41a939d9e44c54fef08d0a9247f14a98451d1086cf70aa8a0f0f27ccc2'
  assert sha(z.read('dune/payload/HU_full.locres'))==payload_hash
  assert sha(z.read('dune/payload/HU.locmeta'))==meta_hash
  with zipfile.ZipFile(out,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as zz:
   for item in z.infolist():zz.writestr(copy.copy(item),modified.get(item.filename,z.read(item)))
  with zipfile.ZipFile(io.BytesIO(out.getvalue())) as q:
   assert q.testzip() is None
   assert {n for n in z.namelist() if z.read(n)!=q.read(n)}==set(modified)
   assert [i.external_attr for i in z.infolist()]==[i.external_attr for i in q.infolist()]
   assert sha(q.read('dune/payload/HU_full.locres'))==payload_hash
   assert sha(q.read('dune/payload/HU.locmeta'))==meta_hash
   print('UNCHANGED_BUNDLE_MEMBERS',len(z.namelist())-2,'DUNE_PAYLOAD_SHA256',payload_hash,'DUNE_META_SHA256',meta_hash)
 return out.getvalue()
with tempfile.TemporaryDirectory() as td:
 exe=Path(td)/'GamesTechNativeWindows.exe'
 env={**os.environ,'GOOS':'windows','GOARCH':'amd64','CGO_ENABLED':'0'}
 subprocess.run(['go','version'],check=True)
 subprocess.run(['go','build','-trimpath','-buildvcs=false','-ldflags','-H=windowsgui -s -w -buildid=','-o',str(exe),str(here/'native_windows.go')],env=env,check=True)
 windows=exe.read_bytes(); pe=struct.unpack_from('<I',windows,0x3c)[0]
 assert windows[:2]==b'MZ' and windows[pe:pe+4]==b'PE'+bytes([0,0]) and struct.unpack_from('<H',windows,pe+4)[0]==0x8664
 assert struct.unpack_from('<H',windows,pe+24)[0]==0x20b and struct.unpack_from('<H',windows,pe+24+68)[0]==2
 print('NATIVE_WINDOWS_GUI_PE32_PLUS',sha(windows))
with zipfile.ZipFile(src) as old:
 root=old.namelist()[0]
 assert root=='GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX/'
 win=['GamesTech_HU_DUPLA_KATT_WINDOWS.exe','GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe']
 assert all(sha(old.read(root+n))=='3fe5b14f45a4a063c94f57fc32b79a0dc8dd3db53096cc944a82633502a8c1d6' for n in win)
 go=old.read(root+'source/native_windows.go')
 expected=go.replace(b'1.6.05.0',b'1.6.05.1').replace('Kizárólag Steam build 27415414.'.encode(),'Steam build 27483329 / 27415414.'.encode()).replace(b'Steam build 27415414.\\r\\n',b'Steam build 27483329 / 27415414.\\r\\n')
 assert expected==(here/'native_windows.go').read_bytes(),'unexpected GUI changes'
 changes={n:windows for n in win};changes['source/native_windows.go']=expected
 changes['bundle.zip']=rebuild_bundle(old.read(root+'bundle.zip'))
 for f in ['GamesTech_HU_Update_Linux.py','GamesTech_HU_Update_Windows.ps1']:changes[f]=once(old.read(root+f),OLD.encode(),REV.encode())
 m=json.loads(old.read(root+'release_manifest.json'));assert m['version']==OLD
 m['version']=REV;m['name']='GamesTech HU Professional HUB R16.10.2';m['dune']='V1.6.05.1 / V1.6.05.0 ELŐZETES';m['dune_records']=55515;m['dune_new_official_keys']=0
 m['r16102_dune_16051']={'display_version':'R16.10.2','game_versions':['1.6.05.0','1.6.05.1'],'steam_buildids':builds,'english_locres_size':7484710,'english_locres_sha256':'f42d16d65bd8df3f2c714dd7928a966fbaed6927c7b3240388038d58e26764a9','source_keys_and_hashes_equal':55515,'new_or_changed_source_records':0,'localized_records':46972,'unchanged_or_fallback':8543,'hu_payload_sha256':payload_hash,'hu_meta_sha256':meta_hash,'gameplay_tested':False,'native_windows_exe_sha256':sha(windows),'bundle_sha256':sha(changes['bundle.zip']),'previous_release_sha256':sha(src.read_bytes())}
 m['r16102_native_win32']['native_windows_exe_sha256']=sha(windows)
 changes['release_manifest.json']=(json.dumps(m,ensure_ascii=False,indent=2)+'\n').encode()
 readme='R16.10.2 – Dune: Awakening 1.6.05.1 kompatibilitási csomag. Az angol Game.locres 55 515 rekordja a korábbi 1.6.05.0 kiadással bájtra megegyezik. 46 972 magyarított / eltérő rekord, 8 543 változatlan vagy angol fallback. A már ellenőrzött magyarítás adatfájljai változatlanok. A védelem kizárólag a 27415414 és 27483329 Steam buildeket engedi, csak a hozzájuk tartozó depó/forrás hash ellenőrzése után. A Windows natív Go GUI és a 15 játékprofil megmaradt, az ablak címe továbbra is R16.10.2. Játékbeli próba nem történt.\n'
 changes['R16.10.2_DUNE_1.6.05.1_README_HU.txt']=readme.encode()
 sums={}
 for x in old.infolist():
  rel=x.filename[len(root):]
  if not x.is_dir() and rel!='SHA256SUMS.txt':sums[rel]=sha(changes.get(rel,old.read(x)))
 for rel,data in changes.items():sums[rel]=sha(data)
 changes['SHA256SUMS.txt']=(''.join(f'{h}  {n}\n' for n,h in sorted(sums.items()))).encode()
 added='R16.10.2_DUNE_1.6.05.1_README_HU.txt'
 with zipfile.ZipFile(dst,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out:
  for entry in old.infolist():
   rel=entry.filename[len(root):]
   out.writestr(copy.copy(entry),changes.get(rel,old.read(entry)))
  item=zipfile.ZipInfo(root+added,date_time=(2026,12,22,0,0,0));item.compress_type=zipfile.ZIP_DEFLATED;item.external_attr=0o100644<<16
  out.writestr(item,changes[added],compresslevel=6)
 with zipfile.ZipFile(dst) as new:
  assert new.testzip() is None
  actual={n[len(root):] for n in old.namelist() if old.read(n)!=new.read(n)}
  assert actual==set(changes)-{added},actual
  assert all(new.read(root+n)==old.read(root+n) for n in ['GamesTech_HU_DUPLA_KATT_LINUX','GamesTech_HU_Professional_Hub_V2.0.34_Linux','gamestech_worker_windows.ps1','gamestech_detect_windows.ps1','gamestech_guarded_windows.ps1'])
  assert all(sha(new.read(root+n))==h for n,h in sums.items())
  print('UNCHANGED_OUTER_MEMBERS',len(old.namelist())-len(actual),'CHANGES',sorted(actual))
 print('CANDIDATE_SHA256',sha(dst.read_bytes()))
