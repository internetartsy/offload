# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller build for Offload Desktop (V1).

    pyinstaller packaging/offload.spec --noconfirm

macOS gets a .app bundle, Windows and Linux a single executable. Footage is
never stored inside the bundle — the app writes to the per-user data directory
(see _user_data_dir in app.py).
"""

import os
import pathlib
import pkgutil
import sys

import bleak

# BLE backends are platform-specific and get renamed between bleak releases
# (coresource became corebluetooth in 3.x). Naming one that does not exist is a
# hard build error, so discover what is actually installed.
_BACKEND_DIR = pathlib.Path(bleak.__file__).parent / "backends"
_AVAILABLE = {m.name for m in pkgutil.iter_modules([str(_BACKEND_DIR)])}
_PREFERRED = {"darwin": "corebluetooth", "win32": "winrt"}.get(sys.platform, "bluezdbus")
BLEAK_BACKENDS = [f"bleak.backends.{_PREFERRED}"] if _PREFERRED in _AVAILABLE else ["bleak.backends.device"]

# UPX compression shrinks the bundle when the `upx` binary is installed
# (it is not on a fresh machine; PyInstaller then silently skips it).
# Keep it on for releases, off for iteration.
USE_UPX = os.environ.get("OSMORELAY_NO_UPX") != "1"

# One version number for every installer (DMG, .deb, Setup.exe).
VERSION = (pathlib.Path(SPECPATH).parent / "VERSION").read_text().strip()

block_cipher = None

a = Analysis(
    ["../desktop.py"],
    pathex=[".."],
    binaries=[],
    datas=[
        ("../templates", "templates"),
        ("../static", "static"),  # the React app, built by `npm run build` in web/
        ("../camera/demo_manifest.bin", "camera"),
        ("../VERSION", "."),  # shown in Settings (app.VERSION)
    ],
    # Imported lazily inside functions, so PyInstaller cannot see them.
    hiddenimports=[
        "waitress",
        "waitress.task",
        "webview",
        "bleak",
        *BLEAK_BACKENDS,
        "places",
        "camera.ble_pair",
        "camera.datalink",
        "camera.manifest",
        "camera.models",
        "camera.offload",
        "camera.scanner",
        "camera.simulator",
        "camera.wifi",
        # Phone beta (Settings → Receive from phone): V2's receiver, in-process.
        "phone_beta",
        "receiver",
        "limits",
        "qrcode",
        "qrcode.image.pil",
        "PIL.Image",
        "PIL.PngImagePlugin",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=["tkinter", "matplotlib", "numpy", "PyQt5", "PySide2"],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="Offload",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=USE_UPX,
    console=False,  # no terminal window
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=USE_UPX,
    upx_exclude=[],
    name="Offload",
)

if sys.platform == "darwin":
    app = BUNDLE(
        coll,
        name="Offload.app",
        icon=None,
        bundle_identifier="dev.osmorelay.receiver",
        info_plist={
            "CFBundleName": "Offload",
            "CFBundleDisplayName": "Offload",
            "CFBundleShortVersionString": VERSION,
            "CFBundleVersion": VERSION,
            "NSHighResolutionCapable": True,
            "LSMinimumSystemVersion": "11.0",
            # Needed so the window can reach the network while the user is
            # on the camera's Wi-Fi, and to keep working without focus.
            "NSAppTransportSecurity": {"NSAllowsLocalNetworking": True},
            # Without this, macOS kills the process the moment the Scan
            # button touches CoreBluetooth.
            "NSBluetoothAlwaysUsageDescription": (
                "Offload pairs with your camera over Bluetooth to switch on its Wi-Fi."
            ),
            # The camera is a local-network device (192.168.2.1); macOS asks first.
            "NSLocalNetworkUsageDescription": (
                "Offload copies clips from your camera over its Wi-Fi network."
            ),
        },
    )