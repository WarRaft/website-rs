//! Files: uploaded by a user (from VS Code, the WarRaft extension: maps,
//! models ...; from the site: images in posts), kept on disk by their
//! SHA-256 (`FILES_DIR/<2>/<sha>`: the same bytes once), described in
//! Mongo (`file`: the owner, the name, the size, the type, a version).
//!
//! Limits (Discord's way; `settings` `limits`, the superadmin's to
//! change): a user's files together (`user`), the server's (`total`), a
//! file (`file`; Cloudflare passes 100 MB at most), an image (`image`).
//! A file an admin marks `exempt` isn't counted in its owner's limit
//! (still in the server's).
//!
//! Served at `/files/<id>/<name>`: an image as itself, anything else as
//! a download (never a page of this site: a file's HTML can't run here).

use crate::http::{Reply, Req};
use crate::roles::Right;
use futures_util::TryStreamExt;
use http_body_util::BodyExt;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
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

/// The kinds of files taken (by the name's extension): Warcraft III's,
/// images, sounds, archives, text.
const EXTENSIONS: &[&str] = &[
    "w3x", "w3m", "w3n", "mpq", "mdx", "mdl", "blp", "tga", "dds", "png", "jpg", "jpeg", "gif", "webp", "wav", "mp3", "flac", "ogg", "zip", "7z", "rar", "j", "lua", "ai", "slk", "txt", "fdf", "toc",
    "w3g", "md",
];

/// Where the files are: `FILES_DIR`, else `files` here.
fn dir() -> PathBuf {
    std::env::var("FILES_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("files"))
}

fn path_of(sha: &str) -> PathBuf {
    dir().join(&sha[..2]).join(sha)
}

fn files() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("file"))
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

/// Bytes counted: a user's (not exempt), or every file's (`None`).
async fn used(owner: Option<&str>) -> i64 {
    let Some(c) = files() else { return 0 };
    let filter = match owner {
        Some(o) => doc! { "owner": o, "exempt": { "$ne": true } },
        None => doc! {},
    };
    let pipeline = [doc! { "$match": filter }, doc! { "$group": { "_id": null, "n": { "$sum": "$size" } } }];
    let Ok(cur) = c.aggregate(pipeline).await else { return 0 };
    let list: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    list.first().and_then(|d| d.get_i64("n").ok().or_else(|| d.get_i32("n").ok().map(i64::from))).unwrap_or(0)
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
    let id = f.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
    let name = f.get_str("name").unwrap_or("file");
    let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
    json!({
        "id": id,
        "name": name,
        "size": f.get_i64("size").unwrap_or(0),
        "type": f.get_str("type").unwrap_or("application/octet-stream"),
        "image": f.get_bool("image").unwrap_or(false),
        "exempt": f.get_bool("exempt").unwrap_or(false),
        "version": f.get_str("version").ok(),
        "owner": f.get_str("owner").unwrap_or(""),
        "created": f.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
        "url": format!("/files/{id}/{enc}"),
    })
}

/// The files of these ids (the ones there), by id.
pub async fn by_ids(ids: &[ObjectId]) -> Vec<Document> {
    let Some(c) = files() else { return Vec::new() };
    match c.find(doc! { "_id": { "$in": ids } }).await {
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
/// file, `X-Name` its name, `X-Version` a version (optional; both
/// percent-encoded), `Content-Length` its size. The file's JSON.
pub async fn upload(req: &Req, body: hyper::body::Incoming) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = files() else { return Reply::error(503, "no database") };
    let Some(name) = header_text(req, "x-name").filter(|n| n.chars().count() <= NAME_MAX && !n.contains(['/', '\\', '\0'])) else {
        return Reply::error(400, "X-Name: the file's name (up to 128 characters)");
    };
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Reply::error(415, &format!("files taken: {}", EXTENSIONS.join(", ")));
    }
    let version = header_text(req, "x-version");
    if version.as_ref().is_some_and(|v| v.chars().count() > VERSION_MAX) {
        return Reply::error(400, "a version: up to 32 characters");
    }
    let Some(len) = req.header("content-length").and_then(|l| l.parse::<i64>().ok()).filter(|&l| l > 0) else {
        return Reply::error(411, "Content-Length");
    };
    let l = limits().await;
    let image_ext = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
    let max = if image_ext { l.image } else { l.file }.min(REQUEST_MAX);
    if len > max {
        return Reply::error(413, &format!("too big: {} MB at most", max / MB));
    }
    let mine = used(Some(&user)).await;
    if mine + len > l.user {
        return Reply::error(413, &format!("your files would be over your {} MB ({} MB used)", l.user / MB, mine / MB));
    }
    if used(None).await + len > l.total {
        return Reply::error(507, "the server's space is full");
    }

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
    let (sha, head) = match result {
        Ok(x) => x,
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Reply::error(400, e);
        }
    };
    // An image is what its bytes say (a .png that isn't one: a file).
    let kind = image_type(&head).filter(|_| image_ext);
    if image_ext && kind.is_none() {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Reply::error(415, "not an image (PNG, JPEG, GIF, WebP)");
    }
    let dest = path_of(&sha);
    let _ = tokio::fs::create_dir_all(dest.parent().unwrap()).await;
    if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&tmp).await;
    } else if tokio::fs::rename(&tmp, &dest).await.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Reply::error(500, "the disk");
    }
    let mut f = doc! {
        "owner": &user, "name": &name, "size": len, "sha256": &sha,
        "type": kind.unwrap_or("application/octet-stream"), "image": kind.is_some(), "exempt": false,
    };
    if let Some(v) = version {
        f.insert("version", v);
    }
    match c.insert_one(&f).await {
        Ok(r) => {
            f.insert("_id", r.inserted_id);
            Reply::json(201, json(&f).to_string())
        }
        Err(_) => Reply::error(500, "the database"),
    }
}

/// GET /api/files: the signed-in user's files (newest first), what they
/// use and the limits (the server's use too, for whoever sets limits).
pub async fn mine(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = files() else { return Reply::error(503, "no database") };
    let list: Vec<Document> = match c.find(doc! { "owner": &user.id }).sort(doc! { "_id": -1 }).await {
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
    Reply::json(200, v.to_string())
}

/// DELETE /api/files/<id>: the owner's, or anyone's by the right to.
pub async fn delete(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let (Some(c), Ok(id)) = (files(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such file") };
    let mut filter = doc! { "_id": id };
    if !user.can(Right::Files) {
        filter.insert("owner", &user.id);
    }
    let Ok(Some(f)) = c.find_one_and_delete(filter).await else { return Reply::error(404, "no such file of yours") };
    // The bytes gone if no other file has them.
    if let Ok(sha) = f.get_str("sha256")
        && c.count_documents(doc! { "sha256": sha }).await.ok() == Some(0)
    {
        let _ = tokio::fs::remove_file(path_of(sha)).await;
    }
    if let Some(p) = crate::db() {
        let _ = p.collection::<Document>("post").update_many(doc! { "files": id }, doc! { "$pull": { "files": id } }).await;
    }
    Reply::json(200, "null".into())
}

/// PUT /api/files/<id> (the right `Files`; JSON `{exempt}`): counted in
/// its owner's limit or not.
pub async fn set_exempt(req: &Req, id: &str) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Files).await {
        return r;
    }
    #[derive(Deserialize)]
    struct Set {
        exempt: bool,
    }
    let Ok(s) = serde_json::from_slice::<Set>(&req.body) else { return Reply::error(400, "{exempt}") };
    let (Some(c), Ok(id)) = (files(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such file") };
    match c.find_one_and_update(doc! { "_id": id }, doc! { "$set": { "exempt": s.exempt } }).return_document(mongodb::options::ReturnDocument::After).await {
        Ok(Some(f)) => Reply::json(200, json(&f).to_string()),
        _ => Reply::error(404, "no such file"),
    }
}

/// GET /api/limits: the limits (and for whoever sets them, the server's
/// use); PUT (the right `Limits`; JSON, in bytes): them changed.
pub async fn get_limits(req: &Req) -> Reply {
    let mut v = json!(limits().await);
    if crate::roles::user(req).await.is_some_and(|u| u.can(Right::Limits)) {
        v["total_used"] = json!(used(None).await);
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
    let (Some(c), Ok(id)) = (files(), ObjectId::parse_str(id)) else { return Reply::new(404, "text/plain", "") };
    let Ok(Some(f)) = c.find_one(doc! { "_id": id }).await else { return Reply::new(404, "text/plain", "") };
    let (Ok(sha), Ok(kind)) = (f.get_str("sha256"), f.get_str("type")) else { return Reply::new(404, "text/plain", "") };
    let Ok(file) = tokio::fs::File::open(path_of(sha)).await else { return Reply::new(404, "text/plain", "") };
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let name = f.get_str("name").unwrap_or("file");
    let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
    let image = f.get_bool("image").unwrap_or(false);
    Reply::file(kind, file, len)
        .header("Content-Disposition", format!("{}; filename*=UTF-8''{enc}", if image { "inline" } else { "attachment" }))
        .header("Cache-Control", "public, max-age=31536000, immutable".into())
        .header("Content-Security-Policy", "default-src 'none'; sandbox".into())
}

/// Files a post may have: ids of the poster's own (an admin's: anyone's).
pub async fn for_post(ids: &[String], user: &crate::roles::User) -> Result<Vec<ObjectId>, Reply> {
    let mut list: Vec<ObjectId> = ids.iter().filter_map(|i| ObjectId::parse_str(i).ok()).collect();
    list.sort();
    list.dedup();
    if list.len() != ids.len() || list.len() > 10 {
        return Err(Reply::error(400, "up to 10 files"));
    }
    let found = by_ids(&list).await;
    let ok = found.len() == list.len() && (user.can(Right::Files) || found.iter().all(|f| f.get_str("owner") == Ok(user.id.as_str())));
    if !ok {
        return Err(Reply::error(400, "a file isn't there or isn't yours"));
    }
    Ok(list)
}

/// A post's picture (a map's preview or minimap): one image of the
/// poster's (an admin's: anyone's).
pub async fn picture(id: &str, user: &crate::roles::User) -> Result<ObjectId, Reply> {
    let ids = for_post(&[id.to_string()], user).await?;
    let found = by_ids(&ids).await;
    if !found.first().is_some_and(|f| f.get_bool("image").unwrap_or(false)) {
        return Err(Reply::error(400, "a picture is an image"));
    }
    Ok(ids[0])
}

/// Files' JSON in the order of `ids` (the ones still there).
pub async fn json_of(ids: &[Bson]) -> Vec<Value> {
    let ids: Vec<ObjectId> = ids.iter().filter_map(Bson::as_object_id).collect();
    let found = by_ids(&ids).await;
    ids.iter().filter_map(|id| found.iter().find(|f| f.get_object_id("_id").ok() == Some(*id))).map(json).collect()
}

/// The indexes the queries use (made once at start).
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("file");
    for keys in [doc! { "owner": 1, "_id": -1 }, doc! { "sha256": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    Ok(())
}
