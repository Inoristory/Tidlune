param([Parameter(Mandatory)][string]$OldExe,[Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference='Stop'
$folder=(New-Item -ItemType Directory -Path (Join-Path $env:TEMP ('tidlune-test-'+[guid]::NewGuid()))).FullName
$exe=Join-Path $folder 'Tidlune.exe'
$updater=Join-Path $folder 'update.ps1'
Copy-Item -LiteralPath $OldExe -Destination $exe
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'update.ps1') -Destination $updater
$bad=Join-Path $folder ([IO.Path]::GetFileName($Zip))
Copy-Item -LiteralPath $Zip -Destination $bad
[IO.File]::WriteAllText("$bad.sha256",('0'*64))
$old=(Get-FileHash $exe).Hash
$oldVer=(Get-Item $exe).VersionInfo.FileVersion
try{& $updater $bad;throw 'Corrupt package accepted'}catch{if($_.Exception.Message -ne 'SHA256 mismatch'){throw}}
if((Get-FileHash $exe).Hash -ne $old){throw 'Failed check altered exe'}
& $updater $Zip
if((Get-FileHash "$exe.$oldVer.bak").Hash -ne $old){throw 'Backup mismatch'}
try{& $updater $Zip;throw 'Same version accepted'}catch{if($_.Exception.Message -ne 'Not newer'){throw}}
$expected=Join-Path (Split-Path $Zip) 'portable\Tidlune.exe'
if((Get-FileHash $expected).Hash -ne (Get-FileHash $exe).Hash){throw 'Update mismatch'}
$prior=$env:LOCALAPPDATA
try{
 $env:LOCALAPPDATA=$folder
 $proc=Start-Process -FilePath $exe -ArgumentList '--summary-default' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput (Join-Path $folder 'summary.txt')
 if($proc.ExitCode -ne 0){throw 'Updated program failed'}
}finally{$env:LOCALAPPDATA=$prior}
[IO.File]::Replace("$exe.$oldVer.bak",$exe,"$exe.new")
if((Get-FileHash $exe).Hash -ne $old){throw 'Rollback mismatch'}
Write-Output 'Passed checksum rejection, upgrade, duplicate rejection, launch and rollback.'
