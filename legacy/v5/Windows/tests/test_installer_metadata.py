# MIT License - Copyright (c) 2026 eripum9
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest


WINDOWS = Path(__file__).resolve().parents[1]
ROOT = WINDOWS.parents[2]


def version_resource():
    pytest.importorskip('PyInstaller')
    pytest.importorskip('PySide6')
    spec = WINDOWS / 'AmazonMusicRPC.spec'
    source = spec.read_text(encoding='utf-8').split('shared_hidden_imports =', 1)[0]
    namespace = {'SPEC': str(spec)}
    exec(compile(source, str(spec), 'exec'), namespace)
    return namespace['version_info'], namespace['app_version']


def test_v5_executable_resource_tracks_config():
    info, version = version_resource()
    major, minor, patch = map(int, version.split('.'))
    assert info.ffi.fileVersionMS == major * 65536 + minor
    assert info.ffi.fileVersionLS == patch * 65536
    assert info.ffi.productVersionMS == info.ffi.fileVersionMS
    assert info.ffi.productVersionLS == info.ffi.fileVersionLS
    assert "StringStruct('ProductVersion', '%s')" % version in str(info)
    assert "StringStruct('CompanyName', 'PumpgunStudios')" in str(info)


@pytest.mark.skipif(sys.platform != 'win32', reason='Inno Setup requires Windows')
def test_v5_installer_compiler_rejects_stale_binary(tmp_path):
    pytest.importorskip('PyInstaller')
    from PyInstaller.utils.win32.versioninfo import write_version_info_to_executable

    compiler = Path(os.environ.get('LOCALAPPDATA', '')) / 'Programs' / 'Inno Setup 6' / 'ISCC.exe'
    if not compiler.is_file():
        pytest.skip('Inno Setup compiler not installed at the local build path')
    info, _ = version_resource()
    (tmp_path / 'dist').mkdir()
    exe = tmp_path / 'dist' / 'AmazonMusicRPC.exe'
    shutil.copyfile(sys.executable, exe)
    for name in ('installer.iss', 'icon.ico', 'icon.png'):
        shutil.copyfile(WINDOWS / name, tmp_path / name)
    command = [str(compiler), '/Qp', str(tmp_path / 'installer.iss')]
    stale = subprocess.run(command, capture_output=True, text=True)
    assert stale.returncode != 0
    assert 'version does not match' in stale.stdout + stale.stderr
    write_version_info_to_executable(str(exe), info)
    valid = subprocess.run(command, capture_output=True, text=True)
    assert valid.returncode == 0, valid.stdout + valid.stderr


def test_v6_installer_metadata_and_version_guard():
    nsi = (ROOT / 'tools/native.nsi').read_text(encoding='utf-8')
    build = (ROOT / 'tools/build-native.ps1').read_text(encoding='utf-8')
    resource = (ROOT / 'crates/desktop/build.rs').read_text(encoding='utf-8')
    assert '"Publisher" "PumpgunStudios"' in nsi
    assert '"DisplayIcon"' in nsi and '$INSTDIR\\${APP_EXE}' in nsi
    assert '${GetSize} "$INSTDIR"' in nsi and '"EstimatedSize" $0' in nsi
    assert '$ExecutableVersion.FileVersion -cne $Version' in build
    assert '$ExecutableVersion.ProductVersion -cne $Version' in build
    assert '.set_icon(' in resource and '.set("CompanyName", "PumpgunStudios")' in resource
