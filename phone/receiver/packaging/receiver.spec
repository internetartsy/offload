# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller build for OsmoRelay Receiver (V2 Phone).

    pyinstaller packaging/receiver.spec --noconfirm

macOS gets a .app bundle, Windows and Linux a single folder. Uploads are never
stored inside the bundle: they land in the save folder (~/Movies/OsmoRelay by
default) via the per-user data directory (see _user_data_dir in app.py).
"""

import os
import sys

# UPX shrinks the bundle when the `upx` binary is installed; off for iteration.
USE_UPX = os.environ.get("OSMORELAY_NO_UPX") != "1"

a = Analysis(
    ["../desktop.py"],
    pathex=[".."],
    binaries=[],
    datas=[("../templates", "templates")],
    # Imported lazily inside functions, so PyInstaller cannot see them.
    hiddenimports=[
        "waitress",
        "waitress.task",
        "webview",
        "qrcode",
        "qrcode.image.pil",
        "PIL.Image",
        "places",
        "tls",
        "cheroot.wsgi",
        "cheroot.ssl.builtin",
    ],
    excludes=["tkinter", "matplotlib", "numpy", "PyQt5", "PySide2"],
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="OsmoRelay Receiver",
    debug=False,
    strip=False,
    upx=USE_UPX,
    console=False,  # no terminal window
)

coll = COLLECT(exe, a.binaries, a.zipfiles, a.datas, strip=False, upx=USE_UPX, name="OsmoRelay Receiver")

if sys.platform == "darwin":
    app = BUNDLE(
        coll,
        name="OsmoRelay Receiver.app",
        icon=None,
        bundle_identifier="dev.osmorelay.phone-receiver",  # V1 Desktop is dev.osmorelay.receiver
        info_plist={
            "CFBundleName": "OsmoRelay Receiver",
            "CFBundleDisplayName": "OsmoRelay Receiver",
            "NSHighResolutionCapable": True,
            "LSMinimumSystemVersion": "10.14",
            # Phones on the same Wi-Fi connect to this Mac; macOS asks first.
            "NSLocalNetworkUsageDescription": (
                "OsmoRelay Receiver accepts clips sent from your phone on this Wi-Fi network."
            ),
        },
    )
