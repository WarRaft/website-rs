//! Tags: each one a thing of its own (the collection `tag`), its id the
//! canonical form (what posts keep and links use: `/t/model+asset`), its
//! names one a language (`names.ru`, `names.en` ...), its `keys` every
//! spelling that means it (the id, the names, other spellings: all
//! normalized), so "Модели", "models" and "mdx" are one tag.
//!
//! `tags.json` (in the binary) is the tags the site starts with: at
//! start each is put in Mongo if it isn't there yet (and its spellings
//! added); after that tags are the admins' (names, spellings, merging:
//! the right `Tags`). A tag not known yet is made by the first post with
//! it: its id the spelling, its name in the poster's language (`lang`).

use crate::http::Req;
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc};
use mongodb::{Collection, Database};
use serde_json::{Value, json};
use std::collections::HashMap;

const MAX: usize = 32;

fn tags() -> Option<Collection<Document>> {
    Some(crate::db()?.collection("tag"))
}

/// A spelling as compared: lower case, letters (any script), digits,
/// `-`; spaces as `-`. None if nothing's left or it's too long.
pub fn normalize(s: &str) -> Option<String> {
    let t: String = s.trim().to_lowercase().chars().map(|c| if c.is_whitespace() { '-' } else { c }).filter(|c| c.is_alphanumeric() || *c == '-').collect();
    let t = t.trim_matches('-').to_string();
    (!t.is_empty() && t.chars().count() <= MAX).then_some(t)
}

/// The language a request wants: the page's (`X-Lang`), else the
/// browser's first; two letters.
pub fn lang(req: &Req) -> String {
    let l = req.header("x-lang").or_else(|| req.header("accept-language")).unwrap_or("en");
    let l: String = l.chars().take_while(|c| c.is_ascii_alphabetic()).take(2).collect::<String>().to_lowercase();
    if l.len() == 2 { l } else { "en".into() }
}

/// tags.json into Mongo; spellings made into tags of their own merged.
pub async fn canonical(db: &Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("tag");
    let list: serde_json::Map<String, Value> = serde_json::from_str(include_str!("../tags.json")).expect("tags.json");
    for (id, t) in &list {
        let mut names = Document::new();
        let mut keys = vec![id.clone()];
        for (k, v) in t.as_object().expect("a tag of tags.json") {
            if k == "also" {
                keys.extend(v.as_array().into_iter().flatten().filter_map(|s| s.as_str().and_then(normalize)));
            } else if let Some(name) = v.as_str() {
                names.insert(k, name);
                keys.extend(normalize(name));
            }
        }
        keys.sort();
        keys.dedup();
        // Another tag with one of these spellings: merged into this one.
        let others: Vec<Document> = c.find(doc! { "keys": { "$in": &keys }, "_id": { "$ne": id } }).await?.try_collect().await?;
        for o in others {
            if let Ok(old) = o.get_str("_id") {
                merge(db, old, id).await?;
            }
        }
        c.update_one(doc! { "_id": id }, doc! { "$setOnInsert": { "names": &names }, "$addToSet": { "keys": { "$each": keys } } }).upsert(true).await?;
        // A language tags.json has that the tag lacks (one added since):
        // set; the others as they are (an admin may have changed them).
        if let Some(have) = c.find_one(doc! { "_id": id }).await?.and_then(|t| t.get_document("names").ok().cloned()) {
            let missing: Document = names.iter().filter(|(k, _)| !have.contains_key(*k)).map(|(k, v)| (format!("names.{k}"), v.clone())).collect();
            if !missing.is_empty() {
                c.update_one(doc! { "_id": id }, doc! { "$set": missing }).await?;
            }
        }
    }
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "keys": 1 }).options(mongodb::options::IndexOptions::builder().unique(true).build()).build()).await?;
    Ok(())
}

/// Tag `from` into `into`: its posts, names (the ones `into` lacks) and
/// spellings `into`'s, `from` gone.
async fn merge(db: &Database, from: &str, into: &str) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("tag");
    let posts = db.collection::<Document>("post");
    let Some(old) = c.find_one(doc! { "_id": from }).await? else { return Ok(()) };
    posts.update_many(doc! { "tags": from }, doc! { "$addToSet": { "tags": into } }).await?;
    posts.update_many(doc! { "tags": from }, doc! { "$pull": { "tags": from } }).await?;
    c.delete_one(doc! { "_id": from }).await?;
    let mut set = Document::new();
    if let (Ok(names), Some(new)) = (old.get_document("names"), c.find_one(doc! { "_id": into }).await?) {
        let have = new.get_document("names").cloned().unwrap_or_default();
        for (lang, name) in names {
            if !have.contains_key(lang) {
                set.insert(format!("names.{lang}"), name.clone());
            }
        }
    }
    let keys = old.get_array("keys").cloned().unwrap_or_default();
    let mut update = doc! { "$addToSet": { "keys": { "$each": keys } } };
    if !set.is_empty() {
        update.insert("$set", set);
    }
    c.update_one(doc! { "_id": into }, update).await?;
    println!("[tags] {from} merged into {into}");
    Ok(())
}

/// The tag a spelling means (its id), if there's one.
pub async fn find(spelling: &str) -> Option<String> {
    let key = normalize(spelling)?;
    let t = tags()?.find_one(doc! { "keys": key }).await.ok()??;
    t.get_str("_id").ok().map(String::from)
}

/// The tag a spelling means, made if there's none (named in `lang`).
pub async fn find_or_make(spelling: &str, lang: &str) -> Option<String> {
    if let Some(id) = find(spelling).await {
        return Some(id);
    }
    let key = normalize(spelling)?;
    // Named without its mark (`#`): pages put it before the name.
    let new = doc! { "_id": &key, "names": { lang: spelling.trim().trim_start_matches('#') }, "keys": [&key], "lang": lang };
    // Made meanwhile by another post: that one.
    let _ = tags()?.insert_one(new).await;
    Some(key)
}

/// Tags' names in `lang` (else English, else any), by id.
pub async fn names(ids: &[String], lang: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(c) = tags() else { return out };
    let Ok(cur) = c.find(doc! { "_id": { "$in": ids } }).await else { return out };
    let list: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    for t in list {
        let (Ok(id), Ok(n)) = (t.get_str("_id"), t.get_document("names")) else { continue };
        let name = n.get_str(lang).or_else(|_| n.get_str("en")).ok().or_else(|| n.values().find_map(|v| v.as_str())).unwrap_or(id);
        out.insert(id.to_string(), name.to_string());
    }
    out
}

/// A tag as the pages show it.
pub fn json(id: &str, names: &HashMap<String, String>) -> Value {
    json!({ "id": id, "name": names.get(id).map(String::as_str).unwrap_or(id) })
}

/// GET /api/tags: the tags in use, how many posts have each (the most
/// first), and the site's own (tags.json's, the admins') with none yet.
/// `?with=a,b` (canonical ids): the tags the posts with all those have
/// beside them, how many such posts each (a list's page narrowed by one
/// more: only what finds something). `&not=c`: of the posts without
/// those. `&author=<id>`: of that user's posts only (their page's
/// chain); `&credit=<name>`: an author's works; `&kind=`: a kind's
/// posts (Models ...: posts.rs `kind`); `&q=`: of the posts those words find.
pub async fn list(req: &Req) -> crate::http::Reply {
    use crate::http::Reply;
    let (Some(db), Some(c)) = (crate::db(), tags()) else { return Reply::json(200, "[]".into()) };
    let with: Vec<String> = req.query("with").unwrap_or_default().split(',').map(str::trim).filter(|t| !t.is_empty()).take(10).map(String::from).collect();
    // A user's posts only (their page): as posts.rs's `author`.
    let author = req.query("author").filter(|a| (!a.is_empty() && a.bytes().all(|b| b.is_ascii_digit())) || a.strip_prefix('b').is_some_and(crate::files::is_id));
    let not: Vec<String> = req.query("not").unwrap_or_default().split(',').map(str::trim).filter(|t| !t.is_empty()).take(10).map(String::from).collect();
    let kind = req.query("kind").filter(|k| matches!(k.as_str(), "map" | "model" | "texture" | "declaration"));
    let credit = req.query("credit").filter(|n| !n.trim().is_empty());
    let mut pipeline = Vec::new();
    let mut first = Document::new();
    let mut on = Document::new();
    if !with.is_empty() {
        on.insert("$all", &with);
    }
    if !not.is_empty() {
        on.insert("$nin", &not);
    }
    if !on.is_empty() {
        first.insert("tags", on);
    }
    if let Some(a) = &author {
        first.insert("author", a.as_str());
    }
    if let Some(k) = &kind {
        first.insert("kind", k.as_str());
    }
    if let Some(name) = &credit {
        first.insert("credit_keys", doc! { "$in": crate::authors::keys_of(name).await });
    }
    // Of the posts words find (search.rs).
    // The declarations' page finds them by name, not by words (declarations.rs).
    let q = req.query("q").map(|q| q.trim().to_string()).filter(|q| !q.is_empty());
    let found = match &q {
        Some(q) if kind.as_deref() == Some("declaration") => Some(crate::declarations::posts_named(q).await),
        Some(q) => crate::search::find(q),
        None => None,
    };
    if let Some(ids) = found {
        first.insert("_id", doc! { "$in": ids });
    }
    let narrowing = !first.is_empty();
    if !first.is_empty() {
        pipeline.push(doc! { "$match": first });
    }
    pipeline.extend([doc! { "$unwind": "$tags" }]);
    // Not those chosen (nor the kind's own tag).
    let mut chosen = with.clone();
    chosen.extend(kind.clone());
    if !chosen.is_empty() {
        pipeline.push(doc! { "$match": { "tags": { "$nin": &chosen } } });
    }
    pipeline.extend([doc! { "$group": { "_id": "$tags", "n": { "$sum": 1 } } }, doc! { "$sort": { "n": -1, "_id": 1 } }, doc! { "$limit": 500 }]);
    let used: Vec<Document> = match db.collection::<Document>("post").aggregate(pipeline).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut counts: Vec<(String, i64)> = used.iter().filter_map(|t| Some((t.get_str("_id").ok()?.to_string(), t.get_i32("n").ok()? as i64))).collect();
    // The site's own with none yet: not when narrowing (they'd find nothing).
    let canonical: Vec<Document> = match c.find(doc! { "lang": { "$exists": false } }).await {
        Ok(_) if narrowing => Vec::new(),
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    for t in canonical {
        if let Ok(id) = t.get_str("_id")
            && !counts.iter().any(|(c, _)| c == id)
        {
            counts.push((id.to_string(), 0));
        }
    }
    let ids: Vec<String> = counts.iter().map(|(id, _)| id.clone()).collect();
    let names = names(&ids, &lang(req)).await;
    let v: Vec<Value> = counts.iter().map(|(id, n)| json!({ "id": id, "name": names.get(id).map(String::as_str).unwrap_or(id), "count": n })).collect();
    Reply::json(200, Value::Array(v).to_string())
}

/// GET /api/tags/<spelling>: the tag a spelling means (null: none).
pub async fn one(req: &Req, spelling: &str) -> crate::http::Reply {
    let spelling = form_urlencoded::parse(format!("s={spelling}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default();
    let Some(id) = find(&spelling).await else { return crate::http::Reply::json(200, "null".into()) };
    let names = names(std::slice::from_ref(&id), &lang(req)).await;
    crate::http::Reply::json(200, json(&id, &names).to_string())
}

/// GET /api/tags/<id>/edit (Tags): a tag as kept (names, spellings).
pub async fn get_full(req: &Req, id: &str) -> crate::http::Reply {
    use crate::http::Reply;
    if let Err(r) = crate::roles::need(req, crate::roles::Right::Tags).await {
        return r;
    }
    let Some(c) = tags() else { return Reply::error(503, "no database") };
    match c.find_one(doc! { "_id": id }).await {
        Ok(Some(t)) => Reply::json(200, serde_json::to_string(&t).unwrap_or_default()),
        _ => Reply::error(404, "no such tag"),
    }
}

#[derive(serde::Deserialize)]
struct Edit {
    /// Names by language (two letters).
    names: HashMap<String, String>,
    /// Other spellings.
    #[serde(default)]
    also: Vec<String>,
    /// Merge this tag into another (its id or a spelling).
    into: Option<String>,
}

/// PUT /api/tags/<id> (Tags; JSON): its names and spellings, or merged
/// into another tag.
/// DELETE /api/tags/<id> (the right `tags`): a tag no post has (not even
/// a deleted one, which may come back) and no open proposal proposes,
/// deleted. One a post has: merged instead (`into`) or taken off its
/// posts first; one of tags.json's: back at the next start (taken out of
/// it first).
pub async fn delete(req: &Req, id: &str) -> crate::http::Reply {
    use crate::http::Reply;
    if let Err(r) = crate::roles::need(req, crate::roles::Right::Tags).await {
        return r;
    }
    let (Some(db), Some(c)) = (crate::db(), tags()) else { return Reply::error(503, "no database") };
    let id: String = form_urlencoded::parse(format!("k={id}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default();
    if c.find_one(doc! { "_id": &id }).await.ok().flatten().is_none() {
        return Reply::error(404, "no such tag");
    }
    let canonical: serde_json::Map<String, Value> = serde_json::from_str(include_str!("../tags.json")).unwrap_or_default();
    if canonical.contains_key(&id) {
        return Reply::error(409, "one of the site's own tags (tags.json): taken out of it first, else it's back at the next start");
    }
    let posts = db.collection::<Document>("post").count_documents(doc! { "tags": &id }).await.unwrap_or(1);
    if posts > 0 {
        return Reply::error(409, &format!("{posts} posts have it (deleted ones too): merge it into another, or take it off them first"));
    }
    let open = db.collection::<Document>("proposal").count_documents(doc! { "what": "tags", "value": &id, "state": "open" }).await.unwrap_or(1);
    if open > 0 {
        return Reply::error(409, &format!("{open} open proposals propose it: decide them first"));
    }
    match c.delete_one(doc! { "_id": &id }).await {
        Ok(_) => {
            println!("[tags] {id} deleted");
            Reply::json(200, json!({ "deleted": id }).to_string())
        }
        Err(_) => Reply::error(500, "the database"),
    }
}

pub async fn edit(req: &Req, id: &str) -> crate::http::Reply {
    use crate::http::Reply;
    if let Err(r) = crate::roles::need(req, crate::roles::Right::Tags).await {
        return r;
    }
    let (Some(db), Some(c)) = (crate::db(), tags()) else { return Reply::error(503, "no database") };
    let Ok(e) = serde_json::from_slice::<Edit>(&req.body) else { return Reply::error(400, "names, also, into") };
    if c.find_one(doc! { "_id": id }).await.ok().flatten().is_none() {
        return Reply::error(404, "no such tag");
    }
    if let Some(into) = e.into.filter(|s| !s.trim().is_empty()) {
        let Some(target) = find(&into).await else { return Reply::error(400, "no such tag to merge into") };
        if target == id {
            return Reply::error(400, "the same tag");
        }
        return match merge(db, id, &target).await {
            Ok(()) => Reply::json(200, json!({ "id": target }).to_string()),
            Err(_) => Reply::error(500, "the database"),
        };
    }
    let mut names = Document::new();
    let mut keys = vec![id.to_string()];
    for (lang, name) in &e.names {
        let (lang, name) = (lang.trim().to_lowercase(), name.trim());
        if lang.len() != 2 || !lang.chars().all(|c| c.is_ascii_lowercase()) || name.is_empty() || name.chars().count() > MAX {
            return Reply::error(400, "a name: a two-letter language, up to 32 characters");
        }
        names.insert(lang, name);
        keys.extend(normalize(name));
    }
    if names.is_empty() {
        return Reply::error(400, "at least one name");
    }
    keys.extend(e.also.iter().filter_map(|s| normalize(s)));
    keys.sort();
    keys.dedup();
    // A spelling another tag has: say which (merge it instead).
    if let Ok(Some(o)) = c.find_one(doc! { "keys": { "$in": &keys }, "_id": { "$ne": id } }).await {
        return Reply::error(409, &format!("a spelling of #{}: merge that tag into this one", o.get_str("_id").unwrap_or("?")));
    }
    // Edited by an admin: the site's own now (not one a post made).
    match c.update_one(doc! { "_id": id }, doc! { "$set": { "names": names, "keys": keys }, "$unset": { "lang": "" } }).await {
        Ok(_) => Reply::json(200, json!({ "id": id }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// A text in a regex as itself.
fn escape(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c.to_string() } else { format!("\\{c}") }).collect()
}

/// GET /api/tags/search?q=…: the tags a spelling starting so means (the
/// editor's `#`), the most used first; ten at most.
pub async fn search(req: &Req) -> crate::http::Reply {
    use crate::http::Reply;
    let (Some(db), Some(c)) = (crate::db(), tags()) else { return Reply::json(200, "[]".into()) };
    let q = req.query("q").unwrap_or_default();
    let key = normalize(&q).unwrap_or_default();
    let filter = if key.is_empty() { doc! {} } else { doc! { "keys": { "$regex": format!("^{}", escape(&key)) } } };
    let found: Vec<Document> = match c.find(filter).limit(200).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ids: Vec<String> = found.iter().filter_map(|t| t.get_str("_id").ok().map(String::from)).collect();
    // How many posts each has: the most used first.
    let mut counts: HashMap<String, i64> = HashMap::new();
    let pipeline = [doc! { "$match": { "tags": { "$in": &ids } } }, doc! { "$unwind": "$tags" }, doc! { "$match": { "tags": { "$in": &ids } } }, doc! { "$group": { "_id": "$tags", "n": { "$sum": 1 } } }];
    if let Ok(cur) = db.collection::<Document>("post").aggregate(pipeline).await {
        for d in cur.try_collect::<Vec<Document>>().await.unwrap_or_default() {
            if let Ok(id) = d.get_str("_id") {
                counts.insert(id.to_string(), d.get_i32("n").map(i64::from).unwrap_or(0));
            }
        }
    }
    let mut ids = ids;
    ids.sort_by(|a, b| counts.get(b).unwrap_or(&0).cmp(counts.get(a).unwrap_or(&0)).then(a.cmp(b)));
    ids.truncate(10);
    let names = names(&ids, &lang(req)).await;
    let v: Vec<Value> = ids.iter().map(|id| json!({ "id": id, "name": names.get(id).map(String::as_str).unwrap_or(id), "count": counts.get(id).unwrap_or(&0) })).collect();
    Reply::json(200, Value::Array(v).to_string())
}
