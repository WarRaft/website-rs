//! A part of one post shown in another: `<include>` and the part's
//! address in it (`https://warraft.org/post/<id>#heading`, as the address
//! bar has it: a post's page puts the heading read in it while it's
//! scrolled), on a line of its own (md.mjs). An id never changes (a title
//! may, and two posts may share one). The part: the heading's section,
//! from under it (its words as md.mjs's `slug` reads them) to the next
//! heading as high or higher; no heading, the post's whole text (its
//! elements left out). Read when shown: the source changed, every place
//! shows it changed.

use crate::http::{Reply, Req};
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde_json::json;

/// A heading's words as an anchor: lower case, joined by `-` (md.mjs's `slug`).
pub fn slug(s: &str) -> String {
    md::slug(s)
}

/// `body`'s section under the heading `anchor` (its id, as the page
/// gives it: md-rs's) and the heading's words, or None; the whole body
/// for no anchor. Only the document's own headings (not quoted, not in
/// code): from after its line to the next of its level or higher.
pub fn section(body: &str, anchor: &str) -> Option<(String, String)> {
    if anchor.is_empty() {
        return Some((body.trim().to_string(), String::new()));
    }
    let doc = md::Doc::new(body);
    let hs: Vec<_> = doc.headings().into_iter().filter(|h| h.top).collect();
    let i = hs.iter().position(|h| h.id == anchor)?;
    let h = &hs[i];
    let end = hs[i + 1..].iter().find(|n| n.level <= h.level).map_or(body.len(), |n| doc.byte(n.from));
    let start = doc.byte(h.to).min(end);
    Some((body[start..end].trim().to_string(), h.words.trim().to_string()))
}

/// GET /api/include?id=<post>&h=<heading's slug>: `{id, title, heading,
/// text}`, the part (404: no such post or heading).
pub async fn get(req: &Req) -> Reply {
    let Some(id) = req.query("id").and_then(|i| ObjectId::parse_str(&i).ok()) else { return Reply::error(400, "id: a post's") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    let text = p.get_str("text").unwrap_or("");
    let body = crate::meta::parse(text).map(|m| m.body).unwrap_or_else(|_| text.to_string());
    match section(&body, &req.query("h").unwrap_or_default()) {
        Some((part, heading)) => Reply::json(200, json!({ "id": id.to_hex(), "title": p.get_str("title").unwrap_or(""), "heading": heading, "text": part }).to_string()),
        None => Reply::error(404, "no such heading in it"),
    }
}

#[cfg(test)]
#[path = "include.test.rs"]
mod tests;
