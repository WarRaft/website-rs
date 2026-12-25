//! Access closed (README "Asset store", Complaints): whoever has the
//! right `reports` closes a post's files, saying why (a complaint of its
//! rights' holder, most often); they're never hidden or deleted. The
//! post, its files' names, sizes, previews and authors stay seen, each
//! closed file marked so; its bytes are given to no one (`/files/...`,
//! `/api/assets/<key>`, the viewer, a hosted game) but kept, and opened
//! again when the author allows it (a store's pack may be given by its
//! author: the store isn't its owner). Closed by the bytes (`closed`,
//! by SHA-256): the same file in any post, by anyone, is closed too.
//! The post keeps what was done last (`access`: closed or opened, who,
//! when, why) for its page.

use crate::http::{Reply, Req};
use crate::roles::Right;
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, DateTime, Document, doc, oid::ObjectId};
use serde::Deserialize;
use std::collections::HashSet;

/// Why, at most, in characters.
const WHY_MAX: usize = 2000;

fn closed() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("closed"))
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    db.collection::<Document>("closed").create_index(mongodb::IndexModel::builder().keys(doc! { "post": 1 }).build()).await?;
    Ok(())
}

/// Of these blobs, the closed ones.
pub async fn of(shas: &[String]) -> HashSet<String> {
    let Some(c) = closed().filter(|_| !shas.is_empty()) else { return HashSet::new() };
    match c.find(doc! { "_id": { "$in": shas } }).projection(doc! { "_id": 1 }).await {
        Ok(cur) => cur.try_collect::<Vec<_>>().await.unwrap_or_default().iter().filter_map(|d| d.get_str("_id").ok().map(String::from)).collect(),
        Err(_) => HashSet::new(),
    }
}

/// Whether the blob `sha` is closed. The database not answering: it is
/// (nothing given that may be closed).
pub async fn is(sha: &str) -> bool {
    let Some(c) = closed() else { return true };
    !matches!(c.find_one(doc! { "_id": sha }).projection(doc! { "_id": 1 }).await, Ok(None))
}

/// What a closed file's request is answered.
pub fn reply() -> Reply {
    Reply::new(403, "text/plain", "access closed: see its post").header("Cache-Control", "no-store".into())
}

/// The blobs of a post's files (its pictures aside) and their addresses.
async fn blobs_of(post: &Document) -> Vec<(String, String)> {
    let ids: Vec<String> = post.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    crate::files::by_ids(&ids)
        .await
        .iter()
        // The game's: never given already, the same for everyone.
        .filter(|f| !f.get_bool("game").unwrap_or(false))
        .filter_map(|f| Some((f.get_str("sha256").ok()?.to_string(), crate::files::json(f)["url"].as_str()?.to_string())))
        .collect()
}

#[derive(Deserialize)]
struct Why {
    #[serde(default)]
    why: String,
}

/// POST /api/posts/<id>/close (the right `reports`; JSON `{why}`): its
/// files closed. `{closed}`: how many.
pub async fn close(req: &Req, id: &str) -> Reply {
    set(req, id, true).await
}

/// POST /api/posts/<id>/open (the right `reports`; JSON `{why}`: who
/// allowed it): its files given again. `{opened}`: how many.
pub async fn open(req: &Req, id: &str) -> Reply {
    set(req, id, false).await
}

async fn set(req: &Req, id: &str, close: bool) -> Reply {
    let user = match crate::roles::need(req, Right::Reports).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(w) = serde_json::from_slice::<Why>(&req.body) else { return Reply::error(400, "{why}") };
    let why = w.why.trim();
    if why.is_empty() || why.chars().count() > WHY_MAX {
        return Reply::error(400, &format!("why: 1 to {WHY_MAX} characters"));
    }
    let (Some(db), Some(c), Ok(oid)) = (crate::db(), closed(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such post") };
    let posts = db.collection::<Document>("post");
    let Ok(Some(post)) = posts.find_one(doc! { "_id": oid }).await else { return Reply::error(404, "no such post") };
    let blobs = blobs_of(&post).await;
    let now = DateTime::now();
    let mut n = 0;
    for (sha, _) in &blobs {
        let done = if close {
            c.update_one(doc! { "_id": sha }, doc! { "$set": { "post": oid, "by": &user.id, "at": now, "why": why } }).upsert(true).await.map(|_| 1)
        } else {
            c.delete_one(doc! { "_id": sha }).await.map(|r| r.deleted_count)
        };
        match done {
            Ok(k) => n += k,
            Err(_) => return Reply::error(500, "the database"),
        }
    }
    let access = doc! { "closed": close, "by": &user.id, "at": now, "why": why };
    if posts.update_one(doc! { "_id": oid }, doc! { "$set": { "access": access } }).await.is_err() {
        return Reply::error(500, "the database");
    }
    // Cloudflare's copies gone (an image's and an asset's kept a year).
    if close && let Some(host) = req.header("host") {
        let mut urls: Vec<String> = blobs.iter().flat_map(|(sha, url)| [format!("https://{host}{url}"), format!("https://{host}/api/assets/{sha}")]).collect();
        for (sha, _) in &blobs {
            if let Some(short) = crate::files::short_of(sha).await {
                urls.push(format!("https://{host}{}", crate::derived::SKIN.url(&short)));
            }
        }
        tokio::spawn(crate::files::purge(urls));
    }
    Reply::json(200, serde_json::json!({ if close { "closed" } else { "opened" }: n }).to_string())
}

/// A post's `access` for its page: `{closed, by: {id, name}, at, why}`.
pub async fn access_json(p: &Document) -> serde_json::Value {
    let Ok(a) = p.get_document("access") else { return serde_json::Value::Null };
    let by = a.get_str("by").unwrap_or("");
    let users = crate::proposals::users_of(std::slice::from_ref(a)).await;
    serde_json::json!({
        "closed": a.get_bool("closed").unwrap_or(false),
        "by": users.get(by).cloned().unwrap_or(serde_json::json!({ "id": by, "name": "?" })),
        "at": a.get_datetime("at").ok().map(|t| t.timestamp_millis()),
        "why": a.get_str("why").unwrap_or(""),
    })
}
