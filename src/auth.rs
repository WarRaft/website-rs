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

use crate::http::{Reply, Req};
use mongodb::bson::{DateTime, doc};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const SESSION_COOKIE: &str = "session";
const STATE_COOKIE: &str = "oauth_state";
/// A session's life: 30 days.
const SESSION_DAYS: i64 = 30;

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn random_key() -> String {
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
    Reply::redirect(&format!("https://discord.com/oauth2/authorize?{query}"))
        .cookie(cookie(req, STATE_COOKIE, &state, "/api/auth", 600))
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
    Reply::redirect("/")
        .cookie(cookie(req, STATE_COOKIE, "", "/api/auth", 0))
        .cookie(cookie(req, SESSION_COOKIE, &key, "/", SESSION_DAYS * 86_400))
}

/// The signed-in user's id, if the request's session is one (and not
/// expired).
pub async fn user_id(req: &Req) -> Option<String> {
    let key = req.cookie(SESSION_COOKIE)?;
    let db = crate::db()?;
    let s = db.collection::<mongodb::bson::Document>("session").find_one(doc! { "_id": hash(&key), "expires": { "$gt": DateTime::now() } }).await.ok()??;
    s.get_str("user").ok().map(String::from)
}

/// A user as the pages show them: the id, the name, the avatar's address.
pub fn user_json(id: &str, u: &mongodb::bson::Document) -> serde_json::Value {
    let name = u.get_str("global_name").or_else(|_| u.get_str("username")).unwrap_or("");
    let avatar = match u.get_str("avatar") {
        Ok(a) => format!("https://cdn.discordapp.com/avatars/{id}/{a}.png?size=64"),
        // Discord's default avatars: by the id.
        Err(_) => format!("https://cdn.discordapp.com/embed/avatars/{}.png", id.parse::<u64>().map(|n| (n >> 22) % 6).unwrap_or(0)),
    };
    serde_json::json!({ "id": id, "name": name, "avatar": avatar })
}

/// GET /api/me: the user signed in, or null.
pub async fn me(req: &Req) -> Reply {
    let (Some(id), Some(db)) = (user_id(req).await, crate::db()) else { return Reply::json(200, "null".into()) };
    match db.collection::<mongodb::bson::Document>("user").find_one(doc! { "_id": &id }).await {
        Ok(Some(u)) => {
            let mut j = user_json(&id, &u);
            let roles: Vec<String> = u.get_array("roles").map(|a| a.iter().filter_map(|b| b.as_str().map(String::from)).collect()).unwrap_or_default();
            j["rights"] = serde_json::json!(crate::roles::User { id, roles }.rights());
            Reply::json(200, j.to_string())
        }
        _ => Reply::json(200, "null".into()),
    }
}

/// POST /api/auth/logout: the session ended (here and in the browser).
pub async fn logout(req: &Req) -> Reply {
    if let (Some(key), Some(db)) = (req.cookie(SESSION_COOKIE), crate::db()) {
        let _ = db.collection::<mongodb::bson::Document>("session").delete_one(doc! { "_id": hash(&key) }).await;
    }
    Reply::json(200, "null".into()).cookie(cookie(req, SESSION_COOKIE, "", "/", 0))
}
