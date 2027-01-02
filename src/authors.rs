//! Authors. A post says who made it in `<author>`s, a name each: any
//! text, kept as written (`<author>Мой кот Василий</author>`; the post's
//! `credits`, their keys `credit_keys`: trimmed, spaces one, lowercase).
//! The site's users they name write the post with its poster (`writers`).
//!
//! Who that is lives apart, in the table `author`: a person, the names
//! posts give them (`keys`: an alias belongs to one person only) and
//! their profiles. Kept is what names them, never a link: a Hive Workshop
//! member's number (from any of its links, `…/members/johnwar.264426/`,
//! `…/members/264426/`), XGM's name (`xgm.guru/user/<name>`), an e-mail
//! (to write to them: no sign-up anywhere), their own site (a studio's:
//! its address as it is), this site's user (their Discord id: names change). Links are made from it when shown, so a
//! site changing its links changes nothing here.
//!
//! The table is edited apart from posts (`PUT /api/authors/<name>`): by
//! whoever has the right `Authors`, and by the site's user a record names
//! (theirs, all but who they are). A name no record has is an author all
//! the same: found, listed, its works shown.

use crate::http::{Reply, Req};
use crate::roles::Right;
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use serde::Deserialize;
use serde_json::{Value, json};

const NAME_MAX: usize = 100;
const NAMES_MAX: usize = 20;

fn authors() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("author"))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// A name's key: trimmed, its spaces one, lowercase.
pub fn key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A Hive Workshop member's number: from a link to their page (any form)
/// or the number itself.
pub fn hive(s: &str) -> Option<i64> {
    let s = s.trim();
    let part = match s.find("hiveworkshop.com/members/") {
        Some(at) => s[at + "hiveworkshop.com/members/".len()..].split(['/', '?', '#']).next()?,
        None => s,
    };
    let number = part.rsplit_once('.').map_or(part, |(_, d)| d);
    number.parse().ok().filter(|n| *n > 0)
}

/// An XGM user's name: from a link to their page, or the name itself.
pub fn xgm(s: &str) -> Option<String> {
    let s = s.trim();
    let name = match s.find("xgm.guru/user/") {
        // (As the link has it: `+` a space, others percent-encoded.)
        Some(at) => return xgm_name(&from_path(&s[at + "xgm.guru/user/".len()..].split(['/', '?', '#']).next()?.replace('+', " "))),
        None if !s.contains(['/', ' ']) => s,
        None => return None,
    };
    xgm_name(name)
}

fn xgm_name(name: &str) -> Option<String> {
    (!name.is_empty() && name.chars().count() <= 64).then(|| name.to_string())
}

/// Their own site: its address (http, https; none said: https).
pub fn site(s: &str) -> Option<String> {
    let s = s.trim();
    let s = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let ok = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.chars().all(|c| c.is_alphanumeric() || ".-:".contains(c));
    (ok && s.len() <= 200 && !s.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>".contains(c))).then_some(s)
}

/// An e-mail (`mailto:` taken off), lowercased.
pub fn email(s: &str) -> Option<String> {
    let w = s.trim().strip_prefix("mailto:").unwrap_or(s.trim());
    let (user, host) = w.split_once('@')?;
    let ok = !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && w.len() <= 254 && !w.contains([' ', '/', ':']) && !host.contains('@');
    ok.then(|| w.to_lowercase())
}

/// This site's user: `@name`, `<@id>`, a link to their page (`…/u/<x>`),
/// or the name or id itself: `id:<id>` or `name:<name>`.
pub fn site_user(s: &str) -> Option<String> {
    let w = s.trim();
    if let Some(id) = w.strip_prefix("<@").and_then(|r| r.strip_suffix('>')).map(|r| r.trim_start_matches('!')) {
        return (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then(|| format!("id:{id}"));
    }
    let k = match (w.strip_prefix('@'), w.find("/u/")) {
        (Some(n), _) => n,
        (None, Some(at)) => w[at + 3..].split(['/', '?', '#']).next()?,
        (None, None) => w,
    };
    // A bot's name has `-` (bots.rs `username`: claude-bot).
    let ok = (2..=32).contains(&k.chars().count()) && k.chars().all(|c| c.is_alphanumeric() || "_.-".contains(c));
    ok.then(|| if k.bytes().all(|b| b.is_ascii_digit()) { format!("id:{k}") } else { format!("name:{}", k.to_lowercase()) })
}

/// A site user written so (`site_user`): their Discord id, if they're here.
async fn resolve_user(s: &str) -> Option<String> {
    let filter = match s.split_once(':')? {
        ("id", id) => doc! { "_id": id },
        (_, name) => doc! { "username": name },
    };
    let u = crate::db()?.collection::<Document>("user").find_one(filter).await.ok()??;
    u.get_str("_id").ok().map(String::from)
}

/// How many posts credit each name key.
async fn counts(filter: Document) -> Vec<(String, String, u64)> {
    let Some(c) = posts() else { return Vec::new() };
    let mut m = doc! { "credit_keys": { "$exists": true } };
    m.extend(filter.clone());
    // Each name of a post apart (the name as written beside its key).
    let pipeline = [
        doc! { "$match": m },
        doc! { "$sort": { "_id": -1 } },
        doc! { "$unwind": { "path": "$credit_keys", "includeArrayIndex": "i" } },
        doc! { "$match": filter },
        doc! { "$group": { "_id": "$credit_keys", "name": { "$first": { "$arrayElemAt": ["$credits", "$i"] } }, "n": { "$sum": 1 } } },
        doc! { "$limit": 500 },
    ];
    let Ok(cur) = c.aggregate(pipeline).await else { return Vec::new() };
    cur.try_collect::<Vec<_>>()
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(|d| Some((d.get_str("_id").ok()?.to_string(), d.get_str("name").ok()?.to_string(), d.get_i32("n").map(|n| n as u64).unwrap_or(0))))
        .collect()
}

/// An author as the pages show them: the name, its names, the profiles'
/// links, how many posts.
fn json(name: &str, a: Option<&Document>, posts: u64) -> Value {
    let get = |k: &str| a.and_then(|a| a.get_str(k).ok());
    json!({
        "name": a.and_then(|a| a.get_str("name").ok()).unwrap_or(name),
        "names": a.and_then(|a| a.get_array("names").ok()).map(|n| n.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_else(|| vec![name]),
        "hive": a.and_then(|a| a.get_i64("hive").ok()).map(|n| format!("https://www.hiveworkshop.com/members/{n}/")),
        "xgm": get("xgm").map(|x| format!("https://xgm.guru/user/{}", form_urlencoded::byte_serialize(x.as_bytes()).collect::<String>())),
        "email": get("email"),
        "site": get("site"),
        // This site's user: their page (by the id: names change).
        "user": get("user"),
        "linked": a.is_some(),
        "posts": posts,
    })
}

/// GET /api/authors?q=<part of a name>: authors whose names have it, the
/// table's and the names posts give alike (most works first; 50).
pub async fn search(req: &Req) -> Reply {
    let Some(c) = authors() else { return Reply::error(503, "no database") };
    let q = req.query("q").map(|q| key(&q)).filter(|q| !q.is_empty());
    let like = q.as_ref().map(|q| {
        let escaped: String = q.chars().flat_map(|ch| if "\\^$.|?*+()[]{}".contains(ch) { vec!['\\', ch] } else { vec![ch] }).collect();
        doc! { "$regex": escaped }
    });
    let records: Vec<Document> = match c.find(like.clone().map(|r| doc! { "keys": r }).unwrap_or_default()).limit(200).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    // Credited names: those the search finds, and every name of the records found.
    let mut keys: Vec<Bson> = records.iter().flat_map(|a| a.get_array("keys").cloned().unwrap_or_default()).collect();
    keys.dedup();
    let mut groups = counts(match like {
        Some(r) => doc! { "$or": [{ "credit_keys": r }, { "credit_keys": { "$in": &keys } }] },
        None => doc! {},
    })
    .await;
    let mut out: Vec<(u64, Value)> = Vec::new();
    for a in &records {
        let names: Vec<&str> = a.get_array("keys").map(|k| k.iter().filter_map(Bson::as_str).collect()).unwrap_or_default();
        let n: u64 = groups.iter().filter(|g| names.contains(&g.0.as_str())).map(|g| g.2).sum();
        groups.retain(|g| !names.contains(&g.0.as_str()));
        out.push((n, json("", Some(a), n)));
    }
    // Names no record has: authors too.
    // (Any record with one of these would have been found by the same search.)
    for (_, name, n) in &groups {
        out.push((*n, json(name, None, *n)));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1["name"].as_str().unwrap_or("").to_lowercase().cmp(&b.1["name"].as_str().unwrap_or("").to_lowercase())));
    Reply::json(200, Value::Array(out.into_iter().take(50).map(|(_, v)| v).collect()).to_string())
}

/// A name as a path gives it (percent-encoded; a `+` is itself).
fn from_path(name: &str) -> String {
    form_urlencoded::parse(format!("v={}", name.replace('+', "%2B")).as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// The site's user a name is (the table's record of it says), if any.
pub async fn user_of(name: &str) -> Option<String> {
    record_of(&key(name)).await?.get_str("user").ok().filter(|u| !u.is_empty()).map(String::from)
}

/// Who writes a post: who posted it (first), and the site's users its
/// `<author>`s are (they edit it; anyone else proposes). Its poster
/// changes its authors as they like; an author only takes themselves
/// away (posts.rs `authors_kept`).
pub async fn writers(post: &Document) -> Vec<String> {
    let mut out: Vec<String> = post.get_str("author").ok().map(String::from).into_iter().collect();
    let keys: Vec<&str> = post.get_array("credit_keys").map(|a| a.iter().filter_map(Bson::as_str).collect()).unwrap_or_default();
    for k in keys {
        if let Some(u) = record_of(k).await.and_then(|a| a.get_str("user").ok().filter(|u| !u.is_empty()).map(String::from))
            && !out.contains(&u)
        {
            out.push(u);
        }
    }
    out
}

/// The record a name is in, if any.
async fn record_of(k: &str) -> Option<Document> {
    authors()?.find_one(doc! { "keys": k }).await.ok()?
}

/// The name keys a name's posts are found by: its record's, or itself.
pub async fn keys_of(name: &str) -> Vec<String> {
    let k = key(name);
    match record_of(&k).await {
        Some(a) => a.get_array("keys").map(|v| v.iter().filter_map(Bson::as_str).map(String::from).collect()).unwrap_or_default(),
        None => vec![k],
    }
}

/// Whether the user may edit this record (none: make one).
fn may_edit(user: &crate::roles::User, a: Option<&Document>) -> bool {
    user.can(Right::Authors) || a.is_some_and(|a| a.get_str("user") == Ok(user.id.as_str()))
}

/// GET /api/authors/<name>: an author by any of their names (the table's
/// record, or just the name posts give); whether the user may edit it.
pub async fn one(req: &Req, name: &str) -> Reply {
    let name = from_path(name);
    let k = key(&name);
    if k.is_empty() {
        return Reply::error(404, "no such author");
    }
    let a = record_of(&k).await;
    let keys = keys_of(&name).await;
    let n: u64 = counts(doc! { "credit_keys": { "$in": &keys } }).await.iter().map(|g| g.2).sum();
    if a.is_none() && n == 0 {
        return Reply::error(404, "no such author");
    }
    // The name as posts write it, when there's no record.
    let shown = match &a {
        Some(_) => name.clone(),
        None => counts(doc! { "credit_keys": &k }).await.first().map(|g| g.1.clone()).unwrap_or(name.clone()),
    };
    let mut v = json(&shown, a.as_ref(), n);
    let me = crate::roles::user(req).await;
    v["can_edit"] = json!(me.as_ref().is_some_and(|u| may_edit(u, a.as_ref())));
    Reply::json(200, v.to_string())
}

#[derive(Deserialize)]
struct Edit {
    /// The name shown, and all the names posts give them (one each).
    name: String,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    hive: String,
    #[serde(default)]
    xgm: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    site: String,
    #[serde(default)]
    user: String,
}

/// PUT /api/authors/<name> (JSON `{name, names, hive, xgm, email, site, user}`;
/// profiles as links or as themselves, empty: none): the record of the
/// author by that name made or changed. Its names may not be another's.
pub async fn edit(req: &Req, name: &str) -> Reply {
    let Some(me) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = authors() else { return Reply::error(503, "no database") };
    let Ok(e) = serde_json::from_slice::<Edit>(&req.body) else { return Reply::error(400, "not an author") };
    let name_in = from_path(name);
    let was = record_of(&key(&name_in)).await;
    if !may_edit(&me, was.as_ref()) {
        return Reply::error(403, "only an admin, or the author themselves");
    }
    let shown = e.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if shown.is_empty() || shown.chars().count() > NAME_MAX {
        return Reply::error(400, "a name, up to 100 characters");
    }
    // Its names: the one shown, the one it's opened by, those given.
    let mut names: Vec<String> = vec![shown.clone()];
    for n in e.names.iter().map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).chain([name_in.clone()]) {
        if !n.is_empty() && n.chars().count() <= NAME_MAX && !names.iter().any(|m| key(m) == key(&n)) {
            names.push(n);
        }
    }
    if names.len() > NAMES_MAX {
        return Reply::error(400, "up to 20 names");
    }
    let keys: Vec<String> = names.iter().map(|n| key(n)).collect();
    let id = was.as_ref().and_then(|a| a.get_object_id("_id").ok()).unwrap_or_else(ObjectId::new);
    if let Ok(Some(other)) = c.find_one(doc! { "keys": { "$in": &keys }, "_id": { "$ne": id } }).await {
        return Reply::error(409, &format!("a name is another author's: {}", other.get_str("name").unwrap_or("?")));
    }
    let mut set = doc! { "name": &shown, "names": &names, "keys": &keys };
    let mut unset = doc! {};
    let field = |k: &str, given: &str, v: Option<Bson>, set: &mut Document, unset: &mut Document| -> Result<(), Reply> {
        match (given.trim().is_empty(), v) {
            (true, _) => {
                unset.insert(k, "");
                Ok(())
            }
            (false, Some(v)) => {
                set.insert(k, v);
                Ok(())
            }
            (false, None) => Err(Reply::error(400, &format!("{k}: not understood"))),
        }
    };
    if let Err(r) = field("hive", &e.hive, hive(&e.hive).map(Bson::Int64), &mut set, &mut unset) {
        return r;
    }
    if let Err(r) = field("xgm", &e.xgm, xgm(&e.xgm).map(Bson::String), &mut set, &mut unset) {
        return r;
    }
    if let Err(r) = field("email", &e.email, email(&e.email).map(Bson::String), &mut set, &mut unset) {
        return r;
    }
    if let Err(r) = field("site", &e.site, site(&e.site).map(Bson::String), &mut set, &mut unset) {
        return r;
    }
    // Who they are on this site: only the right sets it (a user can't make
    // themselves someone).
    if me.can(Right::Authors) {
        let user = match e.user.trim() {
            "" => None,
            u => match site_user(u) {
                Some(s) => match resolve_user(&s).await {
                    Some(id) => Some(id),
                    None => return Reply::error(400, "user: no such user on the site"),
                },
                None => return Reply::error(400, "user: not understood"),
            },
        };
        if let Err(r) = field("user", &e.user, user.map(Bson::String), &mut set, &mut unset) {
            return r;
        }
    }
    let mut update = doc! { "$set": set };
    if !unset.is_empty() {
        update.insert("$unset", unset);
    }
    match c.update_one(doc! { "_id": id }, update).upsert(true).await {
        Ok(_) => {
            // Their posts counted as their page counts them.
            let keys = keys_of(&shown).await;
            let n: u64 = counts(doc! { "credit_keys": { "$in": &keys } }).await.iter().map(|g| g.2).sum();
            Reply::json(200, json("", record_of(&key(&shown)).await.as_ref(), n).to_string())
        }
        Err(_) => Reply::error(409, "a name or a profile is another author's"),
    }
}

/// The indexes: a name one author's, a profile one author's.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("author");
    let unique = |k: &str| mongodb::options::IndexOptions::builder().unique(true).partial_filter_expression(doc! { k: { "$exists": true } }).build();
    for k in ["keys", "hive", "xgm", "email", "site", "user"] {
        c.create_index(mongodb::IndexModel::builder().keys(doc! { k: 1 }).options(unique(k)).build()).await?;
    }
    let posts = db.collection::<Document>("post");
    // A post had one author (`credit`, `credit_key`): its list now.
    posts.update_many(doc! { "credit": { "$type": "string" } }, vec![doc! { "$set": { "credits": ["$credit"], "credit_keys": ["$credit_key"] } }, doc! { "$unset": ["credit", "credit_key"] }]).await?;
    let _ = posts.drop_index("credit_key_1__id_-1").await;
    posts.create_index(mongodb::IndexModel::builder().keys(doc! { "credit_keys": 1, "_id": -1 }).build()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_from_links_or_themselves() {
        assert_eq!(hive("https://www.hiveworkshop.com/members/johnwar.264426/"), Some(264426));
        assert_eq!(hive("https://www.hiveworkshop.com/members/264426/"), Some(264426));
        assert_eq!(hive("264426"), Some(264426));
        assert_eq!(xgm("https://xgm.guru/user/nazarpunk"), Some("nazarpunk".into()));
        assert_eq!(xgm("nazarpunk"), Some("nazarpunk".into()));
        assert_eq!(xgm("https://xgm.guru/user/%D0%9C%D0%B5%D0%B4%D0%B2%D0%B5%D0%B4%D1%8C"), Some("Медведь".into()));
        assert_eq!(xgm("https://xgm.guru/user/Relic+Entertainment"), Some("Relic Entertainment".into()));
        assert_eq!(site("www.relic.com").as_deref(), Some("https://www.relic.com"));
        assert_eq!(site(" https://www.blizzard.com/ ").as_deref(), Some("https://www.blizzard.com/"));
        for bad in ["", "blizzard", "javascript://a.b", "ftp://a.b", "https://a.b/ c", "https://a.b/\">", "https://me@a.b/"] {
            assert_eq!(site(bad), None, "{bad}");
        }
        assert_eq!(email("mailto:John@Example.com"), Some("john@example.com".into()));
        assert_eq!(email("@nazarpunk"), None);
        assert_eq!(site_user("@NazarPunk").as_deref(), Some("name:nazarpunk"));
        assert_eq!(site_user("<@466179529573138440>").as_deref(), Some("id:466179529573138440"));
        assert_eq!(site_user("https://warraft.org/u/nazarpunk").as_deref(), Some("name:nazarpunk"));
        assert_eq!(site_user("@claude-bot").as_deref(), Some("name:claude-bot"));
        assert_eq!(key("  Мой   кот Василий "), "мой кот василий");
    }
}
