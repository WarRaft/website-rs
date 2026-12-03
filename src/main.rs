mod bot;
mod public;

use bytes::Bytes;
use http_body_util::Full;
use hyper::{Method, Request, Response, StatusCode, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use tokio::net::TcpListener;

/// No HTML made here: `/api/` is JSON, a file of `public/` is itself,
/// every other path the SPA's index.html.
async fn request_callback(req: Request<hyper::body::Incoming>) -> Result<Response<Full<Bytes>>, hyper::http::Error> {
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return Response::builder().status(StatusCode::METHOD_NOT_ALLOWED).body(Full::default());
    }
    let path = req.uri().path();
    if let Some(api) = path.strip_prefix("/api/") {
        return api_response(api);
    }
    let Some(f) = public::file(path).or_else(public::index) else {
        return Response::builder().status(StatusCode::NOT_FOUND).body(Full::default());
    };
    let mut r = Response::builder()
        .header("Content-Type", f.kind)
        .header("Cache-Control", "no-cache")
        .header("X-Content-Type-Options", "nosniff");
    if f.kind.starts_with("text/html") {
        r = r
            .header(
                "Content-Security-Policy",
                "default-src 'self'; img-src 'self' data: https://cdn.discordapp.com; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            )
            .header("Referrer-Policy", "strict-origin-when-cross-origin");
    }
    r.body(Full::new(Bytes::from(f.bytes)))
}

/// The API: JSON only.
fn api_response(path: &str) -> Result<Response<Full<Bytes>>, hyper::http::Error> {
    let (status, body) = match path {
        // The games hosted now: none till wc3-launcher hosts them.
        "games" => (StatusCode::OK, "[]"),
        _ => (StatusCode::NOT_FOUND, r#"{"error":"not found"}"#),
    };
    Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .header("Cache-Control", "no-store")
        .body(Full::new(Bytes::from_static(body.as_bytes())))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Only this machine: on the server nginx in front is what's reached
    // from outside.
    // One TLS provider for reqwest, the gateway's WebSocket and Mongo.
    rustls::crypto::aws_lc_rs::default_provider().install_default().expect("the TLS provider");

    // Mongo (MONGO_URL, MONGO_DATABASE: the service's); the bot beside the site.
    if let (Ok(url), Ok(name)) = (std::env::var("MONGO_URL"), std::env::var("MONGO_DATABASE")) {
        let db = mongodb::Client::with_uri_str(&url).await?.database(&name);
        tokio::spawn(bot::run(db));
    } else {
        println!("[mongo] off (no MONGO_URL, MONGO_DATABASE): the bot too");
    }

    let addr: SocketAddr = ([127, 0, 0, 1], 3000).into();
    let listener = TcpListener::bind(addr).await?;
    println!("http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        let io = TokioIo::new(stream);
        tokio::task::spawn(async move {
            if let Err(err) = http1::Builder::new().serve_connection(io, service_fn(request_callback)).await {
                eprintln!("Error serving connection: {err}");
            }
        });
    }
}
