# Security Policy

## Supported Versions

Native Rust/Slint v6.0.1 is the primary Windows version. Python v5 is Legacy/LTS, independently buildable without Rust or Node.js, and receives only security fixes, necessary dependency updates, and fixes for bugs that break builds or core functionality. Find available Windows installers and their release status on [GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases). macOS remains an active beta with unchanged behavior and build support.

## Reporting a Vulnerability

Please do not post tokens, config files, logs, screenshots with secrets, or exploit details in a public issue.

For non-sensitive security hardening suggestions, open a GitHub issue at:

https://github.com/eripum9/Amazon-Music-Discord-RPC/issues

For sensitive reports, use [GitHub private vulnerability reporting](https://github.com/eripum9/Amazon-Music-Discord-RPC/security/advisories/new). It is enabled for this repository. Do not include exploit details in a public issue.

Useful report details:

- Amazon Music RPC version
- Platform and OS version
- Whether the Windows installer, macOS beta DMG, or source build is used
- Amazon Music app version and installation source
- Whether enhanced metadata is enabled
- Whether fallback metadata, Windows notification enrichment, or scrobbling is enabled
- A short reproduction path
- Redacted logs only

## What The App Reads

Amazon Music RPC can read:

- Amazon Music playback metadata from the local Amazon Music app when enhanced metadata is enabled
- Windows media metadata through SMTC fallback
- Amazon Music Windows notifications when notification enrichment is enabled
- The local macOS Now Playing object when the active owner is exactly
  `com.amazon.music`
- Settings from the local config file
- Local logs for the diagnostics window

Enhanced metadata uses a local debugging interface on a random high port. On
macOS the selected port is kept in memory and can be rediscovered after an RPC
restart only from a loopback listener owned by a validated official Amazon Music
process with an accepted Amazon page target. The integration does not read
Amazon browser profiles, cookies, storage, account files, or request headers.

Notification enrichment is disabled by default. If enabled, it reads Windows notifications locally and filters them for Amazon Music metadata.

## What The App Sends

Amazon Music RPC can send:

- Song title, artist, album, playback time, and artwork URL to Discord through local Discord IPC for Rich Presence
- Scrobbles to Last.fm if Last.fm is enabled
- Scrobbles to ListenBrainz if ListenBrainz is enabled
- Track lookup requests to Deezer or iTunes when fallback matching or artwork lookup is enabled and needs them
- Release check requests to GitHub when update checks run

The app does not upload raw logs or config files automatically.

Automatic update checks, Deezer lookup, and iTunes artwork fallback can each be disabled under **Network & Updates**. Diagnostics keeps only a bounded redacted request history; it does not retain lookup queries or token values. The full endpoint inventory is documented in [docs/network-endpoints.md](docs/network-endpoints.md).

## Tokens And Secrets

Last.fm session keys and ListenBrainz tokens are stored locally when those
features are enabled. Native Windows v6 stores them in per-user DPAPI-protected
files separate from its public config. Python v5 migrates sensitive values out
of `%APPDATA%\AmazonMusicRPC\config.json` into Windows Credential Manager; a
DPAPI-wrapped local secret file is its compatibility fallback. On macOS,
scrobbler secrets are generic-password items in the login Keychain under service
`io.github.eripum9.amazon-music-rpc` and are omitted from
`~/Library/Application Support/AmazonMusicRPC/config.json`. Diagnostics and log
views redact known token values. Native v6 Settings exports contain public
settings only and exclude tokens. Local app data should still be treated as
private because a running app needs decrypted values in memory.

Do not paste config files, diagnostics, or logs publicly unless you have checked that tokens and private data are removed.

The bundled Last.fm API key and API secret are public application credentials for this open-source app. They are not your Last.fm account password or session token.

## Enhanced Metadata

Enhanced metadata is optional for new installs. It improves track names, album art, playback state, and timing by launching or repairing Amazon Music with a local debugging interface.

Security behavior:

- The debug port is randomly selected from a high local port range.
- The selected port is stored in memory for the app session.
- The app refuses non-Amazon Music targets.
- The selected target WebSocket must use the selected loopback port and exact target identifier.
- A listener that cannot be validated as an Amazon Music process is rejected.
- The common DevTools port `9222` is not used for launching Amazon Music.
- Diagnostics warns if the common DevTools port is reachable unexpectedly.

The macOS beta additionally requires the standard
`/Applications/Amazon Music.app` location, expected `com.amazon.music` bundle
identifier and executable, and Amazon's expected signing identity. Listener
process executables must resolve inside that installation. It accepts only
loopback ports in its private high-port range and an exact supported Amazon
Music HTTPS page (including the exact legacy Morpho web-app path), then performs
a bounded read-only transport-metadata evaluation. Listener ownership is
rechecked around discovery/evaluation.

The Amazon CEF endpoint itself has no application-level authentication. Another
process already running as the same local user may be able to discover and use
it while enhanced metadata is active. Binding to loopback prevents access from
another device; it does not isolate same-user software.

Windows v6 restores its read-only RPC status plugin in an existing Amazify profile unless explicitly disabled. It sends a limited status summary through the verified metadata session, not credentials or song titles. The bundled plugin makes no network requests and cannot change native settings. Only the legacy v5 integration uses a token-protected localhost bridge.

To stop Amazon Music RPC from attaching, open Settings and turn off **Enhanced
Amazon metadata**. On macOS, that checkbox cannot remove a listener already
owned by a running Amazon Music process. Use the explicit action to disable
enhanced metadata and relaunch Amazon Music normally, close Amazon Music, or
relaunch it normally yourself to remove the listener; this is never done as a
silent fallback. To avoid Windows notification access too, leave
**Notification enrichment** turned off.

The macOS app's own local IPC is an owner-only Unix-domain socket used only for
single-instance commands. It accepts a fixed command allowlist and does not
listen on TCP or a non-loopback network interface.

## Private Session

Private session mode clears Discord Rich Presence and can stop scrobbling while it is enabled. Keyword privacy rules can also block specific tracks from being shared.

## Updates

The native Windows v6 updater checks GitHub releases for a newer stable
version, asks before downloading, verifies the installer against the release
checksum and available GitHub asset digests, then asks before launching setup.
The checksum is not a code signature. Python v5 has its own legacy updater.

The macOS beta updater accepts only the exact `Amazon-Music-RPC.dmg` asset from
the configured repository and approved GitHub asset redirects. Automatic
download requires a valid SHA256 from the matching checksum asset or release
notes, enforces response-size limits, verifies the downloaded bytes in a unique
temporary directory, and opens the DMG for an explicit drag install. It does not
silently overwrite the installed application.

The manually triggered GitHub Actions workflow builds Windows release drafts from the current `master` commit. It builds v6 with locked Rust dependencies, runs the configured checks, creates an SBOM and build evidence, scans the installer with Microsoft Defender when available, and generates GitHub artifact attestations. A draft contains `AmazonMusicRPC_Setup.exe`, its matching `AmazonMusicRPC_Setup.exe.sha256`, release notes, and evidence. Published installers and release notes are listed on [GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases).

Windows artifacts are not Authenticode signed. Verify the matching SHA256 asset
and GitHub build provenance attestation before running an installer. A local
macOS beta build is ad-hoc signed unless a release operator performs the
documented Developer ID signing and notarization workflow; do not treat an
ad-hoc DMG as a public release.

## Uninstall

The native v6 uninstaller removes the installed program and startup entry but
preserves the v6 profile, including config and DPAPI-protected credentials, at
`%APPDATA%\dev.eripum9.amazonmusicrpc.v6`. Migration to v6 also preserves the
v5 profile and Amazify plugin. The separate v5 uninstaller removes its own
settings, logs, credentials, and metadata shortcuts. If Python v5 was run from
source, remove `legacy/v5/Windows/config.json` if present and
`%APPDATA%\AmazonMusicRPC` manually when you intend to delete that data.

The repository threat model and trust boundaries are maintained in [docs/threat-model.md](docs/threat-model.md).
