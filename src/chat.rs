//! Chat rooms, the launcher's right column (and the pages' later):
//! `global` (the site's), `map:<post id>` (a map's: whoever plays it or
//! wants to), `game:<id>` (a hosted game's players: its lobby's chat,
//! which goes on through the game). The first two are kept in Mongo
//! (`chat`: room, user, name, text; the id says when), the last lives
//! with its game (games.rs).
//!
//! Live, on the site's connection (`/api/ws`, notify.rs), JSON messages:
//! `{type: "join", room}` (its last 100 lines sent, then each new one as
//! it's said), `{type: "leave", room}`, `{type: "say", room, text}`
//! (signed in; a game's room: its lobby's players, the connection's
//! `?seat=`); the server's `{type: "chat", room, lines: [{id, user,
//! name, text, at}]}`, or `{type: "chat_error", room, error}`.
//! And without one: `GET /api/chat?room=&after=<id>` (the last 100
//! lines, or those after `after`), `POST /api/chat?room=` (`{text}`).
//! A line: 500 characters at most, one a second a user.

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// The lines a room gives at most.
const LINES: i64 = 100;
const TEXT_MAX: usize = 500;

/// A room as asked: a game's (its id), else a kept one (its name).
enum Room {
    Game(String),
    Kept(String),
}

async fn room(req: &Req) -> Result<Room, Reply> {
    room_of(&req.query("room").unwrap_or_default()).await.map_err(|(status, why)| Reply::error(status, why))
}

async fn room_of(r: &str) -> Result<Room, (u16, &'static str)> {
    let r = r.to_string();
    if r == "global" {
        return Ok(Room::Kept(r));
    }
    if let Some(id) = r.strip_prefix("game:") {
        return Ok(Room::Game(id.to_string()));
    }
    if let Some(post) = r.strip_prefix("map:").and_then(|p| ObjectId::parse_str(p).ok()) {
        let found = match crate::db() {
            Some(db) => db.collection::<Document>("post").find_one(doc! { "_id": post, "tags": "map" }).await.ok().flatten().is_some(),
            None => false,
        };
        if found {
            return Ok(Room::Kept(format!("map:{}", post.to_hex())));
        }
        return Err((404, "no such map"));
    }
    Err((400, "room: global, map:<post id>, game:<id>"))
}

/// GET /api/chat.
pub async fn lines(req: &Req) -> Reply {
    let room = match room(req).await {
        Ok(r) => r,
        Err(e) => return e,
    };
    let after = req.query("after").unwrap_or_default();
    match room {
        Room::Game(id) => match crate::games::chat(&id, after.parse().unwrap_or(0)) {
            Some(l) => Reply::json(200, Value::Array(l).to_string()),
            None => Reply::error(404, "no such game"),
        },
        Room::Kept(name) => match kept(&name, &after).await {
            Some(l) => Reply::json(200, Value::Array(l).to_string()),
            None => Reply::error(500, "the database"),
        },
    }
}

/// A kept room's last lines (after `after`, a line's id), oldest first.
async fn kept(name: &str, after: &str) -> Option<Vec<Value>> {
    let c = crate::db()?.collection::<Document>("chat");
    let mut filter = doc! { "room": name };
    if let Ok(a) = ObjectId::parse_str(after) {
        filter.insert("_id", doc! { "$gt": a });
    }
    let found: Vec<Document> = match c.find(filter).sort(doc! { "_id": -1 }).limit(LINES).await {
        Ok(cur) => cur.try_collect().await.ok()?,
        Err(e) => {
            eprintln!("[chat] {e}");
            return None;
        }
    };
    Some(found.iter().rev().map(line_json).collect())
}

fn line_json(d: &Document) -> Value {
    let id = d.get_object_id("_id").ok();
    json!({
        "id": id.map(|o| o.to_hex()),
        "user": d.get_str("user").unwrap_or(""),
        "name": d.get_str("name").unwrap_or(""),
        "text": d.get_str("text").unwrap_or(""),
        "at": id.map(|o| o.timestamp().timestamp_millis()),
    })
}

/// POST /api/chat.
pub async fn say(req: &Req) -> Reply {
    let Ok(body) = serde_json::from_slice::<Value>(&req.body) else { return Reply::error(400, "JSON") };
    let user = crate::auth::user_id(req).await;
    let seat: String = req.query("seat").unwrap_or_default();
    match said(user.as_deref(), &seat, &req.query("room").unwrap_or_default(), body["text"].as_str().unwrap_or("")).await {
        Ok(()) => Reply::json(200, "null".into()),
        Err((status, why)) => Reply::error(status, why),
    }
}

/// `text` said by `user` (their window `seat`) in `room`.
async fn said(user: Option<&str>, seat: &str, room: &str, text: &str) -> Result<(), (u16, &'static str)> {
    let room = room_of(room).await?;
    let Some(user) = user else { return Err((401, "sign in")) };
    let text: String = text.trim().chars().take(TEXT_MAX).collect();
    if text.is_empty() {
        return Err((400, "text"));
    }
    {
        static LAST: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
        let mut last = LAST.get_or_init(Default::default).lock().expect("the chat");
        if last.get(user).is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return Err((429, "one line a second"));
        }
        last.retain(|_, t| t.elapsed() < Duration::from_secs(60));
        last.insert(user.to_string(), Instant::now());
    }
    let name = match room {
        Room::Game(id) => return crate::games::say_as(user, seat, &id, &text),
        Room::Kept(name) => name,
    };
    let who = crate::games::user_name(user).await;
    let c = crate::db().ok_or((503, "no database"))?.collection::<Document>("chat");
    let line = doc! { "_id": ObjectId::new(), "room": &name, "user": user, "name": &who, "text": &text };
    if let Err(e) = c.insert_one(&line).await {
        eprintln!("[chat] {e}");
        return Err((500, "the database"));
    }
    publish(&name, &line_json(&line));
    Ok(())
}

type Tx = UnboundedSender<String>;

/// The live connections in each room: (the connection's number, its sender).
fn rooms() -> &'static Mutex<HashMap<String, Vec<(u64, Tx)>>> {
    static ROOMS: OnceLock<Mutex<HashMap<String, Vec<(u64, Tx)>>>> = OnceLock::new();
    ROOMS.get_or_init(Default::default)
}

/// A line to every connection in `room` (the closed ones let go).
pub fn publish(room: &str, line: &Value) {
    let msg = json!({ "type": "chat", "room": room, "lines": [line] }).to_string();
    let mut rooms = rooms().lock().expect("the rooms");
    if let Some(list) = rooms.get_mut(room) {
        list.retain(|(_, tx)| tx.send(msg.clone()).is_ok());
        if list.is_empty() {
            rooms.remove(room);
        }
    }
}

/// A live connection's chat message (its number `conn`, its sender `tx`).
pub async fn message(conn: u64, tx: &Tx, user: Option<&str>, seat: &str, msg: &Value) {
    let room = msg["room"].as_str().unwrap_or("").to_string();
    let fail = |why: &str| {
        let _ = tx.send(json!({ "type": "chat_error", "room": room, "error": why }).to_string());
    };
    match msg["type"].as_str() {
        Some("join") => {
            let lines = match room_of(&room).await {
                Ok(Room::Game(id)) => crate::games::chat(&id, 0),
                Ok(Room::Kept(name)) => kept(&name, "").await,
                Err((_, why)) => return fail(why),
            };
            let Some(lines) = lines else { return fail("no such room") };
            let mut rooms = rooms().lock().expect("the rooms");
            let list = rooms.entry(room.clone()).or_default();
            if !list.iter().any(|(c, _)| *c == conn) {
                list.push((conn, tx.clone()));
            }
            let _ = tx.send(json!({ "type": "chat", "room": room, "lines": lines, "history": true }).to_string());
        }
        Some("leave") => left(conn, Some(&room)),
        Some("say") => {
            if let Err((_, why)) = said(user, seat, &room, msg["text"].as_str().unwrap_or("")).await {
                fail(why);
            }
        }
        _ => {}
    }
}

/// A connection out of `room` (none: of every room: it closed).
pub fn left(conn: u64, room: Option<&str>) {
    let mut rooms = rooms().lock().expect("the rooms");
    rooms.retain(|r, list| {
        if room.is_none_or(|x| x == r) {
            list.retain(|(c, _)| *c != conn);
        }
        !list.is_empty()
    });
}

/// The rooms' index (a room's lines by time).
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    db.collection::<Document>("chat").create_index(mongodb::IndexModel::builder().keys(doc! { "room": 1, "_id": -1 }).build()).await.map(|_| ())
}
