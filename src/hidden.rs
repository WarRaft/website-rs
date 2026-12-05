//! What a user doesn't want in the New list: sets of tags (`[["ujapi",
//! "changelog"], ["spam"]]`, canonical ids), a post with all of a set's
//! tags left out. Kept on their profile (the user's `hidden`), said on the
//! page (each set shown, taken away there); the list leaves them out only
//! when it's asked to (`GET /api/posts?hidden=1`), so tag pages, authors'
//! pages and the API's other users see everything. The maps' list takes
//! its sets in the query instead (`GET /api/maps?hide=`, the launcher
//! keeps its own: `sets_of`).

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc};
use serde_json::{Value, json};

/// Sets at most, tags in a set at most.
const SETS: usize = 50;
const TAGS: usize = 10;

fn users() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("user"))
}

/// The user's sets, as kept.
pub async fn of(user: &str) -> Vec<Vec<String>> {
    let Some(c) = users() else { return Vec::new() };
    let Ok(Some(u)) = c.find_one(doc! { "_id": user }).projection(doc! { "hidden": 1 }).await else { return Vec::new() };
    u.get_array("hidden").map(|a| a.iter().filter_map(|s| s.as_array()).map(|s| s.iter().filter_map(Bson::as_str).map(String::from).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// The posts' filter leaving the caller's sets out (none: nothing to add).
pub async fn filter(req: &Req) -> Option<Bson> {
    let user = crate::auth::user_id(req).await?;
    let sets = of(&user).await;
    if sets.is_empty() {
        return None;
    }
    Some(Bson::Array(sets.into_iter().map(|s| Bson::Document(doc! { "tags": { "$all": s } })).collect()))
}

/// Sets written `a,b;c` (tags as written or their ids; `;` between sets)
/// as the posts' filter (none: nothing to leave out). A set with a tag no
/// post has leaves nothing out.
pub async fn sets_of(written: &str) -> Option<Bson> {
    let mut out = Vec::new();
    for set in written.split(';').take(SETS) {
        let mut ids = Vec::new();
        let mut known = true;
        for spelling in set.split(',').map(|t| t.trim().trim_start_matches('#')).filter(|t| !t.is_empty()).take(TAGS) {
            match crate::tags::find(spelling).await {
                Some(id) => ids.push(id),
                None => known = false,
            }
        }
        if known && !ids.is_empty() {
            out.push(Bson::Document(doc! { "tags": { "$all": ids } }));
        }
    }
    (!out.is_empty()).then_some(Bson::Array(out))
}

async fn json_of(sets: &[Vec<String>], lang: &str) -> Value {
    let ids: Vec<String> = sets.iter().flatten().cloned().collect();
    let names = crate::tags::names(&ids, lang).await;
    json!(sets.iter().map(|s| s.iter().map(|id| json!({ "id": id, "name": names.get(id).map(String::as_str).unwrap_or(id) })).collect::<Vec<_>>()).collect::<Vec<_>>())
}

/// GET /api/me/hidden: the caller's sets, `[[{id, name}]]`.
pub async fn get(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    Reply::json(200, json_of(&of(&user).await, &crate::tags::lang(req)).await.to_string())
}

#[derive(serde::Deserialize)]
struct Put {
    sets: Vec<Vec<String>>,
}

/// PUT /api/me/hidden (`{sets: [["#UjAPI", "changelog"], …]}`, tags as
/// written or their ids): kept as their ids, each set once; a tag no
/// post has is refused. Answers as GET.
pub async fn put(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Ok(p) = serde_json::from_slice::<Put>(&req.body) else { return Reply::error(400, "{sets: [[tag, …], …]}") };
    if p.sets.len() > SETS {
        return Reply::error(400, &format!("{SETS} sets at most"));
    }
    let mut sets: Vec<Vec<String>> = Vec::new();
    for s in &p.sets {
        if s.len() > TAGS {
            return Reply::error(400, &format!("{TAGS} tags in a set at most"));
        }
        let mut ids = Vec::new();
        for spelling in s.iter().map(|t| t.trim().trim_start_matches('#')).filter(|t| !t.is_empty()) {
            let Some(id) = crate::tags::find(spelling).await else { return Reply::error(400, &format!("#{spelling}: no such tag")) };
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.sort();
        if !ids.is_empty() && !sets.contains(&ids) {
            sets.push(ids);
        }
    }
    let Some(c) = users() else { return Reply::error(503, "no database") };
    if c.update_one(doc! { "_id": &user }, doc! { "$set": { "hidden": &sets } }).await.is_err() {
        return Reply::error(500, "the database");
    }
    Reply::json(200, json_of(&sets, &crate::tags::lang(req)).await.to_string())
}
