//! Posts: everything on the site is one (a map, a model, an article, a
//! comment), and any post may answer any number of others (`answers`:
//! a graph, not a tree). Found by tags (all of the asked ones; a post
//! keeps their canonical ids, `tags.rs`).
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
/// A README published with a map fits.
const TEXT_MAX: usize = 100_000;
const TAGS_MAX: usize = 10;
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

fn oid(s: &str) -> Option<ObjectId> {
    ObjectId::parse_str(s).ok()
}

/// Posts as JSON, their authors' names and avatars with them.
async fn to_json(list: Vec<Document>, lang: &str) -> Value {
    let mut tag_ids: Vec<String> = list.iter().flat_map(|p| p.get_array("tags").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    tag_ids.sort();
    tag_ids.dedup();
    let tag_names = crate::tags::names(&tag_ids, lang).await;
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
    let mut out = Vec::new();
    for p in &list {
        // A map's pictures with its files, then taken apart by id.
        let mut ids = p.get_array("files").cloned().unwrap_or_default();
        let pictures: Vec<Option<String>> = ["preview", "minimap"].iter().map(|k| p.get_str(k).ok().map(String::from)).collect();
        ids.extend(pictures.iter().flatten().map(|id| Bson::String(id.clone())));
        let mut all = crate::files::json_of(&ids).await;
        let mut take = |id: &Option<String>| {
            let at = all.iter().position(|f| id.is_some() && f["id"].as_str() == id.as_deref())?;
            Some(all.remove(at))
        };
        let (preview, minimap) = (take(&pictures[0]), take(&pictures[1]));
        // A map's: its newest version, wherever it is in its thread.
        let map = p.get_array("tags").is_ok_and(|t| t.iter().any(|t| t.as_str() == Some("map")));
        let latest = match (map, p.get_str("author"), p.get_object_id("_id")) {
            (true, Ok(a), Ok(id)) => crate::files::latest(a, &id.to_hex()).await,
            _ => None,
        };
        out.push((all, preview, minimap, latest));
    }
    let mut out = out.into_iter();
    Value::Array(
        list.iter()
            .map(|p| {
                let (files, preview, minimap, latest) = out.next().unwrap_or_default();
                let author = p.get_str("author").unwrap_or("");
                json!({
                    "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                    "author": users.get(author).cloned().unwrap_or(json!({ "id": author, "name": "?" })),
                    // The id says when.
                    "created": p.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
                    "title": p.get_str("title").ok(),
                    "text": p.get_str("text").unwrap_or(""),
                    "tags": p.get_array("tags").map(|a| a.iter().filter_map(Bson::as_str).map(|t| crate::tags::json(t, &tag_names)).collect::<Vec<_>>()).unwrap_or_default(),
                    "files": files,
                    "preview": preview,
                    "minimap": minimap,
                    // Who made it (`<author>`), as written.
                    "credit": p.get_str("credit").ok(),
                    "latest": latest,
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

/// GET /api/posts?tags=a,b&q=<words>&author=<id>&credit=<name>&before=<id>:
/// the newest posts with all those tags (the words in the title, text or
/// author; posted by that user; made by that author, by any of their
/// names; 50 a page; `before` the last one seen).
pub async fn list(req: &Req) -> Reply {
    let mut filter = doc! {};
    let mut tags = Vec::new();
    for spelling in req.query("tags").unwrap_or_default().split(',').filter(|t| !t.trim().is_empty()) {
        // A tag nobody has: no post has it either.
        let Some(id) = crate::tags::find(spelling).await else { return Reply::json(200, "[]".into()) };
        tags.push(id);
    }
    if !tags.is_empty() {
        filter.insert("tags", doc! { "$all": tags });
    }
    // A user's posts (their page).
    if let Some(author) = req.query("author").filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit())) {
        filter.insert("author", author);
    }
    // Words in the title, the text, the author or a file's name (any case;
    // a name's spaces, `_` `.` `-` as any: "Last Guards" is LastGuards.w3x).
    // A version's file finds its map too.
    if let Some(q) = req.query("q").map(|q| q.trim().to_string()).filter(|q| !q.is_empty() && q.chars().count() <= 100) {
        let esc = |ch: char| if "\\^$.|?*+()[]{}".contains(ch) { format!("\\{ch}") } else { ch.to_string() };
        let like = doc! { "$regex": q.chars().map(esc).collect::<String>(), "$options": "i" };
        let loose = doc! { "$regex": q.chars().filter(|c| !c.is_whitespace()).map(esc).collect::<Vec<_>>().join("[\\s_.-]*"), "$options": "i" };
        let mut any = vec![doc! { "title": like.clone() }, doc! { "text": like.clone() }, doc! { "credit": like }];
        if let Some(db) = crate::db() {
            let found: Vec<Document> = match db.collection::<Document>("file").find(doc! { "name": loose }).limit(500).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            let ids: Vec<&str> = found.iter().filter_map(|f| f.get_str("_id").ok()).collect();
            let maps: Vec<ObjectId> = found.iter().filter_map(|f| f.get_str("map").ok().and_then(oid)).collect();
            any.push(doc! { "files": { "$in": ids } });
            any.push(doc! { "_id": { "$in": maps } });
        }
        filter.insert("$or", any);
    }
    // An author's works (`<author>`: any of their names).
    if let Some(name) = req.query("credit").filter(|n| !n.trim().is_empty()) {
        filter.insert("credit_key", doc! { "$in": crate::authors::keys_of(&name).await });
    }
    if let Some(before) = req.query("before").as_deref().and_then(oid) {
        filter.insert("_id", doc! { "$lt": before });
    }
    match find(filter, true).await {
        Ok(list) => Reply::json(200, to_json(list, &crate::tags::lang(req)).await.to_string()),
        Err(e) => {
            eprintln!("[posts] {e}");
            Reply::error(500, "the database")
        }
    }
}

/// The most posts a thread gives at once (its deeper ones by their own
/// pages: /post/<id> of one far down).
const THREAD: usize = 1000;

/// GET /api/posts/<id>: the post, the posts it answers, and its thread:
/// every post under it, answers of answers to any depth (oldest first,
/// each with what it answers: the page makes the tree), up to [`THREAD`].
pub async fn one(req: &Req, id: &str) -> Reply {
    let lang = crate::tags::lang(req);
    let (Some(c), Some(id)) = (posts(), oid(id)) else { return Reply::error(404, "no such post") };
    let Ok(Some(post)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    let answered: Vec<Bson> = post.get_array("answers").cloned().unwrap_or_default();
    let Ok(to) = find(doc! { "_id": { "$in": answered } }, false).await else { return Reply::error(500, "the database") };
    // A level at a time: the answers to the last level's posts.
    let mut seen = std::collections::HashSet::from([id]);
    let mut level = vec![id];
    let mut thread: Vec<Document> = Vec::new();
    let mut more = false;
    while !level.is_empty() {
        let found: Vec<Document> = match c.find(doc! { "answers": { "$in": &level } }).sort(doc! { "_id": 1 }).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => return Reply::error(500, "the database"),
        };
        level = Vec::new();
        for p in found {
            let Ok(pid) = p.get_object_id("_id") else { continue };
            if !seen.insert(pid) {
                continue;
            }
            if thread.len() == THREAD {
                more = true;
                break;
            }
            level.push(pid);
            thread.push(p);
        }
        if more {
            break;
        }
    }
    thread.sort_by_key(|p| p.get_object_id("_id").ok());
    let post = to_json(vec![post], &lang).await[0].clone();
    Reply::json(200, json!({ "post": post, "answers": to_json(to, &lang).await, "thread": to_json(thread, &lang).await, "more": more }).to_string())
}

#[derive(Deserialize)]
struct New {
    /// The post: markdown with its own elements (src/meta.rs): its
    /// title, tags, the posts it answers, its files (the poster's,
    /// uploaded first), a map's pictures.
    text: String,
}

/// POST /api/posts (JSON `{text}`, signed in): a new post; its id.
pub async fn create(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = posts() else { return Reply::error(503, "no database") };
    let Ok(new) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "not a post") };
    let text = new.text.trim().to_string();
    if text.chars().count() > TEXT_MAX {
        return Reply::error(400, "the text: up to 100000 characters");
    }
    let m = match crate::meta::parse(&text) {
        Ok(m) => m,
        Err(e) => return Reply::error(400, &e),
    };
    let files = match crate::files::for_post(&m.files, &user).await {
        Ok(f) => f,
        Err(r) => return r,
    };
    let mut pictures = Document::new();
    for (key, id) in [("preview", &m.preview), ("minimap", &m.minimap)] {
        if let Some(id) = id {
            match crate::files::picture(id, &user).await {
                Ok(f) => pictures.insert(key, f),
                Err(r) => return r,
            };
        }
    }
    let title = m.title.filter(|t| !t.is_empty());
    // No text: a post of files (a map published) with a title.
    let empty = m.body.trim().is_empty() && (files.is_empty() && pictures.is_empty() || title.is_none());
    if empty || title.as_ref().is_some_and(|t| t.chars().count() > TITLE_MAX) {
        return Reply::error(400, "a text (none only for files with a <title>), the title up to 200 characters");
    }
    // Who made it, as written (one line; who that is: authors.rs's table).
    let credit = m.author.map(|a| a.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|a| !a.is_empty());
    if credit.as_ref().is_some_and(|a| a.chars().count() > 100) {
        return Reply::error(400, "<author>: up to 100 characters");
    }
    if m.tags.len() > TAGS_MAX {
        return Reply::error(400, "up to 10 tags and 10 answered posts");
    }
    let lang = crate::tags::lang(req);
    let mut tags = Vec::new();
    for t in &m.tags {
        tags.extend(crate::tags::find_or_make(t, &lang).await);
    }
    tags.sort();
    tags.dedup();
    let mut answers: Vec<ObjectId> = Vec::new();
    for a in &m.reply {
        let Some(id) = oid(a) else { return Reply::error(400, &format!("<reply>: {a} isn't a post's id")) };
        answers.push(id);
    }
    answers.sort();
    answers.dedup();
    if tags.len() > TAGS_MAX || answers.len() > ANSWERS_MAX {
        return Reply::error(400, "up to 10 tags and 10 answered posts");
    }
    // Answers only to posts that are there.
    if !answers.is_empty() && c.count_documents(doc! { "_id": { "$in": &answers } }).await.ok() != Some(answers.len() as u64) {
        return Reply::error(400, "an answered post isn't there");
    }
    if let Err(r) = versions_go_up(&c, &user.id, &answers, &files).await {
        return r;
    }
    // The text kept whole (its elements in it); what they say beside it,
    // for finding and showing.
    let mut post = doc! { "author": &user.id, "text": text, "tags": tags, "answers": &answers, "files": files };
    if let Some(a) = credit {
        post.insert("credit_key", crate::authors::key(&a));
        post.insert("credit", a);
    }
    if let Some(t) = title {
        post.insert("title", t);
    }
    post.extend(pictures);
    match c.insert_one(post).await {
        Ok(r) => {
            let id = r.inserted_id.as_object_id();
            if let Some(id) = id {
                crate::notify::post_made(id, &user.id, &m.body, &answers).await;
            }
            Reply::json(201, json!({ "id": id.map(|o| o.to_hex()) }).to_string())
        }
        Err(_) => Reply::error(500, "the database"),
    }
}

/// The ids of the files in the user's map `map` (its post's id) and its
/// versions' posts (theirs); none if it isn't their post.
pub async fn map_files(user: &str, map: &str) -> Option<Vec<String>> {
    let c = posts()?;
    let id = oid(map)?;
    let m = c.find_one(doc! { "_id": id, "author": user }).await.ok()??;
    let versions = all(&c, doc! { "answers": id, "author": user }).await;
    Some(std::iter::once(&m).chain(&versions).flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect())
}

/// The map a file is a version of: the post it's in (a version's post:
/// the post it answers).
pub async fn map_of_file(file: &str) -> Option<String> {
    let p = posts()?.find_one(doc! { "files": file }).await.ok()??;
    let id = match p.get_array("answers").ok().and_then(|a| a.first()).and_then(Bson::as_object_id) {
        Some(a) => a,
        None => p.get_object_id("_id").ok()?,
    };
    Some(id.to_hex())
}

/// Every post the filter finds (none on an error).
async fn all(c: &mongodb::Collection<Document>, filter: Document) -> Vec<Document> {
    match c.find(filter).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// A map's versions only go up: a post of the user's answering their
/// own post (a map's) with files of a version must have each higher than
/// every version of that post's files and its answers' by them.
async fn versions_go_up(c: &mongodb::Collection<Document>, user: &str, answers: &[ObjectId], files: &[String]) -> Result<(), Reply> {
    let new: Vec<semver::Version> = crate::files::by_ids(files).await.iter().filter_map(|f| f.get_str("version").ok()).filter_map(|v| semver::Version::parse(v).ok()).collect();
    if new.is_empty() || answers.is_empty() {
        return Ok(());
    }
    let maps = all(c, doc! { "_id": { "$in": answers }, "author": user }).await;
    for map in &maps {
        let id = map.get_object_id("_id").ok();
        let versions = all(c, doc! { "answers": id, "author": user }).await;
        let ids: Vec<String> = std::iter::once(map).chain(&versions).flat_map(|p| p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
        let last = crate::files::by_ids(&ids).await.iter().filter_map(|f| f.get_str("version").ok()).filter_map(|v| semver::Version::parse(v).ok()).max();
        if let Some(last) = last
            && let Some(low) = new.iter().find(|v| **v <= last)
        {
            return Err(Reply::error(409, &format!("version {low}: the map's last is {last}, a new one is higher")));
        }
    }
    Ok(())
}

/// DELETE /api/posts/<id>: the author's own post gone, or anyone's by
/// the right to (answers to it stay, answering a post no longer there).
pub async fn delete(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let (Some(c), Some(id)) = (posts(), oid(id)) else { return Reply::error(404, "no such post") };
    let filter = if user.can(crate::roles::Right::DeletePosts) { doc! { "_id": id } } else { doc! { "_id": id, "author": &user.id } };
    match c.delete_one(filter).await {
        Ok(r) if r.deleted_count == 1 => {
            crate::notify::post_gone(id).await;
            Reply::json(200, "null".into())
        }
        Ok(_) => Reply::error(403, "not yours"),
        Err(_) => Reply::error(500, "the database"),
    }
}
