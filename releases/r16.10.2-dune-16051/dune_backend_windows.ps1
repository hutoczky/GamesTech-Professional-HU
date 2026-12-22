param([ValidateSet('install','diagnostics','restore','extract-dlc')][string]$Action='diagnostics',[string]$Game='')
$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$R=Split-Path -Parent $MyInvocation.MyCommand.Path;$P=Join-Path $R 'payload';$Meta=Join-Path $P 'HU.locmeta';$Loc=Join-Path $P 'HU_full.locres';$Begin='; BEGIN GAMESTECH DUNE HU MULTI-SAFE';$End='; END GAMESTECH DUNE HU MULTI-SAFE';$LocPath='%GAMEDIR%Content/Localization/HU'
function Valid($g){Test-Path -LiteralPath (Join-Path $g 'DuneSandbox\Content\Paks') -PathType Container}
function State($g){$h=[Security.Cryptography.SHA256]::Create();$b=[Text.Encoding]::UTF8.GetBytes(([IO.Path]::GetFullPath($g)).ToLowerInvariant());$x=([BitConverter]::ToString($h.ComputeHash($b))).Replace('-','').ToLowerInvariant().Substring(0,16);Join-Path $env:LOCALAPPDATA ('GamesTech\DuneAwakeningHU\'+$x)}
function Strip($t){$o=@();$in=$false;foreach($l in ($t -split "`r?`n")){if($l.Trim() -eq $Begin){$in=$true;continue};if($in -and $l.Trim() -eq $End){$in=$false;continue};if(-not $in){$o+=$l}};($o -join "`r`n").TrimEnd()+"`r`n"}
function CleanIntl($t){$o=@();$insec=$false;foreach($l in ($t -split "`r?`n")){$st=$l.Trim();if($st.StartsWith('[')){$insec=($st.ToLowerInvariant() -eq '[internationalization]')};$probe=$st.TrimStart([char[]]'!+');if($insec -and $probe.ToLowerInvariant().StartsWith('localizationpaths=')){continue};$o+=$l};($o -join "`r`n").TrimEnd()+"`r`n"}
function Export-DlcCandidates($g){
  $base=Join-Path (State $g) 'DLC_Extraction';$out=Join-Path $base 'latest';if(Test-Path $out){Remove-Item $out -Recurse -Force};$loose=Join-Path $out 'loose_localization';New-Item -ItemType Directory -Force $loose|Out-Null
  $rows=New-Object System.Collections.Generic.List[string];$copied=0
  $roots=@((Join-Path $g 'DuneSandbox\Content\Localization'),(Join-Path $g 'DuneSandbox\Plugins'))
  foreach($sr in $roots){if(-not(Test-Path $sr)){continue};Get-ChildItem $sr -Recurse -File -ErrorAction SilentlyContinue | Where-Object {$_.Extension.ToLowerInvariant() -in @('.locres','.locmeta','.archive','.po','.csv','.json')} | ForEach-Object {
      $rel=$_.FullName.Substring([IO.Path]::GetFullPath($g).TrimEnd('\').Length).TrimStart('\');if($rel.Replace('\','/').Contains('Content/Localization/HU/')){return};$safe=($rel -replace '[^A-Za-z0-9._-]','__');Copy-Item $_.FullName (Join-Path $loose $safe) -Force;$copied++;$rows.Add("LOOSE`t$rel`t$($_.Length)")
  }}
  $inv=Join-Path $out 'DLC_ARCHIVE_INVENTORY.tsv';"relative_path`tsize_bytes`tmtime_utc"|Set-Content $inv -Encoding UTF8;$pak=Join-Path $g 'DuneSandbox\Content\Paks';$archives=0
  if(Test-Path $pak){Get-ChildItem $pak -Recurse -File -ErrorAction SilentlyContinue | Where-Object {$_.Extension.ToLowerInvariant() -in @('.pak','.utoc','.ucas')} | Select-Object -First 4096 | ForEach-Object {$rel=$_.FullName.Substring([IO.Path]::GetFullPath($g).TrimEnd('\').Length).TrimStart('\');"$rel`t$($_.Length)`t$($_.LastWriteTimeUtc.ToString('o'))"|Add-Content $inv -Encoding UTF8;$archives++}}
  $rep=@("GamesTech Dune: Awakening DLC extraction status","================================================","Dune 1.6 előzetes: a fordítás még nem teljes.","A HUB továbbra sem talál ki fejlesztői vagy nem lokalizált asset-szöveget.","","Laza lokalizációs jelöltek exportálva: $copied","PAK/UTOC/UCAS archívumok leltározva: $archives","","Az export/leltár funkció a későbbi játékfrissítések új lokalizációs kulcsainak felderítésére maradt meg. A mély asset-feldolgozás USMAP nélkül nem tekinthető teljesnek.")
  $rep|Set-Content (Join-Path $out 'DLC_SCAN_REPORT.txt') -Encoding UTF8;Write-Host "[INFO] Dune DLC előkészítés: $out";Write-Host "[INFO] DLC loose jelöltek: $copied; archívumok: $archives. A fordítás még nem teljes.";return $out
}
if(-not(Valid $Game)){throw 'Nem érvényes Dune: Awakening játékmappa.'}
$Game=(Get-Item -LiteralPath $Game).FullName
$tm=Join-Path $Game 'DuneSandbox\Content\Localization\HU\HU.locmeta';$tl=Join-Path $Game 'DuneSandbox\Content\Localization\HU\en\HU.locres';$ini=Join-Path $Game 'DuneSandbox\Config\UserGame.ini';$s=State $Game
$metaHash='71ece1e1efa3d724003c7c0b2b7f4b17c3ead6da7a9f62ec6d44554ae29184cb';$locHash='331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f';$oldHash='21f86f95458af79153102eb65e8a4559c56fbeb0f66a6411afe9b97701742180';$notice='Dune 1.6.05.1 / 1.6.05.0 előzetes: az angol forrás azonos (55 515 rekord); játékbeli próba szükséges.'
function Hash($p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
function Check-Build {
 $common=Split-Path -Parent $Game
 $mf=Join-Path (Split-Path -Parent $common) 'appmanifest_1172710.acf'
 if((Split-Path -Leaf $common) -ine 'common' -or -not(Test-Path -LiteralPath $mf -PathType Leaf)){throw 'A Steam build nem ellenőrizhető.'}
 $txt=[IO.File]::ReadAllText($mf)
 $appid=[regex]::Match($txt,'"appid"\s*"([^"\r\n]+)"').Groups[1].Value
 $build=[regex]::Match($txt,'"buildid"\s*"([^"\r\n]+)"').Groups[1].Value
 $dir=[regex]::Match($txt,'"installdir"\s*"([^"\r\n]+)"').Groups[1].Value
 $flags=[regex]::Match($txt,'"StateFlags"\s*"([^"\r\n]+)"').Groups[1].Value
 if($appid -ne '1172710' -or $build -notin @('27415414','27483329') -or $dir -ine (Split-Path -Leaf $Game) -or ($flags -ne '4')){throw 'Csak a 27415414 vagy 27483329 Steam buildhez; a játék vagy a frissítés nem megfelelő.'}
 $dep=[regex]::Matches($txt,'(?ms)^[ \t]*"InstalledDepots"[ \t]*\r?\n[ \t]*\{(.*?)^\t\}[ \t]*\r?$')
 if($dep.Count -ne 1){throw 'A Steam telepített depók jegyzéke nem egyértelmű.'}
 $baseDepot=if($build -eq '27415414'){'7119258438704774464'}else{'8832873362826645863'}
 foreach($want in @(@('1172711',$baseDepot,$true),@('3604191','1970619944737853826',$false))) {
  $found=[regex]::Matches($dep[0].Groups[1].Value,('(?ms)^\t\t"'+$want[0]+'"[ \t]*\r?\n[ \t]*\{(.*?)^\t\t\}[ \t]*\r?$'))
  if($found.Count -eq 0 -and -not $want[2]){continue}
  if($found.Count -ne 1){throw 'A telepített Steam depó nem egyezik az ellenőrzött builddel.'}
  $dm=[regex]::Matches($found[0].Groups[1].Value,'"manifest"\s*"([^"]+)"')
  if($dm.Count -ne 1 -or $dm[0].Groups[1].Value -ne $want[1]){throw 'A telepített Steam depó nem egyezik az ellenőrzött builddel.'}
 }
 $en=Join-Path $Game 'DuneSandbox\Content\Localization\Game\en\Game.locres'
 if(Test-Path -LiteralPath $en){
  if(-not(Test-Path -LiteralPath $en -PathType Leaf)){throw 'Az eredeti angol Game.locres nem ellenőrizhető.'}
  $parent=$en
  while($parent) {
   if(((Get-Item -LiteralPath $parent -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Hivatkozásra mutató angol nyelvi forrás; leállítva.'}
   $parent=Split-Path -Parent $parent
  }
  if((Get-Item -LiteralPath $en).Length -ne 7484710 -or (Hash $en) -ne 'f42d16d65bd8df3f2c714dd7928a966fbaed6927c7b3240388038d58e26764a9'){throw 'Az angol nyelvi forrás nem egyezik az ellenőrzött builddel.'}
 }else{
  $archiveHashes=@(@('pakchunk0-Windows.utoc','dc48c9453c227db3f0a21bfc5c1dd6fa41cbb0da30aba46835f3e3f757b8ae51'),@('global.utoc','73564408734b2cbba2aad919e1bb44b1094480fd9ed2381297a08aef33437f63'))
  if($build -eq '27483329'){$archiveHashes=@(@('pakchunk0-Windows.utoc','4f4a2b6bb9bcab205e7ece4c88eb88ff4bde958a07593aa8e9231801503dd4b5'),@('global.utoc','78f8773bc2fc157404721ad3dd2074d473fbf52290cda75a3580cf317872f7cb'),@('pakchunk0-Windows.pak','d517f270d8116ce4a917d7c44e9b053d8f7594ad5f4bfeb1e76e2fce3f4adc64'))}
  foreach($spec in $archiveHashes) {
   $toc=Join-Path $Game ('DuneSandbox\\Content\\Paks\\'+$spec[0])
   if(-not(Test-Path -LiteralPath $toc -PathType Leaf)){throw 'A csomagolt Steam forrás indexe hiányzik.'}
   $parent=$toc
   while($parent) {
    if(((Get-Item -LiteralPath $parent -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Hivatkozásra mutató Steam index; leállítva.'}
    $parent=Split-Path -Parent $parent
   }
   if((Hash $toc) -ne $spec[1]){throw 'A csomagolt Steam forrás indexe nem egyezik.'}
  }
 }
}
$items=@(@($tm,'HU.locmeta.bak'),@($tl,'HU.locres.bak'),@($ini,'UserGame.ini.bak'))
foreach($q in $items){$p=$q[0];while($p -and $p -ine $Game){if(Test-Path -LiteralPath $p){if(((Get-Item -LiteralPath $p -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Hivatkozásra mutató célútvonal; leállítva.'}};$p=Split-Path -Parent $p}}
function Save-Original([bool]$create){
 $count=0;foreach($q in $items){if(Test-Path -LiteralPath (Join-Path $s ($q[1]+'.exists'))){$count++}}
 if($count -eq 0){if(-not $create){throw 'Nincs GamesTech mentés; nem törlünk fájlt.'};New-Item -ItemType Directory -Force -Path $s|Out-Null;foreach($q in $items){$present=Test-Path -LiteralPath $q[0] -PathType Leaf;if($present){Copy-Item -LiteralPath $q[0] -Destination (Join-Path $s $q[1]) -Force};[IO.File]::WriteAllText((Join-Path $s ($q[1]+'.exists')),$(if($present){'1'}else{'0'}))}}
 foreach($q in $items){$f=Join-Path $s ($q[1]+'.exists');if(-not(Test-Path -LiteralPath $f -PathType Leaf)){throw 'Hiányos eredeti mentés.'};$flag=[IO.File]::ReadAllText($f).Trim();if($flag -notin @('0','1') -or ($flag -eq '1' -and -not(Test-Path -LiteralPath (Join-Path $s $q[1]) -PathType Leaf))){throw 'Hiányos eredeti mentés.'}}
}
function Write-Atomic($p,[byte[]]$data){
 $parent=Split-Path -Parent $p;New-Item -ItemType Directory -Force -Path $parent|Out-Null
 $tmp=Join-Path $parent ('.gamestech-'+[guid]::NewGuid().ToString('N'))
 try{[IO.File]::WriteAllBytes($tmp,$data);if([IO.File]::Exists($p)){[IO.File]::Replace($tmp,$p,($tmp+'.old'));[IO.File]::Delete($tmp+'.old')}else{[IO.File]::Move($tmp,$p)}}finally{if([IO.File]::Exists($tmp)){[IO.File]::Delete($tmp)}}
}
function Apply-Transaction([object[]]$values){
 $before=New-Object 'System.Collections.Generic.List[object]'
 foreach($q in $items){if([IO.File]::Exists($q[0])){$before.Add([IO.File]::ReadAllBytes($q[0]))}else{$before.Add($null)}}
 try{for($i=0;$i -lt $items.Count;$i++){if($null -eq $values[$i]){[IO.File]::Delete($items[$i][0])}else{Write-Atomic $items[$i][0] $values[$i]}}}
 catch{for($i=0;$i -lt $items.Count;$i++){if($null -eq $before[$i]){[IO.File]::Delete($items[$i][0])}else{Write-Atomic $items[$i][0] $before[$i]}};throw}
}
if($Action -in @('install','diagnostics')){Check-Build}
switch($Action){
'install'{
 if((Hash $Meta) -ne $metaHash -or (Hash $Loc) -ne $locHash){throw 'Sérült magyarítási payload.'}
 if([IO.File]::Exists($tm) -and (Hash $tm) -ne $metaHash){throw 'Idegen HU.locmeta módosítás.'}
 if([IO.File]::Exists($tl) -and (Hash $tl) -notin @($locHash,$oldHash,'29df669e710e3f6496563d776abb33fb27ae2182093fb22e1d8253605cf50d0e')){throw 'Idegen HU.locres módosítás.'}
 Save-Original $true
 $t=if(Test-Path -LiteralPath $ini){[IO.File]::ReadAllText($ini)}else{''}
 if(([regex]::Matches($t,[regex]::Escape($Begin))).Count -ne ([regex]::Matches($t,[regex]::Escape($End))).Count){throw 'Sérült korábbi INI blokk.'}
 $t=(Strip $t).TrimEnd();if(-not $t.EndsWith('[Internationalization]',[StringComparison]::OrdinalIgnoreCase)){$t+="`r`n`r`n[Internationalization]"};$t+="`r`n$Begin`r`n!LocalizationPaths=ClearArray`r`n+LocalizationPaths=$LocPath`r`n$End`r`n"
 $values=New-Object 'System.Collections.Generic.List[object]';$values.Add([IO.File]::ReadAllBytes($Meta));$values.Add([IO.File]::ReadAllBytes($Loc));$values.Add([Text.UTF8Encoding]::new($false).GetBytes($t));Apply-Transaction ($values.ToArray())
 [IO.File]::WriteAllText((Join-Path $s 'installed_ini.sha256'),(Hash $ini))
 Write-Output '[OK] Dune 1.6 előzetes telepítve.';Write-Output ('[INFO] '+$notice)
}
'diagnostics'{
 if(-not([IO.File]::Exists($tm) -and [IO.File]::Exists($tl) -and [IO.File]::Exists($ini))){throw 'Hiányzó telepített fájl.'}
 $t=[IO.File]::ReadAllText($ini);if((Hash $tm) -ne $metaHash -or (Hash $tl) -ne $locHash -or -not $t.Contains($LocPath) -or -not $t.Contains($Begin)){throw 'Fájl- vagy INI-eltérés.'}
 Write-Output '[OK] Fájlok sértetlenek, INI bejegyzés megvan.';Write-Output ('[INFO] '+$notice)
}
'extract-dlc'{Export-DlcCandidates $Game|Out-Null}
'restore'{
 Save-Original $false
 if([IO.File]::Exists($tm) -and (Hash $tm) -ne $metaHash){throw 'Idegen HU.locmeta módosítás.'}
 if([IO.File]::Exists($tl) -and (Hash $tl) -notin @($locHash,$oldHash,'29df669e710e3f6496563d776abb33fb27ae2182093fb22e1d8253605cf50d0e')){throw 'Idegen HU.locres módosítás.'}
 if([IO.File]::Exists($ini) -and -not ([IO.File]::ReadAllText($ini)).Contains($Begin)){throw 'A GamesTech INI blokk hiányzik.'}
 $recorded=Join-Path $s 'installed_ini.sha256';if(Test-Path -LiteralPath $recorded){if(-not [IO.File]::Exists($ini) -or (Hash $ini) -ne [IO.File]::ReadAllText($recorded).Trim()){throw 'A konfiguráció módosult; az eredeti mentést megőrizzük.'}}
 $values=New-Object 'System.Collections.Generic.List[object]';foreach($q in $items){if([IO.File]::ReadAllText((Join-Path $s ($q[1]+'.exists'))).Trim() -eq '1'){$values.Add([IO.File]::ReadAllBytes((Join-Path $s $q[1])))}else{$values.Add($null)}};Apply-Transaction ($values.ToArray())
 foreach($q in $items){foreach($n in @($q[1],($q[1]+'.exists'))){$p=Join-Path $s $n;if(Test-Path -LiteralPath $p){Remove-Item -LiteralPath $p -Force}}}
 if(Test-Path -LiteralPath $recorded){Remove-Item -LiteralPath $recorded -Force}
 Write-Output '[OK] Dune eredeti mentett állapota visszaállítva.'
}
}
