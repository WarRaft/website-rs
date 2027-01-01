//! Posts' history: every version of a post's text kept whole
//! (`post_rev`: the post, its `rev`, the text, who wrote it, when, how:
//! `post` made, `edit`, an accepted `proposal`, a `revert` to the
//! version `of`, `start` a version written before the history was kept;
//! lines `added` and `removed` beside). Whole texts, not diffs: any
//! version read at once; the diffs made when shown (Myers, `similar`:
//! by lines, a changed line's words marked).
//!
//! The history is anyone's, as the post is. Undone by a new version with
//! an old text (`revert`): nothing in it is ever rewritten.
//!
//! A deleted post (`post_gone`: the post as it was, who deleted it, when)
//! is kept [`KEPT_DAYS`] with its history; its author or whoever deletes
//! posts restores it till then (its notifications are not back). Then
//! [`sweep`] (hourly, not exactly at the day) takes it and every tail of
//! it away: its history, the proposals to it, the open ones from it, the
//! books' links to it. No TTL: Mongo's would take the post and leave the
//! tails.

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::Collection;
use mongodb::bson::{DateTime, Document, doc, oid::ObjectId};
use serde_json::{Value, json};
use similar::{ChangeTag, DiffTag, TextDiff};
use std::time::Duration;

pub const KEPT_DAYS: u64 = 30;
/// Unchanged lines shown around a change.
const CONTEXT: usize = 3;
const DELETED_MAX: i64 = 100;

fn revs() -> Option<Collection<Document>> {
    Some(crate::db()?.collection("post_rev"))
}

fn gone() -> Option<Collection<Document>> {
    Some(crate::db()?.collection("post_gone"))
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let revs = db.collection::<Document>("post_rev");
    revs.create_index(mongodb::IndexModel::builder().keys(doc! { "post": 1, "rev": 1 }).options(mongodb::options::IndexOptions::builder().unique(true).build()).build()).await?;
    let g = db.collection::<Document>("post_gone");
    // The TTL indexes of before (`gone` of the versions, `at` of the
    // deleted): [`sweep`] does it now, with the tails.
    let _ = revs.drop_index("gone_1").await;
    let _ = g.drop_index("at_1").await;
    revs.create_index(mongodb::IndexModel::builder().keys(doc! { "gone": 1 }).build()).await?;
    g.create_index(mongodb::IndexModel::builder().keys(doc! { "at": 1 }).build()).await?;
    g.create_index(mongodb::IndexModel::builder().keys(doc! { "post.author": 1 }).build()).await?;
    Ok(())
}

/// A text's lines diffed: the last line's with its newline whatever it
/// had (else a line added after it changes it).
fn lines<'a>(old: &'a str, new: &'a str) -> (std::borrow::Cow<'a, str>, std::borrow::Cow<'a, str>) {
    let ended = |s: &'a str| if s.is_empty() || s.ends_with('\n') { s.into() } else { format!("{s}\n").into() };
    (ended(old), ended(new))
}

/// Lines added and removed from `old` to `new`.
pub fn counts(old: &str, new: &str) -> (i64, i64) {
    let (old, new) = lines(old, new);
    let d = TextDiff::configure().timeout(Duration::from_secs(1)).diff_lines(old.as_ref(), new.as_ref());
    d.iter_all_changes().fold((0, 0), |(a, r), c| match c.tag() {
        ChangeTag::Insert => (a + 1, r),
        ChangeTag::Delete => (a, r + 1),
        ChangeTag::Equal => (a, r),
    })
}

/// `old` to `new` as hunks: each where it starts (lines from 1) and its
/// lines: `t` " ", "+" or "-", `o`/`n` its numbers, `c` a changed line's
/// change (in order, as merge.rs `changes` numbers them), `parts` its pieces,
/// `[changed, text]` (a changed line's words, against the line it
/// replaces: the first removed with the first added …).
pub fn diff(old: &str, new: &str) -> Value {
    let (old, new) = lines(old, new);
    let d = TextDiff::configure().timeout(Duration::from_secs(1)).diff_lines(old.as_ref(), new.as_ref());
    let text = |l: Option<&str>| l.unwrap_or("").trim_end_matches(['\n', '\r']).to_string();
    let mut change = 0usize;
    let line = |t: &str, o: Option<usize>, n: Option<usize>, parts: Vec<(bool, String)>, c: Option<usize>| {
        let parts: Vec<Value> = parts.into_iter().filter(|(_, s)| !s.is_empty()).map(|(c, s)| json!([c, s])).collect();
        json!({ "t": t, "o": o.map(|i| i + 1), "n": n.map(|i| i + 1), "c": c, "parts": parts })
    };
    let hunks: Vec<Value> = d
        .grouped_ops(CONTEXT)
        .iter()
        .map(|group| {
            let mut lines = Vec::new();
            for op in group {
                let (tag, o, n) = op.as_tag_tuple();
                let c = (tag != DiffTag::Equal).then(|| {
                    change += 1;
                    change - 1
                });
                match tag {
                    DiffTag::Equal => lines.extend(o.zip(n).map(|(i, j)| line(" ", Some(i), Some(j), vec![(false, text(d.old_slice(i)))], None))),
                    DiffTag::Delete => lines.extend(o.map(|i| line("-", Some(i), None, vec![(false, text(d.old_slice(i)))], c))),
                    DiffTag::Insert => lines.extend(n.map(|j| line("+", None, Some(j), vec![(false, text(d.new_slice(j)))], c))),
                    DiffTag::Replace => {
                        let (o, n): (Vec<usize>, Vec<usize>) = (o.collect(), n.collect());
                        let mut removed = Vec::new();
                        let mut added = Vec::new();
                        for k in 0..o.len().max(n.len()) {
                            let (a, b) = (o.get(k).map(|&i| text(d.old_slice(i))), n.get(k).map(|&j| text(d.new_slice(j))));
                            let (pa, pb) = match (&a, &b) {
                                (Some(a), Some(b)) => words(a, b),
                                _ => (vec![(false, a.clone().unwrap_or_default())], vec![(false, b.clone().unwrap_or_default())]),
                            };
                            if let Some(&i) = o.get(k) {
                                removed.push(line("-", Some(i), None, pa, c));
                            }
                            if let Some(&j) = n.get(k) {
                                added.push(line("+", None, Some(j), pb, c));
                            }
                        }
                        lines.extend(removed);
                        lines.extend(added);
                    }
                }
            }
            json!({ "old": group[0].old_range().start + 1, "new": group[0].new_range().start + 1, "lines": lines })
        })
        .collect();
    Value::Array(hunks)
}

/// A line's pieces: a word (letters, digits, `_`), spaces, or one other
/// character.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut kind) = (0, 0);
    for (i, c) in s.char_indices() {
        let k = if c.is_alphanumeric() || c == '_' { 1 } else if c.is_whitespace() { 2 } else { 3 };
        if (k != kind || k == 3) && i > start {
            out.push(&s[start..i]);
            start = i;
        }
        kind = k;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Two lines, the words of each that changed marked; none marked if
/// they've too little in common (the line changed, not its words).
fn words(old: &str, new: &str) -> (Vec<(bool, String)>, Vec<(bool, String)>) {
    let (a, b) = (tokens(old), tokens(new));
    let (mut o, mut n): (Vec<(bool, String)>, Vec<(bool, String)>) = (Vec::new(), Vec::new());
    let push = |to: &mut Vec<(bool, String)>, changed: bool, s: &str| match to.last_mut() {
        Some((c, t)) if *c == changed => t.push_str(s),
        _ => to.push((changed, s.to_string())),
    };
    let mut same = 0;
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, &a, &b) {
        let (tag, ra, rb) = op.as_tag_tuple();
        match tag {
            DiffTag::Equal => {
                for t in &a[ra] {
                    push(&mut o, false, t);
                    push(&mut n, false, t);
                    same += t.chars().filter(|c| !c.is_whitespace()).count();
                }
            }
            _ => {
                a[ra].iter().for_each(|t| push(&mut o, true, t));
                b[rb].iter().for_each(|t| push(&mut n, true, t));
            }
        }
    }
    let longest = old.chars().filter(|c| !c.is_whitespace()).count().max(new.chars().filter(|c| !c.is_whitespace()).count());
    if same * 10 < longest * 3 {
        return (vec![(false, old.to_string())], vec![(false, new.to_string())]);
    }
    (o, n)
}

/// The hunks as a unified diff's text (an assistant reads it).
pub fn unified(hunks: &Value) -> String {
    let mut out = String::new();
    for h in hunks.as_array().into_iter().flatten() {
        out.push_str(&format!("@@ -{} +{} @@\n", h["old"], h["new"]));
        for l in h["lines"].as_array().into_iter().flatten() {
            out.push_str(l["t"].as_str().unwrap_or(" "));
            for p in l["parts"].as_array().into_iter().flatten() {
                out.push_str(p[1].as_str().unwrap_or(""));
            }
            out.push('\n');
        }
    }
    out
}

fn rev_of(p: &Document) -> i64 {
    p.get_i64("rev").or_else(|_| p.get_i32("rev").map(i64::from)).unwrap_or(0)
}

/// The version a post is, recorded if it isn't (a post from before the
/// history: its first version its author's, when made; a later one
/// `start`, who and what changed unknown).
async fn keep(c: &Collection<Document>, id: ObjectId, p: &Document) {
    let rev = rev_of(p);
    let text = p.get_str("text").unwrap_or("");
    let at = p.get_datetime("edited").copied().unwrap_or_else(|_| DateTime::from_millis(id.timestamp().timestamp_millis()));
    let (how, (added, removed)) = if rev == 0 { ("post", counts("", text)) } else { ("start", (0, 0)) };
    let new = doc! { "text": text, "files": crate::posts::files_of(p), "by": p.get_str("author").unwrap_or(""), "at": at, "how": how, "added": added, "removed": removed };
    // Two at once: the second finds it (the unique index).
    let _ = c.update_one(doc! { "post": id, "rev": rev }, doc! { "$setOnInsert": new }).upsert(true).await;
}

/// How a version came: `post`, `edit`, `proposal` (accepted), `revert`
/// to the version given, or `site`: the site's own (an element the site
/// came to need put in, as `<map></map>` in a map's post of before it).
#[derive(Clone, Copy)]
pub enum How {
    Post,
    Edit,
    Proposal,
    Revert(i64),
    Site,
}

/// A version written by `by`: the post `was` (none: just made) recorded
/// first if it isn't, then the new one, `text`.
pub async fn wrote(id: ObjectId, was: Option<&Document>, text: &str, by: &str, how: How) {
    // Its text changed: the search brought in step.
    crate::search::dirty();
    let Some(c) = revs() else { return };
    let (rev, old) = match was {
        Some(w) => {
            keep(&c, id, w).await;
            (rev_of(w) + 1, w.get_str("text").unwrap_or(""))
        }
        None => (0, ""),
    };
    let (added, removed) = counts(old, text);
    let name = match how {
        How::Post => "post",
        How::Edit => "edit",
        How::Proposal => "proposal",
        How::Revert(_) => "revert",
        How::Site => "site",
    };
    let mut d = doc! { "post": id, "rev": rev, "text": text, "by": by, "at": DateTime::now(), "how": name, "added": added, "removed": removed };
    // Its authors come and gone (each a row of the history of its own).
    let authors = |t: &str| crate::meta::parse(t).map(|m| m.authors).unwrap_or_default();
    let (before, after) = (authors(old), authors(text));
    let missing = |a: &[String], b: &[String]| -> Vec<String> { a.iter().filter(|n| !b.iter().any(|x| crate::authors::key(x) == crate::authors::key(n))).cloned().collect() };
    let (came, went) = (missing(&after, &before), missing(&before, &after));
    if !came.is_empty() {
        d.insert("authors_added", came);
    }
    if !went.is_empty() {
        d.insert("authors_removed", went);
    }
    if let How::Revert(of) = how {
        d.insert("of", of);
    }
    // Its files then, how many came and went.
    let now = match crate::db() {
        Some(db) => db.collection::<Document>("post").find_one(doc! { "_id": id }).projection(doc! { "files": 1 }).await.ok().flatten(),
        None => None,
    };
    if let Some(now) = now.map(|p| crate::posts::files_of(&p)) {
        let had = was.map(crate::posts::files_of).unwrap_or_default();
        if was.is_some() && !matches!(how, How::Site) {
            for (k, n) in [("files_added", now.iter().filter(|f| !had.contains(f)).count()), ("files_removed", had.iter().filter(|f| !now.contains(f)).count())] {
                if n > 0 {
                    d.insert(k, n as i64);
                }
            }
        }
        d.insert("files", now);
    }
    if let Err(e) = c.insert_one(d).await {
        eprintln!("[history] {id} v{rev}: {e}");
    }
}

/// The files the post had at `rev` (none kept: a version from before
/// they were, its text says them).
pub async fn files_of(post: ObjectId, rev: i64) -> Option<Vec<String>> {
    let d = revs()?.find_one(doc! { "post": post, "rev": rev }).await.ok()??;
    d.contains_key("files").then(|| crate::posts::files_of(&d))
}

/// A version's pieces of edits proposed (posts.rs `took`): each its
/// proposal and who proposed it.
pub async fn took(post: ObjectId, rev: i64, list: Vec<Document>) {
    if let Some(c) = revs() {
        let _ = c.update_one(doc! { "post": post, "rev": rev }, doc! { "$set": { "took": list } }).await;
    }
}

/// A post about to be deleted by `by`: kept (with its history) [`KEPT_DAYS`].
pub async fn deleting(p: &Document, by: &str) -> Result<(), Reply> {
    let (Some(r), Some(g), Ok(id)) = (revs(), gone(), p.get_object_id("_id")) else { return Err(Reply::error(503, "no database")) };
    keep(&r, id, p).await;
    let now = DateTime::now();
    g.replace_one(doc! { "_id": id }, doc! { "_id": id, "post": p, "by": by, "at": now }).upsert(true).await.map_err(|_| Reply::error(500, "the database"))?;
    let _ = r.update_many(doc! { "post": id }, doc! { "$set": { "gone": now } }).await;
    Ok(())
}

/// Users' names and avatars by id.
async fn users(ids: Vec<&str>) -> std::collections::HashMap<String, Value> {
    let mut out = std::collections::HashMap::new();
    if let Some(db) = crate::db()
        && let Ok(mut cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": ids } }).await
    {
        while let Ok(Some(u)) = cur.try_next().await {
            if let Ok(id) = u.get_str("_id") {
                out.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    out
}

fn who(users: &std::collections::HashMap<String, Value>, id: &str) -> Value {
    users.get(id).cloned().unwrap_or(json!({ "id": id, "name": "?" }))
}

/// Whoever may restore a deleted post (and see its history): its author,
/// or the right to delete posts.
fn may(user: Option<&crate::roles::User>, p: &Document) -> bool {
    user.is_some_and(|u| p.get_str("author") == Ok(u.id.as_str()) || u.can(crate::roles::Right::DeletePosts))
}

/// The post (`deleted`: when, if it is), or why not.
async fn post_of(req: &Req, id: &str) -> Result<(ObjectId, Document, Option<DateTime>), Reply> {
    let none = || Reply::error(404, "no such post");
    let (Some(db), Some(id)) = (crate::db(), ObjectId::parse_str(id).ok()) else { return Err(none()) };
    if let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": id }).await {
        return Ok((id, p, None));
    }
    let Some(g) = gone() else { return Err(none()) };
    let Ok(Some(d)) = g.find_one(doc! { "_id": id }).await else { return Err(none()) };
    let p = d.get_document("post").cloned().unwrap_or_default();
    if !may(crate::roles::user(req).await.as_ref(), &p) {
        return Err(none());
    }
    Ok((id, p, d.get_datetime("at").ok().copied()))
}

/// The post as its history's page shows it.
fn post_json(id: ObjectId, p: &Document, deleted: Option<DateTime>, users: &std::collections::HashMap<String, Value>) -> Value {
    let day = 86_400_000;
    json!({
        "id": id.to_hex(),
        "title": p.get_str("title").ok(),
        "rev": rev_of(p),
        "author": who(users, p.get_str("author").unwrap_or("")),
        "deleted": deleted.map(|d| d.timestamp_millis()),
        "kept_until": deleted.map(|d| d.timestamp_millis() + KEPT_DAYS as i64 * day),
    })
}

fn rev_json(r: &Document, users: &std::collections::HashMap<String, Value>) -> Value {
    json!({
        "rev": rev_of(r),
        "by": who(users, r.get_str("by").unwrap_or("")),
        "at": r.get_datetime("at").map(|d| d.timestamp_millis()).ok(),
        "how": r.get_str("how").unwrap_or("edit"),
        "of": r.get_i64("of").ok(),
        "added": r.get_i64("added").unwrap_or(0),
        "removed": r.get_i64("removed").unwrap_or(0),
        // Edits proposed it took pieces of: whose.
        "took": r.get_array("took").ok().map(|t| t.iter().filter_map(|d| d.as_document()?.get_str("by").ok()).map(|b| who(users, b)).collect::<Vec<_>>()),
        // Its authors come, gone.
        "authors_added": r.get_array("authors_added").ok(),
        "authors_removed": r.get_array("authors_removed").ok(),
        // How many files came, went.
        "files_added": r.get_i64("files_added").unwrap_or(0),
        "files_removed": r.get_i64("files_removed").unwrap_or(0),
    })
}

/// The post's versions recorded, and the one it is (recorded or not).
async fn versions(id: ObjectId, p: &Document, text: bool) -> Result<Vec<Document>, Reply> {
    let Some(c) = revs() else { return Err(Reply::error(503, "no database")) };
    let find = c.find(doc! { "post": id }).sort(doc! { "rev": -1 });
    let find = if text { find } else { find.projection(doc! { "text": 0 }) };
    let mut list: Vec<Document> = match find.await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Err(Reply::error(500, "the database")),
    };
    let rev = rev_of(p);
    if list.first().map(rev_of) != Some(rev) {
        let at = p.get_datetime("edited").copied().unwrap_or_else(|_| DateTime::from_millis(id.timestamp().timestamp_millis()));
        let text = p.get_str("text").unwrap_or("");
        let (how, (added, removed)) = if rev == 0 { ("post", counts("", text)) } else { ("start", (0, 0)) };
        list.insert(0, doc! { "rev": rev, "text": text, "by": p.get_str("author").unwrap_or(""), "at": at, "how": how, "added": added, "removed": removed });
    }
    Ok(list)
}

/// GET /api/posts/<id>/history: the post and its versions, newest first.
pub async fn list(req: &Req, id: &str) -> Reply {
    let (id, p, deleted) = match post_of(req, id).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    let list = match versions(id, &p, false).await {
        Ok(l) => l,
        Err(r) => return r,
    };
    let mut ids: Vec<&str> = list.iter().filter_map(|r| r.get_str("by").ok()).collect();
    ids.extend(list.iter().flat_map(|r| r.get_array("took").map(|t| t.iter().filter_map(|d| d.as_document()?.get_str("by").ok()).collect::<Vec<_>>()).unwrap_or_default()));
    ids.push(p.get_str("author").unwrap_or(""));
    let users = users(ids).await;
    let revs: Vec<Value> = list.iter().map(|r| rev_json(r, &users)).collect();
    Reply::json(200, json!({ "post": post_json(id, &p, deleted, &users), "revs": revs }).to_string())
}

/// GET /api/posts/<id>/rev/<n>: a version's text and what it changed of
/// the one before (none recorded before a `start`: `diff` null).
pub async fn one(req: &Req, id: &str, n: &str) -> Reply {
    let Ok(n) = n.parse::<i64>() else { return Reply::error(404, "no such version") };
    let (id, p, _) = match post_of(req, id).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    let list = match versions(id, &p, true).await {
        Ok(l) => l,
        Err(r) => return r,
    };
    let Some(at) = list.iter().position(|r| rev_of(r) == n) else { return Reply::error(404, "no such version") };
    let r = &list[at];
    let text = r.get_str("text").unwrap_or("");
    let diff = match list.get(at + 1) {
        Some(before) => diff(before.get_str("text").unwrap_or(""), text),
        None if r.get_str("how") == Ok("start") => Value::Null,
        None => diff("", text),
    };
    let users = users(vec![r.get_str("by").unwrap_or("")]).await;
    let mut v = rev_json(r, &users);
    v["text"] = json!(text);
    v["before"] = json!(list.get(at + 1).map(rev_of));
    v["diff"] = diff;
    Reply::json(200, v.to_string())
}

/// POST /api/posts/<id>/restore: a deleted post back, as it was.
pub async fn restore(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let (Some(db), Some(g), Some(r), Some(id)) = (crate::db(), gone(), revs(), ObjectId::parse_str(id).ok()) else { return Reply::error(404, "no such post") };
    let Ok(Some(d)) = g.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no deleted post") };
    let p = d.get_document("post").cloned().unwrap_or_default();
    if !may(Some(&user), &p) {
        return Reply::error(403, "its author restores it, or whoever deletes posts");
    }
    // Taken from the sweep first (one write: it or the sweep), so no tail
    // goes while it's put back. A restore cut short is done again.
    let claimed = g.update_one(doc! { "_id": id, "sweeping": { "$exists": false } }, doc! { "$set": { "restoring": DateTime::now() } }).await;
    if !matches!(claimed, Ok(ref u) if u.matched_count == 1) {
        return Reply::error(410, "gone for good");
    }
    match db.collection::<Document>("post").insert_one(&p).await {
        Ok(_) => crate::search::dirty(),
        Err(e) if matches!(*e.kind, mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(ref w)) if w.code == 11000) => {}
        Err(_) => return Reply::error(500, "the database"),
    }
    let _ = r.update_many(doc! { "post": id }, doc! { "$unset": { "gone": "" } }).await;
    crate::moved::back(id).await;
    crate::series::sync(id).await;
    crate::series::linking(id).await;
    crate::looks::sync(id).await;
    let _ = g.delete_one(doc! { "_id": id }).await;
    let answers: Vec<ObjectId> = p.get_array("answers").map(|a| a.iter().filter_map(mongodb::bson::Bson::as_object_id).collect()).unwrap_or_default();
    crate::maps::touched(id, &answers).await;
    crate::declarations::sync(id).await;
    println!("[post] {} restored {id}", user.id);
    Reply::json(200, json!({ "id": id.to_hex() }).to_string())
}

/// GET /api/deleted-posts: the user's deleted posts and those they
/// deleted, newest first, each with when it goes for good.
pub async fn deleted(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(g) = gone() else { return Reply::error(503, "no database") };
    let list: Vec<Document> = match g.find(doc! { "$or": [{ "post.author": &user.id }, { "by": &user.id }] }).sort(doc! { "at": -1 }).limit(DELETED_MAX).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut ids: Vec<&str> = list.iter().filter_map(|d| d.get_str("by").ok()).collect();
    ids.extend(list.iter().filter_map(|d| d.get_document("post").ok()?.get_str("author").ok()));
    let users = users(ids).await;
    let out: Vec<Value> = list
        .iter()
        .filter_map(|d| {
            let p = d.get_document("post").ok()?;
            let mut v = post_json(d.get_object_id("_id").ok()?, p, d.get_datetime("at").ok().copied(), &users);
            let text = p.get_str("text").unwrap_or("");
            let body = crate::meta::parse(text).map(|m| m.body).unwrap_or_else(|_| text.to_string());
            v["start"] = json!(body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect::<String>());
            v["deleted_by"] = who(&users, d.get_str("by").unwrap_or(""));
            Some(v)
        })
        .collect();
    Reply::json(200, Value::Array(out).to_string())
}

/// Hourly: every post deleted [`KEPT_DAYS`] ago gone for good with its
/// tails, a post at a time. Each claimed first (`sweeping`, one write: a
/// restore can't take it then), the tails taken, the post's record last:
/// cut short, the next hour does the rest (each step again the same).
pub async fn sweep() {
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let (Some(db), Some(g), Some(r)) = (crate::db(), gone(), revs()) else { continue };
        let now = DateTime::now().timestamp_millis();
        let before = DateTime::from_millis(now - KEPT_DAYS as i64 * 86400 * 1000);
        // A restore begun an hour ago and never done: given up.
        let _ = g.update_many(doc! { "restoring": { "$lt": DateTime::from_millis(now - 3600 * 1000) } }, doc! { "$unset": { "restoring": "" } }).await;
        let _ = g.update_many(doc! { "at": { "$lt": before }, "restoring": { "$exists": false } }, doc! { "$set": { "sweeping": true } }).await;
        let ids: Vec<ObjectId> = match g.find(doc! { "sweeping": true }).projection(doc! { "_id": 1 }).await {
            Ok(cur) => cur.try_collect::<Vec<_>>().await.unwrap_or_default().iter().filter_map(|d| d.get_object_id("_id").ok()).collect(),
            Err(_) => continue,
        };
        let proposals = db.collection::<Document>("proposal");
        for id in ids {
            // Proposals to it (nothing to decide them on), the open ones
            // from it (an answer's: nothing to take); the decided from it
            // stay, the post they changed's record.
            let a = proposals.delete_many(doc! { "post": id }).await;
            let b = proposals.delete_many(doc! { "from": id, "state": "open" }).await;
            let c = r.delete_many(doc! { "post": id }).await;
            let d = crate::reports::forget(id).await;
            crate::moved::forget(id).await;
            crate::series::linking(id).await;
            crate::looks::forget(id).await;
            if a.is_err() || b.is_err() || c.is_err() || !d {
                continue;
            }
            let _ = g.delete_one(doc! { "_id": id, "sweeping": true }).await;
            println!("[post] {id} gone for good");
        }
    }
}

#[cfg(test)]
#[path = "history.test.rs"]
mod tests;
