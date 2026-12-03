//! The files of `public/` (beside the binary's `bin/`), served by the
//! server itself: the same here as on the server, nothing in front
//! needed. `/cache-<any>/<path>` is `public/<path>`, kept by browsers for
//! a year (the page names them with a new `<any>` when they change); the
//! files the browser asks for at the root (`/sw.js`, `/favicon.ico`)
//! are never kept without asking.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// `public/`: beside the folder of the binary.
pub fn dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().expect("the binary's path");
        exe.parent().and_then(Path::parent).expect("the binary in a folder").join("public")
    })
}

/// A file for a request's path: its bytes, type and how long it's kept.
pub struct File {
    pub bytes: Vec<u8>,
    pub kind: &'static str,
    pub cache: &'static str,
}

/// The file `path` names, if it's one of `public/`'s.
pub fn file(path: &str) -> Option<File> {
    let (rel, cache) = match path.strip_prefix("/cache-").and_then(|p| p.split_once('/')) {
        Some((_, rel)) => (rel, "public, max-age=31536000, immutable"),
        None => (path.strip_prefix('/')?, "no-cache"),
    };
    // Only names below public/: no `..`, no root, no hidden files.
    let rel = Path::new(rel);
    let plain = rel.components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.')));
    if !plain || rel.as_os_str().is_empty() {
        return None;
    }
    let full = dir().join(rel);
    if !full.is_file() {
        return None;
    }
    Some(File { bytes: std::fs::read(&full).ok()?, kind: kind(&full), cache })
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "webmanifest" => "application/manifest+json",
        "xml" => "application/xml; charset=utf-8",
        "json" => "application/json",
        "html" => "text/html; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
