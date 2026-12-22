$ErrorActionPreference='Stop'
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class NativeHub {
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
  [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
  public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,UIntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
  [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true,EntryPoint="SendMessageTimeoutW")]
  public static extern IntPtr SendText(IntPtr h,uint msg,UIntPtr w,StringBuilder text,uint flags,uint timeout,out UIntPtr result);
}
'@
$healthDir=Join-Path $env:RUNNER_TEMP ('GT-HEALTH-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $healthDir | Out-Null
$env:GAMESTECH_UPDATE_HEALTH_PATH=Join-Path $healthDir 'health'
$env:GAMESTECH_UPDATE_HEALTH_TOKEN='a'*64
$p=Start-Process -FilePath (Join-Path $env:GT_HUB_ROOT 'GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe') -PassThru
function TextOf([IntPtr]$h) {
 $buf=[Text.StringBuilder]::new(2048);$r=[UIntPtr]::Zero
 if ([NativeHub]::SendText($h,0x000D,[UIntPtr]2048,$buf,2,1000,[ref]$r) -eq [IntPtr]::Zero) { throw 'GUI text nonresponsive' }
 return $buf.ToString()
}
try {
 $deadline=[DateTime]::UtcNow.AddSeconds(25)
 do {Start-Sleep -Milliseconds 100;$p.Refresh()} until ((Test-Path $env:GAMESTECH_UPDATE_HEALTH_PATH) -and $p.MainWindowHandle -ne 0 -or [DateTime]::UtcNow -gt $deadline -or $p.HasExited)
 if ($p.HasExited -or !(Test-Path $env:GAMESTECH_UPDATE_HEALTH_PATH) -or $p.MainWindowHandle -eq 0) {throw 'Native Windows GUI health timeout'}
 $health=[IO.File]::ReadAllText($env:GAMESTECH_UPDATE_HEALTH_PATH).Replace("\r",'').TrimEnd()
 if ($health -ne ($env:GAMESTECH_UPDATE_HEALTH_TOKEN+[char]10+$p.Id)) {throw 'GUI health token/PID mismatch'}
 $w=$p.MainWindowHandle;$button=[NativeHub]::GetDlgItem($w,122);$status=[NativeHub]::GetDlgItem($w,103)
 if ($button -eq 0 -or $status -eq 0) {throw 'Missing native update/status controls'}
 $r=[UIntPtr]::Zero
 if ([NativeHub]::SendMessageTimeout($w,0x0111,[UIntPtr]122,$button,2,1000,[ref]$r) -eq [IntPtr]::Zero) {throw 'Update button command failed'}
 $expected=if ($env:GAMESTECH_RELEASE_MODE -eq 'production') {'Frissítési hiba|Frissítés ellenőrizve'} else {'Frissítési hiba'}
 $deadline=[DateTime]::UtcNow.AddSeconds(40)
 do {Start-Sleep -Milliseconds 150;$text=TextOf $status;$p.Refresh()} until ($text -match $expected -or [DateTime]::UtcNow -gt $deadline -or $p.HasExited)
 if ($p.HasExited -or $text -notmatch $expected) {throw "Actual update button failed safe prepublication check: $text"}
 if ([NativeHub]::SendMessageTimeout($w,0,[UIntPtr]::Zero,[IntPtr]::Zero,2,1000,[ref]$r) -eq [IntPtr]::Zero) {throw 'GUI became unresponsive'}
 'PASS: actual Windows GUI paint health token, real Frissítés button, safe prepublication outcome, native WM_NULL responds'
} finally { if (!$p.HasExited) { Stop-Process -Id $p.Id -Force } }

Remove-Item $env:GAMESTECH_UPDATE_HEALTH_PATH -ErrorAction SilentlyContinue
$p=Start-Process -FilePath (Join-Path $env:GT_HUB_ROOT 'GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe') -ArgumentList '--planet' -PassThru
try {
 $deadline=[DateTime]::UtcNow.AddSeconds(25)
 do {Start-Sleep -Milliseconds 100;$p.Refresh()} until ((Test-Path $env:GAMESTECH_UPDATE_HEALTH_PATH) -and $p.MainWindowHandle -ne 0 -or [DateTime]::UtcNow -gt $deadline -or $p.HasExited)
 if ($p.HasExited -or !(Test-Path $env:GAMESTECH_UPDATE_HEALTH_PATH) -or $p.MainWindowTitle -notmatch 'The Planet Crafter') {throw 'Native standalone Planet Crafter GUI health/title timeout'}
 $health=[IO.File]::ReadAllText($env:GAMESTECH_UPDATE_HEALTH_PATH).Replace("`r",'').TrimEnd()
 if ($health -ne ($env:GAMESTECH_UPDATE_HEALTH_TOKEN+[char]10+$p.Id)) {throw 'Standalone Planet Crafter token/PID mismatch'}
 'PASS: native Windows standalone Planet Crafter graphical title and health token'
} finally { if (!$p.HasExited) { Stop-Process -Id $p.Id -Force } }
