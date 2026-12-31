//! Signing in by Discord (OAuth2, the `identify` scope: the id, the name,
//! the avatar; nothing else) and the sessions it gives.
//!
//! `/api/auth/login` sends the browser to Discord with a random `state`
//! (also in a short cookie); Discord sends it back to
//! `/api/auth/discord` with a code; the state checked against the
//! cookie (no sign-in started elsewhere), the code exchanged for the
//! user, kept in `user`; a session made: a random key in an HttpOnly
//! cookie, only its SHA-256 in `session` (a stolen database can't sign
//! in). `/api/me` says who's signed in, `/api/auth/logout` (POST) ends it.
//!
//! The extension (VS Code) signs in by a token the site makes (`/link`:
//! the user agrees, the token goes to VS Code by its URI): a session of
//! the kind `token`, kept till the user revokes it (signed in once),
//! sent as `Authorization: Bearer`; a token does what the user does but
//! make tokens.

use crate::http::{Reply, Req};
use mongodb::bson::{DateTime, doc};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const SESSION_COOKIE: &str = "session";
const STATE_COOKIE: &str = "oauth_state";
/// Where to go back to after signing in (a path of this site).
const BACK_COOKIE: &str = "oauth_back";
/// A session's life: 30 days.
const SESSION_DAYS: i64 = 30;

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

pub fn random_key() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash(key: &str) -> String {
    Sha256::digest(key.as_bytes()).iter().map(|x| format!("{x:02x}")).collect()
}

/// This site's address as the browser reached it (nginx says the scheme).
fn origin(req: &Req) -> String {
    let proto = req.header("x-forwarded-proto").unwrap_or("http");
    let host = req.header("host").unwrap_or("127.0.0.1:3000");
    format!("{proto}://{host}")
}

fn redirect_uri(req: &Req) -> String {
    format!("{}/api/auth/discord", origin(req))
}

/// A cookie: HttpOnly, SameSite=Lax, Secure over https.
fn cookie(req: &Req, name: &str, value: &str, path: &str, max_age: i64) -> String {
    let secure = if req.header("x-forwarded-proto") == Some("https") { "; Secure" } else { "" };
    format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

/// GET /api/auth/login: off to Discord.
pub fn login(req: &Req) -> Reply {
    let Some(client_id) = env("DISCORD_CLIENT_ID") else { return Reply::error(503, "sign-in off") };
    let state = random_key();
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &redirect_uri(req))
        .append_pair("scope", "identify")
        .append_pair("state", &state)
        .append_pair("prompt", "none")
        .finish();
    // Back to a path of this site only (not `//elsewhere`).
    let back = req.query("back").filter(|b| b.starts_with('/') && !b.starts_with("//") && !b.contains('\\') && b.len() <= 2048).unwrap_or_else(|| "/".into());
    let back: String = form_urlencoded::byte_serialize(back.as_bytes()).collect();
    Reply::redirect(&format!("https://discord.com/oauth2/authorize?{query}"))
        .cookie(cookie(req, STATE_COOKIE, &state, "/api/auth", 600))
        .cookie(cookie(req, BACK_COOKIE, &back, "/api/auth", 600))
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

/// GET /api/auth/discord: back from Discord.
pub async fn callback(req: &Req) -> Reply {
    let back = |why: &str| Reply::redirect(&format!("/?signin={why}")).cookie(cookie(req, STATE_COOKIE, "", "/api/auth", 0));
    let (Some(db), Some(client_id), Some(secret)) = (crate::db(), env("DISCORD_CLIENT_ID"), env("DISCORD_CLIENT_SECRET")) else {
        return Reply::error(503, "sign-in off");
    };
    let (Some(code), Some(state)) = (req.query("code"), req.query("state")) else { return back("cancelled") };
    if req.cookie(STATE_COOKIE).as_deref() != Some(state.as_str()) {
        return back("expired");
    }
    let http = reqwest::Client::new();
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", &redirect_uri(req)),
        ("client_id", &client_id),
        ("client_secret", &secret),
    ];
    let user: Result<DiscordUser, reqwest::Error> = async {
        let token: Token = http.post("https://discord.com/api/v10/oauth2/token").form(&form).send().await?.error_for_status()?.json().await?;
        http.get("https://discord.com/api/v10/users/@me").bearer_auth(token.access_token).send().await?.error_for_status()?.json().await
    }
    .await;
    let user = match user {
        Ok(u) => u,
        Err(e) => {
            eprintln!("[auth] Discord: {e}");
            return back("failed");
        }
    };
    let now = DateTime::now();
    let users = db.collection::<mongodb::bson::Document>("user");
    let set = doc! { "$set": { "username": &user.username, "global_name": &user.global_name, "avatar": &user.avatar, "seen": now },
                     "$setOnInsert": { "joined": now } };
    if let Err(e) = users.update_one(doc! { "_id": &user.id }, set).upsert(true).await {
        eprintln!("[auth] user not kept: {e}");
        return back("failed");
    }
    let key = random_key();
    let expires = DateTime::from_millis(now.timestamp_millis() + SESSION_DAYS * 86_400_000);
    let session = doc! { "_id": hash(&key), "user": &user.id, "created": now, "expires": expires };
    if let Err(e) = db.collection::<mongodb::bson::Document>("session").insert_one(session).await {
        eprintln!("[auth] session not kept: {e}");
        return back("failed");
    }
    let back = req.cookie(BACK_COOKIE).and_then(|b| form_urlencoded::parse(format!("b={b}").as_bytes()).next().map(|(_, v)| v.into_owned()));
    let back = back.filter(|b| b.starts_with('/') && !b.starts_with("//") && !b.contains('\\')).unwrap_or_else(|| "/".into());
    Reply::redirect(&back)
        .cookie(cookie(req, STATE_COOKIE, "", "/api/auth", 0))
        .cookie(cookie(req, BACK_COOKIE, "", "/api/auth", 0))
        .cookie(cookie(req, SESSION_COOKIE, &key, "/", SESSION_DAYS * 86_400))
}

/// A session's user: the session's key's hash, its kind (`token`: the
/// extension's, kept till it's revoked, when it was last used noted;
/// else the site's cookie, till it expires).
async fn session(key: &str, token: bool) -> Option<mongodb::bson::Document> {
    let db = crate::db()?;
    let sessions = db.collection::<mongodb::bson::Document>("session");
    if token {
        sessions.find_one_and_update(doc! { "_id": hash(key), "kind": "token" }, doc! { "$set": { "used": DateTime::now() } }).await.ok()?
    } else {
        sessions.find_one(doc! { "_id": hash(key), "kind": { "$ne": "token" }, "expires": { "$gt": DateTime::now() } }).await.ok()?
    }
}

/// Who asks: the user, and whether by an assistant's token (oauth.rs:
/// of the user's rights only those its user gave it, `granted`).
pub struct Caller {
    pub id: String,
    pub assistant: bool,
    pub granted: Vec<String>,
}

/// The signed-in user: by the site's cookie, or a token (`Authorization:
/// Bearer <token>`: VS Code's, a bot's, an assistant's).
pub async fn caller(req: &Req) -> Option<Caller> {
    let s = match req.header("authorization").and_then(|a| a.strip_prefix("Bearer ")) {
        Some(token) => session(token.trim(), true).await?,
        None => session(&req.cookie(SESSION_COOKIE)?, false).await?,
    };
    let granted = s.get_array("rights").map(|a| a.iter().filter_map(mongodb::bson::Bson::as_str).map(String::from).collect()).unwrap_or_default();
    Some(Caller { id: s.get_str("user").ok()?.to_string(), assistant: s.contains_key("client"), granted })
}

/// The signed-in user's id (see [`caller`]).
pub async fn user_id(req: &Req) -> Option<String> {
    caller(req).await.map(|c| c.id)
}

/// The user by the site's cookie only (what only their own hands do:
/// making tokens, letting an assistant in).
pub async fn cookie_user(req: &Req) -> Option<String> {
    session(&req.cookie(SESSION_COOKIE)?, false).await?.get_str("user").ok().map(String::from)
}

/// POST /api/tokens (the site's sign-in; JSON `{name}`): a token for the
/// extension, kept till it's revoked (signed in once), given once (only
/// its hash kept).
pub async fn token_new(req: &Req) -> Reply {
    let Some(user) = cookie_user(req).await else { return Reply::error(401, "sign in") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    #[derive(Deserialize)]
    struct New {
        name: String,
    }
    let name = serde_json::from_slice::<New>(&req.body).map(|n| n.name.trim().chars().take(64).collect::<String>()).unwrap_or_default();
    let name = if name.is_empty() { "VS Code".to_string() } else { name };
    match token_for(db, &user, &name).await {
        Ok(key) => Reply::json(201, serde_json::json!({ "token": key }).to_string()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// A token of `user`'s made (only its hash kept), given.
pub async fn token_for(db: &mongodb::Database, user: &str, name: &str) -> Result<String, String> {
    insert_token(db, doc! { "user": user, "name": name }).await
}

/// An assistant's token (oauth.rs): `client` its registration, `rights`
/// those of the user's it's given (roles.rs `GRANTABLE`).
pub async fn token_for_client(db: &mongodb::Database, user: &str, name: &str, client: &str, rights: &[String]) -> Result<String, String> {
    insert_token(db, doc! { "user": user, "name": name, "client": client, "rights": rights }).await
}

async fn insert_token(db: &mongodb::Database, mut t: mongodb::bson::Document) -> Result<String, String> {
    let key = random_key();
    let now = DateTime::now();
    t.insert("_id", hash(&key));
    t.insert("kind", "token");
    t.insert("created", now);
    t.insert("used", now);
    db.collection::<mongodb::bson::Document>("session").insert_one(t).await.map_err(|e| e.to_string())?;
    Ok(key)
}

/// GET /api/tokens (the site's sign-in): the user's tokens.
pub async fn tokens(req: &Req) -> Reply {
    use futures_util::TryStreamExt;
    let (Some(user), Some(db)) = (cookie_user(req).await, crate::db()) else { return Reply::error(401, "sign in") };
    let list: Vec<mongodb::bson::Document> = match db.collection("session").find(doc! { "user": &user, "kind": "token" }).sort(doc! { "created": -1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let v: Vec<serde_json::Value> = list
        .iter()
        .map(|t| {
            serde_json::json!({
                "id": t.get_str("_id").unwrap_or(""),
                "name": t.get_str("name").unwrap_or(""),
                // An assistant's: the rights given it (roles.rs).
                "assistant": t.contains_key("client"),
                "rights": t.get_array("rights").map(|a| a.iter().filter_map(mongodb::bson::Bson::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default(),
                "created": t.get_datetime("created").map(|d| d.timestamp_millis()).ok(),
                "used": t.get_datetime("used").map(|d| d.timestamp_millis()).ok(),
            })
        })
        .collect();
    Reply::json(200, serde_json::Value::Array(v).to_string())
}

/// PUT /api/tokens/<id> (the site's sign-in only; JSON `{rights}`): the
/// rights an assistant's token of the user's is given (of those that may
/// be: roles.rs `GRANTABLE`; it acts by those the user has too).
pub async fn token_rights(req: &Req, id: &str) -> Reply {
    let (Some(user), Some(db)) = (cookie_user(req).await, crate::db()) else { return Reply::error(401, "sign in") };
    #[derive(Deserialize)]
    struct Set {
        rights: Vec<String>,
    }
    let Ok(set) = serde_json::from_slice::<Set>(&req.body) else { return Reply::error(400, "{rights: [...]}") };
    let rights = crate::roles::grantable(&set.rights);
    match db.collection::<mongodb::bson::Document>("session").update_one(doc! { "_id": id, "user": &user, "kind": "token", "client": { "$exists": true } }, doc! { "$set": { "rights": &rights } }).await {
        Ok(r) if r.matched_count == 1 => Reply::json(200, serde_json::json!({ "rights": rights }).to_string()),
        _ => Reply::error(404, "no such assistant's token"),
    }
}

/// DELETE /api/tokens/<id> (the site's sign-in): a token of the user's
/// revoked.
pub async fn token_delete(req: &Req, id: &str) -> Reply {
    let (Some(user), Some(db)) = (cookie_user(req).await, crate::db()) else { return Reply::error(401, "sign in") };
    match db.collection::<mongodb::bson::Document>("session").delete_one(doc! { "_id": id, "user": &user, "kind": "token" }).await {
        Ok(r) if r.deleted_count == 1 => Reply::json(200, "null".into()),
        _ => Reply::error(404, "no such token"),
    }
}

/// A user as the pages show them: the id, the name, the Discord name
/// (their page's address, /u/<it>), the avatar's address: a picture of
/// the site's own (`picture`: a bot's, bots.rs), else Discord's.
pub fn user_json(id: &str, u: &mongodb::bson::Document) -> serde_json::Value {
    let name = u.get_str("global_name").or_else(|_| u.get_str("username")).unwrap_or("");
    let avatar = match (u.get_str("picture"), u.get_str("avatar")) {
        (Ok(p), _) => p.to_string(),
        (_, Ok(a)) => format!("https://cdn.discordapp.com/avatars/{id}/{a}.png?size=64"),
        // Discord's default avatars: by the id.
        _ => format!("https://cdn.discordapp.com/embed/avatars/{}.png", id.parse::<u64>().map(|n| (n >> 22) % 6).unwrap_or(0)),
    };
    let mut j = serde_json::json!({ "id": id, "name": name, "username": u.get_str("username").unwrap_or(""), "avatar": avatar });
    // The site's bots (bots.rs): said wherever they're shown.
    if u.get_bool("bot").unwrap_or(false) {
        j["bot"] = serde_json::json!(true);
    }
    j
}

/// What the user `id` is called on the site.
pub async fn name_of(id: &str) -> Option<String> {
    let u = crate::db()?.collection::<mongodb::bson::Document>("user").find_one(mongodb::bson::doc! { "_id": id }).await.ok()??;
    user_json(id, &u)["name"].as_str().map(String::from)
}

/// GET /api/me: the user signed in, or null.
pub async fn me(req: &Req) -> Reply {
    let (Some(id), Some(db)) = (user_id(req).await, crate::db()) else { return Reply::json(200, "null".into()) };
    match db.collection::<mongodb::bson::Document>("user").find_one(doc! { "_id": &id }).await {
        Ok(Some(u)) => {
            let mut j = user_json(&id, &u);
            // As it may act (an assistant: the rights given it).
            let who = match crate::roles::user(req).await {
                Some(w) => w,
                None => crate::roles::of(&id, &u).await,
            };
            j["rights"] = serde_json::json!(who.rights());
            j["superadmin"] = serde_json::json!(who.superadmin);
            if let Ok(t) = u.get_document("theme") {
                j["theme"] = serde_json::to_value(t).unwrap_or_default();
            }
            Reply::json(200, j.to_string())
        }
        _ => Reply::json(200, "null".into()),
    }
}

/// A palette's colours (theme.js's `PALETTE`): shown as they are.
pub const PALETTE: [&str; 5] = ["background", "block", "text", "link", "border"];

/// The site's theme as an account keeps it (theme.js's): the mode, each
/// theme's background and accent, and a palette a scheme may have (the
/// launcher's: `palette-light` / `palette-dark`, every colour of
/// [`PALETTE`]); none if it isn't one.
pub fn theme(v: &serde_json::Value) -> Option<mongodb::bson::Document> {
    let mode = v["mode"].as_str().filter(|m| matches!(*m, "light" | "dark" | "auto"))?;
    let hex_of = |v: &serde_json::Value| v.as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|c| c.is_ascii_hexdigit())).map(str::to_ascii_lowercase);
    let hex = |k: &str| hex_of(&v[k]);
    let mut t = doc! { "mode": mode, "light": hex("light")?, "dark": hex("dark")?, "accent-light": hex("accent-light")?, "accent-dark": hex("accent-dark")? };
    for scheme in ["palette-light", "palette-dark"] {
        let p = &v[scheme];
        if p.is_null() {
            continue;
        }
        let mut d = mongodb::bson::Document::new();
        for k in PALETTE {
            d.insert(k, hex_of(&p[k])?);
        }
        t.insert(scheme, d);
    }
    Some(t)
}

/// PUT /api/me/theme (`{mode, light, dark, accent-light, accent-dark}`,
/// `palette-light` / `palette-dark` if a scheme has one):
/// the site's theme kept with the account, for its every browser and the
/// launcher.
pub async fn set_theme(req: &Req) -> Reply {
    let Some(u) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let Some(t) = serde_json::from_slice(&req.body).ok().as_ref().and_then(theme) else { return Reply::error(400, "{mode: light|dark|auto, light, dark, accent-light, accent-dark: #rrggbb, palette-light, palette-dark: {background, block, text, link, border: #rrggbb}}") };
    match db.collection::<mongodb::bson::Document>("user").update_one(doc! { "_id": &u.id }, doc! { "$set": { "theme": t } }).await {
        Ok(_) => Reply::json(200, "null".into()),
        Err(_) => Reply::error(500, "the database"),
    }
}

/// POST /api/auth/logout: the session ended (here and in the browser).
pub async fn logout(req: &Req) -> Reply {
    if let (Some(key), Some(db)) = (req.cookie(SESSION_COOKIE), crate::db()) {
        let _ = db.collection::<mongodb::bson::Document>("session").delete_one(doc! { "_id": hash(&key) }).await;
    }
    Reply::json(200, "null".into()).cookie(cookie(req, SESSION_COOKIE, "", "/", 0))
}

#[cfg(test)]
#[path = "auth.test.rs"]
mod tests;
