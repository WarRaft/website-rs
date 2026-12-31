//! A texture's own page, `/texture/<key>` (public/js/pages/texture.mjs):
//! one that came with a model has no post of its own, but what the site
//! knows of it it knows by its key (assets.rs): the models wearing it,
//! what can stand for it, those like it. Nothing is kept for it. One
//! posted by itself has its post for that, and the page leads there.

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Posts it lies in, at most.
const POSTS: i64 = 200;
/// Paths models ask for it by, at most.
const PATHS: usize = 10;

/// Its name: the game's file's, else an upload's, else the last part of a
/// path a model asks for it by.
fn name(game: Option<&str>, upload: Option<&str>, asked: Option<&str>) -> Option<String> {
    let last = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
    game.map(last).or_else(|| upload.map(String::from)).or_else(|| asked.map(last)).filter(|n| !n.is_empty())
}

/// Each path once, whatever its case, the first [`PATHS`].
pub fn once(paths: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths.filter(|p| !p.is_empty() && seen.insert(p.replace('/', "\\").to_lowercase())).take(PATHS).collect()
}

/// The paths the models' uploads ask for the texture `key` by, then those
/// maps have it at (one
/// written by its key is no name).
async fn asked(key: &str) -> Vec<String> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    let found: Vec<Document> = match db.collection::<Document>("file").find(doc! { "slots.key": key, "gone": { "$ne": true } }).projection(doc! { "slots": 1 }).sort(doc! { "_id": 1 }).limit(500).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let maps = crate::map_files::paths(key).await;
    once(found.iter().flat_map(crate::assets::slots_of).filter(|s| s.key.as_deref() == Some(key)).map(|s| s.name).chain(maps).filter(|n| !n.rsplit_once('.').is_some_and(|(stem, _)| crate::files::is_sha(stem))))
}

/// What each texture of `keys` is called ([`name`]; the paths models ask by aside).
async fn names(keys: &[String]) -> HashMap<String, String> {
    let files = crate::files::of_shas(keys).await;
    keys.iter()
        .filter_map(|k| {
            let upload = files.iter().find(|f| f.get_str("sha256") == Ok(k)).and_then(|f| f.get_str("name").ok());
            Some((k.clone(), name(crate::game_files::path(k), upload, None)?))
        })
        .collect()
}

/// What `/texture/<key>` is called and shows, for a link to it (embed.rs).
pub async fn shown(key: &str) -> Option<(String, Option<String>)> {
    if !crate::files::is_sha(key) || crate::assets::record(key).await?.get_str("kind") != Ok("texture") {
        return None;
    }
    let keys = [key.to_string()];
    let called = match names(&keys).await.remove(key) {
        Some(n) => Some(n),
        None => name(None, None, asked(key).await.first().map(String::as_str)),
    };
    Some((called.unwrap_or_else(|| key[..12].into()), crate::assets::texture_url(key).await))
}

/// GET /api/textures/<key>: `{key, name, width, height, picture, paths,
/// game, closed, file, own, credits, posts, used_by, replaced_by,
/// alike, maps, worn_in, greyed, icon_of, only, take}`. `own`: the post that's its alone (the page leads there);
/// `file`: to download (null: the game's, its access closed, or `only`
/// maps have it: map_files.rs); `maps`: tiles of those that have it,
/// `worn_in` of their models wearing it that are in no post;
/// `greyed` the twins maps have for it, an icon, `icon_of` the icons it's
/// the twin of there, tiles;
/// `take`: the asker may make a post of it;
/// `posts`: those it came with, tiles; `alike`: textures, `{key, name,
/// picture, score}`.
pub async fn one(req: &Req, key: &str) -> Reply {
    use futures_util::TryStreamExt;
    let none = || Reply::error(404, "no such texture");
    if !crate::files::is_sha(key) {
        return none();
    }
    let (Some(record), Some(db)) = (crate::assets::record(key).await, crate::db()) else { return none() };
    if record.get_str("kind") != Ok("texture") {
        return none();
    }
    let keys = [key.to_string()];
    let files: Vec<Document> = crate::files::of_shas(&keys).await.into_iter().filter(|f| f.get_str("as") == Ok("asset")).collect();
    let ids: Vec<&str> = files.iter().filter_map(|f| f.get_str("_id").ok()).collect();
    let posts: Vec<Document> = match db.collection::<Document>("post").find(doc! { "files": { "$in": &ids }, "deleted": { "$exists": false } }).projection(doc! { "title": 1, "kind": 1, "credits": 1 }).sort(doc! { "_id": 1 }).limit(POSTS).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let hex = |p: &Document| p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
    let own = posts.iter().find(|p| p.get_str("kind") == Ok("texture")).map(hex);
    let game = crate::game_files::path(key);
    let is_game = game.is_some() || crate::files::is_game(key).await;
    let closed = crate::closed::is(key).await;
    let lang = crate::tags::lang(req);
    let (only, maps, worn_in, (greyed, icon_of)) = tokio::join!(crate::map_files::only(key), crate::map_files::maps_with(&keys, &lang), crate::map_files::worn_in(key), crate::map_files::twins(key));
    let (paths, used_by, mut can, found, picture) = tokio::join!(asked(key), crate::assets::models_using(&keys), crate::assets::replacements(&keys), crate::assets::alike_of(key), crate::assets::texture_url(key));
    let paths = once(game.map(String::from).into_iter().chain(paths));
    let called = name(game, files.first().and_then(|f| f.get_str("name").ok()), paths.first().map(String::as_str)).unwrap_or_else(|| key[..12].into());
    let file = match ids.first().filter(|_| !is_game && !closed && !only) {
        Some(id) => crate::files::json_of(&[Bson::String(id.to_string())]).await.into_iter().next().map(|f| json!({ "url": f["url"], "name": f["name"], "size": f["size"] })),
        None => None,
    };
    let like: Vec<String> = found.iter().filter_map(|a| a["key"].as_str().map(String::from)).collect();
    let called_like = names(&like).await;
    let mut alike = Vec::new();
    for a in &found {
        let Some(k) = a["key"].as_str() else { continue };
        alike.push(json!({ "key": k, "name": called_like.get(k), "picture": crate::assets::texture_url(k).await, "score": a["score"] }));
    }
    let oids: Vec<_> = posts.iter().filter_map(|p| p.get_object_id("_id").ok()).collect();
    let mut tiles = crate::posts::tiles(&oids, &lang).await;
    let posts_json: Vec<Value> = posts
        .iter()
        .map(|p| {
            let mut v = tiles.remove(&hex(p)).unwrap_or_else(|| json!({ "tags": [] }));
            (v["id"], v["title"]) = (json!(hex(p)), json!(p.get_str("title").ok()));
            v
        })
        .collect();
    let credits: Vec<&str> = posts.first().and_then(|p| p.get_array("credits").ok()).into_iter().flatten().filter_map(Bson::as_str).collect();
    let v = json!({
        "key": key, "name": called, "width": record.get_i64("width").ok(), "height": record.get_i64("height").ok(), "picture": picture,
        "paths": paths, "game": is_game, "closed": closed, "file": file, "own": own, "credits": credits, "posts": posts_json,
        "used_by": used_by, "replaced_by": can.remove(key).unwrap_or_default(), "alike": alike,
        "maps": maps, "worn_in": worn_in, "greyed": greyed, "icon_of": icon_of, "only": only, "take": only && !closed && crate::map_files::may(req).await,
    });
    Reply::json(200, v.to_string())
}

#[cfg(test)]
#[path = "texture.test.rs"]
mod tests;
