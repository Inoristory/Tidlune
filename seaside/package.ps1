#Requires -Version 7.0
# From Tidlune-src, use .\seaside\package.ps1 [-CheckLocalLayout].
# Creates a fresh release under target without starting the desktop manager.
[CmdletBinding()]
param([switch]$CheckLocalLayout)
$ErrorActionPreference = 'Stop'
$previous = @{}
foreach ($key in 'LOCALAPPDATA','CARGO_PROFILE_RELEASE_LTO','CARGO_PROFILE_RELEASE_CODEGEN_UNITS','SEASIDE_SHOTS','SEASIDE_TEST_CONFIG','CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}

function Export-SeasideFrame([string]$Name, [string]$FileName) {
    $data = [IO.File]::ReadAllBytes((Join-Path $env:SEASIDE_SHOTS "$Name.bin"))
    $w = [BitConverter]::ToInt32($data,0)
    $h = [BitConverter]::ToInt32($data,4)
    if ($w -lt 1 -or $h -lt 1 -or $data.Length -ne (8+4*$w*$h)) { throw "Invalid preview frame $Name" }
    $fmt = [System.Drawing.Imaging.PixelFormat]::Format32bppPArgb
    $img = [System.Drawing.Bitmap]::new($w,$h,$fmt)
    try {
        $region = [System.Drawing.Rectangle]::new(0,0,$w,$h)
        $bits = $img.LockBits($region,[System.Drawing.Imaging.ImageLockMode]::WriteOnly,$fmt)
        try {
            [System.Runtime.InteropServices.Marshal]::Copy($data,8,$bits.Scan0,$data.Length-8)
        } finally {
            $img.UnlockBits($bits)
        }
        $img.Save((Join-Path $portable $FileName),[System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $img.Dispose()
    }
}

function Test-SeasideSummary([string]$Name, [int]$Expected, [string]$ConfigText) {
    $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path (Join-Path $work $Name)).FullName
    $folder = (New-Item -ItemType Directory -Path (Join-Path $env:LOCALAPPDATA 'Tidlune')).FullName
    $config = Join-Path $folder 'config.json'
    if ($ConfigText) {
        [IO.File]::WriteAllText($config,$ConfigText)
        $before = (Get-FileHash $config).Hash
    }
    $report = Join-Path $env:LOCALAPPDATA 'summary.txt'
    $proc = Start-Process -FilePath $program -ArgumentList '--summary' -WindowStyle Hidden -RedirectStandardOutput $report -PassThru -Wait
    if ($proc.ExitCode -ne $Expected) { throw "Unexpected exit code $($proc.ExitCode) for $Name" }
    if ($ConfigText) {
        if ($before -ne (Get-FileHash $config).Hash) { throw "Preview wrote to $Name configuration" }
    } elseif (Test-Path $config) { throw 'Preview must not create a configuration' }
    if ($Expected -eq 0 -and ((Get-Item $report).Length -eq 0 -or (Select-String -Path $report -Pattern 'Private'))) {
        throw "Invalid or unmasked summary in $Name"
    }
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=/build"
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    $work = (New-Item -ItemType Directory -Path (Join-Path 'target' ('tidlune-41-' + [Guid]::NewGuid().ToString('N'))) -Force).FullName
    $env:SEASIDE_SHOTS = (New-Item -ItemType Directory -Path (Join-Path $work 'shots')).FullName
    $env:SEASIDE_TEST_CONFIG = $null
    if ($CheckLocalLayout) {
        $live = Join-Path $env:LOCALAPPDATA 'Tidlune/config.json'
        $env:SEASIDE_TEST_CONFIG = Join-Path $work 'fixture.json'
        Copy-Item -LiteralPath $live -Destination $env:SEASIDE_TEST_CONFIG
        $live = $env:SEASIDE_TEST_CONFIG
        $originalHash = (Get-FileHash $live).Hash
    }
    cargo test --release --locked --workspace -j 8
    if ($LASTEXITCODE -ne 0) { throw 'Workspace tests failed' }
    cargo build --release --locked -j 8
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    $portable = (New-Item -ItemType Directory -Path (Join-Path $work 'portable')).FullName
    Copy-Item -LiteralPath 'target/release/tidlune.exe' -Destination (Join-Path $portable 'Tidlune.exe')
    Copy-Item -LiteralPath 'LICENSE','seaside/使用说明.txt','seaside/install.ps1','seaside/install.cmd','seaside/update.ps1','seaside/update.cmd' -Destination $portable
    Add-Type -AssemblyName System.Drawing
    Export-SeasideFrame 'center-125' '控制中心.png'
    Export-SeasideFrame 'review' '整理清单.png'
    Export-SeasideFrame 'fence' '分区示例.png'
    Export-SeasideFrame 'panel1' '工作空间.png'
    Export-SeasideFrame 'panel2' '外观组件.png'
    Export-SeasideFrame 'panel3' '自由画布.png'
    $raw = [IO.File]::ReadAllBytes((Join-Path $portable 'Tidlune.exe'))
    if ([Text.Encoding]::Latin1.GetString($raw).Contains($env:USERPROFILE) -or [Text.Encoding]::Unicode.GetString($raw).Contains($env:USERPROFILE)){throw 'Local profile path in release'}
    $zip = Join-Path $work 'Tidlune-4.1.1-x64.zip'
    Compress-Archive -Path (Join-Path $portable '*') -DestinationPath $zip
    [IO.File]::WriteAllText("$zip.sha256",(Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()+"  "+[IO.Path]::GetFileName($zip))
    $extracted = Join-Path $work 'unpacked'
    Expand-Archive -LiteralPath $zip -DestinationPath $extracted
    foreach ($item in Get-ChildItem -LiteralPath $portable -File) {
        $other = Get-FileHash -LiteralPath (Join-Path $extracted $item.Name)
        if ($other.Hash -ne (Get-FileHash $item.FullName).Hash) { throw "Archive mismatch in $($item.Name)" }
    }
    $program = Join-Path $extracted 'Tidlune.exe'
    if ((Get-Item $program).VersionInfo.FileVersion -ne '4.1.1') { throw 'Incorrect executable version' }
    $localTest=Join-Path $work 'testInstall'
    & (Join-Path $extracted 'install.ps1') -TestFolder $localTest
    if ((Get-FileHash (Join-Path $localTest 'Tidlune.exe')).Hash -ne (Get-FileHash $program).Hash){throw 'Installation mismatch'}
    Test-SeasideSummary 'clean'  0 ''
    Test-SeasideSummary 'invalid' 2 '{broken'
    Test-SeasideSummary 'privacy' 0 '{"privacy":{"on":true,"titles":true},"fences":[{"id":1,"title":"Private","tabs":[{"id":1,"title":"Private","kinds":["Folders"]}]}]}'
    if ($CheckLocalLayout -and $originalHash -ne (Get-FileHash $live).Hash) { throw 'Local layout changed during validation' }
    Write-Output "Verified package $zip"
} finally {
    if ($CheckLocalLayout -and $work) {
        $copy = Join-Path $work 'fixture.json'
        if (Test-Path -LiteralPath $copy -PathType Leaf) { Remove-Item -LiteralPath $copy }
    }
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key]) }
    Pop-Location
}
