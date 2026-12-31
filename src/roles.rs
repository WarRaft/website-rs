//! Who may do what: rights, each an action. Anyone signed in posts,
//! edits and deletes their own posts, proposes changes to others'
//! (proposals.rs); the rest is by rights.
//!
//! Rights are given by tokens (`grant`): a record of whom, which right,
//! who gave it, when, until when (or for good). A token is never changed:
//! it's given, and it's taken back (`revoked`, kept) or runs out. A user
//! has as many as they're given; their rights are those of their tokens
//! in force. Anyone gives tokens of the rights they have themselves, and
//! takes back those they gave; anyone takes a right off themselves (their
//! tokens of it, whoever gave them); the one role, superadmin
//! (`superadmin: true` in their `user`, set only in the database by hand),
//! gives any right (to themselves too) and takes back any token. A token
//! stays when its giver's are taken back. Who has which rights, and every
//! token, are public.

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc};

#[derive(Clone, Copy, PartialEq)]
pub enum Right {
    /// Delete anyone's post.
    DeletePosts,
    /// The site's tags: their names, spellings, merging, deleting.
    Tags,
    /// Posts' tags: proposals of tags to anyone's post decided.
    PostTags,
    /// Files: anyone's deleted, marked not counted in the limit.
    Files,
    /// The upload limits.
    Limits,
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
    /// Models' previews made and sent (previews.rs).
    Previews,
    /// What only maps have (map_files.rs) all seen, posts made of it.
    MapFiles,
}

/// Every right and its name (the pages', the database's).
pub const RIGHTS: &[(Right, &str)] = &[(Right::DeletePosts, "delete_posts"), (Right::Tags, "tags"), (Right::PostTags, "post_tags"), (Right::Authors, "authors"), (Right::Files, "files"), (Right::Limits, "limits"), (Right::Translations, "translations"), (Right::Edits, "edits"), (Right::GameFiles, "game_files"), (Right::Reports, "reports"), (Right::Previews, "previews"), (Right::MapFiles, "map_files")];

pub struct User {
    pub id: String,
    pub rights: Vec<String>,
    pub superadmin: bool,
    /// Signed in by an assistant's token (oauth.rs): gives no tokens.
    pub assistant: bool,
}

impl User {
    /// (Complaints and maps' files: any superadmin's too, with no token of it.)
    pub fn can(&self, right: Right) -> bool {
        (self.superadmin && matches!(right, Right::Reports | Right::MapFiles)) || RIGHTS.iter().any(|(r, n)| *r == right && self.rights.iter().any(|h| h == n))
    }

    /// Their rights' names, for the pages.
    pub fn rights(&self) -> Vec<&'static str> {
        RIGHTS.iter().filter(|(r, _)| self.can(*r)).map(|(_, n)| *n).collect()
    }

    /// Which rights they give in a token: a superadmin any, anyone else
    /// those they have; an assistant none.
    pub fn giveable(&self) -> Vec<&'static str> {
        match (self.assistant, self.superadmin) {
            (true, _) => Vec::new(),
            (false, true) => RIGHTS.iter().map(|(_, n)| *n).collect(),
            (false, false) => self.rights(),
        }
    }
}

/// A token in force: not taken back, not run out.
fn in_force() -> Document {
    doc! { "revoked": { "$exists": false }, "$or": [{ "expires": null }, { "expires": { "$gt": mongodb::bson::DateTime::now() } }] }
}

fn grants() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection::<Document>("grant"))
}

/// The rights of each of `ids`: those of their tokens in force, in
/// [`RIGHTS`]' order.
pub async fn rights_of(ids: &[&str]) -> std::collections::HashMap<String, Vec<String>> {
    use futures_util::TryStreamExt;
    let mut out: std::collections::HashMap<String, Vec<String>> = ids.iter().map(|i| (i.to_string(), Vec::new())).collect();
    let Some(g) = grants() else { return out };
    let mut filter = in_force();
    filter.insert("to", doc! { "$in": ids });
    let list: Vec<Document> = match g.find(filter).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return out,
    };
    for t in list {
        let (Ok(to), Ok(r)) = (t.get_str("to"), t.get_str("right")) else { continue };
        let have = out.entry(to.to_string()).or_default();
        if !have.iter().any(|h| h == r) {
            have.push(r.to_string());
        }
    }
    for v in out.values_mut() {
        *v = RIGHTS.iter().map(|(_, n)| n.to_string()).filter(|n| v.contains(n)).collect();
    }
    out
}

/// A user's record read: their rights (their tokens'), whether they're
/// a superadmin.
pub async fn of(id: &str, u: &Document) -> User {
    User {
        id: id.to_string(),
        rights: rights_of(&[id]).await.remove(id).unwrap_or_default(),
        superadmin: u.get_bool("superadmin").unwrap_or(false),
        assistant: false,
    }
}

/// The rights a user may give an assistant's token (oauth.rs): those of
/// posts' content, and complaints (read; a post's files closed, opened
/// again). Not those over people and the site (files, limits,
/// rights), nor a superadmin's: what a post's text might talk an
/// assistant into, those would let it do.
pub const GRANTABLE: &[&str] = &["tags", "post_tags", "authors", "edits", "translations", "delete_posts", "reports"];

/// `asked` of the rights a token may be given, each once, in their order.
pub fn grantable(asked: &[String]) -> Vec<String> {
    GRANTABLE.iter().filter(|g| asked.iter().any(|a| a == *g)).map(|g| g.to_string()).collect()
}

/// Who has `right`: by a token in force, or a superadmin (the way
/// [`User::can`] says it).
pub async fn holders(right: Right) -> Vec<String> {
    let (Some(g), Some((_, name))) = (grants(), RIGHTS.iter().find(|(r, _)| *r == right)) else { return Vec::new() };
    let mut f = in_force();
    f.insert("right", *name);
    let mut ids = g.distinct("to", f).await.unwrap_or_default();
    if right == Right::Reports
        && let Some(db) = crate::db()
    {
        ids.extend(db.collection::<Document>("user").distinct("_id", doc! { "superadmin": true }).await.unwrap_or_default());
    }
    let mut ids: Vec<String> = ids.iter().filter_map(|b| b.as_str().map(String::from)).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// The user signed in, with their rights. By an assistant's token
/// (oauth.rs) only those its user gave it (and has: [`GRANTABLE`] ones),
/// never a superadmin's: what a post's text might talk an assistant
/// into, the rest would let it do (a bot's given ones aside: given to it).
pub async fn user(req: &Req) -> Option<User> {
    let c = crate::auth::caller(req).await?;
    let u = crate::db()?.collection::<Document>("user").find_one(doc! { "_id": &c.id }).await.ok()??;
    let mut who = of(&c.id, &u).await;
    if c.assistant && !u.get_bool("bot").unwrap_or(false) {
        let given = grantable(&c.granted);
        who.rights.retain(|r| given.contains(r));
        who.superadmin = false;
        who.assistant = true;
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

/// What a user is found by on /users besides a name: each right's name
/// (those with a token of it in force), `superadmin`, `bot`; several
/// narrow it (all of them).
async fn tag_filter(tag: &str) -> Option<Document> {
    match tag {
        "superadmin" => Some(doc! { "superadmin": true }),
        "bot" => Some(doc! { "bot": true }),
        t if RIGHTS.iter().any(|(_, n)| *n == t) => {
            let mut f = in_force();
            f.insert("right", t);
            let ids = match grants() {
                Some(g) => g.distinct("to", f).await.unwrap_or_default(),
                None => Vec::new(),
            };
            Some(doc! { "_id": { "$in": ids } })
        }
        _ => None,
    }
}

/// GET /api/users?q=…&has=a,b&skip=n (anyone): the users, the newest
/// first, 50 at a time: `q` in their name or Discord name, `has` all those
/// tags ([`tag_filter`]). With them the tags the found have besides, how
/// many each (narrowing by one more finds that many), and whether there
/// are more.
pub async fn list(req: &Req) -> Reply {
    use futures_util::TryStreamExt;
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
        match tag_filter(t).await {
            Some(f) => all.push(f),
            None => return Reply::error(400, &format!("no tag {t}")),
        }
    }
    // Left out (`not=a,b`): those with any of them.
    let not: Vec<String> = req.query("not").unwrap_or_default().split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect();
    for t in &not {
        match tag_filter(t).await {
            Some(f) => all.push(doc! { "$nor": [f] }),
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
    let ids: Vec<&str> = found.iter().take(50).filter_map(|u| u.get_str("_id").ok()).collect();
    let rights = rights_of(&ids).await;
    let v: Vec<serde_json::Value> = found
        .iter()
        .take(50)
        .filter_map(|u| {
            let id = u.get_str("_id").ok()?;
            let mut j = crate::auth::user_json(id, u);
            j["rights"] = serde_json::json!(rights.get(id).cloned().unwrap_or_default());
            j["superadmin"] = serde_json::json!(u.get_bool("superadmin").unwrap_or(false));
            j["joined"] = serde_json::json!(u.get_datetime("joined").ok().map(|d| d.timestamp_millis()));
            Some(j)
        })
        .collect();
    // The tags to narrow by: those some of the found have.
    let mut tags = Vec::new();
    for t in RIGHTS.iter().map(|(_, n)| *n).chain(["superadmin", "bot"]) {
        if has.iter().chain(&not).any(|h| h == t) {
            continue;
        }
        let n = users.count_documents(filter(tag_filter(t).await)).await.unwrap_or(0);
        if n > 0 {
            tags.push(serde_json::json!({ "id": t, "count": n }));
        }
    }
    Reply::json(200, serde_json::json!({ "users": v, "tags": tags, "more": more }).to_string())
}

/// The users `ids` as the pages name them (id, name, avatar …).
async fn named(ids: Vec<&str>) -> std::collections::HashMap<String, serde_json::Value> {
    use futures_util::TryStreamExt;
    let mut names = std::collections::HashMap::new();
    let Some(db) = crate::db() else { return names };
    if let Ok(cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": ids } }).await {
        for u in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = u.get_str("_id") {
                names.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    names
}

/// GET /api/users/<id>/grants (anyone): the tokens given to a user, the
/// newest first, those taken back or run out too: its right, who gave
/// it and when, until when, who took it back and when, whether it's in
/// force and whether the asker takes it back.
pub async fn grants_of(req: &Req, id: &str) -> Reply {
    use futures_util::TryStreamExt;
    let Some(g) = grants() else { return Reply::json(200, "[]".into()) };
    let list: Vec<Document> = match g.find(doc! { "to": id }).sort(doc! { "at": -1 }).limit(500).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let me = user(req).await;
    let mut ids: Vec<&str> = list.iter().flat_map(|t| [t.get_str("by").ok(), t.get_document("revoked").ok().and_then(|r| r.get_str("by").ok())]).flatten().collect();
    ids.sort();
    ids.dedup();
    let names = named(ids).await;
    let who = |id: Option<&str>| id.map(|i| names.get(i).cloned().unwrap_or(serde_json::json!({ "id": i, "name": "?" })));
    let now = mongodb::bson::DateTime::now();
    let ms = |t: &Document, k: &str| t.get_datetime(k).ok().map(|d| d.timestamp_millis());
    let v: Vec<serde_json::Value> = list
        .iter()
        .map(|t| {
            let revoked = t.get_document("revoked").ok();
            let expires = t.get_datetime("expires").ok();
            let by = t.get_str("by").ok();
            let force = revoked.is_none() && expires.is_none_or(|e| *e > now);
            serde_json::json!({
                "id": t.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                "right": t.get_str("right").unwrap_or_default(),
                "by": who(by),
                "at": ms(t, "at"),
                "expires": expires.map(|d| d.timestamp_millis()),
                "revoked": revoked.map(|r| serde_json::json!({ "by": who(r.get_str("by").ok()), "at": ms(r, "at") })),
                "in_force": force,
                "revocable": revoked.is_none() && me.as_ref().is_some_and(|m| m.revokes(id, by)),
            })
        })
        .collect();
    Reply::json(200, serde_json::Value::Array(v).to_string())
}

/// POST /api/users/<id>/grants (JSON `{rights, expires}`: ms, or null
/// for good): a token given of each right, all until the same time; only
/// rights the giver gives ([`User::giveable`]), checked all before any is
/// given. Their ids.
pub async fn grant(req: &Req, id: &str) -> Reply {
    #[derive(serde::Deserialize)]
    struct Ask {
        rights: Vec<String>,
        expires: Option<i64>,
    }
    let Some(me) = user(req).await else { return Reply::error(401, "sign in") };
    let Ok(ask) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "{rights, expires}") };
    if let Some(bad) = ask.rights.iter().find(|r| !RIGHTS.iter().any(|(_, n)| n == r)) {
        return Reply::error(400, &format!("no right {bad}"));
    }
    // Each once, in their order.
    let rights: Vec<&str> = RIGHTS.iter().map(|(_, n)| *n).filter(|n| ask.rights.iter().any(|w| w == n)).collect();
    if rights.is_empty() {
        return Reply::error(400, "no rights");
    }
    let mine = me.giveable();
    if let Some(bad) = rights.iter().find(|r| !mine.contains(r)) {
        return Reply::error(403, &format!("{bad}: only the rights one has oneself are given"));
    }
    let now = mongodb::bson::DateTime::now();
    let expires = match ask.expires {
        Some(ms) if ms <= now.timestamp_millis() => return Reply::error(400, "it runs out in the past"),
        Some(ms) => Bson::DateTime(mongodb::bson::DateTime::from_millis(ms)),
        None => Bson::Null,
    };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    if !matches!(db.collection::<Document>("user").count_documents(doc! { "_id": id }).await, Ok(1)) {
        return Reply::error(404, "no such user");
    }
    let made: Vec<Document> = rights.iter().map(|r| doc! { "_id": mongodb::bson::oid::ObjectId::new(), "to": id, "right": r, "by": &me.id, "at": now, "expires": expires.clone() }).collect();
    let ids: Vec<String> = made.iter().filter_map(|t| t.get_object_id("_id").ok()).map(|o| o.to_hex()).collect();
    match db.collection::<Document>("grant").insert_many(made).await {
        Ok(_) => Reply::json(200, serde_json::json!({ "ids": ids }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// What of `to`'s tokens `me` takes back: a superadmin's any, one's own
/// (taking a right off oneself) any, else those they gave; never an
/// assistant's.
fn revocable_filter(me: &User, to: Option<&str>) -> Option<Document> {
    if me.assistant {
        return None;
    }
    let mut f = doc! { "revoked": { "$exists": false } };
    if !me.superadmin && to != Some(me.id.as_str()) {
        f.insert("$or", vec![doc! { "by": &me.id }, doc! { "to": &me.id }]);
    }
    Some(f)
}

impl User {
    /// Whether they take back a token to `to` given by `by`.
    fn revokes(&self, to: &str, by: Option<&str>) -> bool {
        !self.assistant && (self.superadmin || self.id == to || by == Some(self.id.as_str()))
    }
}

/// DELETE /api/grants/<id>: a token taken back (kept, `revoked`): by its
/// giver, its holder, or a superadmin.
pub async fn revoke(req: &Req, id: &str) -> Reply {
    let Some(me) = user(req).await else { return Reply::error(401, "sign in") };
    let Some(mut filter) = revocable_filter(&me, None) else { return Reply::error(403, "not by an assistant") };
    let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(id) else { return Reply::error(404, "no such token") };
    let Some(g) = grants() else { return Reply::error(503, "no database") };
    filter.insert("_id", oid);
    match g.update_one(filter, doc! { "$set": { "revoked": { "by": &me.id, "at": mongodb::bson::DateTime::now() } } }).await {
        Ok(r) if r.matched_count == 1 => Reply::json(200, "null".into()),
        Ok(_) => Reply::error(404, "no such token of yours in force"),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// DELETE /api/users/<id>/grants/<right>: a right taken off a user: the
/// tokens of it in force the asker takes back (theirs; all of them, off
/// oneself or by a superadmin). Whether the user has it still (others'
/// tokens) and how many were taken back.
pub async fn take(req: &Req, id: &str, right: &str) -> Reply {
    let Some(me) = user(req).await else { return Reply::error(401, "sign in") };
    let Some(mut filter) = revocable_filter(&me, Some(id)) else { return Reply::error(403, "not by an assistant") };
    let Some(g) = grants() else { return Reply::error(503, "no database") };
    filter.insert("to", id);
    filter.insert("right", right);
    let mut f = in_force();
    f.extend(filter);
    let n = match g.update_many(f, doc! { "$set": { "revoked": { "by": &me.id, "at": mongodb::bson::DateTime::now() } } }).await {
        Ok(r) => r.modified_count,
        Err(_) => return Reply::error(500, "the database"),
    };
    let still = rights_of(&[id]).await.remove(id).unwrap_or_default().iter().any(|r| r == right);
    if n == 0 && still {
        return Reply::error(403, "the tokens of it were given by others");
    }
    Reply::json(200, serde_json::json!({ "taken": n, "still": still }).to_string())
}

/// At start: tokens' indexes; the rights users had in their records
/// (before tokens) made a token each right, given by no one (`by` null).
pub async fn start() {
    use futures_util::TryStreamExt;
    let (Some(db), Some(g)) = (crate::db(), grants()) else { return };
    let _ = g.create_index(mongodb::IndexModel::builder().keys(doc! { "to": 1, "at": -1 }).build()).await;
    let _ = g.create_index(mongodb::IndexModel::builder().keys(doc! { "right": 1 }).build()).await;
    let users = db.collection::<Document>("user");
    let had: Vec<Document> = match users.find(doc! { "rights": { "$exists": true } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return,
    };
    for u in had {
        let Ok(id) = u.get_str("_id") else { continue };
        let rights: Vec<&str> = RIGHTS.iter().map(|(_, n)| *n).filter(|n| u.get_array("rights").is_ok_and(|a| a.iter().any(|r| r.as_str() == Some(n)))).collect();
        let made: Vec<Document> = rights.iter().map(|r| doc! { "to": id, "right": r, "by": Bson::Null, "at": mongodb::bson::DateTime::now(), "expires": Bson::Null }).collect();
        if !made.is_empty() && g.insert_many(made).await.is_err() {
            continue;
        }
        let _ = users.update_one(doc! { "_id": id }, doc! { "$unset": { "rights": "" } }).await;
        println!("[rights] {id}: {rights:?} made a token");
    }
    // The mark of a step done once (2026-12-09, `tags` parted into itself
    // and `post_tags`), which nothing reads any more.
    let _ = g.update_many(doc! { "split": { "$exists": true } }, doc! { "$unset": { "split": "" } }).await;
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
    // Their rights (public), and which the asker gives them in a token.
    let them = of(id, &u).await;
    j["rights"] = serde_json::json!(them.rights());
    j["superadmin"] = serde_json::json!(them.superadmin);
    j["giveable"] = serde_json::json!(user(req).await.map(|me| me.giveable()).unwrap_or_default());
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
