//! A one-line description of this computer's network adapter, for the
//! connection log. When a copy is slow or the camera can't be reached, the
//! first question is which adapter carried it and how fast it says it is.
//!
//! Read with netdev, the same on every platform. MAC addresses are never
//! logged: the line goes into support files the person may send on.

use std::net::Ipv4Addr;

/// What the log line is built from; kept apart so it can be tested without a
/// real adapter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Adapter {
    pub name: String,
    pub kind: String,
    pub address: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    /// Link speed in bits a second, where the system reports one.
    pub speed: Option<u64>,
}

impl Adapter {
    /// "en0 (Wireless80211), 192.168.2.10 via 192.168.2.1, link 433 Mbit/s"
    pub fn describe(&self) -> String {
        let mut s = format!("{} ({})", self.name, self.kind);
        match (self.address, self.gateway) {
            (Some(a), Some(g)) => s.push_str(&format!(", {a} via {g}")),
            (Some(a), None) => s.push_str(&format!(", {a}, no gateway")),
            (None, _) => s.push_str(", no IPv4 address"),
        }
        if let Some(bits) = self.speed.filter(|b| *b > 0) {
            s.push_str(&format!(", link {} Mbit/s", bits / 1_000_000));
        }
        s
    }
}

/// The adapter the system sends traffic out of right now, if any.
pub fn default_adapter() -> Option<Adapter> {
    let i = netdev::get_default_interface().ok()?;
    Some(Adapter {
        name: i.friendly_name.clone().unwrap_or_else(|| i.name.clone()),
        kind: i.if_type.name(),
        address: i.ipv4.first().map(|n| n.addr()),
        gateway: i.gateway.as_ref().and_then(|g| g.ipv4.first().copied()),
        speed: i.transmit_speed.or(i.receive_speed),
    })
}

/// The log line, or a plain note when no adapter is up.
pub fn describe() -> String {
    default_adapter().map_or_else(|| "no network adapter is up".to_string(), |a| a.describe())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_adapter_its_address_and_speed() {
        let a = Adapter {
            name: "en0".into(),
            kind: "Wireless80211".into(),
            address: Some(Ipv4Addr::new(192, 168, 2, 10)),
            gateway: Some(Ipv4Addr::new(192, 168, 2, 1)),
            speed: Some(433_000_000),
        };
        assert_eq!(a.describe(), "en0 (Wireless80211), 192.168.2.10 via 192.168.2.1, link 433 Mbit/s");
        let bare = Adapter { name: "eth0".into(), kind: "Ethernet".into(), ..Default::default() };
        assert_eq!(bare.describe(), "eth0 (Ethernet), no IPv4 address");
        let no_gw = Adapter { address: Some(Ipv4Addr::LOCALHOST), speed: Some(0), ..bare };
        assert_eq!(no_gw.describe(), "eth0 (Ethernet), 127.0.0.1, no gateway");
    }

    #[test]
    fn reading_the_real_adapter_never_panics() {
        assert!(!describe().is_empty());
    }
}
