//! A series (a book): posts read in an order, the order a numbered list
//! of links in the post they answer (its contents): `1. [[Title]]` (or a
//! link to `/post/<id>`), one an item. A post there gets its place: the
//! contents' post, the one before and after it (`GET /api/posts/<id>`'s
//! `series`). Nothing to write but the contents.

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

/// A text's contents: its numbered list items' first link to a post, in order.
pub fn contents(text: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || !t[digits..].starts_with(['.', ')']) {
            continue;
        }
        let rest = &t[digits + 1..];
        let wiki = rest.find("[[").and_then(|a| rest[a + 2..].find("]]").map(|b| (a, &rest[a + 2..a + 2 + b])));
        let post = rest.find("/post/").and_then(|a| {
            let hex: String = rest[a + 6..].chars().take(24).collect();
            ObjectId::parse_str(&hex).ok().map(|id| (a, id))
        });
        let title = wiki.map(|(a, body)| (a, body.split(['|', '#']).next().unwrap_or("").trim().to_string())).filter(|(_, t)| !t.is_empty());
        match (title, post) {
            (Some((a, t)), Some((b, id))) => out.push(if a < b { Item::Title(t) } else { Item::Id(id) }),
            (Some((_, t)), None) => out.push(Item::Title(t)),
            (None, Some((_, id))) => out.push(Item::Id(id)),
            (None, None) => {}
        }
    }
    out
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
    let any: Vec<Document> = asked.iter().map(|t| doc! { "title": { "$regex": format!("^{}$", esc(t)), "$options": "i" } }).collect();
    let found: Vec<Document> = db.collection::<Document>("post").find(doc! { "$or": any }).projection(doc! { "title": 1, "author": 1 }).sort(doc! { "_id": 1 }).await?.try_collect().await?;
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
    let items = contents(book.get_str("text").unwrap_or(""));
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

/// Where `id` is in the contents of a post it answers (`answered`, the
/// first that has it): `{of, n, count, prev, next}`, each post `{id, title}`.
pub async fn of(id: ObjectId, answered: &[Document]) -> Option<Value> {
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
