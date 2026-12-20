# MIT License - Copyright (c) 2026 eripum9
# CI-only destructive installer smoke test. Run only on a disposable hosted VM.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Version
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $PSVersionTable.PSVersion.Major -lt 7 -or
    $env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted') {
    throw 'This test requires a disposable GitHub-hosted Windows runner and PowerShell 7.'
}
if (-not [IO.Path]::IsPathFullyQualified($Installer) -or -not (Test-Path -LiteralPath $Installer -PathType Leaf)) {
    throw 'Installer must be an absolute path to an existing file.'
}
if ([string]::IsNullOrWhiteSpace($Version)) { throw 'Version is required.' }

$roaming = [Environment]::GetFolderPath('ApplicationData')
$local = [Environment]::GetFolderPath('LocalApplicationData')
if ($env:APPDATA -ine $roaming -or $env:LOCALAPPDATA -ine $local) { throw 'Unexpected profile paths.' }
$oldProfile = Join-Path $roaming 'AmazonMusicRPC'
$profile = Join-Path $roaming 'dev.eripum9.amazonmusicrpc.v6'
$plugin = Join-Path $roaming 'Amazify\plugins\amazon-music-rpc.bridge'
$oldInstall = Join-Path $local 'Programs\Amazon Music RPC'
$install = Join-Path $local 'Programs\AmazonMusicRPC'
$oldKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F2B3A1E-4C5D-6E7F-8A9B-0C1D2E3F4A5B}_is1'
$newKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Amazon Music RPC v6 Native'
$runKey = 'Software\Microsoft\Windows\CurrentVersion\Run'
$programs = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
$guardPaths = @($oldProfile, $profile, "$profile.v5-swap", "$profile.before-v5", $plugin,
    $oldInstall, $install, (Join-Path $programs 'Amazon Music RPC'),
    (Join-Path $programs 'AmazonMusicRPC'), (Join-Path $programs 'Amazon Music RPC v6 Native'),
    (Join-Path $programs 'Amazon Music (RPC v6).lnk'), (Join-Path $desktop 'Amazon Music RPC.lnk'),
    (Join-Path $desktop 'Amazon Music RPC v6 Native.lnk'))
foreach ($path in $guardPaths) {
    if (Test-Path -LiteralPath $path) { throw "Existing RPC state: $path" }
    $parent = Split-Path -Parent $path
    while ($parent) {
        if (Test-Path -LiteralPath $parent) {
            if ((Get-Item -LiteralPath $parent -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "Reparse point in fixture path: $parent"
            }
        }
        $next = Split-Path -Parent $parent
        if ($next -eq $parent) { break }
        $parent = $next
    }
}
foreach ($hive in @([Microsoft.Win32.RegistryHive]::CurrentUser, [Microsoft.Win32.RegistryHive]::LocalMachine)) {
    foreach ($view in @([Microsoft.Win32.RegistryView]::Registry32, [Microsoft.Win32.RegistryView]::Registry64)) {
        $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, $view)
        try {
            foreach ($key in @($oldKey, $newKey)) {
                $found = $base.OpenSubKey($key)
                if ($found) { $found.Dispose(); throw 'Existing RPC uninstall registration.' }
            }
            $run = $base.OpenSubKey($runKey)
            if ($run) {
                try {
                    foreach ($name in $run.GetValueNames()) {
                        if ($name -in @('AmazonMusicRPC', 'AmazonMusicRPCv6')) { throw 'Existing RPC startup entry.' }
                    }
                } finally { $run.Dispose() }
            }
        } finally { $base.Dispose() }
    }
}
if (Get-Process -Name 'AmazonMusicRPC', 'amazon-music-rpc-v6' -ErrorAction SilentlyContinue) { throw 'RPC process is running.' }
# Credential Manager can contain v5 data even when the profile was deleted.
$credentialList = & cmdkey.exe /list 2>&1
if ($LASTEXITCODE -ne 0 -or ($credentialList -match 'AmazonMusicRPC')) { throw 'Cannot establish that RPC credentials are absent.' }

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Invoke-Setup([string[]]$Arguments) {
    $process = Start-Process -FilePath $Installer -ArgumentList $Arguments -WindowStyle Hidden -PassThru -Wait
    Assert ($process.ExitCode -eq 0) "Installer failed with exit code $($process.ExitCode)."
}
function Wait-Until([scriptblock]$Condition, [string]$Message) {
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while ($deadline.Elapsed.TotalSeconds -lt 60) {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 250
    }
    throw $Message
}

# Only fixed, preflighted paths are written. No recursive cleanup is performed.
New-Item -ItemType Directory -Path $oldProfile, $oldInstall, $plugin -Force | Out-Null
$oldConfig = Join-Path $oldProfile 'config.json'
'{"privacy_private_session":true,"show_paused":true,"listenbrainz_token":"synthetic-ci-token"}' | Set-Content -LiteralPath $oldConfig -Encoding utf8NoBOM
$oldConfigHash = (Get-FileHash -LiteralPath $oldConfig -Algorithm SHA256).Hash
$oldSentinel = Join-Path $oldProfile 'unrelated-profile-data.txt'
'keep v5 profile data' | Set-Content -LiteralPath $oldSentinel -Encoding utf8NoBOM
$pluginFile = Join-Path $plugin 'fixture.txt'
'synthetic plugin' | Set-Content -LiteralPath $pluginFile -Encoding utf8NoBOM
foreach ($name in @('AmazonMusicRPC.exe', 'unins000.exe', 'unins000.dat', 'icon.ico')) {
    [IO.File]::WriteAllText((Join-Path $oldInstall $name), 'synthetic fixture')
}
$registryPath = "HKCU:\$oldKey"
New-Item -Path $registryPath -Force | Out-Null
@{
    DisplayName = 'Amazon Music RPC'; Publisher = 'PumpgunStudios'; DisplayVersion = '5.1.0'
    InstallLocation = $oldInstall; 'Inno Setup: App Path' = $oldInstall
    UninstallString = '"' + (Join-Path $oldInstall 'unins000.exe') + '"'
}.GetEnumerator() | ForEach-Object { New-ItemProperty -Path $registryPath -Name $_.Key -Value $_.Value -PropertyType String | Out-Null }

Invoke-Setup @('/S', '/MIGRATEV5')
$v6Config = Join-Path $profile 'config-v6.json'
Assert (Test-Path -LiteralPath (Join-Path $profile 'retired-v5') -PathType Leaf) 'v5 retirement was not verified.'
Assert (-not (Test-Path -LiteralPath $registryPath)) 'v5 registration remains.'
foreach ($name in @('AmazonMusicRPC.exe', 'unins000.exe', 'unins000.dat', 'icon.ico')) {
    Assert (-not (Test-Path -LiteralPath (Join-Path $oldInstall $name))) 'A v5 program file remains.'
}
Assert (Test-Path -LiteralPath $oldConfig -PathType Leaf) 'v5 profile was removed.'
Assert ((Get-FileHash -LiteralPath $oldConfig -Algorithm SHA256).Hash -ceq $oldConfigHash) 'v5 profile was changed.'
Assert ((Get-Content -LiteralPath $pluginFile -Raw).Trim() -ceq 'synthetic plugin') 'Plugin was changed.'
$registration = Get-ItemProperty -LiteralPath "HKCU:\$newKey"
Assert ($registration.DisplayVersion -ceq $Version -and $registration.InstallLocation -ieq $install) 'Unexpected v6 registration.'
$exe = Join-Path $install 'amazon-music-rpc-v6.exe'
Assert (Test-Path -LiteralPath $exe -PathType Leaf) 'v6 executable missing.'
Assert ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ceq $Version) 'Unexpected executable product version.'
$config = Get-Content -LiteralPath $v6Config -Raw | ConvertFrom-Json
Assert ($config.privacy_private_session -eq $true -and $config.show_paused -eq $true) 'Public settings did not migrate.'
Add-Type -AssemblyName System.Security.Cryptography.ProtectedData
$encrypted = [IO.File]::ReadAllBytes((Join-Path $profile 'secret-v6-listenbrainz_token.bin'))
$plaintext = [Security.Cryptography.ProtectedData]::Unprotect($encrypted, $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
Assert ([Text.Encoding]::UTF8.GetString($plaintext) -ceq 'synthetic-ci-token') 'Synthetic credential did not migrate.'
[Array]::Clear($plaintext, 0, $plaintext.Length)
$config.show_paused = $false
$config | ConvertTo-Json -Depth 100 | Set-Content -LiteralPath $v6Config -Encoding utf8NoBOM
$secretFile = Join-Path $profile 'secret-v6-listenbrainz_token.bin'
$changed = [Security.Cryptography.ProtectedData]::Protect(
    [Text.Encoding]::UTF8.GetBytes('changed-ci-token'), $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
[IO.File]::WriteAllBytes($secretFile, $changed)
$v6Sentinel = Join-Path $profile 'unrelated-profile-data.txt'
'keep v6 profile data' | Set-Content -LiteralPath $v6Sentinel -Encoding utf8NoBOM
# Simulate reinstalling the standard v5 release after its first retirement.
New-Item -ItemType Directory -Path $oldInstall -Force | Out-Null
foreach ($name in @('AmazonMusicRPC.exe', 'unins000.exe', 'unins000.dat', 'icon.ico')) {
    [IO.File]::WriteAllText((Join-Path $oldInstall $name), 'synthetic reinstalled fixture')
}
New-Item -Path $registryPath -Force | Out-Null
@{
    DisplayName = 'Amazon Music RPC'; Publisher = 'PumpgunStudios'; DisplayVersion = '5.1.0'
    InstallLocation = $oldInstall; 'Inno Setup: App Path' = $oldInstall
    UninstallString = '"' + (Join-Path $oldInstall 'unins000.exe') + '"'
}.GetEnumerator() | ForEach-Object { New-ItemProperty -Path $registryPath -Name $_.Key -Value $_.Value -PropertyType String | Out-Null }
$runPath = "HKCU:\$runKey"
$v5Startup = '"' + (Join-Path $oldInstall 'AmazonMusicRPC.exe') + '" --startup'
$v6Startup = '"' + $exe + '" --startup'
New-ItemProperty -Path $runPath -Name 'AmazonMusicRPC' -Value $v5Startup -PropertyType String -Force | Out-Null
New-ItemProperty -Path $runPath -Name 'AmazonMusicRPCv6' -Value $v6Startup -PropertyType String -Force | Out-Null
Invoke-Setup @('/S', '/MIGRATEV5')
Assert (-not (Test-Path -LiteralPath $registryPath)) 'Reinstalled v5 registration remains.'
foreach ($name in @('AmazonMusicRPC.exe', 'unins000.exe', 'unins000.dat', 'icon.ico')) {
    Assert (-not (Test-Path -LiteralPath (Join-Path $oldInstall $name))) 'A reinstalled v5 program file remains.'
}
$runValues = Get-Item -LiteralPath $runPath
Assert ($null -eq $runValues.GetValue('AmazonMusicRPC', $null)) 'Reinstalled v5 startup remains.'
Assert ($runValues.GetValue('AmazonMusicRPCv6', $null) -ceq $v6Startup) 'v6 startup changed.'
Assert ((Get-FileHash -LiteralPath $oldConfig -Algorithm SHA256).Hash -ceq $oldConfigHash) 'Reinstallation changed the v5 profile.'
Assert ((Get-Content -LiteralPath $oldSentinel -Raw).Trim() -ceq 'keep v5 profile data') 'Reinstallation changed other v5 profile data.'
Assert ((Get-Content -LiteralPath $v6Sentinel -Raw).Trim() -ceq 'keep v6 profile data') 'Reinstallation changed other v6 profile data.'
Assert ((Get-Content -LiteralPath $pluginFile -Raw).Trim() -ceq 'synthetic plugin') 'Reinstallation changed the plugin.'
Assert (Test-Path -LiteralPath (Join-Path $profile 'migrated-v5') -PathType Leaf) 'Migration marker missing.'
Assert (Test-Path -LiteralPath (Join-Path $profile 'retired-v5') -PathType Leaf) 'Retirement marker missing.'
$config = Get-Content -LiteralPath $v6Config -Raw | ConvertFrom-Json
Assert ($config.show_paused -eq $false) 'Reinstallation overwrote v6 settings.'
$plaintext = [Security.Cryptography.ProtectedData]::Unprotect(
    [IO.File]::ReadAllBytes($secretFile), $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
Assert ([Text.Encoding]::UTF8.GetString($plaintext) -ceq 'changed-ci-token') 'Reinstallation overwrote the new v6 credential.'
[Array]::Clear($plaintext, 0, $plaintext.Length)

$uninstaller = Join-Path $install 'Uninstall.exe'
$process = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
Assert ($process.ExitCode -eq 0) "Uninstaller launcher failed with exit code $($process.ExitCode)."
Wait-Until { -not (Test-Path -LiteralPath "HKCU:\$newKey") -and -not (Test-Path -LiteralPath $exe) -and -not (Test-Path -LiteralPath $uninstaller) } 'Uninstall did not finish.'
Assert (Test-Path -LiteralPath $oldConfig -PathType Leaf) 'Uninstall removed the v5 profile.'
Assert (Test-Path -LiteralPath $v6Config -PathType Leaf) 'Uninstall removed the v6 profile.'
Assert ((Get-Content -LiteralPath $pluginFile -Raw).Trim() -ceq 'synthetic plugin') 'Uninstall changed the plugin.'
Write-Host 'Native installer migration, reinstall, and uninstall smoke passed.'
