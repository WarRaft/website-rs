//! A part of one post shown in another: `<include>Title#Heading</include>`
//! on a line of its own (md.mjs). The post found by its title as a wiki
//! link is (series.rs `by_titles`: any case, the including post's
//! author's first); the part its heading's section: from under the
//! heading (its words as md.mjs's `slug` reads them) to the next heading
//! as high or higher; no heading, its whole text (its elements left out).
//! Read when shown: the source changed, every place shows it changed.

use crate::http::{Reply, Req};
use mongodb::bson::{Document, doc};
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

/// `body`'s section under the heading `anchor` (a slug), or None; the
/// whole body for no anchor. Code blocks' `#` lines aren't headings.
pub fn section(body: &str, anchor: &str) -> Option<String> {
    if anchor.is_empty() {
        return Some(body.trim().to_string());
    }
    let mut fenced = false;
    let mut start: Option<(usize, usize)> = None;
    let mut out = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let h = if fenced { None } else { heading(line) };
        match (start, h) {
            (None, Some((level, words))) if slug(words) == anchor => start = Some((level, 0)),
            (Some((level, _)), Some((l, _))) if l <= level => break,
            (Some(_), _) => out.push(line),
            _ => {}
        }
    }
    start.map(|_| out.join("\n").trim().to_string())
}

/// GET /api/include?t=<title>&h=<heading's slug>&by=<the including post's author>:
/// `{id, title, text}`, the part (404: no such post or heading).
pub async fn get(req: &Req) -> Reply {
    let title = req.query("t").unwrap_or_default();
    if title.trim().is_empty() {
        return Reply::error(400, "t: a post's title");
    }
    let Ok(found) = crate::series::by_titles(&[title.trim().to_string()], &req.query("by").unwrap_or_default()).await else { return Reply::error(500, "the database") };
    let Some(id) = found.get(&title.trim().to_lowercase()) else { return Reply::error(404, "no post has this title") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": id }).await else { return Reply::error(404, "no post has this title") };
    let text = p.get_str("text").unwrap_or("");
    let body = crate::meta::parse(text).map(|m| m.body).unwrap_or_else(|_| text.to_string());
    match section(&body, &req.query("h").unwrap_or_default()) {
        Some(part) => Reply::json(200, json!({ "id": id.to_hex(), "title": p.get_str("title").unwrap_or(""), "text": part }).to_string()),
        None => Reply::error(404, "no such heading in it"),
    }
}

#[cfg(test)]
#[path = "include.test.rs"]
mod tests;
