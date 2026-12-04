//! Games hosted for wc3-launcher's lobby: the host bot (wc3-host) in this
//! binary, on a runtime of its own (its threads apart from the site's
//! handlers: a busy page never holds a turn back). A game is a map of the
//! site's (a file) hosted for whoever made it; players reach it by a
//! WebSocket (`/api/play?game=<id>`) whose binary messages are the game's
//! TCP bytes, carried by the launcher from the game on their machine.

use crate::http::{Reply, Req};
use mongodb::bson::{Document, doc};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use wc3_host::{Game, Map, Scripts, Settings, State};

/// The games at most, and a user's.
const MAX_GAMES: usize = 32;
const MAX_PER_USER: usize = 1;

struct Hosted {
    id: String,
    game: Game,
    owner: String,
    owner_name: String,
    file: String,
    created: Instant,
}

fn games() -> &'static Mutex<Vec<Hosted>> {
    static GAMES: Mutex<Vec<Hosted>> = Mutex::new(Vec::new());
    &GAMES
}

/// The bot's runtime: two threads of its own.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("wc3-host").enable_all().build().expect("the host bot's runtime"))
}

/// The game's `common.j` and `blizzard.j` (1.26a's): `GAME_SCRIPTS`, else
/// `game` beside `FILES_DIR` (not in it: the files' repair takes what's
/// no file's away). Blizzard's files: put on the server by hand, never
/// in this repository.
fn scripts() -> Result<&'static Scripts, String> {
    static S: OnceLock<Scripts> = OnceLock::new();
    if let Some(s) = S.get() {
        return Ok(s);
    }
    let dir = std::env::var("GAME_SCRIPTS").map(std::path::PathBuf::from).unwrap_or_else(|_| crate::files::dir().parent().unwrap_or(std::path::Path::new(".")).join("game"));
    let s = Scripts::from_folder(&dir).map_err(|e| format!("the game's scripts ({}): {e}", dir.display()))?;
    Ok(S.get_or_init(|| s))
}

fn new_id() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Over games dropped.
fn prune(list: &mut Vec<Hosted>) {
    list.retain(|h| h.game.status().state != State::Over);
}

fn json_of(h: &Hosted) -> Value {
    let s = h.game.status();
    json!({
        "id": h.id,
        "name": h.game.settings.name,
        "map": h.game.map.path.rsplit('\\').next().unwrap_or(""),
        "file": h.file,
        "owner": h.owner,
        "owner_name": h.owner_name,
        "state": s.state.name(),
        "players": s.players,
        "slots": s.slots,
        "taken": s.taken,
        "age": h.created.elapsed().as_secs(),
    })
}

/// GET /api/games: the games, newest first.
pub fn list() -> Reply {
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let list: Vec<Value> = g.iter().rev().map(json_of).collect();
    Reply::json(200, Value::Array(list).to_string())
}

/// GET /api/games/<id>: a game, and its LAN announcement (GAMEINFO, its
/// port 0: the launcher puts in its own) in base64.
pub fn one(id: &str) -> Reply {
    use base64::Engine;
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let Some(h) = g.iter().find(|h| h.id == id) else { return Reply::error(404, "no such game") };
    let mut j = json_of(h);
    j["gameinfo"] = base64::engine::general_purpose::STANDARD.encode(h.game.gameinfo(0)).into();
    Reply::json(200, j.to_string())
}

/// POST /api/games (JSON `{file, name}`): a map of the site hosted for
/// the signed-in user (a file of theirs or anyone's: a map's file).
pub async fn create(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Ok(body) = serde_json::from_slice::<Value>(&req.body) else { return Reply::error(400, "JSON") };
    let Some(file) = body["file"].as_str() else { return Reply::error(400, "file: a map's file") };
    let name: String = body["name"].as_str().unwrap_or("").trim().chars().take(31).collect();
    {
        let mut g = games().lock().expect("the games");
        prune(&mut g);
        if g.len() >= MAX_GAMES {
            return Reply::error(503, "too many games now");
        }
        if g.iter().filter(|h| h.owner == user).count() >= MAX_PER_USER {
            return Reply::error(409, "you host a game already");
        }
    }
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let Ok(Some(f)) = db.collection::<Document>("file").find_one(doc! { "_id": file, "uploading": { "$ne": true }, "gone": { "$ne": true } }).await else {
        return Reply::error(404, "no such file");
    };
    let file_name = f.get_str("name").unwrap_or("map.w3x").to_string();
    let lower = file_name.to_ascii_lowercase();
    if !(lower.ends_with(".w3x") || lower.ends_with(".w3m")) {
        return Reply::error(400, "not a map (.w3x, .w3m)");
    }
    let Ok(sha) = f.get_str("sha256") else { return Reply::error(500, "the file's bytes") };
    let path = crate::files::path_of(sha);
    let owner_name = match db.collection::<Document>("user").find_one(doc! { "_id": &user }).await {
        Ok(Some(u)) => u.get_str("global_name").or_else(|_| u.get_str("username")).unwrap_or("").to_string(),
        _ => String::new(),
    };
    let scripts = match scripts() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[games] {e}");
            return Reply::error(503, "the host has no game files");
        }
    };
    let in_game = format!("Maps\\Download\\{}", file_name.replace(['\\', '/'], "_"));
    let map = match tokio::task::spawn_blocking(move || Map::load(&path, &in_game, scripts)).await {
        Ok(Ok(m)) => m,
        Ok(Err(e)) => return Reply::error(400, &e),
        Err(_) => return Reply::error(500, "the map"),
    };
    let name = if name.is_empty() { format!("{} ({})", wc3_host::map::plain(&map.name).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(16).collect::<String>(), owner_name) } else { name };
    let game = {
        let _rt = runtime().enter();
        Game::host(Arc::new(map), Settings::new(&name))
    };
    let id = new_id();
    let mut g = games().lock().expect("the games");
    g.push(Hosted { id: id.clone(), game, owner: user, owner_name, file: file.to_string(), created: Instant::now() });
    Reply::json(201, json_of(g.last().unwrap()).to_string())
}

/// POST /api/games/<id>/start: the owner starts it (as `!start`).
pub async fn start(req: &Req, id: &str) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let g = games().lock().expect("the games");
    let Some(h) = g.iter().find(|h| h.id == id) else { return Reply::error(404, "no such game") };
    if h.owner != user {
        return Reply::error(403, "not your game");
    }
    h.game.start();
    Reply::json(200, "null".into())
}

/// GET /api/play?game=<id>: a player's connection to the game, a
/// WebSocket of binary messages (the game's bytes both ways). Signed in
/// by a token (`Authorization: Bearer`, the launcher's), the game's
/// owner is its owner here too (`!start` theirs); anyone else may join.
/// No cookies: a page of another site can't act as the user.
pub async fn play(mut request: hyper::Request<hyper::body::Incoming>, req: &Req) -> hyper::Response<crate::http::Body> {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_tungstenite::tungstenite::{Message, handshake::derive_accept_key, protocol::Role};
    let fail = |status: u16, why: &str| Reply::error(status, why).into_response();
    let id = req.query("game").unwrap_or_default();
    let game = {
        let mut g = games().lock().expect("the games");
        prune(&mut g);
        g.iter().find(|h| h.id == id).map(|h| (h.game.clone(), h.owner.clone()))
    };
    let Some((game, owner)) = game else { return fail(404, "no such game") };
    let user = match req.header("authorization").is_some() {
        true => crate::auth::user_id(req).await,
        false => None,
    };
    let is_owner = user.as_deref() == Some(owner.as_str());
    let (Some(key), true) = (req.header("sec-websocket-key"), req.header("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket"))) else {
        return fail(400, "a WebSocket");
    };
    let accept = derive_accept_key(key.as_bytes());
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        let Ok(io) = upgrade.await else { return };
        let ws = tokio_tungstenite::WebSocketStream::from_raw_socket(hyper_util::rt::TokioIo::new(io), Role::Server, None).await;
        let (mut ws_tx, mut ws_rx) = ws.split();
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        {
            let _rt = runtime().enter();
            game.connect(theirs, is_owner);
        }
        let (mut rd, mut wr) = tokio::io::split(ours);
        let mut buf = vec![0u8; 16 * 1024];
        let mut ping = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            tokio::select! {
                n = rd.read(&mut buf) => match n {
                    Ok(0) | Err(_) => break,
                    Ok(n) => if ws_tx.send(Message::binary(buf[..n].to_vec())).await.is_err() { break },
                },
                m = ws_rx.next() => match m {
                    Some(Ok(Message::Binary(b))) => if wr.write_all(&b).await.is_err() { break },
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                },
                _ = ping.tick() => if ws_tx.send(Message::Ping(Default::default())).await.is_err() { break },
            }
        }
        let _ = wr.shutdown().await;
        let _ = ws_tx.close().await;
    });
    Reply::new(101, "text/plain", "")
        .header("Upgrade", "websocket".into())
        .header("Connection", "Upgrade".into())
        .header("Sec-WebSocket-Accept", accept)
        .into_response()
}
