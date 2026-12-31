//! Proposals: anyone signed in changes another's post by asking. An
//! answer proposes, to the post it answers directly (its `<reply>`s, not
//! further up the thread), tags added (`<tags add>`), taken away (`<tags
//! rm>`), an author added (`<author add>`) or taken away (`<author rm>`); its
//! own `<tags>`, `<author>` stay its own. When the answer is published
//! they're taken out of its text and kept here; one whose poster decides
//! it is applied at once, one changing nothing isn't kept. Written in
//! an answer's edit they're taken out too, a line in their place saying
//! changes are proposed in an answer of their own (the reasons, proofs
//! are edited in freely).
//!
//! Anyone signed in votes for or against an open one; the vote of who
//! decides it (the post's writers, the right of what it changes: `Tags`,
//! `Authors`; its authors only its poster, an author their own name
//! taken away) decides it: accepted (the post's text changed by it, as if
//! its author wrote it) or rejected, who and when kept (the log).
//!
//! A translation (translations.rs) is one too: accepted, it changes no
//! text, its units are shown to the post's readers. An edit (edits.rs)
//! accepted: what of it wasn't taken yet put into the post, whole (none
//! of it if some can't be); its changes can be taken in pieces too
//! (`merge`, kept in `taken`): all taken, it's accepted. Rejected, it
//! stays to be read, and taken from.
//!
//! Whose they are to see (`/proposals`, [`list`]; [`counts`]): those
//! made to the user's posts, those to others' posts which their rights
//! let them decide, those they made.
//!
//! `proposal`: `post` (the post changed), `from` (the answer), `by`,
//! `what` (`tags`, `author`, `translation`), `op` (`add`, `rm`), `value`
//! (a tag's id, an author's name, the language translated into), `state`
//! (`open`, `accepted`, `rejected`), `votes` (`{user: true|false}`),
//! `decided_by`, `decided`; a translation's `source` (the language from)
//! and `units` (`[{lang, src, text}]`).

use crate::http::{Reply, Req};
use crate::meta::Meta;
use crate::roles::{Right, User};
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

/// At most so many in one answer.
const MAX: usize = 20;

fn proposals() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("proposal"))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// One change asked: what, how, to what.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub what: &'static str,
    pub op: &'static str,
    pub value: String,
}

/// What an answer's text proposes, checked (tags to add made if new;
/// tags to take away known; an author's name up to 100).
pub async fn wanted(m: &Meta, lang: &str) -> Result<Vec<Wanted>, Reply> {
    let mut out = Vec::new();
    for w in &m.tags_add {
        let Some(id) = crate::tags::find_or_make(w, lang).await else { return Err(Reply::error(400, &format!("<tags add>: {w} isn't a tag"))) };
        out.push(Wanted { what: "tags", op: "add", value: id });
    }
    for w in &m.tags_rm {
        let Some(id) = crate::tags::find(w).await else { return Err(Reply::error(400, &format!("<tags rm>: no tag {w}"))) };
        out.push(Wanted { what: "tags", op: "rm", value: id });
    }
    for (op, name) in [("add", &m.author_add), ("rm", &m.author_rm)] {
        if let Some(n) = name {
            if n.is_empty() || n.chars().count() > 100 {
                return Err(Reply::error(400, &format!("<author {op}>: a name, up to 100 characters")));
            }
            out.push(Wanted { what: "author", op, value: n.clone() });
        }
    }
    out.dedup();
    if out.len() > MAX {
        return Err(Reply::error(400, "up to 20 proposals"));
    }
    if !out.is_empty() && m.reply.is_empty() {
        return Err(Reply::error(400, "<tags add>, <tags rm>, <author add>, <author rm> propose to the post answered: a <reply> first"));
    }
    Ok(out)
}

/// Whether `user` decides a proposal (`what`, `op`, `value`) to `post`:
/// the right of what it changes, or its writers; its authors only its
/// poster (an author: their own name taken away).
async fn decides(user: &User, post: &Document, pr: &Document) -> bool {
    let what = pr.get_str("what").unwrap_or("");
    let right = match what {
        "tags" => Right::PostTags,
        "translation" => Right::Translations,
        "edit" => Right::Edits,
        _ => Right::Authors,
    };
    if user.can(right) || post.get_str("author") == Ok(user.id.as_str()) {
        return true;
    }
    if what == "author" {
        return pr.get_str("op") == Ok("rm") && crate::authors::user_of(pr.get_str("value").unwrap_or("")).await.as_deref() == Some(user.id.as_str());
    }
    crate::authors::writers(post).await.contains(&user.id)
}

/// A proposal just made by `user`, decided (accepted) if it's theirs to.
pub async fn decide_if_theirs(id: ObjectId, user: &User) {
    let (Some(c), Some(p)) = (proposals(), posts()) else { return };
    let Ok(Some(pr)) = c.find_one(doc! { "_id": id }).await else { return };
    let Ok(target) = pr.get_object_id("post") else { return };
    if let Ok(Some(post)) = p.find_one(doc! { "_id": target }).await
        && decides(user, &post, &pr).await
    {
        let _ = decide(id, user, true).await;
    }
}

/// Whether it would change the post.
fn changes(post: &Document, w: &Wanted) -> bool {
    let has_tag = post.get_array("tags").is_ok_and(|t| t.iter().any(|t| t.as_str() == Some(w.value.as_str())));
    let key = crate::authors::key(&w.value);
    let credited = post.get_array("credit_keys").is_ok_and(|a| a.iter().any(|k| k.as_str() == Some(key.as_str())));
    match (w.what, w.op) {
        ("tags", "add") => !has_tag,
        ("tags", _) => has_tag,
        (_, "add") => !credited,
        _ => credited,
    }
}

/// An answer's proposals made, one for each post it answers (those its
/// poster decides accepted at once).
pub async fn make(from: ObjectId, user: &User, answers: &[ObjectId], wanted: &[Wanted]) {
    let (Some(c), Some(p)) = (proposals(), posts()) else { return };
    for target in answers {
        let Ok(Some(post)) = p.find_one(doc! { "_id": target }).await else { continue };
        for w in wanted.iter().filter(|w| changes(&post, w)) {
            let d = doc! { "post": target, "from": from, "by": &user.id, "what": w.what, "op": w.op, "value": &w.value, "state": "open" };
            let Ok(r) = c.insert_one(d.clone()).await else { continue };
            if decides(user, &post, &d).await
                && let Some(id) = r.inserted_id.as_object_id()
            {
                let _ = decide(id, user, true).await;
            }
        }
    }
}

/// A post's text changed by an accepted proposal.
async fn applied(text: &str, w: &Wanted) -> String {
    match (w.what, w.op) {
        ("tags", "add") => crate::meta::tag_added(text, &w.value),
        ("tags", _) => {
            // The words that mean the tag, however written.
            let mut gone = Vec::new();
            for e in crate::meta::spans(text).iter().filter(|e| e.name == "tags") {
                for word in text[e.open..e.close].split_whitespace() {
                    if crate::tags::find(word).await.as_deref() == Some(w.value.as_str()) {
                        gone.push(word.to_string());
                    }
                }
            }
            crate::meta::tags_removed(text, |word| gone.iter().any(|g| g == word))
        }
        (_, "add") => crate::meta::author_added(text, &w.value),
        _ => {
            let key = crate::authors::key(&w.value);
            crate::meta::authors_without(text, |n| crate::authors::key(n) == key)
        }
    }
}

/// POST /api/posts/tags `{posts: [id], names: [a declaration's name],
/// add: [tag], rm: [tag]}`: tags put on many posts, taken off them, at
/// once (200 posts at most): those the user may (each post's writers,
/// the right `post_tags`), each its own new version. `{changed: [id],
/// same: [id] (had them so already), refused: [{post, error}]}`.
pub async fn tag_many(req: &Req) -> Reply {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        posts: Vec<String>,
        #[serde(default)]
        names: Vec<String>,
        #[serde(default)]
        add: Vec<String>,
        #[serde(default)]
        rm: Vec<String>,
    }
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Ok(a) = serde_json::from_slice::<Asked>(&req.body) else { return Reply::error(400, "{posts, names, add, rm}") };
    let Some(p) = posts() else { return Reply::error(503, "no database") };
    if a.posts.len() + a.names.len() > 200 {
        return Reply::error(400, "up to 200 posts");
    }
    let meta = Meta { tags_add: a.add, tags_rm: a.rm, reply: vec![String::new()], ..Default::default() };
    // Whether any of the posts may be changed is asked before a new tag is made.
    let mut refused: Vec<Value> = Vec::new();
    let mut theirs: Vec<Document> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (asked, by_name) in a.posts.iter().map(|x| (x, false)).chain(a.names.iter().map(|x| (x, true))) {
        let post = if by_name {
            crate::declarations::owner(asked).await
        } else {
            match ObjectId::parse_str(asked) {
                Ok(id) => p.find_one(doc! { "_id": id }).await.ok().flatten(),
                Err(_) => None,
            }
        };
        let Some(post) = post else {
            refused.push(json!({ "post": asked, "error": "no such post" }));
            continue;
        };
        if !decides(&user, &post, &doc! { "what": "tags" }).await {
            refused.push(json!({ "post": asked, "error": "its writers' to tag, or the right post_tags" }));
            continue;
        }
        if post.get_object_id("_id").is_ok_and(|id| seen.insert(id)) {
            theirs.push(post);
        }
    }
    let (mut changed, mut same) = (Vec::new(), Vec::new());
    if !theirs.is_empty() {
        let wanted = match wanted(&meta, &crate::tags::lang(req)).await {
            Ok(w) if w.is_empty() => return Reply::error(400, "no tags: add or rm"),
            Ok(w) => w,
            Err(r) => return r,
        };
        for post in &theirs {
            let Ok(id) = post.get_object_id("_id") else { continue };
            let wants: Vec<Wanted> = wanted.iter().filter(|w| changes(post, w)).cloned().collect();
            if wants.is_empty() {
                same.push(id.to_hex());
                continue;
            }
            let done = crate::posts::rewrite(id, &user.id, || crate::history::How::Edit, |text| {
                let wants = wants.clone();
                async move {
                    let mut text = text;
                    for w in &wants {
                        text = applied(&text, w).await;
                    }
                    Ok(text)
                }
            })
            .await;
            match done {
                Ok(_) => changed.push(id.to_hex()),
                Err(_) => refused.push(json!({ "post": id.to_hex(), "error": "couldn't be written: its text isn't taken as it is, or it keeps changing" })),
            }
        }
        println!("[tags] {} tagged {} posts ({} as they were)", user.id, changed.len(), same.len());
    }
    Reply::json(200, json!({ "changed": changed, "same": same, "refused": refused }).to_string())
}

/// A proposal decided by `user` (who may: else an error): accepted
/// (the post changed), or rejected. Only an open one.
async fn decide(id: ObjectId, user: &User, accept: bool) -> Result<(), Reply> {
    let (Some(c), Some(p)) = (proposals(), posts()) else { return Err(Reply::error(503, "no database")) };
    let Ok(Some(pr)) = c.find_one(doc! { "_id": id }).await else { return Err(Reply::error(404, "no such proposal")) };
    let Ok(target) = pr.get_object_id("post") else { return Err(Reply::error(404, "no such proposal")) };
    let Ok(Some(post)) = p.find_one(doc! { "_id": target }).await else { return Err(Reply::error(404, "the post isn't there")) };
    if pr.get_str("state") != Ok("open") {
        return Err(Reply::error(409, "decided already"));
    }
    // A translation: its units shown once accepted; no text changed.
    if pr.get_str("what") == Ok("translation") {
        if !decides(user, &post, &pr).await {
            return Err(Reply::error(403, "the post's author decides, or the right to"));
        }
        let state = if accept { "accepted" } else { "rejected" };
        let _ = c.update_one(doc! { "_id": id, "state": "open" }, doc! { "$set": { "state": state, "decided_by": &user.id, "decided": mongodb::bson::DateTime::now() } }).await;
        println!("[proposal] {} {state} {id}: translation into {}", user.id, pr.get_str("value").unwrap_or(""));
        return Ok(());
    }
    // An edit: what wasn't taken of it put into the post.
    if pr.get_str("what") == Ok("edit") {
        return decide_edit(&pr, &post, user, accept).await;
    }
    let w = Wanted {
        what: if pr.get_str("what") == Ok("tags") { "tags" } else { "author" },
        op: if pr.get_str("op") == Ok("add") { "add" } else { "rm" },
        value: pr.get_str("value").unwrap_or("").to_string(),
    };
    if !decides(user, &post, &pr).await {
        return Err(Reply::error(403, "the post's author decides, or the right to"));
    }
    if accept && changes(&post, &w) {
        crate::posts::rewrite(target, &user.id, || crate::history::How::Proposal, |text| {
            let w = w.clone();
            async move { Ok(applied(&text, &w).await) }
        })
        .await?;
    }
    let state = if accept { "accepted" } else { "rejected" };
    let _ = c.update_one(doc! { "_id": id, "state": "open" }, doc! { "$set": { "state": state, "decided_by": &user.id, "decided": mongodb::bson::DateTime::now() } }).await;
    println!("[proposal] {} {state} {id}: {} {} {}", user.id, w.what, w.op, w.value);
    Ok(())
}

/// An edit decided: accepted, those of its changes not taken yet put
/// into the post as it is (one that can't be, its lines changed there
/// since: none are, 409); rejected, the post's as it was.
async fn decide_edit(pr: &Document, post: &Document, user: &User, accept: bool) -> Result<(), Reply> {
    let (Some(c), Ok(id), Ok(target)) = (proposals(), pr.get_object_id("_id"), pr.get_object_id("post")) else { return Err(Reply::error(404, "no such proposal")) };
    if !decides(user, post, pr).await {
        return Err(Reply::error(403, "the post's author decides, or the right to"));
    }
    if accept {
        let (was, text) = (pr.get_str("was").unwrap_or("").to_string(), pr.get_str("text").unwrap_or("").to_string());
        let had = taken_of(pr);
        let left: Vec<usize> = (0..crate::merge::changes(&was, &text).len()).filter(|n| !had.contains(n)).collect();
        let before = crate::posts::rev_of(post);
        let rev = crate::posts::rewrite(target, &user.id, || crate::history::How::Proposal, |onto| {
            let (now, states) = crate::merge::merge(&was, &text, &onto, Some(&left));
            let stuck: Vec<usize> = left.iter().copied().filter(|&n| states.get(n) == Some(&crate::merge::State::Conflict)).collect();
            async move {
                if stuck.is_empty() {
                    Ok(now)
                } else {
                    Err(Reply::error(409, &format!("the post changed since where {} of its changes go ({stuck:?}): take the others, or edit the post by hand", stuck.len())))
                }
            }
        })
        .await?;
        taken(id, rev, &left, &user.id).await;
        if rev > before {
            crate::history::took(target, rev, vec![doc! { "proposal": id, "by": pr.get_str("by").unwrap_or("") }]).await;
        }
    }
    let state = if accept { "accepted" } else { "rejected" };
    let _ = c.update_one(doc! { "_id": id, "state": "open" }, doc! { "$set": { "state": state, "decided_by": &user.id, "decided": mongodb::bson::DateTime::now() } }).await;
    println!("[proposal] {} {state} {id}: edit", user.id);
    Ok(())
}

/// Which of an edit's changes were taken.
fn taken_of(pr: &Document) -> std::collections::HashSet<usize> {
    let lists = pr.get_array("taken").into_iter().flatten().filter_map(mongodb::bson::Bson::as_document).filter_map(|t| t.get_array("changes").ok());
    lists.flatten().filter_map(|n| n.as_i64().or(n.as_i32().map(i64::from))).filter_map(|n| usize::try_from(n).ok()).collect()
}

/// An edit all of whose changes were taken: accepted, by who took the last.
async fn settle(pr: &Document) {
    let (Some(c), Ok(id)) = (proposals(), pr.get_object_id("_id")) else { return };
    let had = taken_of(pr);
    let all = crate::merge::changes(pr.get_str("was").unwrap_or(""), pr.get_str("text").unwrap_or("")).len();
    if all == 0 || (0..all).any(|n| !had.contains(&n)) {
        return;
    }
    let last = pr.get_array("taken").ok().and_then(|t| t.last()).and_then(mongodb::bson::Bson::as_document);
    let by = last.and_then(|t| t.get_str("by").ok()).unwrap_or("");
    let at = last.and_then(|t| t.get_datetime("at").ok().copied()).unwrap_or_else(mongodb::bson::DateTime::now);
    let _ = c.update_one(doc! { "_id": id, "state": "open" }, doc! { "$set": { "state": "accepted", "decided_by": by, "decided": at } }).await;
}

/// At start: the edits taken whole before they were decided so.
pub async fn start() {
    let Some(c) = proposals() else { return };
    if let Ok(cur) = c.find(doc! { "what": "edit", "state": "open", "taken": { "$exists": true } }).await {
        for pr in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            settle(&pr).await;
        }
    }
}

#[derive(Deserialize)]
struct MergeAsk {
    /// The text its changes are put into.
    onto: String,
    /// Which (merge.rs `changes`' numbers); none: all.
    #[serde(default)]
    take: Option<Vec<usize>>,
}

/// POST /api/proposals/<id>/merge (`{onto, take}`): an edit's changes
/// `take` put into `onto` (the post now, or a text being written of
/// it): `{text, states}` (each change's: `ok`, `same` there already,
/// `conflict` its lines changed there).
pub async fn merge(req: &Req, id: &str) -> Reply {
    if crate::roles::user(req).await.is_none() {
        return Reply::error(401, "sign in");
    }
    let Ok(id) = ObjectId::parse_str(id) else { return Reply::error(404, "no such proposal") };
    let Ok(ask) = serde_json::from_slice::<MergeAsk>(&req.body) else { return Reply::error(400, "{onto, take}") };
    let Some(c) = proposals() else { return Reply::error(503, "no database") };
    let Ok(Some(pr)) = c.find_one(doc! { "_id": id, "what": "edit" }).await else { return Reply::error(404, "no such edit proposed") };
    let (text, states) = crate::merge::merge(pr.get_str("was").unwrap_or(""), pr.get_str("text").unwrap_or(""), &ask.onto, ask.take.as_deref());
    Reply::json(200, json!({ "text": text, "states": states.iter().map(|s| s.name()).collect::<Vec<_>>() }).to_string())
}

/// Whether the answer a proposal was made by (`from`) is there: one
/// deleted (restorable) proposes nothing till it's back. None: there.
pub async fn from_here(pr: &Document) -> bool {
    let Ok(from) = pr.get_object_id("from") else { return true };
    match posts() {
        Some(p) => p.find_one(doc! { "_id": from }).projection(doc! { "_id": 1 }).await.ok().flatten().is_some(),
        None => false,
    }
}

/// An edit's changes taken into its post's version `rev` by `by`; all
/// taken now: it's accepted.
pub async fn taken(id: ObjectId, rev: i64, changes: &[usize], by: &str) {
    if let Some(c) = proposals() {
        let changes: Vec<i64> = changes.iter().map(|&n| n as i64).collect();
        let _ = c.update_one(doc! { "_id": id }, doc! { "$push": { "taken": { "rev": rev, "changes": changes, "by": by, "at": mongodb::bson::DateTime::now() } } }).await;
        if let Ok(Some(pr)) = c.find_one(doc! { "_id": id }).await {
            settle(&pr).await;
        }
    }
}

#[derive(Deserialize)]
struct Decision {
    accept: bool,
}

/// PUT /api/proposals/<id> (JSON `{accept}`): a vote for or against an
/// open proposal; who decides it, deciding it.
pub async fn put(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Ok(id) = ObjectId::parse_str(id) else { return Reply::error(404, "no such proposal") };
    let Ok(d) = serde_json::from_slice::<Decision>(&req.body) else { return Reply::error(400, "{accept: true or false}") };
    let (Some(c), Some(p)) = (proposals(), posts()) else { return Reply::error(503, "no database") };
    let Ok(Some(pr)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such proposal") };
    if pr.get_str("state") != Ok("open") {
        return Reply::error(409, "decided already");
    }
    let target = match pr.get_object_id("post") {
        Ok(t) => p.find_one(doc! { "_id": t }).await.ok().flatten(),
        Err(_) => None,
    };
    let Some(target) = target else { return Reply::error(404, "the post isn't there") };
    if !from_here(&pr).await {
        return Reply::error(410, "the answer proposing it was deleted");
    }
    if decides(&user, &target, &pr).await {
        return match decide(id, &user, d.accept).await {
            Ok(()) => Reply::json(200, json!({ "state": if d.accept { "accepted" } else { "rejected" } }).to_string()),
            Err(r) => r,
        };
    }
    match c.update_one(doc! { "_id": id, "state": "open" }, doc! { "$set": { format!("votes.{}", user.id): d.accept } }).await {
        Ok(_) => Reply::json(200, json!({ "state": "open" }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// Whose a proposal is to a user: made by them, to a post they write, or
/// to another's which a right of theirs lets them decide; none else.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    ToMe,
    ByRight,
    Sent,
}

const SIDES: [(Side, &str); 3] = [(Side::ToMe, "to_me"), (Side::ByRight, "by_right"), (Side::Sent, "sent")];

/// At most so many looked through (the newest).
const LOOKED: i64 = 5000;

/// The user's proposals, open or decided, newest first: their id, whose.
/// Those whose post or answer is gone aren't there.
async fn of_user(user: &User, open: bool) -> Vec<(ObjectId, Side)> {
    let (Some(c), Some(p)) = (proposals(), posts()) else { return Vec::new() };
    let (which, sort) = if open { (doc! { "state": "open" }, doc! { "_id": -1 }) } else { (doc! { "state": { "$ne": "open" } }, doc! { "decided": -1, "_id": -1 }) };
    // (Their texts left there: long.)
    let list: Vec<Document> = match c.find(which).projection(doc! { "post": 1, "from": 1, "by": 1, "what": 1, "op": 1, "value": 1 }).sort(sort).limit(LOOKED).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Vec::new(),
    };
    let ids: Vec<ObjectId> = list.iter().flat_map(|d| [d.get_object_id("post").ok(), d.get_object_id("from").ok()]).flatten().collect();
    let mut there: HashMap<ObjectId, Document> = HashMap::new();
    if let Ok(cur) = p.find(doc! { "_id": { "$in": ids } }).projection(doc! { "author": 1, "credit_keys": 1 }).await {
        for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = d.get_object_id("_id") {
                there.insert(id, d);
            }
        }
    }
    let mut writes: HashMap<ObjectId, bool> = HashMap::new();
    let mut out = Vec::new();
    for pr in &list {
        let (Ok(id), Ok(target)) = (pr.get_object_id("_id"), pr.get_object_id("post")) else { continue };
        let Some(post) = there.get(&target) else { continue };
        if pr.get_object_id("from").is_ok_and(|f| !there.contains_key(&f)) {
            continue;
        }
        if pr.get_str("by") == Ok(user.id.as_str()) {
            out.push((id, Side::Sent));
        } else if decides(user, post, pr).await {
            let writer = match writes.get(&target) {
                Some(w) => *w,
                None => {
                    let w = crate::authors::writers(post).await.contains(&user.id);
                    writes.insert(target, w);
                    w
                }
            };
            out.push((id, if writer { Side::ToMe } else { Side::ByRight }));
        }
    }
    out
}

fn counted(list: &[(ObjectId, Side)]) -> Value {
    Value::Object(SIDES.iter().map(|(s, name)| (name.to_string(), json!(list.iter().filter(|x| x.1 == *s).count()))).collect())
}

/// GET /api/proposals/count: the user's open ones: `{to_me, by_right,
/// sent}` (the first two wait for them).
pub async fn counts(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    Reply::json(200, counted(&of_user(&user, true).await).to_string())
}

/// GET /api/proposals?box=to_me|by_right|sent&state=open|decided&skip=&limit=:
/// the user's, newest first (50 at most): `{counts, total, items}`:
/// `counts` the open ones' of each box, `total` this list's. Each as
/// [`json`] gives it, with its post (`of`: title, writer), its answer
/// (`from`), why (the answer's text), whether the user decides it
/// (`decides`), a translation's units
/// (`translated`: `src` the text it's of, none if the post changed
/// since, and `text`).
pub async fn list(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(side) = SIDES.iter().find(|s| s.1 == req.query("box").as_deref().unwrap_or("to_me")).map(|s| s.0) else { return Reply::error(400, "box: to_me, by_right or sent") };
    let open = match req.query("state").as_deref().unwrap_or("open") {
        "open" => true,
        "decided" => false,
        _ => return Reply::error(400, "state: open or decided"),
    };
    let number = |k: &str, or: usize| req.query(k).and_then(|n| n.parse().ok()).unwrap_or(or);
    let (Some(c), Some(p)) = (proposals(), posts()) else { return Reply::error(503, "no database") };
    let waiting = of_user(&user, true).await;
    let counts = counted(&waiting);
    let all = if open { waiting } else { of_user(&user, false).await };
    let mine: Vec<ObjectId> = all.into_iter().filter(|x| x.1 == side).map(|x| x.0).collect();
    let page: Vec<ObjectId> = mine.iter().copied().skip(number("skip", 0)).take(number("limit", 50).clamp(1, 50)).collect();
    let mut got: Vec<Document> = match c.find(doc! { "_id": { "$in": &page } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    got.sort_by_key(|d| d.get_object_id("_id").ok().and_then(|id| page.iter().position(|x| *x == id)));
    let tag_ids: Vec<String> = got.iter().filter(|d| d.get_str("what") == Ok("tags")).filter_map(|d| d.get_str("value").ok().map(String::from)).collect();
    let tag_names = crate::tags::names(&tag_ids, &crate::tags::lang(req)).await;
    let users = users_of(&got).await;
    let ids = |k: &str| -> Vec<ObjectId> { got.iter().filter_map(|d| d.get_object_id(k).ok()).collect() };
    let authors = post_authors(ids("post")).await;
    // The posts, and the answers proposing.
    let mut texts: HashMap<ObjectId, Document> = HashMap::new();
    let both: Vec<ObjectId> = ids("post").into_iter().chain(ids("from")).collect();
    if let Ok(cur) = p.find(doc! { "_id": { "$in": both } }).await {
        for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = d.get_object_id("_id") {
                texts.insert(id, d);
            }
        }
    }
    let words = |d: &Document, max: usize| {
        let body = crate::meta::parse(d.get_str("text").unwrap_or("")).map(|m| m.body).unwrap_or_default();
        crate::embed::cut(&crate::embed::plain(&body), max)
    };
    let mut items = Vec::new();
    for d in &got {
        let mut v = json(d, &tag_names, &authors, &users);
        if let Some(post) = d.get_object_id("post").ok().and_then(|id| texts.get(&id)) {
            let title = post.get_str("title").ok().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| words(post, 80).replace('\n', " "));
            v["of"] = json!({ "title": title });
            v["decides"] = json!(decides(&user, post, d).await);
        }
        // Why: its answer's words (a translation's are the translation).
        if let Some(a) = d.get_object_id("from").ok().and_then(|id| texts.get(&id)).filter(|_| d.get_str("what") != Ok("translation")) {
            v["why"] = json!(words(a, 1000));
        }
        if let Ok(units) = d.get_array("units") {
            let of = match d.get_object_id("post").ok().and_then(|id| texts.get(&id).map(|p| (id, p))) {
                Some((id, p)) => crate::translations::originals(p.get_str("text").unwrap_or(""), p.get_str("lang").unwrap_or(""), &crate::translations::table(id).await),
                None => HashMap::new(),
            };
            v["translated"] = units.iter().filter_map(mongodb::bson::Bson::as_document).map(|u| json!({ "src": of.get(u.get_str("src").unwrap_or("")), "text": u.get_str("text").unwrap_or("") })).collect();
        }
        items.push(v);
    }
    Reply::json(200, json!({ "counts": counts, "total": mine.len(), "items": items }).to_string())
}

/// GET /api/proposals/log (who decides some: `PostTags`, `Authors`): the
/// decided ones, the newest first (200): what, to which post, who
/// proposed, who decided.
pub async fn log(req: &Req) -> Reply {
    let Some(user) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    if !user.can(Right::PostTags) && !user.can(Right::Authors) {
        return Reply::error(403, "not allowed");
    }
    let Some(c) = proposals() else { return Reply::json(200, "[]".into()) };
    let list: Vec<Document> = match c.find(doc! { "state": { "$ne": "open" } }).sort(doc! { "decided": -1 }).limit(200).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut tag_ids: Vec<String> = list.iter().filter(|d| d.get_str("what") == Ok("tags")).filter_map(|d| d.get_str("value").ok().map(String::from)).collect();
    tag_ids.sort();
    tag_ids.dedup();
    let tag_names = crate::tags::names(&tag_ids, &crate::tags::lang(req)).await;
    let users = users_of(&list).await;
    let v: Vec<Value> = list.iter().map(|d| json(d, &tag_names, &HashMap::new(), &users)).collect();
    Reply::json(200, Value::Array(v).to_string())
}

/// Who proposed and decided these (and voted), by id: as the pages show users.
pub async fn users_of(list: &[Document]) -> HashMap<String, Value> {
    let mut ids: Vec<String> = list.iter().flat_map(|d| [d.get_str("by").ok(), d.get_str("decided_by").ok()]).flatten().map(String::from).collect();
    ids.sort();
    ids.dedup();
    let mut out = HashMap::new();
    let Some(db) = crate::db() else { return out };
    if let Ok(cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": &ids } }).await {
        for u in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = u.get_str("_id") {
                out.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    out
}

/// `text` without the proposals in it (they're kept apart).
pub fn taken_out(text: &str) -> String {
    let mut out = text.to_string();
    for e in crate::meta::spans(text).iter().rev().filter(|e| e.name.contains(' ')) {
        out = crate::meta::without(&out, e);
    }
    out
}

/// `text` with the proposals in it (written in an edit) replaced by a
/// line saying they're made in an answer of their own (in `lang`).
pub fn moved_out(text: &str, lang: &str) -> String {
    let spans: Vec<_> = crate::meta::spans(text).into_iter().filter(|e| e.name.contains(' ')).collect();
    let Some(first) = spans.first().copied() else { return text.to_string() };
    let line = match lang {
        "uk" => "-# Правки до поста пропонуються окремою відповіддю.",
        "ru" | "be" => "-# Правки к посту предлагаются отдельным ответом.",
        "zh" => "-# 对帖子的修改请在单独的回复中提出。",
        _ => "-# Changes to a post are proposed in an answer of their own.",
    };
    let mut out = text.to_string();
    for e in spans.iter().skip(1).rev() {
        out = crate::meta::without(&out, e);
    }
    format!("{}{line}{}", &out[..first.start], &out[first.after..])
}

/// An answer gone: its open proposals of tags and authors with it
/// (accepted ones stay done); translations and edits are kept for good.
pub async fn forget(from: ObjectId) {
    if let Some(c) = proposals() {
        let _ = c.delete_many(doc! { "from": from, "state": "open", "what": { "$in": ["tags", "author"] } }).await;
    }
}

/// The proposals answers make, by answer; their tags' ids beside.
pub async fn of_answers(ids: &[ObjectId]) -> HashMap<ObjectId, Vec<Document>> {
    let mut out: HashMap<ObjectId, Vec<Document>> = HashMap::new();
    let Some(c) = proposals() else { return out };
    if let Ok(cur) = c.find(doc! { "from": { "$in": ids } }).sort(doc! { "_id": 1 }).await {
        for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(from) = d.get_object_id("from") {
                out.entry(from).or_default().push(d);
            }
        }
    }
    out
}

/// A proposal as the pages show it: a tag by its name, the post's
/// author (who decides it, with the rights), the votes (whose), who
/// proposed and decided it.
pub fn json(d: &Document, tag_names: &HashMap<String, String>, authors: &HashMap<ObjectId, Vec<String>>, users: &HashMap<String, Value>) -> Value {
    let what = d.get_str("what").unwrap_or("");
    let value = d.get_str("value").unwrap_or("");
    let post = d.get_object_id("post").ok();
    let votes = d.get_document("votes").ok();
    let voted = |yes: bool| votes.map(|v| v.iter().filter(|(_, b)| b.as_bool() == Some(yes)).map(|(k, _)| k.clone()).collect::<Vec<_>>()).unwrap_or_default();
    let user = |k: &str| d.get_str(k).ok().map(|id| users.get(id).cloned().unwrap_or(json!({ "id": id, "name": "?" })));
    json!({
        "for": voted(true),
        "against": voted(false),
        "by": user("by"),
        "decided_by": user("decided_by"),
        "decided": d.get_datetime("decided").ok().map(|t| t.timestamp_millis()),
        "id": d.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
        "post": post.map(|o| o.to_hex()),
        // The answer proposing it; when.
        "from": d.get_object_id("from").ok().map(|o| o.to_hex()),
        "at": d.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
        "post_writers": post.and_then(|p| authors.get(&p)),
        "what": what,
        "op": d.get_str("op").unwrap_or(""),
        "value": value,
        "name": if what == "tags" { crate::tags::json(value, tag_names)["name"].clone() } else { json!(value) },
        "state": d.get_str("state").unwrap_or("open"),
        // A translation's: from what, how many units.
        "source": d.get_str("source").ok(),
        "units": d.get_array("units").map(|u| u.len()).ok(),
        // An edit's: the version it's of, what it changes.
        "base": d.get_i64("base").or_else(|_| d.get_i32("base").map(i64::from)).ok(),
        "diff": (what == "edit").then(|| crate::history::diff(d.get_str("was").unwrap_or(""), d.get_str("text").unwrap_or(""))),
        // An edit's changes taken (`c`), in which versions.
        "taken": d.get_array("taken").ok().map(|t| t.iter().filter_map(mongodb::bson::Bson::as_document).map(|t| json!({ "rev": t.get_i64("rev").ok(), "changes": t.get_array("changes").map(|c| c.iter().filter_map(|n| n.as_i64().or(n.as_i32().map(i64::from))).collect::<Vec<_>>()).unwrap_or_default() })).collect::<Vec<_>>()),
    })
}

/// The index: an answer's proposals; a post's open ones.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("proposal");
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "from": 1 }).build()).await?;
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "post": 1, "state": 1 }).build()).await?;
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "decided": -1 }).build()).await?;
    Ok(())
}

/// Posts' writers by id (who decides their proposals: authors.rs `writers`).
pub async fn post_authors(ids: Vec<ObjectId>) -> HashMap<ObjectId, Vec<String>> {
    let mut out = HashMap::new();
    let Some(p) = posts() else { return out };
    if let Ok(cur) = p.find(doc! { "_id": { "$in": ids } }).projection(doc! { "author": 1, "credit_keys": 1 }).await {
        for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = d.get_object_id("_id") {
                out.insert(id, crate::authors::writers(&d).await);
            }
        }
    }
    out
}
