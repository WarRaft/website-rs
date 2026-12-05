//! A series (a book): posts read in an order, the order a numbered list
//! of links in the post they answer (its contents): `1. [[Title]]` (or a
//! link to `/post/<id>`), one an item (a list as the page draws it, md-rs's). A post there gets its place: the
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
            let mut first = None;
            item.each(&mut |n, _| {
                if first.is_some() {
                    return;
                }
                first = match &n.kind {
                    md::Kind::Wiki { title, .. } if !title.trim().is_empty() => Some(Item::Title(title.trim().to_string())),
                    md::Kind::Link { href } | md::Kind::Url { href } => href.find("/post/").and_then(|a| ObjectId::parse_str(href[a + 6..].chars().take(24).collect::<String>()).ok()).map(Item::Id),
                    _ => None,
                };
            });
            out.extend(first);
        }
    });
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
