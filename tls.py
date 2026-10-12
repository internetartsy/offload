"""LAN encryption with trust-on-first-use.

There is no certificate authority on a home network and never will be, so the
server mints its own certificate on first run and keeps it stable afterwards.
The phone verifies it the way SSH verifies host keys: read the fingerprint
off the desktop window, compare it once with what the browser shows, accept.

Regenerating the certificate on every start would train users to click through
warnings blindly, which is worse than HTTP. So the cert lives in the data
directory next to the inbox, and is only replaced when the network addresses
it covers have actually changed (DHCP gave you a new IP).
"""

from __future__ import annotations

import ipaddress
import socket
from datetime import datetime, timedelta, timezone
from pathlib import Path

CERT_DAYS = 825  # longest browsers accept for a manually trusted certificate


def tls_dir(data_dir: Path) -> Path:
    return data_dir / "tls"


def cert_paths(data_dir: Path) -> tuple[Path, Path]:
    d = tls_dir(data_dir)
    return d / "cert.pem", d / "key.pem"


def local_ips() -> list[str]:
    """Every address this machine might be reached on, including loopback."""
    ips = {"127.0.0.1", "::1"}
    try:
        for family, _, _, _, sockaddr in socket.getaddrinfo(socket.gethostname(), None):
            if family == socket.AF_INET:
                ips.add(sockaddr[0])
            elif family == socket.AF_INET6:
                ips.add(sockaddr[0].split("%")[0])
    except OSError:
        pass
    # The outbound-route trick catches the primary LAN address even when the
    # hostname resolves to something useless.
    probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        probe.connect(("8.8.8.8", 80))
        ips.add(probe.getsockname()[0])
    except OSError:
        pass
    finally:
        probe.close()
    return sorted(ips)


def fingerprint(cert_path: Path) -> str:
    """SHA-256 fingerprint of a PEM certificate, AA:BB:CC style."""
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes

    cert = x509.load_pem_x509_certificate(cert_path.read_bytes())
    digest = cert.fingerprint(hashes.SHA256())
    return ":".join(f"{b:02X}" for b in digest)


def sans_of(cert_path: Path) -> set[str]:
    from cryptography import x509

    cert = x509.load_pem_x509_certificate(cert_path.read_bytes())
    try:
        ext = cert.extensions.get_extension_for_class(x509.SubjectAlternativeName)
    except x509.ExtensionNotFound:
        return set()
    out = set()
    for name in ext.value:
        if isinstance(name, x509.DNSName):
            out.add(name.value)
        elif isinstance(name, x509.IPAddress):
            out.add(str(name.value))
    return out


def needs_renewal(cert_path: Path, ips: list[str]) -> bool:
    """True when the certificate does not cover the current addresses."""
    if not cert_path.exists():
        return True
    try:
        covered = sans_of(cert_path)
    except Exception:
        return True
    return any(ip not in covered for ip in ips if not ip.startswith("fe80"))


def generate(data_dir: Path, ips: list[str]) -> tuple[Path, Path]:
    """Mint a self-signed ECDSA certificate covering ips plus localhost."""
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.x509.oid import NameOID

    key = ec.generate_private_key(ec.SECP256R1())
    subject = issuer = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "OsmoRelay")])

    # Loopback is always covered: the console lives at https://localhost and
    # must verify no matter which LAN addresses were passed in.
    sans: list = [x509.DNSName("localhost")]
    for ip in sorted(set(ips) | {"127.0.0.1", "::1"}):
        try:
            sans.append(x509.IPAddress(ipaddress.ip_address(ip.split("%")[0])))
        except ValueError:
            continue

    now = datetime.now(timezone.utc)
    cert = (
        x509.CertificateBuilder()
        .subject_name(subject)
        .issuer_name(issuer)
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - timedelta(days=1))  # tolerate skewed clocks
        .not_valid_after(now + timedelta(days=CERT_DAYS))
        .add_extension(x509.SubjectAlternativeName(sans), critical=False)
        .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
        .sign(key, hashes.SHA256())
    )

    cert_file, key_file = cert_paths(data_dir)
    cert_file.parent.mkdir(parents=True, exist_ok=True)
    key_file.write_bytes(
        key.private_bytes(
            serialization.Encoding.PEM,
            serialization.PrivateFormat.TraditionalOpenSSL,
            serialization.NoEncryption(),
        )
    )
    key_file.chmod(0o600)
    cert_file.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    return cert_file, key_file


def ensure(data_dir: Path) -> tuple[tuple[Path, Path], bool]:
    """Return ((cert, key), renewed). Renews only when coverage went stale."""
    ips = local_ips()
    cert_file, _ = cert_paths(data_dir)
    if needs_renewal(cert_file, ips):
        return generate(data_dir, ips), True
    key_file = cert_paths(data_dir)[1]
    return (cert_file, key_file), False