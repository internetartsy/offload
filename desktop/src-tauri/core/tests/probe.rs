//! The Wi-Fi camera probe end to end, against three stand-in cameras on
//! localhost (one per interface it knows), plus one that speaks none of them.
//! Checks that each is recognised, its files listed, resume detected, every
//! answer saved, and that nothing but reading requests was sent.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use offload_core::camera::probe::{probe, Dialect, Options};

/// A tiny camera file server: fixed answers by path (query included),
/// optional Range support, and a record of every request line it was sent.
struct Stand {
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
}

fn stand(routes: Vec<(&'static str, &'static str)>, ranges: bool) -> Stand {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let routes: HashMap<&str, &str> = routes.into_iter().collect();
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.is_empty() {
                continue; // a bare connect from the port check
            }
            let mut range = false;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                    break;
                }
                range |= h.to_ascii_lowercase().starts_with("range:");
            }
            log.lock().unwrap().push(line.trim().to_string());
            let path = line.split_whitespace().nth(1).unwrap_or("");
            let mut out = stream;
            let reply = match routes.get(path) {
                Some(body) if range && ranges => format!("HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/{}\r\n\r\n{}", body.len(), &body[..1]),
                Some(body) => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string(),
            };
            let _ = out.write_all(reply.as_bytes());
        }
    });
    Stand { port, seen }
}

fn opts(http: u16, ccapi: u16) -> Options {
    Options { http_port: http, ccapi_port: ccapi, scan_ports: vec![http, ccapi], timeout: Duration::from_millis(500) }
}

/// A port nothing listens on.
fn closed_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-probe-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn hosts() -> Vec<String> {
    vec!["127.0.0.1".into()]
}

#[test]
fn a_novatek_camera_is_recognised_and_its_files_listed() {
    let cam = stand(
        vec![
            ("/", "<html>camera</html>"),
            ("/?custom=1&cmd=3012", "<?xml version=\"1.0\"?><Function><Cmd>3012</Cmd><Status>0</Status><String>SJ4000WIFI_V1.0</String></Function>"),
            ("/?custom=1&cmd=3015", "<?xml version=\"1.0\"?><LIST><ALLFile><File><NAME>2026_1124_101500_001.MP4</NAME><FPATH>A:\\CARDV\\MOVIE\\2026_1124_101500_001.MP4</FPATH><SIZE>1024</SIZE></File></ALLFile></LIST>"),
            ("/CARDV/MOVIE/2026_1124_101500_001.MP4", "0123456789"),
        ],
        true,
    );
    let report = probe(&hosts(), &opts(cam.port, closed_port()), &|_| {});
    assert_eq!(report.findings.len(), 1, "{}", report.summary());
    let f = &report.findings[0];
    assert_eq!(f.dialect, Dialect::Novatek);
    assert_eq!(f.files, vec!["/CARDV/MOVIE/2026_1124_101500_001.MP4"]);
    assert_eq!(f.resumes, Some(true));
    assert!(report.summary().contains("resumable downloads: yes"));
}

#[test]
fn a_config_cgi_camera_lists_video_and_photo_and_says_when_it_cannot_resume() {
    let cam = stand(
        vec![
            ("/cgi-bin/Config.cgi?action=dir&property=Video&format=all&count=20&from=0", "<?xml version=\"1.0\"?><DCIM><file><name>/SD/Video/MOV_0001.MP4</name><size>2048</size></file></DCIM>"),
            ("/cgi-bin/Config.cgi?action=dir&property=Photo&format=all&count=20&from=0", "<?xml version=\"1.0\"?><DCIM><file><name>/SD/Photo/IMG_0002.JPG</name><size>512</size></file></DCIM>"),
            ("/SD/Video/MOV_0001.MP4", "abcdefgh"),
        ],
        false, // ignores Range, as some do
    );
    let report = probe(&hosts(), &opts(cam.port, closed_port()), &|_| {});
    let f = report.findings.iter().find(|f| f.dialect == Dialect::ConfigCgi).expect("Config.cgi found");
    assert_eq!(f.files, vec!["/SD/Video/MOV_0001.MP4", "/SD/Photo/IMG_0002.JPG"]);
    assert_eq!(f.resumes, Some(false));
    assert!(report.findings.iter().all(|f| f.dialect == Dialect::ConfigCgi), "nothing else claimed it");
}

#[test]
fn a_canon_ccapi_camera_is_walked_down_to_its_files() {
    let cam = stand(
        vec![
            ("/ccapi", r#"{"ver100":[{"path":"/ccapi/ver100/deviceinformation","get":true},{"path":"/ccapi/ver100/contents","get":true}]}"#),
            ("/ccapi/ver100/deviceinformation", r#"{"manufacturer":"Canon Inc.","productname":"PowerShot V10"}"#),
            ("/ccapi/ver100/contents", r#"{"path":["/ccapi/ver100/contents/sd"]}"#),
            ("/ccapi/ver100/contents/sd", r#"{"path":["/ccapi/ver100/contents/sd/100CANON"]}"#),
            ("/ccapi/ver100/contents/sd/100CANON", r#"{"path":["/ccapi/ver100/contents/sd/100CANON/MVI_0001.MP4","/ccapi/ver100/contents/sd/100CANON/IMG_0002.JPG"]}"#),
            ("/ccapi/ver100/contents/sd/100CANON/MVI_0001.MP4", "movie-bytes"),
        ],
        true,
    );
    let report = probe(&hosts(), &opts(closed_port(), cam.port), &|_| {});
    let f = report.findings.iter().find(|f| f.dialect == Dialect::Ccapi).expect("CCAPI found");
    assert_eq!(f.files.len(), 2);
    assert_eq!(f.files[0], "/ccapi/ver100/contents/sd/100CANON/MVI_0001.MP4");
    assert_eq!(f.resumes, Some(true));
    assert!(report.attempts.iter().any(|a| a.label == "ccapi-deviceinformation" && a.reply.as_ref().is_ok_and(|r| r.text().contains("PowerShot V10"))));
}

#[test]
fn an_unknown_camera_still_gets_every_answer_saved_and_only_gets_reads() {
    let cam = stand(vec![("/", "<html>Some other camera</html>")], false);
    let report = probe(&hosts(), &opts(cam.port, closed_port()), &|_| {});
    assert!(report.findings.is_empty());
    assert!(report.summary().contains("No known file-server interface answered"));

    let dir = temp("unknown");
    report.save(&dir, "mystery").unwrap();
    let summary = std::fs::read_to_string(dir.join("summary.txt")).unwrap();
    assert!(summary.starts_with("Wi-Fi camera probe: mystery"));
    let mut index = String::new();
    std::fs::File::open(dir.join("01-index.body")).unwrap().read_to_string(&mut index).unwrap();
    assert_eq!(index, "<html>Some other camera</html>");
    assert!(report.save(&dir, "mystery").is_err(), "a second probe never overwrites the first");
    std::fs::remove_dir_all(&dir).unwrap();

    // Only reading requests: every one a GET, and none of the commands that
    // would change a Novatek camera (record, delete, settings).
    let seen = cam.seen.lock().unwrap();
    assert!(!seen.is_empty());
    for line in seen.iter() {
        assert!(line.starts_with("GET "), "{line}");
        for cmd in ["cmd=2001", "cmd=4003", "cmd=4004", "cmd=3005", "action=set", "action=del"] {
            assert!(!line.contains(cmd), "{line}");
        }
    }
}

#[test]
fn nothing_answering_says_so() {
    let report = probe(&hosts(), &opts(closed_port(), closed_port()), &|_| {});
    assert!(report.open_ports.is_empty());
    assert!(report.summary().contains("Is this computer on the camera's Wi-Fi?"));
}
