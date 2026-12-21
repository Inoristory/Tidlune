param([string]$TestFolder)
$ErrorActionPreference='Stop'
$dest=if($TestFolder){$TestFolder}else{Join-Path $env:LOCALAPPDATA 'Programs\Tidlune'}
if(Test-Path -LiteralPath $dest){throw "目标目录已存在。请先退出并另存旧安装目录。$dest"}
$exe=Join-Path $dest 'Tidlune.exe'
$source=Join-Path $PSScriptRoot 'Tidlune.exe'
if((Get-Item -LiteralPath $source).VersionInfo.FileVersion -ne '4.1.1'){throw '请先完整解压 4.1 压缩包。'}
if(!$TestFolder){
 $link=Join-Path ([Environment]::GetFolderPath('Programs')) 'Tidlune.lnk'
 if(Test-Path -LiteralPath $link){throw '同名快捷方式已存在。'}
}
New-Item -ItemType Directory -Path $dest | Out-Null
foreach($file in 'Tidlune.exe','使用说明.txt','LICENSE','update.cmd','update.ps1'){
 Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $dest
}
if(!$TestFolder){
 $shell=New-Object -ComObject WScript.Shell
 $shortcut=$shell.CreateShortcut($link)
 $shortcut.TargetPath=$exe
 $shortcut.IconLocation="$exe,0"
 $shortcut.WorkingDirectory=$dest
 $shortcut.Save()
}
Write-Output "已安装到 $dest。请退出旧版后再启动。"
