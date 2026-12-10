$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$root=$env:RUNNER_TEMP
$pkg=Get-ChildItem -LiteralPath (Join-Path $root 'hub-audit') -Directory | Select-Object -First 1
if(-not $pkg){throw 'Missing HUB'}
$hub=$pkg.FullName
$inner=Join-Path $root 'hub-inner'
Expand-Archive -LiteralPath (Join-Path $hub 'bundle.zip') -DestinationPath $inner
# R16.4 Windows 5.1 candidate: preserve every source byte, add UTF-8 BOM to the two failing scripts.
foreach($relative in @('elite\backend_windows.ps1','subtlc\sub2_ui_windows.ps1')){
 $target=Join-Path $inner $relative
 $bytes=[IO.File]::ReadAllBytes($target)
 if($bytes.Length -lt 3 -or $bytes[0] -ne 239 -or $bytes[1] -ne 187 -or $bytes[2] -ne 191){
  $utf8=[Text.UTF8Encoding]::new($false,$true)
  [void]$utf8.GetString($bytes)
  [IO.File]::WriteAllBytes($target,([byte[]](239,187,191)+$bytes))
 }
}
$fail=New-Object 'System.Collections.Generic.List[string]'
$pass=0
function Check([string]$name,[bool]$ok){
 if($ok){$script:pass++;Write-Host "PASS $name"}else{$script:fail.Add($name);Write-Host "FAIL $name"}
}
foreach($f in @(Get-ChildItem -LiteralPath $hub -Recurse -Filter '*.ps1' -File)+@(Get-ChildItem -LiteralPath $inner -Recurse -Filter '*.ps1' -File)){
 $tokens=$null;$errors=$null
 [void][System.Management.Automation.Language.Parser]::ParseFile($f.FullName,[ref]$tokens,[ref]$errors)
 Check ('Windows PowerShell 5.1 AST '+$f.FullName) (@($errors).Count -eq 0)
 foreach($e in $errors){Write-Host $e.Message}
}
. (Join-Path $hub 'gamestech_detect_windows.ps1')
$cases=@(
 @{Id='dune';AppId='1172710';Name='Dune Awakening';Marker='DuneSandbox\Content\Paks';File=@('DuneSandbox\Content\Paks\pakchunk0-Windows.pak')},
 @{Id='honeycomb';AppId='1510440';Name='Honeycomb';Marker='Honeycomb\Content\Paks';File=@('Honeycomb\Content\Paks\fixture')},
 @{Id='starfield';AppId='1716740';Name='Starfield';Marker='Starfield.exe';File=@('Starfield.exe')},
 @{Id='subnautica2';AppId='1962700';Name='Subnautica2';Marker='Subnautica2\Content\Paks';File=@('Subnautica2\Content\Paks\fixture')},
 @{Id='tlc';AppId='1783560';Name='The Last Caretaker';Marker='Voyage\Content\Paks';File=@('Voyage\Content\Paks\fixture')},
 @{Id='scrap';AppId='387990';Name='Scrap Mechanic';Marker='Data\Gui\Language\English';File=@('Data\Gui\Language\English\fixture')},
 @{Id='myst4';AppId='';Name='Myst IV Revelation';Marker='data\english\data.m4b';File=@('data\english\data.m4b')},
 @{Id='myst5';AppId='';Name='Myst V End of Ages';Marker='dat';File=@('dat\fixture','MystV.exe')},
 @{Id='7dtd';AppId='251570';Name='7 Days To Die';Marker='7DaysToDie.exe';File=@('7DaysToDie.exe')},
 @{Id='peripeteia';AppId='1437760';Name='Peripeteia';Marker='Peripeteia.exe';File=@('Peripeteia.exe')},
 @{Id='elite';AppId='359320';Name='Elite Dangerous';Marker='Products';File=@('Products\fixture')},
 @{Id='aion2';AppId='3393110';Name='AION 2';Marker='Aion2\Content';File=@('Aion2\Content\fixture')},
 @{Id='nomad';AppId='2223980';Name='Nomad Drive';Marker='Nomad Drive.exe';File=@('Nomad Drive.exe','Nomad Drive_Data\fixture')},
 @{Id='mainseq';AppId='3640620';Name='Main Sequence Demo';Marker='Windows\MainSequence\Content\Paks';File=@('Windows\MainSequence\Content\Paks\pakchunk0-Windows.pak','Windows\MainSequence\Content\Paks\pakchunk0-Windows.utoc')}
)
foreach($g in $cases){
 $lib=Join-Path $root ('fixture_'+$g.Id+'_Árvíz [teszt]')
 $apps=Join-Path $lib 'steamapps';$common=Join-Path $apps 'common';$game=Join-Path $common $g.Name
 foreach($file in $g.File){
   $p=Join-Path $game $file
   [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($p))
   [IO.File]::WriteAllText($p,'fixture')
 }
 if($g.AppId){
   $manifest=Join-Path $apps ('appmanifest_'+$g.AppId+'.acf')
   [IO.File]::WriteAllText($manifest,('"AppState" { "appid" "'+$g.AppId+'" "installdir" "'+$g.Name+'" "buildid" "1" }'))
 }
 $env:GT_DETECT_ONLY_ROOTS='1';$env:GT_DETECT_TEST_ROOTS=$lib
 try{
  Check ($g.Id+' marker') (HasGame $g $game)
  $detected=Find-SteamGame $g
  Check ($g.Id+' auto detect') ($detected -eq $game)
  foreach($p in @($game,$common,$apps,$lib)){
   Check ($g.Id+' resolve '+(Split-Path -Leaf $p)) ((Resolve-GamePath $g $p) -eq $game)
  }
  $workerOutput=& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $hub 'gamestech_worker_windows.ps1') -GameId $g.Id -Action resolve -Game $game
  $workerExit=$LASTEXITCODE
  Check ($g.Id+' real worker resolve') ($workerExit -eq 0 -and [string]($workerOutput|Select-Object -Last 1) -eq $game)
 }catch{Check ($g.Id+' exception: '+$_.Exception.Message) $false}
}
# Verify GUI control construction and game selection in an isolated copy, without real installation.
$ui=Join-Path $hub 'GamesTech_HU_Windows_UI.ps1'
$smoke=Join-Path $hub 'GamesTech_HU_Windows_UI_AUDIT.ps1'
$text=[IO.File]::ReadAllText($ui)
$needle='[System.Windows.Forms.Application]::Run($form)'
if(-not $text.Contains($needle)){throw 'UI entrypoint missing'}
$replacement=@'
$script:timer.Stop()
if($script:games.Count -ne 14 -or $script:cards.Count -ne 14){throw 'Wrong number of GUI game profiles'}
for($index=0;$index -lt $script:games.Count;$index++){
 Set-Selected $index
 if(-not $script:mainPic.Image -or $script:selected -ne $index){throw 'GUI selection failed'}
}
$form.Dispose()
Write-Output 'GUI_CONSTRUCTION_AND_SELECTION_PASS'
'@
[IO.File]::WriteAllText($smoke,$text.Replace($needle,$replacement),[Text.UTF8Encoding]::new($true))
try{
 $output=& powershell.exe -NoProfile -NonInteractive -STA -ExecutionPolicy Bypass -File $smoke
 Check 'WinForms construction and 14 selections' ($LASTEXITCODE -eq 0 -and ($output -contains 'GUI_CONSTRUCTION_AND_SELECTION_PASS'))
}finally{Remove-Item -LiteralPath $smoke -Force}
Write-Host "PASS_COUNT=$pass FAIL_COUNT=$($fail.Count)"
if($fail.Count){$fail|ForEach-Object{Write-Host $_};exit 1}
