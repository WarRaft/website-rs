//! A series (a book): posts read in an order. The order is the book's
//! post's (its contents'), one of two:
//!
//! - `<sidebar>`: a list (`- ` items, two spaces a level) of links to
//!   posts (`[[Title]]`, a link to `/post/<id>`: an item's first) and
//!   groups (an item without one, its children under it). Shown beside
//!   the book and every post in it as a tree; ← → go through its links
//!   top to bottom. A link to a post that's a book of its own (has a
//!   `<sidebar>`, given no children here) has that book's tree under it:
//!   books in books, `DEEP` at most, a book once (no loops); past
//!   `BUDGET` items asked when opened. A book in another's sidebar is
//!   shown in the outer one's tree.
//! - Else a numbered list of links in its text: `1. [[Title]]` (an
//!   item's first), the ← → bar only.
//!
//! A post is in a book whose sidebar links it (its links kept on the
//! book: `book_links`), else in a numbered contents of a post it answers
//! (`GET /api/posts/<id>`'s `series`). Nothing to write but the contents.

use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde_json::{Value, json};
use std::collections::HashMap;

/// A contents' item: a post by its title or its id.
#[derive(Debug, PartialEq)]
pub enum Item {
    Title(String),
    Id(ObjectId),
}

/// A text's contents (md-rs's): its numbered lists' items' first link to
/// a post (`[[Title]]`, or a link to `/post/<id>`), in order.
pub fn contents(text: &str) -> Vec<Item> {
    let doc = md::Doc::new(text);
    let mut out = Vec::new();
    doc.root.each(&mut |list, _| {
        if !matches!(list.kind, md::Kind::List { ordered: true }) {
            return;
        }
        for p in &list.parts {
            let md::Part::Node(item) = p else { continue };
            out.extend(link(item));
        }
    });
    out
}

/// A node's first link to a post (`[[Title]]`, a link to `/post/<id>`).
fn link(node: &md::Node) -> Option<Item> {
    let mut first = None;
    node.each(&mut |n, _| {
        if first.is_some() {
            return;
        }
        first = match &n.kind {
            md::Kind::Wiki { title, .. } if !title.trim().is_empty() => Some(Item::Title(title.trim().to_string())),
            md::Kind::Link { href } | md::Kind::Url { href } => href.find("/post/").and_then(|a| ObjectId::parse_str(href[a + 6..].chars().take(24).collect::<String>()).ok()).map(Item::Id),
            _ => None,
        };
    });
    first
}

/// A `<sidebar>`'s item: its words, the post it links (none: a group's
/// name), how deep it is.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub link: Option<Item>,
    pub depth: usize,
}

/// A text's `<sidebar>`: its list's items in order (none: no sidebar).
pub fn sidebar(text: &str) -> Option<Vec<Entry>> {
    let e = crate::meta::spans(text).into_iter().find(|e| e.name == "sidebar")?;
    let doc = md::Doc::new(&text[e.open..e.close]);
    let mut out = Vec::new();
    doc.root.each(&mut |n, _| {
        let md::Kind::Item { depth } = n.kind else { return };
        let (a, b) = n.inner();
        let label = md::plain(&doc.text(a, b)).split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(Entry { label, link: link(n), depth });
    });
    Some(out)
}

/// The posts these titles are (any case; of several, `by`'s, else the
/// oldest): by the title in lower case.
pub async fn by_titles(asked: &[String], by: &str) -> mongodb::error::Result<HashMap<String, ObjectId>> {
    let mut out = HashMap::new();
    let Some(db) = crate::db() else { return Ok(out) };
    if asked.is_empty() {
        return Ok(out);
    }
    let esc = |t: &str| t.chars().map(|ch| if "\\^$.|?*+()[]{}".contains(ch) { format!("\\{ch}") } else { ch.to_string() }).collect::<String>();
    let c = db.collection::<Document>("post");
    // As written first (the title's index), then any case for those not found.
    let mut found: Vec<Document> = c.find(doc! { "title": { "$in": asked } }).projection(doc! { "title": 1, "author": 1 }).sort(doc! { "_id": 1 }).await?.try_collect().await?;
    let rest: Vec<Document> = asked
        .iter()
        .filter(|t| !found.iter().any(|p| p.get_str("title") == Ok(t.as_str())))
        .map(|t| doc! { "title": { "$regex": format!("^{}$", esc(t)), "$options": "i" } })
        .collect();
    if !rest.is_empty() {
        found.extend(c.find(doc! { "$or": rest }).projection(doc! { "title": 1, "author": 1 }).sort(doc! { "_id": 1 }).await?.try_collect::<Vec<_>>().await?);
        found.sort_by_key(|p| p.get_object_id("_id").ok());
    }
    for t in asked {
        let key = t.to_lowercase();
        let of: Vec<&Document> = found.iter().filter(|p| p.get_str("title").is_ok_and(|x| x.to_lowercase() == key)).collect();
        let pick = of.iter().find(|p| !by.is_empty() && p.get_str("author") == Ok(by)).or(of.first());
        if let Some(id) = pick.and_then(|p| p.get_object_id("_id").ok()) {
            out.insert(key, id);
        }
    }
    Ok(out)
}

/// A post's contents: each item's post (None: no post has that title).
pub async fn items(book: &Document) -> Vec<Option<ObjectId>> {
    let text = book.get_str("text").unwrap_or("");
    let items = match sidebar(text) {
        Some(s) => s.into_iter().filter_map(|e| e.link).collect(),
        None => contents(text),
    };
    let titles: Vec<String> = items.iter().filter_map(|i| if let Item::Title(t) = i { Some(t.clone()) } else { None }).collect();
    let found = by_titles(&titles, book.get_str("author").unwrap_or("")).await.unwrap_or_default();
    items
        .iter()
        .map(|i| match i {
            Item::Id(id) => Some(*id),
            Item::Title(t) => found.get(&t.to_lowercase()).copied(),
        })
        .collect()
}

/// How deep books go in books.
const DEEP: usize = 4;
/// A tree's items loaded at most, besides the books on the way to the
/// post shown (the rest are asked when opened: `GET /api/books/<id>`).
const BUDGET: usize = 600;

/// A book: a post with a `<sidebar>`, its links kept (`book_links`, `sync`).
fn has_sidebar(p: &Document) -> bool {
    p.get_str("text").is_ok_and(|t| sidebar(t).is_some())
}

/// A tree being made: the books in it so far (no loops), the books on the
/// way to the post shown (always opened), the items so far.
struct Making {
    seen: std::collections::HashSet<ObjectId>,
    way: std::collections::HashSet<ObjectId>,
    count: usize,
}

/// A book's tree (`[{label, id, title, book, more, children}]`): its
/// sidebar's items, their links found; an item linking a book of its own,
/// with no children here, that book's tree under it while within `BUDGET`
/// (or on the way), else `more` (its tree asked when opened).
fn tree<'a>(book: &'a Document, m: &'a mut Making, level: usize) -> futures_util::future::BoxFuture<'a, Vec<Value>> {
    Box::pin(async move {
        let entries = sidebar(book.get_str("text").unwrap_or("")).unwrap_or_default();
        let ids = kept_links(book).await;
        let c = crate::db().map(|d| d.collection::<Document>("post"));
        // The linked posts' titles, and which are books (one query).
        let linked: Vec<ObjectId> = ids.iter().flatten().copied().collect();
        let docs: Vec<Document> = match &c {
            Some(c) if !linked.is_empty() => match c.find(doc! { "_id": { "$in": &linked } }).projection(doc! { "title": 1, "book_links": 1 }).await {
                Ok(cur) => cur.try_collect().await.unwrap_or_default(),
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        };
        m.count += entries.len();
        // Flat, each with its depth, then nested.
        let mut flat: Vec<(usize, Value)> = Vec::new();
        let mut links = ids.into_iter();
        for (k, e) in entries.iter().enumerate() {
            let id = if e.link.is_some() { links.next().flatten() } else { None };
            let d = id.and_then(|id| docs.iter().find(|d| d.get_object_id("_id") == Ok(id)));
            let title = d.and_then(|d| d.get_str("title").ok()).unwrap_or("");
            let label = if e.label.is_empty() { title.to_string() } else { e.label.clone() };
            let has_children = entries.get(k + 1).is_some_and(|n| n.depth > e.depth);
            let is_book = d.is_some_and(|d| d.contains_key("book_links")) && !has_children;
            let mut children = Vec::new();
            let mut more = false;
            if let (true, Some(id), Some(c)) = (is_book, id, &c)
                && level + 1 < DEEP
                && !m.seen.contains(&id)
            {
                if m.way.contains(&id) || m.count < BUDGET {
                    if let Ok(Some(inner)) = c.find_one(doc! { "_id": id }).await {
                        m.seen.insert(id);
                        children = tree(&inner, m, level + 1).await;
                    }
                } else {
                    more = true;
                }
            }
            flat.push((e.depth, json!({ "label": label, "id": id.map(|i| i.to_hex()), "title": title, "book": is_book, "more": more, "children": children })));
        }
        nest(flat)
    })
}

/// A book's links as kept (`sync`), else found now.
async fn kept_links(book: &Document) -> Vec<Option<ObjectId>> {
    match book.get_array("book_links") {
        Ok(a) => a.iter().map(|b| b.as_object_id()).collect(),
        Err(_) => items(book).await,
    }
}

/// The book whose sidebar links `id` (the oldest), but none of `not`.
async fn book_linking(id: ObjectId, not: &std::collections::HashSet<ObjectId>) -> Option<Document> {
    let c = crate::db()?.collection::<Document>("post");
    let not: Vec<ObjectId> = not.iter().copied().collect();
    c.find_one(doc! { "book_links": id, "_id": { "$nin": not } }).sort(doc! { "_id": 1 }).await.ok().flatten()
}

/// A post's links kept as its sidebar says (`book_links`, each link's
/// post or null; none: no sidebar): who links a post is asked by them,
/// the tree read from them (titles not looked up on every page). On every
/// write of a post.
pub async fn sync(id: ObjectId) {
    let Some(c) = crate::db().map(|d| d.collection::<Document>("post")) else { return };
    let Ok(Some(p)) = c.find_one(doc! { "_id": id }).await else { return };
    let update = if has_sidebar(&p) {
        let links: Vec<mongodb::bson::Bson> = items(&p).await.into_iter().map(|i| i.map_or(mongodb::bson::Bson::Null, mongodb::bson::Bson::ObjectId)).collect();
        doc! { "$set": { "book_links": links } }
    } else if p.contains_key("book_links") {
        doc! { "$unset": { "book_links": "" } }
    } else {
        return;
    };
    let _ = c.update_one(doc! { "_id": id }, update).await;
}

/// The books whose links have `id` (a post deleted or gone for good:
/// null now) or a null (a post restored: its title found again) kept
/// again.
pub async fn linking(id: ObjectId) {
    let Some(c) = crate::db().map(|d| d.collection::<Document>("post")) else { return };
    // (A null in it: `null` alone would be every post without the field.)
    let Ok(cur) = c.find(doc! { "$or": [{ "book_links": id }, { "book_links": { "$type": "null" } }] }).projection(doc! { "_id": 1 }).await else { return };
    for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
        if let Ok(b) = d.get_object_id("_id") {
            sync(b).await;
        }
    }
}

/// At start: the indexes of `book_links` and titles, every book's links kept again
/// (a title linked may be a post made since).
pub async fn start(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("post");
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "book_links": 1 }).build()).await?;
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "title": 1 }).build()).await?;
    let ids: Vec<Document> = c.find(doc! { "$or": [{ "text": { "$regex": "<sidebar>" } }, { "book_links": { "$exists": true } }] }).projection(doc! { "_id": 1 }).await?.try_collect().await?;
    for d in ids {
        if let Ok(id) = d.get_object_id("_id") {
            sync(id).await;
        }
    }
    Ok(())
}

/// GET /api/books/<id>: a book's tree (`{sidebar}`), opened in another's.
pub async fn get(id: &str) -> crate::http::Reply {
    let (Some(c), Ok(id)) = (crate::db().map(|d| d.collection::<Document>("post")), ObjectId::parse_str(id)) else { return crate::http::Reply::error(404, "no such book") };
    let Ok(Some(book)) = c.find_one(doc! { "_id": id }).await else { return crate::http::Reply::error(404, "no such book") };
    if !has_sidebar(&book) {
        return crate::http::Reply::error(404, "not a book");
    }
    let mut m = Making { seen: std::collections::HashSet::from([id]), way: Default::default(), count: 0 };
    let t = tree(&book, &mut m, 0).await;
    crate::http::Reply::json(200, json!({ "sidebar": t }).to_string())
}

/// Items with their depths as a tree: each under the last shallower one.
fn nest(flat: Vec<(usize, Value)>) -> Vec<Value> {
    let mut stack: Vec<(usize, Value)> = Vec::new();
    let mut top = Vec::new();
    let close = |stack: &mut Vec<(usize, Value)>, top: &mut Vec<Value>| {
        let (_, v) = stack.pop().expect("an item");
        match stack.last_mut() {
            Some((_, p)) => p["children"].as_array_mut().expect("children").push(v),
            None => top.push(v),
        }
    };
    for (depth, v) in flat {
        while stack.last().is_some_and(|(d, _)| *d >= depth) {
            close(&mut stack, &mut top);
        }
        stack.push((depth, v));
    }
    while !stack.is_empty() {
        close(&mut stack, &mut top);
    }
    top
}

/// The tree's links in order (each once): ← → go through them.
fn order(tree: &[Value], out: &mut Vec<(String, String)>) {
    for v in tree {
        if let Some(id) = v["id"].as_str()
            && !out.iter().any(|(i, _)| i == id)
        {
            out.push((id.to_string(), v["title"].as_str().unwrap_or("").to_string()));
        }
        order(v["children"].as_array().map_or(&[][..], |a| a), out);
    }
}

/// A post's book and its place in it: `{of, n, count, prev, next}`
/// (`n` none on the book's own page), each post `{id, title}`; a
/// sidebar's book `sidebar` too (its tree; `of` the outermost book; ← →
/// through what the tree has loaded).
pub async fn of(post: &Document, answered: &[Document]) -> Option<Value> {
    let id = post.get_object_id("_id").ok()?;
    let none = std::collections::HashSet::new();
    // The book: the post itself (a sidebar), else one whose sidebar links it.
    let book = if has_sidebar(post) { Some(post.clone()) } else { book_linking(id, &none).await };
    let Some(book) = book else {
        // Else a numbered contents of a post it answers.
        for b in answered {
            if items(b).await.contains(&Some(id)) {
                return numbered(id, b).await;
            }
        }
        return None;
    };
    // Out to the outermost: a book whose sidebar has this one.
    let mut root = book;
    let mut way = std::collections::HashSet::new();
    for _ in 0..DEEP {
        let rid = root.get_object_id("_id").ok()?;
        way.insert(rid);
        match book_linking(rid, &way).await {
            Some(p) => root = p,
            None => break,
        }
    }
    let root_id = root.get_object_id("_id").ok()?;
    let mut m = Making { seen: std::collections::HashSet::from([root_id]), way, count: 0 };
    let tree = tree(&root, &mut m, 0).await;
    let mut flat = Vec::new();
    order(&tree, &mut flat);
    let at = flat.iter().position(|(i, _)| *i == id.to_hex());
    let one = |k: Option<usize>| k.and_then(|k| flat.get(k)).map_or(Value::Null, |(i, t)| json!({ "id": i, "title": t }));
    Some(json!({
        "of": { "id": root_id.to_hex(), "title": root.get_str("title").unwrap_or("") },
        "n": at.map(|a| a + 1),
        "count": flat.len(),
        "prev": one(at.and_then(|a| a.checked_sub(1))),
        "next": one(at.map(|a| a + 1)),
        "sidebar": tree,
    }))
}

/// Where `id` is in a book's numbered contents: `{of, n, count, prev,
/// next}`, each post `{id, title}`.
async fn numbered(id: ObjectId, book: &Document) -> Option<Value> {
    let answered = std::slice::from_ref(book);
    let c = crate::db()?.collection::<Document>("post");
    for book in answered {
        let ids = items(book).await;
        let Some(at) = ids.iter().position(|i| *i == Some(id)) else { continue };
        let near = |k: Option<usize>| k.and_then(|k| ids.get(k).copied().flatten());
        let (prev, next) = (near(at.checked_sub(1)), near(Some(at + 1)));
        let want: Vec<ObjectId> = [prev, next].into_iter().flatten().collect();
        let docs: Vec<Document> = c.find(doc! { "_id": { "$in": &want } }).projection(doc! { "title": 1 }).await.ok()?.try_collect().await.ok()?;
        let one = |p: Option<ObjectId>| -> Value {
            let Some(p) = p else { return Value::Null };
            let title = docs.iter().find(|d| d.get_object_id("_id") == Ok(p)).and_then(|d| d.get_str("title").ok()).unwrap_or("");
            json!({ "id": p.to_hex(), "title": title })
        };
        let book_id = book.get_object_id("_id").ok()?;
        return Some(json!({
            "of": { "id": book_id.to_hex(), "title": book.get_str("title").unwrap_or("") },
            "n": at + 1,
            "count": ids.len(),
            "prev": one(prev),
            "next": one(next),
        }));
    }
    None
}

#[cfg(test)]
#[path = "series.test.rs"]
mod tests;
