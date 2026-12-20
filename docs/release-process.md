# Release Process

Windows v6.0.0 releases are built by `.github/workflows/release-draft.yml`. The workflow is manual and accepts only the current `master` commit. It creates or updates a draft GitHub release and never publishes it automatically. Published installers and release notes are listed on [GitHub Releases](https://github.com/eripum9/Amazon-Music-Discord-RPC/releases).

## Trust Boundary

- Local builds are development artifacts only.
- The workflow verifies that its checkout still matches `origin/master` before and after the build.
- The native Windows build uses the pinned root `rust-toolchain.toml`, locked dependencies in root `Cargo.lock` and NSIS 3.13. The workflow audits the lock and generates a CycloneDX SBOM for the desktop package.
- Python v5 is Legacy/LTS, remains independently buildable from `legacy/v5/` without Rust or Node.js, and is tested separately in Windows CI. It is not bundled with v6.
- GitHub Actions are pinned to full commit SHAs.
- A disposable GitHub-hosted runner checks native window startup, silent migration with synthetic credentials, removal of the migrated v5 program, v6 reinstall and uninstall.
- Windows artifacts are currently unsigned and release notes state this clearly.
- The installer and checksum receive GitHub build provenance attestations.

## Workflow Inputs

- `version`: numeric major.minor.patch without the `v` prefix. For this release documentation, the intended v6 version is `6.0.0`; confirm it matches `crates/desktop/Cargo.toml` on the release commit. Development builds cannot be published through this workflow.
- `summary`: one sentence placed near the top of the release notes.
- `prerelease`: whether the draft should be marked as a prerelease.
- `artifact_only`: runs the same build, tests and attestations but uploads the installer pair to Actions for seven days instead of generating notes or modifying any release. For an explicitly requested replacement, verify the new commit and both attestations, retain the original tag, and document the new build commit and manual reinstall requirement in the release notes.

## Outputs

The draft release has exactly two public assets:

- `AmazonMusicRPC_Setup.exe`
- `AmazonMusicRPC_Setup.exe.sha256`

The workflow also stores an Actions artifact for 90 days containing:

- CycloneDX SBOM
- Build manifest with commit and installer hash
- Security check report
- Generated release notes

## Publication

Review the generated notes, evidence, installer behavior, checksum, and attestation. Publish the existing draft only after completing [the release checklist](release-checklist.md).
