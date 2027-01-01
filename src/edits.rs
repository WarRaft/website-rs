//! Edits proposed: anyone's new text for a post, whole, kept for good and
//! shown to everyone as what it changes (a diff). Proposed by an answer
//! whose text is `<edit><post's id> <its rev></edit>` and the post's text
//! as it should be (Propose an edit under a post puts it in a form); and
//! by a post describing a declaration already described (declarations.rs): it
//! becomes an edit of that declaration's post, not a post of its own.
//!
//! The answer made for it is `<reply>` to the post alone (its text is in
//! the proposal: the post's title and tags in it aren't the answer's).
//! It's a proposal (proposals.rs, `what: edit`), accepted whole or
//! rejected as the others are; and, as a new version isn't all good,
//! the post's writers (or the right `edits`) may take its changes in
//! pieces (merge.rs: into the post, or into a text being written of it,
//! so pieces of several are put together) and save the text as their
//! edit, which says what it took (`took`); all taken, it's accepted.
//! What it can't change: what the post answers, its authors (proposed
//! apart: `<author add>`, `<author rm>`), its files (the author's; taken
//! away, yes).

use crate::http::Reply;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use serde_json::json;

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// `<edit>`'s `<id> <rev>`.
pub fn target(s: &str) -> Option<(ObjectId, i64)> {
    let mut w = s.split_whitespace();
    let id = ObjectId::parse_str(w.next()?).ok()?;
    let rev = w.next()?.parse().ok()?;
    w.next().is_none().then_some((id, rev))
}

/// `text` without its `<edit>`.
pub fn proposed(text: &str) -> String {
    let mut out = text.to_string();
    for e in crate::meta::spans(text).iter().rev().filter(|e| e.name == "edit") {
        out = crate::meta::without(&out, e);
    }
    out.trim().to_string()
}

fn ids(p: &Document, key: &str) -> Vec<String> {
    let mut v: Vec<String> = p.get_array(key).map(|a| a.iter().filter_map(|b| b.as_str().map(String::from).or_else(|| b.as_object_id().map(|o| o.to_hex()))).collect()).unwrap_or_default();
    v.sort();
    v
}

/// What `text` may be as `post`'s: read, answering what it answers, no
/// file of its own, its declaration one no other post describes.
async fn check(post: &Document, text: &str) -> Result<(), Reply> {
    let m = crate::meta::parse(text).map_err(|e| Reply::error(400, &e))?;
    let mut answers: Vec<String> = m.reply.clone();
    answers.sort();
    answers.dedup();
    if answers != ids(post, "answers") {
        return Err(Reply::error(400, "an edit keeps what the post answers (its <reply>)"));
    }
    let had: Vec<String> = ids(post, "files").into_iter().chain(["preview", "minimap"].iter().filter_map(|k| post.get_str(k).ok().map(String::from))).collect();
    if let Some(f) = m.files.iter().chain(&m.preview).chain(&m.minimap).find(|f| !had.contains(f)) {
        return Err(Reply::error(400, &format!("{f}: an edit adds no file (its author adds them)")));
    }
    let key = crate::authors::key;
    let mut now: Vec<String> = post.get_array("credit_keys").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default();
    let mut new: Vec<String> = m.authors.iter().map(|a| key(a)).collect();
    now.sort();
    new.sort();
    if now != new {
        return Err(Reply::error(400, "an edit keeps the authors: propose them in an answer (<author add>, <author rm>)"));
    }
    if let Some((name, _)) = crate::declarations::of(&m).map_err(|e| Reply::error(400, &e))?
        && let Some(o) = crate::declarations::owner(&name).await
        && o.get_object_id("_id").ok() != post.get_object_id("_id").ok()
    {
        return Err(Reply::error(409, &format!("{name} is described by the post {}", o.get_object_id("_id").map(|i| i.to_hex()).unwrap_or_default())));
    }
    Ok(())
}

/// `text` proposed as the post `target`'s, from its version `base`, by
/// `user`: an answer made for it, the proposal kept (201 `{id, edit:
/// <post>}`, the answer's id).
pub async fn propose(user: &crate::roles::User, target: ObjectId, base: i64, text: &str) -> Reply {
    let Some(c) = posts() else { return Reply::error(503, "no database") };
    let Ok(Some(post)) = c.find_one(doc! { "_id": target }).await else { return Reply::error(404, "the post isn't there") };
    let now = crate::posts::rev_of(&post);
    // (Its files aren't a proposal's: written in by who doesn't know.)
    let text = &crate::meta::files_out(text);
    let was = post.get_str("text").unwrap_or("");
    if base != now {
        return Reply::json(409, json!({ "error": "the post changed since: propose the edit on its text now", "text": was, "rev": now }).to_string());
    }
    if text.trim() == was.trim() {
        return Reply::error(400, "the edit changes nothing");
    }
    if let Err(r) = check(&post, text).await {
        return r;
    }
    let answer = doc! { "text": format!("<reply>{}</reply>", target.to_hex()), "tags": Bson::Array(Vec::new()), "answers": [target], "files": Bson::Array(Vec::new()), "lang": Bson::Null, "author": &user.id };
    let Ok(r) = c.insert_one(answer).await else { return Reply::error(500, "the database") };
    let Some(id) = r.inserted_id.as_object_id() else { return Reply::error(500, "the database") };
    crate::history::wrote(id, None, &format!("<reply>{}</reply>", target.to_hex()), &user.id, crate::history::How::Post).await;
    crate::notify::post_made(id, &user.id, "", &[target]).await;
    let d = doc! { "post": target, "from": id, "by": &user.id, "what": "edit", "op": "set", "value": "", "base": base, "was": was, "text": text, "state": "open" };
    if let Some(p) = crate::db().map(|d| d.collection::<Document>("proposal")) {
        let _ = p.insert_one(d).await;
    }
    Reply::json(201, json!({ "id": id.to_hex(), "edit": target.to_hex() }).to_string())
}

/// A post's new text, if it's an edit: `<edit>` in it, or a declaration
/// another post describes (that post's edit, from its version now). The
/// post, its version, the text proposed.
pub async fn wanted(text: &str, m: &crate::meta::Meta) -> Result<Option<(ObjectId, i64, String)>, Reply> {
    if let Some(e) = &m.edit {
        let Some((id, rev)) = target(e) else { return Err(Reply::error(400, "<edit>: the post's id and its version (rev): <edit>6b12… 3</edit>")) };
        return Ok(Some((id, rev, proposed(text))));
    }
    let Some((name, _)) = crate::declarations::of(m).map_err(|e| Reply::error(400, &e))? else { return Ok(None) };
    let Some(owner) = crate::declarations::owner(&name).await else { return Ok(None) };
    let Ok(id) = owner.get_object_id("_id") else { return Ok(None) };
    Ok(Some((id, crate::posts::rev_of(&owner), text.trim().to_string())))
}

#[cfg(test)]
#[path = "edits.test.rs"]
mod tests;
