"""Desktop wrapper tests.

The window itself cannot be exercised headlessly, so these cover the parts
that decide what the window shows and where it points — and the shutdown gate,
which is the one piece of this that touches the network.
"""

import os
import socket
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import desktop


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "IMPORTED", tmp_path / "imported")
    monkeypatch.setattr(relay, "PARTIALS", tmp_path / "inbox" / ".partials")
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(relay, "TOKEN", "desktop-token")
    monkeypatch.delenv("OSMORELAY_ALLOW_SHUTDOWN", raising=False)
    monkeypatch.delenv("OSMORELAY_PORT", raising=False)
    monkeypatch.delenv("OSMORELAY_BIND", raising=False)
    with relay._lock:
        relay._sessions.clear()
        relay._active_code = None
    yield tmp_path


@pytest.fixture
def client():
    relay.app.config.update(TESTING=True)
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer desktop-token"
    return c


class TestFreePort:
    def test_returns_the_requested_port_when_free(self):
        port = desktop.free_port(0)
        assert isinstance(port, int) and port > 0

    def test_falls_back_when_the_preferred_port_is_taken(self):
        s = socket.socket()
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("0.0.0.0", 0))
        taken = s.getsockname()[1]
        s.listen(1)
        try:
            assert desktop.free_port(taken) != taken
        finally:
            s.close()

    def test_never_returns_a_port_it_could_not_bind(self):
        port = desktop.free_port(0)
        probe = socket.socket()
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("0.0.0.0", port))
        probe.close()  # would raise OSError if the port were not actually free


class TestPlan:
    def test_console_url_carries_the_token(self, monkeypatch):
        launch = desktop.plan(0)
        assert launch.url.startswith("http://localhost:")
        assert relay.TOKEN in launch.url

    def test_pairing_url_points_at_the_phone_page(self, monkeypatch):
        launch = desktop.plan(0)
        assert "/send?token=" in launch.pairing_url

    def test_plan_publishes_the_chosen_port_to_the_server(self):
        launch = desktop.plan(0)
        import os

        assert os.environ["OSMORELAY_PORT"] == str(launch.port)

    def test_plan_enables_the_stop_button(self):
        import os

        desktop.plan(0)
        assert os.environ["OSMORELAY_ALLOW_SHUTDOWN"] == "1"

    def test_plan_does_not_downgrade_an_explicit_shutdown_setting(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_ALLOW_SHUTDOWN", "0")
        desktop.plan(0)
        import os

        assert os.environ["OSMORELAY_ALLOW_SHUTDOWN"] == "0"

    def test_bind_address_is_carried_through(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_BIND", "127.0.0.1")
        assert desktop.plan(0).host == "127.0.0.1"


class TestReadiness:
    def test_detects_a_listening_port(self):
        s = socket.socket()
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("127.0.0.1", 0))
        s.listen(1)
        port = s.getsockname()[1]
        try:
            assert desktop.wait_until_ready(desktop.Launch("0.0.0.0", port, "x"), timeout=2.0)
        finally:
            s.close()

    def test_gives_up_on_a_dead_port(self):
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
        s.close()  # nothing is listening now
        assert desktop.wait_until_ready(desktop.Launch("0.0.0.0", port, "x"), timeout=1.0) is False


class TestShutdownGate:
    """A LAN-reachable shutdown endpoint is a denial-of-service button."""

    def test_disabled_by_default(self, client):
        res = client.post("/api/shutdown")
        assert res.status_code == 403
        assert "disabled" in res.get_json()["error"]

    def test_enabled_only_when_the_wrapper_asks(self, client, monkeypatch):
        # Set the env var, not a module constant: the wrapper sets it after
        # app.py has already been imported, so import-time reads are wrong.
        monkeypatch.setenv("OSMORELAY_ALLOW_SHUTDOWN", "1")
        monkeypatch.setattr(relay, "_shutdown", lambda: None)
        assert client.post("/api/shutdown").status_code == 200

    def test_wrapper_enables_it_after_app_import(self, monkeypatch):
        """Regression: import-time reads made the Stop button inert."""
        assert relay.shutdown_allowed() is False
        os.environ["OSMORELAY_ALLOW_SHUTDOWN"] = "1"
        try:
            assert relay.shutdown_allowed() is True
        finally:
            os.environ.pop("OSMORELAY_ALLOW_SHUTDOWN", None)

    def test_still_requires_a_token_when_enabled(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_ALLOW_SHUTDOWN", "1")
        anon = relay.app.test_client()
        assert anon.post("/api/shutdown").status_code == 401

    def test_stop_button_absent_when_disabled(self, client):
        assert b'id="stop"' not in client.get("/classic").data
        assert b'"allow_shutdown": false' in client.get("/").data or not relay.WEB_INDEX.exists()

    def test_stop_button_present_when_enabled(self, client, monkeypatch):
        monkeypatch.setenv("OSMORELAY_ALLOW_SHUTDOWN", "1")
        assert b'id="stop"' in client.get("/classic").data
        assert b'"allow_shutdown": true' in client.get("/").data or not relay.WEB_INDEX.exists()


class TestServerDelegation:
    def test_wrapper_uses_the_same_serve_path_as_the_cli(self, monkeypatch):
        """The wrapper once ran its own hardcoded waitress call and silently
        dropped TLS. It must delegate so the two can never diverge again."""
        called = []
        monkeypatch.setattr(relay, "serve", lambda: called.append(1))
        launch = desktop.plan(0)
        thread = __import__("threading").Thread(
            target=desktop.start_server, args=(launch,), daemon=True
        )
        thread.start()
        thread.join(timeout=5)
        assert called == [1]

    def test_tls_reaches_the_wrapper_server(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_TLS", "1")
        assert relay.scheme() == "https"
        assert desktop.plan(0).pairing_url.startswith("https://")


class TestWindowlessFallback:
    def test_no_window_mode_reports_the_console_url(self, monkeypatch, capsys):
        monkeypatch.setenv("OSMORELAY_NO_WINDOW", "1")
        launched = {}

        # Readiness has its own tests; here we only care that run() delegates
        # to a server thread and then blocks on it.
        monkeypatch.setattr(desktop, "wait_until_ready", lambda launch, timeout=10.0: True)
        monkeypatch.setattr(desktop, "start_server", lambda launch: launched.setdefault("thread", launch))
        monkeypatch.setattr(
            desktop.threading.Thread,
            "join",
            lambda self, timeout=None: launched.setdefault("joined", True),
        )
        assert desktop.run(0) == 0
        assert "OsmoRelay console:" in capsys.readouterr().out
        assert launched["joined"] is True