# Native WinForms responsiveness test through the actual released launcher.
param([Parameter(Mandatory=$true)][string]$Hub)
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
 [DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,string b,uint f,uint t,out IntPtr res);
 public static bool SetText(IntPtr h,string value){IntPtr r;return SendMessageTimeout(h,0x000C,IntPtr.Zero,value,2,1000,out r)!=IntPtr.Zero;}
 public static bool Click(IntPtr h){IntPtr r;return SendMessageTimeout(GetParent(h),0x0111,(IntPtr)(GetDlgCtrlID(h)&0xffff),h,2,1000,out r)!=IntPtr.Zero;}
}
'@

function Await([scriptblock]$test,[int]$seconds=20){
 $end=[DateTime]::UtcNow.AddSeconds($seconds);do{if(& $test){return};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow -lt $end);throw 'Timed out awaiting expected UI state.'
}
function Assert([bool]$ok,[string]$what){if(-not $ok){throw $what};Write-Host "PASS $what"}
Add-Type -AssemblyName System.Drawing
$env:LOCALAPPDATA=Join-Path $env:RUNNER_TEMP 'HU visuals private test'
[void][IO.Directory]::CreateDirectory($env:LOCALAPPDATA)
$fixture=Join-Path $env:RUNNER_TEMP 'HU visual synthetic game path';[void][IO.Directory]::CreateDirectory($fixture)
@'
param([string]$GameId,[string]$Action,[string]$Game)
Write-Output '[INFO] synthetic visual test only'
if(Test-Path (Join-Path $PSScriptRoot 'fail.fixture')){Write-Error '[HIBA] forced synthetic error';exit 7}
Write-Output '[INFO] verified target hash fixture';exit 0
'@|Set-Content (Join-Path $Hub 'gamestech_worker_windows.ps1') -Encoding UTF8
$p=Start-Process -FilePath (Join-Path $Hub 'visual-hub.exe') -WorkingDirectory $Hub -PassThru
$script:h=[IntPtr]::Zero
try{
 Await {$script:h=[NativeHub]::Find('GamesTech Professional HU');$script:h -ne [IntPtr]::Zero}
 Assert ([NativeHub]::Ping($h)) 'Actual native Windows HWND responds'
 $list=[NativeHub]::GetDlgItem($h,100);Assert ([NativeHub]::ListCount($list) -eq 15) '15 native game profiles'
 $ids=@('dune','honeycomb','starfield','subnautica2','tlc','scrap','myst4','myst5','7dtd','peripeteia','elite','aion2','nomad','mainseq','beamng')
 $signatures=@{}
 for($i=0;$i -lt $ids.Count;$i++){
  Assert ([NativeHub]::SelectList($list,$i)) ('Windows selection '+$ids[$i])
  $index=$i+1;Await {[NativeHub]::GetProp($h,'GamesTechImageReady').ToInt64() -eq $index}
  Assert ([NativeHub]::Ping($h)) ('Responsive native image: '+$ids[$i])
  if($ids[$i] -in @('elite','nomad','beamng')){
   Await {[NativeHub]::GetProp($h,'GamesTechHeroReady').ToInt64() -eq $index}
   $rect=New-Object 'NativeHub+Rect';Assert ([NativeHub]::GetClientRect($h,[ref]$rect)) 'Native client geometry'
   $bmp=[Drawing.Bitmap]::new($rect.Right,$rect.Bottom);$graphics=[Drawing.Graphics]::FromImage($bmp);$dc=$graphics.GetHdc();try{$captured=[NativeHub]::PrintWindow($h,$dc,3)}finally{$graphics.ReleaseHdc($dc);$graphics.Dispose()}
   Assert $captured ('Native window capture '+$ids[$i])
   $w=$rect.Right;$hh=$rect.Bottom;$scale=[Math]::Min($w/1536.0,$hh/1024.0);$ox=($w-1536*$scale)/2;$oy=($hh-1024*$scale)/2
   $colors=@{};$samples=@()
   for($y=165;$y -lt 505;$y+=31){for($x=835;$x -lt 1470;$x+=53){$rgb=$bmp.GetPixel([int]($ox+$x*$scale),[int]($oy+$y*$scale)).ToArgb();$colors[$rgb]=1;$samples+=$rgb}}
   $bmp.Dispose();$sig=($samples -join ',');Assert ($colors.Count -ge 10) ('Nonuniform real hero '+$ids[$i]);Assert (-not $signatures.ContainsKey($sig)) ('Distinct game-specific hero '+$ids[$i]);$signatures[$sig]=1
  }
 }
 Assert ([NativeHub]::SelectList($list,0)) "Select before missing artwork fallback";Await {[NativeHub]::GetProp($h,'GamesTechImageReady').ToInt64() -eq 1}
 $missing=Join-Path $Hub "assets\visual_beamng.png"; Move-Item $missing "$missing.saved"
 Assert ([NativeHub]::SelectList($list,14)) "Select with missing optional artwork";Await {[NativeHub]::GetProp($h,'GamesTechImageReady').ToInt64() -eq 15}
 Assert ([NativeHub]::GetProp($h,'GamesTechHeroReady').ToInt64() -eq 0) "Missing optional artwork preserves original image"
 Move-Item "$missing.saved" $missing
 # Fixture only, no game executable or translated game files present.
 Assert ([NativeHub]::SetText([NativeHub]::GetDlgItem($h,101),$fixture)) 'Set synthetic game path'
 $install=([NativeHub]::Children($h)|Where-Object{[NativeHub]::Text($_) -eq 'TELEPÍTÉS'}|Select-Object -First 1)
 Assert ([NativeHub]::Click($install)) 'Native install action activated'
 Await {[NativeHub]::Text([NativeHub]::GetDlgItem($h,103)) -eq 'Fordítás telepítve'}
 Assert ([NativeHub]::Text([NativeHub]::GetDlgItem($h,104)) -eq '') 'Exact install status only; INFO not visible in main panel'
 $logs=Get-ChildItem (Join-Path $env:LOCALAPPDATA 'GamesTech\HUHub\Logs') -Filter '*.out.log'
 Assert ([bool]($logs|Where-Object{(Get-Content $_.FullName -Raw) -match 'verified target hash fixture'})) 'Detailed INFO saved in separate log'
 New-Item (Join-Path $Hub 'fail.fixture') -ItemType File -Force|Out-Null
 Assert ([NativeHub]::Click($install)) 'Native synthetic error action activated'
 Await {[NativeHub]::Text([NativeHub]::GetDlgItem($h,103)) -like 'Műveleti hiba*'}
 Assert ([NativeHub]::Text([NativeHub]::GetDlgItem($h,103)) -ne 'Fordítás telepítve') 'Error never shown as successful install'
}finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
