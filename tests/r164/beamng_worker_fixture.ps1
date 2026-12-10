$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$hub=(Get-ChildItem -LiteralPath (Join-Path $env:RUNNER_TEMP 'hub-audit') -Directory | Select-Object -First 1).FullName
$game=Join-Path $env:RUNNER_TEMP 'beamng_actual_worker_Árvíz [teszt]'
$user=Join-Path $env:LOCALAPPDATA ('GamesTech_R164_Test_'+[Guid]::NewGuid().ToString('N'))
$source=Join-Path $game 'locales\translations\en-US\main.translation.json'
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($source))
[void][IO.Directory]::CreateDirectory((Join-Path $game 'content'))
[void][IO.Directory]::CreateDirectory($user)
$env:GAMESTECH_BEAMNG_USERFOLDER=$user
$worker=Join-Path $hub 'gamestech_worker_windows.ps1'
$dest=Join-Path $user 'locales\translations\en-US\main.translation.json'
$utf8=[Text.UTF8Encoding]::new($false)
function RunWorker([string]$action,[bool]$shouldPass){
  $old=$ErrorActionPreference
  try{
    $ErrorActionPreference='Continue'
    $result=& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $worker -GameId beamng -Action $action -Game $game 2>&1
    $code=$LASTEXITCODE
    $result|ForEach-Object{Write-Host $_}
    if(($code -eq 0) -ne $shouldPass){throw "Unexpected worker exit: $action $code"}
  }finally{$ErrorActionPreference=$old}
}
try{
 [IO.File]::WriteAllText($source,'{"engine.welcome":"Hello", /* JSONC */ "engine.other":"Drive",}', $utf8)
 $before=(Get-FileHash -LiteralPath $source).Hash
 RunWorker install $true
 $obj=[IO.File]::ReadAllText($dest)|ConvertFrom-Json
 if($obj.'engine.welcome' -ne 'Szia' -or $obj.'engine.other' -ne 'Vezetés'){throw 'wrong initial translation'}
 if((Get-FileHash -LiteralPath $source).Hash -ne $before){throw 'source changed'}
 Write-Host 'PASS worker install and original unchanged'
 RunWorker diagnostics $true
 [IO.File]::WriteAllText($source,'{"engine.welcome":"Changed {{name}}","engine.other":"Drive","engine.new":"New feature"}',$utf8)
 $updated=(Get-FileHash -LiteralPath $source).Hash
 RunWorker install $true
 $obj=[IO.File]::ReadAllText($dest)|ConvertFrom-Json
 if($obj.'engine.welcome' -ne 'Changed {{name}}' -or $obj.'engine.new' -ne 'New feature' -or $obj.'engine.other' -ne 'Vezetés'){throw 'update lost keys'}
 if((Get-FileHash -LiteralPath $source).Hash -ne $updated){throw 'updated source changed'}
 Write-Host 'PASS version drift and new keys'
 RunWorker restore $true
 if(Test-Path -LiteralPath $dest){throw 'restore left overlay'}
 Write-Host 'PASS restore'
 [IO.File]::WriteAllText($dest,'foreign',$utf8)
 RunWorker install $false
 if([IO.File]::ReadAllText($dest) -ne 'foreign'){throw 'foreign file replaced'}
 Write-Host 'PASS foreign file guard'
 Remove-Item -LiteralPath $dest
 RunWorker install $true
 [IO.File]::AppendAllText($dest,' ')
 RunWorker restore $false
 if(-not(Test-Path -LiteralPath $dest)){throw 'changed file deleted'}
 Write-Host 'PASS modified owner guard'
 Write-Host 'BEAMNG_NATIVE_WINDOWS_FIXTURE_PASS'
}finally{
 Remove-Item -LiteralPath $user -Recurse -Force -ErrorAction SilentlyContinue
 Remove-Item -LiteralPath $game -Recurse -Force -ErrorAction SilentlyContinue
}
