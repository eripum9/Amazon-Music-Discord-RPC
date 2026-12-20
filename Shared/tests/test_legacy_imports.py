# MIT License - Copyright (c) 2026 eripum9
import subprocess
import sys
from pathlib import Path

import pytest


@pytest.mark.skipif(sys.platform != "win32", reason="Windows source entry points")
@pytest.mark.parametrize("module", ["rpc_state", "track_picker"])
def test_v5_finds_shared_without_repo_in_pythonpath(tmp_path, module):
    root = Path(__file__).resolve().parents[2]
    windows = root / "legacy" / "v5" / "Windows"
    subprocess.run(
        [
            sys.executable, "-I", "-c",
            "import sys, importlib; from pathlib import Path; "
            "sys.path.insert(0, sys.argv[1]); importlib.import_module(sys.argv[2]); "
            "import Shared; assert Path(Shared.__file__).resolve().parent == Path(sys.argv[3])",
            str(windows), module, str(root / "Shared"),
        ],
        cwd=tmp_path,
        check=True,
        timeout=30,
    )
