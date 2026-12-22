import hashlib,json,sys,zipfile,copy,io
from pathlib import Path
src,dst=map(Path,sys.argv[1:3])
here=Path(__file__).parent
def sha(x):return hashlib.sha256(x).hexdigest()
assert sha(src.read_bytes())=="acd4987d040fbaff38b15af4b724a11bef5f79d4aeb813b44704b0912b61a449"
def one(s,a,b):
 assert s.count(a)==1, (a[:100],s.count(a))
 return s.replace(a,b)
with zipfile.ZipFile(src) as old:
 root=old.namelist()[0]
 assert root.endswith("/") and all(n.startswith(root) for n in old.namelist())
 newroot=root.replace("R16.9.2_BEAMNG_R99","R16.10_WINDOWS_RESPONSIVE")
 assert newroot!=root
 ui=old.read(root+"GamesTech_HU_Windows_UI.ps1")
 assert sha(ui)=="9f4e8810a8a0b6b3623afd99fac2b65f20da7357b63793bb003cf57ffd531418"
 s=ui.decode("utf-8-sig").replace("\r\n","\n")
 s=one(s,"$script:root=Split-Path -Parent $MyInvocation.MyCommand.Path","$script:root=Split-Path -Parent $MyInvocation.MyCommand.Path\nAdd-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $script:root 'source\\ResponsiveHub.cs'))) -ReferencedAssemblies 'System.dll','System.Core.dll','System.Drawing.dll'")
 s=one(s,"$script:process=$null\n$script:outputlog=''\n$script:errorlog=''","$script:worker=$null\n$script:mainImageJob=$null\n$script:thumbJobs=@()")
 s=one(s,"$script:detectDeadline=[datetime]::MinValue","$script:detectDeadline=[datetime]::MinValue\nfunction New-ImageJob([string]$path,[string]$fallback=''){return [GamesTech.Hub.ImageJob]::new($path,$fallback)}")
 # Preview runs on its dialog UI thread; image decoding is asynchronous.
 s=one(s," if(-not(Test-Path -LiteralPath $path -PathType Leaf)){$path=Join-Path $script:root 'assets\\selector.png'}"," $fallback=Join-Path $script:root 'assets\\selector.png'")
 s=one(s," $art=$null\n try{\n  $art=[System.Drawing.Image]::FromFile($path)"," $job=$null\n $previewTimer=$null\n try{\n  $job=New-ImageJob $path $fallback")
 s=one(s,"  $picture.Image=$art\n  $viewer.Controls.Add($picture);$viewer.Controls.Add($close)","  $viewer.Controls.Add($picture);$viewer.Controls.Add($close)\n  $previewTimer=New-Object Windows.Forms.Timer\n  $previewTimer.Interval=100\n  $previewTimer.Add_Tick({if($job.Done){$previewTimer.Stop();$picture.Image=$job.Take()}}.GetNewClosure())\n  $previewTimer.Start()")
 s=one(s,"  if($viewer){$viewer.Dispose()}\n  if($art){$art.Dispose()}","  if($previewTimer){$previewTimer.Stop();$previewTimer.Dispose()}\n  if($job){$job.Abandon()}\n  if($viewer){if($picture -and $picture.Image){$picture.Image.Dispose()};$viewer.Dispose()}")
 a=s.index(" if(-not(Test-Path $p))"); b=s.index(" $script:pathText.Text",a)
 s=s[:a]+""" if($script:mainImageJob){$script:mainImageJob.Abandon()}
 if($script:mainPic.Image){$script:mainPic.Image.Dispose();$script:mainPic.Image=$null}
 $script:mainImageJob=New-ImageJob $p (Join-Path $script:root 'assets\\selector.png')
"""+s[b:]
 # Correct the stale R16.6 Windows UI labels using the actual unchanged R16.9.2 payload.
 s=s.replace("V1.6 ELŐZETES","1.6.05.0 ELŐZETES").replace("V1.6 – ELŐZETES","1.6.05.0 – ELŐZETES")
 s=s.replace("49 671 hozzárendelt rekord.`n5 674 még feldolgozatlan.`nJátékpróba szükséges.","Steam build 27415414.`nMás buildre nem telepíthető.`nJátékpróba szükséges.")
 s=s.replace("Dune 1.6 előzetes' '49 671 rekord hozzárendelve, 5 674 még angol. Steam build 26983797.","Dune 1.6.05.0 előzetes' 'Kizárólag Steam build 27415414.")
 s=s.replace("Dune 1.6 előzetes, 5 674 rekord még angol. Kizárólag Steam build 26983797.","Dune 1.6.05.0 előzetes. Kizárólag Steam build 27415414.")
 s=s.replace("6 399 / 30 810 magyar rekord.","30 343 magyar rekord.").replace("R16.6 előzetes • 15 játék","R16.10 • 15 játék").replace("R16.3 ELŐZETES • Subnautica 2","R16.10 • Windows válaszképességi javítás")
 # One worker at a time; all disk/process/pipe handling is in a background thread.
 a=s.index(" $logdir=Join-Path $env:LOCALAPPDATA"); b=s.index("\nfunction Launch-Installer",a)
 s=s[:a]+""" Start-HubTask (Join-Path $script:root 'gamestech_worker_windows.ps1') ([string[]]@('-GameId',$g.Id,'-Action',$mode,'-Game',$path)) $g.Id $mode
}
function Start-HubTask([string]$ps,[string[]]$argsList,[string]$gid,[string]$mode){
 if($script:busy){return}
 try{
  $script:taskKind=if($mode -in @('resolve','auto')){'detect'}else{'installer'}
  $script:detectDeadline=[datetime]::UtcNow.AddSeconds(30)
  $script:detectGameId=$gid
  $script:operation=$mode
  $script:worker=[GamesTech.Hub.Worker]::new($ps,$script:root,(Join-Path $env:LOCALAPPDATA 'GamesTech\\HUHub\\Logs'),$gid,$argsList)
  $script:busy=$true
  $script:progress.Visible=$true
  Set-Status 'Művelet folyamatban...' 'A keresés, ellenőrzés és kibontás külön folyamatban fut.'
 }catch{$script:busy=$false;$script:worker=$null;$script:progress.Visible=$false;Set-Status 'Indítási hiba' $_.Exception.Message}
}
function Cancel-Detection([string]$message){
 if($script:worker){$script:worker.Cancel()}
 $script:worker=$null;$script:busy=$false;$script:taskKind='';$script:progress.Visible=$false
 Set-Status $message 'Tallózd közvetlenül a játék mappáját. A HUB használható.'
}
"""+s[b:]
 a=s.index(" if(Test-Path -LiteralPath $thumb -PathType Leaf)");b=s.index(" $preview.Add_Disposed",a)
 s=s[:a]+""" $script:thumbJobs+=@{Control=$preview;Job=(New-ImageJob $thumb)}
"""+s[b:]
 a=s.index(" if($script:busy){Set-Status 'Keresés folyamatban'"); b=s.index("} | Out-Null\nActionBtn 'TALLÓZÁS'",a)
 s=s[:a]+""" if($script:busy){
  if($script:taskKind -eq 'detect'){Cancel-Detection 'Keresés megszakítva.'}
  else{Set-Status 'Művelet folyamatban' 'A telepítés biztonságos befejezéséig várj.'}
  return
 }
 $g=$script:games[$script:selected]
 Start-HubTask (Join-Path $script:root 'gamestech_detect_windows.ps1') ([string[]]@('-Id',$g.Id)) $g.Id 'auto'
"""+s[b:]
 s=one(s,"$dlg.ShowDialog()","$dlg.ShowDialog($form)")
 a=s.index("$script:timer.Interval=650"); b=s.index("$script:timer.Start()",a)
 s=s[:a]+"""$script:timer.Interval=100
$script:timer.Add_Tick({
 if($script:mainImageJob -and $script:mainImageJob.Done){
  $script:mainPic.Image=$script:mainImageJob.Take();$script:mainImageJob=$null
 }
 $pending=@()
 foreach($item in $script:thumbJobs){if($item.Job.Done){$item.Control.Image=$item.Job.Take()}else{$pending+=,$item}}
 $script:thumbJobs=$pending
 if(-not $script:busy -or -not $script:worker){return}
 if($script:taskKind -eq 'detect' -and -not $script:worker.Done -and [datetime]::UtcNow -ge $script:detectDeadline){
  Cancel-Detection 'A keresés időkorlátja lejárt.';return
 }
 $out=$script:worker.Output
 if(-not $script:worker.Done){
  $recent=($out -split '`r?`n' | Where-Object {$_} | Select-Object -Last 3) -join ' / '
  if($recent){$script:lblDetail.Text=$recent}
  return
 }
 $exit=$script:worker.ExitCode;$err=$script:worker.Error
 $script:worker=$null;$script:busy=$false;$script:progress.Visible=$false
 if($script:taskKind -eq 'detect'){
  $found=''
  if($exit -eq 0){$found=([string]($out.Trim() -split "\\r?\\n" | Select-Object -Last 1)).Trim()}
  $gid=$script:detectGameId
  $gg=$script:games | Where-Object {$_.Id -eq $gid} | Select-Object -First 1
  if($gg -and $found){$script:gamepaths[$gid]=$found;if($script:games[$script:selected].Id -eq $gid){$script:pathText.Text=$found};Set-Status 'Játékmappa megtalálva' $found}
  else{Set-Status 'Nincs egyértelmű találat' $(if($err){$err}else{'Steam / ismert játékhelyek ellenőrizve. Választhatsz Tallózást.'})}
 }else{
  $detail=($out -split "\\r?\\n" | Where-Object {$_} | Select-Object -Last 5) -join ' / '
  if($exit -ne 0){Set-Status ('Műveleti hiba ('+$exit+')') ($detail+' '+$err)}
  else{if($script:detectGameId -eq 'dune' -and $script:operation -ne 'restore'){Set-Status 'Dune: játékpróba szükséges' $detail}else{Set-Status 'Művelet befejeződött' $detail}}
 }
 $script:taskKind=''
})
$form.Add_FormClosing({param($sender,$eventArgs)
 if($script:busy){
  if($script:taskKind -eq 'detect'){Cancel-Detection 'Keresés megszakítva.'}
  else{$eventArgs.Cancel=$true;Set-Status 'Művelet folyamatban' 'A biztonságos befejezésig az ablak nyitva marad.';return}
 }
 $script:timer.Stop()
 if($script:mainImageJob){$script:mainImageJob.Abandon()}
 foreach($item in $script:thumbJobs){$item.Job.Abandon()}
})
"""+s[b:]
 assert "$script:process" not in s and "Start-Process" not in s and "Get-Content" not in s and "FromFile" not in s
 s=s.replace("-split '`r?`n'","-split '\\r?\\n'")
 changes={"GamesTech_HU_Windows_UI.ps1":s.encode("utf-8-sig"),"source/ResponsiveHub.cs":(here/"ResponsiveHub.cs").read_bytes()}
 for f in ("gamestech_worker_windows.ps1","gamestech_guarded_windows.ps1"):
  raw=old.read(root+f)
  # Hidden backend command lines must fail with an actionable error rather than wait for invisible standard input.
  changes[f]=raw.replace(b"powershell.exe -NoProfile -ExecutionPolicy",b"powershell.exe -NoProfile -NonInteractive -ExecutionPolicy")
  assert changes[f]!=raw
 version="2.0.34-r16.10-windows-responsive"
 for f in ("GamesTech_HU_Update_Linux.py","GamesTech_HU_Update_Windows.ps1"):
  changes[f]=old.read(root+f).replace(b"2.0.34-r16.6-preview",version.encode())
 original_bundle=old.read(root+"bundle.zip")
 assert sha(original_bundle)=="8eaf740f44964ea425a5f5a28231b91ab7b2e50ada32aef2fd199b6a549c89c6"
 inner_buf=io.BytesIO()
 with zipfile.ZipFile(io.BytesIO(original_bundle)) as src_inner:
  with zipfile.ZipFile(inner_buf,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out_inner:
   for item in src_inner.infolist():
    data=src_inner.read(item)
    if item.filename=="dune/backend_windows.ps1":
     assert sha(data)=="24feb2aa4c852791f4e30d9ed9c27bd538a2fc9622106a533ab1a61b85f7b948"
     needle=b"function Valid($g){Test-Path (Join-Path $g "
     assert data.count(needle)==1
     data=data.replace(needle,b"function Valid($g){Test-Path -LiteralPath (Join-Path $g ")
     # The entire remainder, including build/depot/hash checks, is unchanged.
     assert sha(data.replace(b"function Valid($g){Test-Path -LiteralPath (Join-Path $g ",needle))=="24feb2aa4c852791f4e30d9ed9c27bd538a2fc9622106a533ab1a61b85f7b948"
     dune_backend_sha=sha(data)
    out_inner.writestr(copy.copy(item),data)
 new_bundle=inner_buf.getvalue()
 with zipfile.ZipFile(io.BytesIO(original_bundle)) as a, zipfile.ZipFile(io.BytesIO(new_bundle)) as b:
  assert b.testzip() is None
  assert a.namelist()==b.namelist() and len(set(a.namelist()))==len(a.namelist())
  changed_inner=[n for n in a.namelist() if sha(a.read(n))!=sha(b.read(n))]
  assert changed_inner==["dune/backend_windows.ps1"],changed_inner
  assert all(a.getinfo(n).external_attr==b.getinfo(n).external_attr for n in a.namelist())
  print("UNCHANGED_INNER_MEMBERS",len(a.namelist())-1,"CHANGED_ONLY",changed_inner[0],"NEW_BACKEND_SHA",dune_backend_sha)
 changes["bundle.zip"]=new_bundle
 m=json.loads(old.read(root+"release_manifest.json"))
 m["local_bundle_sha256"]=sha(new_bundle)
 m["r1610_dune_windows_literal_path"]={"changed_only":"dune/backend_windows.ps1","before_sha256":"24feb2aa4c852791f4e30d9ed9c27bd538a2fc9622106a533ab1a61b85f7b948","after_sha256":dune_backend_sha,"prior_bundle_sha256":sha(original_bundle),"new_bundle_sha256":sha(new_bundle),"payload_data_unchanged":True}
 m["version"]=version;m["windows_responsiveness"]="Main/core image decoding, worker launch, log and pipe reads run off GUI thread; cancellation for search; install is not forcibly terminated."
 changes["release_manifest.json"]=(json.dumps(m,ensure_ascii=False,indent=2)+"\n").encode()
 changes["R16.10_WINDOWS_RESPONSIVE_README_HU.txt"]=("Windows: R16.10 javítás. A fordítási adatfájlok bájtra változatlanok. Dune Windows: a játékmappa ellenőrzése literális útvonalat használ. Az automatikus felismerés második megnyomásra megszakítható. A telepítés alatt az ablak válaszképes marad, de nem szakítja meg a játékfájlok módosítását.\nA játékspecifikus buildvédelem változatlan.\n").encode()
 with zipfile.ZipFile(dst,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out:
  for i in old.infolist():
   if i.filename==root+"source/ResponsiveHub.cs":raise RuntimeError("unexpected existing helper")
   rel=i.filename[len(root):];entry=copy.copy(i);entry.filename=newroot+rel;out.writestr(entry,changes.pop(rel) if rel in changes else old.read(i))
  for rel,data in changes.items():
   entry=zipfile.ZipInfo(newroot+rel,date_time=(2026,12,22,0,0,0));entry.compress_type=zipfile.ZIP_DEFLATED;entry.external_attr=0o100644<<16;out.writestr(entry,data,compresslevel=6)
 with zipfile.ZipFile(dst) as new:
  assert new.testzip() is None
  assert sha(new.read(newroot+"bundle.zip"))==sha(new_bundle)
  allowed={"GamesTech_HU_Windows_UI.ps1","gamestech_worker_windows.ps1","gamestech_guarded_windows.ps1","GamesTech_HU_Update_Linux.py","GamesTech_HU_Update_Windows.ps1","release_manifest.json","bundle.zip"}
  actual={i.filename[len(root):] for i in old.infolist() if sha(old.read(i))!=sha(new.read(newroot+i.filename[len(root):]))}
  assert actual==allowed,actual
  for i in old.infolist():
   assert i.external_attr==new.getinfo(newroot+i.filename[len(root):]).external_attr
  print("UNCHANGED_OUTER_MEMBERS_INCLUDING_LINUX_NATIVE_LAUNCHERS",len(old.infolist())-len(actual))
 print("CANDIDATE_SHA256",sha(dst.read_bytes()))
