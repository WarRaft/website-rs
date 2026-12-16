//! The asset store (README "Asset store"): what posts say of the game's
//! files they replace (`<gamepath>`, kept as keys), and the assets
//! themselves: a file uploaded `X-As: asset` (files.rs), a texture or a
//! model, kept by its key with what it's made of (`asset`, `_id` the
//! key, gone with its blob).
//!
//! A texture's key is its first mip's pixels (blp-rs `key`: what 1.26a
//! draws), its bytes kept as the first upload of them sent them (another
//! file of the same pixels: the same texture). A model's: the SHA-256 of
//! its MDX (an MDL read into one) with the files it names that were
//! uploaded as assets renamed to `<key>.<ext>` (`X-Asset-Files`: its
//! paths to their files' ids), the game's as well: what a model is made
//! of is a graph by keys (`uses`). A path given no file is left as
//! written. A model of the game's own (game_files.rs) stays as the game
//! has it. Given out, a model names the game's files by the game's paths
//! again (`given`): they aren't given, and everyone has them there.
//!
//! Every key is made here, from what was sent; a client's word isn't
//! asked for. Its parts (mdx-rs `parts`) kept: models alike share them.

use mongodb::bson::{Bson, Document, doc};
use std::collections::HashMap;

/// The biggest texture taken, a side.
const SIDE_MAX: u32 = 4096;

/// What an asset upload is made into: its key, the bytes kept, its
/// `asset` record.
pub struct Made {
    pub key: String,
    pub bytes: Vec<u8>,
    pub record: Document,
}

/// A texture's size by its header (none: not one).
fn texture_size(bytes: &[u8], ext: &str) -> Option<(u32, u32)> {
    match ext {
        "blp" => blp::AnyImage::from_buffer(bytes).ok().map(|i| i.dimensions()),
        "dds" => blp::dds::Dds::parse(bytes).ok().map(|d| (d.width, d.height)),
        "tga" if bytes.len() >= 18 => Some((u16::from_le_bytes([bytes[12], bytes[13]]) as u32, u16::from_le_bytes([bytes[14], bytes[15]]) as u32)),
        _ => None,
    }
}

/// A texture (.blp .tga .dds) as an asset: known by its first mip.
pub fn texture(bytes: Vec<u8>, ext: &str) -> Result<Made, String> {
    let (w, h) = texture_size(&bytes, ext).ok_or_else(|| format!("not a .{ext} texture"))?;
    if w == 0 || h == 0 || w > SIDE_MAX || h > SIDE_MAX {
        return Err(format!("a texture is {SIDE_MAX} px a side at most ({w}×{h})"));
    }
    let img = blp::key::first_mip(&bytes).map_err(|e| format!("not read as a texture: {e:?}"))?;
    let key = blp::key::key(&img);
    let (light, alpha) = blp::key::perceptual(&img);
    let record = doc! {
        "_id": &key, "kind": "texture", "ext": ext, "width": img.width() as i64, "height": img.height() as i64,
        // As i64 (BSON has no u64): the same bits.
        "light": light as i64, "alpha": alpha as i64,
    };
    Ok(Made { key, bytes, record })
}

/// A model (.mdx .mdl) as an asset: the files it names given (`named`:
/// a path as the game finds it → the asset's key and extension) renamed
/// to them.
pub fn model(bytes: &[u8], ext: &str, named: &HashMap<String, (String, String)>) -> Result<Made, String> {
    // The game's own model: as the game has it.
    if !named.is_empty() {
        let plain = model(bytes, ext, &HashMap::new())?;
        if crate::game_files::path(&plain.key).is_some() {
            return Ok(plain);
        }
    }
    let mut m = match ext {
        "mdl" => mdx_rs::mdl::parse(bytes).map_err(|e| format!("not read as MDL: {e}"))?,
        _ => mdx_rs::parse(bytes).map_err(|e| format!("not read as MDX: {e}"))?,
    };
    let (mut uses, mut left) = (Vec::<String>::new(), Vec::<String>::new());
    mdx_rs::parts::rewrite(&mut m, |_, p| match named.get(&mdx_rs::parts::game_path(p)) {
        Some((key, ext)) => {
            if !uses.contains(key) {
                uses.push(key.clone());
            }
            Some(format!("{key}.{ext}"))
        }
        None => {
            if !left.contains(&p.to_string()) {
                left.push(p.to_string());
            }
            None
        }
    });
    let bytes = m.to_bytes().map_err(|e| format!("not written as MDX: {e}"))?;
    let key = crate::files::sha_hex(&bytes);
    let parts: Vec<String> = mdx_rs::parts::parts(&m).iter().map(|p| p.hex()).collect();
    let path_keys = path_keys(&left);
    let record = doc! { "_id": &key, "kind": "model", "ext": "mdx", "parts": parts, "uses": uses, "paths": left, "path_keys": path_keys };
    Ok(Made { key, bytes, record })
}

/// A model kept (`bytes`) as it's given out: the game's files it names by
/// their keys under the game's paths; none when it names none.
pub fn given(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut m = mdx_rs::parse(bytes).ok()?;
    let n = mdx_rs::parts::rewrite(&mut m, |_, p| crate::game_files::path(p.rsplit_once('.')?.0).map(String::from));
    (n > 0).then(|| m.to_bytes().ok()).flatten()
}

/// The extension an asset's bytes are kept with (the first upload's).
pub async fn ext_of(key: &str) -> Option<String> {
    assets()?.find_one(doc! { "_id": key }).await.ok()??.get_str("ext").ok().map(String::from)
}

/// Whether `ext` is an asset's (a texture's, a model's).
pub fn is_asset_ext(ext: &str) -> bool {
    matches!(ext, "blp" | "tga" | "dds" | "mdx" | "mdl")
}

fn assets() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("asset"))
}

/// The keys of the paths a model names that are a texture's (`path_key`).
fn path_keys(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = paths.iter().filter_map(|p| path_key(p).ok()).filter(|k| k.starts_with("t:")).collect();
    out.dedup();
    out
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    use futures_util::TryStreamExt;
    let c = db.collection::<Document>("asset");
    for keys in [doc! { "parts": 1 }, doc! { "kind": 1 }, doc! { "uses": 1 }, doc! { "path_keys": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    // Models kept before their paths' keys were: given them.
    let old: Vec<Document> = c.find(doc! { "kind": "model", "path_keys": { "$exists": false } }).projection(doc! { "paths": 1 }).await?.try_collect().await?;
    for m in &old {
        let paths: Vec<String> = m.get_array("paths").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
        c.update_one(doc! { "_id": m.get_str("_id").unwrap_or("") }, doc! { "$set": { "path_keys": path_keys(&paths) } }).await?;
    }
    if !old.is_empty() {
        println!("[assets] {} models given their paths' keys", old.len());
    }
    Ok(())
}

/// The posts of the assets `keys` (a post with a file of one; its first):
/// key → (post id, title, kind).
pub async fn posts_of(keys: &[String]) -> HashMap<String, (String, String, String)> {
    use futures_util::TryStreamExt;
    let mut out = HashMap::new();
    let Some(db) = crate::db() else { return out };
    if keys.is_empty() {
        return out;
    }
    let Ok(cur) = db.collection::<Document>("file").find(doc! { "sha256": { "$in": keys }, "as": "asset", "gone": { "$ne": true } }).projection(doc! { "sha256": 1 }).await else { return out };
    let files: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let key_of: HashMap<String, String> = files.iter().filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    let ids: Vec<&String> = key_of.keys().collect();
    let Ok(cur) = db.collection::<Document>("post").find(doc! { "files": { "$in": ids }, "deleted": { "$exists": false }, "kind": { "$in": ["model", "texture"] } }).projection(doc! { "files": 1, "title": 1, "kind": 1 }).sort(doc! { "_id": 1 }).await else { return out };
    for p in cur.try_collect::<Vec<Document>>().await.unwrap_or_default() {
        let id = p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
        for f in p.get_array("files").into_iter().flatten().filter_map(Bson::as_str) {
            if let Some(k) = key_of.get(f) {
                out.entry(k.clone()).or_insert_with(|| (id.clone(), p.get_str("title").unwrap_or("").to_string(), p.get_str("kind").unwrap_or("").to_string()));
            }
        }
    }
    out
}

/// A texture's picture (`derived::TEXTURE`) by its key.
pub async fn texture_url(key: &str) -> Option<String> {
    crate::files::short_of(key).await.map(|s| crate::derived::TEXTURE.url(&s))
}

/// A model's textures (`key` its asset's), for its post: each its path
/// as the model names it, and its post (`id`, `title`, its picture) when
/// the site has one (the game's: by its `<gamepath>`; uploaded with it:
/// by its key).
pub async fn textures_of(key: &str) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let (Some(c), Some(db)) = (assets(), crate::db()) else { return Vec::new() };
    let Ok(Some(m)) = c.find_one(doc! { "_id": key, "kind": "model" }).await else { return Vec::new() };
    let list = |k: &str| m.get_array(k).map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    let (paths, uses) = (list("paths"), list("uses"));
    // The game's: their posts by the path.
    let keys: Vec<String> = paths.iter().filter_map(|p| path_key(p).ok()).collect();
    let mut by_path: HashMap<String, (String, String, Vec<String>)> = HashMap::new();
    if let Ok(cur) = db.collection::<Document>("post").find(doc! { "gamepaths": { "$in": &keys }, "kind": "texture", "deleted": { "$exists": false } }).projection(doc! { "gamepaths": 1, "title": 1, "files": 1 }).await {
        for p in cur.try_collect::<Vec<Document>>().await.unwrap_or_default() {
            let id = p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
            let files: Vec<String> = p.get_array("files").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
            for g in p.get_array("gamepaths").into_iter().flatten().filter_map(Bson::as_str) {
                by_path.entry(g.to_string()).or_insert_with(|| (id.clone(), p.get_str("title").unwrap_or("").to_string(), files.clone()));
            }
        }
    }
    let shas: HashMap<String, String> = crate::files::by_ids(&by_path.values().flat_map(|v| v.2.clone()).collect::<Vec<_>>()).await.iter().filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    let mut out = Vec::new();
    for p in &paths {
        let Ok(k) = path_key(p) else { continue };
        if !k.starts_with("t:") {
            continue;
        }
        let mut v = serde_json::json!({ "path": p });
        if let Some((id, title, files)) = by_path.get(&k) {
            v["post"] = serde_json::json!({ "id": id, "title": title });
            if let Some(sha) = files.iter().find_map(|f| shas.get(f)) {
                v["key"] = serde_json::json!(sha);
                v["picture"] = serde_json::json!(texture_url(sha).await);
            }
        }
        out.push(v);
    }
    let posts = posts_of(&uses).await;
    // Uploaded with it: their files too (the model names them `<key>.<ext>`).
    let files: Vec<Document> = match db.collection::<Document>("file").find(doc! { "sha256": { "$in": &uses }, "as": "asset", "gone": { "$ne": true }, "game": { "$ne": true } }).projection(doc! { "sha256": 1, "name": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    for k in &uses {
        // The game's: its path there (no file: each has it in their game).
        let mut v = serde_json::json!({ "path": crate::game_files::path(k), "key": k, "picture": texture_url(k).await });
        if let Some(f) = files.iter().find(|f| f.get_str("sha256") == Ok(k.as_str())) {
            let (id, name) = (f.get_str("_id").unwrap_or(""), f.get_str("name").unwrap_or("texture"));
            let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
            v["file"] = serde_json::json!({ "url": format!("/files/{id}/{enc}"), "name": name });
        }
        if let Some((id, title, _)) = posts.get(k) {
            v["post"] = serde_json::json!({ "id": id, "title": title });
        }
        out.push(v);
    }
    // What can stand for each (`<replaces>`).
    let keys: Vec<String> = out.iter().filter_map(|v| v["key"].as_str().map(String::from)).collect();
    let mut can = replacements(&keys).await;
    for v in &mut out {
        if let Some(list) = v["key"].as_str().and_then(|k| can.remove(k)) {
            v["variants"] = serde_json::json!(list);
        }
    }
    out
}

/// Textures' posts by id (`<replaces>`'s, in its order): each `{id,
/// title, key, picture}` (gone ones left out).
pub async fn texture_posts(ids: &[mongodb::bson::oid::ObjectId]) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    if ids.is_empty() {
        return Vec::new();
    }
    let Ok(cur) = db.collection::<Document>("post").find(doc! { "_id": { "$in": ids }, "deleted": { "$exists": false } }).projection(doc! { "title": 1, "files": 1, "gamepaths": 1 }).await else { return Vec::new() };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let files: Vec<String> = posts.iter().flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    let by_id: HashMap<String, String> = crate::files::by_ids(&files).await.iter().filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    let mut out = Vec::new();
    for id in ids {
        let Some(p) = posts.iter().find(|p| p.get_object_id("_id").ok() == Some(*id)) else { continue };
        let key = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).find_map(|f| by_id.get(f));
        let picture = match key {
            Some(k) => texture_url(k).await,
            None => None,
        };
        let gamepaths: Vec<&str> = p.get_array("gamepaths").into_iter().flatten().filter_map(Bson::as_str).collect();
        out.push(serde_json::json!({ "id": id.to_hex(), "title": p.get_str("title").unwrap_or(""), "key": key, "picture": picture, "gamepaths": gamepaths }));
    }
    out
}

/// The textures that can stand for each of `keys` (their posts'
/// `<replaces>`, posts.rs `replaces`), newest first: each `{id, title,
/// key, picture}`.
pub async fn replacements(keys: &[String]) -> HashMap<String, Vec<serde_json::Value>> {
    use futures_util::TryStreamExt;
    let mut out: HashMap<String, Vec<serde_json::Value>> = HashMap::new();
    let Some(db) = crate::db() else { return out };
    if keys.is_empty() {
        return out;
    }
    let Ok(cur) = db.collection::<Document>("post").find(doc! { "replaces": { "$in": keys }, "kind": "texture", "deleted": { "$exists": false } }).sort(doc! { "_id": -1 }).projection(doc! { "title": 1, "files": 1, "replaces": 1 }).limit(500).await else { return out };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let files: Vec<String> = posts.iter().flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    let by_id: HashMap<String, String> = crate::files::by_ids(&files).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    for p in &posts {
        let Some(key) = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).find_map(|f| by_id.get(f)) else { continue };
        let v = serde_json::json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "title": p.get_str("title").unwrap_or(""), "key": key, "picture": texture_url(key).await });
        for k in p.get_array("replaces").into_iter().flatten().filter_map(Bson::as_str) {
            if keys.iter().any(|x| x == k) {
                out.entry(k.to_string()).or_default().push(v.clone());
            }
        }
    }
    out
}

/// The models that use a texture (`gamepaths` its post's, `keys` its
/// files' assets), for its post: each model's post (`id`, `title`, its
/// preview), at most 200.
pub async fn models_using(gamepaths: &[String], keys: &[String]) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let Some(c) = assets() else { return Vec::new() };
    let filter = doc! { "kind": "model", "$or": [{ "path_keys": { "$in": gamepaths } }, { "uses": { "$in": keys } }] };
    let Ok(cur) = c.find(filter).projection(doc! { "_id": 1 }).limit(200).await else { return Vec::new() };
    let models: Vec<String> = cur.try_collect::<Vec<Document>>().await.unwrap_or_default().iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect();
    let posts = posts_of(&models).await;
    let previews = crate::previews::of(&models).await;
    let still_ids: Vec<Bson> = previews.values().map(|(s, _)| Bson::String(s.clone())).collect();
    let stills = crate::files::json_of(&still_ids).await;
    let mut out: Vec<serde_json::Value> = models
        .iter()
        .filter_map(|k| {
            let (id, title, _) = posts.get(k)?;
            let preview = previews.get(k).and_then(|(s, _)| stills.iter().find(|f| f["id"].as_str() == Some(s.as_str()))).map(|f| f["url"].clone());
            Some(serde_json::json!({ "id": id, "title": title, "preview": preview }))
        })
        .collect();
    out.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    out
}

/// An asset's record kept (once: the same key, the same asset).
pub async fn keep(record: Document) -> bool {
    let Some(c) = assets() else { return false };
    let Ok(id) = record.get_str("_id").map(String::from) else { return false };
    c.update_one(doc! { "_id": id }, doc! { "$setOnInsert": record }).upsert(true).await.is_ok()
}

/// Its blob gone: its record too.
pub async fn forget(key: &str) {
    if let Some(c) = assets() {
        let _ = c.delete_one(doc! { "_id": key }).await;
    }
}

/// Records of no blob (a reboot between the two): gone.
pub async fn repair() {
    let (Some(c), Some(db)) = (assets(), crate::db()) else { return };
    let Ok(cur) = c.find(doc! {}).projection(doc! { "_id": 1 }).await else { return };
    let ids: Vec<String> = futures_util::TryStreamExt::try_collect::<Vec<Document>>(cur).await.unwrap_or_default().iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect();
    let blobs = db.collection::<Document>("blob");
    for chunk in ids.chunks(500) {
        let Ok(cur) = blobs.find(doc! { "_id": { "$in": chunk } }).projection(doc! { "_id": 1 }).await else { return };
        let have: Vec<String> = futures_util::TryStreamExt::try_collect::<Vec<Document>>(cur).await.unwrap_or_default().iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect();
        let gone: Vec<&String> = chunk.iter().filter(|k| !have.contains(k)).collect();
        if !gone.is_empty() {
            let _ = c.delete_many(doc! { "_id": { "$in": gone } }).await;
        }
    }
}

/// The files given by `X-Asset-Files` (`{"path in the model": "file
/// id"}`): each an asset's file, by the path as the game finds it.
pub async fn named(given: &str) -> Result<HashMap<String, (String, String)>, String> {
    let map: HashMap<String, String> = serde_json::from_str(given).map_err(|_| "X-Asset-Files: {\"path in the model\": \"file id\"}".to_string())?;
    if map.len() > 256 {
        return Err("X-Asset-Files: 256 files at most".into());
    }
    let ids: Vec<&String> = map.values().collect();
    let files = crate::files::by_ids(&ids.iter().map(|s| s.to_string()).collect::<Vec<_>>()).await;
    let mut out = HashMap::new();
    for (path, id) in &map {
        let Some(f) = files.iter().find(|f| f.get_str("_id").ok() == Some(id.as_str())) else { return Err(format!("X-Asset-Files: {path}: no file {id}")) };
        if f.get_str("as").ok() != Some("asset") || f.contains_key("gone") {
            return Err(format!("X-Asset-Files: {path}: {id} wasn't uploaded as an asset"));
        }
        let key = f.get_str("sha256").unwrap_or_default().to_string();
        let ext = f.get_str("name").ok().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        out.insert(mdx_rs::parts::game_path(path), (key, ext));
    }
    Ok(out)
}

/// The most assets "alike" gives.
const ALIKE: usize = 50;

/// The least share of parts two models alike have (below: a common
/// sequence's length, a texture: nothing of the model).
const MODEL_ALIKE: f64 = 0.1;

/// GET /api/assets/<key>/alike: the assets like it, the likest first:
/// models by the parts they share (the share of either's parts, at least
/// [`MODEL_ALIKE`]), textures
/// by their perceptual hashes (bits differing, light and alpha: at most
/// 16). Each `{key, kind, score, posts}`: `posts` those with an upload
/// of it (`{id, title}`, newest first; an asset in none left out).
pub async fn alike(key: &str) -> crate::http::Reply {
    use crate::http::Reply;
    use futures_util::TryStreamExt;
    let Some(c) = assets() else { return Reply::error(503, "no database") };
    let Ok(Some(me)) = c.find_one(doc! { "_id": key }).await else { return Reply::error(404, "no such asset") };
    let mut found: Vec<(String, &'static str, f64)> = Vec::new();
    match me.get_str("kind").unwrap_or("") {
        "model" => {
            let mine: Vec<String> = me.get_array("parts").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
            let pipeline = vec![
                doc! { "$match": { "parts": { "$in": &mine }, "_id": { "$ne": key } } },
                doc! { "$project": { "parts": 1, "shared": { "$size": { "$setIntersection": ["$parts", &mine] } } } },
                doc! { "$sort": { "shared": -1 } },
                doc! { "$limit": 500 },
            ];
            let list: Vec<Document> = match c.aggregate(pipeline).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            let mine: std::collections::HashSet<&String> = mine.iter().collect();
            for d in &list {
                let theirs: std::collections::HashSet<String> = d.get_array("parts").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
                let shared = theirs.iter().filter(|p| mine.contains(p)).count();
                let all = mine.len() + theirs.len() - shared;
                let score = if all == 0 { 0.0 } else { shared as f64 / all as f64 };
                if score >= MODEL_ALIKE {
                    found.push((d.get_str("_id").unwrap_or("").into(), "model", score));
                }
            }
        }
        "texture" => {
            let (l, a) = (me.get_i64("light").unwrap_or(0) as u64, me.get_i64("alpha").unwrap_or(0) as u64);
            let list: Vec<Document> = match c.find(doc! { "kind": "texture", "_id": { "$ne": key } }).projection(doc! { "light": 1, "alpha": 1 }).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            for d in &list {
                let bits = (l ^ d.get_i64("light").unwrap_or(0) as u64).count_ones() + (a ^ d.get_i64("alpha").unwrap_or(0) as u64).count_ones();
                if bits <= 16 {
                    found.push((d.get_str("_id").unwrap_or("").into(), "texture", 1.0 - bits as f64 / 128.0));
                }
            }
        }
        _ => {}
    }
    found.sort_by(|x, y| y.2.total_cmp(&x.2));
    found.truncate(ALIKE);
    let keys: Vec<&String> = found.iter().map(|f| &f.0).collect();
    let files = crate::files::of_shas(&keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()).await;
    let ids: Vec<&str> = files.iter().filter_map(|f| f.get_str("_id").ok()).collect();
    let posts: Vec<Document> = match crate::db() {
        Some(db) => match db.collection::<Document>("post").find(doc! { "files": { "$in": &ids } }).projection(doc! { "title": 1, "files": 1 }).sort(doc! { "_id": -1 }).limit(500).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        None => Vec::new(),
    };
    let out: Vec<serde_json::Value> = found
        .iter()
        .filter_map(|(k, kind, score)| {
            let of: Vec<&str> = files.iter().filter(|f| f.get_str("sha256").ok() == Some(k.as_str())).filter_map(|f| f.get_str("_id").ok()).collect();
            let in_posts: Vec<serde_json::Value> = posts
                .iter()
                .filter(|p| p.get_array("files").is_ok_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| of.contains(&x)))))
                .map(|p| serde_json::json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "title": p.get_str("title").ok() }))
                .collect();
            (!in_posts.is_empty()).then(|| serde_json::json!({ "key": k, "kind": kind, "score": score, "posts": in_posts }))
        })
        .collect();
    Reply::json(200, serde_json::Value::Array(out).to_string())
}

/// A path's key: its kind, `:`, the path without its extension, `\\`,
/// lowercase (the game's names have no case): `t:units\\orc\\x` for
/// `Units/Orc/X.blp`. Kinds by the extension: `t` textures (.blp .tga
/// .dds), `m` models (.mdx .mdl). Found by the path alone, any of a
/// kind's formats; the assets layer reads extensions strictly all the
/// same (this is for finding).
pub fn path_key(path: &str) -> Result<String, String> {
    let p = path.trim().replace('/', "\\").to_ascii_lowercase();
    let (stem, ext) = match p.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !s.ends_with('\\') && !e.contains('\\') => (s, e),
        _ => return Err(format!("<gamepath>{path}: a file's path with its extension (.blp, .mdx ...)")),
    };
    let kind = match ext {
        "blp" | "tga" | "dds" => "t",
        "mdx" | "mdl" => "m",
        _ => return Err(format!("<gamepath>{path}: a texture (.blp .tga .dds) or a model (.mdx .mdl)")),
    };
    Ok(format!("{kind}:{}", stem.trim_start_matches('\\')))
}

#[cfg(test)]
#[path = "assets.test.rs"]
mod tests;
