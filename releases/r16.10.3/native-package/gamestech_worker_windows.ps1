param([Parameter(Mandatory=$true)][string]$GameId,[ValidateSet('install','diagnostics','restore','resolve')][string]$Action,[Parameter(Mandatory=$true)][string]$Game)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$script:root=$PSScriptRoot
$script:cache=Join-Path $env:LOCALAPPDATA 'GamesTech\HUHub\bundle_cache_r146_verified_payload'
$script:games=@(
 @{Id='dune';Name='Dune: Awakening';Version='V1.6 ELŐZETES';AppId='1172710';Marker='DuneSandbox\Content\Paks';Backend='dune'},
 @{Id='honeycomb';Name='Honeycomb';Version='V2.1 PROFESSIONAL';AppId='1510440';Marker='Honeycomb\Content\Paks\Honeycomb-Windows.pak';Backend='honeycomb'},
 @{Id='starfield';Name='Starfield';Version='V11.3.17 PROFESSIONAL';AppId='1716740';Marker='Starfield.exe';Backend='starfield'},
 @{Id='subnautica2';Name='Subnautica 2';Version='TAR TREK • ELŐZETES';AppId='1962700';Marker='Subnautica2\Content\Paks';Backend='sub2ui'},
 @{Id='tlc';Name='The Last Caretaker';Version='V2.3 PROFESSIONAL';AppId='1783560';Marker='Voyage\Content\Paks';Backend='tlc'},
 @{Id='scrap';Name='Scrap Mechanic';Version='V5.4 AUTO-REPAIR';AppId='387990';Marker='Data\Gui\Language\English';Backend='scrap'},
 @{Id='myst4';Name='Myst IV: Revelation';Version='V2.2 PROFESSIONAL';AppId='';Marker='data\english\data.m4b';Backend='myst4'},
 @{Id='myst5';Name='Myst V: End of Ages';Version='V2.2 PROFESSIONAL';AppId='';Marker='dat';Backend='myst5'},
 @{Id='7dtd';Name='7 Days to Die';Version='V3.2 PROFESSIONAL';AppId='251570';Marker='7DaysToDie.exe';Backend='7dtd'},
 @{Id='peripeteia';Name='Peripeteia';Version='V1.3 PROFESSIONAL';AppId='1437760';Marker='Peripeteia.exe';Backend='peripeteia'},
 @{Id='elite';Name='Elite Dangerous';Version='V1.2 STUDIO QA';AppId='359320';Marker='Products';Backend='elite'},
 @{Id='aion2';Name='AION 2';Version='V0.1 • ZÁROLVA';AppId='3393110';Marker='Aion2\Content';Backend='aion2'},
 @{Id='nomad';Name='Nomad Drive';Version='V3 / 1307 MAGYAR SOR';AppId='2223980';Marker='Nomad Drive.exe';Backend='nomad'},
 @{Id='mainseq';Name='Main Sequence Demo';Version='V1.1 / 1439 FELIRAT';AppId='3640620';Marker='Windows\MainSequence\Content\Paks\pakchunk0-Windows.pak';Backend='mainseq'},
 @{Id='beamng';Name='BeamNG.drive';Version='V1.0 ELŐZETES';AppId='284160';Marker='locales\translations\en-US';Backend='beamng'}
)

. (Join-Path $script:root 'gamestech_detect_windows.ps1')

try {
 $g=$script:games | Where-Object {$_.Id -eq $GameId} | Select-Object -First 1
 if(-not $g -or ($g.Id -eq 'aion2' -and $Action -ne 'resolve')){throw 'Ismeretlen vagy zárolt játékprofil.'}
 $path=Resolve-GamePath $g $Game
 if(-not $path -or -not (HasGame $g $path)){throw 'Érvénytelen játékmappa.'}
 if($Action -eq 'resolve'){[Console]::Out.WriteLine($path);exit 0}
 $native=Join-Path $script:root 'gamestech-hu-native.exe'
 if(-not(Test-Path -LiteralPath $native -PathType Leaf)){throw 'Hiányzik az ellenőrzött natív Rust motor.'}
 & $native hub-action --root $script:root --id $g.Id --game $path --action $Action
 exit $LASTEXITCODE
}catch{[Console]::Error.WriteLine($_.Exception.Message);exit 2}
