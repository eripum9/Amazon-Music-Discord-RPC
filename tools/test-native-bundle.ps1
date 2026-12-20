# MIT License - Copyright (c) 2026 eripum9
param([Parameter(Mandatory)][string]$Version)

$ErrorActionPreference = 'Stop'
$release = Join-Path $PSScriptRoot '../target/release'
$exe = (Resolve-Path "$release/amazon-music-rpc-v6.exe").Path
$installer = (Resolve-Path "$release/bundle/nsis/AmazonMusicRPC_Setup.exe").Path
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (-not $dumpbin) { throw 'MSVC dumpbin is required to verify the native executable.' }
$dependencies = & $dumpbin /nologo /dependents $exe
if ($LASTEXITCODE -ne 0) { throw 'Could not inspect native dependencies.' }
$runtime = $dependencies -match '^\s*(vcruntime|msvcp|concrt)\d+\w*\.dll\s*$'
if ($runtime) { throw "The installer must work without the VC++ redistributable. Found: $runtime" }

foreach ($file in @($exe, $installer)) {
    $info = (Get-Item -LiteralPath $file).VersionInfo
    if ($info.ProductVersion -cne $Version -or $info.FileVersion -cne $Version -or
        $info.ProductName -cne 'Amazon Music RPC' -or $info.CompanyName -cne 'PumpgunStudios') {
        throw "Unexpected product metadata for $file"
    }
}
$hash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
if ((Get-Content -LiteralPath "$installer.sha256" -Raw).TrimEnd() -cne "$hash  AmazonMusicRPC_Setup.exe") {
    throw 'The packaged installer and SHA-256 sidecar do not match.'
}

$log = [IO.Path]::GetTempFileName()
try {
    $process = Start-Process -FilePath $exe -ArgumentList '--benchmark' -RedirectStandardError $log -PassThru -WindowStyle Hidden
    if (-not $process.WaitForExit(60000)) {
        $process.Kill()
        throw 'Native preview did not exit within 60 seconds.'
    }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Native preview exited with code $($process.ExitCode)." }
    $output = Get-Content -LiteralPath $log -Raw
    foreach ($window in 'settings', 'diagnostics', 'picker', 'drawer', 'wizard') {
        if (-not $output -or $output -notmatch "(?m)^$window repeat=False focus=False show_ms=\d+" -or
            $output -notmatch "(?m)^$window redraw_ms=\d+") {
            throw "Missing native $window window or redraw."
        }
    }
} finally {
    Remove-Item -LiteralPath $log -Force
}
