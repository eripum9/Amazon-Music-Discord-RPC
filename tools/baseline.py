# MIT License - Copyright (c) 2026 eripum9
"""Measure isolated v5 window launches without touching the installed profile."""
import ctypes
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

WINDOWS = Path(__file__).resolve().parents[1] / "legacy" / "v5" / "Windows"
USER = ctypes.windll.user32
ENUM = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)


def visible(pids):
    windows = []

    @ENUM
    def visit(hwnd, _):
        pid = ctypes.c_ulong()
        USER.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids and USER.IsWindowVisible(hwnd) and USER.GetWindowTextLengthW(hwnd):
            windows.append(hwnd)
        return True

    USER.EnumWindows(visit, 0)
    return windows


def measure(source, flag, directory):
    helper = directory / "picker.json"
    helper.write_text('{"mode":"correction","raw_track":{"title":"Benchmark"}}')
    if source:
        code = (
            "import time,os; print('entry',time.perf_counter(),flush=True);"
            "import config;config.CONFIG_DIR=os.environ['APPDATA'];"
            "config.CONFIG_PATH=os.path.join(config.CONFIG_DIR,'config.json');"
            "import desktop_runtime;print('imports',time.perf_counter(),flush=True);"
            "desktop_runtime.main()"
        )
        args = [sys.executable, "-c", code]
    else:
        args = [Path(os.environ["LOCALAPPDATA"]) / "Programs/Amazon Music RPC/AmazonMusicRPC.exe"]
    args.append(flag)
    if flag == "--picker":
        args.append(helper)
    start = time.perf_counter()
    with subprocess.Popen(args, cwd=WINDOWS, stdout=subprocess.PIPE,
                          env=dict(os.environ, APPDATA=str(directory), PYINSTALLER_RESET_ENVIRONMENT="1"),
                          creationflags=subprocess.CREATE_NO_WINDOW) as child:
        import psutil
        proc = psutil.Process(child.pid)
        try:
            while child.poll() is None and time.perf_counter() - start < 20:
                pids = {child.pid, *(p.pid for p in proc.children())}
                windows = visible(pids)
                if windows:
                    elapsed = round(1000 * (time.perf_counter() - start))
                    time.sleep(0.65)
                    for hwnd in windows:
                        USER.PostMessageW(hwnd, 0x10, 0, 0)
                    print("source" if source else "installed", flag, "visible_ms", elapsed, flush=True)
                    break
                time.sleep(0.015)
            else:
                print(flag, "no visible window", child.poll(), flush=True)
            child.wait(timeout=6)
        finally:
            if child.poll() is None:
                for p in proc.children(recursive=True):
                    p.kill()
                child.kill()
        if source:
            for line in child.stdout.read().decode(errors="replace").splitlines():
                if line.startswith(("entry ", "imports ")):
                    label, stamp = line.split()
                    print(label, round((float(stamp) - start) * 1000), flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        for use_source in [False, True]:
            for mode in ["--settings", "--diagnostics", "--picker"]:
                for _ in range(3):
                    measure(use_source, mode, Path(tmp))
