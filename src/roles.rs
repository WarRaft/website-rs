//! Who may do what: a user's roles (`roles` in their `user`), each a set
//! of rights. Anyone signed in posts and deletes their own posts; the
//! rest is by roles. `superadmin` is given only in the database (by
//! hand): it gives the other roles on the site.

use crate::http::{Reply, Req};
use mongodb::bson::{Bson, Document, doc};

#[derive(Clone, Copy, PartialEq)]
pub enum Right {
    /// Delete anyone's post.
    DeletePosts,
    /// Tags' names, spellings, merging.
    Tags,
    /// Giving and taking `admin`.
    Roles,
    /// Files: anyone's deleted, marked not counted in the limit.
    Files,
    /// The upload limits.
    Limits,
    /// The authors' table: who a name is, their profiles.
    Authors,
}

/// The roles there are (what the site offers to give) and their rights.
pub const ROLES: &[(&str, &[Right])] = &[
    ("superadmin", &[Right::DeletePosts, Right::Tags, Right::Roles, Right::Files, Right::Limits, Right::Authors]),
    ("admin", &[Right::DeletePosts, Right::Tags, Right::Files, Right::Authors]),
];

/// The roles given on the site (not `superadmin`).
const GIVEN: &[&str] = &["admin"];

pub struct User {
    pub id: String,
    pub roles: Vec<String>,
}

impl User {
    pub fn can(&self, right: Right) -> bool {
        self.roles.iter().any(|r| ROLES.iter().any(|(name, rights)| name == r && rights.contains(&right)))
    }

    /// The rights' names, for the pages.
    pub fn rights(&self) -> Vec<&'static str> {
        [(Right::DeletePosts, "delete_posts"), (Right::Tags, "tags"), (Right::Roles, "roles"), (Right::Files, "files"), (Right::Limits, "limits"), (Right::Authors, "authors")].into_iter().filter(|(r, _)| self.can(*r)).map(|(_, n)| n).collect()
    }
}

fn roles_of(u: &Document) -> Vec<String> {
    u.get_array("roles").map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default()
}

/// The user signed in, with their roles.
pub async fn user(req: &Req) -> Option<User> {
    let id = crate::auth::user_id(req).await?;
    let u = crate::db()?.collection::<Document>("user").find_one(doc! { "_id": &id }).await.ok()??;
    Some(User { roles: roles_of(&u), id })
}

/// The signed-in user if they have `right`, else the reply saying no.
pub async fn need(req: &Req, right: Right) -> Result<User, Reply> {
    match user(req).await {
        None => Err(Reply::error(401, "sign in")),
        Some(u) if u.can(right) => Ok(u),
        Some(_) => Err(Reply::error(403, "not allowed")),
    }
}

/// GET /api/users (Roles): everyone, with their roles.
pub async fn list(req: &Req) -> Reply {
    if let Err(r) = need(req, Right::Roles).await {
        return r;
    }
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Reply::json(200, "[]".into()) };
    let list: Vec<Document> = match db.collection::<Document>("user").find(doc! {}).sort(doc! { "joined": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let v: Vec<serde_json::Value> = list
        .iter()
        .filter_map(|u| {
            let id = u.get_str("_id").ok()?;
            let mut j = crate::auth::user_json(id, u);
            j["roles"] = serde_json::json!(roles_of(u));
            Some(j)
        })
        .collect();
    Reply::json(200, serde_json::json!({ "users": v, "given": GIVEN }).to_string())
}

/// PUT /api/users/<id>/roles (Roles; JSON: the roles given on the site
/// the user is to have): `superadmin` neither given nor taken here.
pub async fn set(req: &Req, id: &str) -> Reply {
    if let Err(r) = need(req, Right::Roles).await {
        return r;
    }
    let Ok(want) = serde_json::from_slice::<Vec<String>>(&req.body) else { return Reply::error(400, "a list of roles") };
    if want.iter().any(|r| !GIVEN.contains(&r.as_str())) {
        return Reply::error(400, "only: admin");
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let users = db.collection::<Document>("user");
    let Ok(Some(u)) = users.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such user") };
    let mut roles: Vec<String> = roles_of(&u).into_iter().filter(|r| !GIVEN.contains(&r.as_str())).collect();
    roles.extend(want);
    roles.sort();
    roles.dedup();
    match users.update_one(doc! { "_id": id }, doc! { "$set": { "roles": &roles } }).await {
        Ok(_) => Reply::json(200, serde_json::json!(roles).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// GET /api/users/<id or Discord name> (anyone): a user's public page:
/// their name, avatar, Discord name and profile, when they came.
pub async fn one(_req: &Req, key: &str) -> Reply {
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let key: String = form_urlencoded::parse(format!("k={key}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default();
    let filter = if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) { doc! { "_id": &key } } else { doc! { "username": key.to_lowercase() } };
    let Ok(Some(u)) = db.collection::<Document>("user").find_one(filter).await else { return Reply::error(404, "no such user") };
    let Ok(id) = u.get_str("_id") else { return Reply::error(404, "no such user") };
    let mut j = crate::auth::user_json(id, &u);
    j["discord"] = serde_json::json!(format!("https://discord.com/users/{id}"));
    j["joined"] = serde_json::json!(u.get_datetime("joined").ok().map(|d| d.timestamp_millis()));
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
