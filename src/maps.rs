//! Maps: a post that says `<map></map>` is a map's (`kind: "map"`, the
//! tag `map` its), its one map file (.w3x, .w3m) the map. What the map is
//! its file says, not the post's text: a row of `maps` a map post (its
//! id), made anew from its newest version whenever the post, a version
//! (an answer of its author's with a newer file) or its files change:
//! its w3i's name, author, description, players, layout, forces; the
//! file; the post's title, pictures, who posted it. The text stays the
//! author's (a new version never rewrites it). `GET /api/maps` (the site's
//! Games page, the launcher's list) finds and filters there.
//!
//! The kinds of posts (`kind`, indexed): `map`, `declaration` (declarations.rs),
//! `model`, `texture` (`<model></model>`, `<texture></texture>`: assets.rs).

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, DateTime, Document, doc, oid::ObjectId};
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};

fn maps() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("maps"))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// A map file's name (.w3x, .w3m).
pub fn is_map(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".w3x") || n.ends_with(".w3m")
}

/// A map post's files checked: one map file, no more (published from the
/// editor: two is a forged request). `none_ok`: a post that was a map's
/// already (its first file's bytes may be gone, replaced by its versions).
pub async fn one_file(files: &[String], none_ok: bool) -> Result<(), String> {
    let n = crate::files::by_ids(files).await.iter().filter(|f| f.get_str("name").is_ok_and(is_map)).count();
    if n == 1 || n == 0 && none_ok { Ok(()) } else { Err("<map></map>: one map file (.w3x, .w3m) among the files".into()) }
}

/// The pictures of the map file `file` (its id; the game's
/// `war3mapPreview`, `war3mapMap`), made the files of its owner, as
/// pixels: `[("preview", id), ("minimap", id)]`, those the map has.
pub async fn pictures_of(file: &str) -> Vec<(&'static str, String)> {
    let Some(f) = crate::files::by_ids(&[file.to_string()]).await.into_iter().next() else { return Vec::new() };
    let Ok(sha) = f.get_str("sha256") else { return Vec::new() };
    let stem = f.get_str("name").ok().and_then(|n| n.rsplit_once('.')).map(|(s, _)| s.to_string()).unwrap_or_default();
    let path = crate::files::path_of(sha);
    let mut out = Vec::new();
    for (key, inner, label) in [("preview", "war3mapPreview", "preview"), ("minimap", "war3mapMap", "minimap")] {
        let p = path.clone();
        let made = tokio::task::spawn_blocking(move || -> Option<crate::pixels::Kept> {
            let (_, bytes) = wc3_host::map::picture(&p, inner)?;
            let img = blp::key::first_mip(&bytes).ok()?;
            crate::pixels::keep_rgba(&img).ok()
        })
        .await
        .ok()
        .flatten();
        let Some(k) = made else { continue };
        if let Some(id) = crate::files::keep_made(&format!("{stem} {label}.webp"), "map picture", k).await {
            out.push((key, id));
        }
    }
    out
}

/// A map's post's or a version's title, when it has none: a map's its
/// name (the header's, else its file's), a version's (an answer to a map
/// post with a map file) the map post's title and the version.
pub async fn title_for(m: &crate::meta::Meta, files: &[String]) -> Option<String> {
    if m.title.is_some() {
        return None;
    }
    let all = crate::files::by_ids(files).await;
    let file = all.iter().find(|f| f.get_str("name").is_ok_and(is_map))?;
    if m.map {
        let path = crate::files::path_of(file.get_str("sha256").ok()?);
        let name = tokio::task::spawn_blocking(move || wc3_host::map::header_name(&path)).await.unwrap_or_default();
        let name = if name.is_empty() { file.get_str("name").ok()?.rsplit_once('.').map(|(s, _)| s.to_string())? } else { name };
        return Some(name);
    }
    let version = file.get_str("version").ok()?;
    for r in &m.reply {
        let Ok(id) = ObjectId::parse_str(r) else { continue };
        if let Some(p) = posts()?.find_one(doc! { "_id": id, "kind": "map" }).await.ok().flatten()
            && let Ok(t) = p.get_str("title")
        {
            return Some(format!("{t} {version}"));
        }
    }
    None
}

/// A map post's text with its map's pictures (`<preview>`,
/// `<minimap>`) when it has neither: those its file has, put in.
pub async fn with_pictures(text: &str, m: &crate::meta::Meta, files: &[String]) -> Option<String> {
    if m.preview.is_some() || m.minimap.is_some() {
        return None;
    }
    let all = crate::files::by_ids(files).await;
    let map = all.iter().find(|f| f.get_str("name").is_ok_and(is_map))?.get_str("_id").ok()?.to_string();
    let found = pictures_of(&map).await;
    if found.is_empty() {
        return None;
    }
    // Minimap first: each goes after the title, the preview on top.
    let mut text = text.to_string();
    for (key, id) in found.iter().rev() {
        text = crate::meta::element_added(&text, key, id);
    }
    Some(text)
}

/// A post's `preview`, `minimap` fields as its text names them.
fn pictures_set(text: &str) -> Document {
    let mut set = doc! {};
    if let Ok(m) = crate::meta::parse(text) {
        for (key, v) in [("preview", m.preview), ("minimap", m.minimap)] {
            if let Some(v) = v {
                set.insert(key, v);
            }
        }
    }
    set
}

/// The row of the map post `id` made anew (taken away: not a map's, gone,
/// no map file).
pub async fn refresh(id: ObjectId) {
    let (Some(m), Some(p)) = (maps(), posts()) else { return };
    let post = p.find_one(doc! { "_id": id }).await.ok().flatten().filter(|d| d.get_str("kind") == Ok("map"));
    let row = match post {
        Some(post) => row_of(id, &post).await,
        None => None,
    };
    let r = match row {
        Some(row) => m.replace_one(doc! { "_id": id }, row).upsert(true).await.map(|_| ()),
        None => m.delete_one(doc! { "_id": id }).await.map(|_| ()),
    };
    if let Err(e) = r {
        eprintln!("[maps] {id}: {e}");
    }
    crate::map_files::wake();
}

/// After a post's written (made, edited, deleted, restored): its row, and
/// those of the maps it answers (a version of one).
pub async fn touched(id: ObjectId, answers: &[ObjectId]) {
    refresh(id).await;
    crate::map_files::posted(id).await;
    for a in answers {
        refresh(*a).await;
    }
}

/// A map post's row: its newest map file's (none if it has none).
async fn row_of(id: ObjectId, post: &Document) -> Option<Document> {
    let author = post.get_str("author").ok()?;
    // Its newest version; a file of no version (not from the editor): the post's own.
    let file = match crate::files::latest(author, &id.to_hex()).await.filter(|f| f["name"].as_str().is_some_and(is_map)) {
        Some(f) => f,
        None => {
            let own: Vec<Bson> = post.get_array("files").cloned().unwrap_or_default();
            crate::files::json_of(&own).await.into_iter().find(|f| f["name"].as_str().is_some_and(is_map) && !f["gone"].as_bool().unwrap_or(false))?
        }
    };
    let file_id = file["id"].as_str()?.to_string();
    let info = info(&file_id).await;
    let sha = crate::files::by_ids(std::slice::from_ref(&file_id)).await.first().and_then(|f| f.get_str("sha256").ok().map(String::from));
    // The pictures' addresses.
    let pics: Vec<Bson> = ["preview", "minimap"].iter().filter_map(|k| post.get_str(k).ok().map(|s| Bson::String(s.into()))).collect();
    let pics = crate::files::json_of(&pics).await;
    let url = |k: &str| post.get_str(k).ok().and_then(|id| pics.iter().find(|f| f["id"] == id)).and_then(|f| f["url"].as_str()).map(String::from);
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    Some(doc! {
        "_id": id,
        "title": post.get_str("title").unwrap_or(""),
        // The post's tags (the user's hidden sets, hidden.rs, are of them).
        "tags": post.get_array("tags").cloned().unwrap_or_default(),
        "author": author,
        "poster": crate::games::user_name(author).await,
        "preview": url("preview"),
        "minimap": url("minimap"),
        "file": &file_id,
        "sha": sha,
        "file_name": s(&file["name"]),
        "size": file["size"].as_i64().unwrap_or(0),
        "version": file["version"].as_str(),
        "read": !info.is_null(),
        "name": s(&info["name"]),
        "map_author": s(&info["author"]),
        "description": s(&info["description"]),
        "players": info["players"].as_i64().unwrap_or(0),
        "layout": s(&info["layout"]),
        "forces": info["forces"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default(),
        "updated": DateTime::now(),
    })
}

/// What a map file's w3i says (kept by its bytes' hash: read once).
async fn info(file: &str) -> Value {
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let Some(db) = crate::db() else { return Value::Null };
    let Ok(Some(f)) = db.collection::<Document>("file").find_one(doc! { "_id": file }).await else { return Value::Null };
    let Ok(sha) = f.get_str("sha256").map(String::from) else { return Value::Null };
    if let Some(v) = cache.lock().expect("the maps' info").get(&sha) {
        return v.clone();
    }
    let path = crate::files::path_of(&sha);
    let v = match tokio::task::spawn_blocking(move || wc3_host::map::info(&path)).await {
        Ok(Ok(i)) => json!({
            "name": i.name,
            "author": i.author,
            "description": i.description.chars().take(1000).collect::<String>(),
            "players": i.players,
            "layout": match i.slots.layout { 0 => "melee", 3 => "fixed", _ => "forces" },
            "forces": i.forces,
        }),
        _ => Value::Null,
    };
    cache.lock().expect("the maps' info").insert(sha, v.clone());
    v
}

/// A row as the API gives it, its games now beside it.
fn json_of(d: &Document, games: &[Value]) -> Value {
    let id = d.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
    let s = |k: &str| d.get_str(k).ok();
    let here: Vec<Value> = games.iter().filter(|g| g["post"].as_str() == Some(id.as_str())).cloned().collect();
    json!({
        "post": id,
        "title": s("title"),
        "author": s("poster"),
        "preview": s("preview"),
        "minimap": s("minimap"),
        "file": s("file"),
        "file_name": s("file_name"),
        "size": d.get_i64("size").unwrap_or(0),
        "version": s("version"),
        "map": if d.get_bool("read").unwrap_or(false) { json!({
            "name": s("name"),
            "author": s("map_author"),
            "description": s("description"),
            "players": d.get_i64("players").unwrap_or(0),
            "layout": s("layout"),
            "forces": d.get_array("forces").map(|a| a.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_default(),
        }) } else { Value::Null },
        "games": here,
    })
}

/// GET /api/maps: the one list where people look for what to play (the
/// site's Games page, the launcher's list), from `maps`: `q` (words in the
/// title, the map's name, its author, who posted it), `players=<from>-<to>`,
/// `layout=melee|custom`, `hosted=1` (only those with a game now); the
/// hosted first, then the newest; `offset`, `limit` (60, at most 200).
/// `{maps, total}`, each its games now (`games`, as `/api/games` gives them).
pub async fn list(req: &Req) -> Reply {
    let Some(c) = maps() else { return Reply::error(503, "no database") };
    let mut filter = doc! {};
    if let Some(q) = req.query("q").map(|q| q.trim().chars().take(100).collect::<String>()).filter(|q| !q.is_empty()) {
        let words: Vec<Document> = q
            .split_whitespace()
            .map(|w| {
                let re = doc! { "$regex": crate::declarations::regex_escape(w), "$options": "i" };
                doc! { "$or": [{ "title": re.clone() }, { "name": re.clone() }, { "map_author": re.clone() }, { "poster": re }] }
            })
            .collect();
        filter.insert("$and", words);
    }
    if let Some((a, b)) = req.query("players").and_then(|p| {
        let (a, b) = p.split_once('-').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((p.clone(), p.clone()));
        Some((a.trim().parse::<i64>().ok()?, b.trim().parse::<i64>().ok()?))
    }) {
        filter.insert("players", doc! { "$gte": a, "$lte": b });
    }
    match req.query("layout").as_deref() {
        Some("melee") => {
            filter.insert("layout", "melee");
        }
        Some("custom") => {
            filter.insert("layout", doc! { "$in": ["forces", "fixed"] });
        }
        _ => {}
    }
    // Sets of tags not wanted (`hide=ujapi,changelog;map`, kept by the
    // launcher): a map with all of a set's tags left out, hosted or not.
    if let Some(nor) = crate::hidden::sets_of(&req.query("hide").unwrap_or_default()).await {
        filter.insert("$nor", nor);
    }
    let games = crate::games::list_value().as_array().cloned().unwrap_or_default();
    let mut hosted: Vec<ObjectId> = games.iter().filter_map(|g| g["post"].as_str()).filter_map(|p| ObjectId::parse_str(p).ok()).collect();
    hosted.sort();
    hosted.dedup();
    let offset = req.query("offset").and_then(|o| o.parse::<u64>().ok()).unwrap_or(0);
    let limit = req.query("limit").and_then(|o| o.parse::<i64>().ok()).unwrap_or(60).clamp(1, 200);
    let newest = doc! { "updated": -1, "_id": -1 };
    // The hosted (few: every one), then the others a page.
    let mut on = filter.clone();
    on.insert("_id", doc! { "$in": &hosted });
    let first: Vec<Document> = match c.find(on).sort(newest.clone()).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let only_hosted = req.query("hosted").is_some_and(|h| h == "1");
    let mut out: Vec<Value> = first.iter().skip(offset as usize).take(limit as usize).map(|d| json_of(d, &games)).collect();
    let mut total = first.len() as u64;
    if !only_hosted {
        let mut off = filter;
        off.insert("_id", doc! { "$nin": &hosted });
        total += c.count_documents(off.clone()).await.unwrap_or(0);
        let left = limit - out.len() as i64;
        if left > 0 {
            let skip = offset.saturating_sub(first.len() as u64);
            if let Ok(cur) = c.find(off).sort(newest).skip(skip).limit(left).await {
                let rest: Vec<Document> = cur.try_collect().await.unwrap_or_default();
                out.extend(rest.iter().map(|d| json_of(d, &games)));
            }
        }
    }
    Reply::json(200, json!({ "maps": out, "total": total }).to_string())
}

/// At start: the indexes; a map post without `<map></map>` (of before it,
/// or uploaded from the site: a post of no kind answering none, with one
/// map file, or the tag `map` and its versions) given its kind, the
/// element put in its text (a version by the site); every map's row made.
pub async fn start(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("maps");
    for keys in [doc! { "players": 1 }, doc! { "layout": 1 }, doc! { "updated": -1, "_id": -1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    let p = db.collection::<Document>("post");
    p.create_index(mongodb::IndexModel::builder().keys(doc! { "kind": 1, "_id": -1 }).build()).await?;
    let old: Vec<Document> = p.find(doc! { "kind": null, "files.0": { "$exists": true }, "$or": [{ "answers": { "$size": 0 } }, { "answers": { "$exists": false } }] }).await?.try_collect().await?;
    for post in &old {
        let (Ok(id), Ok(text)) = (post.get_object_id("_id"), post.get_str("text")) else { continue };
        let files: Vec<String> = post.get_array("files").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
        let is = crate::meta::parse(text).is_ok_and(|m| m.map);
        // One map file, or none left but its versions (its first replaced).
        let versions = match post.get_str("author") {
            Ok(a) => crate::files::latest(a, &id.to_hex()).await.is_some(),
            Err(_) => false,
        };
        if !is && one_file(&files, versions).await.is_err() {
            continue;
        }
        let new = if is { text.to_string() } else { crate::meta::map_added(text) };
        let parsed = crate::meta::parse(&new).ok();
        let new = match &parsed {
            Some(m) => with_pictures(&new, m, &files).await.unwrap_or(new),
            None => new,
        };
        let rev = post.get_i64("rev").or_else(|_| post.get_i32("rev").map(i64::from)).unwrap_or(0);
        let mut set = pictures_set(&new);
        set.insert("text", &new);
        set.insert("kind", "map");
        let r = p.update_one(doc! { "_id": id, "text": text }, doc! { "$set": set, "$inc": { "rev": 1_i64 } }).await?;
        if r.modified_count == 1 && new != text {
            crate::history::wrote(id, Some(post), &new, "", crate::history::How::Site).await;
            println!("[maps] {id}: <map></map> put in (rev {})", rev + 1);
        }
    }
    // A map post without pictures (made before they were taken out of
    // the map): its map's, if it has them.
    let bare: Vec<Document> = p.find(doc! { "kind": "map" }).await?.try_collect().await?;
    for post in &bare {
        let (Ok(id), Ok(text)) = (post.get_object_id("_id"), post.get_str("text")) else { continue };
        let Ok(m) = crate::meta::parse(text) else { continue };
        let files: Vec<String> = post.get_array("files").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
        let Some(new) = with_pictures(text, &m, &files).await else { continue };
        let mut set = pictures_set(&new);
        set.insert("text", &new);
        let r = p.update_one(doc! { "_id": id, "text": text }, doc! { "$set": set, "$inc": { "rev": 1_i64 } }).await?;
        if r.modified_count == 1 {
            crate::history::wrote(id, Some(post), &new, "", crate::history::How::Site).await;
            println!("[maps] {id}: its map's pictures put in");
        }
    }
    let all: Vec<Document> = p.find(doc! { "kind": "map" }).projection(doc! { "_id": 1 }).await?.try_collect().await?;
    for d in &all {
        if let Ok(id) = d.get_object_id("_id") {
            refresh(id).await;
        }
    }
    // Rows of posts no longer maps'.
    let ids: Vec<ObjectId> = all.iter().filter_map(|d| d.get_object_id("_id").ok()).collect();
    c.delete_many(doc! { "_id": { "$nin": ids } }).await?;
    // The pictures taken out of maps before they were marked: technical
    // (a map post's picture the site made: as pixels, no room taken, named
    // as `pictures_of` names it).
    let shown: Vec<Bson> = p.find(doc! { "kind": "map" }).projection(doc! { "preview": 1, "minimap": 1 }).await?.try_collect::<Vec<Document>>().await?.iter().flat_map(|d| [d.get_str("preview").ok(), d.get_str("minimap").ok()]).flatten().map(|s| Bson::String(s.to_string())).collect();
    let marked = db
        .collection::<Document>("file")
        .update_many(doc! { "_id": { "$in": shown }, "technical": { "$exists": false }, "as": "pixels", "charged": 0_i64, "name": { "$regex": " (preview|minimap)\\.webp$" } }, doc! { "$set": { "technical": "map picture" } })
        .await?;
    if marked.modified_count > 0 {
        println!("[maps] {} map pictures marked technical", marked.modified_count);
    }
    // Technical files the site's (not their uploader's, who didn't make them).
    let moved = db.collection::<Document>("file").update_many(doc! { "technical": { "$exists": true }, "owner": { "$ne": crate::files::FILE_BOT } }, doc! { "$set": { "owner": crate::files::FILE_BOT } }).await?;
    if moved.modified_count > 0 {
        println!("[files] {} technical files made the site's", moved.modified_count);
    }
    Ok(())
}
