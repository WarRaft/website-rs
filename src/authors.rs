//! Authors: who made what a post gives, not who posted it (`<author>`,
//! one each, as many as there are). Its first line the name, written as
//! wished (`<author>Мой кот Василий</author>`); the lines after it their
//! profiles, recognised by their links:
//!
//! - Hive Workshop: a member's page, any of its links
//!   (`hiveworkshop.com/members/johnwar.264426/`, `/members/264426/`):
//!   the number is what counts, kept and linked as `/members/<n>/`;
//! - XGM: `xgm.guru/user/<name>`;
//! - an e-mail: to write to them, nothing to sign up for anywhere;
//! - this site's user: `@name` (their Discord name), `<@id>`, or a link
//!   to their page (`…/u/<name or id>`).
//!
//! What's kept is what names them, never a link: Hive's number, XGM's
//! name, the e-mail, our user's Discord id (their name may change, the id
//! doesn't); the links are made from it when shown, so a site changing
//! its links (or the name in them) changes nothing here.
//!
//! A name alone (`Мой кот Василий`) is fine. One record an author
//! (`author`): the same profile is the same author, whatever the name in
//! that post (its names kept, all searched); without one the same name
//! (any case) is. A post keeps its authors (`authors`: id, the name as it
//! wrote it); `/api/authors?q=` finds them, a post list by `by=<id>`.

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use serde_json::{Value, json};

/// Authors a post may give.
pub const MAX: usize = 20;
const NAME_MAX: usize = 100;

fn authors() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("author"))
}

/// An `<author>` read.
#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    pub name: String,
    pub hive: Option<i64>,
    pub xgm: Option<String>,
    pub email: Option<String>,
    /// This site's user as written: a Discord id or name (`id:`/`name:`).
    pub site: Option<String>,
}

/// This site's user: `@name`, `<@id>`, `…/u/<name or id>`.
fn site_user(word: &str) -> Option<String> {
    let w = word.trim_matches([',', ';', '.']);
    if let Some(id) = w.strip_prefix("<@").and_then(|r| r.strip_suffix('>')).map(|r| r.trim_start_matches('!')) {
        return (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then(|| format!("id:{id}"));
    }
    let key = match w.strip_prefix('@') {
        Some(n) => n,
        None => {
            let at = w.find("/u/")?;
            // A path (/u/x) or this site's link (warraft.org/u/x), not another site's.
            if at > 0 && !w[..at].ends_with("warraft.org") {
                return None;
            }
            w[at + 3..].split(['/', '?', '#']).next()?
        }
    };
    let ok = (2..=32).contains(&key.chars().count()) && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    if !ok {
        return None;
    }
    Some(if key.bytes().all(|b| b.is_ascii_digit()) { format!("id:{key}") } else { format!("name:{}", key.to_lowercase()) })
}

/// A Hive Workshop member's number in a link to their page (and the name
/// in it, if it has one).
fn hive(word: &str) -> Option<(i64, Option<String>)> {
    let at = word.find("hiveworkshop.com/members/")? + "hiveworkshop.com/members/".len();
    let part = word[at..].split(['/', '?', '#']).next()?;
    let (name, number) = match part.rsplit_once('.') {
        Some((n, d)) => (Some(n.to_string()).filter(|n| !n.is_empty()), d),
        None => (None, part),
    };
    Some((number.parse().ok().filter(|n| *n > 0)?, name))
}

/// An XGM user's name in a link to their page.
fn xgm(word: &str) -> Option<String> {
    let at = word.find("xgm.guru/user/")? + "xgm.guru/user/".len();
    let name = word[at..].split(['/', '?', '#']).next()?;
    (!name.is_empty()).then(|| name.to_string())
}

/// An e-mail (`a@b.c`; `mailto:` taken off), lowercased.
fn email(word: &str) -> Option<String> {
    let w = word.strip_prefix("mailto:").unwrap_or(word).trim_matches(['<', '>', ',', ';']);
    let (user, host) = w.split_once('@')?;
    let ok = !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && w.len() <= 254 && !w.contains(['/', ':']) && !host.contains('@');
    ok.then(|| w.to_lowercase())
}

/// `<author>`'s text read: its profiles found anywhere in it (each word
/// that's one), the rest its name; no name: one from a profile.
pub fn parse(text: &str) -> Parsed {
    let mut p = Parsed::default();
    let mut hive_name = None;
    let mut name: Vec<&str> = Vec::new();
    for word in text.split_whitespace() {
        if let Some((n, hn)) = hive(word) {
            p.hive.get_or_insert(n);
            hive_name = hive_name.or(hn);
        } else if let Some(x) = xgm(word) {
            p.xgm.get_or_insert(x);
        } else if let Some(e) = email(word) {
            p.email.get_or_insert(e);
        } else if let Some(u) = site_user(word) {
            p.site.get_or_insert(u);
        } else {
            name.push(word);
        }
    }
    p.name = name.join(" ");
    if p.name.is_empty() {
        p.name = p.xgm.clone().or(hive_name).or_else(|| p.email.as_ref().and_then(|e| e.split('@').next().map(String::from))).unwrap_or_default();
    }
    p.name = p.name.chars().take(NAME_MAX).collect();
    p
}

/// This site's user an `<author>` names: their Discord id and name (none
/// if there's no such user).
async fn site_of(p: &Parsed) -> Option<(String, String)> {
    let s = p.site.as_deref()?;
    let filter = match s.split_once(':')? {
        ("id", id) => doc! { "_id": id },
        (_, name) => doc! { "username": name },
    };
    let u = crate::db()?.collection::<Document>("user").find_one(filter).await.ok()??;
    let id = u.get_str("_id").ok()?.to_string();
    let name = crate::auth::user_json(&id, &u)["name"].as_str().unwrap_or("").to_string();
    Some((id, name))
}

/// The author's record (found by a profile, else by the name; made if
/// there's none): its id, and the name the post gives (our user's when
/// it gives only them). Profiles it didn't have added, the name kept.
pub async fn record(p: &Parsed) -> Option<(ObjectId, String)> {
    let c = authors()?;
    let user = site_of(p).await;
    // Named only by our user: their name.
    let mut p_name = p.name.clone();
    if p_name.is_empty() {
        p_name = user.as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
    }
    if p_name.is_empty() {
        return None;
    }
    let p = &Parsed { name: p_name, hive: p.hive, xgm: p.xgm.clone(), email: p.email.clone(), site: None };
    let key = p.name.to_lowercase();
    let mut by: Vec<Document> = Vec::new();
    if let Some((id, _)) = &user {
        by.push(doc! { "user": id });
    }
    if let Some(h) = p.hive {
        by.push(doc! { "hive": h });
    }
    if let Some(x) = &p.xgm {
        by.push(doc! { "xgm_key": x.to_lowercase() });
    }
    if let Some(e) = &p.email {
        by.push(doc! { "email": e });
    }
    // Its profiles; else the name, on a record whose profiles don't say
    // it's someone else.
    let mut found = if by.is_empty() { None } else { c.find_one(doc! { "$or": &by }).await.ok()? };
    if found.is_none() && !key.is_empty() {
        let mut f = doc! { "keys": &key };
        if let Some(h) = p.hive {
            f.insert("hive", doc! { "$in": [Bson::Null, Bson::Int64(h)] });
        }
        if let Some(x) = &p.xgm {
            f.insert("xgm_key", doc! { "$in": [Bson::Null, Bson::String(x.to_lowercase())] });
        }
        if let Some(e) = &p.email {
            f.insert("email", doc! { "$in": [Bson::Null, Bson::String(e.clone())] });
        }
        if let Some((id, _)) = &user {
            f.insert("user", doc! { "$in": [Bson::Null, Bson::String(id.clone())] });
        }
        found = c.find_one(f).await.ok()?;
    }
    let mut set = doc! {};
    if let Some((id, _)) = &user {
        set.insert("user", id);
    }
    if let Some(h) = p.hive {
        set.insert("hive", h);
    }
    if let Some(x) = &p.xgm {
        set.insert("xgm", x);
        set.insert("xgm_key", x.to_lowercase());
    }
    if let Some(e) = &p.email {
        set.insert("email", e);
    }
    match found {
        Some(a) => {
            let id = a.get_object_id("_id").ok()?;
            // Only profiles it lacks: one it has stays.
            let missing: Document = set.into_iter().filter(|(k, _)| !a.contains_key(k)).collect();
            let mut update = doc! { "$addToSet": { "names": &p.name, "keys": &key } };
            if !missing.is_empty() {
                update.insert("$set", missing);
            }
            let _ = c.update_one(doc! { "_id": id }, update).await;
            Some((id, p.name.clone()))
        }
        None => {
            let id = ObjectId::new();
            let mut a = doc! { "_id": id, "name": &p.name, "names": [&p.name], "keys": [&key] };
            a.extend(set);
            match c.insert_one(&a).await {
                Ok(_) => Some((id, p.name.clone())),
                // Made meanwhile by another post (a profile is unique): that one.
                Err(_) if !by.is_empty() => c.find_one(doc! { "$or": &by }).await.ok()?.and_then(|a| a.get_object_id("_id").ok()).map(|id| (id, p.name.clone())),
                Err(_) => None,
            }
        }
    }
}

/// An author as the pages show them: the name, the other names, the
/// profiles' links.
fn json(a: &Document, posts: u64) -> Value {
    json!({
        "id": a.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
        "name": a.get_str("name").unwrap_or(""),
        "names": a.get_array("names").map(|n| n.iter().filter_map(Bson::as_str).collect::<Vec<_>>()).unwrap_or_default(),
        "hive": a.get_i64("hive").ok().map(|n| format!("https://www.hiveworkshop.com/members/{n}/")),
        "xgm": a.get_str("xgm").ok().map(|x| format!("https://xgm.guru/user/{}", form_urlencoded::byte_serialize(x.as_bytes()).collect::<String>())),
        "email": a.get_str("email").ok(),
        // This site's user: their page (by the id: names change).
        "user": a.get_str("user").ok(),
        "posts": posts,
    })
}

/// How many posts each of these authors has.
async fn counts(ids: &[ObjectId]) -> std::collections::HashMap<ObjectId, u64> {
    let mut out = std::collections::HashMap::new();
    let Some(db) = crate::db() else { return out };
    let pipeline = [doc! { "$match": { "authors.id": { "$in": ids } } }, doc! { "$unwind": "$authors" }, doc! { "$match": { "authors.id": { "$in": ids } } }, doc! { "$group": { "_id": "$authors.id", "n": { "$sum": 1 } } }];
    if let Ok(cur) = db.collection::<Document>("post").aggregate(pipeline).await {
        for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let (Ok(id), Ok(n)) = (d.get_object_id("_id"), d.get_i32("n")) {
                out.insert(id, n as u64);
            }
        }
    }
    out
}

/// GET /api/authors?q=<part of a name>: the authors whose names (any of
/// them) have it, with posts (most first; 50); no `q`: the ones with the
/// most posts.
pub async fn search(req: &Req) -> Reply {
    let Some(c) = authors() else { return Reply::error(503, "no database") };
    let q = req.query("q").map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty());
    let filter = match &q {
        Some(q) => {
            let escaped: String = q.chars().flat_map(|ch| if "\\^$.|?*+()[]{}".contains(ch) { vec!['\\', ch] } else { vec![ch] }).collect();
            doc! { "keys": { "$regex": escaped } }
        }
        None => doc! {},
    };
    let list: Vec<Document> = match c.find(filter).limit(500).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ids: Vec<ObjectId> = list.iter().filter_map(|a| a.get_object_id("_id").ok()).collect();
    let n = counts(&ids).await;
    let mut out: Vec<(u64, &Document)> = list.iter().map(|a| (a.get_object_id("_id").ok().and_then(|i| n.get(&i).copied()).unwrap_or(0), a)).filter(|(k, _)| *k > 0).collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.get_str("name").unwrap_or("").to_lowercase().cmp(&b.1.get_str("name").unwrap_or("").to_lowercase())));
    Reply::json(200, Value::Array(out.iter().take(50).map(|(k, a)| json(a, *k)).collect()).to_string())
}

/// GET /api/authors/<id>: one author.
pub async fn one(_req: &Req, id: &str) -> Reply {
    let (Some(c), Ok(id)) = (authors(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such author") };
    let Ok(Some(a)) = c.find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such author") };
    let n = counts(&[id]).await.get(&id).copied().unwrap_or(0);
    Reply::json(200, json(&a, n).to_string())
}

/// The indexes: a profile one author's (unique), names searched.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("author");
    for key in ["hive", "xgm_key", "email", "user"] {
        let options = mongodb::options::IndexOptions::builder().unique(true).partial_filter_expression(doc! { key: { "$exists": true } }).build();
        c.create_index(mongodb::IndexModel::builder().keys(doc! { key: 1 }).options(options).build()).await?;
    }
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "keys": 1 }).build()).await?;
    db.collection::<Document>("post").create_index(mongodb::IndexModel::builder().keys(doc! { "authors.id": 1, "_id": -1 }).build()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_by_their_links() {
        let p = parse("JohnWar\nhttps://www.hiveworkshop.com/members/johnwar.264426/\nhttps://xgm.guru/user/nazarpunk\njohn@Example.com");
        assert_eq!(p, Parsed { name: "JohnWar".into(), hive: Some(264426), xgm: Some("nazarpunk".into()), email: Some("john@example.com".into()), site: None });
        assert_eq!(parse("https://www.hiveworkshop.com/members/264426/").hive, Some(264426));
        assert_eq!(parse("Мой кот Василий"), Parsed { name: "Мой кот Василий".into(), ..Default::default() });
        // No name: a profile's.
        assert_eq!(parse("https://www.hiveworkshop.com/members/johnwar.264426/").name, "johnwar");
        assert_eq!(parse("https://xgm.guru/user/nazarpunk").name, "nazarpunk");
        assert_eq!(parse("mailto:cat@home.org").name, "cat");
        // This site's users: by name or id, their page's link too; a mention isn't an e-mail.
        assert_eq!(parse("@NazarPunk").site.as_deref(), Some("name:nazarpunk"));
        assert_eq!(parse("@nazarpunk").email, None);
        assert_eq!(parse("<@466179529573138440>").site.as_deref(), Some("id:466179529573138440"));
        assert_eq!(parse("https://warraft.org/u/nazarpunk").site.as_deref(), Some("name:nazarpunk"));
        assert_eq!(parse("Мой кот https://other.site/u/cat").site, None);
    }
}
