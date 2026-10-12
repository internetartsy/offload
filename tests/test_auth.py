"""Access-control tests.

Everything here proves a request *without* the session token is refused. The
whole point of the token is that it is the only thing standing between a
stranger on the coffee-shop Wi-Fi and someone's footage.
"""

import io
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import ble_scan


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "IMPORTED", tmp_path / "imported")
    monkeypatch.setattr(relay, "PARTIALS", tmp_path / "inbox" / ".partials")
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(relay, "TOKEN", "correct-horse-battery-staple")
    monkeypatch.setattr(ble_scan, "scan", lambda duration=6: [])  # never touch real BLE
    monkeypatch.delenv("OSMORELAY_LIBRARY", raising=False)
    with relay._lock:
        relay._sessions.clear()
        relay._active_code = None
    yield tmp_path


@pytest.fixture
def anon():
    """A client with no credentials at all."""
    relay.app.config.update(TESTING=True)
    return relay.app.test_client()


@pytest.fixture
def auth(anon):
    """Same client, carrying the token."""
    anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer correct-horse-battery-staple"
    return anon


ALL_API_ROUTES = [
    ("GET", "/api/status"),
    ("POST", "/api/upload"),
    ("POST", "/api/upload/init"),
    ("GET", "/api/upload/abc123"),
    ("POST", "/api/upload/abc123/chunk"),
    ("POST", "/api/upload/abc123/finalize"),
    ("GET", "/api/files"),
    ("GET", "/api/files/abc123"),
    ("POST", "/api/files/abc123/import"),
    ("POST", "/api/scan"),
    ("GET", "/api/camera/capabilities"),
    ("POST", "/api/camera/scan"),
    ("GET", "/api/camera/offload"),
    ("POST", "/api/camera/offload"),
    ("POST", "/api/camera/offload/cancel"),
    ("GET", "/api/settings"),
    ("POST", "/api/settings/destination"),
    ("POST", "/api/settings/destination/choose"),
    ("POST", "/api/reveal"),
]

ALL_PAGES = [
    ("GET", "/"),
    ("GET", "/classic"),
    ("GET", "/send"),
    ("GET", "/qr.png"),
]


class TestApiIsClosed:
    @pytest.mark.parametrize("method,route", ALL_API_ROUTES)
    def test_api_rejects_anonymous_requests(self, anon, method, route):
        res = getattr(anon, method.lower())(route)
        assert res.status_code == 401
        assert res.get_json()["error"] == "missing or invalid token"

    @pytest.mark.parametrize("method,route", ALL_PAGES)
    def test_pages_reject_anonymous_requests(self, anon, method, route):
        assert getattr(anon, method.lower())(route).status_code == 401

    def test_console_says_how_to_pair(self, anon):
        assert b"pairing" in anon.get("/").data.lower()

    def test_qr_is_not_leaked_to_anonymous_callers(self, anon):
        res = anon.get("/qr.png")
        assert res.status_code == 401
        assert b"PNG" not in res.data[:8]


class TestAcceptedCredentials:
    @pytest.mark.parametrize("method,route", ALL_API_ROUTES)
    def test_bearer_header_is_accepted(self, auth, method, route):
        assert getattr(auth, method.lower())(route).status_code != 401

    def test_query_string_is_accepted(self, anon):
        res = anon.get("/api/status?token=correct-horse-battery-staple")
        assert res.status_code == 200

    def test_custom_header_is_accepted(self, anon):
        anon.environ_base["HTTP_X_OSMO_TOKEN"] = "correct-horse-battery-staple"
        assert anon.get("/api/status").status_code == 200

    def test_lowercase_bearer_is_accepted(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "bearer correct-horse-battery-staple"
        assert anon.get("/api/status").status_code == 200

    def test_query_token_is_traded_for_a_cookie(self, anon):
        res = anon.get("/api/status?token=correct-horse-battery-staple")
        assert relay.COOKIE in res.headers.get("Set-Cookie", "")

    def test_cookie_keeps_working_without_the_query_string(self, anon):
        anon.get("/api/status?token=correct-horse-battery-staple")
        anon.environ_base.pop("HTTP_AUTHORIZATION", None)
        assert anon.get("/api/status").status_code == 200

    def test_cookie_is_httponly(self, anon):
        header = anon.get("/api/status?token=correct-horse-battery-staple").headers["Set-Cookie"]
        assert "HttpOnly" in header

    def test_no_cookie_leaks_without_a_query_token(self, anon):
        """A header-supplied token must not be reflected back as a cookie."""
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer correct-horse-battery-staple"
        assert "Set-Cookie" not in anon.get("/api/status").headers


class TestRejectedCredentials:
    @pytest.mark.parametrize(
        "bad",
        [
            "",
            "wrong",
            "correct-horse-battery-stapl",
            "correct-horse-battery-stapleX",
            "correct-horse-battery-stapl3",
            "Correct-Horse-Battery-Staple",
        ],
    )
    def test_wrong_tokens_are_refused(self, anon, bad):
        assert anon.get(f"/api/status?token={bad}").status_code == 401

    def test_prefix_of_the_token_does_not_pass(self, anon):
        assert anon.get("/api/status?token=correct").status_code == 401

    def test_surrounding_whitespace_is_tolerated(self, anon):
        """Tokens get copy-pasted with stray spaces; that is not an attack."""
        res = anon.get("/api/status?token=%20correct-horse-battery-staple%20")
        assert res.status_code == 200

    def test_empty_bearer_is_refused(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer "
        assert anon.get("/api/status").status_code == 401

    def test_bogus_scheme_is_refused(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Basic correct-horse-battery-staple"
        assert anon.get("/api/status").status_code == 401

    def test_stale_cookie_does_not_resurrect_access(self, anon):
        anon.set_cookie(relay.COOKIE, "correct-horse-battery-stapl3")
        assert anon.get("/api/status").status_code == 401

    def test_revoking_the_token_locks_everyone_out(self, anon, monkeypatch):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer correct-horse-battery-staple"
        assert anon.get("/api/status").status_code == 200
        monkeypatch.setattr(relay, "TOKEN", "a-brand-new-token")
        assert anon.get("/api/status").status_code == 401


class TestNoLeakage:
    def test_401_body_does_not_echo_the_expected_token(self, anon):
        assert "correct-horse-battery-staple" not in anon.get("/api/status").get_data(as_text=True)

    def test_locked_page_does_not_leak_the_token(self, anon):
        assert b"correct-horse-battery-staple" not in anon.get("/").data

    def test_pairing_url_carries_the_token(self):
        assert relay.TOKEN in relay.send_url()
        assert relay.send_url().startswith("http://")

    def test_dashboard_hides_the_token_from_the_plain_url(self, auth):
        """The bare LAN address should not be enough to get in."""
        assert relay.TOKEN not in relay.base_url()


class TestUploadStillWorksWhenAuthenticated:
    def test_upload_round_trip(self, auth):
        res = auth.post(
            "/api/upload",
            data={"file": (io.BytesIO(b"payload"), "clip.mp4")},
            content_type="multipart/form-data",
        )
        assert res.status_code == 201
        record = res.get_json()
        assert auth.get(f"/api/files/{record['id']}").data == b"payload"

    def test_anonymous_caller_cannot_upload(self, anon):
        res = anon.post(
            "/api/upload",
            data={"file": (io.BytesIO(b"payload"), "clip.mp4")},
            content_type="multipart/form-data",
        )
        assert res.status_code == 401

    def test_anonymous_caller_cannot_open_a_chunked_upload(self, anon):
        assert anon.post("/api/upload/init", json={"name": "a.mp4", "size": 1}).status_code == 401