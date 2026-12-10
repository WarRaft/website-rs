//! The model viewer's (README "Asset store": the model viewer on the
//! site): `GET /api/assets/<key>/view?seq=<n>` a model of the store as
//! the page draws it, mdx-rs `view`'s (the extension's viewer's form:
//! its animation baked, its particles), and what the page needs beside:
//! its animations, and each texture it draws with: its picture (the
//! site's, the first mip), its post, what can stand for it
//! (`<replaces>`). The textures aren't in it: the page loads their
//! pictures, so a variant picked is drawn at once.
//!
//! The body: `u32` the JSON's length, the JSON, then the `OBJECTS`
//! message's body (its textures named, without pixels). Made once a
//! model and animation, kept (the newest few).

use std::collections::HashMap;
use std::sync::Mutex;

use mongodb::bson::{Bson, Document, doc};
use serde_json::{Value, json};

use crate::http::{Reply, Req};

/// The models' views kept, newest last.
static KEPT: Mutex<Vec<((String, i64), bytes::Bytes)>> = Mutex::new(Vec::new());
const KEEP: usize = 32;
/// Frames baked a second, at most frames an animation (the extension's
/// viewer's `RATE`).
const RATE: mdx_rs::view::anim::Rate = mdx_rs::view::anim::Rate::Play(60.0, 1800);

/// A store key: 64 hex digits.
fn is_key(k: &str) -> bool {
    k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit())
}

pub async fn view(req: &Req, key: &str) -> Reply {
    if !is_key(key) {
        return Reply::error(404, "no such model");
    }
    let seq: i64 = req.query("seq").and_then(|s| s.parse().ok()).unwrap_or(-1);
    if let Some(b) = KEPT.lock().unwrap().iter().find(|(k, _)| k.0 == key && k.1 == seq).map(|(_, b)| b.clone()) {
        return Reply::new(200, "application/octet-stream", b).header("Cache-Control", "public, max-age=3600".into());
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    if !matches!(db.collection::<Document>("asset").find_one(doc! { "_id": key, "kind": "model" }).await, Ok(Some(_))) {
        return Reply::error(404, "no such model");
    }
    let Ok(bytes) = tokio::fs::read(crate::files::path_of(key)).await else { return Reply::error(404, "the model's file is gone") };
    let made = tokio::task::spawn_blocking(move || made(&bytes, seq)).await;
    let Ok(Ok((mut info, paths, objects))) = made else { return Reply::error(422, "not a model the viewer reads") };
    info["textures"] = json!(textures(&paths).await);
    let info = info.to_string();
    let mut out = Vec::with_capacity(4 + info.len() + objects.len());
    out.extend_from_slice(&(info.len() as u32).to_le_bytes());
    out.extend_from_slice(info.as_bytes());
    out.extend_from_slice(&objects);
    let out = bytes::Bytes::from(out);
    {
        let mut kept = KEPT.lock().unwrap();
        kept.retain(|(k, _)| !(k.0 == key && k.1 == seq));
        kept.push(((key.to_string(), seq), out.clone()));
        if kept.len() > KEEP {
            kept.remove(0);
        }
    }
    Reply::new(200, "application/octet-stream", out).header("Cache-Control", "public, max-age=3600".into())
}

/// The model drawn at its animation `seq` (-1: its Stand, else its
/// first): the JSON's start (its animations, which is shown), the
/// textures' paths in their order, the `OBJECTS` body.
fn made(bytes: &[u8], seq: i64) -> Result<(Value, Vec<String>, Vec<u8>), String> {
    use mdx_rs::view;
    let m = mdx_rs::parse_file(bytes).map_err(|e| e.to_string())?;
    let seqs = m.sequences();
    let chosen = if seq >= 0 && (seq as usize) < seqs.len() {
        Some(seq as usize)
    } else {
        seqs.iter().position(|s| s.name.text().to_ascii_lowercase().starts_with("stand")).or((!seqs.is_empty()).then_some(0))
    };
    let shown = view::only(&m, chosen);
    let (mut paths, mut index) = (Vec::<String>::new(), HashMap::<String, i32>::new());
    let mut texture = |file: &str| -> i32 {
        let k = file.to_ascii_lowercase();
        if let Some(&i) = index.get(&k) {
            return i;
        }
        paths.push(file.to_string());
        index.insert(k, paths.len() as i32 - 1);
        paths.len() as i32 - 1
    };
    let mut model = view::draw("model", &shown, &[], &mut texture, RATE, &[]);
    // One, where the model is: red's team colour.
    let mut one = vec![0.0f32; view::INSTANCE];
    one[4..7].copy_from_slice(&[1.0, 1.0, 1.0]);
    one[7..10].copy_from_slice(&[1.0, 1.0, 1.0]);
    one[10..13].copy_from_slice(&[1.0, 0.012, 0.012]);
    model.instances = one;
    let textures: Vec<view::Texture> = paths.iter().map(|p| view::Texture { path: p.clone(), ..Default::default() }).collect();
    let objects = view::encode_objects(0, 0, &textures, &[model], &[]);
    let sequences: Vec<Value> = seqs.iter().map(|s| json!({ "name": s.name.text(), "start": s.start, "end": s.end, "looping": s.flags & 1 == 0 })).collect();
    Ok((json!({ "sequences": sequences, "sequence": chosen }), paths, objects))
}

/// Each texture drawn: `{path, key, picture, post, variants}`: the
/// store's by its key (a `<key>.blp` the model names), else the game's
/// path's post (`<gamepath>`); what can stand for it.
async fn textures(paths: &[String]) -> Vec<Value> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    let named_key = |p: &str| -> Option<String> {
        let (stem, _) = p.rsplit_once('.')?;
        is_key(stem).then(|| stem.to_ascii_lowercase())
    };
    // The game's paths' posts.
    let keys: Vec<String> = paths.iter().filter(|p| named_key(p).is_none()).filter_map(|p| crate::assets::path_key(p).ok()).collect();
    let mut by_path: HashMap<String, (String, String, Vec<String>)> = HashMap::new();
    if let Ok(cur) = db.collection::<Document>("post").find(doc! { "gamepaths": { "$in": &keys }, "kind": "texture", "deleted": { "$exists": false } }).projection(doc! { "gamepaths": 1, "title": 1, "files": 1 }).await {
        for p in cur.try_collect::<Vec<Document>>().await.unwrap_or_default() {
            let id = p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
            let files: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
            for g in p.get_array("gamepaths").into_iter().flatten().filter_map(Bson::as_str) {
                by_path.entry(g.to_string()).or_insert_with(|| (id.clone(), p.get_str("title").unwrap_or("").to_string(), files.clone()));
            }
        }
    }
    let shas: HashMap<String, String> = crate::files::by_ids(&by_path.values().flat_map(|v| v.2.clone()).collect::<Vec<_>>()).await.iter().filter_map(|f| Some((f.get_str("_id").ok()?.to_string(), f.get_str("sha256").ok()?.to_string()))).collect();
    let mut out: Vec<Value> = Vec::new();
    for p in paths {
        let mut v = json!({ "path": p });
        let key = match named_key(p) {
            Some(k) => Some(k),
            None => crate::assets::path_key(p).ok().and_then(|k| by_path.get(&k)).and_then(|(id, title, files)| {
                v["post"] = json!({ "id": id, "title": title });
                files.iter().find_map(|f| shas.get(f)).cloned()
            }),
        };
        if let Some(k) = key {
            v["picture"] = json!(crate::assets::texture_url(&k).await);
            v["key"] = json!(k);
        }
        out.push(v);
    }
    // A store texture's post (by its file).
    let store: Vec<String> = out.iter().filter(|v| v["post"].is_null()).filter_map(|v| v["key"].as_str().map(String::from)).collect();
    let posts = crate::assets::posts_of(&store).await;
    for v in &mut out {
        if v["post"].is_null()
            && let Some((id, title, _)) = v["key"].as_str().and_then(|k| posts.get(k))
        {
            v["post"] = json!({ "id": id, "title": title });
        }
    }
    let keys: Vec<String> = out.iter().filter_map(|v| v["key"].as_str().map(String::from)).collect();
    let mut can = crate::assets::replacements(&keys).await;
    for v in &mut out {
        if let Some(list) = v["key"].as_str().and_then(|k| can.remove(k)) {
            v["variants"] = json!(list);
        }
    }
    out
}
