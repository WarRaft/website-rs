//! The asset store (README "Asset store"): what posts say of the game's
//! files they replace (`<gamepath>`, kept as keys), and the assets
//! themselves: a file uploaded `X-As: asset` (files.rs), a texture or a
//! model, kept by its key with what it's made of (`asset`, `_id` the
//! key, gone with its blob).
//!
//! A texture's key is its first mip's pixels (blp-rs `key`: what 1.26a
//! draws), its bytes kept as the first upload of them sent them (another
//! file of the same pixels: the same texture). A model's: the SHA-256 of
//! its MDX (an MDL read into one) without the paths it names (mdx-rs
//! `undress`), and so it's kept: one model whatever it's dressed in.
//! What an upload of it is dressed in is the upload's (a file's `slots`,
//! [`Slot`]), or a post's element's (elements.rs): each place a file
//! goes, the name there, the asset it is (`X-Asset-Files`: the model's
//! paths to their files' ids; else the game's file at that path). Given
//! out, a model has its paths written in again ([`given`]).
//!
//! Every key is made here, from what was sent; a client's word isn't
//! asked for. A model's parts (mdx-rs `parts`) kept: models alike share
//! them.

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
        "light": light as i64, "alpha": alpha as i64, "small": small(&img),
    };
    Ok(Made { key, bytes, record })
}

/// A side of [`small`].
const SMALL: u32 = 16;

/// An icon's size (the game's command buttons'), and its frame's width.
const ICON: (u32, u32) = (64, 64);
const ICON_FRAME: u32 = 6;

/// A texture's picture 16x16, its light alone (areas averaged): what two
/// alike are compared by ([`textures_alike`]). An icon's without its
/// frame: that's the same on all of them.
fn small(img: &blp::RgbaImage) -> Bson {
    let (w, h) = img.dimensions();
    let off = if (w, h) == ICON { ICON_FRAME } else { 0 };
    let cell = |i: u32, side: u32| (i * side / SMALL, ((i + 1) * side / SMALL).max(i * side / SMALL + 1));
    let mut bytes = Vec::with_capacity((SMALL * SMALL) as usize);
    for y in 0..SMALL {
        for x in 0..SMALL {
            let ((x0, x1), (y0, y1)) = (cell(x, w - 2 * off), cell(y, h - 2 * off));
            let mut sum = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = img.get_pixel(off + sx, off + sy);
                    sum += 299 * p[0] as u64 + 587 * p[1] as u64 + 114 * p[2] as u64;
                }
            }
            bytes.push((sum / (1000 * (x1 - x0) as u64 * (y1 - y0) as u64)) as u8);
        }
    }
    Bson::Binary(mongodb::bson::Binary { subtype: mongodb::bson::spec::BinarySubtype::Generic, bytes })
}

/// How alike two textures' records are (0..1), none: not alike. Their
/// hashes near (`light` at most 16 bits of 64 other, `alpha` 8: many a
/// picture is as near to one it has nothing to do with, but glows and
/// stars, all one blob to the next, aren't), and their [`small`]s one
/// picture: a correlation, so a skin in other colours, lighter or darker,
/// is found. Icons alike more: small things on black all look so.
/// Measured on 1.26a's textures (2026-12-31): by the hashes alone 9 of 10
/// pairs were nothing alike.
fn textures_alike(a: &Document, b: &Document) -> Option<f64> {
    let bits = |k: &str| (a.get_i64(k).unwrap_or(0) ^ b.get_i64(k).unwrap_or(0)).count_ones();
    if bits("light") > 16 || bits("alpha") > 8 {
        return None;
    }
    let (x, y) = (a.get_binary_generic("small").ok()?, b.get_binary_generic("small").ok()?);
    if x.len() != y.len() || x.is_empty() {
        return None;
    }
    let mean = |v: &[u8]| v.iter().map(|&p| p as f64).sum::<f64>() / v.len() as f64;
    let (mx, my) = (mean(x), mean(y));
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (&p, &q) in x.iter().zip(y) {
        let (p, q) = (p as f64 - mx, q as f64 - my);
        (xy, xx, yy) = (xy + p * q, xx + p * p, yy + q * q);
    }
    // One flat colour is like nothing (and everything).
    if xx == 0.0 || yy == 0.0 {
        return None;
    }
    let score = xy / (xx * yy).sqrt();
    let icon = |d: &Document| d.get_i64("width") == Ok(ICON.0 as i64) && d.get_i64("height") == Ok(ICON.1 as i64);
    (score >= if icon(a) || icon(b) { 0.9 } else { 0.8 }).then_some(score.min(1.0))
}

/// A place in a model a file goes (a texture's, `0`, `1` ...; a particle
/// emitter's model's, `e0` ...), as an upload or an element fills it.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub slot: String,
    /// The name the model asked for (an upload's; empty: not said).
    pub name: String,
    /// The asset it is (none: missing).
    pub key: Option<String>,
}

impl Slot {
    /// What it's called: the game's path of a game's file (the name asked
    /// for, if that's where it is), else the name asked for, else its key.
    pub fn path(&self) -> String {
        match &self.key {
            Some(k) => match crate::game_files::path(k) {
                Some(p) if crate::game_files::key_at(&self.name) != Some(k) => p.to_string(),
                _ if self.name.is_empty() => format!("{k}.{}", if self.slot.contains('e') { "mdx" } else { "blp" }),
                _ => self.name.clone(),
            },
            None => self.name.clone(),
        }
    }

    pub fn doc(&self) -> Document {
        let mut d = doc! { "slot": &self.slot, "name": &self.name };
        if let Some(k) = &self.key {
            d.insert("key", k);
        }
        d
    }
}

/// A file's `slots` (a model's upload's), or an element's.
pub fn slots_of(d: &Document) -> Vec<Slot> {
    let of = |s: &Document| Some(Slot { slot: s.get_str("slot").ok()?.into(), name: s.get_str("name").unwrap_or("").into(), key: s.get_str("key").ok().map(String::from) });
    d.get_array("slots").into_iter().flatten().filter_map(Bson::as_document).filter_map(of).collect()
}

fn slot_name(at: mdx_rs::parts::Named) -> String {
    match at {
        mdx_rs::parts::Named::Texture(i) => i.to_string(),
        mdx_rs::parts::Named::EmitterModel(i) => format!("e{i}"),
    }
}

/// What the kept parts are ([`parts_of`], the kinds [`weight`] gives any):
/// changed with them, and at start every model's are made anew.
const PARTS_V: i32 = 1;

/// A model's parts as its record keeps them, to be found by: `kind:hash`
/// (the kind says what it weighs, [`weight`]), each once, those that
/// weigh nothing left out.
fn parts_of(m: &mdx_rs::Model) -> Vec<String> {
    let mut out: Vec<String> = mdx_rs::parts::parts(m).iter().map(|p| format!("{}:{}", p.kind, p.hex())).filter(|p| weight(p) > 0.0).collect();
    out.sort();
    out.dedup();
    out
}

/// A model (.mdx .mdl) as an asset, and what this upload of it is dressed
/// in: the files given (`named`: a path as the game finds it → the
/// asset's key), else the game's at those paths, else missing.
pub fn model(bytes: &[u8], ext: &str, named: &HashMap<String, String>) -> Result<(Made, Vec<Slot>), String> {
    let mut m = match ext {
        "mdl" => mdx_rs::mdl::parse(bytes).map_err(|e| format!("not read as MDL: {e}"))?,
        _ => mdx_rs::parse(bytes).map_err(|e| format!("not read as MDX: {e}"))?,
    };
    let slots: Vec<Slot> = mdx_rs::parts::undress(&mut m)
        .into_iter()
        .map(|(at, name)| {
            let key = named.get(&mdx_rs::parts::game_path(&name)).cloned().or_else(|| crate::game_files::key_at(&name).map(String::from));
            Slot { slot: slot_name(at), name, key }
        })
        .collect();
    let bytes = m.to_bytes().map_err(|e| format!("not written as MDX: {e}"))?;
    let key = crate::files::sha_hex(&bytes);
    let parts = parts_of(&m);
    let places: Vec<&String> = slots.iter().map(|s| &s.slot).collect();
    let record = doc! { "_id": &key, "kind": "model", "ext": "mdx", "parts": parts, "parts_v": PARTS_V, "places": places };
    Ok((Made { key, bytes, record }, slots))
}

/// A model kept (`bytes`) with `to`'s path in each place it gives one.
pub fn dressed(bytes: &[u8], to: impl Fn(&str) -> Option<String>) -> Option<Vec<u8>> {
    let mut m = mdx_rs::parse(bytes).ok()?;
    mdx_rs::parts::dress(&mut m, |at| to(&slot_name(at)));
    m.to_bytes().ok()
}

/// A model kept as it's given out: each place the name it had as it was
/// uploaded, the game's files their paths in the game.
pub fn given(bytes: &[u8], slots: &[Slot]) -> Option<Vec<u8>> {
    dressed(bytes, |at| slots.iter().find(|s| s.slot == at).map(Slot::path))
}

/// The extension an asset's bytes are kept with (the first upload's).
pub async fn ext_of(key: &str) -> Option<String> {
    record(key).await?.get_str("ext").ok().map(String::from)
}

/// GET /api/assets/<key>: the asset as it's kept, for a map's
/// `assets.bni` (for_map.rs): a model without the paths it names. Never
/// the game's. Its address is its content: kept for ever.
pub async fn serve(key: &str) -> crate::http::Reply {
    use crate::http::Reply;
    let none = || Reply::error(404, "no such asset");
    if !crate::files::is_sha(key) {
        return none();
    }
    if crate::game_files::path(key).is_some() || crate::files::is_game(key).await {
        return Reply::error(403, "the game's file: in your own Warcraft III");
    }
    if crate::closed::is(key).await {
        return crate::closed::reply();
    }
    if record(key).await.is_none() {
        return none();
    }
    if crate::map_files::shut(key).await {
        return crate::map_files::reply();
    }
    let Ok(file) = tokio::fs::File::open(crate::files::path_of(key)).await else { return none() };
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    Reply::file("application/octet-stream", file, len)
        .header("Content-Disposition", "attachment".into())
        .header("Cache-Control", "public, max-age=31536000, immutable".into())
        .header("Content-Security-Policy", "default-src 'none'; sandbox".into())
}

/// GET /api/assets/<key>/given: a model as a preview's maker draws it
/// (previews.rs): its textures' paths written in, as it's usually worn
/// (elements.rs `usual`), or a look (looks.rs) as it is. Never the game's
/// or a closed one.
pub async fn serve_given(key: &str) -> crate::http::Reply {
    use crate::http::Reply;
    let none = || Reply::error(404, "no such model");
    let Some(r) = record(key).await.filter(|_| crate::files::is_sha(key)) else { return none() };
    let (key, slots) = match (r.get_str("kind"), r.get_str("model")) {
        (Ok("model"), _) => (key, crate::elements::usual(key).await),
        (Ok(crate::looks::KIND), Ok(model)) => (model, slots_of(&r)),
        _ => return none(),
    };
    if crate::game_files::path(key).is_some() || crate::files::is_game(key).await {
        return Reply::error(403, "the game's file: in your own Warcraft III");
    }
    if crate::closed::is(key).await {
        return crate::closed::reply();
    }
    if crate::map_files::shut(key).await {
        return crate::map_files::reply();
    }
    let at = crate::files::path_of(key);
    let Ok(Some(bytes)) = tokio::task::spawn_blocking(move || std::fs::read(at).ok().and_then(|b| given(&b, &slots))).await else { return none() };
    Reply::new(200, "application/octet-stream", bytes).header("Content-Disposition", "attachment".into()).header("Cache-Control", "no-cache".into())
}

/// Whether `ext` is an asset's (a texture's, a model's).
pub fn is_asset_ext(ext: &str) -> bool {
    matches!(ext, "blp" | "tga" | "dds" | "mdx" | "mdl")
}

fn assets() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("asset"))
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("asset");
    for keys in [doc! { "parts": 1 }, doc! { "kind": 1 }, doc! { "posts": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    db.collection::<Document>("file").create_index(mongodb::IndexModel::builder().keys(doc! { "slots.key": 1 }).build()).await?;
    Ok(())
}

/// An old model's record (`start`'s) and all of it kept anew.
async fn moved(was: &Document) -> Result<(), String> {
    let key = was.get_str("_id").unwrap_or("").to_string();
    let at = crate::files::path_of(&key);
    let made = tokio::task::spawn_blocking(move || {
        let b = std::fs::read(at).map_err(|e| e.to_string())?;
        // What it named by a key: that asset.
        let m = mdx_rs::parse(&b).map_err(|e| e.to_string())?;
        let named = mdx_rs::parts::files(&m).into_iter().filter_map(|(_, p)| Some((mdx_rs::parts::game_path(&p), p.rsplit_once('.').map(|(s, _)| s.to_string()).filter(|s| crate::files::is_sha(s))?))).collect();
        model(&b, "mdx", &named)
    });
    let (mut made, slots) = made.await.map_err(|e| e.to_string())??;
    for k in ["preview", "animation", "preview_by", "preview_at", "preview_stale", "preview_failed"] {
        if let Some(v) = was.get(k) {
            made.record.insert(k, v);
        }
    }
    crate::files::rekey(&key, made, &slots).await.map_err(String::from)
}

/// At start: models kept with the paths they name in them (before
/// 2026-12-16: `uses`, `paths`) kept without, each by its new key: the
/// bytes written, its files given their `slots`, its preview moved, the
/// old ones gone. Broken off: gone on with at the next start.
pub async fn start(db: &mongodb::Database) -> mongodb::error::Result<()> {
    use futures_util::TryStreamExt;
    let c = db.collection::<Document>("asset");
    let old: Vec<Document> = c.find(doc! { "kind": "model", "places": { "$exists": false } }).await?.try_collect().await?;
    // Several at a time (it's the database that's waited for, and nobody
    // is served yet); one that failed (two of one new key at once) again, alone.
    use futures_util::StreamExt;
    let again: Vec<&Document> = futures_util::stream::iter(&old).map(|was| async move { if moved(was).await.is_ok() { None } else { Some(was) } }).buffer_unordered(16).filter_map(|r| async move { r }).collect().await;
    let mut left = 0;
    for was in again {
        if let Err(e) = moved(was).await {
            eprintln!("[assets] {}: not kept anew: {e}", was.get_str("_id").unwrap_or(""));
            left += 1;
        }
    }
    let done = old.len() - left;
    if !old.is_empty() {
        println!("[assets] {done} of {} models kept without the paths they name", old.len());
    }
    kinds(&c).await?;
    // (Apart: the site needn't wait for it.)
    tokio::spawn(smalls(c.clone()));
    let _ = c.update_many(doc! { "$or": [{ "uses": { "$exists": true } }, { "paths": { "$exists": true } }, { "path_keys": { "$exists": true } }] }, doc! { "$unset": { "uses": "", "paths": "", "path_keys": "" } }).await?;
    // What isn't there any more.
    for i in ["uses_1", "path_keys_1"] {
        let _ = c.drop_index(i).await;
    }
    Ok(())
}

/// At start: models whose parts were kept otherwise ([`PARTS_V`]; before
/// 2026-12-31 without their kinds) given them, read from their bytes again.
async fn kinds(c: &mongodb::Collection<Document>) -> mongodb::error::Result<()> {
    use futures_util::{StreamExt, TryStreamExt};
    let old: Vec<Document> = c.find(doc! { "kind": "model", "parts_v": { "$ne": PARTS_V } }).projection(doc! { "_id": 1 }).await?.try_collect().await?;
    if old.is_empty() {
        return Ok(());
    }
    let done = futures_util::stream::iter(&old)
        .map(|d| async move {
            let key = d.get_str("_id").unwrap_or("").to_string();
            let at = crate::files::path_of(&key);
            let read = tokio::task::spawn_blocking(move || std::fs::read(at).map_err(|e| e.to_string()).and_then(|b| mdx_rs::parse(&b).map_err(|e| e.to_string())).map(|m| parts_of(&m)));
            let kept = match read.await.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(parts) => c.update_one(doc! { "_id": &key }, doc! { "$set": { "parts": parts, "parts_v": PARTS_V } }).await.map(|_| ()).map_err(|e| e.to_string()),
                Err(e) => Err(e),
            };
            if let Err(e) = &kept {
                eprintln!("[assets] {key}: its parts not kept anew: {e}");
            }
            kept.is_ok()
        })
        .buffer_unordered(16)
        .filter(|ok| std::future::ready(*ok))
        .count()
        .await;
    println!("[assets] {done} of {} models' parts kept anew", old.len());
    Ok(())
}

/// After the start: textures kept without their [`small`] (before
/// 2026-12-31) given it, their files read again; till then they're like nothing.
async fn smalls(c: mongodb::Collection<Document>) {
    use futures_util::{StreamExt, TryStreamExt};
    let old: Vec<Document> = match c.find(doc! { "kind": "texture", "small": { "$exists": false } }).projection(doc! { "_id": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return,
    };
    if old.is_empty() {
        return;
    }
    let (c, all) = (&c, old.len());
    let keys: Vec<String> = old.iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect();
    let done = futures_util::stream::iter(keys)
        .map(|key| async move {
            let at = crate::files::path_of(&key);
            let read = tokio::task::spawn_blocking(move || std::fs::read(at).map_err(|e| e.to_string()).and_then(|b| blp::key::first_mip(&b).map_err(|e| format!("{e:?}"))).map(|i| small(&i)));
            let kept = match read.await.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(small) => c.update_one(doc! { "_id": &key }, doc! { "$set": { "small": small } }).await.map(|_| ()).map_err(|e| e.to_string()),
                Err(e) => Err(e),
            };
            if let Err(e) = &kept {
                eprintln!("[assets] {key}: its small picture not kept: {e}");
            }
            kept.is_ok()
        })
        .buffer_unordered(2)
        .filter(|ok| std::future::ready(*ok))
        .count()
        .await;
    println!("[assets] {done} of {} textures given their small pictures", all);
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

/// A texture as the viewer draws it (`derived::SKIN`) by its key: an
/// upload's, given to anyone; else none (its tile is drawn).
pub async fn skin_url(key: &str) -> Option<String> {
    if crate::game_files::path(key).is_some() || crate::files::is_game(key).await || crate::closed::is(key).await {
        return None;
    }
    crate::files::short_of(key).await.map(|s| crate::derived::SKIN.url(&s))
}

/// What a model is dressed in, for its post: each place (`slot`) its
/// path, its asset (`key`, none: missing), its picture, its post, its
/// file to download (none: the game's), what can stand for it
/// (`variants`). A file in several places: once.
pub async fn textures_of(slots: &[Slot]) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let mut seen = std::collections::HashSet::new();
    let slots: Vec<&Slot> = slots.iter().filter(|s| seen.insert((s.key.clone(), s.path().to_lowercase()))).collect();
    let keys: Vec<String> = slots.iter().filter_map(|s| s.key.clone()).collect();
    let posts = posts_of(&keys).await;
    let files: Vec<Document> = match crate::db() {
        Some(db) if !keys.is_empty() => match db.collection::<Document>("file").find(doc! { "sha256": { "$in": &keys }, "as": "asset", "gone": { "$ne": true }, "game": { "$ne": true }, "uploading": { "$ne": true } }).projection(doc! { "sha256": 1, "name": 1 }).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        _ => Vec::new(),
    };
    let mut can = replacements(&keys).await;
    let mut out = Vec::new();
    for s in slots {
        let mut v = serde_json::json!({ "slot": s.slot, "path": s.path(), "key": s.key });
        if let Some(k) = &s.key {
            v["picture"] = serde_json::json!(texture_url(k).await);
            if let Some(f) = files.iter().find(|f| f.get_str("sha256") == Ok(k.as_str())) {
                let (id, name) = (f.get_str("_id").unwrap_or(""), f.get_str("name").unwrap_or("texture"));
                let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
                v["file"] = serde_json::json!({ "url": format!("/files/{id}/{enc}"), "name": name });
            }
            if let Some((id, title, kind)) = posts.get(k) {
                v["post"] = serde_json::json!({ "id": id, "title": title, "kind": kind });
            }
            if let Some(list) = can.remove(k) {
                v["variants"] = serde_json::json!(list);
            }
        }
        out.push(v);
    }
    out
}

/// What a texture can stand for (`<replaces>`: the textures `keys`, in
/// its order): each `{id, title, key, picture, gamepaths}`, its post's
/// `id` and `title` (a texture in no post: left out).
pub async fn texture_posts(keys: &[String]) -> Vec<serde_json::Value> {
    let posts = posts_of(keys).await;
    let mut out = Vec::new();
    for k in keys {
        let Some((id, title, kind)) = posts.get(k) else { continue };
        let path = crate::game_files::path(k);
        // In its model's post: called by its file too.
        let title = match path.filter(|_| kind == "model").and_then(|p| p.rsplit('\\').next()) {
            Some(f) => format!("{title}: {f}"),
            None => title.clone(),
        };
        let gamepaths: Vec<String> = path.and_then(|p| path_key(p).ok()).into_iter().collect();
        out.push(serde_json::json!({ "id": id, "title": title, "key": k, "picture": texture_url(k).await, "gamepaths": gamepaths }));
    }
    out
}

/// Textures that are variations of one another: a model's post says so of
/// its own texture, a game's texture's post of it (`<replaces>` there;
/// the game's two villagers, one model in two skins). What stands for one stands for each of them, and
/// each for the others, so a retexture needs to name only one.
#[derive(Default)]
pub struct Kin(Vec<Vec<String>>);

impl Kin {
    pub async fn read() -> Kin {
        use futures_util::TryStreamExt;
        let Some(db) = crate::db() else { return Kin::default() };
        let Ok(cur) = db.collection::<Document>("post").find(doc! { "variation": { "$gt": "" }, "deleted": { "$exists": false } }).projection(doc! { "variation": 1, "replaces": 1 }).sort(doc! { "_id": 1 }).await else { return Kin::default() };
        let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
        Kin::of(posts.iter().map(|p| p.get_array("replaces").into_iter().flatten().filter_map(Bson::as_str).chain(p.get_str("variation").ok()).map(String::from).collect()))
    }

    /// Groups with a texture in common are one.
    pub fn of(said: impl Iterator<Item = Vec<String>>) -> Kin {
        let mut groups: Vec<Vec<String>> = Vec::new();
        for mut new in said {
            let (met, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.iter().any(|k| new.contains(k)));
            groups = rest;
            let mut one: Vec<String> = met.into_iter().flatten().collect();
            one.append(&mut new);
            let mut seen = std::collections::HashSet::new();
            one.retain(|k| seen.insert(k.clone()));
            groups.push(one);
        }
        Kin(groups)
    }

    /// The others of `key`'s group.
    pub fn others<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a String> {
        self.0.iter().filter(move |g| g.iter().any(|k| k == key)).flatten().filter(move |k| *k != key)
    }

    /// `keys`, each followed by its group's others, once.
    pub fn all(&self, keys: &[String]) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        keys.iter().flat_map(|k| std::iter::once(k).chain(self.others(k))).filter(|k| seen.insert(*k)).cloned().collect()
    }
}

/// The textures that can stand for each of `keys` (their posts'
/// `<replaces>`, posts.rs `replaces`), newest first, then its variations
/// ([`Kin`]): each `{id, title, key, picture}`.
pub async fn replacements(keys: &[String]) -> HashMap<String, Vec<serde_json::Value>> {
    use futures_util::TryStreamExt;
    let mut out: HashMap<String, Vec<serde_json::Value>> = HashMap::new();
    let Some(db) = crate::db() else { return out };
    if keys.is_empty() {
        return out;
    }
    let kin = Kin::read().await;
    let asked = kin.all(keys);
    let Ok(cur) = db.collection::<Document>("post").find(doc! { "replaces": { "$in": &asked }, "kind": "texture", "deleted": { "$exists": false } }).sort(doc! { "_id": -1 }).projection(doc! { "title": 1, "files": 1, "replaces": 1 }).limit(500).await else { return out };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let files: Vec<String> = posts.iter().flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    let by_id: HashMap<String, String> = crate::files::by_ids(&files).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    for p in &posts {
        let Some(key) = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).find_map(|f| by_id.get(f)) else { continue };
        let v = serde_json::json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "title": p.get_str("title").unwrap_or(""), "key": key, "picture": texture_url(key).await });
        let stands: Vec<String> = p.get_array("replaces").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
        let stands = kin.all(&stands);
        for k in keys.iter().filter(|k| *k != key && stands.contains(k)) {
            out.entry(k.clone()).or_default().push(v.clone());
        }
    }
    for k in keys {
        let others: Vec<String> = kin.others(k).cloned().collect();
        if !others.is_empty() {
            let list = out.entry(k.clone()).or_default();
            for v in texture_posts(&others).await {
                if !list.iter().any(|x| x["key"] == v["key"]) {
                    list.push(v);
                }
            }
        }
    }
    out
}

/// The models dressed in the textures `keys` (an upload's `slots`, a
/// post's elements), for a texture's post: each model's post (`id`,
/// `title`, its preview), at most 200.
pub async fn models_using(keys: &[String]) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    if keys.is_empty() {
        return Vec::new();
    }
    let files = db.collection::<Document>("file").distinct("_id", doc! { "slots.key": { "$in": keys }, "gone": { "$ne": true } }).await.unwrap_or_default();
    let wanted = doc! { "deleted": { "$exists": false }, "$or": [{ "files": { "$in": files }, "kind": "model" }, { "element_keys": { "$in": keys }, "elements.model": { "$exists": true } }] };
    let Ok(cur) = db.collection::<Document>("post").find(wanted).projection(doc! { "title": 1, "files": 1, "elements.model": 1 }).limit(200).await else { return Vec::new() };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    // Each one's model: its element's, else its file's.
    let ids: Vec<String> = posts.iter().flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    let of_file: HashMap<String, String> = crate::files::by_ids(&ids).await.iter().filter(|f| f.contains_key("slots")).filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    let model_of = |p: &Document| -> Option<String> {
        let own = p.get_array("elements").into_iter().flatten().filter_map(Bson::as_document).find_map(|b| b.get_str("model").ok()).map(String::from);
        own.or_else(|| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).find_map(|f| of_file.get(f)).cloned())
    };
    let models: Vec<String> = posts.iter().filter_map(model_of).collect();
    let previews = crate::previews::of(&models).await;
    let still_ids: Vec<Bson> = previews.values().map(|(s, _)| Bson::String(s.clone())).collect();
    let stills = crate::files::json_of(&still_ids).await;
    let mut out: Vec<serde_json::Value> = posts
        .iter()
        .map(|p| {
            let preview = model_of(p).and_then(|k| previews.get(&k).cloned()).and_then(|(s, _)| stills.iter().find(|f| f["id"].as_str() == Some(s.as_str()))).map(|f| f["url"].clone());
            serde_json::json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "title": p.get_str("title").unwrap_or(""), "preview": preview })
        })
        .collect();
    out.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    out
}

/// How many models wear the texture `key` (uploads' dressings).
pub async fn worn_by(key: &str) -> usize {
    let Some(db) = crate::db() else { return 0 };
    db.collection::<Document>("file").distinct("sha256", doc! { "slots.key": key, "gone": { "$ne": true } }).await.map_or(0, |l| l.len())
}

/// Whether something is made of the asset `key` (a post's element, a
/// deleted one's that may be restored, a model's upload, a map whose
/// `assets.bni` names it while its bytes are here: files.rs
/// `map_assets`): its bytes stay though nobody's file has them (files.rs
/// `drop_empty`). Gone with the last of them. A map that has it in itself
/// (map_files.rs) holds it too.
pub async fn used(key: &str) -> bool {
    crate::map_files::has(key).await || used_by_posts(key).await
}

/// [`used`], but by what's in maps' archives.
pub async fn used_by_posts(key: &str) -> bool {
    let Some(db) = crate::db() else { return true };
    for (c, filter) in [
        ("post", doc! { "element_keys": key }),
        ("post_gone", doc! { "post.element_keys": key }),
        ("file", doc! { "slots.key": key, "gone": { "$ne": true } }),
        ("file", doc! { "asset_keys": key, "gone": { "$ne": true } }),
    ] {
        // Not known (the database): kept.
        if !matches!(db.collection::<Document>(c).find_one(filter).projection(doc! { "_id": 1 }).await, Ok(None)) {
            return true;
        }
    }
    false
}

/// What the asset `key` is (`texture`, `model`): the store's, or the
/// game's nobody sent yet (known all the same); none: no such asset.
pub async fn kind(key: &str) -> Option<String> {
    if let Some(r) = record(key).await {
        return r.get_str("kind").ok().map(String::from);
    }
    let path = path_key(crate::game_files::path(key)?).ok()?;
    Some(if path.starts_with("t:") { "texture" } else { "model" }.into())
}

/// The record of the asset `key`.
pub async fn record(key: &str) -> Option<Document> {
    assets()?.find_one(doc! { "_id": key }).await.ok()?
}

/// An asset's record kept (once: the same key, the same asset).
pub async fn keep(record: Document) -> bool {
    let Some(c) = assets() else { return false };
    let Ok(id) = record.get_str("_id").map(String::from) else { return false };
    // The places another upload of the same model fills too.
    let mut record = record;
    let mut update = doc! {};
    if let Some(p) = record.remove("places") {
        update.insert("$addToSet", doc! { "places": { "$each": p } });
    }
    update.insert("$setOnInsert", record);
    c.update_one(doc! { "_id": id }, update).upsert(true).await.is_ok()
}

/// The assets `keys` known only from maps (map_files.rs), or in a post now.
pub async fn from_map(keys: &[String], is: bool) {
    let Some(c) = assets().filter(|_| !keys.is_empty()) else { return };
    let (now, set) = if is { (doc! { "$ne": true }, doc! { "$set": { "from_map": true } }) } else { (doc! { "$exists": true }, doc! { "$unset": { "from_map": "" } }) };
    if let Err(e) = c.update_many(doc! { "_id": { "$in": keys }, "from_map": now }, set).await {
        eprintln!("[assets] from maps: {e}");
    }
}

/// Its blob gone: its record too.
pub async fn forget(key: &str) {
    if let Some(c) = assets() {
        let _ = c.delete_one(doc! { "_id": key }).await;
    }
}

/// Records of no blob (a reboot between the two): gone (a look's has none
/// of its own: looks.rs).
pub async fn repair() {
    let (Some(c), Some(db)) = (assets(), crate::db()) else { return };
    let Ok(cur) = c.find(doc! { "kind": { "$ne": crate::looks::KIND } }).projection(doc! { "_id": 1 }).await else { return };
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
/// id"}`): each an asset's file's key, by the path as the game finds it.
pub async fn named(given: &str) -> Result<HashMap<String, String>, String> {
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
        out.insert(mdx_rs::parts::game_path(path), f.get_str("sha256").unwrap_or_default().to_string());
    }
    Ok(out)
}

/// The most assets "alike" gives.
const ALIKE: usize = 50;

/// The most posts "alike" gives.
const ALIKE_POSTS: usize = 24;

/// The least share of their parts, by weight, two models alike have.
const MODEL_ALIKE: f64 = 0.07;

/// What a part (`kind:hash`) says of two models being alike: their
/// geometry most; the bones and the effects some, how it moves (whatever
/// the animation's called) less; a material, an attachment little; an
/// animation's name and length (hundreds of models have the same
/// "Stand"), a texture's place, a camera, a collision shape nothing.
/// Measured on 1.26a's models (2026-12-31).
fn weight(part: &str) -> f64 {
    match part.split(':').next().unwrap_or("") {
        "geoset" | "geoset_shape" => 10.0,
        "skeleton" | "emitter2" | "ribbon" | "prem" => 2.0,
        "motion" | "light" => 1.0,
        "sequence" | "sequence_shape" | "texture" | "global_sequences" | "cams" | "clid" => 0.0,
        _ => 0.5,
    }
}

/// The least weight of a part that makes a model worth comparing: with
/// none such shared, it's not alike.
const TELLING: f64 = 2.0;

/// How alike two models are: the weight of the parts both have of the
/// weight of all either has (0..1).
fn likeness(a: &std::collections::HashSet<&str>, b: &std::collections::HashSet<&str>) -> f64 {
    let of = |parts: &mut dyn Iterator<Item = &&str>| parts.map(|p| weight(p)).sum::<f64>();
    let all = of(&mut a.union(b));
    if all == 0.0 { 0.0 } else { of(&mut a.intersection(b)) / all }
}

/// GET /api/posts/<id>/alike: the other posts with assets like the
/// post's own ([`alike_of`]), each with its likest's score, the likest
/// first, at most [`ALIKE_POSTS`]: `[{id, title, kind, score, preview,
/// minimap, animation, tags}]` (a tile's). One request for all its assets: one of
/// each (51 models in a post) went over nginx's limit, and the viewer's
/// own got a 429.
pub async fn alike(req: &crate::http::Req, id: &str) -> crate::http::Reply {
    use crate::http::Reply;
    let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(id) else { return Reply::error(404, "no such post") };
    let Ok(Some(p)) = crate::moved::post(oid).await else { return Reply::error(404, "no such post") };
    let files: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    let mut keys: Vec<String> = crate::files::by_ids(&files).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter_map(|f| f.get_str("sha256").ok().map(String::from)).collect();
    keys.sort();
    keys.dedup();
    let own = p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
    Reply::json(200, serde_json::Value::Array(alike_tiles(&keys, &own, &crate::tags::lang(req)).await).to_string())
}

/// The posts with assets like `keys` ([`alike`]'s), but the post `own`.
pub async fn alike_tiles(keys: &[String], own: &str, lang: &str) -> Vec<serde_json::Value> {
    use futures_util::StreamExt;
    let lists: Vec<Vec<serde_json::Value>> = futures_util::stream::iter(keys.to_vec()).map(|k| async move { alike_of(&k).await }).buffered(4).collect().await;
    let mut found = by_post(lists.concat(), own);
    found.truncate(ALIKE_POSTS);
    let ids: Vec<_> = found.iter().filter_map(|q| mongodb::bson::oid::ObjectId::parse_str(q["id"].as_str()?).ok()).collect();
    let mut tiles = crate::posts::tiles(&ids, lang).await;
    for q in &mut found {
        if let Some(serde_json::Value::Object(t)) = q["id"].as_str().and_then(|id| tiles.remove(id))
            && let Some(q) = q.as_object_mut()
        {
            q.extend(t);
        }
    }
    found
}

/// The posts of the assets `found` ([`alike_of`]'s), but `own`: each once,
/// by its likest asset, the likest first.
fn by_post(found: Vec<serde_json::Value>, own: &str) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = Vec::new();
    for a in &found {
        let score = a["score"].as_f64().unwrap_or(0.0);
        for q in a["posts"].as_array().into_iter().flatten().filter(|q| q["id"] != own) {
            match out.iter_mut().find(|o| o["id"] == q["id"]) {
                Some(o) if o["score"].as_f64().unwrap_or(0.0) >= score => {}
                Some(o) => (o["score"], o["kind"]) = (score.into(), a["kind"].clone()),
                None => out.push(serde_json::json!({ "id": q["id"], "title": q["title"], "kind": a["kind"], "score": score })),
            }
        }
    }
    out.sort_by(|a, b| b["score"].as_f64().unwrap_or(0.0).total_cmp(&a["score"].as_f64().unwrap_or(0.0)));
    out
}

/// The assets like the asset `key`, the likest first:
/// models by the parts they share ([`likeness`], at least
/// [`MODEL_ALIKE`]), textures by their pictures
/// ([`textures_alike`]). Each `{key, kind, score, posts}`: `posts` those with an upload
/// of it (`{id, title}`, newest first; an asset in none left out, those
/// only maps have not looked at: `from_map`).
pub async fn alike_of(key: &str) -> Vec<serde_json::Value> {
    use futures_util::TryStreamExt;
    let Some(c) = assets() else { return Vec::new() };
    let Ok(Some(me)) = c.find_one(doc! { "_id": key }).await else { return Vec::new() };
    let mut found: Vec<(String, &'static str, f64)> = Vec::new();
    match me.get_str("kind").unwrap_or("") {
        "model" => {
            let mine: Vec<String> = me.get_array("parts").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
            let telling: Vec<&String> = mine.iter().filter(|p| weight(p) >= TELLING).collect();
            let pipeline = vec![
                doc! { "$match": { "parts": { "$in": &telling }, "_id": { "$ne": key }, "from_map": { "$ne": true } } },
                doc! { "$project": { "parts": 1, "shared": { "$size": { "$setIntersection": ["$parts", &telling] } } } },
                doc! { "$sort": { "shared": -1 } },
                doc! { "$limit": 500 },
            ];
            let list: Vec<Document> = match c.aggregate(pipeline).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            let mine: std::collections::HashSet<&str> = mine.iter().map(String::as_str).collect();
            for d in &list {
                let score = likeness(&mine, &d.get_array("parts").into_iter().flatten().filter_map(Bson::as_str).collect());
                if score >= MODEL_ALIKE {
                    found.push((d.get_str("_id").unwrap_or("").into(), "model", score));
                }
            }
        }
        "texture" => {
            let list: Vec<Document> = match c.find(doc! { "kind": "texture", "_id": { "$ne": key }, "from_map": { "$ne": true } }).projection(doc! { "light": 1, "alpha": 1, "small": 1, "width": 1, "height": 1 }).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            found.extend(list.iter().filter_map(|d| Some((d.get_str("_id").unwrap_or("").into(), "texture", textures_alike(&me, d)?))));
        }
        _ => {}
    }
    found.sort_by(|x, y| y.2.total_cmp(&x.2));
    found.truncate(ALIKE);
    let keys: Vec<&String> = found.iter().map(|f| &f.0).collect();
    let files = crate::files::of_shas(&keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()).await;
    let ids: Vec<&str> = files.iter().filter_map(|f| f.get_str("_id").ok()).collect();
    let posts: Vec<Document> = match crate::db() {
        Some(db) => match db.collection::<Document>("post").find(doc! { "files": { "$in": &ids }, "deleted": { "$exists": false } }).projection(doc! { "title": 1, "files": 1 }).sort(doc! { "_id": -1 }).limit(500).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        None => Vec::new(),
    };
    found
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
        .collect()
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

/// A path's key by its file's name alone (`t:x` for `Units/Orc/X.blp`).
pub fn name_key(path: &str) -> Option<String> {
    let k = path_key(path).ok()?;
    let (kind, stem) = k.split_once(':')?;
    Some(format!("{kind}:{}", stem.rsplit('\\').next()?))
}

/// What each name is of, `None` where different ones have it.
pub fn only_ones<T: PartialEq>(all: impl Iterator<Item = (String, T)>) -> HashMap<String, Option<T>> {
    let mut out: HashMap<String, Option<T>> = HashMap::new();
    for (name, of) in all {
        match out.entry(name) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(Some(of));
            }
            std::collections::hash_map::Entry::Occupied(mut e) => {
                if e.get().as_ref().is_some_and(|x| *x != of) {
                    e.insert(None);
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "assets.test.rs"]
mod tests;
