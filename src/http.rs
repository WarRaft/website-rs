//! A request as the handlers read it (the path, the query, headers,
//! cookies) and their reply (a status, its type, a body, cookies, a
//! redirect).

use bytes::Bytes;
use http_body_util::{BodyExt, Full, StreamBody, combinators::BoxBody};
use hyper::body::Frame;
use hyper::header::HeaderValue;
use hyper::{HeaderMap, Response, StatusCode};
use std::collections::HashMap;

pub struct Req {
    pub method: hyper::Method,
    pub path: String,
    query: HashMap<String, String>,
    headers: HeaderMap,
    /// The body (POST's; at most [`BODY_MAX`]).
    pub body: Bytes,
}

/// A request's body at most (an upload's aside): 512 KiB, a post with a
/// README.
pub const BODY_MAX: usize = 512 * 1024;

/// The MCP server as a user's (`/mcp/me`): an image in base64 fits.
pub const MCP_BODY_MAX: usize = 16 * 1024 * 1024;

impl Req {
    /// A request's head (no body yet).
    pub fn head(parts: &hyper::http::request::Parts) -> Self {
        let query = parts.uri.query().map(|q| form_urlencoded::parse(q.as_bytes()).into_owned().collect()).unwrap_or_default();
        Self { method: parts.method.clone(), path: parts.uri.path().to_string(), query, headers: parts.headers.clone(), body: Bytes::new() }
    }

    /// A request made here (the MCP server's to the API): GET, nobody
    /// signed in, the language given.
    pub fn internal(path: &str, query: &[(&str, String)], lang: &str) -> Self {
        let mut headers = HeaderMap::new();
        if let Ok(l) = HeaderValue::from_str(lang) {
            headers.insert("x-lang", l);
        }
        let query = query.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.clone())).collect();
        Self { method: hyper::Method::GET, path: format!("/api/{path}"), query, headers, body: Bytes::new() }
    }

    /// The same asked as `method`, with `body`.
    pub fn with(mut self, method: hyper::Method, body: impl Into<Bytes>) -> Self {
        self.method = method;
        self.body = body.into();
        self
    }

    /// The same with this header.
    pub fn set(mut self, name: &'static str, value: &str) -> Self {
        if let Ok(v) = HeaderValue::from_str(value) {
            self.headers.insert(name, v);
        }
        self
    }

    /// Its body read, if it's at most `max` (else false).
    pub async fn read_body(&mut self, body: hyper::body::Incoming, max: usize) -> bool {
        match http_body_util::Limited::new(body, max).collect().await {
            Ok(b) => {
                self.body = b.to_bytes();
                true
            }
            Err(_) => false,
        }
    }

    pub fn query(&self, key: &str) -> Option<String> {
        self.query.get(key).cloned()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.headers.get_all("cookie").iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| {
            let (k, v) = c.trim().split_once('=')?;
            (k == name).then(|| v.to_string())
        })
    }
}

pub type Body = BoxBody<Bytes, std::io::Error>;

pub struct Reply {
    status: u16,
    kind: String,
    body: Body,
    headers: Vec<(&'static str, String)>,
}

impl Reply {
    pub fn new(status: u16, kind: &str, body: impl Into<Bytes>) -> Self {
        let body = Full::new(body.into()).map_err(|never| match never {}).boxed();
        Self { status, kind: kind.to_string(), body, headers: Vec::new() }
    }

    /// A file on disk, sent as it's read.
    pub fn file(kind: &str, file: tokio::fs::File, len: u64) -> Self {
        let stream = tokio_util::io::ReaderStream::new(file);
        let body = StreamBody::new(futures_util::StreamExt::map(stream, |r| r.map(Frame::data))).boxed();
        Self { status: 200, kind: kind.to_string(), body, headers: vec![("Content-Length", len.to_string())] }
    }

    /// Its status and body (a JSON reply's: read whole).
    pub async fn read(self) -> (u16, Bytes) {
        (self.status, self.body.collect().await.map(|b| b.to_bytes()).unwrap_or_default())
    }

    pub fn json(status: u16, body: String) -> Self {
        Self::new(status, "application/json", body).header("Cache-Control", "no-store".into())
    }

    pub fn error(status: u16, message: &str) -> Self {
        Self::json(status, serde_json::json!({ "error": message }).to_string())
    }

    pub fn redirect(to: &str) -> Self {
        Self::new(302, "text/plain", "").header("Location", to.into()).header("Cache-Control", "no-store".into())
    }

    pub fn header(mut self, name: &'static str, value: String) -> Self {
        self.headers.push((name, value));
        self
    }

    pub fn cookie(self, cookie: String) -> Self {
        self.header("Set-Cookie", cookie)
    }

    pub fn into_response(self) -> Response<Body> {
        let mut r = Response::new(self.body);
        *r.status_mut() = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let h = r.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&self.kind) {
            h.insert("Content-Type", v);
        }
        h.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
        for (k, v) in self.headers {
            if let Ok(v) = HeaderValue::from_str(&v) {
                h.append(k, v);
            }
        }
        r
    }
}
