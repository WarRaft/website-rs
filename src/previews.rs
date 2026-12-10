//! Models' previews, made by those with the right `previews` on their own
//! machines (the VS Code extension's "WarRaft: Make model previews": the
//! model viewer draws each, the game's textures from their own game) and
//! sent here: a still (square, kept as pixels) and its `Stand` going
//! round (an animated WebP), the asset's (`asset`: `preview`,
//! `animation`), shown with every post of the model.
//!
//! The ones without are handed out a few at a time, each marked taken
//! (`claimed`: who, when) so two makers don't make the same; a mark older
//! than [`CLAIM_MINUTES`] is free again (a maker gone). One that couldn't
//! be made is marked so (`preview_failed`: why), not handed out again.
//! For now the game's models only (a post with `<gamepath>`: the maker's
//! game has its files).
//!
//! A preview to be made again (the viewer drawing it better) is marked
//! `preview_stale` (POST /api/previews/redo): handed out as one without,
//! its old one shown till the new comes, then its files gone.

use crate::http::{Reply, Req};
use crate::roles::Right;
use mongodb::bson::{Bson, DateTime, Document, doc};

/// How long a model handed out stays taken.
pub const CLAIM_MINUTES: i64 = 10;

fn assets() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection::<Document>("asset"))
}

/// GET /api/previews/claim?n=1..8 (`previews`): models without a preview,
/// each marked taken by the asker, and how many are left without one
/// (those taken too): `{models: [{key, post, gamepath}], left}` (none
/// left: no models).
pub async fn claim(req: &Req) -> Reply {
    let me = match crate::roles::need(req, Right::Previews).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let n: usize = req.query("n").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 8);
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::json(200, r#"{"models":[],"left":0}"#.into()) };
    // The game's models: their keys (a file of the game's kept as an asset: its blob's).
    let game: Vec<Bson> = db.collection::<Document>("file").distinct("sha256", doc! { "game": true, "as": "asset", "gone": { "$ne": true } }).await.unwrap_or_default();
    let stale = DateTime::from_millis(DateTime::now().timestamp_millis() - CLAIM_MINUTES * 60_000);
    let free = doc! {
        "kind": "model", "preview_failed": { "$exists": false },
        "$and": [
            { "$or": [{ "preview": { "$exists": false } }, { "preview_stale": true }] },
            { "$or": [{ "claimed": { "$exists": false } }, { "claimed.at": { "$lt": stale } }] },
        ],
    };
    let mut out = Vec::new();
    for _ in 0..n * 4 {
        if out.len() >= n {
            break;
        }
        let mut f = free.clone();
        f.insert("_id", doc! { "$in": &game });
        let got = a.find_one_and_update(f, doc! { "$set": { "claimed": { "by": &me.id, "at": DateTime::now() } } }).await;
        let Ok(Some(asset)) = got else { break };
        let Ok(key) = asset.get_str("_id") else { continue };
        match post_of(&db, key).await {
            Some((post, gamepath)) => out.push(serde_json::json!({ "key": key, "post": post, "gamepath": gamepath })),
            None => {
                let _ = a.update_one(doc! { "_id": key }, doc! { "$set": { "preview_failed": "no post with <gamepath>" }, "$unset": { "claimed": "" } }).await;
            }
        }
    }
    let left = a.count_documents(doc! { "_id": { "$in": &game }, "kind": "model", "preview_failed": { "$exists": false }, "$or": [{ "preview": { "$exists": false } }, { "preview_stale": true }] }).await.unwrap_or(0);
    Reply::json(200, serde_json::json!({ "models": out, "left": left }).to_string())
}

/// The post of the game's model `key` (its file's), and its `<gamepath>`.
async fn post_of(db: &mongodb::Database, key: &str) -> Option<(String, String)> {
    use futures_util::TryStreamExt;
    let ids: Vec<Bson> = db.collection::<Document>("file").distinct("_id", doc! { "sha256": key, "as": "asset", "gone": { "$ne": true } }).await.ok()?;
    let posts: Vec<Document> = db.collection::<Document>("post").find(doc! { "files": { "$in": ids }, "deleted": { "$exists": false } }).projection(doc! { "text": 1 }).await.ok()?.try_collect().await.ok()?;
    posts.iter().find_map(|p| {
        let m = crate::meta::parse(p.get_str("text").ok()?).ok()?;
        Some((p.get_object_id("_id").ok()?.to_hex(), m.gamepaths.first()?.clone()))
    })
}

/// PUT /api/previews/<key> (`previews`; JSON `{still, animation}`: ids
/// of the asker's files, a still as pixels and its animation, a WebP, or
/// null; or `{failed: why}`): the model's preview kept, its files taking
/// none of the asker's room; or it marked as not made.
pub async fn put(req: &Req, key: &str) -> Reply {
    #[derive(serde::Deserialize)]
    struct Ask {
        still: Option<String>,
        animation: Option<String>,
        failed: Option<String>,
    }
    let me = match crate::roles::need(req, Right::Previews).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(ask) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "{still, animation} or {failed}") };
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::error(503, "no database") };
    if let Some(why) = ask.failed {
        let why: String = why.chars().take(300).collect();
        return match a.update_one(doc! { "_id": key, "kind": "model" }, doc! { "$set": { "preview_failed": why }, "$unset": { "claimed": "" } }).await {
            Ok(r) if r.matched_count == 1 => Reply::json(200, "null".into()),
            _ => Reply::error(404, "no such model"),
        };
    }
    let Some(still) = ask.still else { return Reply::error(400, "a still") };
    let ids: Vec<&String> = std::iter::once(&still).chain(ask.animation.as_ref()).collect();
    let files = db.collection::<Document>("file");
    for id in &ids {
        let ok = files.count_documents(doc! { "_id": id.as_str(), "owner": &me.id, "image": true, "gone": { "$ne": true } }).await.unwrap_or(0) == 1;
        if !ok {
            return Reply::error(403, &format!("{id}: not an image of yours"));
        }
    }
    // The one it replaces (made again): its files gone after.
    let old = a.find_one(doc! { "_id": key, "kind": "model" }).await.ok().flatten();
    let mut set = doc! { "preview": &still, "preview_by": &me.id, "preview_at": DateTime::now() };
    match &ask.animation {
        Some(an) => set.insert("animation", an),
        None => None,
    };
    let mut unset = doc! { "claimed": "", "preview_failed": "", "preview_stale": "" };
    if ask.animation.is_none() {
        unset.insert("animation", "");
    }
    match a.update_one(doc! { "_id": key, "kind": "model" }, doc! { "$set": set, "$unset": unset }).await {
        Ok(r) if r.matched_count == 1 => {}
        _ => return Reply::error(404, "no such model"),
    }
    // The site's, as the pictures a map's file gives (who made them:
    // `preview_by`): no one's room, and not content (`technical`).
    let _ = files.update_many(doc! { "_id": { "$in": &ids } }, doc! { "$set": { "owner": crate::files::FILE_BOT, "exempt": true, "charged": 0_i64, "technical": "model preview" } }).await;
    // The old preview's files, not the new ones: gone.
    for k in ["preview", "animation"] {
        let Some(id) = old.as_ref().and_then(|o| o.get_str(k).ok()).filter(|id| !ids.iter().any(|n| n.as_str() == *id)) else { continue };
        if let Ok(Some(f)) = files.find_one_and_delete(doc! { "_id": id, "technical": "model preview" }).await
            && let Ok(sha) = f.get_str("sha256")
        {
            crate::files::release(id, sha).await;
        }
    }
    Reply::json(200, "null".into())
}

/// POST /api/previews/redo (`previews`): every model's preview to be made
/// again (`preview_stale`; those not made, `preview_failed`, tried again
/// too): how many are marked, `{marked}`.
pub async fn redo(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let Some(a) = assets() else { return Reply::error(503, "no database") };
    let marked = a.update_many(doc! { "kind": "model", "preview": { "$exists": true } }, doc! { "$set": { "preview_stale": true } }).await.map_or(0, |r| r.modified_count);
    let failed = a.update_many(doc! { "kind": "model", "preview_failed": { "$exists": true } }, doc! { "$unset": { "preview_failed": "" } }).await.map_or(0, |r| r.modified_count);
    Reply::json(200, serde_json::json!({ "marked": marked, "failed_again": failed }).to_string())
}

/// The previews of the models `keys`: key → (still, animation) file ids.
pub async fn of(keys: &[String]) -> std::collections::HashMap<String, (String, Option<String>)> {
    use futures_util::TryStreamExt;
    let mut out = std::collections::HashMap::new();
    let Some(a) = assets() else { return out };
    if keys.is_empty() {
        return out;
    }
    let Ok(cur) = a.find(doc! { "_id": { "$in": keys }, "preview": { "$exists": true } }).projection(doc! { "preview": 1, "animation": 1 }).await else { return out };
    for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
        if let (Ok(k), Ok(p)) = (d.get_str("_id"), d.get_str("preview")) {
            out.insert(k.to_string(), (p.to_string(), d.get_str("animation").ok().map(String::from)));
        }
    }
    out
}
