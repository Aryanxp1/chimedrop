//! `chimedrop serve`: a small, locked-down static server for the web UI.
//!
//! * Files are compiled into the binary; nothing is read from disk at runtime (no traversal).
//! * GET and HEAD only, 8 KiB request head, 5 s socket timeouts, `Connection: close`.
//! * Bounded worker pool with a bounded queue; when full, new connections get 503.
//! * One JSON log line per request on stderr; `/healthz` and `/metrics` (Prometheus text).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_HEAD: usize = 8 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);
pub const WORKERS: usize = 8;
const QUEUE: usize = 64;

macro_rules! asset {
    ($name:literal, $ty:literal) => {
        (
            $name,
            $ty,
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/", $name)) as &[u8],
        )
    };
}

/// (path, content type, bytes): the complete set of files this server will ever send.
const ASSETS: &[(&str, &str, &[u8])] = &[
    asset!("index.html", "text/html; charset=utf-8"),
    asset!("style.css", "text/css; charset=utf-8"),
    asset!("app.js", "text/javascript; charset=utf-8"),
    asset!("chimedrop.js", "text/javascript; charset=utf-8"),
    asset!("capture-worklet.js", "text/javascript; charset=utf-8"),
    asset!("chimedrop.wasm", "application/wasm"),
    asset!("favicon.svg", "image/svg+xml"),
];

const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
img-src 'self' data:; media-src 'self' blob:; connect-src 'self'; object-src 'none'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Default)]
pub struct Metrics {
    pub requests_2xx: AtomicU64,
    pub requests_4xx: AtomicU64,
    pub requests_5xx: AtomicU64,
    pub rejected_queue_full: AtomicU64,
    pub rejected_head_too_large: AtomicU64,
    pub rejected_timeout: AtomicU64,
    pub inflight: AtomicU64,
    next_id: AtomicU64,
}

impl Metrics {
    fn render(&self) -> String {
        let g = |a: &AtomicU64| a.load(Ordering::Relaxed);
        format!(
            "# HELP chimedrop_http_requests_total HTTP responses by status class.\n\
             # TYPE chimedrop_http_requests_total counter\n\
             chimedrop_http_requests_total{{class=\"2xx\"}} {}\n\
             chimedrop_http_requests_total{{class=\"4xx\"}} {}\n\
             chimedrop_http_requests_total{{class=\"5xx\"}} {}\n\
             # HELP chimedrop_http_rejected_total Connections refused before routing.\n\
             # TYPE chimedrop_http_rejected_total counter\n\
             chimedrop_http_rejected_total{{reason=\"queue_full\"}} {}\n\
             chimedrop_http_rejected_total{{reason=\"head_too_large\"}} {}\n\
             chimedrop_http_rejected_total{{reason=\"timeout\"}} {}\n\
             # HELP chimedrop_http_inflight Requests being handled now.\n\
             # TYPE chimedrop_http_inflight gauge\n\
             chimedrop_http_inflight {}\n",
            g(&self.requests_2xx),
            g(&self.requests_4xx),
            g(&self.requests_5xx),
            g(&self.rejected_queue_full),
            g(&self.rejected_head_too_large),
            g(&self.rejected_timeout),
            g(&self.inflight),
        )
    }
}

struct Response {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    cache: &'static str,
}

impl Response {
    fn text(status: u16, reason: &'static str, body: &str) -> Self {
        Self {
            status,
            reason,
            content_type: "text/plain; charset=utf-8",
            body: body.as_bytes().to_vec(),
            cache: "no-store",
        }
    }
}

fn write_response(stream: &mut TcpStream, r: &Response, head_only: bool) -> std::io::Result<usize> {
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: {}\r\nContent-Security-Policy: {CSP}\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n\
         Permissions-Policy: microphone=(self), camera=(), geolocation=()\r\n\
         Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Resource-Policy: same-origin\r\n\r\n",
        r.status,
        r.reason,
        r.content_type,
        r.body.len(),
        r.cache
    )
    .into_bytes();
    if !head_only {
        out.extend_from_slice(&r.body);
    }
    stream.write_all(&out)?;
    Ok(out.len())
}

enum Head {
    Ok(String),
    TooLarge,
    Timeout,
    Closed,
}

fn read_head(stream: &mut TcpStream) -> Head {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => return Head::Closed,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    if end > MAX_HEAD {
                        return Head::TooLarge;
                    }
                    return Head::Ok(String::from_utf8_lossy(&buf[..end]).into_owned());
                }
                if buf.len() > MAX_HEAD {
                    return Head::TooLarge;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Head::Timeout
            }
            Err(_) => return Head::Closed,
        }
    }
}

fn route(method: &str, path: &str, metrics: &Metrics) -> Response {
    if method != "GET" && method != "HEAD" {
        return Response::text(405, "Method Not Allowed", "only GET and HEAD\n");
    }
    let path = path.split(['?', '#']).next().unwrap_or("/");
    match path {
        "/healthz" => return Response::text(200, "OK", "ok\n"),
        "/metrics" => {
            let mut r = Response::text(200, "OK", &metrics.render());
            r.content_type = "text/plain; version=0.0.4; charset=utf-8";
            return r;
        }
        _ => {}
    }
    let name = if path == "/" {
        "index.html"
    } else {
        path.trim_start_matches('/')
    };
    match ASSETS.iter().find(|(n, _, _)| *n == name) {
        Some((_, ty, body)) => Response {
            status: 200,
            reason: "OK",
            content_type: ty,
            body: body.to_vec(),
            cache: "no-cache",
        },
        None => Response::text(404, "Not Found", "not found\n"),
    }
}

fn json_escape_path(p: &str) -> String {
    p.chars()
        .take(200)
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn handle(mut stream: TcpStream, metrics: &Metrics) {
    let start = Instant::now();
    metrics.inflight.fetch_add(1, Ordering::Relaxed);
    let id = metrics.next_id.fetch_add(1, Ordering::Relaxed);
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    let (method, path, resp) = match read_head(&mut stream) {
        Head::Ok(head) => {
            let line = head.lines().next().unwrap_or("");
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let resp = if path.starts_with('/') {
                route(&method, &path, metrics)
            } else {
                Response::text(400, "Bad Request", "bad request\n")
            };
            (method, path, Some(resp))
        }
        Head::TooLarge => {
            metrics
                .rejected_head_too_large
                .fetch_add(1, Ordering::Relaxed);
            (
                String::new(),
                String::new(),
                Some(Response::text(
                    431,
                    "Request Header Fields Too Large",
                    "too large\n",
                )),
            )
        }
        Head::Timeout => {
            metrics.rejected_timeout.fetch_add(1, Ordering::Relaxed);
            (String::new(), String::new(), None)
        }
        Head::Closed => (String::new(), String::new(), None),
    };
    if let Some(r) = resp {
        let bytes = write_response(&mut stream, &r, method == "HEAD").unwrap_or(0);
        match r.status {
            200..=299 => &metrics.requests_2xx,
            400..=499 => &metrics.requests_4xx,
            _ => &metrics.requests_5xx,
        }
        .fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        eprintln!(
            "{{\"ts\":{ts},\"req_id\":{id},\"method\":\"{}\",\"path\":\"{}\",\"status\":{},\"bytes\":{bytes},\"duration_us\":{}}}",
            json_escape_path(&method),
            json_escape_path(&path),
            r.status,
            start.elapsed().as_micros()
        );
    }
    metrics.inflight.fetch_sub(1, Ordering::Relaxed);
}

fn worker(rx: Arc<Mutex<Receiver<TcpStream>>>, metrics: Arc<Metrics>) {
    loop {
        let next = match rx.lock() {
            Ok(guard) => guard.recv(),
            Err(_) => return,
        };
        match next {
            Ok(stream) => handle(stream, &metrics),
            Err(_) => return,
        }
    }
}

/// Bind and start serving in background threads. Returns the bound address.
pub fn start(addr: &str) -> std::io::Result<(SocketAddr, Arc<Metrics>)> {
    let listener = TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let metrics = Arc::new(Metrics::default());
    let (tx, rx): (SyncSender<TcpStream>, Receiver<TcpStream>) = sync_channel(QUEUE);
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..WORKERS {
        let (rx, m) = (Arc::clone(&rx), Arc::clone(&metrics));
        std::thread::spawn(move || worker(rx, m));
    }
    let m = Arc::clone(&metrics);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            match tx.try_send(stream) {
                Ok(()) => {}
                Err(TrySendError::Full(mut s)) => {
                    m.rejected_queue_full.fetch_add(1, Ordering::Relaxed);
                    let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
                    let r = Response::text(503, "Service Unavailable", "busy, retry shortly\n");
                    let _ = write_response(&mut s, &r, false);
                }
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
    });
    Ok((local, metrics))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(addr: SocketAddr, raw: &str) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(raw.as_bytes()).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn serves_assets_with_security_headers_and_refuses_the_rest() {
        let (addr, _) = start("127.0.0.1:0").unwrap();
        let r = get(addr, "GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(r.contains("Content-Security-Policy: default-src 'self'"));
        assert!(r.contains("X-Content-Type-Options: nosniff"));
        assert!(!r.contains("unsafe-inline"));
        assert!(r.contains("<title>ChimeDrop"));

        let r = get(addr, "GET /chimedrop.wasm HTTP/1.1\r\n\r\n");
        assert!(r.contains("Content-Type: application/wasm"));

        assert!(get(addr, "POST / HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 405"));
        assert!(get(addr, "GET /../../etc/passwd HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(get(addr, "GET /%2e%2e/Cargo.toml HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(get(addr, "GET nonsense HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 400"));
        let big = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(9000));
        assert!(get(addr, &big).starts_with("HTTP/1.1 431"));

        let head = get(addr, "HEAD /style.css HTTP/1.1\r\n\r\n");
        assert!(head.starts_with("HTTP/1.1 200") && head.ends_with("\r\n\r\n"));

        assert!(get(addr, "GET /healthz HTTP/1.1\r\n\r\n").ends_with("ok\n"));
        let m = get(addr, "GET /metrics HTTP/1.1\r\n\r\n");
        assert!(m.contains("chimedrop_http_requests_total{class=\"4xx\"}"));
        assert!(m.contains("chimedrop_http_rejected_total{reason=\"head_too_large\"} 1"));
    }
}
