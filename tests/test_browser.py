"""Live-browser smoke tests.

The unit suite exercises the server through Flask's test client, which never
parses a single line of JavaScript. Two client-side bugs — a duplicate `const`
that silently killed the whole send page, and a double `addRow` that rendered
a stale duplicate on every upload — survived 220 passing tests because of it.

These tests drive a real Chrome against a real server socket. They are slow
(~10s) and need Chrome plus playwright installed; they skip otherwise instead
of failing. Run them explicitly when touching templates or the upload flow:

    python -m pytest tests/test_browser.py -q
"""

import shutil
import socket
import sys
import threading
import time
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

playwright = pytest.importorskip("playwright", reason="playwright is not installed")
from playwright.sync_api import sync_playwright  # noqa: E402

import app as relay  # noqa: E402

CHROME_CANDIDATES = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
]


def find_chrome() -> str | None:
    for candidate in CHROME_CANDIDATES:
        if Path(candidate).exists():
            return candidate
    for binary in ("google-chrome", "chromium", "chromium-browser", "chrome"):
        found = shutil.which(binary)
        if found:
            return found
    return None


CHROME = find_chrome()
needs_chrome = pytest.mark.skipif(CHROME is None, reason="no Chrome/Chromium binary found")


@pytest.fixture(scope="module")
def live_server(tmp_path_factory):
    """A real server on a real socket, in a daemon thread."""
    tmp = tmp_path_factory.mktemp("browser")
    relay.INBOX = tmp / "inbox"
    relay.PARTIALS = relay.INBOX / ".partials"
    relay.DATA_DIR = tmp / "data"
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    relay.TOKEN = "browser-test-token"
    relay.app.config.update(TESTING=False)

    probe = socket.socket()
    probe.bind(("127.0.0.1", 0))
    port = probe.getsockname()[1]
    probe.close()

    import os

    os.environ["OSMORELAY_PORT"] = str(port)
    from waitress import serve

    thread = threading.Thread(
        target=serve,
        kwargs={"app": relay.app, "host": "127.0.0.1", "port": port, "threads": 4},
        daemon=True,
    )
    thread.start()
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                break
        except OSError:
            time.sleep(0.1)
    else:
        pytest.fail("test server did not start")
    yield port
    os.environ.pop("OSMORELAY_PORT", None)


@pytest.fixture(scope="module")
def browser():
    with sync_playwright() as pw:
        handle = pw.chromium.launch(executable_path=CHROME, args=["--no-sandbox"])
        yield handle
        handle.close()


def authed(port: int, path: str) -> str:
    return f"http://127.0.0.1:{port}{path}?token=browser-test-token"


@needs_chrome
def test_dashboard_renders_with_live_data(live_server, browser, tmp_path_factory):
    seed = tmp_path_factory.mktemp("seed") / "DJI_0007.MP4"
    seed.write_bytes(b"\x00" * 1024)

    page = browser.new_page(viewport={"width": 1280, "height": 900})
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(authed(live_server, "/classic"), wait_until="networkidle")

    assert page.locator("text=Pair your phone").count() == 1
    assert page.locator("#fileList, #rows, table").count() >= 1
    assert not errors, errors
    page.close()


@needs_chrome
def test_locked_page_explains_itself(live_server, browser):
    page = browser.new_page()
    page.goto(f"http://127.0.0.1:{live_server}/", wait_until="domcontentloaded")
    assert "airing" in page.content()  # "Pairing code required"
    page.close()


@needs_chrome
def test_phone_upload_end_to_end(live_server, browser, tmp_path_factory):
    """Pick a file in the page's own picker; it must arrive exactly once."""
    payload = tmp_path_factory.mktemp("clip") / "CHROME_E2E.mp4"
    payload.write_bytes(b"\x01\x02\x03" * 400_000)  # ~1.2 MB, two chunks

    page = browser.new_page(viewport={"width": 390, "height": 844})
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(authed(live_server, "/send"), wait_until="networkidle")

    # The send page is dead unless its script parsed and ran.
    assert page.locator("#code").inner_text().strip().isdigit()

    with page.expect_file_chooser() as chooser:
        page.locator("#drop").click()
    chooser.value.set_files(str(payload))

    page.wait_for_selector(".row .k", timeout=30_000)
    page.wait_for_function(
        """() => [...document.querySelectorAll('.row .k')]
                  .every(e => e.textContent !== 'sending')""",
        timeout=30_000,
    )
    rows = page.locator(".row").all_inner_texts()
    assert len(rows) == 1, f"duplicate rows rendered: {rows}"
    assert "CHROME_E2E.mp4" in rows[0]
    assert not errors, errors
    page.close()

@needs_chrome
def test_camera_app_runs_the_demo_offload(live_server, browser, monkeypatch):
    """The React app: find the demo camera, connect, and watch it finish."""
    if not relay.WEB_INDEX.exists():
        pytest.skip("web bundle not built (cd web && npm run build)")
    from camera import scanner

    monkeypatch.setenv("OSMORELAY_DEMO_FILE_BYTES", "30000")
    monkeypatch.setattr(scanner, "scan", lambda seconds=6: [])
    monkeypatch.setattr(relay, "_offload", None)
    page = browser.new_page(viewport={"width": 1100, "height": 900})
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    try:
        page.goto(authed(live_server, "/"), wait_until="networkidle")
        page.get_by_role("button", name="Find my camera").click()
        page.get_by_role("button", name="Connect").last.click()
        page.get_by_text("All done").wait_for(timeout=90_000)
        assert page.get_by_text("45 of 45 new files").count() == 1
        page.get_by_role("button", name="Done").click()
        page.get_by_role("button", name="Find my camera").wait_for()
        assert not errors, errors
    finally:
        page.close()
        if relay._offload is not None and not relay._offload.finished:
            relay._offload.cancel()
        if relay._demo_camera is not None:
            relay._demo_camera.stop()
            relay._demo_camera = None


@needs_chrome
def test_back_arrow_during_connect_returns_to_camera_list(live_server, browser, monkeypatch):
    if not relay.WEB_INDEX.exists():
        pytest.skip("web bundle not built (cd web && npm run build)")
    from camera import scanner

    monkeypatch.setattr(scanner, "scan", lambda seconds=6: [])
    monkeypatch.setattr(relay, "_offload", None)
    page = browser.new_page(viewport={"width": 1100, "height": 900})
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    try:
        page.goto(authed(live_server, "/"), wait_until="networkidle")
        page.get_by_role("button", name="Find my camera").click()
        page.get_by_role("button", name="Connect").last.click()
        back = page.get_by_role("button", name="Back to camera list")
        back.wait_for(timeout=5_000)  # the demo is still pairing here
        back.click()
        page.get_by_role("button", name="Find my camera").wait_for(timeout=5_000)
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline and not relay._offload.finished:
            time.sleep(0.1)
        assert relay._offload.snapshot()["phase"] == "cancelled"
        assert not errors, errors
    finally:
        page.close()
        if relay._offload is not None and not relay._offload.finished:
            relay._offload.cancel()
        if relay._demo_camera is not None:
            relay._demo_camera.stop()
            relay._demo_camera = None


@needs_chrome
def test_connect_asks_where_to_save_with_recent_folders(live_server, browser, monkeypatch, tmp_path):
    if not relay.WEB_INDEX.exists():
        pytest.skip("web bundle not built (cd web && npm run build)")
    from camera import places, scanner
    from camera.models import Advert, MODELS

    pocket = Advert("uuid-1", "OsmoPocket4P-6E55", -52, MODELS[0x0022])
    monkeypatch.setattr(scanner, "scan", lambda seconds=6: [pocket])
    monkeypatch.setattr(relay, "_offload", None)
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(tmp_path / "Movies" / "OsmoRelay"))
    (tmp_path / "ssd").mkdir()
    relay._places().set_destination(str(tmp_path / "ssd"))  # so there is a recent list
    monkeypatch.setattr(places, "folder_chooser", lambda start: str(tmp_path / "picked"))

    page = browser.new_page(viewport={"width": 1100, "height": 900})
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    try:
        page.goto(authed(live_server, "/"), wait_until="networkidle")
        page.get_by_role("button", name="Find my camera").click()
        page.get_by_role("button", name="Connect").first.click()
        dialog = page.get_by_role("dialog")
        dialog.get_by_text("Where should the files go?").wait_for()
        radios = dialog.get_by_role("radio")
        radios.first.wait_for()
        assert radios.count() >= 2, "current folder plus a recent one"
        assert dialog.get_by_role("checkbox", name="Sort into folders by quality").is_checked()
        dialog.get_by_role("button", name="Choose another folder…").click()
        dialog.get_by_text(str(tmp_path / "picked").replace(str(Path.home()), "~")).wait_for()
        page.screenshot(path=str(Path(__file__).parent.parent / "build" / "save-dialog.png"))
        dialog.get_by_role("button", name="Cancel").click()
        page.get_by_role("dialog").wait_for(state="detached")
        assert relay._offload is None, "Cancel must not start a transfer"
        assert relay._places().destination == (tmp_path / "picked").resolve()
        assert not errors, errors
    finally:
        page.close()
