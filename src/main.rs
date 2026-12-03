mod public;
mod render;
mod token;

use bytes::Bytes;
use http_body_util::Full;
use hyper::{Method, Request, Response, StatusCode, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use tokio::net::TcpListener;

use crate::render::render;

/// A file of `public/` if the path names one, else the page.
async fn request_callback(req: Request<hyper::body::Incoming>) -> Result<Response<Full<Bytes>>, hyper::http::Error> {
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return Response::builder().status(StatusCode::METHOD_NOT_ALLOWED).body(Full::default());
    }
    if let Some(f) = public::file(req.uri().path()) {
        return Response::builder()
            .header("Content-Type", f.kind)
            .header("Cache-Control", f.cache)
            .header("X-Content-Type-Options", "nosniff")
            .body(Full::new(Bytes::from(f.bytes)));
    }
    Response::builder()
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Cache-Control", "no-cache")
        .header("X-Content-Type-Options", "nosniff")
        .body(Full::new(Bytes::from(render().into_string())))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Only this machine: on the server what's in front (nginx) is the
    // one that's reached from outside.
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
