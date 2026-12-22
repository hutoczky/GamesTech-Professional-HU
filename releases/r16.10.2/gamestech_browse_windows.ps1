# Native HUB folder selection is a separate STA process; its shell enumeration cannot block the Go HWND thread.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$owner=New-Object Windows.Forms.Form
$owner.Text='Játékmappa kiválasztása'
$owner.ShowInTaskbar=$false
$owner.StartPosition='CenterScreen'
$owner.Size=[Drawing.Size]::new(340,140)
$owner.TopMost=$true
$owner.Opacity=0
$dlg=New-Object Windows.Forms.FolderBrowserDialog
try{
 $dlg.Description='A kiválasztott játék gyökérmappája'
 $dlg.ShowNewFolderButton=$false
 $owner.Show()
 if($dlg.ShowDialog($owner) -eq [Windows.Forms.DialogResult]::OK){
  [Console]::Out.WriteLine($dlg.SelectedPath);exit 0
 }
 exit 125
}finally{$dlg.Dispose();$owner.Dispose()}
