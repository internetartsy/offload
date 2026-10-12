"""Where copied footage goes, and showing it in the file manager.

The folder is a per-user setting kept in ``settings.json`` under the data
directory: the current destination plus the last few used, so switching
between, say, an external drive and ``~/Movies`` is one click.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Callable

DEFAULT_DESTINATION = Path.home() / "Movies" / "Offload"
RECENT_LIMIT = 5

# Set by the desktop wrapper: opens the native folder picker in the app window
# and returns the chosen path, or None when cancelled.
folder_chooser: Callable[[str], str | None] | None = None


class PlaceError(ValueError):
    pass


class Places:
    def __init__(self, settings_file: Path, default: Path = DEFAULT_DESTINATION):
        self.file = settings_file
        self.default = default

    # ---- settings --------------------------------------------------------

    def _load(self) -> dict:
        try:
            data = json.loads(self.file.read_text())
            return data if isinstance(data, dict) else {}
        except (OSError, ValueError):
            return {}

    def _save(self, data: dict) -> None:
        self.file.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.file.with_suffix(".tmp")
        tmp.write_text(json.dumps(data, indent=1))
        os.replace(tmp, self.file)

    @property
    def destination(self) -> Path:
        saved = self._load().get("destination")
        return Path(saved) if saved else self.default

    @property
    def recent(self) -> list[str]:
        """Recently used folders that still exist, newest first."""
        seen = [str(self.destination)]
        for p in self._load().get("recent", []):
            if p not in seen and Path(p).is_dir():
                seen.append(p)
        seen = seen[:RECENT_LIMIT]
        # The default is always offered: it is created the first time it is used.
        if str(self.default) not in seen:
            seen.append(str(self.default))
        return seen

    def set_destination(self, raw: str) -> Path:
        path = validate_folder(raw)
        data = self._load()
        previous = data.get("destination") or str(self.default)
        history = [str(path), previous] + [p for p in data.get("recent", []) if p not in (str(path), previous)]
        data.update(destination=str(path), recent=history[:RECENT_LIMIT])
        self._save(data)
        return path

    @property
    def sort_by_quality(self) -> bool:
        """Save into 4K 60fps Landscape/, 1080p 30fps Portrait/, Photos/ … (on unless turned off)."""
        return bool(self._load().get("sort_by_quality", True))

    def set_sort_by_quality(self, enabled: bool) -> None:
        data = self._load()
        data["sort_by_quality"] = bool(enabled)
        self._save(data)

    def ensure(self) -> Path:
        """The destination, created if missing (the default does not exist on a fresh Mac)."""
        dest = self.destination
        dest.mkdir(parents=True, exist_ok=True)
        return dest

    def to_dict(self) -> dict:
        return {
            "destination": str(self.destination),
            "display": display_path(self.destination),
            "default": str(self.default),
            "recent": [{"path": p, "display": display_path(Path(p))} for p in self.recent],
            "can_choose": folder_chooser is not None or sys.platform == "darwin",
            "sort_by_quality": self.sort_by_quality,
        }


def display_path(path: Path) -> str:
    try:
        return "~/" + str(path.relative_to(Path.home()))
    except ValueError:
        return str(path)


def validate_folder(raw: str) -> Path:
    """An absolute, writable folder (created if missing). Raises PlaceError."""
    text = (raw or "").strip()
    if not text:
        raise PlaceError("Choose a folder.")
    path = Path(os.path.expanduser(text))
    if not path.is_absolute():
        raise PlaceError("Use a full folder path.")
    path = path.resolve()
    if path.exists() and not path.is_dir():
        raise PlaceError(f"{display_path(path)} is a file, not a folder.")
    try:
        path.mkdir(parents=True, exist_ok=True)
        probe = path / ".osmorelay-write-test"
        probe.write_bytes(b"")
        probe.unlink()
    except OSError as exc:
        raise PlaceError(f"Can't save to {display_path(path)}: {exc.strerror or exc}") from exc
    return path


def choose_folder(start: Path) -> str | None:
    """Ask the person for a folder with the system dialog. None when cancelled."""
    if folder_chooser is not None:
        return folder_chooser(str(start))
    if sys.platform == "darwin":
        script = (
            'POSIX path of (choose folder with prompt "Save camera footage to:" '
            f'default location (POSIX file "{_applescript_escape(str(start))}"))'
        )
        result = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=600)
        if result.returncode != 0:  # -128 = the person pressed Cancel
            return None
        return result.stdout.strip() or None
    raise PlaceError("Folder picking isn't available here; paste a path instead.")


def _applescript_escape(text: str) -> str:
    return text.replace("\\", "\\\\").replace('"', '\\"')


def reveal(path: Path, allowed_roots: list[Path], run=None) -> None:
    """Show a file (selected) or folder in Finder / Explorer / the file manager.

    Only paths inside a known save folder are accepted: the request comes over
    HTTP, and this must not become a way to open arbitrary things.
    """
    target = path.expanduser().resolve()
    roots = [r.expanduser().resolve() for r in allowed_roots]
    if not any(target == r or r in target.parents for r in roots):
        raise PlaceError("That isn't inside a save folder.")
    if not target.exists():
        raise PlaceError(f"{display_path(target)} isn't there any more.")
    if sys.platform == "darwin":
        cmd = ["open", "-R", str(target)] if target.is_file() else ["open", str(target)]
    elif sys.platform.startswith("win"):
        cmd = ["explorer", f"/select,{target}"] if target.is_file() else ["explorer", str(target)]
    else:
        cmd = ["xdg-open", str(target if target.is_dir() else target.parent)]
    # Looked up at call time, never bound as a default: a default argument
    # captured the real subprocess.run once, so tests that stub it still
    # opened Finder windows on every run.
    (run or subprocess.run)(cmd, check=False)
