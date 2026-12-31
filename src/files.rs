//! Files: uploaded by a user (from VS Code, the WarRaft extension: maps,
//! models ...; from the site: images and the rest in posts). Hashed as
//! they come (SHA-256) and kept on disk by it, under a folder of its
//! first two characters (`FILES_DIR/<2>/<sha>`: no folder too big); the
//! same bytes once: `blob` lists the files that have them (`_id` the
//! hash, `files` their ids, `size`), the bytes gone with the last. A file
//! (`file`) is an upload: its id short, YouTube's way (11 of a-z, A-Z,
//! 0-9: `/files/<id>/<name>`), the owner, the name, the hash, the size,
//! the type, a version, when.
//!
//! Limits (Discord's way; `settings` `limits`, the right `limits`
//! changes them): a user's files together (`user`), the server's (`total`), a
//! file (`file`; Cloudflare passes 100 MB at most), an image (`image`).
//! A user's limit takes only what they did themselves: an upload of
//! bytes the site hasn't got is counted at its size, of bytes it has
//! (anyone's file) at nothing, decided once, as it's uploaded (`charged`)
//! and never again: the first uploader deleting theirs leaves the others'
//! as they were. The server's limit is the bytes on its disk (the blobs').
//! A file the right `files` marks `exempt` isn't counted in its owner's
//! limit (still in the server's).
//!
//! Served at `/files/<id>/<name>`: an image as itself, anything else as
//! a download (never a page of this site: a file's HTML can't run here).
//!
//! A map's versions (semver): a new one of the same major (a minor or a
//! patch: an update; a major is another map, kept) replaces the ones
//! before it. A map's versions are the files of its post and its version
//! posts, and those uploaded for it (`X-Map`, the map's post: `map`).
//! Which is the newest is settled ([`settle`]) when one is uploaded or
//! deleted, by them all at once, under one lock: of each major, the
//! highest uploaded (a tie: the later) is the newest and the rest are
//! replaced by it (`replaced_by`, `replaced` when), however many were
//! uploaded together and whichever finished first. Replaced: counted in
//! the owner's limit no more, links leading to the newest (a redirect),
//! after [`KEEP_DAYS`] their bytes gone (`gone`: the record kept, for
//! the links).
//!
//! A reboot mid-way loses nothing: each step is one write that can be
//! made again (a blob's `files` a set, `$addToSet`/`$pull` by the file's
//! id; a map to settle written as `settle`, the map, with the change
//! that needs it, gone when it's settled), and [`repair`] (at start,
//! then every hour) finishes what was begun: an upload not finished
//! (`uploading`, an hour old) undone, maps left to settle settled, a blob's ids of files not there pulled, a blob of none and
//! bytes of no blob gone, old `tmp` files gone, replaced versions' bytes
//! gone after [`KEEP_DAYS`]. A blob's record and its bytes on disk
//! change together under one lock ([`disk`]): bytes put there and taken
//! away can't cross.

use crate::http::{Reply, Req};
use crate::roles::Right;
use futures_util::TryStreamExt;
use http_body_util::BodyExt;
use mongodb::bson::{Bson, Document, doc};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

const MB: i64 = 1024 * 1024;
/// What Cloudflare passes in one request (its free plan).
const REQUEST_MAX: i64 = 100 * MB;
const NAME_MAX: usize = 128;
const VERSION_MAX: usize = 32;
/// How long a replaced version's bytes stay (a download begun finishes).
pub const KEEP_DAYS: i64 = 7;

/// The kinds of files taken (by the name's extension): Warcraft III's,
/// images, sounds, archives, text.
const EXTENSIONS: &[&str] = &[
    "w3x", "w3m", "w3n", "mpq", "mdx", "mdl", "blp", "tga", "dds", "png", "jpg", "jpeg", "gif", "webp", "wav", "mp3", "flac", "ogg", "zip", "7z", "rar", "j", "lua", "ai", "slk", "txt", "fdf", "toc",
    "w3g", "md", "bni",
];

/// Where the files are: `FILES_DIR`, else `files` here.
pub fn dir() -> PathBuf {
    std::env::var("FILES_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("files"))
}

pub fn path_of(sha: &str) -> PathBuf {
    dir().join(&sha[..2]).join(sha)
}

fn files() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("file"))
}

fn blobs() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("blob"))
}

/// Held while the room is checked and an upload's record written (two
/// uploads can't both take the last of it), and while a map's versions
/// are settled.
fn ledger() -> &'static tokio::sync::Mutex<()> {
    static LEDGER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    &LEDGER
}

fn version_of(f: &Document) -> Option<semver::Version> {
    semver::Version::parse(f.get_str("version").ok()?).ok()
}

/// The user's versions of their map `map` (its post's id): the files in
/// its posts and those uploaded for it, unfinished and gone ones too;
/// none if it isn't theirs.
async fn versions(user: &str, map: &str) -> Vec<Document> {
    let (Some(c), Some(ids)) = (files(), crate::posts::map_files(user, map).await) else { return Vec::new() };
    match c.find(doc! { "owner": user, "version": { "$exists": true }, "$or": [{ "_id": { "$in": ids } }, { "map": map }] }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// What a new `version` of the map frees in its owner's limit: the
/// versions it'll replace (lower, the same major; unfinished ones too)
/// counted now.
async fn freed(user: &str, map: &str, version: &semver::Version) -> i64 {
    versions(user, map)
        .await
        .iter()
        .filter(|f| !f.contains_key("replaced_by") && !f.get_bool("exempt").unwrap_or(false) && !f.get_bool("gone").unwrap_or(false))
        .filter(|f| version_of(f).is_some_and(|v| v.major == version.major && v < *version))
        .map(charged)
        .sum()
}

/// A map's newest version (its highest finished one, not replaced), as
/// its post shows it: there even when the post's own file was deleted.
pub async fn latest(user: &str, map: &str) -> Option<Value> {
    let list = versions(user, map).await;
    let ok = |f: &&Document| !f.get_bool("uploading").unwrap_or(false) && !f.get_bool("gone").unwrap_or(false) && !f.contains_key("replaced_by");
    list.iter().filter(ok).max_by_key(|f| (version_of(f), f.get_datetime("created").map(|d| d.timestamp_millis()).unwrap_or(0))).map(json)
}

/// The map's versions settled (made again: the same): of each major the
/// highest uploaded one (a tie: the later) is the newest, every other
/// one of it lower replaced by it; then the map's `settle` marks gone.
pub async fn settle(user: &str, map: &str) {
    let Some(c) = files() else { return };
    let _lock = ledger().lock().await;
    let list = versions(user, map).await;
    let key = |f: &Document| (version_of(f), f.get_datetime("created").map(|d| d.timestamp_millis()).unwrap_or(0));
    let mut majors: Vec<u64> = list.iter().filter_map(|f| version_of(f).map(|v| v.major)).collect();
    majors.sort();
    majors.dedup();
    for major in majors {
        let of: Vec<&Document> = list.iter().filter(|f| version_of(f).is_some_and(|v| v.major == major)).collect();
        let Some(newest) = of.iter().filter(|f| !f.get_bool("uploading").unwrap_or(false) && !f.get_bool("gone").unwrap_or(false)).max_by_key(|f| key(f)) else { continue };
        let Ok(top) = newest.get_str("_id") else { continue };
        if newest.contains_key("replaced_by") {
            let _ = c.update_one(doc! { "_id": top }, doc! { "$unset": { "replaced_by": "", "replaced": "" } }).await;
        }
        let lower: Vec<&str> = of.iter().filter(|f| key(f) < key(newest) && f.get_str("replaced_by") != Ok(top)).filter_map(|f| f.get_str("_id").ok()).collect();
        if !lower.is_empty() {
            let now = mongodb::bson::DateTime::now();
            // Replaced now (or before: when stays); all lead to the newest.
            let _ = c.update_many(doc! { "_id": { "$in": &lower }, "replaced": { "$exists": false } }, doc! { "$set": { "replaced": now } }).await;
            let _ = c.update_many(doc! { "_id": { "$in": &lower } }, doc! { "$set": { "replaced_by": top } }).await;
        }
    }
    let _ = c.update_many(doc! { "settle": map, "uploading": { "$ne": true } }, doc! { "$unset": { "settle": "" } }).await;
    drop(_lock);
    // Its newest version may be another now.
    if let Ok(id) = mongodb::bson::oid::ObjectId::parse_str(map) {
        crate::maps::refresh(id).await;
    }
}

/// Held while a blob's record and its bytes on disk change together.
fn disk() -> &'static tokio::sync::Mutex<()> {
    static DISK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    &DISK
}

const ID_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const ID_LEN: usize = 11;

/// A new file's id: 11 random of a-z, A-Z, 0-9 (62^11: never the same
/// by chance; the database's unique `_id` says if it were).
pub fn new_id() -> String {
    let mut b = [0u8; ID_LEN];
    getrandom::fill(&mut b).expect("the system's random numbers");
    // 62 * 4 = 248: bytes past it would favour some (drawn again).
    b.iter()
        .map(|&x| {
            let mut x = x;
            while x >= 248 {
                let mut one = [0u8];
                getrandom::fill(&mut one).expect("the system's random numbers");
                x = one[0];
            }
            ID_CHARS[(x % 62) as usize] as char
        })
        .collect()
}

/// Whether `id` is one (what's looked up: nothing else).
pub fn is_id(id: &str) -> bool {
    id.len() == ID_LEN && id.bytes().all(|c| c.is_ascii_alphanumeric())
}

#[derive(Clone, Copy, serde::Serialize, Deserialize)]
pub struct Limits {
    /// A user's files together.
    pub user: i64,
    /// All files on the server.
    pub total: i64,
    /// One file.
    pub file: i64,
    /// One image.
    pub image: i64,
}

const DEFAULT: Limits = Limits { user: 100 * MB, total: 20 * 1024 * MB, file: 100 * MB, image: 10 * MB };

pub async fn limits() -> Limits {
    let Some(db) = crate::db() else { return DEFAULT };
    let Ok(Some(d)) = db.collection::<Document>("settings").find_one(doc! { "_id": "limits" }).await else { return DEFAULT };
    let get = |k: &str, d0: i64| d.get_i64(k).unwrap_or(d0);
    Limits { user: get("user", DEFAULT.user), total: get("total", DEFAULT.total), file: get("file", DEFAULT.file), image: get("image", DEFAULT.image) }
}

/// What a file takes of its owner's limit (decided as it was uploaded).
fn charged(f: &Document) -> i64 {
    f.get_i64("charged").unwrap_or(0)
}

/// Bytes counted: what a user's files take (not exempt, not replaced),
/// or the bytes on the disk (`None`: the blobs').
async fn used(owner: Option<&str>) -> i64 {
    let (Some(c), Some(b)) = (files(), blobs()) else { return 0 };
    let cur = match owner {
        Some(o) => {
            let filter = doc! { "owner": o, "exempt": { "$ne": true }, "replaced_by": { "$exists": false } };
            c.aggregate([doc! { "$match": filter }, doc! { "$group": { "_id": null, "n": { "$sum": "$charged" } } }]).await
        }
        None => b.aggregate([doc! { "$group": { "_id": null, "n": { "$sum": "$size" } } }]).await,
    };
    let Ok(cur) = cur else { return 0 };
    let list: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    list.first().and_then(|d| d.get_i64("n").ok().or_else(|| d.get_i32("n").ok().map(i64::from))).unwrap_or(0)
}

/// The site's files by what they are (for whoever sets limits): content
/// (uploads), and each `technical` kind (what the site or a tool made:
/// a map's pictures, models' previews): how many and their bytes (a
/// file's own, shared bytes counted with each).
async fn kinds() -> Vec<Value> {
    let Some(c) = files() else { return Vec::new() };
    let group = doc! { "$group": { "_id": { "$ifNull": ["$technical", null] }, "files": { "$sum": 1 }, "bytes": { "$sum": "$size" } } };
    let Ok(cur) = c.aggregate([doc! { "$match": { "gone": { "$ne": true }, "uploading": { "$ne": true } } }, group, doc! { "$sort": { "bytes": -1 } }]).await else { return Vec::new() };
    let n = |d: &Document, k: &str| d.get_i64(k).ok().or_else(|| d.get_i32(k).ok().map(i64::from)).unwrap_or(0);
    cur.try_collect::<Vec<Document>>().await.unwrap_or_default().iter().map(|d| json!({ "technical": d.get_str("_id").ok(), "files": n(d, "files"), "bytes": n(d, "bytes") })).collect()
}

/// An image's type by its first bytes (no SVG: it's a page).
fn image_type(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if head.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// A file as the pages and the extension see it.
pub fn json(f: &Document) -> Value {
    let id = f.get_str("_id").unwrap_or_default();
    let name = f.get_str("name").unwrap_or("file");
    let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
    json!({
        "id": id,
        "name": name,
        "original": f.get_str("original").unwrap_or(name),
        "size": f.get_i64("size").unwrap_or(0),
        // What it takes of the owner's limit: nothing when the site had
        // its bytes already.
        "charged": charged(f),
        "type": f.get_str("type").unwrap_or("application/octet-stream"),
        "image": f.get_bool("image").unwrap_or(false),
        "exempt": f.get_bool("exempt").unwrap_or(false),
        "version": f.get_str("version").ok(),
        "owner": f.get_str("owner").unwrap_or(""),
        "created": f.get_datetime("created").ok().map(|d| d.timestamp_millis()),
        "url": format!("/files/{id}/{enc}"),
        // Replaced by a newer version: which, and when its bytes go.
        "replaced_by": f.get_str("replaced_by").ok(),
        "removes": f.get_datetime("replaced").ok().map(|d| d.timestamp_millis() + KEEP_DAYS * 86_400_000),
        "gone": f.get_bool("gone").unwrap_or(false),
        // The game's: shown, never given (no download).
        "game": f.get_bool("game").unwrap_or(false),
        // Uploaded as an asset: its key (assets.rs).
        "asset": (f.get_str("as").ok() == Some("asset")).then(|| f.get_str("sha256").ok()).flatten(),
        // A model's: what this upload is dressed in (`key` null: missing).
        "slots": f.contains_key("slots").then(|| crate::assets::slots_of(f).iter().map(|s| json!({ "slot": s.slot, "name": s.name, "key": s.key })).collect::<Vec<_>>()),
    })
}

/// The newest of a file's versions: along `replaced_by` (itself if it's
/// not replaced; none if the chain ends at a file that isn't there).
async fn newest(f: Document) -> Option<Document> {
    let c = files()?;
    let mut f = f;
    // A chain is a map's updates: a long one is still short.
    for _ in 0..1000 {
        let Ok(next) = f.get_str("replaced_by") else { return Some(f) };
        f = c.find_one(doc! { "_id": next }).await.ok()??;
    }
    None
}

/// Bytes' SHA-256, hex.
pub fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The files (finished, not gone) of these blobs.
pub async fn of_shas(shas: &[String]) -> Vec<Document> {
    let Some(c) = files() else { return Vec::new() };
    match c.find(doc! { "sha256": { "$in": shas }, "uploading": { "$ne": true }, "gone": { "$exists": false } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Whether the file `sha` was put in as the game's (`game`).
pub async fn is_game(sha: &str) -> bool {
    let Some(c) = files() else { return true };
    // Not known (the database): not given.
    !matches!(c.find_one(doc! { "sha256": sha, "game": true }).projection(doc! { "_id": 1 }).await, Ok(None))
}

/// The files of these ids (the ones there), by id.
pub async fn by_ids(ids: &[String]) -> Vec<Document> {
    let Some(c) = files() else { return Vec::new() };
    match c.find(doc! { "_id": { "$in": ids }, "uploading": { "$ne": true } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn header_text(req: &Req, name: &str) -> Option<String> {
    let v = req.header(name)?;
    let v = form_urlencoded::parse(format!("v={v}").as_bytes()).next()?.1.into_owned();
    let v = v.trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// POST /api/files (signed in, or the extension's token): the body the
/// file, `X-As` how it's kept (`file`, `pixels`, `asset`: assets.rs, a
/// model's `X-Asset-Files` its files that are assets), `X-Name` its name, `X-Version` a version (optional; both
/// percent-encoded), `X-Map` the map's post it's a version of (optional:
/// the versions it updates replaced, their room its own), `Content-Length`
/// its size. The file's JSON.
pub async fn upload<B>(req: &Req, body: B) -> Reply
where
    B: hyper::body::Body<Data = bytes::Bytes> + Unpin,
{
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = files() else { return Reply::error(503, "no database") };
    let Some(name) = header_text(req, "x-name").filter(|n| n.chars().count() <= NAME_MAX && !n.contains(['/', '\\', '\0'])) else {
        return Reply::error(400, "X-Name: the file's name (up to 128 characters)");
    };
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Reply::error(415, &format!("files taken: {}", EXTENSIONS.join(", ")));
    }
    // The game's file (`X-Game: 1`: the right `GameFiles`).
    let game = req.header("x-game") == Some("1");
    if game && !crate::roles::user(req).await.is_some_and(|u| u.can(Right::GameFiles)) {
        return Reply::error(403, "X-Game: the right game_files");
    }
    let version = header_text(req, "x-version");
    if version.as_ref().is_some_and(|v| v.chars().count() > VERSION_MAX || semver::Version::parse(v).is_err()) {
        return Reply::error(400, "X-Version: a semantic version, up to 32 characters (1.2.0, 1.3.0-beta.1)");
    }
    let Some(len) = req.header("content-length").and_then(|l| l.parse::<i64>().ok()).filter(|&l| l > 0) else {
        return Reply::error(411, "Content-Length");
    };
    let l = limits().await;
    let image_ext = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
    // How it's kept: as the file (its bytes), or as pixels (an image whose
    // worth is what it shows: a post's picture, a map's preview).
    // Or as an asset (assets.rs: a texture by its first mip, a model with
    // the files it names that are assets renamed to their keys).
    let (pixels, asset) = match req.header("x-as") {
        None | Some("file") => (false, false),
        Some("pixels") if image_ext => (true, false),
        Some("pixels") => return Reply::error(415, "X-As: pixels: an image only (PNG, JPEG, GIF, WebP)"),
        Some("asset") if crate::assets::is_asset_ext(&ext) => (false, true),
        Some("asset") => return Reply::error(415, "X-As: asset: a texture (.blp .tga .dds) or a model (.mdx .mdl)"),
        Some(_) => return Reply::error(400, "X-As: file, pixels or asset"),
    };
    // A model's files that are assets (before the upload: a bad one said at once).
    let named = match header_text(req, "x-asset-files") {
        Some(given) if asset => match crate::assets::named(&given).await {
            Ok(n) => n,
            Err(e) => return Reply::error(400, &e),
        },
        _ => Default::default(),
    };
    let max = if image_ext { l.image } else { l.file }.min(REQUEST_MAX);
    if len > max {
        return Reply::error(413, &format!("too big: {} MB at most", max / MB));
    }
    // A version of a map of theirs: the versions it updates free room.
    let version_parsed = version.as_deref().and_then(|v| semver::Version::parse(v).ok());
    let map = match (&version_parsed, header_text(req, "x-map")) {
        (Some(_), Some(m)) if crate::posts::map_files(&user, &m).await.is_some() => Some(m),
        _ => None,
    };
    // The room: when its record is written (what it takes known only
    // then: the server's hash says whether the site has it).
    let room = async |cost: i64| -> Result<(), Reply> {
        let freed = match (&map, &version_parsed) {
            (Some(m), Some(v)) => freed(&user, m, v).await,
            _ => 0,
        };
        let mine = used(Some(&user)).await - freed;
        if mine + cost > l.user {
            return Err(Reply::error(413, &format!("your files would be over your {} MB ({} MB used)", l.user / MB, mine / MB)));
        }
        if used(None).await + cost > l.total {
            return Err(Reply::error(507, "the server's space is full"));
        }
        Ok(())
    };

    // Written as it comes, hashed, its length checked.
    let tmp_dir = dir().join("tmp");
    if tokio::fs::create_dir_all(&tmp_dir).await.is_err() {
        return Reply::error(500, "the disk");
    }
    let tmp = tmp_dir.join(crate::auth::random_key());
    let result: Result<(String, Vec<u8>), &str> = async {
        let mut out = tokio::fs::File::create(&tmp).await.map_err(|_| "the disk")?;
        let mut hash = Sha256::new();
        let (mut n, mut head) = (0i64, Vec::new());
        let mut body = body;
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| "the upload broke off")?;
            let Ok(data) = frame.into_data() else { continue };
            n += data.len() as i64;
            if n > len {
                return Err("longer than Content-Length");
            }
            if head.len() < 16 {
                head.extend_from_slice(&data[..data.len().min(16 - head.len())]);
            }
            hash.update(&data);
            out.write_all(&data).await.map_err(|_| "the disk")?;
        }
        if n != len {
            return Err("shorter than Content-Length");
        }
        out.flush().await.map_err(|_| "the disk")?;
        Ok((hash.finalize().iter().map(|b| format!("{b:02x}")).collect(), head))
    }
    .await;
    let (mut sha, head) = match result {
        Ok(x) => x,
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Reply::error(400, e);
        }
    };
    // An image is what its bytes say (a .png that isn't one: a file).
    let mut kind = image_type(&head).filter(|_| image_ext);
    if image_ext && kind.is_none() {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Reply::error(415, "not an image (PNG, JPEG, GIF, WebP)");
    }
    // As pixels (pixels.rs): known by what it shows, kept as the smaller
    // of the file sent without its metadata and lossless WebP.
    // The name as it came, kept whatever it's shown as.
    let original = name.clone();
    let (mut name, mut len) = (name, len);
    if pixels {
        let from = tmp.clone();
        let made = tokio::task::spawn_blocking(move || std::fs::read(&from).map_err(|e| e.to_string()).and_then(|b| crate::pixels::keep(&b))).await.map_err(|e| e.to_string()).and_then(|r| r);
        match made {
            Ok(k) => {
                if k.bytes.len() as i64 > l.image {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Reply::error(413, &format!("as pixels {} MB: an image is {} MB at most", k.bytes.len() as i64 / MB, l.image / MB));
                }
                if tokio::fs::write(&tmp, &k.bytes).await.is_err() {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Reply::error(500, "the disk");
                }
                (sha, len, kind) = (k.key, k.bytes.len() as i64, Some(k.kind));
                let stem = name.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(name.clone());
                name = format!("{stem}.{}", k.ext);
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Reply::error(415, &format!("not read as an image: {e}"));
            }
        }
    }
    let mut asset_record = None;
    let mut slots: Vec<crate::assets::Slot> = Vec::new();
    if asset {
        let (from, e) = (tmp.clone(), ext.clone());
        let made = tokio::task::spawn_blocking(move || {
            let b = std::fs::read(&from).map_err(|e| e.to_string())?;
            if matches!(e.as_str(), "mdx" | "mdl") { crate::assets::model(&b, &e, &named) } else { crate::assets::texture(b, &e).map(|m| (m, Vec::new())) }
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
        match made {
            Ok((m, s)) => {
                slots = s;
                if m.bytes.len() as i64 > l.file || tokio::fs::write(&tmp, &m.bytes).await.is_err() {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Reply::error(413, "too big");
                }
                (sha, len) = (m.key, m.bytes.len() as i64);
                // The same pixels kept from another kind of file: named as what's kept.
                if let Some(kept) = crate::assets::ext_of(&sha).await.filter(|k| *k != ext && ext != "mdl") {
                    let stem = name.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(name.clone());
                    name = format!("{stem}.{kept}");
                }
                // An MDL kept as the MDX it's read into.
                if ext == "mdl" {
                    let stem = name.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(name.clone());
                    name = format!("{stem}.mdx");
                }
                asset_record = Some(m.record);
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Reply::error(415, &e);
            }
        }
    }
    // The game's own by what it is (game_files.rs), whoever sends it and
    // whatever it's called: the one there already, else kept as the
    // site's (`FILE_BOT`), never given out, no one's room.
    // The game's model dressed in another's textures: theirs, that says so.
    let known = if asset && !game { crate::game_files::path(&sha) } else { None };
    let theirs = slots.iter().any(|s| s.key.as_deref().is_none_or(|k| crate::game_files::path(k).is_none()));
    if let Some(path) = known.filter(|_| !theirs) {
        if let Some(f) = of_shas(std::slice::from_ref(&sha)).await.into_iter().find(|f| f.get_bool("game").unwrap_or(false)) {
            let _ = tokio::fs::remove_file(&tmp).await;
            let mut v = json(&f);
            v["mine"] = json!(f.get_str("owner") == Ok(&user));
            return Reply::json(200, v.to_string());
        }
        name = path.rsplit('\\').next().unwrap_or(path).to_string();
    }
    let (game, owner) = (game || known.is_some(), if known.is_some() && !theirs { FILE_BOT } else { user.as_str() });
    // Its record first (not finished: `uploading`; its map to settle),
    // the room checked again with it under the ledger's lock, then its
    // id in the blob's, then the bytes put there (over what's there: the
    // same bytes), then finished: a reboot between any two, and `repair`
    // undoes it.
    let mut f = doc! {
        "owner": owner, "name": &name, "original": &original, "size": len, "sha256": &sha, "as": if pixels { "pixels" } else if asset { "asset" } else { "file" },
        "type": kind.unwrap_or("application/octet-stream"), "image": kind.is_some(), "exempt": false,
        "created": mongodb::bson::DateTime::now(), "uploading": true,
    };
    if game {
        f.insert("game", true);
    }
    if asset && matches!(ext.as_str(), "mdx" | "mdl") {
        f.insert("slots", slots.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>());
    }
    if let Some(v) = version {
        f.insert("version", v);
    }
    if let Some(m) = &map {
        f.insert("map", m);
        f.insert("settle", m);
    }
    if let Some(keys) = map_assets(&ext, &tmp).await {
        f.insert("asset_keys", keys);
    }
    // What it takes: decided here, once, under the ledger's lock (of two
    // uploading the same bytes at once, the one recorded first pays).
    let ledger_lock = ledger().lock().await;
    let charge = if known.is_some() || have(&sha).await { 0 } else { len };
    f.insert("charged", charge);
    if let Err(r) = room(charge).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return r;
    }
    let id = insert(&c, &mut f).await;
    drop(ledger_lock);
    let Some(id) = id else {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Reply::error(500, "the database");
    };
    if let Err(why) = finish(&c, &id, &sha, len, Bytes::Aside(&tmp), asset_record.take()).await {
        return Reply::error(500, why);
    }
    f.remove("uploading");
    if let Some(m) = &map {
        settle(&user, m).await;
        f.remove("settle");
    }
    let mut v = json(&f);
    // Whose it is now: what's the game's own isn't for a post.
    v["mine"] = json!(owner == user);
    Reply::json(201, v.to_string())
}

/// A map's (`ext`: `w3x`, `w3m`) assets: the store's files its
/// `assets.bni` names (wc3-build `Catalog::keys`), none if it has none;
/// not a map: `None`. Kept on its record (`asset_keys`), they stay while
/// its bytes are here (assets.rs `used`), whoever deletes their own.
async fn map_assets(ext: &str, path: &std::path::Path) -> Option<Vec<String>> {
    if !matches!(ext, "w3x" | "w3m") {
        return None;
    }
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use wc3_build::assets::{Catalog, FILE, Kept, parse};
        let text = storm_rs::MpqArchive::open(&path).ok().and_then(|m| m.read_file(FILE).ok());
        let list = text.map(|t| parse(&String::from_utf8_lossy(&t)).0).unwrap_or_default();
        Catalog::new(&list, Kept(std::path::PathBuf::new())).keys()
    })
    .await
    .ok()
}

/// The owner of what isn't anyone's: the site's technical files (made by
/// it or a tool: `technical`): the bot "File bot", made at start
/// (`indexes`), no token (it never signs in), its page listing them.
pub const FILE_BOT: &str = "bFileBot0000";

/// A file the site made of another's (a map's preview out of the map):
/// the site's (`FILE_BOT`: not the uploader's, who didn't make it), kept as
/// pixels, taking no one's room (`charged` 0), marked `technical` (what
/// it is: not content). Kept as an upload is (`insert`, `finish`). Its id.
pub async fn keep_made(name: &str, technical: &str, k: crate::pixels::Kept) -> Option<String> {
    let c = files()?;
    let len = k.bytes.len() as i64;
    let mut f = doc! {
        "owner": FILE_BOT, "name": name, "original": name, "size": len, "sha256": &k.key, "as": "pixels",
        "type": k.kind, "image": true, "exempt": false, "charged": 0_i64, "technical": technical,
        "created": mongodb::bson::DateTime::now(), "uploading": true,
    };
    let id = insert(&c, &mut f).await?;
    finish(&c, &id, &k.key, len, Bytes::Here(&k.bytes), None).await.ok()?;
    Some(id)
}

/// A text the site made for a post of `owner`'s (its `settings.bni`):
/// theirs, taking none of their room. Its id.
pub async fn keep_text(owner: &str, name: &str, bytes: &[u8]) -> Option<String> {
    let (c, len, sha) = (files()?, bytes.len() as i64, sha_hex(bytes));
    let mut f = doc! {
        "owner": owner, "name": name, "original": name, "size": len, "sha256": &sha, "as": "file",
        "type": "application/octet-stream", "image": false, "exempt": false, "charged": 0_i64,
        "created": mongodb::bson::DateTime::now(), "uploading": true,
    };
    let id = insert(&c, &mut f).await?;
    finish(&c, &id, &sha, len, Bytes::Here(bytes), None).await.ok()?;
    Some(id)
}

/// What the model's file `id` was found to wear (packs.rs), kept on it.
pub async fn wear(id: &str, slots: &[crate::assets::Slot]) {
    if let Some(c) = files() {
        let _ = c.update_one(doc! { "_id": id }, doc! { "$set": { "slots": slots.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>() } }).await;
    }
}

/// A file's record written (not finished: `uploading`), with a new id
/// (again if it were taken): its id. Every file's (`upload`, `keep_made`).
async fn insert(c: &mongodb::Collection<Document>, f: &mut Document) -> Option<String> {
    for _ in 0..4 {
        f.insert("_id", new_id());
        match c.insert_one(&*f).await {
            Ok(_) => return f.get_str("_id").ok().map(String::from),
            Err(e) if matches!(*e.kind, mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(ref w)) if w.code == 11000) => continue,
            Err(_) => return None,
        }
    }
    None
}

/// A file's bytes: written aside (moved to its blob) or here.
enum Bytes<'a> {
    Aside(&'a std::path::Path),
    Here(&'a [u8]),
}

/// A recorded file (`insert`) finished: its id in its blob's, its bytes
/// put there (a blob's bytes there already kept: the same bytes, or the
/// same picture's or texture's, whose key is its pixels), an asset's
/// record, then `uploading` gone. Anything failing: undone (the record,
/// its id in the blob's, the bytes aside) and why; a reboot between any
/// two steps: `repair` undoes it. Every file's (`upload`, `keep_made`).
async fn finish(c: &mongodb::Collection<Document>, id: &str, sha: &str, len: i64, bytes: Bytes<'_>, asset_record: Option<Document>) -> Result<(), &'static str> {
    let aside = match bytes {
        Bytes::Aside(p) => Some(p),
        Bytes::Here(_) => None,
    };
    let undo = async |why: &'static str| {
        if let Some(p) = aside {
            let _ = tokio::fs::remove_file(p).await;
        }
        let _ = c.delete_one(doc! { "_id": id }).await;
        release(id, sha).await;
        Err(why)
    };
    let Some(b) = blobs() else { return undo("no database").await };
    let done: Result<(), &'static str> = async {
        let _lock = disk().lock().await;
        let dest = path_of(sha);
        let kept = tokio::fs::metadata(&dest).await.is_ok();
        let new = if kept {
            doc! { "$addToSet": { "files": id }, "$setOnInsert": { "short": new_id(), "size": len } }
        } else {
            doc! { "$addToSet": { "files": id }, "$set": { "size": len }, "$setOnInsert": { "short": new_id() } }
        };
        b.update_one(doc! { "_id": sha }, new).upsert(true).await.map_err(|_| "the database")?;
        if kept {
            if let Some(p) = aside {
                let _ = tokio::fs::remove_file(p).await;
            }
        } else {
            tokio::fs::create_dir_all(dest.parent().ok_or("the disk")?).await.map_err(|_| "the disk")?;
            match bytes {
                Bytes::Aside(p) => tokio::fs::rename(p, &dest).await.map_err(|_| "the disk")?,
                Bytes::Here(b) => tokio::fs::write(&dest, b).await.map_err(|_| "the disk")?,
            }
        }
        if let Some(r) = asset_record
            && !crate::assets::keep(r).await
        {
            return Err("the database");
        }
        Ok(())
    }
    .await;
    if let Err(why) = done {
        return undo(why).await;
    }
    if c.update_one(doc! { "_id": id }, doc! { "$unset": { "uploading": "" } }).await.is_err() {
        return undo("the database").await;
    }
    Ok(())
}

/// Whether the site has these bytes: a file of them not gone (one being
/// uploaded too).
async fn have(sha: &str) -> bool {
    let Some(c) = files() else { return false };
    c.find_one(doc! { "sha256": sha, "gone": { "$ne": true } }).await.is_ok_and(|f| f.is_some())
}

pub fn is_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The file `id` has these bytes no more (made again: nothing); a blob
/// of no files gone, and its bytes.
pub async fn release(id: &str, sha: &str) {
    let Some(b) = blobs() else { return };
    let _lock = disk().lock().await;
    if b.update_one(doc! { "_id": sha }, doc! { "$pull": { "files": id } }).await.is_ok() {
        drop_empty(&b, sha).await;
    }
}

/// A model's bytes kept anew by another key (assets.rs `start`): the
/// bytes written, their blob and asset, its files moved to them (dressed
/// in `slots`), then the old ones gone. Broken off between any two:
/// the old asset is still there, and it's done again.
pub async fn rekey(old: &str, made: crate::assets::Made, slots: &[crate::assets::Slot]) -> Result<(), &'static str> {
    let (Some(c), Some(b)) = (files(), blobs()) else { return Err("no database") };
    // (No lock: at start only, nothing else writes.)
    let (sha, len) = (made.key.clone(), made.bytes.len() as i64);
    if sha != old {
        let dest = path_of(&sha);
        tokio::fs::create_dir_all(dest.parent().ok_or("the disk")?).await.map_err(|_| "the disk")?;
        tokio::fs::write(&dest, &made.bytes).await.map_err(|_| "the disk")?;
    }
    let ids: Vec<String> = c.distinct("_id", doc! { "sha256": old }).await.map_err(|_| "the database")?.iter().filter_map(Bson::as_str).map(String::from).collect();
    b.update_one(doc! { "_id": &sha }, doc! { "$addToSet": { "files": { "$each": &ids } }, "$setOnInsert": { "short": new_id(), "size": len } }).upsert(true).await.map_err(|_| "the database")?;
    if !crate::assets::keep(made.record).await {
        return Err("the database");
    }
    let worn: Vec<Bson> = slots.iter().map(|s| Bson::Document(s.doc())).collect();
    c.update_many(doc! { "sha256": old }, doc! { "$set": { "sha256": &sha, "size": len, "slots": worn } }).await.map_err(|_| "the database")?;
    if sha != old {
        b.delete_one(doc! { "_id": old }).await.map_err(|_| "the database")?;
        let _ = tokio::fs::remove_file(path_of(old)).await;
        crate::derived::forget(old).await;
        crate::assets::forget(old).await;
    }
    Ok(())
}

/// A blob of no files: its record, then its bytes (the lock held); an
/// asset something's made of (assets.rs `used`) stays, its file the
/// site's now (`kept`: no one's room) till nothing is (`repair`).
async fn drop_empty(b: &mongodb::Collection<Document>, sha: &str) {
    let Ok(Some(blob)) = b.find_one(doc! { "_id": sha, "files": { "$size": 0 } }).await else { return };
    if let Some(a) = crate::assets::record(sha).await
        && crate::assets::used(sha).await
        && let Some(c) = files()
    {
        let name = format!("{}.{}", &sha[..12], a.get_str("ext").unwrap_or("blp"));
        let mut f = doc! {
            "owner": FILE_BOT, "name": &name, "original": &name, "size": blob.get_i64("size").unwrap_or(0), "sha256": sha, "as": "asset",
            "type": "application/octet-stream", "image": false, "exempt": true, "charged": 0_i64, "kept": true, "created": mongodb::bson::DateTime::now(),
        };
        if crate::game_files::path(sha).is_some() {
            f.insert("game", true);
        }
        if let Some(id) = insert(&c, &mut f).await {
            let _ = b.update_one(doc! { "_id": sha }, doc! { "$addToSet": { "files": id } }).await;
        }
        return;
    }
    if b.delete_one(doc! { "_id": sha, "files": { "$size": 0 } }).await.is_ok_and(|r| r.deleted_count == 1) {
        let _ = tokio::fs::remove_file(path_of(sha)).await;
        crate::derived::forget(sha).await;
        crate::assets::forget(sha).await;
    }
}

/// GET /api/files: the signed-in user's files (newest first), what they
/// use and the limits (the server's use too, for whoever sets limits);
/// with `map` (a map's post) and `version`: what that version's upload
/// frees (`freed`: the versions it'd replace, counted no more).
pub async fn mine(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = files() else { return Reply::error(503, "no database") };
    let list: Vec<Document> = match c.find(doc! { "owner": &user.id, "gone": { "$ne": true }, "uploading": { "$ne": true } }).sort(doc! { "created": -1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut v = json!({
        "files": list.iter().map(json).collect::<Vec<_>>(),
        "used": used(Some(&user.id)).await,
        "limits": limits().await,
    });
    if user.can(Right::Limits) {
        v["total_used"] = json!(used(None).await);
    }
    if let (Some(map), Some(version)) = (req.query("map"), req.query("version").and_then(|v| semver::Version::parse(&v).ok())) {
        v["freed"] = json!(freed(&user.id, &map, &version).await);
    }

    Reply::json(200, v.to_string())
}

/// DELETE /api/files/<id>: the owner's, or anyone's by the right to.
pub async fn delete(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = files().filter(|_| is_id(id)) else { return Reply::error(404, "no such file") };
    let mut filter = doc! { "_id": id };
    if !user.can(Right::Files) {
        filter.insert("owner", &user.id);
    }
    let Ok(Some(f)) = c.find_one(filter).await else { return Reply::error(404, "no such file of yours") };
    // A version: what it replaced to be settled again without it (marked
    // first: a reboot after, and `repair` settles it).
    let owner = f.get_str("owner").unwrap_or_default().to_string();
    let map = match f.get_str("map") {
        Ok(m) => Some(m.to_string()),
        Err(_) => crate::posts::map_of_file(id).await,
    };
    match &map {
        Some(m) if f.contains_key("version") => {
            let _ = c.update_many(doc! { "replaced_by": id }, doc! { "$unset": { "replaced_by": "", "replaced": "" }, "$set": { "settle": m } }).await;
        }
        _ => {
            let _ = c.update_many(doc! { "replaced_by": id, "gone": { "$ne": true } }, doc! { "$unset": { "replaced_by": "", "replaced": "" } }).await;
        }
    }
    if c.delete_one(doc! { "_id": id }).await.is_err() {
        return Reply::error(500, "the database");
    }
    // Its id in the blob's (a reboot before: `repair` pulls it).
    if let Ok(sha) = f.get_str("sha256") {
        release(id, sha).await;
    }
    // Cloudflare's copy of it gone too (an image's kept a year).
    if let (Some(host), Some(url)) = (req.header("host"), json(&f)["url"].as_str()) {
        tokio::spawn(purge(vec![format!("https://{host}{url}")]));
    }
    if let Some(m) = &map {
        settle(&owner, m).await;
    }
    // Posts keep their texts (a <files> naming it shows nothing of it).
    if let Some(p) = crate::db() {
        let posts = p.collection::<Document>("post");
        let _ = posts.update_many(doc! { "files": id }, doc! { "$pull": { "files": id } }).await;
        for k in ["preview", "minimap"] {
            let _ = posts.update_many(doc! { k: id }, doc! { "$unset": { k: "" } }).await;
        }
    }
    Reply::json(200, "null".into())
}

/// PUT /api/files/<id> (JSON `{exempt}`, the right `Files`: counted in
/// its owner's limit or not; `{game}`, the right `GameFiles`: the game's
/// file, shown and never given, or not).
pub async fn set_flags(req: &Req, id: &str) -> Reply {
    #[derive(Deserialize)]
    struct Set {
        exempt: Option<bool>,
        game: Option<bool>,
    }
    let Ok(s) = serde_json::from_slice::<Set>(&req.body) else { return Reply::error(400, "{exempt} or {game}") };
    let mut set = doc! {};
    for (value, key, right) in [(s.exempt, "exempt", Right::Files), (s.game, "game", Right::GameFiles)] {
        if let Some(v) = value {
            if let Err(r) = crate::roles::need(req, right).await {
                return r;
            }
            set.insert(key, v);
        }
    }
    if set.is_empty() {
        return Reply::error(400, "{exempt} or {game}");
    }
    let Some(c) = files().filter(|_| is_id(id)) else { return Reply::error(404, "no such file") };
    match c.find_one_and_update(doc! { "_id": id }, doc! { "$set": set }).return_document(mongodb::options::ReturnDocument::After).await {
        Ok(Some(f)) => Reply::json(200, json(&f).to_string()),
        _ => Reply::error(404, "no such file"),
    }
}

/// GET /api/limits: the limits (and for whoever sets them, the server's
/// use, and its files by what they are: `kinds`); PUT (the right `Limits`; JSON, in bytes): them changed.
pub async fn get_limits(req: &Req) -> Reply {
    let mut v = json!(limits().await);
    if crate::roles::user(req).await.is_some_and(|u| u.can(Right::Limits)) {
        v["total_used"] = json!(used(None).await);
        v["kinds"] = json!(kinds().await);
    }
    Reply::json(200, v.to_string())
}

pub async fn set_limits(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Limits).await {
        return r;
    }
    let Ok(l) = serde_json::from_slice::<Limits>(&req.body) else { return Reply::error(400, "{user, total, file, image} in bytes") };
    if [l.user, l.total, l.file, l.image].iter().any(|&x| x < 0) || l.file > REQUEST_MAX || l.image > REQUEST_MAX {
        return Reply::error(400, "a file and an image: 100 MB at most (Cloudflare's)");
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let set = doc! { "user": l.user, "total": l.total, "file": l.file, "image": l.image };
    match db.collection::<Document>("settings").update_one(doc! { "_id": "limits" }, doc! { "$set": set }).upsert(true).await {
        Ok(_) => Reply::json(200, json!(l).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// GET /files/<id>/<name>: the file (an image shown, the rest a
/// download); kept for ever (an id's bytes never change).
pub async fn serve(path: &str) -> Reply {
    let id = path.split('/').next().unwrap_or("");
    let Some(c) = files().filter(|_| is_id(id)) else { return Reply::new(404, "text/plain", "") };
    let Ok(Some(f)) = c.find_one(doc! { "_id": id, "uploading": { "$ne": true } }).await else { return Reply::new(404, "text/plain", "") };
    // A replaced version: to the newest (asked again each time).
    if f.contains_key("replaced_by") {
        let Some(n) = newest(f).await else { return Reply::new(404, "text/plain", "") };
        let name: String = form_urlencoded::byte_serialize(n.get_str("name").unwrap_or("file").as_bytes()).collect::<String>().replace('+', "%20");
        return Reply::redirect(&format!("/files/{}/{name}", n.get_str("_id").unwrap_or("")));
    }
    // The game's: never given (each has it in their own game).
    if f.get_bool("game").unwrap_or(false) {
        return Reply::new(403, "text/plain", "the game's file: in your own Warcraft III").header("Cache-Control", "no-store".into());
    }
    let (Ok(sha), Ok(kind)) = (f.get_str("sha256"), f.get_str("type")) else { return Reply::new(404, "text/plain", "") };
    // Access closed (closed.rs): kept, given to no one.
    if crate::closed::is(sha).await {
        return crate::closed::reply();
    }
    // Out of a map, its author not known: shown, never given.
    if f.get_bool("kept").unwrap_or(false) && crate::map_files::shut(sha).await {
        return crate::map_files::reply();
    }
    // A model of the store (kept without paths): those of this upload written in.
    let given = if f.contains_key("slots") {
        let (at, slots) = (path_of(sha), crate::assets::slots_of(&f));
        tokio::task::spawn_blocking(move || std::fs::read(at).ok().and_then(|b| crate::assets::given(&b, &slots))).await.ok().flatten()
    } else {
        None
    };
    let Ok(file) = tokio::fs::File::open(path_of(sha)).await else { return Reply::new(404, "text/plain", "") };
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let name = f.get_str("name").unwrap_or("file");
    let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
    let image = f.get_bool("image").unwrap_or(false);
    // An image's bytes are its address's for ever; a version's address
    // may lead on to a newer one: asked again.
    let cache = if image { "public, max-age=31536000, immutable" } else { "no-cache" };
    let reply = match given {
        Some(bytes) => Reply::new(200, kind, bytes),
        None => Reply::file(kind, file, len),
    };
    reply
        .header("Content-Disposition", format!("{}; filename*=UTF-8''{enc}", if image { "inline" } else { "attachment" }))
        .header("Cache-Control", cache.into())
        .header("Content-Security-Policy", "default-src 'none'; sandbox".into())
}

/// The most files a post has (a pack's, with its folders).
pub const POST_FILES: usize = 300;

/// Files a post may have: ids of the poster's own (an admin's: anyone's).
pub async fn for_post(ids: &[String], user: &crate::roles::User) -> Result<Vec<String>, Reply> {
    let mut list: Vec<String> = ids.iter().filter(|i| is_id(i)).cloned().collect();
    list.sort();
    list.dedup();
    if list.len() != ids.len() || list.len() > POST_FILES {
        return Err(Reply::error(400, &format!("up to {POST_FILES} files")));
    }
    let found = by_ids(&list).await;
    // Theirs, or the site's technical ones (their map's pictures it made).
    let ok = found.len() == list.len() && (user.can(Right::Files) || found.iter().all(|f| f.get_str("owner") == Ok(user.id.as_str()) || (f.get_str("owner") == Ok(FILE_BOT) && f.contains_key("technical"))));
    if !ok {
        return Err(Reply::error(400, "a file isn't there or isn't yours"));
    }
    Ok(list)
}

/// A post's picture (a map's preview or minimap): one image of the
/// poster's or a technical one of the site's (an admin's: anyone's).
pub async fn picture(id: &str, user: &crate::roles::User) -> Result<String, Reply> {
    let ids = for_post(&[id.to_string()], user).await?;
    let found = by_ids(&ids).await;
    if !found.first().is_some_and(|f| f.get_bool("image").unwrap_or(false)) {
        return Err(Reply::error(400, "a picture is an image"));
    }
    Ok(ids[0].clone())
}

/// Files' JSON in the order of `ids` (the ones still there); a replaced
/// version with its newest (`latest`).
pub async fn json_of(ids: &[Bson]) -> Vec<Value> {
    let ids: Vec<String> = ids.iter().filter_map(Bson::as_str).map(String::from).collect();
    let found = by_ids(&ids).await;
    // Access closed (closed.rs): shown, never given.
    let shas: Vec<String> = found.iter().filter_map(|f| f.get_str("sha256").ok().map(String::from)).collect();
    let shut = crate::closed::of(&shas).await;
    let mut out = Vec::new();
    for f in ids.iter().filter_map(|id| found.iter().find(|f| f.get_str("_id").ok() == Some(id.as_str()))) {
        let mut j = json(f);
        j["closed"] = f.get_str("sha256").is_ok_and(|s| shut.contains(s)).into();
        if f.contains_key("replaced_by")
            && let Some(n) = newest(f.clone()).await
        {
            j["latest"] = json(&n);
        }
        out.push(j);
    }
    out
}

/// Cloudflare's copies of these URLs dropped: `CLOUDFLARE_ZONE_ID`, and
/// `CLOUDFLARE_TOKEN` a token that may purge that zone's cache (without
/// them nothing: no Cloudflare in front).
pub async fn purge(urls: Vec<String>) {
    let (Ok(zone), Ok(token)) = (std::env::var("CLOUDFLARE_ZONE_ID"), std::env::var("CLOUDFLARE_TOKEN")) else { return };
    let sent = reqwest::Client::new()
        .post(format!("https://api.cloudflare.com/client/v4/zones/{zone}/purge_cache"))
        .bearer_auth(token)
        .json(&json!({ "files": &urls }))
        .send()
        .await;
    match sent {
        Ok(r) if r.status().is_success() => println!("[files] Cloudflare's copies dropped: {}", urls.join(" ")),
        Ok(r) => eprintln!("[files] Cloudflare's copies not dropped ({}): {}", r.status(), r.text().await.unwrap_or_default().chars().take(300).collect::<String>()),
        Err(e) => eprintln!("[files] Cloudflare's copies not dropped: {e}"),
    }
}

/// At start, then every hour: what a reboot left half done finished
/// (each step made again changes nothing), replaced versions' bytes gone
/// [`KEEP_DAYS`] after (their records kept: the links lead on).
pub async fn repair() {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let (Some(c), Some(b)) = (files(), blobs()) else { continue };
        let ago = |ms: i64| mongodb::bson::DateTime::from_millis(mongodb::bson::DateTime::now().timestamp_millis() - ms);
        let found = async |filter: Document| -> Vec<Document> {
            match c.find(filter).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            }
        };
        // Uploads not finished: undone (their ids pulled below).
        for f in found(doc! { "uploading": true, "created": { "$lte": ago(3_600_000) } }).await {
            if let Ok(id) = f.get_str("_id")
                && c.delete_one(doc! { "_id": id, "uploading": true }).await.is_ok_and(|r| r.deleted_count == 1)
            {
                println!("[files] {id}: an upload not finished, undone");
            }
        }
        // Maps left to settle.
        let mut maps: Vec<(String, String)> = found(doc! { "settle": { "$exists": true }, "uploading": { "$ne": true } })
            .await
            .iter()
            .filter_map(|f| Some((f.get_str("owner").ok()?.to_string(), f.get_str("settle").ok()?.to_string())))
            .collect();
        maps.sort();
        maps.dedup();
        for (owner, map) in maps {
            settle(&owner, &map).await;
            println!("[files] map {map}: its versions settled");
        }
        // Replaced versions: their bytes, then `gone`.
        for f in found(doc! { "replaced": { "$lte": ago(KEEP_DAYS * 86_400_000) }, "gone": { "$ne": true } }).await {
            let (Ok(id), Ok(sha)) = (f.get_str("_id"), f.get_str("sha256")) else { continue };
            release(id, sha).await;
            if c.update_one(doc! { "_id": id }, doc! { "$set": { "gone": true } }).await.is_ok() {
                println!("[files] {id}: replaced {KEEP_DAYS} days ago, its bytes gone");
            }
        }
        // Maps uploaded before their assets were read (`map_assets`).
        for f in found(doc! { "asset_keys": { "$exists": false }, "gone": { "$ne": true }, "uploading": { "$ne": true }, "name": { "$regex": "\\.w3[xm]$", "$options": "i" } }).await {
            let (Ok(id), Ok(sha), Ok(name)) = (f.get_str("_id"), f.get_str("sha256"), f.get_str("name")) else { continue };
            let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            if let Some(keys) = map_assets(&ext, &path_of(sha)).await {
                let _ = c.update_one(doc! { "_id": id }, doc! { "$set": { "asset_keys": &keys } }).await;
                println!("[files] {id}: its map's assets read ({})", keys.len());
            }
        }
        // Assets kept for what was made of them, nothing is any more: gone.
        for f in found(doc! { "kept": true }).await {
            let (Ok(id), Ok(sha)) = (f.get_str("_id"), f.get_str("sha256")) else { continue };
            if crate::assets::used_by_posts(sha).await {
                continue;
            }
            // Its post gone, a map has it still: the map's alone again.
            // (The game's: the game's still.)
            if crate::map_files::has(sha).await {
                if crate::game_files::path(sha).is_none() {
                    crate::assets::from_map(&[sha.to_string()], true).await;
                }
                continue;
            }
            if c.delete_one(doc! { "_id": id }).await.is_ok() {
                release(id, sha).await;
                println!("[files] {id}: an asset nothing is made of any more, gone");
            }
        }
        // Blobs: ids of files not there (or gone) pulled; a blob of none gone.
        let all: Vec<Document> = match b.find(doc! {}).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => continue,
        };
        for blob in all {
            let Ok(sha) = blob.get_str("_id") else { continue };
            let ids: Vec<&str> = blob.get_array("files").map(|a| a.iter().filter_map(Bson::as_str).collect()).unwrap_or_default();
            let live: Vec<String> = found(doc! { "_id": { "$in": &ids }, "gone": { "$ne": true } }).await.iter().filter_map(|f| f.get_str("_id").ok().map(String::from)).collect();
            let stale: Vec<&str> = ids.iter().copied().filter(|i| !live.iter().any(|l| l == i)).collect();
            let _lock = disk().lock().await;
            if !stale.is_empty() {
                let _ = b.update_one(doc! { "_id": sha }, doc! { "$pullAll": { "files": &stale } }).await;
                println!("[files] {sha}: {} files not there let go", stale.len());
            }
            drop_empty(&b, sha).await;
        }
        // What was made of the bytes (derived.rs: its own); assets of none.
        crate::derived::sweep().await;
        crate::assets::repair().await;
        // On disk: bytes of no blob gone; `tmp` a day old gone.
        let Ok(mut dirs) = tokio::fs::read_dir(dir()).await else { continue };
        while let Ok(Some(d)) = dirs.next_entry().await {
            if d.file_name() == "derived" {
                continue;
            }
            let tmp = d.file_name() == "tmp";
            let Ok(mut list) = tokio::fs::read_dir(d.path()).await else { continue };
            while let Ok(Some(e)) = list.next_entry().await {
                let name = e.file_name().to_string_lossy().into_owned();
                if tmp {
                    let old = e.metadata().await.ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 86_400);
                    if old {
                        let _ = tokio::fs::remove_file(e.path()).await;
                    }
                    continue;
                }
                let _lock = disk().lock().await;
                if b.find_one(doc! { "_id": &name }).await.is_ok_and(|x| x.is_none()) {
                    let _ = tokio::fs::remove_file(e.path()).await;
                    println!("[files] {name}: bytes of no file, gone");
                }
            }
        }
    }
}

/// The indexes the queries use (made once at start).
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("file");
    for keys in [doc! { "owner": 1, "created": -1 }, doc! { "replaced_by": 1 }, doc! { "replaced": 1 }, doc! { "sha256": 1 }, doc! { "slots.key": 1 }, doc! { "asset_keys": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    let unique = mongodb::options::IndexOptions::builder().unique(true).sparse(true).build();
    db.collection::<Document>("blob").create_index(mongodb::IndexModel::builder().keys(doc! { "short": 1 }).options(unique).build()).await?;
    // The technical files' owner (`FILE_BOT`), there.
    let bot = doc! { "username": "file-bot", "global_name": "File bot", "bot": true, "joined": mongodb::bson::DateTime::now() };
    db.collection::<Document>("user").update_one(doc! { "_id": FILE_BOT }, doc! { "$setOnInsert": bot }).upsert(true).await?;
    Ok(())
}

/// A blob's short id (the addresses of what's made of it, derived.rs).
pub async fn short_of(sha: &str) -> Option<String> {
    blobs()?.find_one(doc! { "_id": sha }).await.ok()??.get_str("short").ok().map(String::from)
}

/// Whether `new` bytes more leave free `percent` of the server's space
/// (what the site keeps by itself never takes the last of it).
pub async fn room_for(new: i64, percent: i64) -> bool {
    used(None).await + new <= limits().await.total / 100 * (100 - percent)
}

/// An asset out of a map (map_files.rs): its name, its key, its bytes and
/// how many they are, its record (assets.rs).
pub struct OfMap {
    pub name: String,
    pub key: String,
    pub len: i64,
    pub at: PathBuf,
    pub record: Document,
}

/// Files kept at once ([`keep_of_map`]), writes in flight.
const OF_MAP: usize = 100;
const WRITES: usize = 16;

/// What each of `all` gives, [`WRITES`] of them going at a time.
async fn together<F: Future>(all: Vec<F>) -> Vec<F::Output> {
    use futures_util::StreamExt;
    futures_util::stream::iter(all).buffer_unordered(WRITES).collect().await
}

/// What a map has: the site's, nobody's uploads, in no one's limit
/// (`kept`: there while something's made of them). What the site has
/// already: only its asset's record looked after. The steps are an
/// upload's (`insert`, `finish`), many at once: a map has a thousand, and
/// one by one it took a minute. The game's own among them (`game`) is
/// that: seen, never given out, and not what "only maps have".
pub async fn keep_of_map(list: Vec<OfMap>) -> Result<(), String> {
    let (Some(c), Some(b)) = (files(), blobs()) else { return Err("no database".into()) };
    let said = |e: mongodb::error::Error| e.to_string();
    let keys: Vec<&str> = list.iter().map(|m| m.key.as_str()).collect();
    let mut here = std::collections::HashSet::new();
    for some in keys.chunks(1000) {
        here.extend(c.distinct("sha256", doc! { "sha256": { "$in": some }, "gone": { "$ne": true } }).await.map_err(said)?.iter().filter_map(Bson::as_str).map(String::from));
    }
    let record = |m: &OfMap| {
        let mut r = m.record.clone();
        if crate::game_files::path(&m.key).is_none() {
            r.insert("from_map", true);
        }
        r
    };
    let (old, new): (Vec<&OfMap>, Vec<&OfMap>) = list.iter().partition(|m| here.contains(&m.key));
    if together(old.iter().map(|m| crate::assets::keep(record(m))).collect()).await.contains(&false) {
        return Err("the database".into());
    }
    for some in new.chunks(OF_MAP) {
        let now = mongodb::bson::DateTime::now();
        let ids: Vec<String> = some.iter().map(|_| new_id()).collect();
        let records = some.iter().zip(&ids).map(|(m, id)| {
            let mut f = doc! {
                "_id": id, "owner": FILE_BOT, "name": &m.name, "original": &m.name, "size": m.len, "sha256": &m.key, "as": "asset",
                "type": "application/octet-stream", "image": false, "exempt": true, "charged": 0_i64, "kept": true, "created": now, "uploading": true,
            };
            if crate::game_files::path(&m.key).is_some() {
                f.insert("game", true);
            }
            f
        });
        c.insert_many(records).await.map_err(said)?;
        {
            let _lock = disk().lock().await;
            let blobbed = some.iter().zip(&ids).map(|(m, id)| {
                let held = doc! { "$addToSet": { "files": id }, "$set": { "size": m.len }, "$setOnInsert": { "short": new_id() } };
                b.update_one(doc! { "_id": &m.key }, held).upsert(true).into_future()
            });
            let blobbed = together(blobbed.collect()).await;
            for r in blobbed {
                r.map_err(said)?;
            }
            for m in some {
                let dest = path_of(&m.key);
                if tokio::fs::metadata(&dest).await.is_ok() {
                    continue;
                }
                let put = async {
                    tokio::fs::create_dir_all(dest.parent().unwrap_or(&dest)).await?;
                    tokio::fs::rename(&m.at, &dest).await
                };
                put.await.map_err(|e| format!("the disk: {e}"))?;
            }
        }
        if together(some.iter().map(|m| crate::assets::keep(record(m))).collect()).await.contains(&false) {
            return Err("the database".into());
        }
        c.update_many(doc! { "_id": { "$in": &ids } }, doc! { "$unset": { "uploading": "" } }).await.map_err(said)?;
    }
    Ok(())
}

/// A file of `owner`'s made of an asset the site keeps, for a post of
/// theirs (map_files.rs `take`): in no one's limit, the bytes are here.
/// One of theirs that's the same already: that one. Its id.
pub async fn take_kept(owner: &str, name: &str, key: &str, slots: Option<&[crate::assets::Slot]>) -> Option<String> {
    let c = files()?;
    let worn = slots.map(|s| s.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>());
    let mut same = doc! { "owner": owner, "sha256": key, "as": "asset", "gone": { "$ne": true }, "uploading": { "$ne": true } };
    if let Some(w) = &worn {
        same.insert("slots", w);
    }
    if let Some(f) = c.find_one(same).await.ok()? {
        return f.get_str("_id").ok().map(String::from);
    }
    // (Read, not moved: they stay where they are.)
    let bytes = tokio::fs::read(path_of(key)).await.ok()?;
    let len = bytes.len() as i64;
    let mut f = doc! {
        "owner": owner, "name": name, "original": name, "size": len, "sha256": key, "as": "asset",
        "type": "application/octet-stream", "image": false, "exempt": false, "charged": 0_i64,
        "created": mongodb::bson::DateTime::now(), "uploading": true,
    };
    if let Some(w) = worn {
        f.insert("slots", w);
    }
    let id = insert(&c, &mut f).await?;
    finish(&c, &id, key, len, Bytes::Here(&bytes), None).await.ok()?;
    Some(id)
}

/// The bytes a blob's short id names.
pub async fn sha_of_short(short: &str) -> Option<String> {
    blobs()?.find_one(doc! { "short": short }).await.ok()??.get_str("_id").ok().map(String::from)
}

#[cfg(test)]
#[path = "files.test.rs"]
mod tests;
