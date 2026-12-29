//! Notifications: a user answered (a post of theirs in a post's
//! `<reply>`) or mentioned in a post (`@name`, `<@id>`) gets one
//! (the collection `notification`: the user, the kind, the post, who,
//! read or not). The page's bell shows them; they come as they're made
//! by the user's live connection (`/api/ws`, a WebSocket: every open tab
//! of theirs), and the count of unread ones with them.

use crate::http::{Reply, Req};
use futures_util::{SinkExt, StreamExt, TryStreamExt};
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// The newest a list gives.
const LIST: i64 = 30;

fn notifications() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("notification"))
}

/// The open connections, by user: what's sent to one goes to each.
fn hub() -> &'static Mutex<HashMap<String, Vec<UnboundedSender<String>>>> {
    static HUB: OnceLock<Mutex<HashMap<String, Vec<UnboundedSender<String>>>>> = OnceLock::new();
    HUB.get_or_init(Default::default)
}

/// `msg` to every open connection of `user` (the closed ones let go).
fn push(user: &str, msg: &Value) {
    let mut hub = hub().lock().expect("the hub");
    if let Some(list) = hub.get_mut(user) {
        let text = msg.to_string();
        list.retain(|tx| tx.send(text.clone()).is_ok());
        if list.is_empty() {
            hub.remove(user);
        }
    }
}

async fn unread(user: &str) -> u64 {
    match notifications() {
        Some(c) => c.count_documents(doc! { "user": user, "read": false }).await.unwrap_or(0),
        None => 0,
    }
}

pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("notification");
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "user": 1, "_id": -1 }).build()).await?;
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "post": 1 }).build()).await?;
    Ok(())
}

/// A notification as the bell shows it (who, the post).
async fn json_of(list: &[Document]) -> Vec<Value> {
    let Some(db) = crate::db() else { return Vec::new() };
    let from: Vec<&str> = list.iter().filter_map(|n| n.get_str("from").ok()).collect();
    let posts: Vec<ObjectId> = list.iter().filter_map(|n| n.get_object_id("post").ok()).collect();
    let mut users = HashMap::new();
    if let Ok(cur) = db.collection::<Document>("user").find(doc! { "_id": { "$in": from } }).await {
        for u in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(id) = u.get_str("_id") {
                users.insert(id.to_string(), crate::auth::user_json(id, &u));
            }
        }
    }
    let mut titles = HashMap::new();
    if let Ok(cur) = db.collection::<Document>("post").find(doc! { "_id": { "$in": posts } }).await {
        for p in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            let Ok(id) = p.get_object_id("_id") else { continue };
            // The title, or the text's start (its elements off).
            let text = crate::meta::parse(p.get_str("text").unwrap_or("")).map(|m| m.body).unwrap_or_default();
            let start: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
            titles.insert(id, p.get_str("title").map(String::from).unwrap_or(start));
        }
    }
    list.iter()
        .map(|n| {
            let post = n.get_object_id("post").ok();
            let from = n.get_str("from").unwrap_or("");
            json!({
                "id": n.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(),
                "kind": n.get_str("kind").unwrap_or(""),
                "read": n.get_bool("read").unwrap_or(false),
                "created": n.get_object_id("_id").ok().map(|o| o.timestamp().timestamp_millis()),
                "post": post.map(|p| json!({ "id": p.to_hex(), "title": titles.get(&p) })),
                "from": users.get(from).cloned().unwrap_or(json!({ "id": from, "name": "?" })),
            })
        })
        .collect()
}

/// A post made: the authors of the posts it answers told (`reply`), and
/// those it mentions (`mention`; by their Discord names, or ids); one
/// each, its own author none.
pub async fn post_made(post: ObjectId, author: &str, body: &str, answers: &[ObjectId]) {
    let (Some(db), Some(c)) = (crate::db(), notifications()) else { return };
    let mut told: Vec<(String, &str)> = Vec::new();
    if !answers.is_empty()
        && let Ok(cur) = db.collection::<Document>("post").find(doc! { "_id": { "$in": answers } }).await
    {
        for p in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
            if let Ok(a) = p.get_str("author")
                && !told.iter().any(|(u, _)| u == a)
            {
                told.push((a.to_string(), "reply"));
            }
        }
    }
    let (names, ids) = crate::meta::mentions(body);
    if !names.is_empty() || !ids.is_empty() {
        // Names as Discord's: any case.
        let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        if let Ok(cur) = db.collection::<Document>("user").find(doc! { "$or": [{ "_id": { "$in": &ids } }, { "username": { "$in": &lower } }] }).await {
            for u in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
                if let Ok(id) = u.get_str("_id")
                    && !told.iter().any(|(t, _)| t == id)
                {
                    told.push((id.to_string(), "mention"));
                }
            }
        }
    }
    for (user, kind) in told {
        if user == author {
            continue;
        }
        let n = doc! { "_id": ObjectId::new(), "user": &user, "kind": kind, "post": post, "from": author, "read": false };
        if c.insert_one(&n).await.is_err() {
            continue;
        }
        let item = json_of(std::slice::from_ref(&n)).await.pop();
        push(&user, &json!({ "type": "notification", "item": item, "unread": unread(&user).await }));
    }
}

/// How many complaints and letters are open (reports.rs), to the open
/// pages of all who see them: the menu's count.
pub async fn complaints(open: u64) {
    for user in crate::roles::holders(crate::roles::Right::Reports).await {
        push(&user, &json!({ "type": "complaints", "open": open }));
    }
}

/// A post deleted: its notifications too.
pub async fn post_gone(post: ObjectId) {
    if let Some(c) = notifications() {
        let _ = c.delete_many(doc! { "post": post }).await;
    }
}

/// GET /api/notifications: the user's newest, and how many are unread.
pub async fn list(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = notifications() else { return Reply::error(503, "no database") };
    let list: Vec<Document> = match c.find(doc! { "user": &user }).sort(doc! { "_id": -1 }).limit(LIST).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    Reply::json(200, json!({ "items": json_of(&list).await, "unread": unread(&user).await }).to_string())
}

/// POST /api/notifications/<id>/read (JSON `{}`): one of the user's
/// read (followed from the bell; their other tabs told the count).
pub async fn read_one(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let (Some(c), Ok(id)) = (notifications(), ObjectId::parse_str(id)) else { return Reply::error(404, "no such notification") };
    if c.update_one(doc! { "_id": id, "user": &user }, doc! { "$set": { "read": true } }).await.is_err() {
        return Reply::error(500, "the database");
    }
    push(&user, &json!({ "type": "unread", "unread": unread(&user).await }));
    Reply::json(200, "null".into())
}

/// POST /api/notifications/read (JSON `{}`): all the user's read (their
/// other tabs told).
pub async fn read_all(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Some(c) = notifications() else { return Reply::error(503, "no database") };
    if c.update_many(doc! { "user": &user, "read": false }, doc! { "$set": { "read": true } }).await.is_err() {
        return Reply::error(500, "the database");
    }
    push(&user, &json!({ "type": "unread", "unread": 0 }));
    Reply::json(200, "null".into())
}

/// GET /api/ws: the signed-in user's live connection (a WebSocket, from
/// this site's pages only: its Origin the Host). The unread count first,
/// then each notification as it's made; a ping every 30 s keeps it open
/// (Cloudflare closes one quiet for 100).
pub async fn socket(mut request: hyper::Request<hyper::body::Incoming>, req: &Req) -> hyper::Response<crate::http::Body> {
    use tokio_tungstenite::tungstenite::{Message, handshake::derive_accept_key, protocol::Role};
    let fail = |status: u16, why: &str| Reply::error(status, why).into_response();
    let same_site = match (req.header("origin"), req.header("host")) {
        (Some(o), Some(h)) => o.split_once("://").is_some_and(|(_, rest)| rest == h),
        _ => false,
    };
    // A page of another site would come with the user's cookie: from
    // elsewhere only a token (the launcher's) signs in, else none (the chat read).
    let user = if same_site || req.header("authorization").is_some() { crate::auth::user_id(req).await } else { None };
    let sees_complaints = user.is_some() && crate::roles::user(req).await.is_some_and(|u| u.can(crate::roles::Right::Reports));
    let seat: String = req.query("seat").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).take(32).collect();
    static CONNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let conn = CONNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (Some(key), true) = (req.header("sec-websocket-key"), req.header("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket"))) else {
        return fail(400, "a WebSocket");
    };
    let accept = derive_accept_key(key.as_bytes());
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        let Ok(io) = upgrade.await else { return };
        let mut ws = tokio_tungstenite::WebSocketStream::from_raw_socket(hyper_util::rt::TokioIo::new(io), Role::Server, None).await;
        let (tx, mut rx) = unbounded_channel::<String>();
        if let Some(user) = &user {
            hub().lock().expect("the hub").entry(user.clone()).or_default().push(tx.clone());
            let first = json!({ "type": "unread", "unread": unread(user).await }).to_string();
            if ws.send(Message::text(first)).await.is_err() {
                return;
            }
            if sees_complaints {
                let open = json!({ "type": "complaints", "open": crate::reports::open().await }).to_string();
                if ws.send(Message::text(open)).await.is_err() {
                    return;
                }
            }
        }
        let mut ping = tokio::time::interval(std::time::Duration::from_secs(30));
        // What it watches (`{type: "watch", games: bool, game: id|null}`):
        // the games' list, a game; each sent as it changes.
        let mut watch = Watch::default();
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(300));
        loop {
            let changed = crate::games::changed().notified();
            tokio::select! {
                _ = tick.tick() => if !watch.send(&mut ws, user.as_deref(), &seat).await { break },
                _ = changed => if !watch.send(&mut ws, user.as_deref(), &seat).await { break },
                msg = rx.recv() => match msg {
                    Some(m) => if ws.send(Message::text(m)).await.is_err() { break },
                    None => break,
                },
                got = ws.next() => match got {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    // The chat's (chat.rs).
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(msg) = serde_json::from_str::<Value>(&t) {
                            if msg["type"] == "watch" {
                                watch.games = msg["games"].as_bool().unwrap_or(false);
                                watch.game = msg["game"].as_str().map(String::from);
                                watch.sent = Default::default();
                                if !watch.send(&mut ws, user.as_deref(), &seat).await { break }
                            } else {
                                crate::chat::message(conn, &tx, user.as_deref(), &seat, &msg).await;
                            }
                        }
                    }
                    _ => {}
                },
                _ = ping.tick() => if ws.send(Message::Ping(Default::default())).await.is_err() { break },
            }
        }
        crate::chat::left(conn, None);
    });
    Reply::new(101, "text/plain", "")
        .header("Upgrade", "websocket".into())
        .header("Connection", "Upgrade".into())
        .header("Sec-WebSocket-Accept", accept)
        .into_response()
}

/// What a live connection watches of the games, and what it was sent last.
#[derive(Default)]
struct Watch {
    games: bool,
    game: Option<String>,
    sent: (String, String),
}

impl Watch {
    /// What changed since it was sent last: `{type: "games", games}`,
    /// `{type: "game", id, game}` (`game` none: it's gone). False: the
    /// connection's lost.
    async fn send<S>(&mut self, ws: &mut S, user: Option<&str>, seat: &str) -> bool
    where
        S: futures_util::Sink<tokio_tungstenite::tungstenite::Message> + Unpin,
    {
        use tokio_tungstenite::tungstenite::Message;
        if self.games {
            let now = crate::games::list_value().to_string();
            if now != self.sent.0 {
                let msg = format!("{{\"type\":\"games\",\"games\":{now}}}");
                self.sent.0 = now;
                if ws.send(Message::text(msg)).await.is_err() {
                    return false;
                }
            }
        }
        if let Some(id) = &self.game {
            let now = crate::games::one_value(id, user, seat).unwrap_or(Value::Null).to_string();
            if now != self.sent.1 {
                let msg = json!({ "type": "game", "id": id }).to_string();
                let msg = format!("{},\"game\":{now}}}", &msg[..msg.len() - 1]);
                self.sent.1 = now;
                if ws.send(Message::text(msg)).await.is_err() {
                    return false;
                }
            }
        }
        true
    }
}
