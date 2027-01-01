//! Looks: a post's model dressed otherwise than it usually is (elements.rs
//! `usual`): a recolour of it (`settings.bni`: the same model again, a
//! texture instead of a texture). Each has a preview of its own, so it
//! waits in the previews' queue as a model does (previews.rs): a record of
//! `asset` of the kind `look`, its key made of the model and all it wears
//! ([`key_of`]: the same look in two posts is one, and a changed one is
//! another), what it's drawn with (`model`, `slots`), what it's called
//! (`name`) and the posts that have it (`posts`).
//!
//! No blob is its own: it goes with the last of its posts ([`sync`],
//! [`forget`]), its preview's files too. Of the game's models none is
//! kept: their makers draw them from the game, as they are in it.

use std::collections::{BTreeMap, HashMap};

use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use sha2::{Digest, Sha256};

use crate::assets::Slot;

/// The kind of their records.
pub const KIND: &str = "look";

fn assets() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection::<Document>("asset"))
}

/// What's in which place: the same of two is the same look.
pub fn worn(slots: &[Slot]) -> BTreeMap<&str, Option<&str>> {
    slots.iter().map(|s| (s.slot.as_str(), s.key.as_deref())).collect()
}

/// The key of the model `model` wearing `slots`, whatever their order and
/// the names they were asked for by.
pub fn key_of(model: &str, slots: &[Slot]) -> String {
    let mut h = Sha256::new();
    h.update(format!("look1\n{model}"));
    for (slot, key) in worn(slots) {
        h.update(format!("\n{slot}={}", key.unwrap_or("")));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The looks of the post `p`: (key, model, name, slots), once each.
async fn of(p: &Document) -> Vec<(String, String, Option<String>, Vec<Slot>)> {
    let mut out: Vec<(String, String, Option<String>, Vec<Slot>)> = Vec::new();
    let mut usual: HashMap<String, Vec<Slot>> = HashMap::new();
    for e in crate::elements::of_post(p) {
        let Some((model, slots)) = crate::elements::dressed(&e, false).await else { continue };
        if !usual.contains_key(&model) {
            usual.insert(model.clone(), crate::elements::usual(&model).await);
        }
        if let Some(key) = other(&model, &slots, &usual[&model])
            && !out.iter().any(|o| o.0 == key)
            && !crate::files::is_game(&model).await
        {
            out.push((key, model, e.name, slots));
        }
    }
    out
}

/// The key of the look, when it's one: not what the model usually wears
/// (`usual`: its own preview shows that), not a game's model.
pub fn other(model: &str, slots: &[Slot], usual: &[Slot]) -> Option<String> {
    (worn(slots) != worn(usual) && crate::game_files::path(model).is_none()).then(|| key_of(model, slots))
}

/// The looks of the post `id` as it's written now kept, those it had and
/// hasn't any more its no longer. Their keys.
pub async fn sync(id: ObjectId) -> Vec<String> {
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Vec::new() };
    let Ok(p) = db.collection::<Document>("post").find_one(doc! { "_id": id, "deleted": { "$exists": false } }).await else { return Vec::new() };
    let looks = match &p {
        Some(p) => of(p).await,
        None => Vec::new(),
    };
    let keys: Vec<String> = looks.iter().map(|l| l.0.clone()).collect();
    for (key, model, name, slots) in looks {
        let mut first = doc! { "kind": KIND, "ext": "mdx", "model": model, "slots": slots.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>() };
        if let Some(n) = name {
            first.insert("name", n);
        }
        if let Err(e) = a.update_one(doc! { "_id": &key }, doc! { "$setOnInsert": first, "$addToSet": { "posts": id } }).upsert(true).await {
            eprintln!("[looks] {key}: {e}");
        }
    }
    drop_from(id, &keys).await;
    keys
}

/// The post `id` gone for good: its looks with it.
pub async fn forget(id: ObjectId) {
    drop_from(id, &[]).await;
}

/// The looks but `kept` no longer the post `id`'s; those of no post gone,
/// with their previews' files.
async fn drop_from(id: ObjectId, kept: &[String]) {
    use futures_util::TryStreamExt;
    let Some(a) = assets() else { return };
    let had = doc! { "kind": KIND, "posts": id, "_id": { "$nin": kept } };
    let Ok(cur) = a.find(had.clone()).projection(doc! { "_id": 1 }).await else { return };
    let keys: Vec<Bson> = cur.try_collect::<Vec<_>>().await.unwrap_or_default().iter().filter_map(|d| d.get("_id").cloned()).collect();
    if keys.is_empty() || a.update_many(had, doc! { "$pull": { "posts": id } }).await.is_err() {
        return;
    }
    for key in keys {
        if let Ok(Some(d)) = a.find_one_and_delete(doc! { "_id": key, "kind": KIND, "posts": { "$size": 0 } }).await {
            crate::previews::files_gone(&d, &[]).await;
        }
    }
}

/// The looks of every post that may have one (a maker begins:
/// previews.rs `start`): those written before there were any, and those
/// whose model is usually worn otherwise since.
pub async fn all() {
    use futures_util::{StreamExt, TryStreamExt};
    let Some(db) = crate::db() else { return };
    let may = doc! { "deleted": { "$exists": false }, "elements.model": { "$exists": true }, "$or": [{ "elements.swaps.0": { "$exists": true } }, { "elements.slots.0": { "$exists": true } }] };
    let Ok(cur) = db.collection::<Document>("post").find(may).projection(doc! { "_id": 1 }).await else { return };
    let ids: Vec<ObjectId> = cur.try_collect::<Vec<_>>().await.unwrap_or_default().iter().filter_map(|d| d.get_object_id("_id").ok()).collect();
    futures_util::stream::iter(ids).for_each_concurrent(8, |id| async move {
        sync(id).await;
    })
    .await;
}

/// The first post there is of the look `r` (its record): `(id, title)`.
pub async fn post_of(r: &Document) -> Option<(String, String)> {
    let ids: Vec<&Bson> = r.get_array("posts").into_iter().flatten().collect();
    let p = crate::db()?.collection::<Document>("post").find_one(doc! { "_id": { "$in": ids }, "deleted": { "$exists": false } }).sort(doc! { "_id": 1 }).await.ok()??;
    Some((p.get_object_id("_id").ok()?.to_hex(), p.get_str("title").unwrap_or("").to_string()))
}

/// The preview of the post `id`'s first look that has one: (still,
/// animation) file ids.
pub async fn preview_of(id: ObjectId) -> Option<(String, Option<String>)> {
    let r = assets()?.find_one(doc! { "kind": KIND, "posts": id, "preview": { "$exists": true } }).sort(doc! { "_id": 1 }).await.ok()??;
    Some((r.get_str("preview").ok()?.into(), r.get_str("animation").ok().map(String::from)))
}

/// The preview of a model wearing `slots`: the key of what has it, the
/// model's own when it's worn as it usually is (`usual`), its look's else.
pub fn drawn_as(model: &str, slots: &[Slot], usual: &[Slot]) -> Option<String> {
    if worn(slots) == worn(usual) { Some(model.into()) } else { other(model, slots, usual) }
}

/// The record of the look `key`.
pub async fn record(key: &str) -> Option<Document> {
    crate::assets::record(key).await.filter(|r| r.get_str("kind") == Ok(KIND))
}

#[cfg(test)]
#[path = "looks.test.rs"]
mod tests;
