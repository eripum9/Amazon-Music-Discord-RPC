# Platform Roadmap

Windows is the published stable platform. The native Windows app uses Rust and Slint. Python v5 is available as [Legacy/LTS source](../legacy/v5/README.md), and macOS is an active beta development target. See [GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases) for Windows installers and release notes.

## Current Platform Status

| Platform | Status | Branch | Notes |
| --- | --- | --- | --- |
| Windows | v6.0.1 primary; v5 Legacy/LTS | `master` | Native Rust/Slint v6.0.1 is the current Windows version. Python v5 remains independently buildable without Rust or Node.js. |
| macOS | Active beta | `master` | Uses Amazon's official macOS app, validated DevTools metadata, and a read-only Now Playing fallback. Covered by macOS CI, but not yet a published stable or notarized release. |

macOS is an active beta development target. The macOS beta implements the menu-bar UI, Discord/scrobbler runtime paths, privacy controls, diagnostics, Keychain-backed secrets, optional login item, `.app`, and drag-install DMG. Its automated tests do not replace live service testing: Discord was not installed on the first development Mac, and live Discord, Last.fm, and ListenBrainz behavior remains a manual beta gate.

Initial work was performed on Intel macOS 15.7.7. The bundle declares macOS 12.0 as its deployment target, but Apple-silicon, older-system, clean-account permission, signing, notarization, and Gatekeeper testing must be completed before stable support is considered.

## Shared Product Behavior

Python v5 Windows and macOS share track normalization, privacy matching, game-mode process matching, remembered corrections, custom-art matching, and scrobble eligibility through `Shared/playback.py`. Native v6 implements those rules in `crates/core/`. Fundamental user-visible behavior must be implemented and tested for both platforms; only native metadata, OS integration, and packaging should diverge by default.

## Out Of Scope

Android support is discontinued because its media-session, background-service, and Discord integration were too unstable to maintain as a supported product.

Linux remains out of scope because Amazon does not provide an official desktop app surface suitable for the same validated integration. Browser, PWA, and unofficial-wrapper approaches are not supported substitutes.
