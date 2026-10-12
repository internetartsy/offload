"""LAN encryption tests.

The threat model: someone on the same network watching traffic. The defense:
TLS with a self-signed certificate verified once, out of band, by comparing
fingerprints — SSH-style trust on first use.

What these tests do *not* cover is the human actually comparing the
fingerprints. No test can. The code's job is to make the fingerprint stable
and visible; the rest is documentation.
"""

import re
import ssl
import sys
import threading
import urllib.request
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import tls as tls_mod


@pytest.fixture
def datadir(tmp_path):
    return tmp_path / "data"


class TestFingerprint:
    def test_format_is_colon_separated_uppercase_hex(self, datadir):
        cert, _ = tls_mod.generate(datadir, ["127.0.0.1"])
        fp = tls_mod.fingerprint(cert)
        assert re.fullmatch(r"([0-9A-F]{2}:){31}[0-9A-F]{2}", fp), fp

    def test_stable_across_reads(self, datadir):
        cert, _ = tls_mod.generate(datadir, ["127.0.0.1"])
        assert tls_mod.fingerprint(cert) == tls_mod.fingerprint(cert)

    def test_changes_with_the_key(self, datadir):
        first, _ = tls_mod.generate(datadir, ["127.0.0.1"])
        fp1 = tls_mod.fingerprint(first)
        tls_mod.generate(datadir, ["127.0.0.1"])
        assert tls_mod.fingerprint(first) != fp1


class TestCoverage:
    def test_covers_localhost_and_loopback(self, datadir):
        cert, _ = tls_mod.generate(datadir, ["192.168.1.5"])
        sans = tls_mod.sans_of(cert)
        assert "localhost" in sans
        assert "127.0.0.1" in sans
        assert "::1" in sans
        assert "192.168.1.5" in sans

    def test_missing_cert_needs_renewal(self, datadir):
        cert, _ = tls_mod.cert_paths(datadir)
        assert tls_mod.needs_renewal(cert, ["127.0.0.1"]) is True

    def test_covered_addresses_do_not_trigger_renewal(self, datadir):
        cert, _ = tls_mod.generate(datadir, ["127.0.0.1", "192.168.1.5"])
        assert tls_mod.needs_renewal(cert, ["127.0.0.1", "192.168.1.5"]) is False

    def test_new_address_triggers_renewal(self, datadir):
        cert, _ = tls_mod.generate(datadir, ["127.0.0.1"])
        assert tls_mod.needs_renewal(cert, ["127.0.0.1", "192.168.1.99"]) is True

    def test_corrupt_cert_triggers_renewal(self, datadir):
        cert, key = tls_mod.cert_paths(datadir)
        cert.parent.mkdir(parents=True, exist_ok=True)
        cert.write_text("not a certificate")
        assert tls_mod.needs_renewal(cert, ["127.0.0.1"]) is True

    def test_link_local_addresses_do_not_force_renewal(self, datadir):
        """fe80:: addresses come and go; churning the cert over them would
        train users to ignore fingerprint changes."""
        cert, _ = tls_mod.generate(datadir, ["127.0.0.1"])
        assert tls_mod.needs_renewal(cert, ["127.0.0.1", "fe80::1"]) is False


class TestEnsure:
    def test_first_run_generates(self, datadir):
        (cert, key), renewed = tls_mod.ensure(datadir)
        assert renewed is True
        assert cert.exists() and key.exists()

    def test_second_run_reuses(self, datadir):
        (cert, _), _ = tls_mod.ensure(datadir)
        fp = tls_mod.fingerprint(cert)
        (cert2, _), renewed = tls_mod.ensure(datadir)
        assert renewed is False
        assert tls_mod.fingerprint(cert2) == fp

    def test_key_is_owner_read_only(self, datadir):
        _, key = tls_mod.ensure(datadir)[0]
        import os
        import stat

        assert stat.S_IMODE(os.stat(key).st_mode) == 0o600

    def test_cert_lasts_825_days(self, datadir):
        from cryptography import x509

        (cert, _), _ = tls_mod.ensure(datadir)
        parsed = x509.load_pem_x509_certificate(cert.read_bytes())
        # Valid from yesterday (clock-skew tolerance) for CERT_DAYS forward.
        from datetime import datetime, timezone

        remaining = parsed.not_valid_after_utc - datetime.now(timezone.utc)
        assert tls_mod.CERT_DAYS - 1 <= remaining.days <= tls_mod.CERT_DAYS


class TestLocalIps:
    def test_always_includes_loopback(self):
        ips = tls_mod.local_ips()
        assert "127.0.0.1" in ips and "::1" in ips

    def test_returns_strings(self):
        assert all(isinstance(ip, str) for ip in tls_mod.local_ips())


class TestScheme:
    def test_http_by_default(self, monkeypatch):
        monkeypatch.delenv("OSMORELAY_TLS", raising=False)
        assert relay.scheme() == "http"
        assert relay.base_url().startswith("http://")

    def test_https_when_enabled(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_TLS", "1")
        assert relay.scheme() == "https"
        assert relay.base_url().startswith("https://")
        assert relay.send_url().startswith("https://")


class TestHttpsServing:
    """The one that matters: bytes actually move over a verified TLS channel."""

    @pytest.fixture
    def https_server(self, tmp_path, monkeypatch):
        monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
        monkeypatch.setattr(relay, "DATA_DIR", tmp_path / "data")
        monkeypatch.setattr(relay, "TOKEN", "tls-test-token")
        relay.INBOX.mkdir(parents=True, exist_ok=True)
        relay.app.config.update(TESTING=True)

        cert, key = tls_mod.generate(tmp_path / "data", ["127.0.0.1"])

        from cheroot import wsgi
        from cheroot.ssl.builtin import BuiltinSSLAdapter

        # Grab a real free port first: cheroot does not report back the
        # ephemeral port when bound to 0, and guessing it is not testing.
        probe = __import__("socket").socket()
        probe.bind(("127.0.0.1", 0))
        free = probe.getsockname()[1]
        probe.close()

        server = wsgi.Server(("127.0.0.1", free), relay.app, numthreads=4)
        server.ssl_adapter = BuiltinSSLAdapter(str(cert), str(key))
        server.timeout = 10
        thread = threading.Thread(target=server.start, daemon=True)
        thread.start()

        import socket
        import time

        for _ in range(100):
            try:
                with socket.create_connection(("127.0.0.1", free), timeout=0.2):
                    break
            except OSError:
                time.sleep(0.05)
        yield free, tls_mod.fingerprint(cert)
        server.stop()

    def test_serves_over_tls(self, https_server):
        port, _ = https_server
        ctx = ssl._create_unverified_context()
        with urllib.request.urlopen(f"https://127.0.0.1:{port}/api/status?token=tls-test-token",
                                    context=ctx) as res:
            assert res.status == 200

    def test_presented_cert_matches_the_stored_fingerprint(self, https_server):
        port, expected = https_server
        der = ssl.get_server_certificate(("127.0.0.1", port))
        import base64

        pem_body = "".join(der.splitlines()[1:-1])
        raw = base64.b64decode(pem_body)
        import hashlib

        actual = ":".join(f"{b:02X}" for b in hashlib.sha256(raw).digest())
        assert actual == expected

    import pytest

    @pytest.mark.filterwarnings(
        # Deliberately breaking a TLS handshake mid-flight makes cheroot's
        # connection teardown race with garbage collection. Expected noise.
        "ignore:Exception ignored while calling deallocator:pytest.PytestUnraisableExceptionWarning"
    )
    def test_plaintext_is_refused_on_the_tls_port(self, https_server):
        import socket

        port, _ = https_server
        s = socket.create_connection(("127.0.0.1", port), timeout=5)
        try:
            s.sendall(b"GET /api/status HTTP/1.0\r\n\r\n")
            try:
                data = s.recv(64)
            except ConnectionResetError:
                data = b""
            # Either a clean EOF or a reset: both mean the plaintext was refused
            # and nothing was served.
            assert data == b""
        finally:
            s.close()

    def test_fingerprint_endpoint_reports(self, https_server, monkeypatch, tmp_path):
        port, expected = https_server
        monkeypatch.setattr(relay, "DATA_DIR", tmp_path / "data")
        monkeypatch.setenv("OSMORELAY_TLS", "1")
        ctx = ssl._create_unverified_context()
        req = urllib.request.Request(
            f"https://127.0.0.1:{port}/api/fingerprint?token=tls-test-token"
        )
        with urllib.request.urlopen(req, context=ctx) as res:
            body = __import__("json").load(res)
        assert body["tls"] is True
        assert body["fingerprint"] == expected

    def test_fingerprint_endpoint_reports_tls_off(self, tmp_path, monkeypatch):
        monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
        relay.INBOX.mkdir(parents=True, exist_ok=True)
        monkeypatch.setattr(relay, "TOKEN", "t")
        monkeypatch.delenv("OSMORELAY_TLS", raising=False)
        relay.app.config.update(TESTING=True)
        client = relay.app.test_client()
        client.environ_base["HTTP_AUTHORIZATION"] = "Bearer t"
        assert client.get("/api/fingerprint").get_json() == {"tls": False, "fingerprint": None}