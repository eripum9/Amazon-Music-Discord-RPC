# MIT License - Copyright (c) 2026 eripum9

import re
from pathlib import Path

from packaging.requirements import Requirement
from packaging.utils import canonicalize_name
from packaging.version import Version


WINDOWS = Path(__file__).resolve().parents[1]
ROOT = WINDOWS.parents[2]


def test_contribution_and_issue_templates_exist():
    required = [
        "CONTRIBUTING.md",
        ".github/ISSUE_TEMPLATE/bug_report.yml",
        ".github/ISSUE_TEMPLATE/feature_request.yml",
        ".github/ISSUE_TEMPLATE/enhanced_metadata.yml",
        "docs/platform-roadmap.md",
        "docs/architecture.md",
        "docs/threat-model.md",
        "docs/network-endpoints.md",
    ]
    missing = [path for path in required if not (ROOT / path).exists()]
    assert missing == []


def test_bug_template_collects_required_support_data():
    template = (ROOT / ".github/ISSUE_TEMPLATE/bug_report.yml").read_text(encoding="utf-8")
    required_fields = [
        "app_version",
        "install_type",
        "windows_version",
        "amazon_music_source",
        "enhanced_metadata",
        "fallback_metadata",
        "steps",
        "diagnostics",
    ]
    assert all(field in template for field in required_fields)
    assert "Last.fm session keys" in template
    assert "Recent log lines" in template


def test_readme_keeps_landing_and_support_links():
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    assert "Spotify-style Discord Rich Presence for Amazon Music on Windows" in readme
    assert "releases/latest" in readme
    assert "wiki/troubleshooting" in readme
    assert "wiki/privacy" in readme
    assert "Android support has been discontinued" in readme
    assert "docs/platform-roadmap.md" in readme
    assert "CONTRIBUTING.md" in readme
    assert "Network controls" in readme
    assert "docs/architecture.md" in readme
    assert "docs/threat-model.md" in readme
    assert "docs/network-endpoints.md" in readme


def test_trust_documents_cover_v5_boundaries():
    security = (ROOT / "SECURITY.md").read_text(encoding="utf-8")
    privacy = (ROOT / "docs/privacy.md").read_text(encoding="utf-8")
    architecture = (ROOT / "docs/architecture.md").read_text(encoding="utf-8")
    threat_model = (ROOT / "docs/threat-model.md").read_text(encoding="utf-8")
    endpoints = (ROOT / "docs/network-endpoints.md").read_text(encoding="utf-8")
    assert "private vulnerability reporting" in security
    assert "Windows Credential Manager" in privacy
    assert "TaskSupervisor" in architecture
    assert "Amazify localhost bridge" in threat_model
    destinations = {
        line.split("|")[1].strip().strip("`")
        for line in endpoints.splitlines()
        if line.startswith("| `")
    }
    assert {"api.deezer.com", "itunes.apple.com", "api.github.com"}.issubset(destinations)


def test_platform_roadmap_keeps_windows_stable_and_macos_active_beta():
    roadmap = (ROOT / "docs/platform-roadmap.md").read_text(encoding="utf-8")
    assert "Windows is the published stable platform" in roadmap
    assert "macOS is an active beta development target" in roadmap
    assert "| macOS | Active beta | `master` |" in roadmap
    assert "not yet a published stable or notarized release" in roadmap
    assert "Fundamental user-visible behavior must be implemented and tested for both platforms" in roadmap
    assert "Android support is discontinued" in roadmap
    assert "Linux remains out of scope" in roadmap
    assert "official desktop app surface" in roadmap
    assert "research/linux-metadata-rpc" not in roadmap
    assert "research/macos-metadata-rpc" not in roadmap


def test_official_release_workflow_keeps_trust_guards():
    workflow = (ROOT / ".github/workflows/release-draft.yml").read_text(encoding="utf-8")
    spec = (WINDOWS / "AmazonMusicRPC.spec").read_text(encoding="utf-8")
    lock = (WINDOWS / "requirements-release.txt").read_text(encoding="utf-8")
    requirements = (WINDOWS / "requirements.txt").read_text(encoding="utf-8")
    assert "workflow_dispatch:" in workflow
    assert "refs/heads/master" in workflow
    assert "cargo metadata --format-version 1 --no-deps --locked" in workflow
    assert "cargo test --locked --workspace" in workflow
    assert "cargo clippy --locked --workspace --all-targets -- -D warnings" in workflow
    assert "cargo audit --file Cargo.lock" in workflow
    assert "cargo cyclonedx --all" in workflow
    assert "tools/build-native.ps1" in workflow
    assert "tools/test-native-bundle.ps1" in workflow
    assert "tools/test-native-installer.ps1" in workflow
    assert "crates/desktop/amazon-music-rpc-v6.cdx.json" in workflow
    assert "crates/desktop/Cargo.toml" in (ROOT / "tools/build-native.ps1").read_text(encoding="utf-8")
    assert "V6/" not in workflow
    assert "PyInstaller" not in workflow
    assert "Windows/installer.iss" not in workflow
    assert "cargo build --release --locked" in (ROOT / "tools/build-native.ps1").read_text(encoding="utf-8")
    assert "origin/master" in workflow
    assert "--draft" in workflow
    assert "gh release create" in workflow
    assert "gh release publish" not in workflow
    assert "AmazonMusicRPC_Setup.exe.sha256" in workflow
    assert "attest-build-provenance@4d101475d8b20a2381f78447822ac1eab6504dd8" in workflow
    assert "upx=False" in spec
    assert "strip=False" in spec
    crypto_pin = next(
        Requirement(line.rstrip(" \\"))
        for line in lock.splitlines()
        if line.startswith("cryptography==")
    )
    assert Version(next(iter(crypto_pin.specifier)).version) >= Version("50.0.2")
    assert "cryptography==49.0.0" not in lock
    pip_pin = next(
        Requirement(line.rstrip(" \\"))
        for line in lock.splitlines()
        if line.startswith("pip==")
    )
    assert Version(next(iter(pip_pin.specifier)).version) >= Version("26.2.1")
    assert "pip==26.1.2" not in lock
    pillow_pin = next(
        Requirement(line.rstrip(" \\"))
        for line in lock.splitlines()
        if line.lower().startswith("pillow==")
    )
    assert Version(next(iter(pillow_pin.specifier)).version) >= Version("13.0.0")
    assert "pillow==12.2.0" not in lock
    assert "--hash=sha256:" in lock
    assert "WINDOWS_SIGNING" not in workflow
    assert "signtool" not in workflow.lower()
    declared_pillow = next(
        Requirement(line)
        for line in requirements.splitlines()
        if line.lower().startswith("pillow==")
    )
    assert len(declared_pillow.specifier) == 1
    assert "subject-path: target/release/bundle/nsis/AmazonMusicRPC_Setup.exe" in workflow
    assert "--expected-pillow" not in workflow


def test_release_inputs_are_data_and_target_guard_runs_before_mutation():
    workflow = (ROOT / ".github/workflows/release-draft.yml").read_text(encoding="utf-8")
    ci = (ROOT / ".github/workflows/windows-tests.yml").read_text(encoding="utf-8")
    assert "INPUT_VERSION: ${{ inputs.version }}" in workflow
    assert "INPUT_SUMMARY: ${{ inputs.summary }}" in workflow
    assert "-Summary $env:INPUT_SUMMARY" in workflow
    assert "'${{ inputs.version }}'" not in workflow
    assert "'${{ inputs.summary }}'" not in workflow
    guard = workflow.index("& .github/scripts/test-release-target.ps1")
    assert guard < workflow.index("gh release edit") < workflow.index("gh release upload")
    assert guard < workflow.index("gh release create")
    assert "- Installer SHA256: $($hash)" in workflow
    assert "test-release-target-offline.ps1" in ci
    assert (ROOT / ".github/scripts/test-release-target.ps1").is_file()


def test_release_lock_matches_all_declared_dependency_pins():
    lock_path = WINDOWS / "requirements-release.txt"
    assert lock_path.suffix == ".txt"
    assert not (WINDOWS / "requirements-release.lock").exists()
    lock = lock_path.read_text(encoding="utf-8")
    locked = {
        canonicalize_name(requirement.name): requirement
        for line in lock.splitlines()
        if line and not line[0].isspace() and not line.startswith(("#", "-"))
        for requirement in [Requirement(line.rstrip(" \\"))]
    }
    for filename in ("requirements.txt", "requirements-dev.txt", "requirements-build.txt"):
        for line in (WINDOWS / filename).read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.lstrip().startswith(("#", "-")):
                continue
            requirement = Requirement(line)
            name = canonicalize_name(requirement.name)
            assert name in locked, f"{filename}: {name} missing from release lock"
            assert locked[name].specifier == requirement.specifier, (
                f"{filename}: {requirement} does not match {locked[name]}"
            )


def test_pytest_enforces_measurable_coverage_floor():
    config = (ROOT / "pyproject.toml").read_text(encoding="utf-8")
    workflow = (ROOT / ".github/workflows/windows-tests.yml").read_text(encoding="utf-8")
    assert "fail_under = 45" in config
    assert "--cov-fail-under=45" in workflow
    assert "Pytest with coverage threshold" in workflow


def test_required_windows_gate_includes_native_and_legacy_suites():
    workflow = (ROOT / ".github/workflows/windows-tests.yml").read_text(encoding="utf-8")
    assert "needs: [python-v5, rust-v6]" in workflow
    assert "if: always()" in workflow
    assert 'test "$PYTHON_RESULT" = success && test "$RUST_RESULT" = success' in workflow
    assert "cargo test --locked --workspace" in workflow
    assert "cargo clippy --locked --workspace --all-targets -- -D warnings" in workflow
    assert "python_v5_to_native_profile -- --exact --ignored" in workflow


def test_windows_workflows_use_winsdk_wheel_runtime():
    tests = (ROOT / ".github/workflows/windows-tests.yml").read_text(encoding="utf-8")
    security = (ROOT / ".github/workflows/security.yml").read_text(encoding="utf-8")
    for workflow in (tests, security):
        assert 'python-version: "3.12.10"' in workflow
    assert "--only-binary=winsdk" in tests


def test_windows_runtime_avoids_powershell_policy_bypass_and_packages_security_modules():
    runtime_sources = [
        (WINDOWS / "updater.py").read_text(encoding="utf-8"),
        (WINDOWS / "amazon_devtools.py").read_text(encoding="utf-8"),
        (WINDOWS / "windows_file_dialog.py").read_text(encoding="utf-8"),
    ]
    spec = (WINDOWS / "AmazonMusicRPC.spec").read_text(encoding="utf-8")
    assert all("ExecutionPolicy" not in source and "Bypass" not in source for source in runtime_sources)
    assert "'credential_store'" in spec
    assert "'network_audit'" in spec
