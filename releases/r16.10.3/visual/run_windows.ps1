$ErrorActionPreference='Stop'
$root=Join-Path $env:RUNNER_TEMP 'hu-visual';New-Item $root -ItemType Directory -Force|Out-Null
$zip=Join-Path $root 'baseline.zip'
curl.exe --fail --location --retry 3 'https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.2-dune-16051/GamesTech_HU_Professional_HUB_R16.10.2_DUNE_1.6.05.1_WINDOWS_LINUX.zip' -o $zip
if($LASTEXITCODE -ne 0){throw 'baseline download failed'}
if((Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne '4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875'){throw 'baseline digest mismatch'}
Expand-Archive -LiteralPath $zip -DestinationPath $root -Force
$hub=Join-Path $root 'GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX'
$asset=Join-Path $hub 'assets'
$original=@{}
Get-ChildItem $asset -Filter '*.png'|Where-Object{$_.Name -notin @('thumb_elite.png','thumb_nomad.png','thumb_beamng.png')}|ForEach-Object{$original[$_.Name]=(Get-FileHash $_.FullName -Algorithm SHA256).Hash}
Add-Type -AssemblyName System.Drawing
$media=@{
 'thumb_beamng.png'='e5580be14517f9d861c7c8190e10286d9416784f75aa7756d3e84df93c025ed5'
 'thumb_elite.png'='9c041cb58c08e1794d5618e5c7896b609869b53fc3f7fdc6b4c899bb4e36ddc2'
 'thumb_nomad.png'='2e156cb6524fb6b924a268b2041b44fb2453f0a92f68558a3e415b3a009f2298'
 'visual_beamng.png'='f49b18b0884d54f1d38425a09e4029e5187c085c92094d7b53a93218466d9a88'
 'visual_elite.png'='d953b7b3e00b638a08fcbf93dc142f2318e47dfc7123aa48fedb6ba1b6402ed5'
 'visual_nomad.png'='efde371bcbabd3d7d94f88ea649ba357adc7f47216f8e1b7f08c78828e64823c'
}
foreach($entry in $media.GetEnumerator()){
 $src=Join-Path 'releases/r16.10.3/visual/original-art' $entry.Key
 if((Get-FileHash $src -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.Value){throw 'original artwork digest mismatch'}
 Copy-Item -LiteralPath $src -Destination (Join-Path $asset $entry.Key) -Force
}
foreach($entry in $original.GetEnumerator()){if((Get-FileHash (Join-Path $asset $entry.Key) -Algorithm SHA256).Hash -ne $entry.Value){throw 'original asset modified'}}
go build -trimpath -ldflags '-H windowsgui' -o (Join-Path $hub 'visual-hub.exe') releases/r16.10.3/visual/native_windows.go
if($LASTEXITCODE -ne 0){throw 'native Windows compilation failed'}
& releases/r16.10.3/visual/test_windows.ps1 -Hub $hub
