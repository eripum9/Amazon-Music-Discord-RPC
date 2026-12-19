# Python v5 (Legacy)

This directory contains the Python Windows implementation of Amazon Music RPC
v5. It remains independently buildable from source and does not require Rust
or Node.js. The stable Windows release is v5; native Rust v6.0.0-dev.8 is a
development preview and is not an official release.

## Run from source

From the repository root on Windows, create/activate a Python 3.12 environment,
then run:

```powershell
Set-Location legacy/v5
python -m pip install -r Windows\requirements.txt
python Windows\main.py
```

## Test

From the repository root:

```powershell
python -m pip install -r legacy\v5\Windows\requirements-dev.txt
python -m pytest legacy\v5\Windows\tests
python -m pytest legacy\v5\Windows\tests\integration -q
```

Shared playback tests are located in the repository-level `Shared/tests/`.
From the repository root, run them with:

```powershell
python -m pytest Shared\tests
```

## Build

From the repository root, install the build requirements and run the Windows
build script:

```powershell
python -m pip install -r legacy\v5\Windows\requirements-build.txt
.\legacy\v5\Windows\build.bat
```

The installer build additionally requires Inno Setup 6. Python v5 dependencies,
entry points, packaging files and version metadata stay in this legacy tree;
its build does not invoke the Rust workspace or Node.js. `MacOS/` and `Shared/`
remain at the repository root and have not been moved.

## Maintenance

v5 remains stable until v6 is officially released. After that, v5 is intended
to enter Legacy/LTS maintenance limited to security fixes, necessary dependency
updates, and bugs that break builds or core functionality. See the repository
[release process](../../docs/release-process.md) and [security policy](../../SECURITY.md).
