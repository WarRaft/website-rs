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
/// A post's `<author>`s at most.
const AUTHORS_MAX: usize = 10;
/// Enough for a game's doodad: its kind, category and every tileset it's in.
const TAGS_MAX: usize = 32;
const ANSWERS_MAX: usize = 10;
pub const PAGE: i64 = 50;

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// The indexes the queries use (made once at start).
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("post");
    for keys in [doc! { "tags": 1, "_id": -1 }, doc! { "answers": 1, "_id": 1 }, doc! { "gamepaths": 1, "_id": -1 }, doc! { "replaces": 1, "_id": -1 }, doc! { "variation": 1 }, doc! { "element_keys": 1, "_id": -1 }, doc! { "others.post": 1, "_id": -1 }] {
        c.create_index(mongodb::IndexModel::builder().keys(keys).build()).await?;
    }
    Ok(())
}

fn oid(s: &str) -> Option<ObjectId> {
    ObjectId::parse_str(s).ok()
}

/// The textures among a post's `files` its models wear: their keys, its
/// `elements`' icons aside.
async fn skins(files: &[String], elements: &[crate::elements::Element]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for f in crate::files::by_ids(files).await {
        if f.get_str("as") == Ok("asset")
            && !f.contains_key("slots")
            && let Ok(k) = f.get_str("sha256")
            && !elements.iter().any(|e| e.icon.as_deref() == Some(k))
            && !keys.iter().any(|x| x == k)
        {
            keys.push(k.to_string());
        }
    }
    keys
}

/// The textures `id` names, as `<replaces>` does: a game's path, a key,
/// or a post (its id or address) of one texture, or with one of its own.
/// Their keys and the post they're in.
pub async fn named_textures(id: &str) -> Result<(Vec<String>, Option<ObjectId>), String> {
    let post_of = |key: String| async move { crate::assets::posts_of(std::slice::from_ref(&key)).await.remove(&key).and_then(|(id, ..)| oid(&id)) };
    if [".blp", ".tga", ".dds"].iter().any(|x| id.to_ascii_lowercase().ends_with(x)) {
        let key = crate::game_files::key_at(&id.replace('/', "\\")).ok_or(format!("{id}: no such texture in the game"))?.to_string();
        return Ok((vec![key.clone()], post_of(key).await));
    }
    // Its id, or its address (…/post/<id>).
    let id = id.split(['#', '?']).next().unwrap_or(id).trim_end_matches('/');
    let id = id.rsplit('/').next().unwrap_or(id);
    let key = id.to_ascii_lowercase();
    if crate::files::is_sha(&key) {
        if crate::assets::kind(&key).await.as_deref() != Some("texture") {
            return Err(format!("{id}: no such texture"));
        }
        return Ok((vec![key.clone()], post_of(key).await));
    }
    let Some(o) = oid(id) else { return Err(format!("{id}: a texture's post (its id), the texture's key, or its path in the game")) };
    // A texture's post put into its model's: that texture.
    if let Some((to, keys)) = crate::moved::to(o).await.filter(|(_, keys)| !keys.is_empty()) {
        return Ok((keys, Some(to)));
    }
    let Some(c) = posts() else { return Err("no database".into()) };
    let Ok(Some(t)) = c.find_one(doc! { "_id": o, "kind": { "$in": ["model", "texture"] }, "deleted": { "$exists": false } }).await else {
        return Err(format!("{id}: no texture's post with that id"));
    };
    let files: Vec<String> = t.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    let keys = skins(&files, &crate::elements::of_post(&t)).await;
    if t.get_str("kind") == Ok("model") && keys.len() != 1 {
        return Err(format!("{id}: a model's post with {} textures: say which, by the texture's key (its page's `textures`)", keys.len()));
    }
    Ok((keys, Some(o)))
}

/// Posts as JSON, their authors' names and avatars with them.
async fn to_json(list: Vec<Document>, lang: &str) -> Value {
    // What answers propose (their tags named too; who decides).
    let post_ids: Vec<ObjectId> = list.iter().filter_map(|p| p.get_object_id("_id").ok()).collect();
    let proposals = crate::proposals::of_answers(&post_ids).await;
    let proposed: Vec<&Document> = proposals.values().flatten().collect();
    let post_authors = crate::proposals::post_authors(proposed.iter().filter_map(|d| d.get_object_id("post").ok()).collect()).await;
    let proposal_users = crate::proposals::users_of(&proposed.iter().map(|d| (*d).clone()).collect::<Vec<_>>()).await;
    let mut tag_ids: Vec<String> = list.iter().flat_map(|p| p.get_array("tags").into_iter().flatten().filter_map(Bson::as_str).map(String::from)).collect();
    tag_ids.extend(proposed.iter().filter(|d| d.get_str("what") == Ok("tags")).filter_map(|d| d.get_str("value").ok().map(String::from)));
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
    // Its files' access closed or opened, last (closed.rs).
    let mut access = Vec::new();
    for p in &list {
        access.push(crate::closed::access_json(p).await);
        // A map's pictures with its files, then taken apart by id.
        let mut ids = p.get_array("files").cloned().unwrap_or_default();
        let pictures: Vec<Option<String>> = ["preview", "minimap"].iter().map(|k| p.get_str(k).ok().map(String::from)).collect();
        ids.extend(pictures.iter().flatten().map(|id| Bson::String(id.clone())));
        let mut all = crate::files::json_of(&ids).await;
        let mut take = |id: &Option<String>| {
            let at = all.iter().position(|f| id.is_some() && f["id"].as_str() == id.as_deref())?;
            Some(all.remove(at))
        };
        let (mut preview, minimap) = (take(&pictures[0]), take(&pictures[1]));
        // A model's: its asset's (previews.rs), the still and its animation.
        let mut animation = None;
        if preview.is_none() && p.get_str("kind") == Ok("model") {
            let keys: Vec<String> = all.iter().filter_map(|f| f["asset"].as_str().map(String::from)).collect();
            let mut made = crate::previews::of(&keys).await;
            // (The first model's that has one: the model before its portrait;
            // a skin of a model that's elsewhere: its look's.)
            let first = match keys.iter().find_map(|k| made.remove(k)) {
                Some(m) => Some(m),
                None => match p.get_object_id("_id") {
                    Ok(id) => crate::looks::preview_of(id).await,
                    Err(_) => None,
                },
            };
            if let Some((still, anim)) = first {
                let ids: Vec<Bson> = std::iter::once(&still).chain(&anim).cloned().map(Bson::String).collect();
                let got = crate::files::json_of(&ids).await;
                let find = |id: &str| got.iter().find(|f| f["id"].as_str() == Some(id)).cloned();
                preview = find(&still);
                animation = anim.as_deref().and_then(find);
            }
        }
        // A texture's: its picture (derived.rs), as a tile shows it.
        if preview.is_none() && p.get_str("kind") == Ok("texture")
            && let Some(k) = all.iter().find_map(|f| f["asset"].as_str())
            && let Some(url) = crate::assets::texture_url(k).await
        {
            preview = Some(json!({ "url": url }));
        }
        // A map's: its newest version, wherever it is in its thread.
        let map = p.get_array("tags").is_ok_and(|t| t.iter().any(|t| t.as_str() == Some("map")));
        let latest = match (map, p.get_str("author"), p.get_object_id("_id")) {
            (true, Ok(a), Ok(id)) => crate::files::latest(a, &id.to_hex()).await,
            _ => None,
        };
        // A declaration's post (declarations.rs's table): its declaration; the posts whose code has it.
        let native = match (p.get_str("kind"), p.get_object_id("_id")) {
            (Ok("declaration"), Ok(id)) => crate::declarations::of_post(id).await,
            _ => None,
        };
        let used_in = match (&native, p.get_object_id("_id")) {
            (Some((n, _)), Ok(id)) => Some(crate::declarations::used_in(n, id).await),
            _ => None,
        };
        out.push((all, preview, minimap, animation, latest, crate::authors::writers(p).await, used_in, native.map(|(_, d)| d)));
    }
    let mut out = out.into_iter();
    let mut access = access.into_iter();
    Value::Array(
        list.iter()
            .map(|p| {
                let access = access.next().unwrap_or_default();
                let (files, preview, minimap, animation, latest, writers, used_in, native) = out.next().unwrap_or_default();
                let author = p.get_str("author").unwrap_or("");
                json!({
                    "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                    "author": users.get(author).cloned().unwrap_or(json!({ "id": author, "name": "?" })),
                    // The id says when.
                    "created": p.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
                    "edited": p.get_datetime("edited").ok().map(|d| d.timestamp_millis()),
                    // Its version: an edit says which it was made from.
                    "rev": rev_of(p),
                    "title": p.get_str("title").ok(),
                    // `map`, `model`, `texture`, `declaration`, or none: its tags lead to that kind's page.
                    "kind": p.get_str("kind").ok(),
                    // Who edits it (who posted it, its <author>'s user).
                    "writers": writers,
                    // The declaration it describes; the posts whose code has it.
                    "declaration": native,
                    "used_in": used_in,
                    "text": p.get_str("text").unwrap_or(""),
                    "tags": p.get_array("tags").map(|a| a.iter().filter_map(Bson::as_str).map(|t| crate::tags::json(t, &tag_names)).collect::<Vec<_>>()).unwrap_or_default(),
                    "files": files,
                    // Its files' access closed or opened again, last (closed.rs).
                    "access": access,
                    "preview": preview,
                    "minimap": minimap,
                    // A model's preview going round (previews.rs).
                    "animation": animation,
                    // Who made it (its `<author>`s), as written.
                    "credits": p.get_array("credits").map(|a| a.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_default(),
                    // The game's paths it replaces: their keys (assets.rs).
                    "gamepaths": p.get_array("gamepaths").map(|a| a.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_default(),
                    "latest": latest,
                    "answers": p.get_array("answers").map(|a| a.iter().filter_map(|b| b.as_object_id().map(|o| o.to_hex())).collect::<Vec<_>>()).unwrap_or_default(),
                    "proposals": p.get_object_id("_id").ok().and_then(|id| proposals.get(&id)).map(|l| l.iter().map(|d| crate::proposals::json(d, &tag_names, &post_authors, &proposal_users)).collect::<Vec<_>>()).unwrap_or_default(),
                })
            })
            .collect(),
    )
}

/// What the posts `ids` are shown by as tiles: id → `{preview, minimap,
/// animation, tags}`.
pub async fn tiles(ids: &[ObjectId], lang: &str) -> std::collections::HashMap<String, Value> {
    let Some(c) = posts() else { return Default::default() };
    let found = all(&c, doc! { "_id": { "$in": ids } }).await;
    let Value::Array(list) = to_json(found, lang).await else { return Default::default() };
    list.into_iter().filter_map(|p| Some((p["id"].as_str()?.to_string(), json!({ "preview": p["preview"], "minimap": p["minimap"], "animation": p["animation"], "tags": p["tags"] })))).collect()
}

/// The posts `filter` finds of those `ranked` (the search's, the best
/// first), in its order: a page of them after `skip`.
async fn by_rank(filter: Document, ranked: &[ObjectId], skip: usize) -> Result<Vec<Document>, mongodb::error::Error> {
    let Some(c) = posts() else { return Ok(Vec::new()) };
    let left: Vec<Document> = c.find(filter).projection(doc! { "_id": 1 }).await?.try_collect().await?;
    let left: std::collections::HashSet<ObjectId> = left.iter().filter_map(|d| d.get_object_id("_id").ok()).collect();
    let page: Vec<ObjectId> = ranked.iter().filter(|id| left.contains(id)).skip(skip).take(PAGE as usize).copied().collect();
    let mut got: Vec<Document> = c.find(doc! { "_id": { "$in": &page } }).await?.try_collect().await?;
    got.sort_by_key(|d| d.get_object_id("_id").ok().and_then(|id| page.iter().position(|p| *p == id)));
    Ok(got)
}

async fn find(filter: Document, newest_first: bool) -> Result<Vec<Document>, mongodb::error::Error> {
    let Some(c) = posts() else { return Ok(Vec::new()) };
    let options = FindOptions::builder().sort(doc! { "_id": if newest_first { -1 } else { 1 } }).limit(PAGE).build();
    c.find(filter).with_options(options).await?.try_collect().await
}

/// A wiki link's titles at most.
const TITLES_MAX: usize = 50;

/// GET /api/titles?t=<titles, one a line>&by=<user id>: the post each
/// title (any case) is, as `{title as asked: id}` (none: left out). Of
/// several, `by`'s (the linking post's author), else the oldest.
pub async fn titles(req: &Req) -> Reply {
    let asked: Vec<String> = req.query("t").unwrap_or_default().lines().map(str::trim).filter(|t| !t.is_empty() && t.chars().count() <= 200).take(TITLES_MAX).map(String::from).collect();
    let Ok(found) = crate::series::by_titles(&asked, &req.query("by").unwrap_or_default()).await else { return Reply::error(500, "the database") };
    let out: serde_json::Map<String, Value> = asked.into_iter().filter_map(|t| found.get(&t.to_lowercase()).map(|id| (t, json!(id.to_hex())))).collect();
    Reply::json(200, Value::Object(out).to_string())
}

/// Links with no text to other posts at most (a page's asked at once).
const LINKS_MAX: usize = 300;

/// What links with no text to other posts show (md-rs's `post_key` →
/// the post's title, ` › ` the heading's words with an anchor; a post
/// with no title, or no such post or heading: left out).
pub async fn link_names(asked: &[(String, String)]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Some(db) = crate::db() else { return out };
    let ids: Vec<ObjectId> = asked.iter().filter_map(|(id, _)| ObjectId::parse_str(id).ok()).collect();
    if ids.is_empty() {
        return out;
    }
    let texts = asked.iter().any(|(_, a)| !a.is_empty());
    let projection = if texts { doc! { "title": 1, "text": 1 } } else { doc! { "title": 1 } };
    let Ok(cur) = db.collection::<Document>("post").find(doc! { "_id": { "$in": ids } }).projection(projection).await else { return out };
    let found: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let mut elsewhere: std::collections::HashMap<&str, Document> = std::collections::HashMap::new();
    for (id, _) in asked.iter().filter(|(id, _)| !found.iter().any(|p| p.get_object_id("_id").is_ok_and(|o| o.to_hex() == *id))) {
        if let Some(o) = oid(id) && !elsewhere.contains_key(id.as_str()) && let Ok(Some(p)) = crate::moved::post(o).await {
            elsewhere.insert(id, p);
        }
    }
    for (id, anchor) in asked {
        let Some(p) = found.iter().find(|p| p.get_object_id("_id").is_ok_and(|o| o.to_hex() == *id)).or(elsewhere.get(id.as_str())) else { continue };
        let Ok(title) = p.get_str("title") else { continue };
        let name = if anchor.is_empty() {
            title.to_string()
        } else {
            let text = p.get_str("text").unwrap_or("");
            let body = crate::meta::parse(text).map(|m| m.body).unwrap_or_else(|_| text.to_string());
            let Some(h) = md::Doc::new(&body).headings().into_iter().find(|h| h.id == *anchor) else { continue };
            format!("{title} › {}", h.words.trim())
        };
        out.insert(md::post_key(id, anchor), name);
    }
    out
}

/// GET /api/links?k=<`id` or `id#anchor`, one a line>: what each link with
/// no text to that post shows, `{key: name}` (none: left out).
pub async fn links(req: &Req) -> Reply {
    let asked: Vec<(String, String)> = req
        .query("k")
        .unwrap_or_default()
        .lines()
        .take(LINKS_MAX)
        .filter_map(|k| {
            let (id, anchor) = k.split_once('#').unwrap_or((k, ""));
            md::post_of(&format!("/post/{id}")).map(|(id, _)| (id, anchor.to_string()))
        })
        .collect();
    let found = link_names(&asked).await;
    Reply::json(200, serde_json::to_string(&found).unwrap_or_else(|_| "{}".into()))
}

/// GET /api/posts?tags=a,b&not=c&q=<words>&author=<id>&credit=<name>&before=<id>:
/// the newest posts with all those tags and none of `not`'s (the words in the title, text or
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
    // None of these (a tag nobody has: no post's left out by it).
    let mut not = Vec::new();
    for spelling in req.query("not").unwrap_or_default().split(',').filter(|t| !t.trim().is_empty()) {
        not.extend(crate::tags::find(spelling).await);
    }
    let mut on = Document::new();
    if !tags.is_empty() {
        on.insert("$all", tags);
    }
    if !not.is_empty() {
        on.insert("$nin", not);
    }
    if !on.is_empty() {
        filter.insert("tags", on);
    }
    // A user's posts (their page): a Discord id, or a bot's `b…`.
    if let Some(author) = req.query("author").filter(|a| (!a.is_empty() && a.bytes().all(|b| b.is_ascii_digit())) || a.strip_prefix('b').is_some_and(crate::files::is_id)) {
        filter.insert("author", author);
    }
    // Words: the text search's (search.rs), the best first (`skip` the
    // ones seen, not `before`).
    let q = req.query("q").map(|q| q.trim().to_string()).filter(|q| !q.is_empty() && q.chars().count() <= 100);
    let ranked = q.as_deref().and_then(crate::search::find);
    if let Some(ids) = &ranked {
        filter.insert("_id", doc! { "$in": ids });
    }
    // Till it's made: words in the title, the text, the author or a file's name (any case;
    // a name's spaces, `_` `.` `-` as any: "Last Guards" is LastGuards.w3x).
    // A version's file finds its map too.
    if let Some(q) = q.filter(|_| ranked.is_none()) {
        let esc = |ch: char| if "\\^$.|?*+()[]{}".contains(ch) { format!("\\{ch}") } else { ch.to_string() };
        let like = doc! { "$regex": q.chars().map(esc).collect::<String>(), "$options": "i" };
        let loose = doc! { "$regex": q.chars().filter(|c| !c.is_whitespace()).map(esc).collect::<Vec<_>>().join("[\\s_.-]*"), "$options": "i" };
        let mut any = vec![doc! { "title": like.clone() }, doc! { "text": like.clone() }, doc! { "credits": like }];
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
    // A kind's posts (`map`, `model`, `texture`: Maps, Models, Textures;
    // a post tagged so but not one, an article, not among them).
    if let Some(k) = req.query("kind").filter(|k| matches!(k.as_str(), "map" | "model" | "texture" | "declaration")) {
        filter.insert("kind", k);
    }
    // The store's (`store=1`): those with elements (an answer's files aside).
    if req.query("store").as_deref() == Some("1") {
        filter.insert("element_keys.0", doc! { "$exists": true });
        filter.insert("answers.0", doc! { "$exists": false });
    }
    // A game path's variants (`<gamepath>`: a path, or its key), newest first.
    if let Some(p) = req.query("gamepath").filter(|p| !p.trim().is_empty()) {
        let key = if p.starts_with("t:") || p.starts_with("m:") { p.to_ascii_lowercase().replace('/', "\\") } else {
            match crate::assets::path_key(&p) {
                Ok(k) => k,
                Err(e) => return Reply::error(400, &e),
            }
        };
        filter.insert("gamepaths", key);
    }
    // An author's works (`<author>`: any of their names).
    if let Some(name) = req.query("credit").filter(|n| !n.trim().is_empty()) {
        filter.insert("credit_keys", doc! { "$in": crate::authors::keys_of(&name).await });
    }
    if let Some(before) = req.query("before").as_deref().and_then(oid).filter(|_| ranked.is_none()) {
        filter.insert("_id", doc! { "$lt": before });
    }
    if let Some(ids) = ranked {
        let skip: usize = req.query("skip").and_then(|s| s.parse().ok()).unwrap_or(0);
        return match by_rank(filter, &ids, skip).await {
            Ok(list) => Reply::json(200, to_json(list, &crate::tags::lang(req)).await.to_string()),
            Err(e) => {
                eprintln!("[posts] {e}");
                Reply::error(500, "the database")
            }
        };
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
    // (One put into another since: that one, its own id in it.)
    let Ok(Some(post)) = crate::moved::post(id).await else { return Reply::error(404, "no such post") };
    let id = post.get_object_id("_id").unwrap_or(id);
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
    let series = crate::series::of(&post, &to).await;
    // Its contents' posts (folded in its thread).
    let contents: Vec<String> = crate::series::items(&post).await.into_iter().flatten().map(|i| i.to_hex()).collect();
    let shown = shown(&post, req).await;
    let replaces_keys: Vec<String> = post.get_array("replaces").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    let carrier = post.get_str("carrier").ok().map(String::from);
    let (elements, others, shown_in) = tokio::join!(crate::elements::json(&post), crate::elements::others_json(&post), crate::elements::shown_in(id));
    let own = post.get("_id").cloned().unwrap_or(Bson::Null);
    let mut post = to_json(vec![post], &lang).await[0].clone();
    post["elements"] = elements;
    // Other posts' models shown with them, and the posts showing its own.
    post["others"] = others;
    post["carrier"] = json!(carrier);
    post["shown_in"] = shown_in;
    // Its models (its elements', else its files'): the looks others' posts give them.
    let mut models: Vec<String> = post["elements"].as_array().into_iter().flatten().filter_map(|b| b["model"].as_str().map(String::from)).collect();
    if models.is_empty() {
        models = post["files"].as_array().into_iter().flatten().filter(|f| f["slots"].is_array()).filter_map(|f| f["asset"].as_str().map(String::from)).collect();
    }
    post["looks"] = json!(crate::packs::looks(&models, &own).await);
    // The maps with its models in them (of a post of none, its textures: map_files.rs).
    let of_models = |f: &&Value| f["slots"].is_array();
    let its: Vec<&Value> = post["files"].as_array().into_iter().flatten().filter(|f| f["asset"].is_string()).collect();
    let its: Vec<String> = its.iter().copied().filter(|f| of_models(f) || !its.iter().any(of_models)).filter_map(|f| f["asset"].as_str().map(String::from)).chain(models.iter().cloned()).collect();
    post["in_maps"] = json!(crate::map_files::maps_with(&its, &lang).await);
    // A model's textures, a texture's models (assets.rs): shown under it.
    let keys: Vec<String> = post["files"].as_array().into_iter().flatten().filter_map(|f| f["asset"].as_str().map(String::from)).collect();
    match post["tags"].as_array().map(|t| t.iter().any(|t| t["id"] == "model")).zip(post["tags"].as_array().map(|t| t.iter().any(|t| t["id"] == "texture"))) {
        // What its first model is dressed in.
        Some((true, _)) if !keys.is_empty() => {
            let ids: Vec<String> = post["files"].as_array().into_iter().flatten().filter_map(|f| f["id"].as_str().map(String::from)).collect();
            let files = crate::files::by_ids(&ids).await;
            let model = ids.iter().filter_map(|id| files.iter().find(|f| f.get_str("_id") == Ok(id))).find(|f| f.contains_key("slots"));
            post["textures"] = match model {
                Some(f) => json!(crate::assets::textures_of(&crate::assets::slots_of(f)).await),
                None => json!([]),
            };
        }
        Some((_, true)) => {
            let mut used = crate::assets::models_using(&keys).await;
            // What it can stand for, and what can stand for it (`<replaces>`).
            let mut can = crate::assets::replacements(&keys).await;
            post["replaced_by"] = json!(keys.iter().flat_map(|k| can.remove(k).unwrap_or_default()).collect::<Vec<_>>());
            let kin = crate::assets::Kin::read().await;
            let others: Vec<String> = kin.all(&replaces_keys).into_iter().filter(|k| !keys.contains(k)).collect();
            let replaces = crate::assets::texture_posts(&others).await;
            // The models of what it stands for: used so, in its place
            // (`instead`, the viewer's `skin` to show it on them).
            for r in &replaces {
                let (Some(theirs), Some(mine)) = (r["key"].as_str(), keys.first()) else { continue };
                for mut m in crate::assets::models_using(&[theirs.to_string()]).await {
                    if used.iter().any(|u| u["id"] == m["id"]) {
                        continue;
                    }
                    m["instead"] = json!({ "id": r["id"], "title": r["title"] });
                    m["skin"] = json!(format!("{theirs}~{mine}"));
                    used.push(m);
                }
            }
            post["used_by"] = json!(used);
            post["replaces"] = json!(replaces);
        }
        _ => {}
    }
    post["lang"] = shown.0;
    post["shown"] = shown.1;
    post["translations"] = shown.2;
    Reply::json(200, json!({ "post": post, "answers": to_json(to, &lang).await, "thread": to_json(thread, &lang).await, "more": more, "series": series, "contents": contents }).to_string())
}

/// A post in its reader's languages (translations.rs): its language;
/// its title and text as they read them, and each unit's language
/// (null if it's the original all through); each language's share.
async fn shown(post: &Document, req: &Req) -> (Value, Value, Value) {
    let (Ok(base), Ok(id)) = (post.get_str("lang"), post.get_object_id("_id")) else { return (Value::Null, Value::Null, json!([])) };
    let table = crate::translations::table(id).await;
    let src = post.get_str("text").unwrap_or("");
    let progress: Vec<Value> = crate::translations::progress(src, base, &table).into_iter().map(|(l, n)| json!({ "lang": l, "percent": n })).collect();
    let mut chain = crate::translations::chain(req);
    chain.push(base.to_string());
    let (text, langs) = crate::translations::compose(src, base, &table, &chain);
    if langs.iter().all(|l| l == base) {
        return (json!(base), Value::Null, json!(progress));
    }
    let title = crate::meta::parse(&text).ok().and_then(|m| m.title);
    (json!(base), json!({ "title": title, "text": text, "langs": langs }), json!(progress))
}

#[derive(Deserialize)]
struct New {
    /// The post: markdown with its own elements (src/meta.rs): its
    /// title, tags, the posts it answers, its files (the poster's,
    /// uploaded first), a map's pictures.
    text: String,
    /// An edit's: the post's version it was made from (its `rev`).
    #[serde(default)]
    rev: Option<i64>,
    /// An edit putting back an older version's text (history.rs): which.
    #[serde(default)]
    revert: Option<i64>,
    /// An edit's pieces of edits proposed (edits.rs): which, their changes.
    #[serde(default)]
    took: Vec<Took>,
    /// Its files' ids, in order (the first its picture's); none said: an
    /// edit's as they were. A `<files>` in the text is them too.
    #[serde(default)]
    files: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Took {
    proposal: String,
    changes: Vec<usize>,
}

/// A post's version: one more each time it's written (none: 0).
pub fn rev_of(p: &Document) -> i64 {
    p.get_i64("rev").or_else(|_| p.get_i32("rev").map(i64::from)).unwrap_or(0)
}

/// POST /api/posts (JSON `{text}`, signed in): a new post; its id.
pub async fn create(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = posts() else { return Reply::error(503, "no database") };
    let Ok(new) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "not a post") };
    // A post's new text proposed (<edit>, or a native described already):
    // an edit of that post (edits.rs), not a post.
    match crate::meta::parse(new.text.trim()) {
        Ok(m) => match crate::edits::wanted(new.text.trim(), &m).await {
            Ok(Some(_)) if new.files.as_ref().is_some_and(|f| !f.is_empty()) => return Reply::error(400, "an edit adds no file (its author adds them)"),
            Ok(Some((target, base, text))) => return crate::edits::propose(&user, target, base, &text).await,
            Ok(None) => {}
            Err(r) => return r,
        },
        Err(e) => return Reply::error(400, &e),
    }
    let (mut post, body, answers, wanted) = match read(&c, &new.text, new.files.clone(), &user, &crate::tags::lang(req), None).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    // An answer translating the post it answers.
    let translation = match crate::meta::parse(&new.text) {
        Ok(m) => match crate::translations::wanted(&new.text, &m).await {
            Ok(t) => t,
            Err(r) => return r,
        },
        Err(e) => return Reply::error(400, &e),
    };
    post.insert("author", &user.id);
    // Its native's name claimed first (one post a name: two at once, one wins).
    let id = ObjectId::new();
    post.insert("_id", id);
    let native = crate::meta::parse(&new.text).ok().and_then(|m| m.declaration);
    if let Some(line) = &native {
        match crate::declarations::claim(id, line).await {
            Ok(true) => {}
            Ok(false) => return Reply::error(409, "another post describes it: an edit is proposed there"),
            Err(e) => return Reply::error(400, &e),
        }
    }
    let text = post.get_str("text").unwrap_or("").to_string();
    match c.insert_one(post).await {
        Ok(r) => {
            let id = r.inserted_id.as_object_id();
            if let Some(id) = id {
                crate::history::wrote(id, None, &text, &user.id, crate::history::How::Post).await;
                crate::proposals::make(id, &user, &answers, &wanted).await;
                if let Some(t) = translation {
                    crate::translations::make(id, &user, t).await;
                }
                crate::notify::post_made(id, &user.id, &body, &answers).await;
                crate::maps::touched(id, &answers).await;
                crate::series::sync(id).await;
                crate::looks::sync(id).await;
                if native.is_some() {
                    crate::declarations::changed().await;
                }
            }
            Reply::json(201, json!({ "id": id.map(|o| o.to_hex()), "code": crate::code::json(&crate::code::problems(&new.text)) }).to_string())
        }
        Err(_) => {
            crate::declarations::sync(id).await;
            Reply::error(500, "the database")
        }
    }
}

/// PUT /api/posts/<id> (`{text, rev}`): a post written anew by its writers (who posted it, its <author>'s user: authors.rs `writers`),
/// read as a new one is; only if it's still the version `rev` it was
/// edited from (else 409 with the post's `text` and `rev` now: nothing
/// written meanwhile, an accepted proposal say, is lost). What it was stays as it was: the posts it answers
/// (its place in threads), a map version's files (versions are new
/// posts); files and pictures it had pass even if deleted since. No one
/// is told again (its mentions were told when it was made).
pub async fn edit(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let (Some(c), Some(id)) = (posts(), oid(id)) else { return Reply::error(404, "no such post") };
    let Ok(new) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "not a post") };
    let Ok(Some(was)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    // Who posted it, or its <author> (authors.rs `writers`), or the right
    // `edits`: others propose.
    if !user.can(crate::roles::Right::Edits) && !crate::authors::writers(&was).await.contains(&user.id) {
        return Reply::error(403, "not yours: propose an edit (<edit>)");
    }
    let Some(base) = new.rev else { return Reply::error(400, "rev: the version edited from") };
    let changed = |p: &Document| Reply::json(409, json!({ "error": "the post changed meanwhile", "text": p.get_str("text").unwrap_or(""), "files": files_of(p), "rev": rev_of(p) }).to_string());
    if rev_of(&was) != base {
        return changed(&was);
    }
    // An author (not its poster) takes away only themselves.
    let (text, restored, dropped) = authors_kept(&was, &new.text, &user).await;
    // An older version back: its files too.
    let files = match (&new.files, new.revert) {
        (None, Some(of)) => crate::history::files_of(id, of).await,
        (f, _) => f.clone(),
    };
    let (mut set, _, _, _) = match read(&c, &text, files, &user, &crate::tags::lang(req), Some(&was)).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    set.insert("edited", mongodb::bson::DateTime::now());
    let how = match new.revert {
        Some(of) if (0..base).contains(&of) => crate::history::How::Revert(of),
        Some(_) => return Reply::error(400, "revert: an older version"),
        None => crate::history::How::Edit,
    };
    // What it takes of edits proposed to it.
    let mut took = Vec::new();
    for t in &new.took {
        let pr = match (crate::db(), mongodb::bson::oid::ObjectId::parse_str(&t.proposal)) {
            (Some(db), Ok(pid)) => db.collection::<Document>("proposal").find_one(doc! { "_id": pid, "post": id, "what": "edit" }).await.ok().flatten(),
            _ => None,
        };
        let Some(pr) = pr else { return Reply::error(400, "took: an edit proposed to this post") };
        if !crate::proposals::from_here(&pr).await {
            return Reply::error(410, "took: the answer proposing it was deleted");
        }
        took.push((pr.get_object_id("_id").unwrap_or(id), pr.get_str("by").unwrap_or("").to_string(), t.changes.clone()));
    }
    match store(&c, &was, set, &user.id, how).await {
        Ok(true) if !took.is_empty() => {
            for (pid, _, changes) in &took {
                crate::proposals::taken(*pid, base + 1, changes, &user.id).await;
            }
            crate::history::took(id, base + 1, took.iter().map(|(pid, by, _)| doc! { "proposal": pid, "by": by }).collect()).await;
            Reply::json(200, json!({ "id": id.to_hex(), "rev": base + 1, "code": crate::code::json(&crate::code::problems(&text)), "authors_restored": restored, "authors_dropped": dropped }).to_string())
        }
        Ok(true) => Reply::json(200, json!({ "id": id.to_hex(), "rev": base + 1, "code": crate::code::json(&crate::code::problems(&text)), "authors_restored": restored, "authors_dropped": dropped }).to_string()),
        // Written between the read and now.
        Ok(false) => match c.find_one(doc! { "_id": id }).await {
            Ok(Some(now)) => changed(&now),
            _ => Reply::error(404, "no such post"),
        },
        Err(r) => r,
    }
}

/// A post changed by an accepted proposal or a change of many posts'
/// tags (proposals.rs; `how`: which, in its history): `change` made
/// to its text as it is, read as its author's edit is (what it answers,
/// its versions as they were); made again on the text written meanwhile
/// if it was. Its version after (the same, if nothing changed); what
/// `change` refuses, refused.
pub async fn rewrite<F, Fut>(id: ObjectId, by: &str, how: fn() -> crate::history::How, change: F) -> Result<i64, Reply>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<String, Reply>>,
{
    let Some(c) = posts() else { return Err(Reply::error(503, "no database")) };
    for _ in 0..5 {
        let Ok(Some(was)) = c.find_one(doc! { "_id": id }).await else { return Err(Reply::error(404, "no such post")) };
        let old = was.get_str("text").unwrap_or("");
        let text = change(old.to_string()).await?;
        if text.trim() == old.trim() {
            return Ok(rev_of(&was));
        }
        let owner = crate::roles::User { id: was.get_str("author").unwrap_or("").to_string(), rights: Vec::new(), superadmin: false, assistant: false };
        let (set, _, _, _) = read(&c, &text, None, &owner, "en", Some(&was)).await?;
        if store(&c, &was, set, by, how()).await? {
            return Ok(rev_of(&was) + 1);
        }
    }
    Err(Reply::error(409, "the post keeps changing: try again"))
}

/// The authors `user`'s edit of `was` may give it: its poster (or the
/// right `authors`) any; another writer only takes themselves away (the
/// site's user an `<author>` names): the others they took away put back,
/// those they added taken out. The text kept, the names put back, taken out.
async fn authors_kept(was: &Document, text: &str, user: &crate::roles::User) -> (String, Vec<String>, Vec<String>) {
    let unchanged = (text.to_string(), Vec::new(), Vec::new());
    if was.get_str("author") == Ok(user.id.as_str()) || user.can(crate::roles::Right::Authors) {
        return unchanged;
    }
    let Ok(m) = crate::meta::parse(text) else { return unchanged };
    let key = crate::authors::key;
    let old: Vec<String> = was.get_array("credits").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
    let has = |list: &[String], n: &str| list.iter().any(|x| key(x) == key(n));
    let mut restored = Vec::new();
    for n in old.iter().filter(|n| !has(&m.authors, n)) {
        if crate::authors::user_of(n).await.as_deref() != Some(user.id.as_str()) {
            restored.push(n.clone());
        }
    }
    let dropped: Vec<String> = m.authors.iter().filter(|n| !has(&old, n)).cloned().collect();
    let mut out = crate::meta::authors_without(text, |n| has(&dropped, n));
    for n in &restored {
        out = crate::meta::author_added(&out, n);
    }
    (out, restored, dropped)
}

/// A post's fields set anew (those it no longer has taken away), its
/// version one more, by `by` (kept in its history); only if it's still
/// the version `was` (false: it was written meanwhile).
async fn store(c: &mongodb::Collection<Document>, was: &Document, set: Document, by: &str, how: crate::history::How) -> Result<bool, Reply> {
    let text = set.get_str("text").unwrap_or("").to_string();
    let Ok(id) = was.get_object_id("_id") else { return Err(Reply::error(404, "no such post")) };
    let rev = rev_of(was);
    let same = if rev == 0 { doc! { "$or": [{ "rev": { "$exists": false } }, { "rev": 0 }] } } else { doc! { "rev": rev } };
    let mut unset = doc! {};
    for k in ["title", "credits", "credit_keys", "preview", "minimap", "carrier"] {
        if !set.contains_key(k) {
            unset.insert(k, "");
        }
    }
    let mut update = doc! { "$set": set, "$inc": { "rev": 1_i64 } };
    if !unset.is_empty() {
        update.insert("$unset", unset);
    }
    let mut filter = doc! { "_id": id };
    filter.extend(same);
    match c.update_one(filter, update).await {
        Ok(r) if r.matched_count == 1 => {
            crate::history::wrote(id, Some(was), &text, by, how).await;
            // Its kind's table as its text says now.
            crate::declarations::sync(id).await;
            crate::maps::refresh(id).await;
            crate::series::sync(id).await;
            crate::looks::sync(id).await;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(_) => Err(Reply::error(500, "the database")),
    }
}

/// A post's files' ids, in their order.
pub fn files_of(p: &Document) -> Vec<String> {
    p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect()
}

/// A post's text and its files apart: `<files>` out of it (those who write
/// it in: the extension, assistants, older versions), its ids after the
/// ones given (`files`); with neither, the files the post `was` had. A
/// `settings.bni` among them: what it says in the text's `<model>`.
async fn apart(text: &str, files: Option<Vec<String>>, was: Option<&Document>) -> Result<(String, Vec<String>), String> {
    let m = crate::meta::parse(text)?;
    let named = crate::meta::spans(text).iter().any(|e| e.name == "files");
    // (Each once.)
    let mut list: Vec<String> = Vec::new();
    for f in match files {
        None if !named => was.map(files_of).unwrap_or_default(),
        f => f.unwrap_or_default(),
    }
    .iter()
    .chain(&m.files)
    {
        if !list.contains(f) {
            list.push(f.clone());
        }
    }
    let text = if named { crate::meta::files_out(text) } else { text.to_string() };
    if !m.model && !m.texture {
        return Ok((text, list));
    }
    let found = crate::files::by_ids(&list).await;
    let Some(said) = crate::elements::settings_of(&found).await? else { return Ok((text, list)) };
    let text = if said.trim().is_empty() { text } else { crate::meta::said_in(&text, &said).ok_or("no <model> in the text")? };
    // (Read back whole: nothing in it closes the element.)
    if crate::meta::parse(&text)?.said.as_deref().unwrap_or("") != said.trim() {
        return Err(format!("{}: not for a post's text", crate::elements::SETTINGS));
    }
    let is = |f: &String| found.iter().any(|d| d.get_str("_id") == Ok(f) && d.get_str("original").or(d.get_str("name")).is_ok_and(|n| n.eq_ignore_ascii_case(crate::elements::SETTINGS)));
    list.retain(|f| !is(f));
    Ok((text, list))
}

/// At start: the posts whose text still says `<files>` (before 2027-01-01)
/// written without it ([`apart`]), a version of the site's each. One that
/// can't be is left as it is, and said. To be deleted once warraft.org has
/// been through it.
pub async fn files_out(db: &mongodb::Database) -> mongodb::error::Result<()> {
    use futures_util::{StreamExt, TryStreamExt};
    let c = db.collection::<Document>("post");
    let old: Vec<Document> = c.find(doc! { "text": { "$regex": "(^|\n)<files>" } }).sort(doc! { "_id": 1 }).await?.try_collect().await?;
    let one = |p: Document| {
        let c = c.clone();
        async move {
            let (Ok(id), Ok(text)) = (p.get_object_id("_id"), p.get_str("text")) else { return false };
            // (Its files as it has them: one deleted since is out of them.)
            let had = files_of(&p);
            let made = match apart(text, None, None).await {
                Ok((t, _)) if t == text => return false,
                Ok((t, f)) => crate::meta::parse(&t).map(|m| (t, f.into_iter().filter(|x| had.contains(x)).collect::<Vec<_>>(), m)),
                Err(e) => Err(e),
            };
            let (new, files, m) = match made {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("[files] {id}: left as it is: {e}");
                    return false;
                }
            };
            // What its files are for comes out the same.
            if m.said.is_some() {
                let was = p.get_array("elements").cloned().unwrap_or_default();
                match crate::elements::fields(&files, m.said.as_deref()).await {
                    Ok((now, _)) if now == was => {}
                    Ok(_) => {
                        eprintln!("[files] {id}: left as it is: its elements would be others");
                        return false;
                    }
                    Err(e) => {
                        eprintln!("[files] {id}: left as it is: {e}");
                        return false;
                    }
                }
            }
            let done = c.update_one(doc! { "_id": id, "text": text }, doc! { "$set": { "text": &new, "files": files }, "$inc": { "rev": 1_i64 } }).await.is_ok_and(|r| r.modified_count == 1);
            if done {
                crate::history::wrote(id, Some(&p), &new, "", crate::history::How::Site).await;
            }
            done
        }
    };
    let all = old.len();
    let done = futures_util::stream::iter(old).map(one).buffer_unordered(8).filter(|d| std::future::ready(*d)).count().await;
    if all > 0 {
        println!("[files] {done} of {all} posts without <files>");
    }
    Ok(())
}

/// A post's text read and checked: what's kept of it (its fields, not
/// who posted it), its body, the posts it answers. `was`: the post it
/// rewrites (see [`edit`]). `files`: its files, if they're said ([`apart`]).
#[allow(clippy::too_many_arguments)]
async fn read(c: &mongodb::Collection<Document>, text: &str, files: Option<Vec<String>>, user: &crate::roles::User, lang: &str, was: Option<&Document>) -> Result<(Document, String, Vec<ObjectId>, Vec<crate::proposals::Wanted>), Reply> {
    let text = text.trim().to_string();
    if text.chars().count() > TEXT_MAX {
        return Err(Reply::error(400, "the text: up to 100000 characters"));
    }
    let m = crate::meta::parse(&text).map_err(|e| Reply::error(400, &e))?;
    // What it proposes to the post it answers: taken out of the text and
    // kept apart (proposals.rs); in an edit, a line in their place.
    let (wanted, text) = match was {
        None => (crate::proposals::wanted(&m, lang).await?, crate::proposals::taken_out(&text)),
        Some(_) => (Vec::new(), crate::proposals::moved_out(&text, lang)),
    };
    // In the order given: the first is the post's own (its preview's).
    let (text, files) = apart(&text, files, was).await.map_err(|e| Reply::error(400, &e))?;
    let m = crate::meta::parse(&text).map_err(|e| Reply::error(400, &e))?;
    // Files: the new ones checked (there, the poster's); those it had pass.
    let had: Vec<String> = was.map(|w| files_of(w).into_iter().chain(["preview", "minimap"].iter().filter_map(|k| w.get_str(k).ok().map(String::from))).collect()).unwrap_or_default();
    if files.len() > crate::files::POST_FILES {
        return Err(Reply::error(400, &format!("up to {} files", crate::files::POST_FILES)));
    }
    let fresh: Vec<String> = files.iter().filter(|f| !had.contains(f)).cloned().collect();
    crate::files::for_post(&fresh, user).await?;
    // A map uploaded without `<map></map>` (from the site, not the
    // editor): a post answering none, of no other kind, with one map
    // file is a map's; the element put in its text (it says what it is).
    let (text, m) = if !m.map && !m.model && !m.texture && m.declaration.is_none() && m.reply.is_empty() && crate::maps::one_file(&files, false).await.is_ok() {
        let text = crate::meta::map_added(&text);
        let m = crate::meta::parse(&text).map_err(|e| Reply::error(400, &e))?;
        (text, m)
    } else {
        (text, m)
    };
    // A map's post without pictures: its map's (maps.rs), made here, put in.
    let mut had = had;
    let (text, m) = match m.map {
        true => match crate::maps::with_pictures(&text, &m, &files).await {
            Some(text) => {
                let m = crate::meta::parse(&text).map_err(|e| Reply::error(400, &e))?;
                had.extend(m.preview.iter().chain(&m.minimap).cloned());
                (text, m)
            }
            None => (text, m),
        },
        false => (text, m),
    };
    // A map's or a version's post without a title: its name (maps.rs).
    let (text, m) = match crate::maps::title_for(&m, &files).await {
        Some(t) => {
            let text = format!("<title>{}</title>\n{text}", t.replace('<', "‹"));
            let m = crate::meta::parse(&text).map_err(|e| Reply::error(400, &e))?;
            (text, m)
        }
        None => (text, m),
    };
    let mut pictures = Document::new();
    for (key, id) in [("preview", &m.preview), ("minimap", &m.minimap)] {
        if let Some(id) = id {
            let id = if had.contains(id) { id.clone() } else { crate::files::picture(id, user).await? };
            pictures.insert(key, id);
        }
    }
    // Its language (translations.rs): a code, as written.
    let written_in = match &m.lang {
        Some(l) => Some(crate::translations::code(l).ok_or_else(|| Reply::error(400, "<lang>: a language's code (ru, en, pt-BR)"))?),
        None => None,
    };
    // The declaration it describes (declarations.rs): one post a name.
    let native = crate::declarations::of(&m).map_err(|e| Reply::error(400, &e))?;
    if let Some((name, _)) = &native
        && let Some(o) = crate::declarations::owner(name).await
        && o.get_object_id("_id").ok() != was.and_then(|w| w.get_object_id("_id").ok())
    {
        return Err(Reply::error(409, &format!("{name} is described by the post {}: an edit is proposed there", o.get_object_id("_id").map(|i| i.to_hex()).unwrap_or_default())));
    }
    // One kind (map, model, texture, a declaration's).
    if [m.map, m.model, m.texture, native.is_some()].iter().filter(|k| **k).count() > 1 {
        return Err(Reply::error(400, "one of <map>, <model>, <texture>, <declaration>"));
    }
    // A model's, a texture's (assets.rs): a file of it among its files.
    if m.model || m.texture {
        let exts: &[&str] = if m.model { &["mdx", "mdl"] } else { &["blp", "tga", "dds"] };
        let has = crate::files::by_ids(&files).await.iter().any(|f| f.get_str("name").ok().and_then(|n| n.rsplit_once('.')).is_some_and(|(_, e)| exts.contains(&e.to_ascii_lowercase().as_str())));
        // (A look of a model that's elsewhere: what's said names it.)
        if !has && m.said.is_none() {
            let name = if m.model { "<model></model>: a model (.mdx .mdl)" } else { "<texture></texture>: a texture (.blp .tga .dds)" };
            return Err(Reply::error(400, &format!("{name} among its files")));
        }
    }
    // A map's (maps.rs): its one map file; the tag `map` its.
    if m.map {
        let was_map = was.is_some_and(|w| w.get_str("kind") == Ok("map"));
        crate::maps::one_file(&files, was_map).await.map_err(|e| Reply::error(400, &e))?;
    }
    let title = m.title.filter(|t| !t.is_empty());
    // No text: a post of files (a map published) with a title.
    // An answer of proposals alone: those are its content.
    let empty = m.body.trim().is_empty() && (files.is_empty() && pictures.is_empty() || title.is_none()) && wanted.is_empty();
    if empty || title.as_ref().is_some_and(|t| t.chars().count() > TITLE_MAX) {
        return Err(Reply::error(400, "a text (none only for files with a <title>), the title up to 200 characters"));
    }
    // Who made it, as written (who that is: authors.rs's table).
    if m.authors.len() > AUTHORS_MAX || m.authors.iter().any(|a| a.chars().count() > 100) {
        return Err(Reply::error(400, "up to 10 <author>s, a name up to 100 characters"));
    }
    let credits = m.authors.clone();
    if m.tags.len() > TAGS_MAX {
        return Err(Reply::error(400, &format!("up to {TAGS_MAX} tags and {ANSWERS_MAX} answered posts")));
    }
    let mut tags = Vec::new();
    for t in &m.tags {
        tags.extend(crate::tags::find_or_make(t, lang).await);
    }
    // A kind's tag its (map, model, texture).
    for (yes, tag) in [(m.map, "map"), (m.model, "model"), (m.texture, "texture")] {
        if yes {
            tags.push(tag.to_string());
        }
    }
    tags.sort();
    tags.dedup();
    let mut answers: Vec<ObjectId> = Vec::new();
    for a in &m.reply {
        let Some(id) = oid(a) else { return Err(Reply::error(400, &format!("<reply>: {a} isn't a post's id"))) };
        answers.push(crate::moved::to(id).await.map_or(id, |(to, _)| to));
    }
    answers.sort();
    answers.dedup();
    if tags.len() > TAGS_MAX || answers.len() > ANSWERS_MAX {
        return Err(Reply::error(400, &format!("up to {TAGS_MAX} tags and {ANSWERS_MAX} answered posts")));
    }
    match was {
        Some(w) => {
            // What answers it, what it answers: as they were.
            let mut before: Vec<ObjectId> = w.get_array("answers").map(|a| a.iter().filter_map(Bson::as_object_id).collect()).unwrap_or_default();
            before.sort();
            if before != answers {
                return Err(Reply::error(400, "<reply>: what a post answers stays as it was"));
            }
            // A map's versions: as they were (a new one is a new post).
            let versions = |ids: Vec<String>| async move {
                let mut v: Vec<String> = crate::files::by_ids(&ids).await.iter().filter(|f| f.contains_key("version")).filter_map(|f| f.get_str("_id").ok().map(String::from)).collect();
                v.sort();
                v
            };
            let before: Vec<String> = w.get_array("files").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
            if versions(before).await != versions(files.clone()).await {
                return Err(Reply::error(400, "a map's version stays in its post (a new version: a new post)"));
            }
        }
        None => {
            // Answers only to posts that are there.
            if !answers.is_empty() && c.count_documents(doc! { "_id": { "$in": &answers } }).await.ok() != Some(answers.len() as u64) {
                return Err(Reply::error(400, "an answered post isn't there"));
            }
            versions_go_up(c, &user.id, &answers, &files).await?;
        }
    }
    // The text kept whole (its elements in it); what they say beside it,
    // for finding and showing.
    let idents = crate::declarations::idents(&text);
    let mut post = doc! { "text": text, "tags": tags, "answers": &answers, "files": &files };
    if !credits.is_empty() {
        post.insert("credit_keys", credits.iter().map(|a| crate::authors::key(a)).collect::<Vec<_>>());
        post.insert("credits", credits);
    }
    if let Some(t) = title {
        post.insert("title", t);
    }
    // An edit without it: none (`$unset` by store's whole set).
    post.insert("lang", written_in.map_or(Bson::Null, Bson::String));
    // Its kind (indexed; each kind's table: maps.rs, declarations.rs).
    let kind = if m.map {
        Bson::String("map".into())
    } else if m.model {
        Bson::String("model".into())
    } else if m.texture {
        Bson::String("texture".into())
    } else if native.is_some() {
        Bson::String("declaration".into())
    } else {
        Bson::Null
    };
    post.insert("kind", kind);
    post.insert("idents", idents);
    // The game's paths it replaces (`<gamepath>`): their keys.
    let mut gamepaths: Vec<String> = Vec::new();
    for p in &m.gamepaths {
        let k = crate::assets::path_key(p).map_err(|e| Reply::error(400, &e))?;
        if !gamepaths.contains(&k) {
            gamepaths.push(k);
        }
    }
    post.insert("gamepaths", gamepaths);
    // The textures it can stand for (`<replaces>`: a texture's post, a
    // post with one texture, or the texture's key): their keys, a
    // model's texture found by its key (assets.rs).
    let (mut replaces, mut replaces_posts) = (Vec::<String>::new(), Vec::<ObjectId>::new());
    if !m.replaces.is_empty() && !m.texture && !m.model {
        return Err(Reply::error(400, "<replaces>: a texture's post (<texture></texture>) or a model's only"));
    }
    for id in &m.replaces {
        let (keys, at) = named_textures(id).await.map_err(|e| Reply::error(400, &format!("<replaces>{e}")))?;
        for k in keys {
            if !replaces.contains(&k) {
                replaces.push(k);
            }
        }
        if let Some(o) = at && !replaces_posts.contains(&o) {
            replaces_posts.push(o);
        }
    }
    // What its files are for (elements.rs), in the order the text has them.
    let (elements, element_keys) = crate::elements::fields(&files, m.said.as_deref()).await.map_err(|e| Reply::error(400, &e))?;
    // A model's post with `<replaces>`, or a texture's of the game's: its
    // one texture is a variation of those (assets.rs `Kin`).
    let own = match replaces.is_empty() {
        true => Vec::new(),
        false => skins(&files, &crate::elements::of_post(&doc! { "elements": &elements })).await,
    };
    if !replaces.is_empty() && (m.model || own.first().is_some_and(|k| crate::game_files::path(k).is_some())) {
        let [own] = &own[..] else {
            return Err(Reply::error(400, &format!("<replaces>: a model's post must have one texture of its own (icons aside), it has {}", own.len())));
        };
        replaces.retain(|k| k != own);
        post.insert("variation", own);
    }
    post.insert("elements", elements);
    post.insert("element_keys", element_keys);
    // Others' models shown with them (`<elements>`).
    post.insert("others", crate::elements::others(&m.elements, was).await.map_err(|e| Reply::error(400, &e))?);
    // What an attachment's shown on (`<carrier>`).
    if let Some(c) = &m.carrier {
        post.insert("carrier", crate::carrier::said(c, was).await.map_err(|e| Reply::error(400, &e))?);
    }
    post.insert("replaces", replaces);
    post.insert("replaces_posts", replaces_posts);
    post.extend(pictures);
    Ok((post, m.body, answers, wanted))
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
    let Ok(Some(p)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    if p.get_str("author") != Ok(user.id.as_str()) && !user.can(crate::roles::Right::DeletePosts) {
        return Reply::error(403, "not yours");
    }
    // Put into another post (`?into=`): its address leads there (moved.rs).
    if let Some(to) = req.query("into") {
        let Some(to) = oid(&to).filter(|to| *to != id) else { return Reply::error(400, "into: another post's id") };
        let Ok(Some(t)) = c.find_one(doc! { "_id": to }).await else { return Reply::error(404, "into: no such post") };
        if !user.can(crate::roles::Right::Edits) && !crate::authors::writers(&t).await.contains(&user.id) {
            return Reply::error(403, "into: not yours");
        }
        if t.get_array("answers").is_ok_and(|a| a.contains(&Bson::ObjectId(id))) {
            return Reply::error(400, "into: it answers this one");
        }
        if crate::moved::put(&p, to).await.is_err() {
            return Reply::error(500, "the database");
        }
    }
    // Kept first (a crash between: kept and still there, not lost).
    if let Err(r) = crate::history::deleting(&p, &user.id).await {
        return r;
    }
    match c.delete_one(doc! { "_id": id }).await {
        Ok(r) if r.deleted_count == 1 => {
            crate::search::dirty();
            crate::proposals::forget(id).await;
            crate::notify::post_gone(id).await;
            crate::declarations::sync(id).await;
            crate::series::linking(id).await;
            let answers: Vec<ObjectId> = p.get_array("answers").map(|a| a.iter().filter_map(Bson::as_object_id).collect()).unwrap_or_default();
            crate::maps::touched(id, &answers).await;
            Reply::json(200, "null".into())
        }
        Ok(_) => Reply::error(404, "no such post"),
        Err(_) => Reply::error(500, "the database"),
    }
}
