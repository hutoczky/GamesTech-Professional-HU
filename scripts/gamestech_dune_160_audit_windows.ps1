# GamesTech HU / Dune: Awakening 1.6.0.0 - Windows PowerShell audit.
# Olvasási ellenőrzés: játékfájlokat és mentéseket nem módosít.
param([string]$ManifestPath = '')
$ErrorActionPreference = 'Stop'
$appId = '1172710'
$downloads = Join-Path $env:USERPROFILE 'Downloads'
if (-not (Test-Path -LiteralPath $downloads)) { New-Item -ItemType Directory -Force -Path $downloads | Out-Null }
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('gamestech-dune-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$local = Join-Path $tmp 'LOOSE_LOCRES'
New-Item -ItemType Directory -Force -Path $local | Out-Null

try {
    $libs = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    function Add-Lib([string]$path) {
        if (-not $path) { return }
        if ((Split-Path -Path $path -Leaf) -ne 'steamapps') { $path = Join-Path $path 'steamapps' }
        if (Test-Path -LiteralPath $path -PathType Container) {
            [void]$libs.Add((Resolve-Path -LiteralPath $path).Path)
        }
    }

    Add-Lib 'C:\Program Files (x86)\Steam'
    Add-Lib 'C:\Program Files\Steam'
    Add-Lib (Join-Path $env:LOCALAPPDATA 'Steam')
    foreach ($drive in Get-PSDrive -PSProvider FileSystem) {
        Add-Lib (Join-Path $drive.Root 'SteamLibrary')
        Add-Lib (Join-Path $drive.Root 'Steam')
    }
    foreach ($root in @($libs)) {
        $vdf = Join-Path $root 'libraryfolders.vdf'
        if (-not (Test-Path -LiteralPath $vdf)) { continue }
        $vdfText = [System.IO.File]::ReadAllText($vdf)
        foreach ($m in [regex]::Matches($vdfText, '(?m)^\s*"path"\s*"([^"]+)"')) {
            Add-Lib ($m.Groups[1].Value -replace '\\\\', '\')
        }
    }

    $manifests = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($root in $libs) {
        $file = Join-Path $root "appmanifest_$appId.acf"
        if (Test-Path -LiteralPath $file -PathType Leaf) { [void]$manifests.Add((Resolve-Path -LiteralPath $file).Path) }
    }
    if ($ManifestPath -and (Test-Path -LiteralPath $ManifestPath -PathType Leaf)) {
        [void]$manifests.Add((Resolve-Path -LiteralPath $ManifestPath).Path)
    }

    $log = New-Object System.Collections.Generic.List[string]
    $packs = New-Object System.Collections.Generic.List[string]
    $lang = New-Object System.Collections.Generic.List[string]
    $log.Add('GamesTech Dune Awakening 1.6.0.0 - read-only localization audit')
    $log.Add('Steam buildid is NOT the game version number.')
    $log.Add('Official 1.6.0.0 release: December 1, 2026')
    $packs.Add('Fajl | Bajt')
    $lang.Add('Fajl | Bajt')
    $n = 0

    foreach ($mf in $manifests) {
        $n++
        $text = [System.IO.File]::ReadAllText($mf)
        $directory = [regex]::Match($text, '(?m)^\s*"installdir"\s*"([^"]+)"')
        $build = [regex]::Match($text, '(?m)^\s*"buildid"\s*"([^"]+)"')
        $log.Add("Manifest: $mf")
        $log.Add('BuildID: ' + $build.Groups[1].Value)
        if (-not $directory.Success -or $directory.Groups[1].Value -match '[\\/]') {
            $log.Add('Error: missing/invalid installdir')
            continue
        }
        $game = Join-Path (Join-Path (Split-Path -Parent $mf) 'common') $directory.Groups[1].Value
        $pakdir = Join-Path $game 'DuneSandbox\Content\Paks'
        $log.Add("Game directory: $game")
        if (-not (Test-Path -LiteralPath $pakdir -PathType Container)) {
            $log.Add('Error: missing DuneSandbox\Content\Paks')
            continue
        }

        foreach ($file in Get-ChildItem -LiteralPath $pakdir -File -Recurse -ErrorAction SilentlyContinue) {
            if ($file.Extension -notin @('.pak','.utoc','.ucas')) { continue }
            $packs.Add(($file.FullName.Substring($game.Length) + ' | ' + $file.Length))
        }
        $cnt = 0
        foreach ($file in Get-ChildItem -LiteralPath $game -File -Recurse -ErrorAction SilentlyContinue) {
            if ($file.Extension -notin @('.locres','.locmeta','.po') -or $file.Length -gt 8388608) { continue }
            $cnt++
            $lang.Add(($file.FullName.Substring($game.Length) + ' | ' + $file.Length))
            if ($cnt -le 50) {
                Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $local ('{0:D3}_{1}' -f $cnt,$file.Name))
            }
        }
        $log.Add("Loose localization files: $cnt")
        if ($cnt -eq 0) { $log.Add('Language data likely inside PAK/IoStore; no fake extraction performed.') }
    }
    if ($n -eq 0) { $log.Add('No Steam appmanifest_1172710.acf found in standard libraries.') }

    $log | Set-Content -Path (Join-Path $tmp 'JELENTES.txt') -Encoding UTF8
    $packs | Set-Content -Path (Join-Path $tmp 'ARCHIVUMOK.txt') -Encoding UTF8
    $lang | Set-Content -Path (Join-Path $tmp 'NYELVI_FAJLOK.txt') -Encoding UTF8
    'A vizsgálat nem módosítja a játékot. A teljes 1.6-os magyarításhoz új lokalizációs export és ellenőrzés kell.' |
        Set-Content -Path (Join-Path $tmp 'OLVASS_EL.txt') -Encoding UTF8
    $zip = Join-Path $downloads ('GamesTech_Dune_Awakening_1.6_AUDIT_' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.zip')
    Compress-Archive -Path (Join-Path $tmp '*') -DestinationPath $zip -CompressionLevel Optimal
    Write-Host "AUDIT KÉSZ: $zip"
}
finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
}
