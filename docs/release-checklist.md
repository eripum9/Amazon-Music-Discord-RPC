# Release Checklist

Use this to review and publish a release draft created by the **Build Draft Release** workflow. Do not upload a locally built installer as an official release.

## Rust v6 Readiness

Use this checklist for a Windows v6.0.1 release. Python v5 Legacy/LTS checks
remain independent. Checked items record completed work on the named
development builds; release-commit checks remain unchecked until run and
recorded for that commit. Published installers and release notes are listed on
[GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases).

- [x] Port playback and Discord regression cases for seeks, pauses, repeats, stale metadata, activity clearing and republishing after disconnect.
- [x] Exercise privacy cancellation, metadata fallback, credential migration, interrupted profile swaps and rejected updates using isolated profiles and synthetic data.
- [x] Add Windows CI for Rust formatting, locked workspace tests, Clippy and the separate Python-to-Rust credential test. The required `windows-tests` gate depends on both suites.
- [ ] Confirm both suites passed on the actual release commit. Record the [manual Rust checks](native-windows.md#rust-test-coverage) separately.
- [x] Historical dev.8 check: failed credential import and interrupted shortcut handoff preserved v5 until retry succeeded. Tested with the v5.1.0 and dev.8 installers in clean Windows Sandbox using synthetic credentials. This is not a v6.0.0 release-commit result.
- [x] Historical dev.6-to-dev.8 check: upgrade, reinstall with Settings open and uninstall preserved v6 settings and both synthetic scrobbling credentials. Tested without the VC++ redistributable. This is not a v6.0.0 release-commit result.

## Create The Draft

- Merge the intended release commit into `master`.
- Confirm `crates/desktop/Cargo.toml` contains the intended numeric release version, the root lockfile is current, and Amazify's RPC bridge picks up the desktop version on startup.
- Open **Actions > Build Draft Release > Run workflow** on `master`.
- Enter the version without the `v` prefix and a one-sentence summary.
- Wait for every workflow step to pass.
- Do not publish a draft created from a superseded `master` commit.

## Required Artifacts

- `target/release/bundle/nsis/AmazonMusicRPC_Setup.exe`
- `target/release/bundle/nsis/AmazonMusicRPC_Setup.exe.sha256`
- Release notes with a clear changelog
- Compatibility note for enhanced metadata and fallback mode
- Platform-status note that macOS remains an active beta with unchanged behavior/build support and no macOS artifact is included

Always upload `AmazonMusicRPC_Setup.exe` and its newly generated `AmazonMusicRPC_Setup.exe.sha256` together. Never reuse a checksum from an earlier build or publish the installer without its matching sidecar.

## Workflow Verification

Confirm the workflow completed all of these checks:

- Version and current `master` validation
- Rust formatting, locked workspace tests and Clippy with warnings denied
- Dependency vulnerability audit and unchanged Cargo lockfile
- Locked Cargo release build and NSIS packaging with matching executable, installer and checksum metadata
- Packaged Settings, Diagnostics, picker, drawer and setup wizard smoke tests
- Silent migration of settings and synthetic credentials, v5 program cleanup, v6 reinstall and uninstall without profile loss
- Microsoft Defender scan, or an explicit unavailable result
- CycloneDX SBOM, build manifest, and security report upload
- GitHub provenance attestations for the installer and checksum

## Release Notes Requirements

Every release description should include:

- New user-facing features
- Fixes for existing behavior
- Microsoft Store enhanced metadata compatibility note
- Fallback mode note for users who cannot use enhanced metadata

## Security Checks

- Do not paste config files, diagnostics ZIPs, or logs into release notes.
- Confirm diagnostics exports use redacted config and logs.
- Confirm no Last.fm session key, ListenBrainz token, Discord token, or private config value appears in release notes, diagnostics, screenshots, or logs.
- Keep the latest installer attached to the release.
- Confirm `AmazonMusicRPC_Setup.exe.sha256` is attached beside the installer and matches the uploaded installer. v4.0.1 is the final transition release that also includes the hash in its description.
- Confirm the release contains only the installer and checksum as public release assets.
- Confirm no macOS DMG is attached until the macOS release process is explicitly approved.
- Download the Actions `release-evidence-vX.Y.Z` artifact and review the SBOM, build manifest, and security report.
- Verify the attestation with `gh attestation verify AmazonMusicRPC_Setup.exe -R eripum9/Amazon-Music-Discord-RPC`.
- Confirm the release notes state that the installer is unsigned and explain checksum and provenance verification.
- Test the downloaded installer on a clean or disposable Windows environment before publishing.
- Publish the existing draft; do not rebuild or replace assets after approval.
