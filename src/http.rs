//! A request as the handlers read it (the path, the query, headers,
//! cookies) and their reply (a status, its type, a body, cookies, a
//! redirect).

use bytes::Bytes;
use http_body_util::Full;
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

/// A request's body at most: 64 KiB.
pub const BODY_MAX: usize = 64 * 1024;

impl Req {
    /// The request read (its body too, if it's at most [`BODY_MAX`]: else
    /// None).
    pub async fn read(req: hyper::Request<hyper::body::Incoming>) -> Option<Self> {
        use http_body_util::{BodyExt, Limited};
        let (parts, body) = req.into_parts();
        let body = Limited::new(body, BODY_MAX).collect().await.ok()?.to_bytes();
        let query = parts.uri.query().map(|q| form_urlencoded::parse(q.as_bytes()).into_owned().collect()).unwrap_or_default();
        Some(Self { method: parts.method, path: parts.uri.path().to_string(), query, headers: parts.headers, body })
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

pub struct Reply {
    status: u16,
    kind: &'static str,
    body: Bytes,
    headers: Vec<(&'static str, String)>,
}

impl Reply {
    pub fn new(status: u16, kind: &'static str, body: impl Into<Bytes>) -> Self {
        Self { status, kind, body: body.into(), headers: Vec::new() }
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

    pub fn into_response(self) -> Response<Full<Bytes>> {
        let mut r = Response::new(Full::new(self.body));
        *r.status_mut() = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let h = r.headers_mut();
        h.insert("Content-Type", HeaderValue::from_static(self.kind));
        h.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
        for (k, v) in self.headers {
            if let Ok(v) = HeaderValue::from_str(&v) {
                h.append(k, v);
            }
        }
        r
    }
}
