$ErrorActionPreference='Stop'
Remove-Item Env:GAMESTECH_SCRAP_NO_WATCH -ErrorAction SilentlyContinue
$env:APPDATA=Join-Path $env:RUNNER_TEMP ('GT-SCRAP-'+[Guid]::NewGuid().ToString('N'));New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
$g=Join-Path $env:RUNNER_TEMP ('Scrap Mechanic '+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force (Join-Path $g 'Data/Gui/Language/English'),(Join-Path $g 'Data/Gui/Language/Polish') | Out-Null
$e=Join-Path $g 'Data/Gui/Language/English/InterfaceTags.txt';$p=Join-Path $g 'Data/Gui/Language/Polish/InterfaceTags.txt'
[IO.File]::WriteAllText($e,('KEY Sawbot'+[char]13+[char]10));[IO.File]::WriteAllText($p,'foreign Polish')
$sha=[Security.Cryptography.SHA256]::Create()
$id=[Convert]::ToHexString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes((Get-Item $g).FullName.ToLowerInvariant()))).ToLowerInvariant().Substring(0,16)
$task='GamesTech-ScrapHU-'+$id;$st=Join-Path $env:LOCALAPPDATA ("GamesTech/ScrapMechanicHU/"+$id)
try{
 & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId scrap -Action install -Game $g
 if ($LASTEXITCODE -ne 0) {throw 'Native Scrap install failed'}
 $native=Join-Path $st 'runtime/gamestech-hu-native.exe';if(!(Test-Path -LiteralPath $native)){throw 'Missing native scheduled runtime'}
 $xml=& schtasks.exe /Query /TN $task /XML | Out-String
 if($LASTEXITCODE -ne 0 -or $xml -notmatch 'gamestech-hu-native\.exe' -or $xml -notmatch 'scrap.*auto' -or $xml -match '(?i)python\.exe|steam_direct\.py'){throw 'Actual Windows native scheduled task missing or old Python path remains'}
 & $native scrap auto --game $g --component (Join-Path $st 'runtime')
 if($LASTEXITCODE -ne 0 -or !([IO.File]::ReadAllText($e).Contains('Fűrészbot')) -or [IO.File]::ReadAllText($p) -ne 'foreign Polish'){throw 'Native auto worker failed'}
 & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $env:GT_HUB_ROOT 'gamestech_worker_windows.ps1') -GameId scrap -Action restore -Game $g
 if($LASTEXITCODE -ne 0 -or !([IO.File]::ReadAllText($e).Contains('Sawbot'))){throw 'Native Scrap restore failed'}
 & schtasks.exe /Query /TN $task 2>$null
 if($LASTEXITCODE -eq 0){throw 'Native schedule not removed during restore'}
 'PASS actual Windows scheduled task points at native Rust worker, direct auto worker and restore cleanup'
} finally {
 & schtasks.exe /Delete /F /TN $task 2>$null | Out-Null
 Remove-Item -LiteralPath $g -Recurse -Force -ErrorAction SilentlyContinue
 $env:GAMESTECH_SCRAP_NO_WATCH='1'
}
