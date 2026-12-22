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
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,StringBuilder name,int n);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr GetProp(IntPtr h,string name);
 [StructLayout(LayoutKind.Sequential)]public struct Rect{public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
 public static string ClassName(IntPtr h){var b=new StringBuilder(128);GetClassName(h,b,b.Capacity);return b.ToString();}
 public static int ListCount(IntPtr h){IntPtr r;if(SendMessageTimeout(h,0x018B,IntPtr.Zero,IntPtr.Zero,2,1000,out r)==IntPtr.Zero)return -1;return r.ToInt32();}
 public static bool SelectList(IntPtr h,int index){IntPtr r;if(SendMessageTimeout(h,0x0186,(IntPtr)index,IntPtr.Zero,2,1000,out r)==IntPtr.Zero)return false;return SendMessageTimeout(GetParent(h),0x0111,(IntPtr)((GetDlgCtrlID(h)&0xffff)|0x10000),h,2,1000,out r)!=IntPtr.Zero;}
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
 Assert ([NativeHub]::Text($h) -eq 'GamesTech Professional HU – R16.10.2 • 15 játék') 'Exact native Windows caption R16.10.2'
 Write-Host ('WINDOW_TITLE '+[NativeHub]::Text($h))
 $pidOwner=[uint32]0;$tid=[NativeHub]::GetWindowThreadProcessId($h,[ref]$pidOwner);Assert ($tid -gt 0) 'Native Win32 HWND owner thread exists';Write-Host "NATIVE_HWND_THREAD=$tid PROCESS=$pidOwner";Assert ([NativeHub]::GetProp($h,"GamesTechUIThread").ToInt64() -eq $tid) 'Locked Go message-loop OS thread is actual HWND owner'
 if(-not $Slow){
  # The reported failure occurred after idle. Exercise the exact native launcher for 60 s without clicking.
  1..12|ForEach-Object{Start-Sleep -Seconds 5;Assert ([NativeHub]::Ping($h)) "Native idle responsiveness $($_*5)s"}
  $startupLogs=Join-Path $env:LOCALAPPDATA 'GamesTech\HUHub\Logs'
  Assert (-not (Test-Path -LiteralPath $startupLogs) -or @(Get-ChildItem -LiteralPath $startupLogs -File -ErrorAction SilentlyContinue).Count -eq 0) 'No automatic game scan or worker at startup'
  $list=([NativeHub]::Children($h)|Where-Object{[NativeHub]::ClassName($_) -ieq 'ListBox'}|Select-Object -First 1)
  Assert ([NativeHub]::ListCount($list) -eq 15) 'All 15 native game profiles present'
  $names=@('Dune: Awakening','Honeycomb','Starfield','Subnautica 2','The Last Caretaker','Scrap Mechanic','Myst IV: Revelation','Myst V: End of Ages','7 Days to Die','Peripeteia','Elite Dangerous','AION 2','Nomad Drive','Main Sequence Demo','BeamNG.drive')
  for($i=0;$i -lt $names.Count;$i++){
   Assert ([NativeHub]::SelectList($list,$i)) ('Select native profile '+$names[$i])
   $name=$names[$i];Await {[bool](([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -like ($name+'   /   *'))} 3
   $imageIndex=$i+1;Await {[NativeHub]::GetProp($h,"GamesTechImageReady").ToInt64() -eq $imageIndex} 10
   Assert ([NativeHub]::Ping($h)) ('Native artwork loaded without blocking: '+$name)
  }
  Assert ([NativeHub]::SelectList($list,0)) 'Return to Dune fixture profile'
  Await {[NativeHub]::GetProp($h,'GamesTechImageReady').ToInt64() -eq 1} 10
  # Internal visual evidence only; functional gates remain mandatory even if capture is unavailable.
  try{Add-Type -AssemblyName System.Drawing;$rect=New-Object 'NativeHub+Rect';if([NativeHub]::GetWindowRect($h,[ref]$rect)){$bmp=[Drawing.Bitmap]::new(($rect.Right-$rect.Left),($rect.Bottom-$rect.Top));$graphics=[Drawing.Graphics]::FromImage($bmp);$dc=$graphics.GetHdc();try{$captured=[NativeHub]::PrintWindow($h,$dc,2)}finally{$graphics.ReleaseHdc($dc);$graphics.Dispose()};if($captured){$bmp.Save((Join-Path $env:RUNNER_TEMP 'r16102-native-window.png'),[Drawing.Imaging.ImageFormat]::Png);Write-Host 'NATIVE_WINDOW_CAPTURED'};$bmp.Dispose()}}catch{Write-Host ('Optional screenshot: '+$_.Exception.Message)}
  $preview=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'KÉP ELŐNÉZET'}|Select-Object -First 1)
  Assert ([NativeHub]::Click($preview)) 'Open native artwork preview'
  $closePreview=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'BEZÁRÁS (ESC)'}|Select-Object -First 1)
  Await {[NativeHub]::IsWindowVisible($closePreview)}
  Assert ([NativeHub]::Ping($h)) 'Native preview still responds'
  Assert ([NativeHub]::Click($closePreview)) 'Close native artwork preview'
  Await {-not [NativeHub]::IsWindowVisible($closePreview)}
 }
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
  Assert ($logtext -like '*Csak a 27415414 vagy 27483329 Steam buildhez*') 'Exact allowlisted Dune build gate rejected unknown fixture build'
  Assert ([IO.File]::ReadAllText($marker) -eq 'fixture') 'Fixture game marker unchanged'
  $browse=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'TALLÓZÁS'}|Select-Object -First 1)
  Assert ([NativeHub]::Click($browse)) 'Browse dialog delegated to a separate process'
  Await {[bool](([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -match '^Művelet folyamatban')} 5
  1..15|ForEach-Object{Assert ([NativeHub]::Ping($h)) 'Main window responsive during native folder dialog';Start-Sleep -Milliseconds 100}
  Assert ([NativeHub]::Click($button)) 'Cancel separate folder dialog'
  Await {([NativeHub]::Children($h)|ForEach-Object{[NativeHub]::Text($_)}) -contains 'Keresés megszakítva.'} 10
  Assert ([NativeHub]::Ping($h)) 'Main window responsive after folder dialog cancellation'
 }
 [void][NativeHub]::PostMessage($h,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)
 Await {-not [NativeHub]::IsWindow($h)} 10
 Assert $true 'GUI closes normally'
 Write-Host "NATIVE_HUB_PASS Slow=$Slow"
}finally{if($script:h -ne [IntPtr]::Zero -and [NativeHub]::IsWindow($script:h)){[void][NativeHub]::PostMessage($script:h,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)};if(-not $p.HasExited){$p.WaitForExit(3000)|Out-Null;if(-not $p.HasExited){$p.Kill()}}}
