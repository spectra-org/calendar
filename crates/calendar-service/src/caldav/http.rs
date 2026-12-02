//! Injected HTTP: tests pass a fake, the daemon passes `system_transport()`.
//! WebDAV needs PROPFIND and REPORT, so ureq runs with non-standard methods
//! allowed. Redirects are not followed here; the DAV client follows
//! same-origin ones itself (the password must not go to another host).

use std::fmt;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use spectra_rt::BoxFuture;

/// User name and app password; `Debug` never shows the password.
#[derive(Clone, PartialEq, Eq)]
pub struct Auth {
    pub user: String,
    pub password: String,
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Auth({:?}, <hidden>)", self.user)
    }
}

impl Auth {
    pub fn header(&self) -> String {
        let raw = format!("{}:{}", self.user, self.password);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    /// WebDAV `Depth`.
    pub depth: Option<&'static str>,
    pub content_type: Option<&'static str>,
    pub body: Option<String>,
    pub auth: Option<Auth>,
    /// `If-Match`: write only over this version.
    pub if_match: Option<String>,
    /// `If-None-Match: *`: create only.
    pub if_none_match: bool,
}

impl Request {
    pub fn new(method: &'static str, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            depth: None,
            content_type: None,
            body: None,
            auth: None,
            if_match: None,
            if_none_match: false,
        }
    }

    pub fn xml(mut self, depth: &'static str, body: impl Into<String>) -> Self {
        self.depth = Some(depth);
        self.content_type = Some("application/xml; charset=utf-8");
        self.body = Some(body.into());
        self
    }

    pub fn auth(mut self, auth: Option<&Auth>) -> Self {
        self.auth = auth.cloned();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Response {
    pub status: u16,
    pub location: Option<String>,
    pub etag: Option<String>,
    pub body: String,
}

/// Why no answer came. Never contains the URL or anything from the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    Timeout,
    /// Our own words for the kind: "connection error", "DNS error", ...
    Network(&'static str),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("timeout"),
            Self::Network(k) => f.write_str(k),
        }
    }
}

pub type Transport =
    Arc<dyn Fn(Request) -> BoxFuture<'static, Result<Response, NetError>> + Send + Sync>;

const USER_AGENT: &str = "Spectra calendar";
const BODY_LIMIT: u64 = 64 * 1024 * 1024;

/// Blocking ureq on the blocking pool, 30 s per request; any status is a
/// response (the caller decides), redirects are returned, not followed.
pub fn system_transport() -> Transport {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .user_agent(USER_AGENT)
        .build();
    let agent = ureq::Agent::from(config);
    Arc::new(move |req: Request| {
        let agent = agent.clone();
        Box::pin(async move {
            spectra_rt::spawn_blocking(move || send(&agent, req))
                .await
                .map_err(|_| NetError::Network("request task failed"))?
        })
    })
}

fn send(agent: &ureq::Agent, req: Request) -> Result<Response, NetError> {
    let method =
        http::Method::from_bytes(req.method.as_bytes()).map_err(|_| NetError::Network("error"))?;
    let mut b = http::Request::builder().method(method).uri(&req.url);
    if let Some(d) = req.depth {
        b = b.header("Depth", d);
    }
    if let Some(c) = req.content_type {
        b = b.header("Content-Type", c);
    }
    if let Some(a) = &req.auth {
        b = b.header("Authorization", a.header());
    }
    if let Some(e) = &req.if_match {
        b = b.header("If-Match", e.as_str());
    }
    if req.if_none_match {
        b = b.header("If-None-Match", "*");
    }
    let body = req.body.unwrap_or_default();
    let request = b.body(body).map_err(|_| NetError::Network("error"))?;
    let mut resp = agent.run(request).map_err(|e| error_kind(&e))?;
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let location = header("location");
    let etag = header("etag");
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .map_err(|e| error_kind(&e))?;
    Ok(Response {
        status,
        location,
        etag,
        body,
    })
}

/// Our own words only, never the text of `e` (ureq errors can embed the URL).
fn error_kind(e: &ureq::Error) -> NetError {
    NetError::Network(match e {
        ureq::Error::Timeout(_) => return NetError::Timeout,
        ureq::Error::HostNotFound => "DNS error",
        ureq::Error::ConnectionFailed => "connection error",
        ureq::Error::Tls(_)
        | ureq::Error::Rustls(_)
        | ureq::Error::Pem(_)
        | ureq::Error::TlsRequired => "TLS error",
        ureq::Error::Protocol(_) => "protocol error",
        ureq::Error::BodyExceedsLimit(_) => "reply too large",
        ureq::Error::Io(io) => io_kind(io),
        _ => "error",
    })
}

fn io_kind(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::TimedOut => "timeout",
        ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::NotConnected
        | ErrorKind::BrokenPipe
        | ErrorKind::UnexpectedEof
        | ErrorKind::AddrNotAvailable
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::NetworkDown => "connection error",
        ErrorKind::InvalidData => "TLS or invalid data",
        _ if e.to_string().contains("failed to lookup address") => "DNS error",
        _ => "network error",
    }
}

// Real requests, but only to a listener on 127.0.0.1.
#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    fn proxied() -> bool {
        ureq::Proxy::try_from_env().is_some()
    }

    /// Answers one request with `response`; sends the raw request back.
    fn serve(response: String) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0; 4096];
            loop {
                let text = String::from_utf8_lossy(&request).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if request.len() >= end + 4 + len {
                        break;
                    }
                }
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            tx.send(String::from_utf8_lossy(&request).to_string())
                .unwrap();
            stream.write_all(response.as_bytes()).unwrap();
        });
        (format!("http://127.0.0.1:{port}/dav/"), rx)
    }

    fn reply(status: &str, headers: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[spectra_rt::test]
    async fn propfind_goes_out_with_depth_auth_and_body() {
        if proxied() {
            return;
        }
        let (url, rx) = serve(reply(
            "207 Multi-Status",
            "ETag: \"e1\"\r\n",
            "<multistatus/>",
        ));
        let auth = Auth {
            user: "me".into(),
            password: "fake-app-password".into(),
        };
        let req = Request::new("PROPFIND", url)
            .xml("1", "<propfind/>")
            .auth(Some(&auth));
        let resp = system_transport()(req).await.unwrap();
        assert_eq!(resp.status, 207);
        assert_eq!(resp.etag.as_deref(), Some("\"e1\""));
        assert_eq!(resp.body, "<multistatus/>");
        let raw = rx.recv().unwrap();
        assert!(raw.starts_with("PROPFIND /dav/ HTTP/1.1\r\n"), "{raw}");
        let lower = raw.to_ascii_lowercase();
        assert!(lower.contains("\r\ndepth: 1\r\n"), "{raw}");
        assert!(lower.contains("\r\nauthorization: basic bwu6zmfrzs1hchatcgfzc3dvcmq=\r\n"));
        assert!(raw.ends_with("<propfind/>"));
    }

    #[spectra_rt::test]
    async fn put_goes_out_with_its_conditions() {
        if proxied() {
            return;
        }
        let (url, rx) = serve(reply("204 No Content", "ETag: \"e2\"\r\n", ""));
        let mut req = Request::new("PUT", format!("{url}a.ics"));
        req.content_type = Some("text/calendar; charset=utf-8");
        req.body = Some("BEGIN:VCALENDAR".into());
        req.if_match = Some("\"e1\"".into());
        let resp = system_transport()(req).await.unwrap();
        assert_eq!(resp.etag.as_deref(), Some("\"e2\""));
        let lower = rx.recv().unwrap().to_ascii_lowercase();
        assert!(lower.starts_with("put /dav/a.ics "), "{lower}");
        assert!(lower.contains("\r\nif-match: \"e1\"\r\n"), "{lower}");
        assert!(!lower.contains("if-none-match"));
        let (url, rx) = serve(reply("201 Created", "", ""));
        let mut req = Request::new("PUT", url);
        req.if_none_match = true;
        system_transport()(req).await.unwrap();
        let lower = rx.recv().unwrap().to_ascii_lowercase();
        assert!(lower.contains("\r\nif-none-match: *\r\n"), "{lower}");
    }

    #[spectra_rt::test]
    async fn statuses_and_redirects_come_back_as_responses() {
        if proxied() {
            return;
        }
        let (url, _rx) = serve(reply("301 Moved", "Location: /remote.php/dav/\r\n", ""));
        let resp = system_transport()(Request::new("PROPFIND", url))
            .await
            .unwrap();
        assert_eq!(resp.status, 301);
        assert_eq!(resp.location.as_deref(), Some("/remote.php/dav/"));
        let (url, _rx) = serve(reply("401 Unauthorized", "", "no"));
        let resp = system_transport()(Request::new("REPORT", url))
            .await
            .unwrap();
        assert_eq!(resp.status, 401);
    }

    #[spectra_rt::test]
    async fn refused_connection_is_a_network_error() {
        if proxied() {
            return;
        }
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let err = system_transport()(Request::new("GET", format!("http://127.0.0.1:{port}/")))
            .await
            .unwrap_err();
        assert_eq!(err, NetError::Network("connection error"));
    }

    #[test]
    fn auth_debug_hides_the_password() {
        let a = Auth {
            user: "me".into(),
            password: "fake-app-password".into(),
        };
        assert!(!format!("{a:?}").contains("fake-app-password"));
    }
}
