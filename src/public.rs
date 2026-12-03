//! The files of `public/` (beside the binary's `bin/`), served by the
//! server itself: the same here as on the server (where nginx gives them
//! first).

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

/// A file: its bytes and type.
pub struct File {
    pub bytes: Vec<u8>,
    pub kind: &'static str,
}

/// The file `path` names, if it's one of `public/`'s (not a folder, not
/// a hidden file, nothing outside). A first part all digits is the
/// version (index.html's /0/, a new number each deploy): taken off, as
/// nginx does.
pub fn file(path: &str) -> Option<File> {
    let path = path.strip_prefix('/')?;
    let path = match path.split_once('/') {
        Some((v, rest)) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => path,
    };
    let rel = Path::new(path);
    let plain = rel.components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.')));
    if !plain || rel.as_os_str().is_empty() {
        return None;
    }
    read(&dir().join(rel))
}

/// The page every other path gets: the SPA's (it shows the path's page).
pub fn index() -> Option<File> {
    read(&dir().join("index.html"))
}

fn read(full: &Path) -> Option<File> {
    if !full.is_file() {
        return None;
    }
    Some(File { bytes: std::fs::read(full).ok()?, kind: kind(full) })
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
