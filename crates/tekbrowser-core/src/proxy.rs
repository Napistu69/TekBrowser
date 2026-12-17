//! A small proxy on 127.0.0.1 that every page request goes through.
//!
//! Secure pages (https) ask the proxy for a tunnel with CONNECT host:port; plain pages (http) send the
//! whole address. Either way the proxy sees the host name before anything leaves the PC, so a host on
//! the tracker list is refused right there: no DNS lookup, no connection, nothing sent. With blocking
//! turned off the proxy passes sites through, but Microsoft's own background service addresses (used by
//! the built-in Windows page engine for settings, experiments and updates) are always refused, because
//! they are never sites you opened. It never reads inside secure connections and never logs or saves
//! what you visit.

use crate::blocklist::Blocklist;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const MAX_HEAD: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const HEAD_TIMEOUT: Duration = Duration::from_secs(30);

/// What the proxy did with one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Passed through to the site.
    Allow,
    /// Refused: on the tracker list and blocking is on.
    Tracker,
    /// Refused: a Microsoft background service address. Always refused, even with blocking off.
    Service,
}

impl Decision {
    pub fn blocked(self) -> bool {
        self != Decision::Allow
    }
}

/// Called for every request with the host and what was done. The blocked count already includes
/// this request when the hook runs, so a screen refresh from the hook shows the right number.
pub type DecisionHook = Arc<dyn Fn(&str, Decision) + Send + Sync>;

/// Background service addresses of Microsoft's WebView2 page engine (the Edge engine inside Windows).
/// It calls these by itself, for remote settings and experiments, component updates, SmartScreen
/// and usage reports, before or without any page you opened. A host here also covers every
/// sub-address under it. Ordinary sites such as microsoft.com, bing.com or msn.com are not here.
pub const MICROSOFT_BACKGROUND: &str = "config.edge.skype.com
edge.microsoft.com
msedge.api.cdp.microsoft.com
edge.activity.windows.com
edge-enterprise.activity.windows.com
api.edgeoffer.microsoft.com
edgeassetservice.azureedge.net
edgeservices.bing.com
smartscreen.microsoft.com
smartscreen-prod.microsoft.com
events.data.microsoft.com
events.data.msn.com
dl.delivery.mp.microsoft.com
ecs.office.com
";

fn decide(host: &str, trackers: &Blocklist, service: &Blocklist, blocking: bool) -> Decision {
    if service.is_blocked(host) {
        Decision::Service
    } else if blocking && trackers.is_blocked(host) {
        Decision::Tracker
    } else {
        Decision::Allow
    }
}

#[derive(Clone)]
pub struct Proxy {
    pub port: u16,
    pub enabled: Arc<AtomicBool>,
    pub blocked: Arc<AtomicU64>,
}

impl Proxy {
    pub fn set_blocking(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
    }
    pub fn blocking(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
    pub fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::SeqCst)
    }
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// Start the proxy on a free port on 127.0.0.1 (never on the network).
pub fn start(list: Blocklist, blocking: bool, hook: Option<DecisionHook>) -> io::Result<Proxy> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let proxy = Proxy { port, enabled: Arc::new(AtomicBool::new(blocking)), blocked: Arc::new(AtomicU64::new(0)) };
    let list = Arc::new((list, Blocklist::parse(MICROSOFT_BACKGROUND)));
    let p = proxy.clone();
    thread::Builder::new().name("tekbrowser-proxy".into()).spawn(move || {
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            let (list, p, hook) = (list.clone(), p.clone(), hook.clone());
            let _ = thread::Builder::new().name("tekbrowser-proxy-conn".into()).spawn(move || {
                let _ = handle(conn, &list.0, &list.1, &p, hook.as_ref());
            });
        }
    })?;
    Ok(proxy)
}

/// What the browser asked for.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Tunnel { host: String, port: u16 },
    Plain { host: String, port: u16, head: Vec<u8> },
}

fn handle(mut client: TcpStream, list: &Blocklist, service: &Blocklist, p: &Proxy, hook: Option<&DecisionHook>) -> io::Result<()> {
    client.set_read_timeout(Some(HEAD_TIMEOUT))?;
    let (head, rest) = read_head(&mut client)?;
    let req = match parse_request(&head) {
        Ok(r) => r,
        Err(msg) => return respond(&mut client, "400 Bad Request", msg),
    };
    let host = match &req { Request::Tunnel { host, .. } | Request::Plain { host, .. } => host.clone() };
    let decision = decide(&host, list, service, p.blocking());
    // Count first, then tell the screen, so the shield never shows one too few.
    if decision.blocked() {
        p.blocked.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(h) = hook {
        h(&host, decision);
    }
    match decision {
        Decision::Tracker => return respond(&mut client, "403 Forbidden", "Blocked by TekBrowser: this host is on the tracker list."),
        Decision::Service => return respond(&mut client, "403 Forbidden", "Blocked by TekBrowser: Microsoft background service, not a site you opened."),
        Decision::Allow => {}
    }
    let (host, port) = match &req { Request::Tunnel { host, port } | Request::Plain { host, port, .. } => (host.clone(), *port) };
    let mut upstream = match connect(&host, port) {
        Ok(s) => s,
        Err(_) => return respond(&mut client, "502 Bad Gateway", "TekBrowser could not reach this site."),
    };
    match req {
        Request::Tunnel { .. } => client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?,
        Request::Plain { head, .. } => upstream.write_all(&head)?,
    }
    if !rest.is_empty() {
        upstream.write_all(&rest)?;
    }
    client.set_read_timeout(None)?;
    pipe(client, upstream)
}

fn respond(client: &mut TcpStream, status: &str, body: &str) -> io::Result<()> {
    let msg = format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    client.write_all(msg.as_bytes())?;
    let _ = client.shutdown(Shutdown::Both);
    Ok(())
}

/// Read up to the blank line that ends the request head. Returns the head and any bytes after it.
fn read_head(s: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    loop {
        let n = s.read(&mut chunk)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "closed before request"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            let rest = buf.split_off(i + 4);
            return Ok((buf, rest));
        }
        if buf.len() > MAX_HEAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "request head too large"));
        }
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Split "host:port" or "[v6]:port". The port is required for CONNECT.
fn split_host_port(s: &str, default_port: Option<u16>) -> Result<(String, u16), &'static str> {
    let (host, port) = if let Some(inner) = s.strip_prefix('[') {
        let end = inner.find(']').ok_or("bad address")?;
        let after = &inner[end + 1..];
        (inner[..end].to_string(), after.strip_prefix(':'))
    } else {
        match s.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (s.to_string(), None),
        }
    };
    let port = match port {
        Some(p) => p.parse::<u16>().map_err(|_| "bad port")?,
        None => default_port.ok_or("missing port")?,
    };
    if host.is_empty() || port == 0 {
        return Err("bad address");
    }
    Ok((host, port))
}

/// Host as the list compares it: lower case, no trailing dot (brackets and port are already gone).
fn clean_host(h: &str) -> String {
    h.trim_end_matches('.').to_ascii_lowercase()
}

fn parse_request(head: &[u8]) -> Result<Request, &'static str> {
    let text = std::str::from_utf8(head).map_err(|_| "request is not text")?;
    let mut lines = text.split("\r\n");
    let first = lines.next().ok_or("empty request")?;
    let mut parts = first.split(' ');
    let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method.is_empty() || target.is_empty() || !version.starts_with("HTTP/") {
        return Err("not an HTTP request");
    }
    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target, None)?;
        return Ok(Request::Tunnel { host: clean_host(&host), port });
    }
    let rest = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("HTTP://"))
        .ok_or("TekBrowser's proxy only takes full http:// addresses")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = split_host_port(authority, Some(80))?;
    // Rebuild the head for the site: short path form, no proxy headers, one request per connection.
    let mut out = format!("{method} {path} {version}\r\n");
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let name = line.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        if matches!(name.as_str(), "proxy-connection" | "connection" | "keep-alive" | "proxy-authorization") {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    Ok(Request::Plain { host: clean_host(&host), port, head: out.into_bytes() })
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    for a in addrs {
        match TcpStream::connect_timeout(&a, CONNECT_TIMEOUT) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Copy both ways until either side closes.
fn pipe(client: TcpStream, upstream: TcpStream) -> io::Result<()> {
    let (mut c_read, mut u_write) = (client.try_clone()?, upstream.try_clone()?);
    let up = thread::spawn(move || {
        let _ = io::copy(&mut c_read, &mut u_write);
        let _ = u_write.shutdown(Shutdown::Write);
    });
    let (mut u_read, mut c_write) = (upstream, client);
    let _ = io::copy(&mut u_read, &mut c_write);
    let _ = c_write.shutdown(Shutdown::Both);
    let _ = u_read.shutdown(Shutdown::Both);
    let _ = up.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;

    /// A tiny site on 127.0.0.1 that counts how many requests reach it.
    fn counting_site() -> (u16, Arc<AtomicUsize>) {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let h = h.clone();
                thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    let mut got = Vec::new();
                    while find(&got, b"\r\n\r\n").is_none() {
                        let n = c.read(&mut buf).unwrap_or(0);
                        if n == 0 { return; }
                        got.extend_from_slice(&buf[..n]);
                    }
                    h.fetch_add(1, Ordering::SeqCst);
                    let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nsite-ok");
                });
            }
        });
        (port, hits)
    }

    fn ask(proxy: &Proxy, raw: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", proxy.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(raw.as_bytes()).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    fn tunnel_get(proxy: &Proxy, target: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", proxy.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes()).unwrap();
        let mut first = [0u8; 39];
        let n = s.read(&mut first).unwrap();
        let reply = String::from_utf8_lossy(&first[..n]).into_owned();
        if !reply.starts_with("HTTP/1.1 200") {
            let mut more = Vec::new();
            let _ = s.read_to_end(&mut more);
            return reply + &String::from_utf8_lossy(&more);
        }
        s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        reply + &String::from_utf8_lossy(&out)
    }

    fn logged() -> (DecisionHook, Arc<Mutex<Vec<(String, bool)>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        (Arc::new(move |h: &str, d: Decision| l.lock().unwrap().push((h.to_string(), d.blocked()))), log)
    }

    #[test]
    fn microsoft_background_hosts_are_refused_even_with_blocking_off() {
        let (hook, log) = logged();
        let p = start(Blocklist::parse(""), false, Some(hook)).unwrap();
        for host in ["config.edge.skype.com", "edge.microsoft.com", "msedge.api.cdp.microsoft.com", "nav.smartscreen.microsoft.com", "self.events.data.microsoft.com", "browser.events.data.msn.com"] {
            let reply = tunnel_get(&p, &format!("{host}:443"));
            assert!(reply.starts_with("HTTP/1.1 403"), "{host}: {reply}");
            assert!(reply.contains("Microsoft background service"), "{host}: {reply}");
        }
        let reply = ask(&p, "GET http://edge.microsoft.com/componentupdater/api/v1/update HTTP/1.1\r\nHost: edge.microsoft.com\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
        assert_eq!(p.blocked_count(), 7);
        assert!(log.lock().unwrap().iter().all(|(_, b)| *b));
    }

    #[test]
    fn sites_people_visit_are_not_treated_as_microsoft_background() {
        let service = Blocklist::parse(MICROSOFT_BACKGROUND);
        let none = Blocklist::parse("");
        for host in ["microsoft.com", "www.microsoft.com", "learn.microsoft.com", "bing.com", "www.bing.com", "msn.com", "www.msn.com", "skype.com", "www.skype.com", "outlook.office.com", "github.com"] {
            assert_eq!(decide(host, &none, &service, false), Decision::Allow, "{host}");
        }
    }

    #[test]
    fn blocked_count_is_raised_before_the_screen_is_told() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let cell: Arc<std::sync::OnceLock<Proxy>> = Arc::new(std::sync::OnceLock::new());
        let (s, c) = (seen.clone(), cell.clone());
        let hook: DecisionHook = Arc::new(move |_h: &str, d: Decision| {
            let count = c.get().map(|p| p.blocked_count()).unwrap_or(u64::MAX);
            s.lock().unwrap().push((d, count));
        });
        let p = start(Blocklist::parse("localhost"), true, Some(hook)).unwrap();
        cell.set(p.clone()).ok().unwrap();
        let _ = tunnel_get(&p, "localhost:443");
        let _ = tunnel_get(&p, "config.edge.skype.com:443");
        assert_eq!(seen.lock().unwrap().as_slice(), &[(Decision::Tracker, 1), (Decision::Service, 2)]);
    }

    #[test]
    fn blocked_tunnel_never_reaches_the_tracker() {
        let (port, hits) = counting_site();
        let (hook, log) = logged();
        let p = start(Blocklist::parse("localhost"), true, Some(hook)).unwrap();
        let reply = tunnel_get(&p, &format!("localhost:{port}"));
        assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
        assert_eq!(hits.load(Ordering::SeqCst), 0, "the blocked site must get no request");
        assert_eq!(p.blocked_count(), 1);
        assert_eq!(log.lock().unwrap().as_slice(), &[("localhost".to_string(), true)]);
    }

    #[test]
    fn allowed_tunnel_reaches_the_site() {
        let (port, hits) = counting_site();
        let p = start(Blocklist::parse("localhost"), true, None).unwrap();
        let reply = tunnel_get(&p, &format!("127.0.0.1:{port}"));
        assert!(reply.starts_with("HTTP/1.1 200 Connection Established"), "{reply}");
        assert!(reply.ends_with("site-ok"), "{reply}");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(p.blocked_count(), 0);
    }

    #[test]
    fn plain_http_is_blocked_or_forwarded() {
        let (port, hits) = counting_site();
        let p = start(Blocklist::parse("localhost"), true, None).unwrap();
        let blocked = ask(&p, &format!("GET http://localhost:{port}/pixel.gif HTTP/1.1\r\nHost: localhost:{port}\r\nProxy-Connection: keep-alive\r\n\r\n"));
        assert!(blocked.starts_with("HTTP/1.1 403"), "{blocked}");
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        let ok = ask(&p, &format!("GET http://127.0.0.1:{port}/page HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"));
        assert!(ok.starts_with("HTTP/1.1 200 OK") && ok.ends_with("site-ok"), "{ok}");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn turning_blocking_off_lets_everything_through() {
        let (port, hits) = counting_site();
        let p = start(Blocklist::parse("localhost"), true, None).unwrap();
        p.set_blocking(false);
        let reply = tunnel_get(&p, &format!("localhost:{port}"));
        assert!(reply.ends_with("site-ok"), "{reply}");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(p.blocked_count(), 0);
    }

    #[test]
    fn shipped_list_refuses_google_analytics_before_any_lookup() {
        let (hook, log) = logged();
        let p = start(Blocklist::builtin(), true, Some(hook)).unwrap();
        let reply = tunnel_get(&p, "www.google-analytics.com:443");
        assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
        let reply = ask(&p, "GET http://connect.facebook.net/en_US/fbevents.js HTTP/1.1\r\nHost: connect.facebook.net\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
        assert_eq!(p.blocked_count(), 2);
        assert!(log.lock().unwrap().iter().all(|(_, b)| *b));
    }

    #[test]
    fn non_proxy_requests_are_refused() {
        let p = start(Blocklist::parse(""), true, None).unwrap();
        assert!(ask(&p, "GET / HTTP/1.1\r\nHost: x\r\n\r\n").starts_with("HTTP/1.1 400"));
        assert!(ask(&p, "CONNECT nohost HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 400"));
    }

    #[test]
    fn proxy_listens_on_loopback_only() {
        let p = start(Blocklist::parse(""), true, None).unwrap();
        assert!(p.url().starts_with("http://127.0.0.1:"));
    }

    #[test]
    fn plain_request_head_is_rewritten() {
        let r = parse_request(b"GET http://user@Example.COM:8080/a?b=1 HTTP/1.1\r\nHost: example.com:8080\r\nProxy-Connection: keep-alive\r\nAccept: */*\r\n\r\n").unwrap();
        match r {
            Request::Plain { host, port, head } => {
                assert_eq!((host.as_str(), port), ("example.com", 8080));
                assert_eq!(String::from_utf8(head).unwrap(), "GET /a?b=1 HTTP/1.1\r\nHost: example.com:8080\r\nAccept: */*\r\nConnection: close\r\n\r\n");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(parse_request(b"CONNECT [::1]:443 HTTP/1.1\r\n\r\n").unwrap(), Request::Tunnel { host: "::1".into(), port: 443 });
    }
}
