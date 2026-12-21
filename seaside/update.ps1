param([string]$Package)
$ErrorActionPreference='Stop'
if(!$Package){
 Add-Type -AssemblyName System.Windows.Forms
 $picker=New-Object Windows.Forms.OpenFileDialog
 $picker.Title='选择从 Tidlune 私有发布页下载的 ZIP，校验文件须在同一目录'
 $picker.Filter='Tidlune|Tidlune-*-x64.zip'
 if($picker.ShowDialog() -ne 'OK'){return}
 $Package=$picker.FileName
}
$zip=(Get-Item -LiteralPath $Package).FullName
if([IO.Path]::GetFileName($zip) -notmatch '^Tidlune-(\d+\.\d+\.\d+)-x64\.zip$'){throw 'Invalid package name'}
$next=[version]$Matches[1]
$exe=Join-Path $PSScriptRoot 'Tidlune.exe'
$info=(Get-Item -LiteralPath $exe).VersionInfo
if($info.ProductName -notin 'Tidlune','潮汐收纳'){throw 'Unexpected target'}
$old=[version]$info.FileVersion
if($next -le $old){throw 'Not newer'}
if(Get-Process -Name Tidlune,SeasideNative40 -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe}){throw '请先退出当前程序。'}
$sum=([IO.File]::ReadAllText("$zip.sha256").Trim() -split '\s+')[0]
$backup="$exe.$old.bak"
if(Test-Path -LiteralPath $backup){throw "请先另存已有备份 $backup"}
$stage=Join-Path $PSScriptRoot ("Tidlune-"+[guid]::NewGuid()+".exe")
Add-Type -AssemblyName System.IO.Compression
$inputFile=[IO.File]::OpenRead($zip)
try{
 if($sum -notmatch '^[a-f0-9]{64}$' -or (Get-FileHash -InputStream $inputFile -Algorithm SHA256).Hash -ne $sum){throw 'SHA256 mismatch'}
 $inputFile.Position=0
 $archive=[IO.Compression.ZipArchive]::new($inputFile,[IO.Compression.ZipArchiveMode]::Read)
 try{
  $entry=$archive.GetEntry('Tidlune.exe')
  if(!$entry -or $entry.Length -gt 64MB){throw 'Invalid executable'}
  $out=[IO.File]::Open($stage,'CreateNew','Write','None')
  try{$entry.Open().CopyTo($out)}finally{$out.Dispose()}
 }finally{$archive.Dispose()}
}finally{$inputFile.Dispose()}
try{
 $v=(Get-Item -LiteralPath $stage).VersionInfo
 if($v.ProductName -ne 'Tidlune' -or [version]$v.FileVersion -ne $next){throw 'Package version mismatch'}
 [IO.File]::Replace($stage,$exe,$backup)
 Write-Output "Tidlune $old -> $next，备份位于 $backup"
}finally{if(Test-Path -LiteralPath $stage){Remove-Item -LiteralPath $stage}}
