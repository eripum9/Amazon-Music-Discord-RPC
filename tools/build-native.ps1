param(
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'

$V6Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$CargoToml = Join-Path $V6Root 'crates/desktop/Cargo.toml'
$Executable = Join-Path $V6Root 'target/release/amazon-music-rpc-v6.exe'
$Icon = Join-Path $V6Root 'target/release/echo.ico'
$BundleDir = Join-Path $V6Root 'target/release/bundle/nsis'

if (-not $SkipBuild) {
    Push-Location $V6Root
    try {
        $Build = & cargo build --release --locked -p amazon-music-rpc-v6 --message-format=json-render-diagnostics
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
        $Desktop = $Build | Where-Object { $_ -like '*build-script-executed*amazon-music-rpc-v6*' } |
            ForEach-Object { ConvertFrom-Json -InputObject $_ } | Select-Object -Last 1
        if (-not $Desktop.out_dir) { throw 'Missing desktop build output' }
        Copy-Item -LiteralPath (Join-Path $Desktop.out_dir 'echo.ico') -Destination $Icon
    }
    finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $Executable -PathType Leaf)) {
    throw "Native executable not found: $Executable"
}

$CargoText = Get-Content -LiteralPath $CargoToml -Raw
$PackageMatch = [regex]::Match($CargoText, '(?ms)^\[package\]\s*(.*?)(?=^\[|\z)')
$VersionMatch = [regex]::Match($PackageMatch.Groups[1].Value, '(?m)^version\s*=\s*"(?<version>[^"\r\n]+)"\s*$')
if (-not $PackageMatch.Success -or -not $VersionMatch.Success) {
    throw "Could not read package version from $CargoToml"
}
$Version = $VersionMatch.Groups['version'].Value
if ($Version -notmatch '^(?<major>\d+)\.(?<minor>\d+)\.(?<patch>\d+)(?:[-+].*)?$') {
    throw "Version '$Version' cannot be represented in NSIS version metadata"
}
$NumericVersion = '{0}.{1}.{2}.0' -f $Matches.major, $Matches.minor, $Matches.patch
$ExecutableVersion = (Get-Item -LiteralPath $Executable).VersionInfo
if ($ExecutableVersion.FileVersion -cne $Version -or $ExecutableVersion.ProductVersion -cne $Version) {
    throw "Executable version does not match Cargo.toml ($Version): file='$($ExecutableVersion.FileVersion)', product='$($ExecutableVersion.ProductVersion)'. Rebuild before packaging."
}

$NsisCandidates = @(
    (Get-Command makensis.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source),
    (Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe'),
    (Join-Path $env:ProgramFiles 'NSIS/makensis.exe'),
    (Join-Path $env:LOCALAPPDATA 'tauri/NSIS/makensis.exe'),
    (Join-Path $env:LOCALAPPDATA 'tauri/NSIS-3.13/makensis.exe')
)
$Makensis = $NsisCandidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if (-not $Makensis) {
    throw 'Install NSIS 3 and add makensis.exe to PATH.'
}

New-Item -ItemType Directory -Path $BundleDir -Force | Out-Null
$Output = Join-Path $BundleDir "AmazonMusicRPC_Setup.exe"
$NsiScript = Join-Path $PSScriptRoot 'native.nsi'

Push-Location $V6Root
try {
    & $Makensis "/DAPP_VERSION=$Version" "/DAPP_VERSION_NUM=$NumericVersion" "/DOUTPUT_FILE=$Output" "/DAPP_EXE_PATH=$Executable" "/DAPP_ICON_PATH=$Icon" $NsiScript
    if ($LASTEXITCODE -ne 0) {
        throw "NSIS compilation failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$Hash = (Get-FileHash -LiteralPath $Output -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$Output.sha256" -Value "$Hash  AmazonMusicRPC_Setup.exe" -Encoding ascii
Write-Output "Created $Output and $Output.sha256"
