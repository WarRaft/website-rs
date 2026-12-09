//! Who may do what: a user's rights (`rights` in their `user`), each an
//! action, given and taken one by one (no sets of them). Anyone signed
//! in posts, edits and deletes their own posts, proposes changes to
//! others' (proposals.rs); the rest is by rights.
//!
//! The one role is superadmin's (`superadmin: true` in their `user`, set
//! only in the database by hand). It gives no right by itself: what it's
//! sure of is setting its own rights, any of them at any time (so no one
//! takes the site from it); with others it's as anyone. Giving rights is
//! a right (`Rights`): to those without it (not oneself, not another who
//! gives rights), and only the rights one has oneself (one taken from the
//! giver later stays with those they gave it to). A user's rights are
//! seen by them and by whoever gives rights.
//! Every right given or taken is logged (`rights_log`).

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc};

#[derive(Clone, Copy, PartialEq)]
pub enum Right {
    /// Delete anyone's post.
    DeletePosts,
    /// Tags' names, spellings, merging; proposals of tags decided.
    Tags,
    /// Files: anyone's deleted, marked not counted in the limit.
    Files,
    /// The upload limits.
    Limits,
    /// Rights given and taken (of those without this right).
    Rights,
    /// The authors' table; proposals of authors decided.
    Authors,
    /// Translations of anyone's posts accepted or rejected.
    Translations,
    /// Anyone's posts edited (edits proposed to them taken).
    Edits,
    /// Files marked the game's (assets.rs: shown, never given; uploaded so).
    GameFiles,
    /// Complaints seen and closed (reports.rs).
    Reports,
}

/// Every right and its name (the pages', the database's).
pub const RIGHTS: &[(Right, &str)] = &[(Right::DeletePosts, "delete_posts"), (Right::Tags, "tags"), (Right::Authors, "authors"), (Right::Files, "files"), (Right::Limits, "limits"), (Right::Rights, "rights"), (Right::Translations, "translations"), (Right::Edits, "edits"), (Right::GameFiles, "game_files"), (Right::Reports, "reports")];

pub struct User {
    pub id: String,
    pub rights: Vec<String>,
    pub superadmin: bool,
}

impl User {
    pub fn can(&self, right: Right) -> bool {
        RIGHTS.iter().any(|(r, n)| *r == right && self.rights.iter().any(|h| h == n))
    }

    /// Their rights' names, for the pages.
    pub fn rights(&self) -> Vec<&'static str> {
        RIGHTS.iter().filter(|(r, _)| self.can(*r)).map(|(_, n)| *n).collect()
    }

    /// Whether they give rights to others.
    pub fn gives(&self) -> bool {
        self.can(Right::Rights)
    }

    /// Which of `whose` rights they give and take: a superadmin anyone's
    /// (their own too, and of those who give rights), every one; `Rights`
    /// those they have themselves, of those without `Rights` (not their
    /// own). Taken from the giver later, a right stays
    /// with those they gave it to.
    fn settable(&self, whose: &User) -> Vec<&'static str> {
        if self.superadmin {
            RIGHTS.iter().map(|(_, n)| *n).collect()
        } else if self.can(Right::Rights) && !whose.can(Right::Rights) {
            self.rights()
        } else {
            Vec::new()
        }
    }

    /// Whether they see `whose` rights: their own, or they give rights.
    fn sees_rights_of(&self, whose: &str) -> bool {
        self.id == whose || self.gives()
    }
}

/// A user's record read: their rights, whether they're a superadmin.
pub fn of(id: &str, u: &Document) -> User {
    User {
        id: id.to_string(),
        rights: u.get_array("rights").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default(),
        superadmin: u.get_bool("superadmin").unwrap_or(false),
    }
}

/// The rights a user may give an assistant's token (oauth.rs): those of
/// posts' content. Not those over people and the site (files, limits,
/// rights), nor a superadmin's: what a post's text might talk an
/// assistant into, those would let it do.
pub const GRANTABLE: &[&str] = &["tags", "authors", "edits", "translations", "delete_posts"];

/// `asked` of the rights a token may be given, each once, in their order.
pub fn grantable(asked: &[String]) -> Vec<String> {
    GRANTABLE.iter().filter(|g| asked.iter().any(|a| a == *g)).map(|g| g.to_string()).collect()
}

/// The user signed in, with their rights. By an assistant's token
/// (oauth.rs) only those its user gave it (and has: [`GRANTABLE`] ones),
/// never a superadmin's: what a post's text might talk an assistant
/// into, the rest would let it do (a bot's given ones aside: given to it).
pub async fn user(req: &Req) -> Option<User> {
    let c = crate::auth::caller(req).await?;
    let u = crate::db()?.collection::<Document>("user").find_one(doc! { "_id": &c.id }).await.ok()??;
    let mut who = of(&c.id, &u);
    if c.assistant && !u.get_bool("bot").unwrap_or(false) {
        let given = grantable(&c.granted);
        who.rights.retain(|r| given.contains(r));
        who.superadmin = false;
    }
    Some(who)
}

/// The signed-in user if they have `right`, else the reply saying no.
pub async fn need(req: &Req, right: Right) -> Result<User, Reply> {
    match user(req).await {
        None => Err(Reply::error(401, "sign in")),
        Some(u) if u.can(right) => Ok(u),
        Some(_) => Err(Reply::error(403, "not allowed")),
    }
}

/// The signed-in user who gives rights (`Rights`), else the reply saying no.
async fn giver(req: &Req) -> Result<User, Reply> {
    match user(req).await {
        None => Err(Reply::error(401, "sign in")),
        Some(u) if u.gives() => Ok(u),
        Some(_) => Err(Reply::error(403, "not allowed")),
    }
}

/// What a user is found by on /users besides a name: each right's name,
/// `superadmin`, `bot`; several narrow it (all of them).
fn tag_filter(tag: &str) -> Option<Document> {
    match tag {
        "superadmin" => Some(doc! { "superadmin": true }),
        "bot" => Some(doc! { "bot": true }),
        t if RIGHTS.iter().any(|(_, n)| *n == t) => Some(doc! { "rights": t }),
        _ => None,
    }
}

/// GET /api/users?q=…&has=a,b&skip=n (anyone): the users, the newest
/// first, 50 at a time: `q` in their name or Discord name, `has` all those
/// tags ([`tag_filter`]; the rights' and `superadmin` to whoever gives
/// rights only, as the users' rights). With them the tags the found have besides,
/// how many each (narrowing by one more finds that many), and whether
/// there are more.
pub async fn list(req: &Req) -> Reply {
    use futures_util::TryStreamExt;
    // Rights (and who's a superadmin) only to whoever gives rights: to
    // others only `bot`.
    let sees = user(req).await.is_some_and(|me| me.gives());
    let Some(db) = crate::db() else { return Reply::json(200, r#"{"users":[],"tags":[],"more":false}"#.into()) };
    let q: String = req.query("q").unwrap_or_default().trim().chars().take(32).collect();
    let has: Vec<String> = req.query("has").unwrap_or_default().split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect();
    let skip: u64 = req.query("skip").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut all: Vec<Document> = Vec::new();
    if !q.is_empty() {
        let re: String = q.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { format!("\\{c}") }).collect();
        let r = doc! { "$regex": re, "$options": "i" };
        all.push(doc! { "$or": [{ "username": r.clone() }, { "global_name": r }] });
    }
    for t in &has {
        if !sees && t != "bot" {
            return Reply::error(403, "rights are seen by whoever gives them");
        }
        match tag_filter(t) {
            Some(f) => all.push(f),
            None => return Reply::error(400, &format!("no tag {t}")),
        }
    }
    let filter = |more: Option<Document>| {
        let mut all = all.clone();
        all.extend(more);
        if all.is_empty() { doc! {} } else { doc! { "$and": all } }
    };
    let users = db.collection::<Document>("user");
    let found: Vec<Document> = match users.find(filter(None)).sort(doc! { "joined": -1, "_id": 1 }).skip(skip).limit(51).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let more = found.len() > 50;
    let v: Vec<serde_json::Value> = found
        .iter()
        .take(50)
        .filter_map(|u| {
            let id = u.get_str("_id").ok()?;
            let them = of(id, u);
            let mut j = crate::auth::user_json(id, u);
            if sees {
                j["rights"] = serde_json::json!(them.rights());
                j["superadmin"] = serde_json::json!(them.superadmin);
            }
            j["joined"] = serde_json::json!(u.get_datetime("joined").ok().map(|d| d.timestamp_millis()));
            Some(j)
        })
        .collect();
    // The tags to narrow by: those some of the found have.
    let mut tags = Vec::new();
    for t in RIGHTS.iter().map(|(_, n)| *n).chain(["superadmin", "bot"]) {
        if has.iter().any(|h| h == t) || (!sees && t != "bot") {
            continue;
        }
        let n = users.count_documents(filter(tag_filter(t))).await.unwrap_or(0);
        if n > 0 {
            tags.push(serde_json::json!({ "id": t, "count": n }));
        }
    }
    Reply::json(200, serde_json::json!({ "users": v, "tags": tags, "more": more }).to_string())
}

/// PUT /api/users/<id>/rights (JSON: the rights they're to have): what
/// changed only of those the asker sets (`User::settable`); logged.
pub async fn set(req: &Req, id: &str) -> Reply {
    // Whoever: what they may set is `User::settable`'s (a superadmin's own
    // too, without `Rights`).
    let Some(me) = user(req).await else { return Reply::error(401, "sign in") };
    let Ok(want) = serde_json::from_slice::<Vec<String>>(&req.body) else { return Reply::error(400, "a list of rights") };
    if let Some(bad) = want.iter().find(|r| !RIGHTS.iter().any(|(_, n)| n == r)) {
        return Reply::error(400, &format!("no right {bad}"));
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let users = db.collection::<Document>("user");
    let Ok(Some(u)) = users.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such user") };
    let them = of(id, &u);
    let settable = me.settable(&them);
    if settable.is_empty() {
        return Reply::error(403, "not allowed: a superadmin's anyone's, others' by `rights` of those without it");
    }
    // Kept in the list's order, each once.
    let rights: Vec<&str> = RIGHTS.iter().map(|(_, n)| *n).filter(|n| want.iter().any(|w| w == n)).collect();
    let given: Vec<&str> = rights.iter().copied().filter(|r| !them.rights.iter().any(|h| h == r)).collect();
    let taken: Vec<&str> = them.rights.iter().map(String::as_str).filter(|h| !rights.contains(h)).collect();
    if let Some(bad) = given.iter().chain(&taken).find(|r| !settable.contains(r)) {
        return Reply::error(403, &format!("{bad}: only a right one has oneself is given or taken"));
    }
    if users.update_one(doc! { "_id": id }, doc! { "$set": { "rights": &rights } }).await.is_err() {
        return Reply::error(500, "the database");
    }
    if !given.is_empty() || !taken.is_empty() {
        let entry = doc! { "at": mongodb::bson::DateTime::now(), "by": &me.id, "user": id, "given": &given, "taken": &taken };
        if db.collection::<Document>("rights_log").insert_one(entry).await.is_err() {
            eprintln!("[rights] not logged: {} gave {given:?}, took {taken:?} of {id}", me.id);
        }
    }
    Reply::json(200, serde_json::json!(rights).to_string())
}

/// GET /api/rights/log (`Rights`): who gave and took which
/// rights of whom, the newest first (200).
pub async fn log(req: &Req) -> Reply {
    use futures_util::TryStreamExt;
    if let Err(r) = giver(req).await {
        return r;
    }
    let Some(db) = crate::db() else { return Reply::json(200, "[]".into()) };
    let list: Vec<Document> = match db.collection::<Document>("rights_log").find(doc! {}).sort(doc! { "_id": -1 }).limit(200).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    // Who's who: names with the ids.
    let mut ids: Vec<&str> = list.iter().flat_map(|e| [e.get_str("by").ok(), e.get_str("user").ok()]).flatten().collect();
    ids.sort();
    ids.dedup();
    let mut names = std::collections::HashMap::new();
    if let Ok(cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": &ids } }).await {
        for u in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = u.get_str("_id") {
                names.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    let who = |id: &str| names.get(id).cloned().unwrap_or(serde_json::json!({ "id": id, "name": "?" }));
    let strs = |e: &Document, k: &str| e.get_array(k).map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    let v: Vec<serde_json::Value> = list
        .iter()
        .map(|e| {
            serde_json::json!({
                "at": e.get_datetime("at").ok().map(|d| d.timestamp_millis()),
                "by": who(e.get_str("by").unwrap_or("")),
                "user": who(e.get_str("user").unwrap_or("")),
                "given": strs(e, "given"),
                "taken": strs(e, "taken"),
            })
        })
        .collect();
    Reply::json(200, serde_json::Value::Array(v).to_string())
}

/// GET /api/users/<id or Discord name> (anyone): a user's public page:
/// their name, avatar, Discord name and profile, when they came.
pub async fn one(req: &Req, key: &str) -> Reply {
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let key: String = form_urlencoded::parse(format!("k={key}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default();
    // An id (Discord's digits, a bot's `b…`), else a page's name.
    let by_id = (!key.is_empty() && key.bytes().all(|b| b.is_ascii_digit())) || key.strip_prefix('b').is_some_and(crate::files::is_id);
    let filter = if by_id { doc! { "_id": &key } } else { doc! { "username": key.to_lowercase() } };
    let Ok(Some(u)) = db.collection::<Document>("user").find_one(filter).await else { return Reply::error(404, "no such user") };
    let Ok(id) = u.get_str("_id") else { return Reply::error(404, "no such user") };
    let mut j = crate::auth::user_json(id, &u);
    if !u.get_bool("bot").unwrap_or(false) {
        j["discord"] = serde_json::json!(format!("https://discord.com/users/{id}"));
    }
    j["joined"] = serde_json::json!(u.get_datetime("joined").ok().map(|d| d.timestamp_millis()));
    // Their rights, to them and to whoever gives rights only; which of
    // them the asker gives and takes (`User::settable`).
    let them = of(id, &u);
    if let Some(me) = user(req).await.filter(|me| me.sees_rights_of(id)) {
        j["rights"] = serde_json::json!(them.rights());
        j["superadmin"] = serde_json::json!(them.superadmin);
        j["settable"] = serde_json::json!(me.settable(&them));
    }
    Reply::json(200, j.to_string())
}

/// GET /api/users/search?q=… (signed in): users whose name or Discord
/// name starts so (the editor's `@`); ten at most.
pub async fn search(req: &Req) -> Reply {
    use futures_util::TryStreamExt;
    if user(req).await.is_none() {
        return Reply::error(401, "sign in");
    }
    let Some(db) = crate::db() else { return Reply::json(200, "[]".into()) };
    let q: String = req.query("q").unwrap_or_default().trim().chars().take(32).collect();
    let re: String = q.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { format!("\\{c}") }).collect();
    let filter = if q.is_empty() {
        doc! {}
    } else {
        let r = doc! { "$regex": format!("^{re}"), "$options": "i" };
        doc! { "$or": [{ "username": r.clone() }, { "global_name": r }] }
    };
    let list: Vec<Document> = match db.collection::<Document>("user").find(filter).sort(doc! { "seen": -1 }).limit(10).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let v: Vec<serde_json::Value> = list
        .iter()
        .filter_map(|u| {
            let id = u.get_str("_id").ok()?;
            Some(crate::auth::user_json(id, u))
        })
        .collect();
    Reply::json(200, serde_json::Value::Array(v).to_string())
}
