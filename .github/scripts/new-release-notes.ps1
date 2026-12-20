param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Summary,
    [Parameter(Mandatory = $true)][AllowEmptyString()][string[]]$GeneratedNotes,
    [Parameter(Mandatory = $true)][string]$OutputPath
)

$generatedText = $GeneratedNotes -join [Environment]::NewLine
$upgrade = if ($Version.StartsWith('6.')) {
    @"

**Upgrading from v5:** Quit v5 and leave the option to copy your settings and scrobbling accounts checked. After a successful migration, setup automatically removes the verified default v5 installation and keeps your v5 profile and Amazify plugin. Later v6 updates keep your v6 settings.

Python v5 remains available from source as Legacy / LTS for security fixes, necessary dependency updates and critical fixes. New features target the native Rust version.
"@
}

$body = @"
Discord Rich Presence integration for Amazon Music.
Displays your currently playing track, artist, album name, album art, and elapsed
time directly on your Discord profile.

**$Summary**

## Enhanced Metadata Compatibility

Enhanced metadata on Windows is built and tested for the Microsoft Store version of Amazon Music. The website installer may reject the metadata launch flag. If that happens, install Amazon Music from the Microsoft Store or disable **Enhanced Amazon metadata** and use fallback mode.

## Platform Status

This release publishes the Windows installer only. macOS is an active beta in the source tree and CI, but no official macOS artifact is included yet.

## Changes

$generatedText

## Installation

Download ``AmazonMusicRPC_Setup.exe`` and ``AmazonMusicRPC_Setup.exe.sha256`` from the assets below, verify the checksum, then run the installer. No Python installation is required.
$upgrade

This installer is not Authenticode signed, so Windows SmartScreen may display a warning. Verify the SHA256 checksum and GitHub build provenance before running it.

## Build Provenance

This draft was built from the current ``master`` commit by the manually triggered GitHub release workflow. Verify the installer with ``gh attestation verify AmazonMusicRPC_Setup.exe -R eripum9/Amazon-Music-Discord-RPC``.

## Requirements

- Windows 10 or 11 (64-bit)
- Discord desktop app running
- Amazon Music for Windows; the Microsoft Store version is recommended for enhanced metadata
"@

Set-Content -LiteralPath $OutputPath -Value $body -Encoding utf8NoBOM
