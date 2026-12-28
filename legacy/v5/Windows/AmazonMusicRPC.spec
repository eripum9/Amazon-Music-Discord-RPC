import os
import ast
import PySide6
from PyInstaller.utils.hooks import collect_submodules
from PyInstaller.utils.win32.versioninfo import VSVersionInfo, FixedFileInfo, StringFileInfo, StringTable, StringStruct, VarFileInfo, VarStruct

block_cipher = None
project_dir = os.path.dirname(os.path.abspath(SPEC))
repository_dir = os.path.abspath(os.path.join(project_dir, '..', '..', '..'))
with open(os.path.join(project_dir, 'config.py'), encoding='utf-8') as config_file:
    config_tree = ast.parse(config_file.read())
versions = [ast.literal_eval(node.value) for node in config_tree.body
            if isinstance(node, ast.Assign) and any(isinstance(target, ast.Name) and target.id == 'APP_VERSION' for target in node.targets)]
if len(versions) != 1 or not isinstance(versions[0], str):
    raise ValueError('config.py must declare exactly one literal APP_VERSION')
app_version = versions[0]
version_parts = app_version.split('.')
if len(version_parts) != 3 or any(not part.isascii() or not part.isdigit() or int(part) > 65535 for part in version_parts):
    raise ValueError('APP_VERSION must have three numeric components in the Windows version range')
numeric_version = tuple(map(int, version_parts)) + (0,)
version_info = VSVersionInfo(
    ffi=FixedFileInfo(filevers=numeric_version, prodvers=numeric_version),
    kids=[StringFileInfo([StringTable('040904b0', [
        StringStruct('CompanyName', 'PumpgunStudios'),
        StringStruct('FileDescription', 'Amazon Music RPC'),
        StringStruct('FileVersion', app_version),
        StringStruct('ProductName', 'Amazon Music RPC'),
        StringStruct('ProductVersion', app_version),
    ])]), VarFileInfo([VarStruct('Translation', [1033, 1200])])],
)
shared_hidden_imports = collect_submodules('Shared')
pyside_dir = os.path.dirname(PySide6.__file__)
qt_runtime_binaries = [
    (os.path.join(pyside_dir, name), '.')
    for name in ('VCRUNTIME140.dll', 'VCRUNTIME140_1.dll')
]

a = Analysis(
    [os.path.join(project_dir, 'main.py')],
    pathex=[repository_dir, project_dir],
    binaries=qt_runtime_binaries,
    datas=[
        (os.path.join(project_dir, 'icon.png'), '.'),
    ],
    hiddenimports=[
        'PySide6.QtCore',
        'PySide6.QtGui',
        'PySide6.QtNetwork',
        'PySide6.QtWidgets',
        'winsdk',
        'winsdk.windows.media.control',
        'webview',
        'clr',
        'pythonnet',
        'track_picker',
        'diagnostics_ui',
        'status_summary',
        'rpc_state',
        'metadata_pipeline',
        'launcher_diagnostics',
        'security_trust',
        'desktop_runtime',
        'app_models',
        'runtime_state',
        'task_supervisor',
        'structured_logging',
        'window_controller',
        'rpc_controller',
        'command_controller',
        'credential_store',
        'network_audit',
        'qt_tray_ui',
        'windows_file_dialog',
        'self_tests',
        'updater',
        'lastfm',
        'pylast',
        'listenbrainz_scrobbler',
        'liblistenbrainz',
        'notification_reader',
        'amazon_devtools',
        'windows_listener_owner',
        'amazon_status_overlay',
        'amazify_compat',
        'amazify_rpc_bridge',
        'winsdk.windows.ui.notifications',
        'winsdk.windows.ui.notifications.management',
        *shared_hidden_imports,
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        'PIL',
        'PySide6.Qt3DAnimation',
        'PySide6.Qt3DCore',
        'PySide6.Qt3DExtras',
        'PySide6.Qt3DInput',
        'PySide6.Qt3DLogic',
        'PySide6.Qt3DRender',
        'PySide6.QtCharts',
        'PySide6.QtDataVisualization',
        'PySide6.QtGraphs',
        'PySide6.QtMultimedia',
        'PySide6.QtMultimediaWidgets',
        'PySide6.QtOpenGL',
        'PySide6.QtOpenGLWidgets',
        'PySide6.QtPdf',
        'PySide6.QtPdfWidgets',
        'PySide6.QtQml',
        'PySide6.QtQmlModels',
        'PySide6.QtQmlWorkerScript',
        'PySide6.QtQuick',
        'PySide6.QtQuick3D',
        'PySide6.QtQuickControls2',
        'PySide6.QtQuickWidgets',
        'PySide6.QtRemoteObjects',
        'PySide6.QtScxml',
        'PySide6.QtSensors',
        'PySide6.QtSerialPort',
        'PySide6.QtSpatialAudio',
        'PySide6.QtSql',
        'PySide6.QtStateMachine',
        'PySide6.QtSvg',
        'PySide6.QtSvgWidgets',
        'PySide6.QtTextToSpeech',
        'PySide6.QtWebChannel',
        'PySide6.QtWebEngineCore',
        'PySide6.QtWebEngineWidgets',
        'PySide6.QtWebSockets',
    ],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)
a.binaries = [
    binary
    for binary in a.binaries
    if not (
        os.path.basename(binary[0]).lower() == 'icuuc.dll'
        or os.path.basename(binary[0]).lower().startswith('icudt')
    )
]
pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.zipfiles,
    a.datas,
    [],
    name='AmazonMusicRPC',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=os.path.join(project_dir, 'icon.ico'),
    version=version_info,
)
