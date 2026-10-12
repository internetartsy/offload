"""Which camera is advertising, and how to talk to it.

DJI advertises under company id ``0x08AA`` (also ``0xF7AA``, ``0xE5C0``). The
model sits in the manufacturer payload in one of two formats: the classic
``u16`` at bytes 0–1, or — flagged by bit 2 of byte 5 — a 16-bit product type
at bytes 10–11 (the Osmo Pocket 4 Pro uses this one). Offsets are relative to
the payload with the company id already stripped, which is how bleak hands it
over. Ported from Osmosis ``BleAdvert.kt`` / ``CameraModel.kt`` (MIT).
"""

from __future__ import annotations

from dataclasses import dataclass, replace

DJI_COMPANY_IDS = {0x08AA, 0xF7AA, 0xE5C0}


@dataclass(frozen=True)
class CameraModel:
    name: str
    model_id: int | None = None
    datalink_port: int = 9004
    tcp_poke: bool = True
    verified: bool = False  # offload confirmed on real hardware by the Osmosis project
    single_sd: bool = False
    pairing_token: str = "osmo"
    brand: str = "dji"  # which driver talks to it: "dji" or "gopro"

    def alternate(self) -> "CameraModel":
        """The other datalink profile, for a body whose port is not known."""
        if self.datalink_port == 9004:
            return replace(self, datalink_port=10004, tcp_poke=False, verified=False)
        return replace(self, datalink_port=9004, tcp_poke=True, verified=False)


MODELS: dict[int, CameraModel] = {
    0x0010: CameraModel("Osmo Action 2", 0x0010),
    0x0012: CameraModel("Osmo Action 3", 0x0012),
    0x0014: CameraModel("Osmo Action 4", 0x0014, verified=True),
    0x0015: CameraModel("Osmo Action 5 Pro", 0x0015, verified=True),
    0x0018: CameraModel("Osmo Action 6", 0x0018, verified=True),
    0x0019: CameraModel("Osmo Nano", 0x0019, verified=True),
    0x0020: CameraModel("Osmo Pocket 3", 0x0020, verified=True, single_sd=True),
    0x0021: CameraModel("Osmo Pocket 4", 0x0021, verified=True),
    0x0022: CameraModel("Osmo Pocket 4 Pro", 0x0022, verified=True),
}

# The Osmo 360 pairs and hands over credentials, but its access point never
# comes up for a third-party client, so it is listed as unsupported.
UNSUPPORTED = {0x0017: "Osmo 360"}

PRODUCT_TYPE_TO_MODEL = {
    40: 0x0006, 143: 0x0010, 231: 0x0012, 203: 0x0014, 235: 0x0015, 224: 0x0017,
    223: 0x0018, 222: 0x0019, 145: 0x0020, 219: 0x0021, 218: 0x0022,
}

_NAME_HINTS = (
    ("pocket4p", 0x0022), ("pocket4", 0x0021), ("pocket3", 0x0020), ("nano", 0x0019),
    ("action6", 0x0018), ("action5", 0x0015), ("action4", 0x0014),
    ("action3", 0x0012), ("action2", 0x0010), ("osmo360", 0x0017),
)


def model_id_from_payload(payload: bytes) -> int | None:
    """Decode the manufacturer payload (company id stripped) to a classic model id."""
    product = None
    if len(payload) >= 12 and payload[5] & 0x04:
        product = payload[10] | (payload[11] << 8)
        mapped = PRODUCT_TYPE_TO_MODEL.get(product)
        if mapped is not None:
            return mapped
    if len(payload) >= 2:
        classic = payload[0] | (payload[1] << 8)
        if classic:
            return classic
    return None


def resolve(model_id: int | None, name: str | None) -> CameraModel | None:
    """The model for an advert, or None when it is not a supported DJI camera."""
    if model_id in MODELS:
        model = MODELS[model_id]
    else:
        compact = (name or "").lower().replace(" ", "")
        model = next((MODELS[mid] for hint, mid in _NAME_HINTS if hint in compact and mid in MODELS), None)
    if model is None:
        return None
    # Xtra bodies are rebadged DJI cameras on a different datalink port.
    if name and "xtra" in name.lower():
        model = replace(model, name=f"Xtra ({model.name})", datalink_port=10004, tcp_poke=False,
                        verified=model.model_id == 0x0015)
    return model


@dataclass
class Advert:
    """One camera seen in a Bluetooth scan."""

    address: str  # a CoreBluetooth UUID on macOS, a MAC elsewhere
    name: str
    rssi: int | None
    model: CameraModel | None
    unsupported: str | None = None

    def to_dict(self) -> dict:
        return {
            "id": self.address,
            "name": self.name,
            "rssi": self.rssi,
            "model": self.model.name if self.model else self.unsupported,
            "supported": self.model is not None,
            "verified": bool(self.model and self.model.verified),
            "brand": self.model.brand if self.model else None,
        }


def all_models() -> list[CameraModel]:
    """Every camera any driver supports, DJI first."""
    from .gopro import GOPRO_MODELS

    return [*MODELS.values(), *GOPRO_MODELS]


def find_model(name: str) -> CameraModel | None:
    """A supported model by its display name (what the UI sends back on Connect)."""
    return next((m for m in all_models() if m.name == name), None)


def classify(address: str, name: str | None, rssi: int | None,
             manufacturer_data: dict[int, bytes], service_uuids=()) -> Advert | None:
    """Turn a raw advertisement into an Advert, or None if no driver claims it."""
    from . import gopro

    advert = classify_dji(address, name, rssi, manufacturer_data)
    if advert is None:
        advert = gopro.classify(address, name, rssi, manufacturer_data, service_uuids)
    return advert


def classify_dji(address: str, name: str | None, rssi: int | None,
                 manufacturer_data: dict[int, bytes]) -> Advert | None:
    """A DJI advertisement as an Advert, or None if it is not a DJI camera."""
    dji_payload = next((bytes(v) for k, v in manufacturer_data.items() if k in DJI_COMPANY_IDS), None)
    looks_dji = dji_payload is not None or any(
        hint in (name or "").lower() for hint in ("osmo", "xtra"))
    if not looks_dji:
        return None
    model_id = model_id_from_payload(dji_payload) if dji_payload else None
    if model_id in UNSUPPORTED:
        return Advert(address, name or UNSUPPORTED[model_id], rssi, None, UNSUPPORTED[model_id])
    model = resolve(model_id, name)
    label = name or (model.name if model else "DJI device")
    return Advert(address, label, rssi, model, None if model else "Unknown DJI device")
