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
    s.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

/// A line's heading: its level (1-3) and words.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|&c| c == '#').count();
    let rest = line[level..].strip_prefix(' ')?;
    ((1..=3).contains(&level) && !rest.trim().is_empty()).then_some((level, rest.trim()))
}

/// `body`'s section under the heading `anchor` (a slug) and the
/// heading's words, or None; the whole body for no anchor. Code blocks'
/// `#` lines aren't headings.
pub fn section(body: &str, anchor: &str) -> Option<(String, String)> {
    if anchor.is_empty() {
        return Some((body.trim().to_string(), String::new()));
    }
    let mut fenced = false;
    let mut start: Option<(usize, &str)> = None;
    let mut out = Vec::new();
    // Ids as the page gives them: a heading's slug, one met again `-2`, `-3` …
    let mut ids = std::collections::HashSet::new();
    let mut id = |words: &str| {
        let base = slug(words);
        let mut id = base.clone();
        let mut k = 2;
        while !ids.insert(id.clone()) {
            id = format!("{base}-{k}");
            k += 1;
        }
        id
    };
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let h = if fenced { None } else { heading(line) };
        match (start, h) {
            (None, Some((level, words))) if id(words) == anchor => start = Some((level, words)),
            (Some((level, _)), Some((l, _))) if l <= level => break,
            (Some(_), _) => out.push(line),
            _ => {}
        }
    }
    start.map(|(_, words)| (out.join("\n").trim().to_string(), words.to_string()))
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
