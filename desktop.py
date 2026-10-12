"""Desktop wrapper for OsmoRelay.

Double-click this and you get a window showing the pairing QR code. No
terminal, no venv, no typing a URL into a phone browser.

It starts the same server the CLI does, in a background thread, and points a
native webview at it. The webview uses whatever the operating system already
has installed — WebKit on macOS, WebView2 on Windows, GTK WebKit on Linux —
so the download stays small instead of bundling a whole browser.
"""

from __future__ import annotations

import os
import socket
import sys
import threading
import webbrowser
from dataclasses import dataclass

import app as relay

WINDOW_TITLE = "OsmoRelay"


@dataclass
class Launch:
    """Everything the window needs, resolved before anything is opened."""

    host: str
    port: int
    url: str  # console URL, token included

    @property
    def pairing_url(self) -> str:
        return relay.send_url()


def free_port(preferred: int) -> int:
    """Use the requested port if it is available, otherwise take any free one.

    A second copy of the app should open rather than refuse to start.
    """
    for candidate in (preferred, 0):
        probe = socket.socket()
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            probe.bind(("0.0.0.0", candidate))
            return probe.getsockname()[1]
        except OSError:
            continue
        finally:
            probe.close()
    raise SystemExit("No free port available.")


def plan(preferred_port: int | None = None) -> Launch:
    """Resolve the launch configuration without binding or opening anything."""
    preferred = preferred_port if preferred_port is not None else relay.port()
    chosen = free_port(preferred)

    # The server must listen on the port we actually settled on.
    os.environ["OSMORELAY_PORT"] = str(chosen)
    os.environ.setdefault("OSMORELAY_ALLOW_SHUTDOWN", "1")

    return Launch(
        host=os.environ.get("OSMORELAY_BIND", "0.0.0.0"),
        port=chosen,
        url=f"http://localhost:{chosen}/?token={relay.TOKEN}",
    )


def start_server(launch: Launch) -> None:
    """Run the server on a daemon thread so the window owns the main thread.

    Delegates to relay.serve() rather than calling waitress directly, so the
    wrapper always matches the CLI — including TLS, body ceilings, and thread
    caps. A second, divergent serve path here once silently dropped TLS.
    """
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    relay.current_session()
    relay.sweep_partials()
    relay.reclaim_capacity()
    relay.serve()


def wait_until_ready(launch: Launch, timeout: float = 10.0) -> bool:
    """Block until the console answers, so the window never shows an error page."""
    deadline = threading.Event()
    import time

    stop = time.monotonic() + timeout
    while time.monotonic() < stop:
        try:
            with socket.create_connection(("127.0.0.1", launch.port), timeout=0.5):
                return True
        except OSError:
            deadline.wait(0.1)
    return False


def announce(message: str) -> None:
    """Print and flush immediately.

    The process then blocks for its whole life, so a buffered banner would
    never reach a log file or a pipe.
    """
    print(message, flush=True)


def install_folder_chooser(window, webview) -> None:
    """Let "Change folder" open the native picker attached to this window."""
    from camera import places

    def choose(start: str) -> str | None:
        picked = window.create_file_dialog(webview.FileDialog.FOLDER, directory=start)
        return picked[0] if picked else None

    places.folder_chooser = choose


def run(preferred_port: int | None = None) -> int:
    launch = plan(preferred_port)

    thread = threading.Thread(target=start_server, args=(launch,), daemon=True)
    thread.start()
    if not wait_until_ready(launch):
        announce("OsmoRelay failed to start; is the port already in use?")
        return 1

    announce(f"OsmoRelay console: {launch.url}")
    if os.environ.get("OSMORELAY_NO_WINDOW"):
        thread.join()
        return 0

    try:
        import webview
    except ImportError:
        announce("pywebview is not installed — opening your browser instead.")
        webbrowser.open(launch.url)
        thread.join()
        return 0

    window = webview.create_window(
        WINDOW_TITLE,
        launch.url,
        width=1180,
        height=800,
        min_size=(900, 600),
        background_color="#0b0d10",
        text_select=True,
    )
    install_folder_chooser(window, webview)
    # Closing the window ends the process, which stops the daemon thread.
    webview.start()
    return 0


if __name__ == "__main__":
    sys.exit(run())