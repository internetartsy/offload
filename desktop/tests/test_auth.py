"""Access-control tests.

Everything here proves a request *without* the session token is refused. The
whole point of the token is that it is the only thing standing between a
stranger on the coffee-shop Wi-Fi and someone's footage.
"""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    monkeypatch.setattr(relay, "TOKEN", "correct-horse-battery-staple")
    monkeypatch.setattr(relay, "DATA_DIR", tmp_path)
    monkeypatch.delenv("OSMORELAY_LIBRARY", raising=False)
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
    ("GET", "/api/camera/capabilities"),
    ("POST", "/api/camera/scan"),
    ("GET", "/api/camera/offload"),
    ("POST", "/api/camera/offload"),
    ("POST", "/api/camera/offload/cancel"),
    ("POST", "/api/camera/offload/select"),
    ("POST", "/api/camera/offload/file/stop"),
    ("POST", "/api/camera/offload/file/resume"),
    ("GET", "/api/settings"),
    ("POST", "/api/settings/destination"),
    ("POST", "/api/settings/sorting"),
    ("POST", "/api/settings/destination/choose"),
    ("POST", "/api/reveal"),
    ("POST", "/api/shutdown"),
    ("GET", "/api/beta/phone"),
    ("POST", "/api/beta/phone"),
    ("GET", "/api/beta/phone/qr.png"),
]

ALL_PAGES = [
    ("GET", "/"),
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


class TestAcceptedCredentials:
    @pytest.mark.parametrize("method,route", ALL_API_ROUTES)
    def test_bearer_header_is_accepted(self, auth, method, route):
        assert getattr(auth, method.lower())(route).status_code != 401

    def test_query_string_is_accepted(self, anon):
        res = anon.get("/api/settings?token=correct-horse-battery-staple")
        assert res.status_code == 200

    def test_custom_header_is_accepted(self, anon):
        anon.environ_base["HTTP_X_OSMO_TOKEN"] = "correct-horse-battery-staple"
        assert anon.get("/api/settings").status_code == 200

    def test_lowercase_bearer_is_accepted(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "bearer correct-horse-battery-staple"
        assert anon.get("/api/settings").status_code == 200

    def test_query_token_is_traded_for_a_cookie(self, anon):
        res = anon.get("/api/settings?token=correct-horse-battery-staple")
        assert relay.COOKIE in res.headers.get("Set-Cookie", "")

    def test_cookie_keeps_working_without_the_query_string(self, anon):
        anon.get("/api/settings?token=correct-horse-battery-staple")
        anon.environ_base.pop("HTTP_AUTHORIZATION", None)
        assert anon.get("/api/settings").status_code == 200

    def test_cookie_is_httponly(self, anon):
        header = anon.get("/api/settings?token=correct-horse-battery-staple").headers["Set-Cookie"]
        assert "HttpOnly" in header

    def test_no_cookie_leaks_without_a_query_token(self, anon):
        """A header-supplied token must not be reflected back as a cookie."""
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer correct-horse-battery-staple"
        assert "Set-Cookie" not in anon.get("/api/settings").headers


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
        assert anon.get(f"/api/settings?token={bad}").status_code == 401

    def test_prefix_of_the_token_does_not_pass(self, anon):
        assert anon.get("/api/settings?token=correct").status_code == 401

    def test_surrounding_whitespace_is_tolerated(self, anon):
        """Tokens get copy-pasted with stray spaces; that is not an attack."""
        res = anon.get("/api/settings?token=%20correct-horse-battery-staple%20")
        assert res.status_code == 200

    def test_empty_bearer_is_refused(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer "
        assert anon.get("/api/settings").status_code == 401

    def test_bogus_scheme_is_refused(self, anon):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Basic correct-horse-battery-staple"
        assert anon.get("/api/settings").status_code == 401

    def test_stale_cookie_does_not_resurrect_access(self, anon):
        anon.set_cookie(relay.COOKIE, "correct-horse-battery-stapl3")
        assert anon.get("/api/settings").status_code == 401

    def test_revoking_the_token_locks_everyone_out(self, anon, monkeypatch):
        anon.environ_base["HTTP_AUTHORIZATION"] = "Bearer correct-horse-battery-staple"
        assert anon.get("/api/settings").status_code == 200
        monkeypatch.setattr(relay, "TOKEN", "a-brand-new-token")
        assert anon.get("/api/settings").status_code == 401


class TestNoLeakage:
    def test_401_body_does_not_echo_the_expected_token(self, anon):
        assert "correct-horse-battery-staple" not in anon.get("/api/settings").get_data(as_text=True)

    def test_locked_page_does_not_leak_the_token(self, anon):
        assert b"correct-horse-battery-staple" not in anon.get("/").data
