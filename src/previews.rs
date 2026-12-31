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
//! The game's models (known by their keys, game_files.rs: the maker's
//! game has their files, `gamepath`) and users' (`model`: the model with
//! its textures' paths written in, `textures`: each one's path and key,
//! downloaded beside it, the game's from the maker's game). Closed ones
//! (closed.rs) aren't handed out. Those only maps have (map_files.rs)
//! after all the posts': `post` null, their bytes lent for the while.
//!
//! A post's own (`?post=<id>`, as a model is published: wc3-mcp's
//! `warraft_previews` after `create_post`): its models without one, for
//! the right or the post's writers (their own models: who claims one
//! keeps its preview, the right not needed).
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
/// (those taken too): `{models: [{key, post, name, gamepath} | {key,
/// post, name, model, textures: [{path, key, game}]}], left}` (none
/// left: no models).
pub async fn claim(req: &Req) -> Reply {
    let Some(me) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let n: usize = req.query("n").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 8);
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::json(200, r#"{"models":[],"left":0}"#.into()) };
    // A post's own models: its writers' too.
    let only: Option<Vec<String>> = match req.query("post") {
        Some(id) => {
            let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(&id) else { return Reply::error(404, "no such post") };
            let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": oid, "deleted": { "$exists": false } }).await else { return Reply::error(404, "no such post") };
            if !me.can(Right::Previews) && !crate::authors::writers(&p).await.contains(&me.id) {
                return Reply::error(403, "the post's writers' or the right previews");
            }
            Some(models_of(&p).await)
        }
        None => None,
    };
    if only.is_none() && !me.can(Right::Previews) {
        return Reply::error(403, "the right previews");
    }
    // Closed (closed.rs): none of them.
    let shut: Vec<Bson> = db.collection::<Document>("closed").distinct("_id", doc! {}).await.unwrap_or_default();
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
        match &only {
            Some(keys) => f.insert("_id", doc! { "$in": keys, "$nin": &shut }),
            None => f.insert("_id", doc! { "$nin": &shut }),
        };
        let got = a.find_one_and_update(f, doc! { "$set": { "claimed": { "by": &me.id, "at": DateTime::now() } } }).sort(doc! { "from_map": 1 }).await;
        let Ok(Some(asset)) = got else { break };
        let Ok(key) = asset.get_str("_id") else { continue };
        match post_of(key).await {
            Some(m) => out.push(m),
            None => {
                let _ = a.update_one(doc! { "_id": key }, doc! { "$set": { "preview_failed": "no post" }, "$unset": { "claimed": "" } }).await;
            }
        }
    }
    let ids = match &only {
        Some(keys) => doc! { "$in": keys, "$nin": &shut },
        None => doc! { "$nin": &shut },
    };
    let left = a.count_documents(doc! { "_id": ids, "kind": "model", "preview_failed": { "$exists": false }, "$or": [{ "preview": { "$exists": false } }, { "preview_stale": true }] }).await.unwrap_or(0);
    Reply::json(200, serde_json::json!({ "models": out, "left": left }).to_string())
}

/// A post's models: its elements' (their portraits too) and its model files'.
async fn models_of(p: &Document) -> Vec<String> {
    let mut keys: Vec<String> = crate::elements::of_post(p).iter().flat_map(|b| [b.model.clone(), b.portrait.clone()]).flatten().collect();
    let ids: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    keys.extend(crate::files::by_ids(&ids).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter(|f| f.get_str("name").is_ok_and(|n| { let n = n.to_ascii_lowercase(); n.ends_with(".mdx") || n.ends_with(".mdl") })).filter_map(|f| f.get_str("sha256").ok().map(String::from)));
    keys.sort();
    keys.dedup();
    keys
}

/// The model `key` as a maker draws it: its post (none: a map's; in no
/// map either: not drawn), its name; the game's its path in the game, a user's where its bytes are
/// (with its textures' paths written in, assets.rs `given`) and its
/// textures' (the game's: in the maker's game).
async fn post_of(key: &str) -> Option<serde_json::Value> {
    let post = crate::assets::posts_of(&[key.to_string()]).await.remove(key).map(|p| p.0);
    if post.is_none() && !crate::map_files::has(key).await {
        return None;
    }
    let name = crate::files::of_shas(&[key.to_string()]).await.first().and_then(|f| f.get_str("name").ok().map(String::from)).unwrap_or_else(|| format!("{key}.mdx"));
    if let Some(path) = crate::game_files::path(key) {
        return Some(serde_json::json!({ "key": key, "post": post, "name": name, "gamepath": path }));
    }
    let worn = crate::elements::usual(key).await;
    if post.is_none() {
        crate::map_files::lend(std::iter::once(key.to_string()).chain(worn.iter().filter_map(|s| s.key.clone())));
    }
    let textures: Vec<serde_json::Value> = worn
        .iter()
        .filter_map(|s| {
            let k = s.key.as_deref()?;
            Some(serde_json::json!({ "path": s.path(), "key": k, "game": crate::game_files::path(k).is_some() }))
        })
        .collect();
    Some(serde_json::json!({ "key": key, "post": post, "name": name, "model": format!("/api/assets/{key}/given"), "textures": textures }))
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
    let Some(me) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Ok(ask) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "{still, animation} or {failed}") };
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::error(503, "no database") };
    // The right, else the one who claimed it (a post's writer: claim).
    if !me.can(Right::Previews) && !matches!(a.find_one(doc! { "_id": key, "claimed.by": &me.id }).await, Ok(Some(_))) {
        return Reply::error(403, "the right previews, or claimed by you");
    }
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

/// Names of portraits' files (`X_Portrait.mdx`), as a regex.
const PORTRAIT: &str = r"_portrait\.(mdx|mdl)$";

/// Which of `kind`'s previews are made again: those there, or with
/// `before` (ms) only those made before it (when isn't known: too).
fn to_redo(keys: Option<&[String]>, before: Option<i64>) -> Document {
    let mut f = doc! { "kind": "model", "preview": { "$exists": true } };
    if let Some(k) = keys {
        f.insert("_id", doc! { "$in": k });
    }
    if let Some(ms) = before {
        f.insert("preview_at", doc! { "$not": { "$gte": DateTime::from_millis(ms) } });
    }
    f
}

/// The previews of `keys` made again (made, or not made that time).
pub async fn stale(keys: &[String]) {
    let Some(a) = assets().filter(|_| !keys.is_empty()) else { return };
    let of = |k: &str| doc! { "_id": { "$in": keys }, "kind": "model", k: { "$exists": true } };
    for (which, set) in [("preview", doc! { "$set": { "preview_stale": true } }), ("preview_failed", doc! { "$unset": { "preview_failed": "" } })] {
        if let Err(e) = a.update_many(of(which), set).await {
            eprintln!("[previews] not marked: {e}");
        }
    }
}

/// POST /api/previews/again (`previews`): those that couldn't be made
/// (`preview_failed`) handed out once more: `{again}`, how many.
pub async fn again(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let Some(a) = assets() else { return Reply::error(503, "no database") };
    match a.update_many(doc! { "kind": "model", "preview_failed": { "$exists": true } }, doc! { "$unset": { "preview_failed": "" } }).await {
        Ok(r) => Reply::json(200, serde_json::json!({ "again": r.modified_count }).to_string()),
        Err(e) => Reply::error(500, &e.to_string()),
    }
}

/// POST /api/previews/redo?portraits=1&before=<ms> (`previews`): every
/// model's preview to be made again (`preview_stale`; those not made,
/// `preview_failed`, tried again too), or portraits' only, or those made
/// before a time only: how many are marked, `{marked}`.
pub async fn redo(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let (Some(a), Some(db)) = (assets(), crate::db()) else { return Reply::error(503, "no database") };
    let before = match req.query("before").map(|b| b.parse::<i64>()) {
        Some(Err(_)) => return Reply::error(400, "before: milliseconds"),
        b => b.and_then(Result::ok),
    };
    let keys: Option<Vec<String>> = if req.query("portraits").is_some() {
        let named = doc! { "name": { "$regex": PORTRAIT, "$options": "i" }, "gone": { "$ne": true }, "sha256": { "$exists": true } };
        match db.collection::<Document>("file").distinct("sha256", named).await {
            Ok(k) => Some(k.iter().filter_map(|b| b.as_str().map(String::from)).collect()),
            Err(e) => return Reply::error(500, &e.to_string()),
        }
    } else {
        None
    };
    let marked = a.update_many(to_redo(keys.as_deref(), before), doc! { "$set": { "preview_stale": true } }).await.map_or(0, |r| r.modified_count);
    let mut not_made = doc! { "kind": "model", "preview_failed": { "$exists": true } };
    if let Some(k) = &keys {
        not_made.insert("_id", doc! { "$in": k });
    }
    let failed = a.update_many(not_made, doc! { "$unset": { "preview_failed": "" } }).await.map_or(0, |r| r.modified_count);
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

#[cfg(test)]
#[path = "previews.test.rs"]
mod tests;
