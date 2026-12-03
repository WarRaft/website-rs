//! Posts: everything on the site is one (a map, a model, an article, a
//! comment), and any post may answer any number of others (`answers`:
//! a graph, not a tree). Found by tags (all of the asked ones).
//!
//! A post: its author (a Discord id), when, a title (a comment has none),
//! its text, its tags, the posts it answers. The text is shown as text
//! (never as HTML).

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use mongodb::options::FindOptions;
use futures_util::TryStreamExt;
use serde::Deserialize;
use serde_json::{Value, json};

const TITLE_MAX: usize = 200;
const TEXT_MAX: usize = 20_000;
const TAGS_MAX: usize = 10;
const TAG_MAX: usize = 32;
const ANSWERS_MAX: usize = 10;
const PAGE: i64 = 50;

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// The indexes the queries use (made once at start).
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("post");
    for keys in [doc! { "tags": 1, "_id": -1 }, doc! { "answers": 1, "_id": 1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    Ok(())
}

/// A tag as kept: lower case, letters (any script), digits, `-`; spaces
/// as `-`. None if nothing's left or it's too long.
pub fn tag(s: &str) -> Option<String> {
    let t: String = s.trim().to_lowercase().chars().map(|c| if c.is_whitespace() { '-' } else { c }).filter(|c| c.is_alphanumeric() || *c == '-').collect();
    let t = t.trim_matches('-').to_string();
    (!t.is_empty() && t.chars().count() <= TAG_MAX).then_some(t)
}

fn oid(s: &str) -> Option<ObjectId> {
    ObjectId::parse_str(s).ok()
}

/// Posts as JSON, their authors' names and avatars with them.
async fn to_json(list: Vec<Document>) -> Value {
    let ids: Vec<&str> = list.iter().filter_map(|p| p.get_str("author").ok()).collect();
    let mut users = std::collections::HashMap::new();
    if let Some(db) = crate::db()
        && let Ok(mut cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": ids } }).await
    {
        while let Ok(Some(u)) = cur.try_next().await {
            if let Ok(id) = u.get_str("_id") {
                users.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    Value::Array(
        list.iter()
            .map(|p| {
                let author = p.get_str("author").unwrap_or("");
                json!({
                    "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                    "author": users.get(author).cloned().unwrap_or(json!({ "id": author, "name": "?" })),
                    // The id says when.
                    "created": p.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
                    "title": p.get_str("title").ok(),
                    "text": p.get_str("text").unwrap_or(""),
                    "tags": p.get_array("tags").map(|a| a.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_default(),
                    "answers": p.get_array("answers").map(|a| a.iter().filter_map(|b| b.as_object_id().map(|o| o.to_hex())).collect::<Vec<_>>()).unwrap_or_default(),
                })
            })
            .collect(),
    )
}

async fn find(filter: Document, newest_first: bool) -> Result<Vec<Document>, mongodb::error::Error> {
    let Some(c) = posts() else { return Ok(Vec::new()) };
    let options = FindOptions::builder().sort(doc! { "_id": if newest_first { -1 } else { 1 } }).limit(PAGE).build();
    c.find(filter).with_options(options).await?.try_collect().await
}

/// GET /api/posts?tags=a,b&before=<id>: the newest posts with all those
/// tags (50 a page; `before` the last one seen).
pub async fn list(req: &Req) -> Reply {
    let mut filter = doc! {};
    let tags: Vec<String> = req.query("tags").unwrap_or_default().split(',').filter_map(tag).collect();
    if !tags.is_empty() {
        filter.insert("tags", doc! { "$all": tags });
    }
    if let Some(before) = req.query("before").as_deref().and_then(oid) {
        filter.insert("_id", doc! { "$lt": before });
    }
    match find(filter, true).await {
        Ok(list) => Reply::json(200, to_json(list).await.to_string()),
        Err(e) => {
            eprintln!("[posts] {e}");
            Reply::error(500, "the database")
        }
    }
}

/// GET /api/posts/<id>: the post, the posts it answers, its answers
/// (oldest first).
pub async fn one(id: &str) -> Reply {
    let (Some(c), Some(id)) = (posts(), oid(id)) else { return Reply::error(404, "no such post") };
    let Ok(Some(post)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    let answered: Vec<Bson> = post.get_array("answers").cloned().unwrap_or_default();
    let (Ok(to), Ok(from)) = (find(doc! { "_id": { "$in": answered } }, false).await, find(doc! { "answers": id }, false).await) else {
        return Reply::error(500, "the database");
    };
    let post = to_json(vec![post]).await[0].clone();
    Reply::json(200, json!({ "post": post, "answers": to_json(to).await, "answered": to_json(from).await }).to_string())
}

/// GET /api/tags: every tag and how many posts have it (the most first).
pub async fn tags() -> Reply {
    let Some(c) = posts() else { return Reply::json(200, "[]".into()) };
    let pipeline = [doc! { "$unwind": "$tags" }, doc! { "$group": { "_id": "$tags", "n": { "$sum": 1 } } }, doc! { "$sort": { "n": -1, "_id": 1 } }, doc! { "$limit": 500 }];
    let list: Vec<Document> = match c.aggregate(pipeline).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let v: Vec<Value> = list.iter().map(|t| json!({ "tag": t.get_str("_id").unwrap_or(""), "count": t.get_i32("n").unwrap_or(0) })).collect();
    Reply::json(200, Value::Array(v).to_string())
}

#[derive(Deserialize)]
struct New {
    title: Option<String>,
    text: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    answers: Vec<String>,
}

/// POST /api/posts (JSON, signed in): a new post; its id.
pub async fn create(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = posts() else { return Reply::error(503, "no database") };
    let Ok(new) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "not a post") };
    let title = new.title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let text = new.text.trim().to_string();
    if text.is_empty() || text.chars().count() > TEXT_MAX || title.as_ref().is_some_and(|t| t.chars().count() > TITLE_MAX) {
        return Reply::error(400, "the text: 1 to 20000 characters, the title up to 200");
    }
    let mut tags: Vec<String> = new.tags.iter().filter_map(|t| tag(t)).collect();
    tags.sort();
    tags.dedup();
    let mut answers: Vec<ObjectId> = new.answers.iter().filter_map(|a| oid(a)).collect();
    answers.sort();
    answers.dedup();
    if tags.len() > TAGS_MAX || answers.len() > ANSWERS_MAX {
        return Reply::error(400, "up to 10 tags and 10 answered posts");
    }
    // Answers only to posts that are there.
    if !answers.is_empty() && c.count_documents(doc! { "_id": { "$in": &answers } }).await.ok() != Some(answers.len() as u64) {
        return Reply::error(400, "an answered post isn't there");
    }
    let mut post = doc! { "author": user, "text": text, "tags": tags, "answers": answers };
    if let Some(t) = title {
        post.insert("title", t);
    }
    match c.insert_one(post).await {
        Ok(r) => Reply::json(201, json!({ "id": r.inserted_id.as_object_id().map(|o| o.to_hex()) }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// DELETE /api/posts/<id>: the author's own post gone (answers to it stay,
/// answering a post no longer there).
pub async fn delete(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let (Some(c), Some(id)) = (posts(), oid(id)) else { return Reply::error(404, "no such post") };
    match c.delete_one(doc! { "_id": id, "author": user }).await {
        Ok(r) if r.deleted_count == 1 => Reply::json(200, "null".into()),
        Ok(_) => Reply::error(403, "not yours"),
        Err(_) => Reply::error(500, "the database"),
    }
}
