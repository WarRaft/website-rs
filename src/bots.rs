//! The site's bots (not Discord's bot, bot.rs): users without Discord,
//! signing in by a token only (an assistant, a script). A bot's `user`:
//! its id `b` and 11 of a-zA-Z0-9 (never a Discord id: those are digits),
//! its name (`global_name`), its page's (`username`: the name's letters
//! and `-bot`; a `-` no Discord name has), `bot: true`, who made it
//! (`made_by`). Otherwise a user as any: it posts, uploads (its own
//! limit), gets rights as anyone does (none at first).
//!
//! Made by whoever gives rights (`/admin`), or here by `warraft new-bot
//! <name>` (new-bot.sh: the site run here has no Discord sign-in). Its
//! token given once (only its hash kept); a new one revokes the old;
//! revoked, the bot can't sign in (its posts stay). Its avatar a picture
//! uploaded to the site (`picture`: it has no Discord one).

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{DateTime, Document, doc};
use serde::Deserialize;
use serde_json::json;

const NAME_MAX: usize = 32;

/// Its page's name: the name's letters and digits, lower, then `-bot`.
pub fn username(name: &str) -> String {
    let mut s: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).take(24).collect();
    if s.is_empty() {
        s = "a".into();
    }
    format!("{s}-bot")
}

/// A bot made (its page's name made unique: a number added) and its token.
pub async fn make(db: &mongodb::Database, name: &str, by: Option<&str>) -> Result<(String, String), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(format!("a name, up to {NAME_MAX} characters"));
    }
    let users = db.collection::<Document>("user");
    let base = username(name);
    let mut handle = base.clone();
    let mut n = 1;
    while users.find_one(doc! { "username": &handle }).await.map_err(|e| e.to_string())?.is_some() {
        n += 1;
        handle = format!("{}{n}-bot", base.trim_end_matches("-bot"));
    }
    let id = format!("b{}", crate::files::new_id());
    let mut u = doc! { "_id": &id, "username": &handle, "global_name": name, "bot": true, "joined": DateTime::now() };
    if let Some(by) = by {
        u.insert("made_by", by);
    }
    users.insert_one(u).await.map_err(|e| e.to_string())?;
    let token = crate::auth::token_for(db, &id, "bot").await?;
    Ok((id, token))
}

/// Who may make bots and give them tokens: whoever gives rights.
async fn giver(req: &Req) -> Result<crate::roles::User, Reply> {
    let Some(u) = crate::roles::user(req).await else { return Err(Reply::error(401, "sign in")) };
    if !u.gives() {
        return Err(Reply::error(403, "bots are made by whoever gives rights"));
    }
    Ok(u)
}

/// GET /api/bots: the bots, each with when its token was made and last used.
pub async fn list(req: &Req) -> Reply {
    if let Err(r) = giver(req).await {
        return r;
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let bots: Vec<Document> = match db.collection::<Document>("user").find(doc! { "bot": true }).sort(doc! { "joined": -1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let mut out = Vec::new();
    for b in &bots {
        let id = b.get_str("_id").unwrap_or("");
        let token = db.collection::<Document>("session").find_one(doc! { "user": id, "kind": "token" }).await.ok().flatten();
        let mut j = crate::auth::user_json(id, b);
        j["token"] = match token {
            Some(t) => json!({
                "created": t.get_datetime("created").map(|d| d.timestamp_millis()).ok(),
                "used": t.get_datetime("used").map(|d| d.timestamp_millis()).ok(),
            }),
            None => json!(null),
        };
        out.push(j);
    }
    Reply::json(200, serde_json::Value::Array(out).to_string())
}

/// POST /api/bots (JSON `{name}`): a bot made; its token given once.
pub async fn create(req: &Req) -> Reply {
    let who = match giver(req).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    #[derive(Deserialize)]
    struct New {
        name: String,
    }
    let Ok(n) = serde_json::from_slice::<New>(&req.body) else { return Reply::error(400, "{name}") };
    match make(db, &n.name, Some(&who.id)).await {
        Ok((id, token)) => Reply::json(201, json!({ "id": id, "token": token }).to_string()),
        Err(e) => Reply::error(400, &e),
    }
}

/// POST /api/bots/<id>/token: a new token (the old revoked), given once.
/// DELETE: revoked (the bot can't sign in).
pub async fn token(req: &Req, id: &str, new: bool) -> Reply {
    if let Err(r) = giver(req).await {
        return r;
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    if !db.collection::<Document>("user").find_one(doc! { "_id": id, "bot": true }).await.is_ok_and(|b| b.is_some()) {
        return Reply::error(404, "no such bot");
    }
    if db.collection::<Document>("session").delete_many(doc! { "user": id, "kind": "token" }).await.is_err() {
        return Reply::error(500, "the database");
    }
    if !new {
        return Reply::json(200, "null".into());
    }
    match crate::auth::token_for(db, id, "bot").await {
        Ok(t) => Reply::json(201, json!({ "token": t }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// PUT /api/bots/<id>/picture (`{file}`: an image uploaded to the site
/// as a picture): the bot's avatar. DELETE: none again (Discord's default).
pub async fn picture(req: &Req, id: &str, set: bool) -> Reply {
    if let Err(r) = giver(req).await {
        return r;
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let users = db.collection::<Document>("user");
    if !users.find_one(doc! { "_id": id, "bot": true }).await.is_ok_and(|b| b.is_some()) {
        return Reply::error(404, "no such bot");
    }
    let change = if set {
        #[derive(Deserialize)]
        struct Pic {
            file: String,
        }
        let Ok(p) = serde_json::from_slice::<Pic>(&req.body) else { return Reply::error(400, "{file}") };
        let f = db.collection::<Document>("file").find_one(doc! { "_id": &p.file }).await.ok().flatten();
        let Some(f) = f.filter(|f| f.get_str("as") == Ok("pixels")) else { return Reply::error(400, "file: a picture uploaded to the site") };
        doc! { "$set": { "picture": crate::files::json(&f)["url"].as_str().unwrap_or("") } }
    } else {
        doc! { "$unset": { "picture": "" } }
    };
    match users.update_one(doc! { "_id": id }, change).await {
        Ok(_) => Reply::json(200, "null".into()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// PUT /api/me/picture (`{file}`): a bot's avatar set by itself, a
/// picture it uploaded; DELETE: none again. A person's is Discord's.
pub async fn own_picture(req: &Req, set: bool) -> Reply {
    let Some(u) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let users = db.collection::<Document>("user");
    if !users.find_one(doc! { "_id": &u.id, "bot": true }).await.is_ok_and(|b| b.is_some()) {
        return Reply::error(403, "a bot's own avatar: a person's is their Discord one");
    }
    let change = if set {
        #[derive(Deserialize)]
        struct Pic {
            file: String,
        }
        let Ok(p) = serde_json::from_slice::<Pic>(&req.body) else { return Reply::error(400, "{file}") };
        let f = db.collection::<Document>("file").find_one(doc! { "_id": &p.file, "owner": &u.id }).await.ok().flatten();
        let Some(f) = f.filter(|f| f.get_str("as") == Ok("pixels")) else { return Reply::error(400, "file: a picture the bot uploaded") };
        doc! { "$set": { "picture": crate::files::json(&f)["url"].as_str().unwrap_or("") } }
    } else {
        doc! { "$unset": { "picture": "" } }
    };
    match users.update_one(doc! { "_id": &u.id }, change).await {
        Ok(_) => Reply::json(200, "null".into()),
        Err(_) => Reply::error(500, "the database"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_names_no_discord_name_has() {
        assert_eq!(username("Claude"), "claude-bot");
        assert_eq!(username("Мой Бот 2"), "мойбот2-bot");
        assert_eq!(username("!!"), "a-bot");
    }
}
