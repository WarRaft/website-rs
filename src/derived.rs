//! Generated content: what the server makes of a file's bytes (a link's
//! picture of an image ...). Never an upload: a cache, made when first
//! asked, gone whenever (made again the same), and never the address of
//! anything else. Its address is what it's made of and how:
//! `/d/<recipe><version>/<blob>.<ext>`, the blob's short id (11 of
//! a-zA-Z0-9, given as its bytes first come; the hash stays on the disk):
//! other bytes, another address; the recipe changed (its version up),
//! every address new. So each is kept for ever wherever it's kept
//! (Cloudflare, browsers), never stale.
//!
//! On disk beside the files: `FILES_DIR/derived/<recipe><version>/<2>/<sha>.<ext>`.
//! The hourly repair drops a recipe's old versions' folders and what's of
//! bytes no more there.

use crate::http::Reply;
use mongodb::bson::{Document, doc};
use std::path::{Path, PathBuf};

/// How something is made of a file's bytes.
pub struct Recipe {
    pub name: &'static str,
    /// Up whenever what it makes changes (its addresses all new).
    pub version: u32,
    pub ext: &'static str,
    pub kind: &'static str,
    /// Only of an image's bytes.
    pub image: bool,
    make: fn(&Path) -> Result<Vec<u8>, String>,
}

impl Recipe {
    fn folder(&self) -> String {
        format!("{}{}", self.name, self.version)
    }

    /// The address of what it makes of the blob `short`.
    pub fn url(&self, short: &str) -> String {
        format!("/d/{}/{short}.{}", self.folder(), self.ext)
    }

    fn path(&self, sha: &str) -> PathBuf {
        dir().join(self.folder()).join(&sha[..2]).join(format!("{sha}.{}", self.ext))
    }
}

/// What links show (Discord, Telegram ...): a JPEG (Telegram shows no
/// WebP) at most 1200 px wide.
pub const LINK: Recipe = Recipe { name: "link", version: 1, ext: "jpg", kind: "image/jpeg", image: true, make: link_jpeg };

/// A texture as a picture (its tile on the site): its first mip (what
/// 1.26a draws: blp-rs `key`), at most 256 px a side, a PNG (its alpha kept).
pub const TEXTURE: Recipe = Recipe { name: "texture", version: 1, ext: "png", kind: "image/png", image: false, make: texture_png };

/// A texture as a model wears it in the viewer: its first mip whole, at
/// most [`SKIN_MAX`] px a side (what the viewer draws; a tile stretched
/// over a model is a blur). An upload's only, its access not closed
/// ([`serve`]): the game's have their tiles.
pub const SKIN: Recipe = Recipe { name: "skin", version: 1, ext: "png", kind: "image/png", image: false, make: skin_png };

/// The viewer's largest texture side (public/js/viewer.mjs `CAP`).
const SKIN_MAX: u32 = 1024;

const RECIPES: [&Recipe; 3] = [&LINK, &TEXTURE, &SKIN];

fn texture_png(from: &Path) -> Result<Vec<u8>, String> {
    png_of(from, 256)
}

fn skin_png(from: &Path) -> Result<Vec<u8>, String> {
    png_of(from, SKIN_MAX)
}

/// The first mip of the texture at `from`, at most `max` px a side, a PNG.
fn png_of(from: &Path, max: u32) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    let img = blp::key::first_mip(&bytes).map_err(|e| format!("not a texture: {e:?}"))?;
    let img = image::DynamicImage::ImageRgba8(img);
    let img = if img.width() > max || img.height() > max { img.resize(max, max, image::imageops::FilterType::Lanczos3) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

fn link_jpeg(from: &Path) -> Result<Vec<u8>, String> {
    // Kept by its hash (no extension): the type by its bytes.
    let img = image::ImageReader::open(from).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string())?;
    let img = if img.width() > 1200 { img.resize(1200, u32::MAX, image::imageops::FilterType::Lanczos3) } else { img };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&img.to_rgb8()).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn dir() -> PathBuf {
    crate::files::dir().join("derived")
}

/// One made at a time (the CPU's; two asking the same: made once).
fn making() -> &'static tokio::sync::Mutex<()> {
    static M: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    &M
}

/// GET /d/<recipe><version>/<blob>.<ext>: made if not yet, of the bytes of
/// a file there (an image's, for an image's recipe). Anything else: 404,
/// not kept (a fix would be hidden behind it).
pub async fn serve(path: &str) -> Reply {
    let none = || Reply::new(404, "text/plain", "").header("Cache-Control", "no-store".into());
    let Some((folder, file)) = path.split_once('/') else { return none() };
    let Some(r) = RECIPES.iter().find(|r| r.folder() == folder) else { return none() };
    let Some(short) = file.strip_suffix(r.ext).and_then(|s| s.strip_suffix('.')).filter(|s| crate::files::is_id(s)) else { return none() };
    let Some(sha) = crate::files::sha_of_short(short).await else { return none() };
    let sha = sha.as_str();
    // Whole: as its file, given to no one when that isn't.
    if r.name == SKIN.name && (crate::files::is_game(sha).await || crate::game_files::path(sha).is_some() || crate::closed::is(sha).await) {
        return none();
    }
    let made = r.path(sha);
    if !made.is_file() {
        let mut want = doc! { "sha256": sha, "uploading": { "$ne": true }, "gone": { "$ne": true } };
        if r.image {
            want.insert("image", true);
        }
        let Some(c) = crate::db().map(|d| d.collection::<Document>("file")) else { return none() };
        if !c.find_one(want).await.is_ok_and(|f| f.is_some()) {
            return none();
        }
        let _one = making().lock().await;
        if !made.is_file() {
            let (from, to, make) = (crate::files::path_of(sha), made.clone(), r.make);
            let done = tokio::task::spawn_blocking(move || -> Result<(), String> {
                let bytes = make(&from)?;
                std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
                // Written aside, then named: a half-written one never served.
                let part = to.with_extension("part");
                std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
                std::fs::rename(&part, &to).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            if let Err(e) = done {
                eprintln!("[derived] {path}: {e}");
                return none();
            }
        }
    }
    let Ok(f) = tokio::fs::File::open(&made).await else { return none() };
    let len = f.metadata().await.map(|m| m.len()).unwrap_or(0);
    Reply::file(r.kind, f, len).header("Cache-Control", "public, max-age=31536000, immutable".into())
}

/// The bytes `sha` gone: what was made of them too.
pub async fn forget(sha: &str) {
    for r in RECIPES {
        let _ = tokio::fs::remove_file(r.path(sha)).await;
    }
}

/// In the hourly repair: the folders of recipes no more (an old version's)
/// gone; what's made of bytes no more there gone.
pub async fn sweep() {
    let Ok(mut folders) = tokio::fs::read_dir(dir()).await else { return };
    while let Ok(Some(f)) = folders.next_entry().await {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(r) = RECIPES.iter().find(|r| r.folder() == name) else {
            let _ = tokio::fs::remove_dir_all(f.path()).await;
            println!("[derived] {name}: an old recipe's, gone");
            continue;
        };
        let Ok(mut shards) = tokio::fs::read_dir(f.path()).await else { continue };
        while let Ok(Some(s)) = shards.next_entry().await {
            let Ok(mut list) = tokio::fs::read_dir(s.path()).await else { continue };
            while let Ok(Some(e)) = list.next_entry().await {
                let file = e.file_name().to_string_lossy().into_owned();
                let sha = file.strip_suffix(r.ext).and_then(|s| s.strip_suffix('.')).unwrap_or("");
                if !crate::files::is_sha(sha) || !crate::files::path_of(sha).is_file() {
                    let _ = tokio::fs::remove_file(e.path()).await;
                }
            }
        }
    }
}
