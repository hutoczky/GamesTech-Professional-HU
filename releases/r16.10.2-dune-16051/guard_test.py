import argparse,hashlib,io,os,pathlib,re,shutil,subprocess,sys,tempfile,zipfile
P=pathlib.Path
parser=argparse.ArgumentParser();parser.add_argument('zip');parser.add_argument('--windows',action='store_true');a=parser.parse_args()
def sha(d):return hashlib.sha256(d).hexdigest()
BUILD={
 '27415414':('7119258438704774464',{'pakchunk0-Windows.utoc':'dc48c9453c227db3f0a21bfc5c1dd6fa41cbb0da30aba46835f3e3f757b8ae51','global.utoc':'73564408734b2cbba2aad919e1bb44b1094480fd9ed2381297a08aef33437f63'}),
 '27483329':('8832873362826645863',{'pakchunk0-Windows.utoc':'4f4a2b6bb9bcab205e7ece4c88eb88ff4bde958a07593aa8e9231801503dd4b5','global.utoc':'78f8773bc2fc157404721ad3dd2074d473fbf52290cda75a3580cf317872f7cb','pakchunk0-Windows.pak':'d517f270d8116ce4a917d7c44e9b053d8f7594ad5f4bfeb1e76e2fce3f4adc64'})
}
with tempfile.TemporaryDirectory(prefix='GT Dune Arviz [test] ') as td:
 t=P(td); original=t/'backend'; original.mkdir(); fixture=t/'fixture'; fixture.mkdir()
 with zipfile.ZipFile(a.zip) as outer:
  root=outer.namelist()[0]
  with zipfile.ZipFile(io.BytesIO(outer.read(root+'bundle.zip'))) as inner:
   name='backend_windows.ps1' if a.windows else 'backend_linux.py'
   for n in [name,'payload/HU.locmeta','payload/HU_full.locres']:
    dst=original/n;dst.parent.mkdir(parents=True,exist_ok=True);dst.write_bytes(inner.read('dune/'+n))
 source=(original/name).read_bytes()
 for n in ['HU.locmeta','HU_full.locres']:assert (original/'payload'/n).is_file()
 assert sha((original/'payload/HU_full.locres').read_bytes())=='331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f'
 env={**os.environ,'LOCALAPPDATA':str(t/'state-win'),'XDG_STATE_HOME':str(t/'state-lin')}
 def game(build,depot,tag):
  g=t/tag/'steamapps/common/DuneAwakening'; p=g/'DuneSandbox/Content/Paks';p.mkdir(parents=True)
  c=g/'DuneSandbox/Config';c.mkdir();(c/'UserGame.ini').write_bytes(b'[Original]\r\nSetting=1\r\n')
  mf=g.parent.parent/'appmanifest_1172710.acf';mf.write_text('"AppState"\n{\n\t"appid" "1172710"\n\t"installdir" "DuneAwakening"\n\t"buildid" "'+build+'"\n\t"StateFlags" "4"\n\t"InstalledDepots"\n\t{\n\t\t"1172711"\n\t\t{\n\t\t\t"manifest" "'+depot+'"\n\t\t}\n\t\t"3604191"\n\t\t{\n\t\t\t"manifest" "1970619944737853826"\n\t\t}\n\t}\n}\n',encoding='utf-8')
  return g,p,c/'UserGame.ini'
 def run(d,g,action,ok,needle=''):
  cmd=['powershell.exe','-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',str(d/name),'-Action',action,'-Game',str(g)] if a.windows else [sys.executable,str(d/name),action,'--game',str(g)]
  r=subprocess.run(cmd,env=env,capture_output=True,encoding='utf-8',errors='replace',timeout=40);txt=r.stdout+r.stderr
  print('DUNE_FIXTURE',action,'expected',ok,'result',r.returncode,txt[-650:])
  assert (r.returncode==0)==ok,(r.returncode,txt)
  if needle:assert needle in txt,txt
 for b,d in [('1','1'),('27415414',BUILD['27483329'][0]),('27483329',BUILD['27415414'][0])]:
  g,p,ini=game(b,d,'reject'+b);before=ini.read_bytes()
  run(original,g,'install',False,'27415414' if b=='1' else 'depó')
  assert ini.read_bytes()==before and not(g/'DuneSandbox/Content/Localization/HU').exists()
 # Production guard must not accept synthetic archive or omit its source validation.
 for b,(depot,hashes) in BUILD.items():
  g,p,ini=game(b,depot,'unmodified'+b);before=ini.read_bytes()
  for f in hashes:(p/f).write_bytes(('synthetic '+b+' '+f).encode())
  run(original,g,'install',False,'index')
  assert ini.read_bytes()==before and not(g/'DuneSandbox/Content/Localization/HU').exists()
  # Test transaction / allowlist using a disposable fixture copy where only archive digest constants are
  # replaced by deterministic fixture digests. The production scripts themselves are never modified.
  test=fixture/b;shutil.copytree(original,test)
  altered=source
  for f,h in hashes.items():assert altered.count(h.encode())==1;altered=altered.replace(h.encode(),sha((p/f).read_bytes()).encode())
  (test/name).write_bytes(altered)
  run(test,g,'install',True)
  hu=g/'DuneSandbox/Content/Localization/HU';assert (hu/'en/HU.locres').read_bytes()==(original/'payload/HU_full.locres').read_bytes()
  assert (hu/'HU.locmeta').read_bytes()==(original/'payload/HU.locmeta').read_bytes()
  run(test,g,'diagnostics',True);run(test,g,'restore',True)
  assert ini.read_bytes()==before and not(hu/'en/HU.locres').exists() and not(hu/'HU.locmeta').exists()
  print('PASS exact build mapping and synthetic install/diagnose/restore',b)
 print('DUNE_GUARD_AND_TRANSACTION_PASS', 'Windows' if a.windows else 'Linux')
