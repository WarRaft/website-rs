//! Posts put into others (`DELETE /api/posts/<id>?into=<other>`,
//! posts.rs): a post whose content another one has now (the game's
//! portrait in its model's post). It's deleted as any (kept 30 days), and
//! its address leads to the other from then on: a record `moved`: its id,
//! `to`, the assets it had (`keys`: a texture's post said what `<replaces>`
//! means, the other may have several). Whoever finds a post by an id
//! given from outside asks [`post`]. What answered it answers the other.
//! Restored: its own address again (history.rs `restore`).

use mongodb::bson::{Bson, DateTime, Document, doc, oid::ObjectId};

fn moved() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("moved"))
}

/// Where the post `id` is now and the assets it had, if it was put into another.
pub async fn to(id: ObjectId) -> Option<(ObjectId, Vec<String>)> {
    let d = moved()?.find_one(doc! { "_id": id }).await.ok()??;
    Some((d.get_object_id("to").ok()?, d.get_array("keys").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect()))
}

/// The post `id`, or the one it was put into.
pub async fn post(id: ObjectId) -> mongodb::error::Result<Option<Document>> {
    let Some(db) = crate::db() else { return Ok(None) };
    let c = db.collection::<Document>("post");
    if let Some(p) = c.find_one(doc! { "_id": id }).await? {
        return Ok(Some(p));
    }
    match to(id).await {
        Some((to, _)) => c.find_one(doc! { "_id": to }).await,
        None => Ok(None),
    }
}

/// Said before the post `p` is deleted: it's `to` now. What was put into
/// it before goes there too, and what answers it.
pub async fn put(p: &Document, to: ObjectId) -> mongodb::error::Result<()> {
    let (Some(db), Some(c), Ok(id)) = (crate::db(), moved(), p.get_object_id("_id")) else { return Ok(()) };
    let files: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    let keys: Vec<String> = crate::files::by_ids(&files).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter_map(|f| f.get_str("sha256").ok().map(String::from)).collect();
    c.replace_one(doc! { "_id": id }, doc! { "_id": id, "to": to, "keys": keys, "at": DateTime::now() }).upsert(true).await?;
    c.update_many(doc! { "to": id }, doc! { "$set": { "to": to } }).await?;
    // (Their text says the old id still: posts.rs `read` finds it here.)
    let posts = db.collection::<Document>("post");
    for field in ["answers", "replaces_posts"] {
        posts.update_many(doc! { field: id }, doc! { "$addToSet": { field: to } }).await?;
        posts.update_many(doc! { field: id }, doc! { "$pull": { field: id } }).await?;
    }
    // (Its elements' numbers aren't the other's: all of them.)
    posts.update_many(doc! { "others.post": id }, doc! { "$set": { "others.$[e]": { "post": to } } }).array_filters([doc! { "e.post": id }]).await?;
    Ok(())
}

/// The post `id` there again: its own address.
pub async fn back(id: ObjectId) {
    if let Some(c) = moved() {
        let _ = c.delete_one(doc! { "_id": id }).await;
    }
}

/// The post `id` gone for good: what led to it leads nowhere.
pub async fn forget(id: ObjectId) {
    if let Some(c) = moved() {
        let _ = c.delete_many(doc! { "to": id }).await;
    }
}
