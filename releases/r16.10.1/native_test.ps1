# Native WinForms responsiveness test through the actual released launcher.
param([Parameter(Mandatory=$true)][string]$Hub,[switch]$Slow)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class NativeHub {
 public delegate bool EnumProc(IntPtr h,IntPtr l);
 [DllImport("user32.dll")]public static extern bool EnumWindows(EnumProc e, IntPtr l);
 [DllImport("user32.dll")]public static extern bool EnumChildWindows(IntPtr h,EnumProc e,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,StringBuilder b,uint f,uint t,out IntPtr r);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,IntPtr l,uint f,uint t,out IntPtr r);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsHungAppWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 public static IntPtr Find(string title){IntPtr found=IntPtr.Zero;EnumWindows((h,l)=>{var b=new StringBuilder(1024);GetWindowText(h,b,b.Capacity);if(b.ToString().StartsWith(title,StringComparison.Ordinal)){found=h;return false;}return true;},IntPtr.Zero);return found;}
 public static string Text(IntPtr h){IntPtr r;var b=new StringBuilder(32768);return SendMessageTimeout(h,0x000D,(IntPtr)b.Capacity,b,2,1000,out r)==IntPtr.Zero?"":b.ToString();}
 public static IntPtr[] Children(IntPtr h){var a=new List<IntPtr>();EnumChildWindows(h,(c,l)=>{a.Add(c);return true;},IntPtr.Zero);return a.ToArray();}
 public static bool Ping(IntPtr h){IntPtr r;return !IsHungAppWindow(h)&&SendMessageTimeout(h,0,IntPtr.Zero,IntPtr.Zero,2,1000,out r)!=IntPtr.Zero;}
 [DllImport("user32.dll")]static extern IntPtr GetParent(IntPtr h);
 [DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);
 public static bool Click(IntPtr h){IntPtr r;return SendMessageTimeout(GetParent(h),0x0111,(IntPtr)(GetDlgCtrlID(h)&0xffff),h,2,1000,out r)!=IntPtr.Zero;}
}
'@
# Send native BN_CLICKED to the WinForms parent; unlike BM_CLICK this is independent of foreground activation.
function Invoke-HubButton([IntPtr]$handle){return [NativeHub]::Click($handle)}
function Await([scriptblock]$test,[int]$seconds=20){
 $end=[DateTime]::UtcNow.AddSeconds($seconds)
 do{if(& $test){return};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow -lt $end)
 throw 'Timed out awaiting expected UI state.'
}
function Assert([bool]$ok,[string]$what){if(-not $ok){throw $what};Write-Host "PASS $what"}
$fixture=Join-Path $env:RUNNER_TEMP 'HU fixture Árvíz [test]'
$game=Join-Path $fixture 'steamapps\common\Dune Awakening'
$marker=Join-Path $game 'DuneSandbox\Content\Paks\pakchunk0-Windows.pak'
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($marker));[IO.File]::WriteAllText($marker,'fixture')
[IO.File]::WriteAllText((Join-Path $fixture 'steamapps\appmanifest_1172710.acf'),'"AppState" { "appid" "1172710" "installdir" "Dune Awakening" "buildid" "1" }')
$env:GT_DETECT_ONLY_ROOTS='1';$env:GT_DETECT_TEST_ROOTS=$fixture
$env:LOCALAPPDATA=Join-Path $env:RUNNER_TEMP 'GamesTech HU test local appdata'
[void][IO.Directory]::CreateDirectory($env:LOCALAPPDATA)
if($Slow){
 $det=Join-Path $Hub 'gamestech_detect_windows.ps1'
 $txt=[IO.File]::ReadAllText($det)
 $nl=$txt.IndexOf("`n")
 $txt=$txt.Insert($nl+1,"Start-Sleep -Seconds 45`n")
 [IO.File]::WriteAllText($det,$txt,[Text.UTF8Encoding]::new($true))
}
$launcher=Join-Path $Hub 'GamesTech_HU_DUPLA_KATT_WINDOWS.exe'
$psi=New-Object Diagnostics.ProcessStartInfo
$psi.FileName=$launcher;$psi.WorkingDirectory=$Hub;$psi.UseShellExecute=$false
$p=[Diagnostics.Process]::Start($psi)
$script:h=[IntPtr]::Zero
try{
 Await {$script:h=[NativeHub]::Find('GamesTech Professional HU');$script:h -ne [IntPtr]::Zero} 30
 Assert ([NativeHub]::Ping($h)) 'Actual launcher window responds to WM_NULL'
 Assert ([NativeHub]::Text($h) -eq 'GamesTech Professional HU – R16.10.1 • 15 játék') 'Exact native Windows caption R16.10.1'
 Write-Host ('WINDOW_TITLE '+[NativeHub]::Text($h))
 [void][NativeHub]::SetForegroundWindow($h)
 $button=[IntPtr]::Zero
 Await {$script:button=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'AUTOMATIKUS FELISMERÉS'}|Select-Object -First 1);$script:button -and $script:button -ne [IntPtr]::Zero}
 Assert ((Invoke-HubButton $button)) 'Automatic detection click returns within 1 second'
 if($Slow){
  1..30|ForEach-Object{Assert ([NativeHub]::Ping($h)) "Responsive during blocked detector $_";Start-Sleep -Milliseconds 100}
  Assert ((Invoke-HubButton $button)) 'Second click cancels detector immediately'
  Await {([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -contains 'Keresés megszakítva.'}
  Assert ([NativeHub]::Ping($h)) 'Responsive after cancellation'
  Assert ((Invoke-HubButton $button)) 'Search restarts after cancellation'
  $end=[datetime]::UtcNow.AddSeconds(35)
  do{Assert ([NativeHub]::Ping($h)) 'Responsive while waiting for detector timeout';Start-Sleep -Milliseconds 500
   $status=([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -contains 'A keresés időkorlátja lejárt.'
  }while(-not $status -and [DateTime]::UtcNow -lt $end)
  Assert $status 'Detector timeout returns control'
 }else{
  $end=[datetime]::UtcNow.AddSeconds(30)
  do{Assert ([NativeHub]::Ping($h)) 'Responsive during actual detector'
   $found=([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -contains $game
   if($found){break};Start-Sleep -Milliseconds 100
  }while([DateTime]::UtcNow -lt $end)
  Assert $found 'Actual detector returns exact Unicode and spaced path'
  Await {([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -contains 'Játékmappa megtalálva'}
  $check=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'ELLENŐRZÉS'}|Select-Object -First 1)
  [void][NativeHub]::SetForegroundWindow($h)
  Assert ((Invoke-HubButton $check)) 'Actual diagnostics button returns immediately'
  # Ensure the button handler was actually reached; a successful BM_CLICK alone is not proof.
  Await { [bool](([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -match '^Művelet (folyamatban|i hiba)|^Műveleti hiba') } 5
  # Synthetic build 1 intentionally fails the unchanged Dune build gate.
  $end=[datetime]::UtcNow.AddSeconds(60)
  do{Assert ([NativeHub]::Ping($h)) 'Responsive during actual diagnostics / payload extraction'
   $blocked=([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -match '^Műveleti hiba'
   if($blocked){break};Start-Sleep -Milliseconds 150
  }while([datetime]::UtcNow -lt $end)
  $logs=Join-Path $env:LOCALAPPDATA 'GamesTech\HUHub\Logs'
  $logtext=''
  foreach($f in Get-ChildItem -LiteralPath $logs -File -ErrorAction SilentlyContinue){$tail=(Get-Content -LiteralPath $f.FullName -Tail 30 -Encoding UTF8) -join "`n";Write-Host ('LOG '+$f.Name+': '+$tail);$logtext+=$tail+"`n"}
  if(-not $blocked){Write-Host ('UI STATE: '+(([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -join ' | '))}
  Assert ([bool]$blocked) 'Wrong-build diagnostic returns an error without freezing'
  Assert ($logtext -like '*Csak a 27415414 Steam buildhez*') 'Exact unchanged Dune build gate rejected fixture build'
  Assert ([IO.File]::ReadAllText($marker) -eq 'fixture') 'Fixture game marker unchanged'
 }
 [void][NativeHub]::PostMessage($h,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)
 Await {-not [NativeHub]::IsWindow($h)} 10
 Assert $true 'GUI closes normally'
 Write-Host "NATIVE_HUB_PASS Slow=$Slow"
}finally{if($script:h -ne [IntPtr]::Zero -and [NativeHub]::IsWindow($script:h)){[void][NativeHub]::PostMessage($script:h,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)};if(-not $p.HasExited){$p.WaitForExit(3000)|Out-Null;if(-not $p.HasExited){$p.Kill()}}}
