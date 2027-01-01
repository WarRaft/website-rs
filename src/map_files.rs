//! What the site's maps are made of (README "Asset store", "Maps' files"):
//! each map's newest file read once by a worker ([`work`]), its models and
//! textures known by their keys as the store's are (assets.rs), so
//! whatever is in several maps, or in a post too, is one file on the
//! disk, and which maps it's in is only asked by its key.
//!
//! - No post is made of them. What only maps have is the site's (a file
//!   of [`crate::files::FILE_BOT`]'s, `kept`: in nobody's limit), its
//!   asset marked `from_map` till it's in a post; it's gone with the
//!   last map it's in ([`crate::assets::used`]). The game's own file put
//!   in a map is kept too, but as the game's (`game`, no `from_map`).
//! - Who made it isn't known, so it's shown (its picture, the viewer) and
//!   never given ([`shut`]). Who has the right `map_files` sees them all
//!   (`/found`) and makes a post of one ([`take`]); from then on it's the
//!   post's, and its maps lead to it by themselves.
//! - `map_files` holds a map by its bytes' hash (`_id`), so a map in two
//!   posts is read once; those no post has any more go.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use futures_util::TryStreamExt;
use mongodb::bson::{Bson, DateTime, Document, doc, oid::ObjectId};
use serde_json::{Value, json};

use crate::assets::Slot;
use crate::http::{Reply, Req};
use crate::roles::Right;

/// How maps are read ([`crate::map_read`]): another number, and every one
/// is read again.
const V: i32 = 4;
/// The longest a map is read (the biggest takes 15 s), and the most memory.
const READ_MAX: Duration = Duration::from_secs(300);
const MEMORY_KB: u64 = 2 * 1024 * 1024;
/// The server's space left to people's own uploads, of all of it.
const ROOM_LEFT: i64 = 10;
/// Files a page; icons, small and many.
const PAGE: usize = 60;
const ICONS_PAGE: usize = 120;
/// Maps shown for a file.
const MAPS: usize = 200;

fn read_maps() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("map_files"))
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    db.collection::<Document>("map_files").create_index(mongodb::IndexModel::builder().keys(doc! { "keys": 1 }).build()).await?;
    db.collection::<Document>("maps").create_index(mongodb::IndexModel::builder().keys(doc! { "sha": 1 }).build()).await?;
    db.collection::<Document>("asset").create_index(mongodb::IndexModel::builder().keys(doc! { "from_map": 1, "kind": 1 }).build()).await?;
    Ok(())
}

static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// A map's row changed (maps.rs `refresh`): the worker looks.
pub fn wake() {
    WAKE.notify_one();
}

/// Why a map wasn't read: it can't be (kept, not tried again), or not now.
enum Fail {
    Never(String),
    Later(String),
}

/// The worker: the maps not read yet, one at a time; asleep till a map's
/// changed (or an hour: what couldn't be done then).
pub async fn work() {
    let tmp = folder();
    loop {
        // (What a reboot left.)
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        if let Err(e) = all(&tmp).await {
            eprintln!("[map files] {e}");
        }
        tokio::select! {
            _ = WAKE.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(3600)) => {}
        }
    }
}

fn folder() -> PathBuf {
    crate::files::dir().join("tmp").join("maps")
}

async fn all(tmp: &Path) -> Result<(), String> {
    let (Some(db), Some(c)) = (crate::db(), read_maps()) else { return Ok(()) };
    let said = |e: mongodb::error::Error| e.to_string();
    let wanted: Vec<String> = db.collection::<Document>("maps").distinct("sha", doc! {}).await.map_err(said)?.iter().filter_map(Bson::as_str).map(String::from).collect();
    let done: HashSet<String> = c.distinct("_id", doc! { "v": V, "state": { "$ne": "keeping" } }).await.map_err(said)?.iter().filter_map(Bson::as_str).map(String::from).collect();
    for sha in wanted.iter().filter(|s| !done.contains(*s)) {
        let began = Instant::now();
        let r = one(&c, sha, tmp).await;
        let _ = tokio::fs::remove_dir_all(tmp).await;
        match r {
            Ok(n) => println!("[map files] {sha}: {n} models and textures, {:.1} s", began.elapsed().as_secs_f64()),
            Err(Fail::Later(why)) => eprintln!("[map files] {sha}: not now: {why}"),
            Err(Fail::Never(why)) => {
                eprintln!("[map files] {sha}: {why}");
                let d = doc! { "_id": sha, "v": V, "state": "failed", "why": why.chars().take(300).collect::<String>(), "at": DateTime::now(), "files": [], "keys": [] };
                let _ = c.replace_one(doc! { "_id": sha }, d).upsert(true).await;
            }
        }
    }
    // Maps no post has (deleted, a newer version): after the new ones are
    // read, so what both have stays; what only they had goes by the sweep
    // (files.rs `repair`).
    c.delete_many(doc! { "_id": { "$nin": &wanted } }).await.map_err(said)?;
    Ok(())
}

/// The map `sha` read in its own process into `tmp`: what it wrote there.
async fn read(sha: &str, tmp: &Path) -> Result<Document, Fail> {
    let later = |e: std::io::Error| Fail::Later(e.to_string());
    tokio::fs::create_dir_all(tmp).await.map_err(later)?;
    let me = std::env::current_exe().map_err(later)?;
    // Its memory and time limited by the shell (macOS has no -v: there
    // only the time), last in the queue for the processor.
    let limits = format!("ulimit -v {MEMORY_KB} 2>/dev/null; ulimit -t {} 2>/dev/null; exec nice -n 15 \"$0\" read-map \"$1\" \"$2\"", READ_MAX.as_secs());
    let mut run = tokio::process::Command::new("/bin/sh");
    run.arg("-c").arg(limits).arg(me).arg(crate::files::path_of(sha)).arg(tmp);
    // It reads a file and writes files: nothing of the site's settings.
    run.env_clear().env("PATH", "/usr/bin:/bin").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let out = match tokio::time::timeout(READ_MAX, run.output()).await {
        Err(_) => return Err(Fail::Never(format!("not read in {} s", READ_MAX.as_secs()))),
        Ok(Err(e)) => return Err(later(e)),
        Ok(Ok(o)) => o,
    };
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if why.starts_with("the disk") { Fail::Later(why) } else { Fail::Never(if why.is_empty() { format!("its reading broke off ({})", out.status) } else { why }) });
    }
    let bytes = tokio::fs::read(tmp.join(crate::map_read::LIST)).await.map_err(later)?;
    mongodb::bson::from_slice(&bytes).map_err(|e| Fail::Never(e.to_string()))
}

/// The map `sha` read and kept: how many files it has. Its record first,
/// with their keys (`keeping`: what holds them, [`crate::assets::used`]),
/// then the files, then it's `read`; broken off between, it's done again.
async fn one(c: &mongodb::Collection<Document>, sha: &str, tmp: &Path) -> Result<usize, Fail> {
    if tokio::fs::metadata(crate::files::path_of(sha)).await.is_err() {
        return Err(Fail::Later("its bytes aren't here".into()));
    }
    let mut list = read(sha, tmp).await?;
    let mut array = |k: &str| match list.remove(k) {
        Some(Bson::Array(a)) => a,
        _ => Vec::new(),
    };
    let (files, made, unread) = (array("files"), array("made"), array("unread"));
    let made: Vec<(String, i64, Document)> = made
        .into_iter()
        .filter_map(|m| match m {
            Bson::Document(mut m) => {
                let size = m.get_i64("size").ok()?;
                let record = m.get_document_mut("record").ok().map(std::mem::take)?;
                Some((record.get_str("_id").ok()?.to_string(), size, record))
            }
            _ => None,
        })
        .collect();
    let shas: Vec<String> = made.iter().map(|m| m.0.clone()).collect();
    let here: HashSet<String> = crate::files::of_shas(&shas).await.iter().filter_map(|f| f.get_str("sha256").ok().map(String::from)).collect();
    let new: i64 = made.iter().filter(|m| !here.contains(&m.0)).map(|m| m.1).sum();
    if !crate::files::room_for(new, ROOM_LEFT).await {
        return Err(Fail::Later(format!("no room for {new} bytes")));
    }
    let docs = || files.iter().filter_map(Bson::as_document);
    let mut names: HashMap<&str, &str> = HashMap::new();
    let mut keys: Vec<&str> = Vec::new();
    for f in docs() {
        let Ok(k) = f.get_str("key") else { continue };
        if !names.contains_key(k) {
            keys.push(k);
        }
        let path = f.get_str("path").unwrap_or("");
        let at = names.entry(k).or_insert(path);
        if at.is_empty() {
            *at = path;
        }
    }
    let n = keys.len();
    // Read again, and a model found what it lacked: its preview's old.
    let before = c.find_one(doc! { "_id": sha }).await.map_err(|e| Fail::Later(e.to_string()))?;
    let dressed = before.map_or_else(Vec::new, |b| dressed_more(b.get_array("files").map_or(&[][..], Vec::as_slice), &files));
    let d = doc! { "_id": sha, "v": V, "state": "keeping", "at": DateTime::now(), "files": files.clone(), "keys": &keys, "unread": unread, "lost": list.get_i64("lost").unwrap_or(0) };
    let later = |e: mongodb::error::Error| Fail::Later(e.to_string());
    c.replace_one(doc! { "_id": sha }, d).upsert(true).await.map_err(|e| match *e.kind {
        // (More than a record holds.)
        mongodb::error::ErrorKind::Write(_) | mongodb::error::ErrorKind::BsonSerialization(_) => Fail::Never(e.to_string()),
        _ => later(e),
    })?;
    let kept = made.into_iter().map(|(key, len, record)| crate::files::OfMap { name: file_name(names.get(key.as_str()).copied().unwrap_or(""), &key, record.get_str("ext").unwrap_or("blp")), at: tmp.join(&key), key, len, record });
    crate::files::keep_of_map(kept.collect()).await.map_err(Fail::Later)?;
    crate::previews::stale(&dressed).await;
    c.update_one(doc! { "_id": sha }, doc! { "$set": { "state": "read" } }).await.map_err(later)?;
    Ok(n)
}

/// The models that wear in `now` (a map's files) what they were without in
/// `before`: their keys.
fn dressed_more(before: &[Bson], now: &[Bson]) -> Vec<String> {
    let lacking = |files: &[Bson]| -> HashMap<String, usize> {
        let models = files.iter().filter_map(Bson::as_document).filter(|f| f.get_str("kind") == Ok("model"));
        models.filter_map(|f| Some((f.get_str("key").ok()?.to_string(), crate::assets::slots_of(f).iter().filter(|s| s.key.is_none()).count()))).collect()
    };
    let now = lacking(now);
    let mut out: Vec<String> = lacking(before).into_iter().filter(|(k, n)| now.get(k).is_some_and(|m| m < n)).map(|(k, _)| k).collect();
    out.sort_unstable();
    out
}

/// What a list is asked of: models, textures but icons, or icons (each
/// with its greyed twin, which is in no list itself). [`crate::map_read`]
/// `Role` says which a texture is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Model,
    Texture,
    Icon,
}

/// What a map's file is listed as (none: a greyed twin).
fn listed(f: &Document) -> Option<Kind> {
    match (f.get_str("kind"), f.get_str("role")) {
        (Ok("model"), _) => Some(Kind::Model),
        (_, Ok("icon")) => Some(Kind::Icon),
        (_, Ok("greyed")) => None,
        _ => Some(Kind::Texture),
    }
}

/// Whether `path` is a greyed twin's (in the lists only when its icon
/// isn't in the map: last).
fn greyed(path: &str) -> bool {
    path.to_lowercase().starts_with(r"replaceabletextures\commandbuttonsdisabled\")
}

/// A map's files, each asset once: as an icon if it's one anywhere there,
/// then as a greyed twin, then as whatever its first path is.
fn once(files: &[Bson]) -> Vec<&Document> {
    let rank = |f: &Document| f.get_str("role").map_or(0, |r| if r == "icon" { 2 } else { 1 });
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<&Document> = Vec::new();
    for f in files.iter().filter_map(Bson::as_document) {
        let Ok(k) = f.get_str("key") else { continue };
        match at.get(k) {
            Some(&i) if rank(f) > rank(out[i]) => out[i] = f,
            Some(_) => {}
            None => {
                at.insert(k, out.len());
                out.push(f);
            }
        }
    }
    out
}

/// The tiles of icons given their greyed twins: `greyed` `{key, picture}`.
async fn with_greyed(tiles: &mut [Value], twins: &[Option<&str>]) {
    for (t, k) in tiles.iter_mut().zip(twins) {
        if let Some(k) = k {
            t["greyed"] = json!({ "key": k, "picture": crate::assets::texture_url(k).await });
        }
    }
}

/// The greyed twins maps have for the icon `key`, and the icons it's the
/// greyed twin of there, as tiles.
pub async fn twins(key: &str) -> (Vec<Value>, Vec<Value>) {
    let mut seen = HashSet::new();
    let found = entries(key).await;
    let greyed: Vec<(String, String)> = found.iter().filter_map(|f| f.get_str("greyed").ok()).filter(|k| *k != key && seen.insert(k.to_string())).map(|k| (k.into(), "texture".into())).collect();
    let icons: Vec<(String, String)> = picked(key, doc! { "$eq": ["$$this.greyed", key] }).await.iter().filter_map(|f| f.get_str("key").ok()).filter(|k| *k != key && seen.insert(k.to_string())).map(|k| (k.into(), "texture".into())).collect();
    let none = HashMap::new();
    tokio::join!(shown(&greyed, &none), shown(&icons, &none))
}

/// What a map's file at `path` is called as a file: its last part, the
/// extension that of what's kept; with no path, a piece of its key.
fn file_name(path: &str, key: &str, ext: &str) -> String {
    let last = path.rsplit(['\\', '/']).next().unwrap_or("");
    let stem = last.rsplit_once('.').map_or(last, |(s, _)| s).trim();
    let stem: String = stem.chars().filter(|c| !c.is_control()).take(100).collect();
    if stem.is_empty() { format!("{}.{ext}", &key[..12.min(key.len())]) } else { format!("{stem}.{ext}") }
}

/// Whether a map that's read has the asset `key` (not known: it has).
pub async fn has(key: &str) -> bool {
    let Some(c) = read_maps() else { return true };
    !matches!(c.find_one(doc! { "keys": key }).projection(doc! { "_id": 1 }).await, Ok(None))
}

/// The post `id` written (maps.rs `touched`): what's in it isn't only
/// maps' any more. (Deleted: files.rs `repair` finds what's theirs again.)
pub async fn posted(id: ObjectId) {
    let Some(db) = crate::db() else { return };
    let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": id }).projection(doc! { "files": 1, "element_keys": 1 }).await else { return };
    let strings = |k: &str| p.get_array(k).into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect::<Vec<_>>();
    let mut keys = strings("element_keys");
    keys.extend(crate::files::by_ids(&strings("files")).await.iter().filter_map(|f| f.get_str("sha256").ok().map(String::from)));
    crate::assets::from_map(&keys, false).await;
}

/// Whether the asset `key` is known only from maps: nothing of a post's
/// is made of it. Who made it isn't known.
pub async fn only(key: &str) -> bool {
    let Some(a) = crate::assets::record(key).await else { return false };
    a.get_bool("from_map").unwrap_or(false) && !crate::assets::used_by_posts(key).await
}

/// Those lent to who draws their previews (previews.rs `claim`), till when.
static LENT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// The model `key` and what it wears given for a while, to be drawn.
pub fn lend(keys: impl Iterator<Item = String>) {
    let mut l = LENT.lock().expect("the lent");
    let now = Instant::now();
    l.retain(|_, t| *t > now);
    l.extend(keys.map(|k| (k, now + Duration::from_secs(60 * crate::previews::CLAIM_MINUTES as u64))));
}

/// Whether the bytes of `key` aren't to be given: [`only`] a map's, and
/// not lent.
pub async fn shut(key: &str) -> bool {
    let lent = LENT.lock().expect("the lent").get(key).is_some_and(|t| *t > Instant::now());
    !lent && only(key).await
}

/// What a file that's [`shut`] is answered.
pub fn reply() -> Reply {
    Reply::new(403, "text/plain", "out of a map, its author not known: shown, not given").header("Cache-Control", "no-store".into())
}

/// The entries of the asset `key` (its paths) in the maps that have it.
async fn entries(key: &str) -> Vec<Document> {
    picked(key, doc! { "$eq": ["$$this.key", key] }).await
}

/// The files that are as `cond` says (`$$this`) of the maps that have the
/// asset `key`, a few maps.
async fn picked(key: &str, cond: Document) -> Vec<Document> {
    let Some(c) = read_maps() else { return Vec::new() };
    let pipeline = [
        doc! { "$match": { "keys": key } },
        doc! { "$limit": 20 },
        doc! { "$project": { "files": { "$filter": { "input": "$files", "cond": cond } } } },
    ];
    let maps: Vec<Document> = match c.aggregate(pipeline).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    maps.iter().flat_map(|m| m.get_array("files").into_iter().flatten()).filter_map(Bson::as_document).cloned().collect()
}

/// What the model `key` wears in a map that has it.
pub async fn worn(key: &str) -> Vec<Slot> {
    entries(key).await.iter().map(crate::assets::slots_of).find(|s| !s.is_empty()).unwrap_or_default()
}

/// The paths maps have the asset `key` at.
pub async fn paths(key: &str) -> Vec<String> {
    entries(key).await.iter().filter_map(|f| f.get_str("path").ok().map(String::from)).collect()
}

/// The models of the maps that wear the texture `key` there and are in no
/// post (one that is: assets.rs `models_using` has it), as tiles, a page.
pub async fn worn_in(key: &str) -> Vec<Value> {
    let Some(c) = read_maps() else { return Vec::new() };
    let wearing = doc! { "$filter": { "input": "$files", "cond": { "$in": [key, { "$ifNull": ["$$this.slots.key", []] }] } } };
    let pipeline = [doc! { "$match": { "keys": key } }, doc! { "$limit": 20 }, doc! { "$project": { "files": wearing } }];
    let maps: Vec<Document> = match c.aggregate(pipeline).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let mut seen = HashSet::new();
    let found = maps.iter().flat_map(|m| m.get_array("files").into_iter().flatten()).filter_map(Bson::as_document).filter_map(|f| f.get_str("key").ok());
    let keys: Vec<(String, String)> = found.filter(|k| seen.insert(k.to_string())).map(|k| (k.to_string(), "model".to_string())).take(PAGE).collect();
    let mut tiles = shown(&keys, &HashMap::new()).await;
    tiles.retain(|t| t["post"].is_null());
    tiles
}

/// The posts of the maps that have any of `keys`, as tiles, newest first.
pub async fn maps_with(keys: &[String], lang: &str) -> Vec<Value> {
    let (Some(db), Some(c)) = (crate::db(), read_maps()) else { return Vec::new() };
    if keys.is_empty() {
        return Vec::new();
    }
    let shas = c.distinct("_id", doc! { "keys": { "$in": keys } }).await.unwrap_or_default();
    if shas.is_empty() {
        return Vec::new();
    }
    let rows: Vec<Document> = match db.collection::<Document>("maps").find(doc! { "sha": { "$in": shas } }).projection(doc! { "title": 1 }).sort(doc! { "updated": -1, "_id": -1 }).limit(MAPS as i64).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let ids: Vec<ObjectId> = rows.iter().filter_map(|r| r.get_object_id("_id").ok()).collect();
    let mut tiles = crate::posts::tiles(&ids, lang).await;
    rows.iter()
        .filter_map(|r| {
            let id = r.get_object_id("_id").ok()?.to_hex();
            let mut v = tiles.remove(&id)?;
            (v["id"], v["title"]) = (json!(id), json!(r.get_str("title").ok()));
            Some(v)
        })
        .collect()
}

/// The assets `keys` as tiles: `{key, kind, name, picture, post, maps}`
/// (`picture` a model's preview, a texture's own; `post` `{id, title}`
/// the one it's in, null: only maps have it; `again`: a model whose
/// preview waits to be made again).
pub async fn shown(keys: &[(String, String)], named: &HashMap<String, String>) -> Vec<Value> {
    let only: Vec<String> = keys.iter().map(|k| k.0.clone()).collect();
    let posts = crate::assets::posts_of(&only).await;
    let previews = crate::previews::of(&only).await;
    let again = crate::previews::again_of(&only).await;
    let stills: Vec<Bson> = previews.values().map(|(s, _)| Bson::String(s.clone())).collect();
    let stills = crate::files::json_of(&stills).await;
    let files = crate::files::of_shas(&only).await;
    let mut out = Vec::new();
    for (key, kind) in keys {
        // A look (looks.rs): a model as one post has it.
        if kind == crate::looks::KIND {
            let r = crate::looks::record(key).await.unwrap_or_default();
            let post = crate::looks::post_of(&r).await;
            let picture = previews.get(key).and_then(|(s, _)| stills.iter().find(|f| f["id"].as_str() == Some(s))).map(|f| f["url"].clone());
            let name = r.get_str("name").ok().map(String::from).or_else(|| Some(post.as_ref()?.1.clone())).unwrap_or_default();
            out.push(json!({ "key": key, "kind": "model", "name": name, "picture": picture, "again": again.contains(key), "post": post.map(|(id, title)| json!({ "id": id, "title": title })) }));
            continue;
        }
        let picture = match kind.as_str() {
            "model" => previews.get(key).and_then(|(s, _)| stills.iter().find(|f| f["id"].as_str() == Some(s))).map(|f| f["url"].clone()),
            _ => crate::assets::texture_url(key).await.map(Value::from),
        };
        let name = named.get(key).cloned().or_else(|| files.iter().find(|f| f.get_str("sha256") == Ok(key)).and_then(|f| f.get_str("name").ok().map(String::from))).or_else(|| Some(crate::game_files::path(key)?.rsplit('\\').next()?.to_string())).unwrap_or_else(|| key[..12.min(key.len())].into());
        out.push(json!({ "key": key, "kind": kind, "name": name, "picture": picture, "again": again.contains(key), "post": posts.get(key).map(|(id, title, _)| json!({ "id": id, "title": title })) }));
    }
    out
}

fn kind_asked(req: &Req) -> Option<Kind> {
    match req.query("kind")?.as_str() {
        "model" => Some(Kind::Model),
        "texture" => Some(Kind::Texture),
        "icon" => Some(Kind::Icon),
        _ => None,
    }
}

impl Kind {
    /// The asset's kind.
    fn asset(self) -> &'static str {
        if self == Kind::Model { "model" } else { "texture" }
    }

    fn page(self) -> usize {
        if self == Kind::Icon { ICONS_PAGE } else { PAGE }
    }
}

fn offset_asked(req: &Req) -> usize {
    req.query("offset").and_then(|o| o.parse().ok()).unwrap_or(0)
}

/// GET /api/maps/<post>/files: `{state, models, textures, icons}`, how many
/// the map has (`state` `read`, `waiting`, `failed`); with
/// `kind=model|texture|icon` (`&offset=`) `{files, total}` too: those in
/// posts first, then those only maps have, the game's own last ([`shown`],
/// its `path`, an icon's `greyed`: [`with_greyed`]).
pub async fn of_map(req: &Req, post: &str) -> Reply {
    let none = || Reply::error(404, "no such map");
    let (Some(db), Some(c), Ok(id)) = (crate::db(), read_maps(), ObjectId::parse_str(post)) else { return none() };
    let Ok(Some(row)) = db.collection::<Document>("maps").find_one(doc! { "_id": id }).projection(doc! { "sha": 1 }).await else { return none() };
    let read = match row.get_str("sha") {
        Ok(sha) => c.find_one(doc! { "_id": sha }).await.ok().flatten(),
        Err(_) => None,
    };
    let Some(read) = read.filter(|r| r.get_str("state") != Ok("keeping")) else { return Reply::json(200, json!({ "state": "waiting", "models": 0, "textures": 0, "icons": 0 }).to_string()) };
    let files = once(read.get_array("files").map_or(&[][..], Vec::as_slice));
    let of = |kind: Kind| files.iter().filter(|f| listed(f) == Some(kind)).copied().collect::<Vec<_>>();
    let mut v = json!({ "state": read.get_str("state").ok(), "models": of(Kind::Model).len(), "textures": of(Kind::Texture).len(), "icons": of(Kind::Icon).len() });
    if let Some(kind) = kind_asked(req) {
        let mut list = of(kind);
        let key = |f: &Document| f.get_str("key").unwrap_or("").to_string();
        let posted = crate::assets::posts_of(&list.iter().map(|f| key(f)).collect::<Vec<_>>()).await;
        list.sort_by_cached_key(|f| {
            let path = f.get_str("path").unwrap_or("").to_lowercase();
            (if f.get_bool("game").unwrap_or(false) { 3 } else if posted.contains_key(&key(f)) { 0 } else { 1 + i32::from(greyed(&path)) }, path.is_empty(), path)
        });
        let page: Vec<&Document> = list.iter().skip(offset_asked(req)).take(kind.page()).copied().collect();
        let keys: Vec<(String, String)> = page.iter().map(|f| (key(f), kind.asset().to_string())).collect();
        let named = page.iter().filter_map(|f| Some((key(f), f.get_str("path").ok()?.rsplit('\\').next()?.to_string()))).collect();
        let mut tiles = shown(&keys, &named).await;
        for (t, f) in tiles.iter_mut().zip(&page) {
            t["path"] = json!(f.get_str("path").ok());
        }
        with_greyed(&mut tiles, &page.iter().map(|f| f.get_str("greyed").ok()).collect::<Vec<_>>()).await;
        (v["files"], v["total"]) = (json!(tiles), json!(list.len()));
    }
    Reply::json(200, v.to_string())
}

/// GET /api/models/<key>: a model that's in no post of its own, as a
/// post's page would show it: `{key, name, own, paths, game, closed, only,
/// take, preview, maps, alike}`. `own`: the post it's in (the page leads
/// there); `only`: [`only`] maps have it; `take`: the asker may make a
/// post of it; `alike`: posts, tiles with a `score`.
pub async fn model(req: &Req, key: &str) -> Reply {
    let none = || Reply::error(404, "no such model");
    if !crate::files::is_sha(key) || !crate::assets::record(key).await.is_some_and(|r| r.get_str("kind") == Ok("model")) {
        return none();
    }
    let (keys, lang) = ([key.to_string()], crate::tags::lang(req));
    let (posts, paths, maps, only, alike, closed) = tokio::join!(crate::assets::posts_of(&keys), paths(key), maps_with(&keys, &lang), only(key), crate::assets::alike_tiles(&keys, "", &lang), crate::closed::is(key));
    let tile = shown(&[(key.into(), "model".into())], &HashMap::new()).await.remove(0);
    let v = json!({
        "key": key, "name": tile["name"], "own": posts.get(key).map(|p| &p.0), "paths": crate::texture::once(paths.into_iter()), "game": crate::game_files::path(key).is_some(),
        "closed": closed, "only": only, "take": only && !closed && may(req).await, "preview": tile["picture"], "maps": maps, "alike": alike,
    });
    Reply::json(200, v.to_string())
}

/// What `/model/<key>` is called and shows, for a link to it (embed.rs).
pub async fn shown_model(key: &str) -> Option<(String, Option<String>)> {
    if !crate::files::is_sha(key) || crate::assets::record(key).await?.get_str("kind") != Ok("model") {
        return None;
    }
    let t = shown(&[(key.into(), "model".into())], &HashMap::new()).await.remove(0);
    Some((t["name"].as_str()?.into(), t["picture"].as_str().map(String::from)))
}

/// Whether the asker has the right `map_files`.
pub async fn may(req: &Req) -> bool {
    crate::roles::user(req).await.is_some_and(|u| u.can(Right::MapFiles))
}

/// GET /api/found?kind=model|texture|icon&offset= (the right `map_files`):
/// what only maps have, those in the most maps first: `{files, total,
/// models, textures, icons, maps}` ([`shown`], `maps` in how many, an
/// icon's `greyed`), `waiting` how many maps aren't read yet, `failed`
/// couldn't be. An icon in any map is one in the list.
pub async fn found(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::MapFiles).await {
        return r;
    }
    let (Some(db), Some(c), Some(a)) = (crate::db(), read_maps(), crate::db().map(|d| d.collection::<Document>("asset"))) else { return Reply::error(503, "no database") };
    let kind = kind_asked(req).unwrap_or(Kind::Model);
    let ids = async |kind: &str| -> HashSet<String> {
        match a.find(doc! { "from_map": true, "kind": kind }).projection(doc! { "_id": 1 }).await {
            Ok(cur) => cur.try_collect::<Vec<Document>>().await.unwrap_or_default().iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect(),
            Err(_) => HashSet::new(),
        }
    };
    let (models, mut textures) = tokio::join!(ids("model"), ids("texture"));
    let roles = [
        doc! { "$match": { "files.role": { "$exists": true } } },
        doc! { "$unwind": "$files" },
        doc! { "$match": { "files.role": { "$exists": true } } },
        doc! { "$group": { "_id": "$files.key", "icon": { "$max": { "$eq": ["$files.role", "icon"] } }, "greyed": { "$max": "$files.greyed" }, "path": { "$max": "$files.path" } } },
    ];
    let roles: HashMap<String, Document> = match c.aggregate(roles).await {
        Ok(cur) => cur.try_collect::<Vec<Document>>().await.unwrap_or_default().into_iter().filter_map(|d| Some((d.get_str("_id").ok()?.to_string(), d))).collect(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let icons: HashSet<String> = textures.iter().filter(|k| roles.get(*k).is_some_and(|d| d.get_bool("icon") == Ok(true))).cloned().collect();
    textures.retain(|k| !roles.contains_key(k));
    let of = match kind {
        Kind::Model => &models,
        Kind::Texture => &textures,
        Kind::Icon => &icons,
    };
    let counted: Vec<Document> = match c.aggregate([doc! { "$project": { "keys": 1 } }, doc! { "$unwind": "$keys" }, doc! { "$group": { "_id": "$keys", "n": { "$sum": 1 } } }]).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut list: Vec<(i64, String)> = counted.iter().filter_map(|d| Some((d.get_i32("n").map(i64::from).or(d.get_i64("n")).ok()?, d.get_str("_id").ok()?.to_string()))).filter(|(_, k)| of.contains(k)).collect();
    let alone = |k: &str| roles.get(k).is_some_and(|d| d.get_str("path").is_ok_and(greyed));
    list.sort_by_cached_key(|(n, k)| (alone(k), -n, k.clone()));
    let page: Vec<&(i64, String)> = list.iter().skip(offset_asked(req)).take(kind.page()).collect();
    let mut tiles = shown(&page.iter().map(|p| (p.1.clone(), kind.asset().to_string())).collect::<Vec<_>>(), &HashMap::new()).await;
    for (t, p) in tiles.iter_mut().zip(&page) {
        t["maps"] = json!(p.0);
    }
    if kind == Kind::Icon {
        with_greyed(&mut tiles, &page.iter().map(|p| roles.get(&p.1).and_then(|d| d.get_str("greyed").ok())).collect::<Vec<_>>()).await;
    }
    let maps = db.collection::<Document>("maps").distinct("sha", doc! {}).await.map_or(0, |l| l.len() as u64);
    let count = async |state: &str| c.count_documents(doc! { "state": state }).await.unwrap_or(0);
    let (read, failed) = (count("read").await, count("failed").await);
    let v = json!({ "files": tiles, "total": list.len(), "models": models.len(), "textures": textures.len(), "icons": icons.len(), "maps": maps, "waiting": maps.saturating_sub(read + failed), "failed": failed });
    Reply::json(200, v.to_string())
}

/// What a post of the asset `key` needs of the map's `files`: it, for a
/// model its portrait (`X_Portrait.mdx` beside it) and all they wear, an
/// emitter's model's too, for an icon its greyed twin; each once, the
/// game's own left out.
fn needed<'a>(files: &'a [Document], key: &str) -> Vec<&'a Document> {
    let by = |k: &str| files.iter().find(|f| f.get_str("key") == Ok(k));
    let Some(first) = by(key) else { return Vec::new() };
    let mut out: Vec<&Document> = vec![first];
    let stem = |f: &Document| f.get_str("path").ok().and_then(|p| p.rsplit_once('.')).map(|(s, _)| s.to_lowercase());
    if first.get_str("kind") == Ok("model")
        && let Some(own) = stem(first)
    {
        out.extend(files.iter().find(|f| f.get_str("kind") == Ok("model") && stem(f).is_some_and(|s| s == format!("{own}_portrait"))));
    }
    // (The same bytes may be an icon at one path and not at another.)
    let icon = files.iter().filter(|f| f.get_str("key") == Ok(key)).find_map(|f| f.get_str("greyed").ok());
    out.extend(icon.filter(|k| *k != key).and_then(by));
    let mut at = 0;
    while at < out.len() {
        for s in crate::assets::slots_of(out[at]) {
            if let Some(f) = s.key.as_deref().and_then(by)
                && !out.iter().any(|o| o.get_str("key") == f.get_str("key"))
            {
                out.push(f);
            }
        }
        at += 1;
    }
    out.retain(|f| f.get_str("key") == Ok(key) || !f.get_bool("game").unwrap_or(false));
    out
}

/// POST /api/found/<key>/take (the right `map_files`): files of the
/// asker's made of the asset `key` and what it needs ([`needed`]; what's in
/// a post already stays that post's), for a post of it: `{files, kind,
/// name}`, `files` their ids. In no one's limit: the bytes are here.
pub async fn take(req: &Req, key: &str) -> Reply {
    let user = match crate::roles::need(req, Right::MapFiles).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(c) = read_maps().filter(|_| crate::files::is_sha(key)) else { return Reply::error(404, "no such file") };
    let Ok(Some(map)) = c.find_one(doc! { "keys": key }).await else { return Reply::error(404, "in no map") };
    if crate::closed::is(key).await {
        return crate::closed::reply();
    }
    let files: Vec<Document> = map.get_array("files").into_iter().flatten().filter_map(Bson::as_document).cloned().collect();
    let need = needed(&files, key);
    let keys: Vec<String> = need.iter().filter_map(|f| f.get_str("key").ok().map(String::from)).collect();
    let posted = crate::assets::posts_of(&keys).await;
    if let Some((post, title, _)) = posted.get(key) {
        return Reply::json(409, json!({ "error": "in a post already", "post": post, "title": title }).to_string());
    }
    let (mut ids, mut name) = (Vec::new(), String::new());
    for (f, k) in need.iter().zip(&keys).filter(|(_, k)| !posted.contains_key(*k)).take(crate::files::POST_FILES) {
        let ext = crate::assets::ext_of(k).await.unwrap_or_else(|| "blp".into());
        let called = file_name(f.get_str("path").unwrap_or(""), k, &ext);
        let slots = (f.get_str("kind") == Ok("model")).then(|| crate::assets::slots_of(f));
        let Some(id) = crate::files::take_kept(&user.id, &called, k, slots.as_deref()).await else { return Reply::error(500, "not taken") };
        if name.is_empty() {
            name = called;
        }
        ids.push(id);
    }
    Reply::json(200, json!({ "files": ids, "kind": need[0].get_str("kind").ok(), "name": name }).to_string())
}

#[cfg(test)]
#[path = "map_files.test.rs"]
mod tests;
