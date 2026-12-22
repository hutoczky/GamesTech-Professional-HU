$ErrorActionPreference='Stop'
$base=Join-Path $env:RUNNER_TEMP ('GT-resolve-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $base | Out-Null
function Write-Marker([string]$p){New-Item -ItemType Directory -Force (Split-Path $p -Parent) | Out-Null;[IO.File]::WriteAllText($p,'fixture')}
function Dir-Marker([string]$p){New-Item -ItemType Directory -Force $p | Out-Null}
try{
 foreach($id in @('dune','honeycomb','starfield','subnautica2','tlc','scrap','myst4','myst5','7dtd','peripeteia','elite','aion2','nomad','mainseq','beamng')){
  $g=Join-Path $base "$id fixture";Dir-Marker $g;$pick=$g
  switch($id){
   dune {Write-Marker (Join-Path $g 'DuneSandbox/Content/Paks/pakchunk0-Windows.pak')}
   honeycomb {Dir-Marker (Join-Path $g 'Honeycomb/Content/Paks')}
   starfield {Write-Marker (Join-Path $g 'Starfield.exe');Dir-Marker (Join-Path $g 'Data')}
   subnautica2 {Dir-Marker (Join-Path $g 'Subnautica2/Content/Paks')}
   tlc {Dir-Marker (Join-Path $g 'Voyage/Content/Paks')}
   scrap {Dir-Marker (Join-Path $g 'Data/Gui/Language/English')}
   myst4 {Write-Marker (Join-Path $g 'data/english/data.m4b')}
   myst5 {Dir-Marker (Join-Path $g 'dat');Write-Marker (Join-Path $g 'MystV.exe')}
   7dtd {Write-Marker (Join-Path $g '7DaysToDie.exe')}
   peripeteia {Write-Marker (Join-Path $g 'Peripeteia.exe')}
   elite {Dir-Marker (Join-Path $g 'Products');Write-Marker (Join-Path $g 'EDLaunch.exe')}
   aion2 {Dir-Marker (Join-Path $g 'Aion2/Content')}
   nomad {Write-Marker (Join-Path $g 'Nomad Drive.exe');Dir-Marker (Join-Path $g 'Nomad Drive_Data')}
   mainseq {$pick=Join-Path $g 'Windows/MainSequence/Content/Paks';Write-Marker (Join-Path $pick 'pakchunk0-Windows.pak');Write-Marker (Join-Path $pick 'pakchunk0-Windows.utoc')}
   beamng {Dir-Marker (Join-Path $g 'content');Write-Marker (Join-Path $g 'locales/translations/en-US/main.translation.json')}
  }
  $actual=& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId $id -Action resolve -Game $pick
  if ($LASTEXITCODE -ne 0 -or ($actual | Select-Object -Last 1) -ne (Get-Item $g).FullName){throw "Exact package Windows resolver failed: $id"}
  "PASS Windows exact package resolver $id"
 }
 $g=Join-Path $base 'beamng fixture';$u=Join-Path $base 'beamng-user';Dir-Marker $u
 $original=Join-Path $g 'locales/translations/en-US/careerTutorial.translations.json'
 [IO.File]::WriteAllText($original,'{"ui.career.tutorial.popup.button.previous":"Previous","fixture.unknown":"Unknown"}')
 [IO.File]::WriteAllText((Join-Path $g 'locales/translations/en-US/main.translation.json'),'{"fixture.main":"Original"}')
 $orig=(Get-FileHash $original -Algorithm SHA256).Hash
 $env:GAMESTECH_BEAMNG_USERFOLDER=$u
 & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId beamng -Action install -Game $g
 $overlay=Join-Path $u 'locales/translations/en-US/careerTutorial.translations.json'
 if ($LASTEXITCODE -ne 0 -or !([IO.File]::ReadAllText($overlay).Contains('Előző')) -or !([IO.File]::ReadAllText($overlay).Contains('Unknown')) -or (Get-FileHash $original -Algorithm SHA256).Hash -ne $orig){throw 'Native BeamNG exact overlay failed'}
 & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId beamng -Action restore -Game $g
 if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $overlay)){throw 'Native BeamNG exact restore failed'}
 'PASS unchanged native BeamNG actual user-folder overlay and exact original restore'
 & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId aion2 -Action install -Game (Join-Path $base 'aion2 fixture') 2>$null
 if ($LASTEXITCODE -eq 0){throw 'Intentional AION2 lock removed'}
 $global:LASTEXITCODE=0
} finally {Remove-Item -LiteralPath $base -Recurse -Force}
