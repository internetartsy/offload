//! Just enough HTTP/1.1 for a camera's file server: GET (with Range, to
//! resume) and HEAD, one request per connection, bodies sized by
//! Content-Length or read to the end. Camera servers speak nothing fancier,
//! and a hand-sized client keeps timeouts and partial reads under our control.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub const TIMEOUT: Duration = Duration::from_secs(20);

pub struct Response {
    pub status: u16,
    pub content_length: Option<u64>,
    body: BufReader<TcpStream>,
}

impl Response {
    /// Read the next chunk of the body; 0 means it ended.
    pub fn read_chunk(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.body.read(buf)
    }
}

fn connect(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let addr: SocketAddr = format!("{host}:{port}").parse().map_err(|e| std::io::Error::other(format!("{e}")))?;
    let stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    Ok(stream)
}

pub fn request(method: &str, host: &str, port: u16, path: &str, offset: u64) -> std::io::Result<Response> {
    request_range(method, host, port, path, (offset > 0).then(|| format!("{offset}-")))
}

fn request_range(method: &str, host: &str, port: u16, path: &str, range: Option<String>) -> std::io::Result<Response> {
    let mut stream = connect(host, port)?;
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nUser-Agent: Offload\r\n");
    if let Some(range) = range {
        head.push_str(&format!("Range: bytes={range}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| std::io::Error::other(format!("bad status line: {}", line.trim())))?;
    let mut content_length = None;
    // A real camera sends a handful of headers; cap at 128 so a misbehaving
    // or malicious HTTP server cannot loop forever consuming memory.
    const MAX_HEADERS: usize = 128;
    for _ in 0..MAX_HEADERS {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let header = line.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().ok();
            }
        }
    }
    Ok(Response { status, content_length, body: reader })
}

pub fn get(host: &str, port: u16, path: &str, offset: u64) -> std::io::Result<Response> {
    request("GET", host, port, path, offset)
}

/// GET bytes `first..=last` of a file. A server that honours it answers 206
/// with exactly that many bytes; one that ignores ranges answers 200 with the
/// whole file, and the caller should fall back to one stream.
pub fn get_piece(host: &str, port: u16, path: &str, first: u64, last: u64) -> std::io::Result<Response> {
    request_range("GET", host, port, path, Some(format!("{first}-{last}")))
}

pub fn head(host: &str, port: u16, path: &str) -> std::io::Result<u16> {
    Ok(request("HEAD", host, port, path, 0)?.status)
}

/// HEAD's status and the file size it reports.
pub fn head_size(host: &str, port: u16, path: &str) -> std::io::Result<(u16, Option<u64>)> {
    let resp = request("HEAD", host, port, path, 0)?;
    Ok((resp.status, resp.content_length))
}

/// A whole small body (a JSON listing), capped so a bad server can't exhaust memory.
pub fn get_body(host: &str, port: u16, path: &str) -> std::io::Result<(u16, Vec<u8>)> {
    let mut resp = get(host, port, path, 0)?;
    let mut body = Vec::new();
    let cap = 64 * 1024 * 1024;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = resp.read_chunk(&mut buf)?;
        if n == 0 || body.len() > cap {
            break;
        }
        body.extend_from_slice(&buf[..n]);
        if resp.content_length.is_some_and(|len| body.len() as u64 >= len) {
            break;
        }
    }
    Ok((resp.status, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve_once(reply: &'static [u8]) -> (u16, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut req = [0u8; 1024];
            let n = s.read(&mut req).unwrap();
            s.write_all(reply).unwrap();
            String::from_utf8_lossy(&req[..n]).into_owned()
        });
        (port, handle)
    }

    #[test]
    fn get_with_range_reads_status_length_and_body() {
        let (port, server) = serve_once(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\n\r\nhello");
        let mut resp = get("127.0.0.1", port, "/v2?storage=1&path=DCIM/a.MP4", 100).unwrap();
        assert_eq!((resp.status, resp.content_length), (206, Some(5)));
        let mut buf = [0u8; 16];
        let n = resp.read_chunk(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"hello");
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /v2?storage=1&path=DCIM/a.MP4 HTTP/1.1\r\n"));
        assert!(request.contains("Range: bytes=100-\r\n"));
    }

    #[test]
    fn a_piece_asks_for_a_closed_range_even_from_byte_zero() {
        let (port, server) = serve_once(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 3\r\n\r\nabc");
        let resp = get_piece("127.0.0.1", port, "/v2", 0, 2).unwrap();
        assert_eq!((resp.status, resp.content_length), (206, Some(3)));
        assert!(server.join().unwrap().contains("Range: bytes=0-2\r\n"));
    }

    #[test]
    fn head_reports_404() {
        let (port, _server) = serve_once(b"HTTP/1.0 404 Not Found\r\n\r\n");
        assert_eq!(head("127.0.0.1", port, "/v2").unwrap(), 404);
    }
}
