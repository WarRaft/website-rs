//! Complaints (`report`): anyone signed in complains of any post (its
//! rights' holder, a rule broken, anything), saying why; whoever has the
//! right `reports` sees them and closes them, saying what was done (a
//! game file's preview off, the post deleted ...: done by the rights
//! that do it, not here). One open complaint of a user's a post: said
//! again, its text replaced. Gone with the post when it's gone for good
//! (history.rs `sweep`); a deleted post's still shown (it may come back).

use crate::http::{Reply, Req};
use crate::roles::Right;
use futures_util::TryStreamExt;
use mongodb::bson::{DateTime, Document, doc, oid::ObjectId};
use serde::Deserialize;
use serde_json::{Value, json};

/// A complaint's text at most, in characters.
const WHY_MAX: usize = 2000;

fn reports() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("report"))
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("report");
    for keys in [doc! { "state": 1, "_id": -1 }, doc! { "post": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    Ok(())
}

/// POST /api/posts/<id>/report (signed in; JSON `{why}`): a complaint of
/// the post (a deleted one too, in its 30 days).
pub async fn create(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    #[derive(Deserialize)]
    struct New {
        why: String,
    }
    let Ok(n) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "{why}") };
    let why = n.why.trim();
    if why.is_empty() || why.chars().count() > WHY_MAX {
        return Reply::error(400, &format!("why: 1 to {WHY_MAX} characters"));
    }
    let (Some(db), Some(c), Ok(post)) = (crate::db(), reports(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such post") };
    let here = db.collection::<Document>("post").count_documents(doc! { "_id": post }).await.unwrap_or(0) > 0
        || db.collection::<Document>("post_gone").count_documents(doc! { "_id": post }).await.unwrap_or(0) > 0;
    if !here {
        return Reply::error(404, "no such post");
    }
    let now = DateTime::now();
    match c
        .update_one(doc! { "post": post, "by": &user.id, "state": "open" }, doc! { "$set": { "why": why, "at": now }, "$setOnInsert": { "post": post, "by": &user.id, "state": "open" } })
        .upsert(true)
        .await
    {
        Ok(_) => Reply::json(201, "null".into()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// The posts these are of: `{id: {title, deleted}}` (a post gone for
/// good: none).
async fn posts_of(list: &[Document]) -> std::collections::HashMap<ObjectId, Value> {
    let ids: Vec<ObjectId> = list.iter().filter_map(|d| d.get_object_id("post").ok()).collect();
    let mut out = std::collections::HashMap::new();
    let Some(db) = crate::db() else { return out };
    if let Ok(cur) = db.collection::<Document>("post").find(doc! { "_id": { "$in": &ids } }).projection(doc! { "title": 1, "text": 1 }).await {
        for p in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = p.get_object_id("_id") {
                out.insert(id, json!({ "title": title_of(&p), "deleted": false }));
            }
        }
    }
    if let Ok(cur) = db.collection::<Document>("post_gone").find(doc! { "_id": { "$in": &ids } }).projection(doc! { "post.title": 1, "post.text": 1 }).await {
        for g in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let (Ok(id), Ok(p)) = (g.get_object_id("_id"), g.get_document("post")) {
                out.insert(id, json!({ "title": title_of(p), "deleted": true }));
            }
        }
    }
    out
}

/// Its title, else its text's start.
fn title_of(p: &Document) -> String {
    match p.get_str("title") {
        Ok(t) => t.to_string(),
        Err(_) => p.get_str("text").unwrap_or("").chars().take(80).collect(),
    }
}

/// GET /api/reports?state=open|closed&before=<id> (the right `reports`):
/// the complaints, newest first, 50 a page.
pub async fn list(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Reports).await {
        return r;
    }
    let Some(c) = reports() else { return Reply::error(503, "no database") };
    let state = if req.query("state").as_deref() == Some("closed") { "closed" } else { "open" };
    let mut filter = doc! { "state": state };
    if let Some(before) = req.query("before").and_then(|b| ObjectId::parse_str(b).ok()) {
        filter.insert("_id", doc! { "$lt": before });
    }
    let list: Vec<Document> = match c.find(filter).sort(doc! { "_id": -1 }).limit(50).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let posts = posts_of(&list).await;
    let users = crate::proposals::users_of(&list).await;
    let user = |id: Option<&str>| id.map(|id| users.get(id).cloned().unwrap_or(json!({ "id": id, "name": "?" })));
    let out: Vec<Value> = list
        .iter()
        .map(|d| {
            let post = d.get_object_id("post").ok();
            json!({
                "id": d.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                "post": post.map(|p| p.to_hex()),
                "of": post.and_then(|p| posts.get(&p).cloned()),
                "by": user(d.get_str("by").ok()),
                "why": d.get_str("why").unwrap_or(""),
                "at": d.get_datetime("at").ok().map(|t| t.timestamp_millis()),
                "state": d.get_str("state").unwrap_or(""),
                "decided_by": user(d.get_str("decided_by").ok()),
                "decided": d.get_datetime("decided").ok().map(|t| t.timestamp_millis()),
                "answer": d.get_str("answer").ok(),
            })
        })
        .collect();
    Reply::json(200, Value::Array(out).to_string())
}

/// PUT /api/reports/<id> (the right `reports`; JSON `{answer}`): closed,
/// saying what was done.
pub async fn close(req: &Req, id: &str) -> Reply {
    let user = match crate::roles::need(req, Right::Reports).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    #[derive(Deserialize)]
    struct Close {
        #[serde(default)]
        answer: String,
    }
    let Ok(s) = serde_json::from_slice::<Close>(&req.body) else { return Reply::error(400, "{answer}") };
    if s.answer.chars().count() > WHY_MAX {
        return Reply::error(400, &format!("answer: {WHY_MAX} characters at most"));
    }
    let (Some(c), Ok(id)) = (reports(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such complaint") };
    let set = doc! { "$set": { "state": "closed", "decided_by": &user.id, "decided": DateTime::now(), "answer": s.answer.trim() } };
    match c.update_one(doc! { "_id": id, "state": "open" }, set).await {
        Ok(r) if r.matched_count == 1 => Reply::json(200, "null".into()),
        Ok(_) => Reply::error(409, "not open"),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// A post gone for good: its complaints too.
pub async fn forget(post: ObjectId) -> bool {
    match reports() {
        Some(c) => c.delete_many(doc! { "post": post }).await.is_ok(),
        None => true,
    }
}
