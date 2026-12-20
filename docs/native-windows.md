# Amazon Music RPC v6.0.0 for Windows

Native Rust/Slint v6.0.0 is the primary Windows version. Python v5 is Legacy/LTS and remains
independently buildable from [legacy/v5](../legacy/v5/README.md) without Rust
or Node.js. macOS remains an active beta with its existing implementation and
build support unchanged. Windows installer availability and release notes are
listed on [GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases).

## Build and run

Use x64 Windows with Visual Studio C++ tools, a Windows SDK and rustup.
For packaging only, install NSIS 3 with makensis.exe on PATH. The packaging
script also recognizes the cached NSIS compiler from the former Tauri build.
Run from the repository root:

```powershell
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --release --locked -p amazon-music-rpc-v6 -- --preview --settings
.\tools\build-native.ps1
```

Rustup selects the pinned toolchain and Cargo.lock pins the dependencies.
Keep the repository's `.cargo/config.toml` in scope when building. The Windows
x64 target statically links the C runtime so migration also works on clean
systems without the Visual C++ redistributable.
The five native windows are compiled using Slint 1.19.1 with the winit
backend and software renderer. No Python, Node.js, Tauri or WebView2 is
needed to build or run v6. The Python pin is for the optional v5 benchmark.
The only remaining JavaScript runs in Amazon Music itself. Keep the official
Slint badge in the public [repository README](../README.md) before distributing
v6 under the [Slint desktop license](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).
The bundled [Lucide icons](../crates/desktop/icons/lucide/LICENSE) come from lucide-static 0.577.0.
Packaging writes the unsigned `AmazonMusicRPC_Setup.exe` and matching
`AmazonMusicRPC_Setup.exe.sha256` under `target/release/bundle/nsis`. It
does not publish either file. Windows lists the app as **Amazon Music RPC**
by PumpgunStudios. The internal uninstall key is unchanged so existing
previews upgrade in place.

The normal entry point is `target/release/amazon-music-rpc-v6.exe`.
Exit v5 before testing actual presence to avoid competing clients. First run
opens the setup wizard. Run again with --settings, --wizard, --diagnostics, --picker,
--tray or --quit to route a request to the existing instance. --startup
starts minimized. --preview uses a temporary profile with media, Discord,
startup writes and Amazon launch disconnected. Do not enter credentials in
preview. --benchmark runs the window exercise and quits.

The new profile is separate under %APPDATA%/dev.eripum9.amazonmusicrpc.v6.
Settings opens with Startup & Presence and Amazon Metadata expanded. Each
category remembers its own open or closed state independently of Save and
Discard. Last.fm, ListenBrainz and token management are under Scrobbling.

## Rust test coverage

The Windows workflow runs the locked workspace tests and Clippy above, plus
`cargo fmt --all -- --check`. The required `windows-tests` result depends on
both Rust v6 and Python v5. Neither suite substitutes for the other.

The regular suite uses synthetic playback events, isolated IPC peers and
temporary profiles. CI also runs the following opt-in test with Python 3.12
and a Windows user credential store. It creates and removes synthetic
credentials scoped to a temporary path:

```powershell
cargo test --locked -p amrpc-config --test migration python_v5_to_native_profile -- --exact --ignored
```

Run live checks individually, not with a workspace-wide `--ignored`. With
Amazon Music closed and enhanced metadata permitted, the following starts
the Store app, verifies the listener owner and metadata page, and leaves
Amazon Music running:

```powershell
cargo test --locked -p amrpc-enhanced live_store_launch -- --ignored --nocapture
```

The [release download test](#checking-for-updates) and Last.fm application
token request also contact live services and are not CI requirements.

## Upgrading an installed v5 profile

1. Save pending edits and quit both tray apps. Run the v6 installer under the
   same Windows account **before uninstalling v5**. The v5 uninstaller deletes
   its profile, credentials and Amazify integration.
2. Select **Copy v5 settings and scrobbling accounts to v6**. Setup offers this
   for %APPDATA%\AmazonMusicRPC\config.json, not a source checkout or backup.
   The box starts checked on a fresh install and unchecked for an existing v6
   profile. Checking it replaces v6 settings and accounts, preserving the
   Echo animation preference and category layout. A previous v6 profile,
   including its encrypted credentials, is retained at
   %APPDATA%\dev.eripum9.amazonmusicrpc.v6.before-v5.
3. Check Settings > Scrobbling and Diagnostics. Setup reads Last.fm sessions,
   custom application secrets and ListenBrainz tokens from v5 Windows Credential
   Manager, its DPAPI fallback or older inline settings. It verifies the new
   DPAPI files locally without submitting tracks or checking account validity.
   Missing credentials require reconnection. Repeat installs do not reimport
   cleared credentials. If setup is interrupted, rerun it to finish.

The migration carries over the actual v5 Windows sign-in entry, optional metadata
shortcut, privacy preferences, corrections, custom covers and completed setup.
If migration fails or is interrupted, the existing v5 installation, settings
and credentials must remain intact until migration is verified and cleanup
begins. Rerun setup to resume an interrupted transfer. After verified migration,
setup removes recognized v5 program files, shortcuts and registration for the
standard per-user installation while keeping the v5 profile, saved accounts and
Amazify plugin. If you reinstall v5 after migration, quit both clients and
rerun v6 setup. It removes the recognized default v5 installation and its
matching startup entry again without importing old settings over v6.
Do not run both clients together.
Silent installs skip copying unless invoked with /S /MIGRATEV5; that option
does not replace an existing v6 profile. The same cleanup checks apply to
silent installations. Skipping migration on an unmigrated profile keeps v5.

Settings > Backup & Support > Import settings remains public-only. It never
imports credentials from arbitrary JSON. v6 uses per-user Windows DPAPI.
The public Last.fm application credentials match v5
(see [SECURITY.md](../SECURITY.md#tokens-and-secrets)). No environment variable is needed
for normal browser authorization. A custom application key needs its matching
secret in the credential store or AMRPC_LASTFM_API_SECRET at runtime.
Never commit personal session keys or tokens.

## Checking for updates

Use the tray or Settings to check manually. When automatic checks are enabled,
the app also checks GitHub after startup once setup is complete. It offers only
newer stable releases, asks before downloading, verifies the installer against
the release checksum and any GitHub asset digests, then asks before launching
setup. Save pending edits first. The checksum is not a code signature.

To test a real public download without launching the installer, run
`cargo test --locked -p amazon-music-rpc-v6 live_release_download -- --ignored`.

## Architecture and limits

- core: platform-neutral playback normalization, matching, corrections,
  privacy, timeline and scrobble eligibility. media: persistent Windows
  SMTC and bounded toast enrichment. discord: local named pipes.
- enhanced: opt-in, read-only transport probing and status widget on the
  same validated CDP session. Use Launch Amazon Music Now with Amazon closed.
  Reconnect retries a known endpoint; it does not kill a running app. On
  restart, with automatic reconnect enabled, the last verified v6 launch port
  is only a hint. Process and page verification still run before use. A
  verified Store install or a trusted explicit desktop path is required.
  AMRPC_DEVTOOLS_PORT and enabled Amazify plugin state are candidate hints,
  never proof of ownership. On normal startup, v6 restores its missing read-only
  status plugin in an existing Amazify profile, including the Echo icon. An
  explicit disable is respected. Restart Amazify if it was running during
  recovery. The plugin receives a protocol 1 status summary on verified sessions.
  v6 does not install Amazify itself or accept commands from the page.
- services: asynchronous provider search and native scrobbling. No durable
  retry queue yet. The client does not blindly retransmit partially accepted
  submissions. Privacy cancels pending tasks; data already accepted by a
  provider cannot be recalled.
- desktop: native Slint UI, tray-icon, single-instance routing, native dialogs, startup,
  public settings export/import, diagnostics archive and update checks.
  Diagnostics is session-only. The Tests panel reports
  current health, not the full v5 self-test suite. No release approval implied.

See [performance and validation](native-performance.md) for measurements and remaining
acceptance work. No changes to macOS, Android or the separate Amazify project.

## Known issue: missing in-app status

A user reported that the in-app RPC status pill was absent during Amazon Music
playback on dev.8. This is a minor, non-blocking UI regression; the cause and
active provider mode are unconfirmed. Do not conflate the standalone overlay
with the Amazify integration. Before diagnosing, verify the applicable setting
and the render path for the mode in use. This report does not establish a
failure of Discord Rich Presence itself.
