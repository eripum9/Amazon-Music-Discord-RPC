# MIT License - Copyright (c) 2026 eripum9

import sys

import pytest

import release_smoke


@pytest.mark.parametrize("embedded, expected_exit", [(False, 0), (True, 1), (None, 1)])
def test_packaged_smoke_rejects_pillow_or_failed_inspection(monkeypatch, tmp_path, embedded, expected_exit, capsys):
    def inspect(path):
        if embedded is None:
            raise ValueError("unreadable archive")
        return embedded

    executable = tmp_path / "AmazonMusicRPC.exe"
    executable.touch()
    monkeypatch.setattr(release_smoke, "WINDOWS_DIR", tmp_path)
    monkeypatch.setattr(release_smoke, "installer_version", lambda: release_smoke.APP_VERSION)
    monkeypatch.setattr(release_smoke, "packaged_pillow_present", inspect)
    monkeypatch.setattr(sys, "argv", ["release_smoke", "--allow-missing-installer", "--executable", str(executable)])
    assert release_smoke.main() == expected_exit
    if expected_exit:
        message = "Unexpected Pillow" if embedded else "unreadable archive"
        assert message in capsys.readouterr().err
