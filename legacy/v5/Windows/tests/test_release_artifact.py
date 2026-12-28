# MIT License - Copyright (c) 2026 eripum9

from types import SimpleNamespace

import pytest

import release_artifact


@pytest.mark.parametrize("modules, files, expected", [
    (["PIL"], [], True),
    (["PIL.Image"], [], True),
    ([], [r"PIL\_imaging.pyd"], True),
    ([], ["PIL/_imagingmath.pyd"], True),
    (["PySide6.QtGui", "PILother"], ["icon.png"], False),
])
def test_detects_pillow_in_python_archive_or_bundled_files(modules, files, expected):
    archive = SimpleNamespace(
        toc=files,
        open_embedded_archive=lambda name: SimpleNamespace(toc=modules),
    )
    assert release_artifact.contains_pillow(archive) is expected
