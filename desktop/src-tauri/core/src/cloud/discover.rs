//! Find WebDAV servers and SMB shares on the local network, so adding a NAS
//! or Nextcloud box as a cloud destination can start from a list rather than
//! a typed address.
//!
//! Only asks the network (mDNS/Bonjour, the same lookup Finder and Files use)
//! and only lists what answers. Nothing is connected to, signed in to or
//! saved here: the person still picks one and fills in the destination form.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use serde::Serialize;

/// The service types asked for, and the kind each one is.
const SERVICES: [(&str, Kind); 3] = [
    ("_webdav._tcp.local.", Kind::Webdav),
    ("_webdavs._tcp.local.", Kind::Webdavs),
    ("_smb._tcp.local.", Kind::Smb),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Webdav,
    Webdavs,
    Smb,
}

/// One server that answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub name: String,
    pub kind: Kind,
    pub host: String,
    pub port: u16,
    /// A starting address for the destination form.
    pub url: String,
}

/// Build the entry for one answer. `path` is the WebDAV TXT record's `path`,
/// where the server gives one.
pub fn found(kind: Kind, name: &str, host: &str, ipv4: Option<Ipv4Addr>, port: u16, path: Option<&str>) -> Found {
    let host = host.trim_end_matches('.').to_string();
    let at = ipv4.map_or_else(|| host.clone(), |a| a.to_string());
    let path = path.map(str::trim).filter(|p| !p.is_empty()).unwrap_or("/");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    let url = match kind {
        Kind::Webdav => format!("http://{at}:{port}{path}"),
        Kind::Webdavs => format!("https://{at}:{port}{path}"),
        Kind::Smb => format!("smb://{at}/"),
    };
    Found { name: name.to_string(), kind, host, port, url }
}

/// Ask the network for `wait`, then list what answered, sorted by name.
pub fn find(wait: Duration) -> Result<Vec<Found>, String> {
    let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| format!("network search couldn't start: {e}"))?;
    let mut inboxes = Vec::new();
    for (ty, kind) in SERVICES {
        if let Ok(rx) = daemon.browse(ty) {
            inboxes.push((kind, rx));
        }
    }
    let deadline = Instant::now() + wait;
    let mut seen = BTreeMap::new();
    while Instant::now() < deadline {
        let mut got = false;
        for (kind, rx) in &inboxes {
            while let Ok(ev) = rx.try_recv() {
                got = true;
                if let mdns_sd::ServiceEvent::ServiceResolved(s) = ev {
                    let ipv4 = s.get_addresses_v4().into_iter().min();
                    let name = mdns_sd::instance_name_unescaped(s.get_fullname());
                    let f = found(*kind, &name, s.get_hostname(), ipv4, s.get_port(), s.get_property_val_str("path"));
                    seen.insert((f.name.clone(), f.kind), f);
                }
            }
        }
        if !got {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = daemon.shutdown();
    Ok(seen.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_become_starting_addresses() {
        let ip = Some(Ipv4Addr::new(192, 168, 1, 20));
        let dav = found(Kind::Webdav, "Home NAS", "nas.local.", ip, 5005, Some("remote.php/dav"));
        assert_eq!(dav.url, "http://192.168.1.20:5005/remote.php/dav");
        assert_eq!(dav.host, "nas.local");
        let davs = found(Kind::Webdavs, "Cloud", "box.local.", None, 443, None);
        assert_eq!(davs.url, "https://box.local:443/");
        let smb = found(Kind::Smb, "Footage", "nas.local.", ip, 445, None);
        assert_eq!(smb.url, "smb://192.168.1.20/");
    }
}
