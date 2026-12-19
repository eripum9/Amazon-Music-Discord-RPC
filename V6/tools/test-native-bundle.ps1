# MIT License - Copyright (c) 2026 eripum9
param([Parameter(Mandatory)][string]$Version)

$ErrorActionPreference = 'Stop'
$release = Join-Path $PSScriptRoot '../target/release'
$exe = (Resolve-Path "$release/amazon-music-rpc-v6.exe").Path
$installer = (Resolve-Path "$release/bundle/nsis/AmazonMusicRPC_Setup.exe").Path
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
