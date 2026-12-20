<div align="center">

<img src="assets/echo.svg" width="96" height="96" alt="Amazon Music RPC Echo logo">

# Amazon Music RPC

### Spotify-style Discord Rich Presence for Amazon Music on Windows and macOS.

Show your current song, artist, album art, pause state and live timer on Discord.

![Windows v6.0.0](https://img.shields.io/badge/Windows-v6.0.0-1cd3da) ![Python v5 Legacy / LTS](https://img.shields.io/badge/Python_v5-Legacy%20%2F%20LTS-blue) ![macOS beta](https://img.shields.io/badge/macOS-beta-orange)

[Download for Windows](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases/latest) · [Native v6 guide](docs/native-windows.md) · [macOS beta guide](docs/macos-beta.md) · [View demo](https://pumpgunstudios.com/Amazon-Music-Discord-RPC/#demo)

</div>

> [!IMPORTANT]
> Amazon Music RPC is an unofficial community project, not affiliated with Amazon or Discord.
> **Upgrading from v5?** Quit the tray app but do not uninstall it. Run the v6 installer under the same Windows account and select **Copy v5 settings and scrobbling accounts to v6**. [Upgrade instructions](docs/native-windows.md#upgrading-an-installed-v5-profile)

[Troubleshooting](https://pumpgunstudios.com/Amazon-Music-Discord-RPC/wiki/troubleshooting/) · [Privacy & Security](https://pumpgunstudios.com/Amazon-Music-Discord-RPC/wiki/privacy/) · [Python v5 source](legacy/v5/README.md)

## Preview

### Discord Rich Presence

![Discord Rich Presence showing Judge Judy by Tyler, The Creator, with album art and playback progress](Images/v6-discord.png)

### Windows v6.0.0

| Settings | Setup wizard | Tray |
| :---: | :---: | :---: |
| [![Startup, presence and Amazon metadata settings](Images/v6-settings.jpg)](Images/v6-settings.jpg) | [![First step of the setup wizard](Images/v6-setup.jpg)](Images/v6-setup.jpg) | [![Tray drawer with mini diagnostics and actions](Images/v6-tray.jpg)](Images/v6-tray.jpg) |

<details>
<summary>Diagnostics</summary>

![Diagnostics with playback monitoring stopped](Images/v6-diagnostics.jpg)

</details>

The Windows screenshots show a fresh profile with playback monitoring off.

## Features

- **Live track display** — title, artist, album name, and progress bar with elapsed/total time
- **Album art** — uses Amazon Music artwork first, with external artwork lookup as fallback
- **Fallback metadata** — uses Windows SMTC/optional notifications or the macOS Now Playing state when enhanced metadata is unavailable
- **Pause state** — keeps your presence visible when paused, with a frozen progress bar and pause icon
- **Last.fm scrobbling** — authenticate with one click and scrobble tracks automatically
- **ListenBrainz scrobbling** — paste your user token, validate it in Settings, and scrobble tracks
- **Listen button** — adds an Amazon Music link by default, with Deezer as an optional source
- **Privacy controls** — private session mode and keyword filters for tracks you do not want to share
- **Diagnostics**: check connection status, inspect session events and export a redacted report
- **Report issue shortcut** — opens the GitHub issue page from Settings or Diagnostics
- **Auto-updater** — checks for updates on startup and via the Settings window
- **System tray app** — runs quietly in the background
- **Settings**: native Slint windows in v6, WebView2 in Windows v5 and a PySide menu bar and settings on macOS
- **Start at login** — optional Windows startup entry or per-user macOS LaunchAgent
- **Custom Discord Application ID** — use your own if you want custom assets
- **Network controls** — independently control automatic update checks, Deezer lookup, and iTunes artwork fallback
- **Native Windows UI**: open Settings, Diagnostics and the track picker without launching another copy of the app

## How It Works

### Windows stable

Amazon Music metadata is read from the local Amazon Music desktop app when enhanced metadata is enabled. This provides the current title, artist, album, artwork, playback state, and progress timing for Discord Rich Presence.

**Enhanced metadata compatibility:** enhanced Amazon metadata is currently built and tested for the Microsoft Store version of Amazon Music. The website/desktop installer version of Amazon Music may not accept the metadata launch flag and can show errors such as `--remote-debugging-port` being unavailable. If that happens, install the Microsoft Store version for enhanced metadata, or disable enhanced metadata and use fallback mode.

If enhanced Amazon metadata is unavailable, the app falls back to Windows' System Media Transport Controls (SMTC). Notification fallback can optionally enrich that fallback path with artist and album metadata from Amazon Music's Windows notifications.

### macOS beta

macOS is an active development target maintained alongside Windows on `master`. The official Amazon Music app is available on macOS, and the beta uses a validated Chromium DevTools target as its primary metadata source because it provides the richest title, artist, album, artwork, playback-state, link, and timing data. If Amazon Music is already running normally when enhanced metadata is first enabled, the user must explicitly approve a one-time restart so Amazon Music can reopen with its loopback debugging flag. The beta does not modify the Amazon Music bundle or its account files.

When DevTools metadata is disabled or unavailable, the beta falls back to the local macOS Now Playing state and accepts data only when the owning bundle identifier is `com.amazon.music`. The fallback is read-only and does not control playback. See [the macOS beta guide](docs/macos-beta.md) and [the integration research](docs/macos-integration-research.md).

## Security & Privacy

Amazon Music RPC is not affiliated with Amazon, Discord, Last.fm, ListenBrainz, Deezer, or Apple.

Enhanced metadata is optional. On Windows, close Amazon Music and use **Launch Amazon Music** in Settings to open it with a local debugging interface. RPC checks the listener owner and Amazon Music page before reading metadata. A saved port helps reconnect but does not replace those checks. Other local processes could access the debugging interface while it is active.

On macOS, the beta accepts only the official `/Applications/Amazon Music.app` bundle with identifier `com.amazon.music` and Amazon's signing identity. It connects to a random port in `49152–60999` on `127.0.0.1`, verifies that every listener belongs to that installation, and evaluates only a bounded read-only transport-metadata script in an exact Amazon Music HTTPS page target. It does not request cookies, browser storage, network headers, account files, or debugger attachment. The CEF debugging endpoint itself has no application-level authentication, so another process running as the same local user could potentially connect while it is enabled; closing Amazon Music or relaunching it normally removes that endpoint.

Fallback-only mode is available in Settings by turning off **Enhanced Amazon metadata**. Windows then uses SMTC and optional notification enrichment; macOS uses the owner-validated Now Playing reader. Turning off the macOS checkbox stops Amazon Music RPC from connecting, but it cannot remove a listener already owned by the running Amazon app. Use **Disable listener & reopen normally** (with explicit confirmation), or close and reopen Amazon Music normally, to remove that listener.

Notification enrichment is off by default. If enabled, Windows may ask for notification access. The app reads notifications locally and only uses Amazon Music notifications to improve fallback metadata.

Private session mode clears Discord presence and can stop scrobbling while it is enabled. Keyword privacy rules can also block specific tracks from being shared.

**Windows v6** keeps settings and user-protected DPAPI credentials in `%APPDATA%\dev.eripum9.amazonmusicrpc.v6`. Setup can copy v5 settings and scrobbling accounts. See the [migration guide](docs/native-windows.md) before upgrading.

**Windows v5** uses `%APPDATA%\AmazonMusicRPC\config.json` when installed and the `legacy/v5/Windows/` directory when run from source. Last.fm and ListenBrainz credentials use Windows Credential Manager with a verified DPAPI fallback. Diagnostics redact known tokens, and Settings lets you clear them.

The macOS beta stores non-secret settings and redacted diagnostics under `~/Library/Application Support/AmazonMusicRPC/`. Last.fm and ListenBrainz secrets are generic-password items in the login Keychain under service `io.github.eripum9.amazon-music-rpc`; they are not written to `config.json`. An optional start-at-login setting writes `~/Library/LaunchAgents/io.github.eripum9.amazon-music-rpc.plist`.

Normal macOS operation is not expected to require Accessibility, Automation, Screen Recording, Input Monitoring, Full Disk Access, Media & Apple Music, or Local Network permission. Keychain access, a background-item notice after enabling start at login, and access to a location explicitly selected in an import/export file picker are conditional. See [MacOS/PERMISSIONS.md](MacOS/PERMISSIONS.md) for the complete permission boundary.

Under **Network & Updates**, choose whether RPC may check GitHub for updates or use Deezer and iTunes for lookups. Search requests can include track and artist names. See [network endpoints](docs/network-endpoints.md) for details.

### Data Flow

| Data | Used for | Sent where |
| --- | --- | --- |
| Song title, artist, album, playback time | Discord Rich Presence | Discord IPC |
| Album art URL | Discord Rich Presence artwork | Discord IPC |
| Amazon Music page metadata | Enhanced metadata | Local only |
| Windows SMTC metadata | Fallback metadata | Local only until shown in Discord |
| macOS Now Playing metadata | macOS fallback metadata | Local only until shown in Discord |
| Amazon Music notifications | Optional fallback enrichment | Local only until shown in Discord |
| Last.fm session key | Optional scrobbling | Last.fm |
| ListenBrainz token | Optional scrobbling | ListenBrainz |
| Track and artist search terms | Fallback artwork or track matching | Deezer or iTunes |
| GitHub release metadata | Update checks | GitHub |

### Fallback-Only Mode

To run without enhanced metadata:

1. Open **Settings** from the tray icon.
2. Turn off **Enhanced Amazon metadata**.
3. On Windows, leave **Notification fallback** off if you also want to avoid Windows notification access. macOS does not use notification enrichment.
4. Turn off Last.fm and ListenBrainz if you do not want scrobbling.

### Uninstall

The v6 uninstaller removes the program and startup entry but keeps your profile. When upgrading, let v6 setup remove the verified v5 program after migration. Do not run the old v5 uninstaller first: it removes the v5 settings, logs, saved accounts and Amazify integration.

For the macOS beta, quit the menu-bar app, remove `Amazon Music RPC.app` from Applications, and remove `~/Library/Application Support/AmazonMusicRPC` if you also want to delete settings and logs. Remove `~/Library/LaunchAgents/io.github.eripum9.amazon-music-rpc.plist` if start at login was enabled. Scrobbler credentials can be removed from Keychain Access by deleting generic-password items for service `io.github.eripum9.amazon-music-rpc`.

For vulnerability reporting and supported version details, see [SECURITY.md](SECURITY.md).

For implementation boundaries and maintainability details, see [docs/architecture.md](docs/architecture.md) and [docs/threat-model.md](docs/threat-model.md).

## Installation

### Windows v6 installer

Download `AmazonMusicRPC_Setup.exe` and `AmazonMusicRPC_Setup.exe.sha256` from the same [GitHub release](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases/latest). Verify the installer as described below, then run it under your usual Windows account. Setup:

- Installs for your Windows account
- Optionally creates a desktop shortcut
- Transfers the existing v5 startup entry when migrating. For new installs, enable **Start on Windows startup** in Settings
- Shows up in **Settings > Apps** for clean uninstall

### Windows release verification

The v6 updater asks before downloading, verifies the installer against the checksum and available GitHub asset digests, then asks before launching setup.

To check a downloaded installer manually in PowerShell:

```powershell
Get-FileHash .\AmazonMusicRPC_Setup.exe -Algorithm SHA256
```

Compare the hash with `AmazonMusicRPC_Setup.exe.sha256`. Do not run the installer if the checksum is missing or differs. The installer is not Authenticode signed. To verify the GitHub build provenance, run `gh attestation verify AmazonMusicRPC_Setup.exe -R eripum9/Amazon-Music-Discord-RPC`.

Official installers are created only by the manually triggered **Build Draft Release** GitHub Actions workflow from the current `master` commit. The workflow runs tests, audits dependencies, builds from a hash-locked environment, creates provenance attestations, and leaves the release as a draft for maintainer review. Maintainer steps are documented in [docs/release-process.md](docs/release-process.md) and [docs/release-checklist.md](docs/release-checklist.md).

### macOS beta DMG

The macOS build tooling produces `Amazon-Music-RPC.dmg` with `Amazon Music RPC.app` and an Applications shortcut. Mount the DMG, drag the app onto **Applications**, eject the DMG, and launch the installed copy. This is currently a local beta development artifact, not a published release. The release workflow remains Windows-only and does not include a macOS DMG. This repository does not claim that a macOS artifact has been Developer ID signed or notarized; verify the provenance of any DMG before opening it.

### Windows from source

From the repository root, use the [native Windows setup guide](docs/native-windows.md) to install the Rust and MSVC prerequisites. To preview Settings without starting the live RPC:

```powershell
cargo run --release --locked -p amazon-music-rpc-v6 -- --preview --settings
```

For the Legacy/LTS Python implementation, see [v5 source and build instructions](legacy/v5/README.md). Neither Rust nor Node.js is required for v5.

### macOS beta from source

```bash
git clone https://github.com/eripum9/Amazon-Music-Discord-RPC.git
cd Amazon-Music-Discord-RPC
git checkout master
python3.12 -m venv .venv
source .venv/bin/activate
python -m pip install -r MacOS/requirements.txt
python -m MacOS.main
```

The macOS runtime and automated tests are implemented, but live Discord Rich Presence and live Last.fm/ListenBrainz scrobbling still require manual verification. Discord was not installed on the first development machine, so passing mocked connectivity tests must not be treated as an end-to-end result.

## Requirements

- **Windows stable:** Windows 10/11 (64-bit) and Amazon Music for Windows. The Microsoft Store version is recommended for enhanced metadata.
- **macOS beta:** macOS 12 or later is the declared build target, the official Amazon Music app installed at `/Applications/Amazon Music.app`, and a build matching the Mac's processor architecture. Initial development was on Intel macOS 15.7.7; broader OS and Apple-silicon testing is still required.
- **Discord** desktop app (running)

No Python installation is needed when using the stable Windows installer.

## Platform Status

- Windows is the stable supported platform on `master`.
- macOS is an active beta target maintained on `master`, enabled by Amazon's official macOS desktop app and tested in macOS CI. It is not yet a published stable release.
- Android support has been discontinued because the mobile integration was too unstable to support responsibly.
- Linux remains out of scope because it has no official Amazon Music desktop app surface suitable for this integration. Supported platform scope is tracked in [docs/platform-roadmap.md](docs/platform-roadmap.md).

## Building

### Windows native v6

The root Cargo workspace contains the Windows desktop app and shared Rust libraries in `crates/`. Run these commands from the repository root. Packaging requires NSIS.

```powershell
cargo test --locked --workspace
.\tools\build-native.ps1
```

The installer and checksum are in `target/release/bundle/nsis/`. Local builds are for development. Official builds use the [manual release workflow](docs/release-process.md).

The [Python v5 build](legacy/v5/README.md) lives in `legacy/v5/Windows/`. It and the macOS beta still use the Python modules in `Shared/`.

### Build the macOS beta app and DMG

On macOS with Python 3.12 and Xcode command-line tools:

```bash
python3.12 -m venv .venv
source .venv/bin/activate
python -m pip install -r MacOS/requirements-build.txt
MacOS/scripts/build_app.sh
MacOS/scripts/create_dmg.sh
```

Outputs are `MacOS/dist/Amazon Music RPC.app`, `MacOS/dist/Amazon-Music-RPC.dmg`, and its `.sha256` file. The build architecture follows the selected Python environment. Without a configured Developer ID identity the script creates an ad-hoc-signed local beta build; it is not a notarized distribution or official release. See [MacOS/PERMISSIONS.md](MacOS/PERMISSIONS.md) for the separate release-signing workflow and limitations.

## Configuration

Windows v6 saves public settings in `%APPDATA%\dev.eripum9.amazonmusicrpc.v6\config-v6.json`. The [Python v5 profile](legacy/v5/README.md) is separate.

On macOS, non-secret settings are stored in `~/Library/Application Support/AmazonMusicRPC/config.json`, while scrobbler secrets use the login Keychain service described above.

On Windows, right-click the tray icon and select **Settings**. On macOS, use **Settings** from the menu-bar item.

Under **Startup & Presence**, the **Discord status display** setting controls what follows Discord's "Listening to" label. Choose Artist (the default), Album, Track, or Amazon Music. Album mode falls back to the artist when album metadata is unavailable.

## Support And Contributions

- Use the [troubleshooting guide](https://pumpgunstudios.com/Amazon-Music-Discord-RPC/wiki/troubleshooting/) for common setup issues.
- Use GitHub issues for bugs, enhanced metadata problems, and feature requests.
- Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and testing instructions. For privately reporting security vulnerabilities, see [SECURITY.md](SECURITY.md). Windows is the stable platform; macOS is currently beta.

## Credits

[<img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="32">](https://slint.dev/)

The following Python libraries power the legacy Windows app or macOS beta:

- [pypresence](https://github.com/qwertyquerty/pypresence) — Discord RPC library
- [winsdk](https://pypi.org/project/winsdk/) — Windows SDK bindings for SMTC and notifications
- [pywebview](https://pywebview.flowrl.com/) — Native webview for the settings UI
- [pylast](https://github.com/pylast/pylast) — Last.fm API library
Music services:

- [Deezer API](https://developers.deezer.com/) — Album art search
- [iTunes Search API](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/) — Album art fallback
- [ListenBrainz API](https://listenbrainz.readthedocs.io/) — ListenBrainz scrobbling

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
