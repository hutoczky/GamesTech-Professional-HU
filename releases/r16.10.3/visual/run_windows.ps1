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
$media=@(
 @{Id='elite';Url='https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/359320/ss_1d3391a2f4ed9881012e76755c6ea984242ee538.1920x1080.jpg?t=1759842966';Sha='0589c765e9d52fbcd1745653abc93975f659529231d3ef203153971301fb3bb4'}
 @{Id='nomad';Url='https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2223980/b7b4a5a85b2e58cf6a854f56161e546f0646f4bf/ss_b7b4a5a85b2e58cf6a854f56161e546f0646f4bf.1920x1080.jpg?t=1793667805';Sha='64463ee56feec9982e48822657871709503049fff78e2543e822eee4c6083f36'}
 @{Id='beamng';Url='https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/284160/ss_e55bbb37fa7208d720d15e69c23c8d932283b4fe.1920x1080.jpg?t=1797333371';Sha='8aa9c890f1d7a13cb475271bb0003efcbab61c6027d70f5b0bb330ee3d729034'}
)
foreach($m in $media){
 $f=Join-Path $root ($m.Id+'.jpg');curl.exe --fail --location --retry 3 --max-time 45 $m.Url -o $f
 if($LASTEXITCODE -ne 0 -or (Get-FileHash $f -Algorithm SHA256).Hash.ToLowerInvariant() -ne $m.Sha){throw 'source screenshot unavailable or changed'}
 $im=[Drawing.Image]::FromFile($f)
 try{foreach($v in @(@{Prefix='visual_';W=1280;H=720},@{Prefix='thumb_';W=384;H=216})){
  $bmp=[Drawing.Bitmap]::new($v.W,$v.H);$g=[Drawing.Graphics]::FromImage($bmp);try{$g.InterpolationMode=[Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic;$g.DrawImage($im,0,0,$v.W,$v.H);$bmp.Save([IO.Path]::Combine($asset,$v.Prefix+$m.Id+'.png'),[Drawing.Imaging.ImageFormat]::Png)}finally{$g.Dispose();$bmp.Dispose()}
 }}finally{$im.Dispose()}
}
foreach($entry in $original.GetEnumerator()){if((Get-FileHash (Join-Path $asset $entry.Key) -Algorithm SHA256).Hash -ne $entry.Value){throw 'original asset modified'}}
go build -trimpath -ldflags '-H windowsgui' -o (Join-Path $hub 'visual-hub.exe') releases/r16.10.3/visual/native_windows.go
if($LASTEXITCODE -ne 0){throw 'native Windows compilation failed'}
& releases/r16.10.3/visual/test_windows.ps1 -Hub $hub
