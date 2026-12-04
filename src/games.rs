//! Games hosted for wc3-launcher's lobby: the host bot (wc3-host) in this
//! binary, on a runtime of its own (its threads apart from the site's
//! handlers: a busy page never holds a turn back). A game is a map of the
//! site's (a file) hosted for whoever made it.
//!
//! The lobby is here and in the launchers, not in the game: its players
//! (signed in, each the launcher's poll of `GET /api/games/<id>` keeping
//! them in it), its chat and its countdown, started by the owner. When it
//! ends each launcher starts the game, which joins with no menu
//! (wc3-run's `WC3RUN_JOIN`) by a WebSocket (`/api/play?game=<id>`) whose
//! binary messages are the game's TCP bytes, carried by the launcher; once
//! all are in (or a minute went by), the bot starts it at once: no
//! countdown of its own, the game loads.

use crate::http::{Reply, Req};
use mongodb::bson::{Document, doc};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wc3_host::{Game, Map, Scripts, Settings, State};

/// The games at most, and a user's.
const MAX_GAMES: usize = 32;
const MAX_PER_USER: usize = 1;
/// The lobby's countdown.
const COUNTDOWN: Duration = Duration::from_secs(5);
/// A player whose launcher hasn't asked for so long is out of the lobby.
const GONE: Duration = Duration::from_secs(15);
/// How long the bot waits for the players' games after the countdown.
const GATHER: Duration = Duration::from_secs(60);
/// A lobby with nobody in it ends after so long (also before the first).
const IDLE: Duration = Duration::from_secs(10 * 60);
/// The chat's lines kept.
const CHAT: usize = 50;

/// A player of a lobby: a user and a window of theirs (its launcher's
/// `seat`, made at random as it starts): one user may play in several
/// windows, or on two machines.
struct Member {
    user: String,
    seat: String,
    /// The name in the game: the site's, 15 bytes at most, none twice.
    name: String,
    seen: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Lobby {
    Open,
    /// Counting down since.
    Countdown(Instant),
    /// The players' games started.
    Go,
}

struct Hosted {
    id: String,
    game: Game,
    owner: String,
    owner_name: String,
    file: String,
    file_name: String,
    created: Instant,
    members: Vec<Member>,
    /// (number, who, text).
    chat: Vec<(u64, String, String)>,
    said: u64,
    lobby: Lobby,
    /// Since when the lobby has had nobody in it.
    empty_since: Option<Instant>,
}

impl Hosted {
    /// The lobby as time goes: who's gone, the countdown's end.
    fn tick(&mut self) {
        if self.lobby == Lobby::Open {
            self.members.retain(|m| m.seen.elapsed() < GONE);
            // The bot's players come after the lobby: its own idle end
            // can't tell an empty lobby, this one does.
            match (self.members.is_empty(), self.empty_since) {
                (false, _) => self.empty_since = None,
                (true, None) => self.empty_since = Some(Instant::now()),
                (true, Some(t)) if t.elapsed() > IDLE => self.game.end(),
                _ => {}
            }
        }
        if let Lobby::Countdown(t) = self.lobby {
            if t.elapsed() >= COUNTDOWN {
                self.lobby = Lobby::Go;
                gather(self.game.clone(), self.members.len());
            }
        }
    }

    fn say(&mut self, who: &str, text: &str) {
        self.said += 1;
        self.chat.push((self.said, who.to_string(), text.chars().take(200).collect()));
        if self.chat.len() > CHAT {
            self.chat.remove(0);
        }
    }

    /// `user`'s window `seat` in the lobby (if there's room): its name in the game.
    fn enter(&mut self, user: &str, seat: &str, site_name: &str) -> Option<String> {
        if let Some(m) = self.members.iter_mut().find(|m| m.user == user && m.seat == seat) {
            m.seen = Instant::now();
            return Some(m.name.clone());
        }
        if self.lobby != Lobby::Open || self.members.len() >= self.game.status().slots {
            return None;
        }
        let base = game_name(site_name);
        let mut name = base.clone();
        let mut n = 2;
        while self.members.iter().any(|m| m.name.eq_ignore_ascii_case(&name)) {
            let tail = format!("{n}");
            name = format!("{}{tail}", cut(&base, 15 - tail.len()));
            n += 1;
        }
        self.members.push(Member { user: user.to_string(), seat: seat.to_string(), name: name.clone(), seen: Instant::now() });
        let line = format!("{name} joined");
        self.say("", &line);
        Some(name)
    }
}

/// `s` cut to `n` bytes at a character's end.
fn cut(s: &str, n: usize) -> &str {
    let mut end = s.len().min(n);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// A site's name as the game takes a player's: 15 bytes, no spaces at the ends.
fn game_name(site: &str) -> String {
    let s: String = site.chars().filter(|c| !c.is_control()).collect();
    let s = cut(s.trim(), 15).trim().to_string();
    if s.is_empty() { "Player".into() } else { s }
}

/// After the countdown: the bot starts once the lobby's `n` players are in
/// the game (or a minute went by, with those who are).
fn gather(game: Game, n: usize) {
    runtime().spawn(async move {
        let until = Instant::now() + GATHER;
        loop {
            let s = game.status();
            if s.state != State::Lobby {
                return;
            }
            if s.players.len() >= n || Instant::now() > until && !s.players.is_empty() {
                game.start();
            }
            // Nobody came: the game given up.
            if Instant::now() > until + GATHER {
                game.end();
                return;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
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

/// A user's name as the site shows it.
async fn user_name(user: &str) -> String {
    let Some(db) = crate::db() else { return String::new() };
    match db.collection::<Document>("user").find_one(doc! { "_id": user }).await {
        Ok(Some(u)) => u.get_str("global_name").ok().filter(|n| !n.is_empty()).or_else(|| u.get_str("username").ok()).unwrap_or("").to_string(),
        _ => String::new(),
    }
}

/// The player's window (`?seat=`, its launcher's), none for one alone.
fn seat(req: &Req) -> String {
    req.query("seat").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).take(32).collect()
}

fn new_id() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Over games dropped, the others' lobbies on time.
fn prune(list: &mut Vec<Hosted>) {
    list.retain(|h| h.game.status().state != State::Over);
    for h in list.iter_mut() {
        h.tick();
    }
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
        "file_name": h.file_name,
        "members": h.members.iter().map(|m| json!({ "name": m.name, "owner": m.user == h.owner })).collect::<Vec<_>>(),
        "lobby": match h.lobby { Lobby::Open => "open", Lobby::Countdown(_) => "countdown", Lobby::Go => "go" },
        "left": match h.lobby { Lobby::Countdown(t) => COUNTDOWN.saturating_sub(t.elapsed()).as_secs_f32().ceil() as u64, _ => 0 },
    })
}

/// GET /api/games: the games, newest first.
pub fn list() -> Reply {
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let list: Vec<Value> = g.iter().rev().map(json_of).collect();
    Reply::json(200, Value::Array(list).to_string())
}

/// GET /api/games/<id>: a game with its lobby's chat, and its LAN
/// announcement (GAMEINFO, its port 0: the launcher puts in its own) in
/// base64. Asked by a player of its lobby, it keeps them in it, and says
/// their name in the game (`you`).
pub async fn one(req: &Req, id: &str) -> Reply {
    use base64::Engine;
    let user = crate::auth::user_id(req).await;
    let seat = seat(req);
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let Some(h) = g.iter_mut().find(|h| h.id == id) else { return Reply::error(404, "no such game") };
    let mut you = Value::Null;
    if let Some(m) = user.and_then(|u| h.members.iter_mut().find(|m| m.user == u && m.seat == seat)) {
        m.seen = Instant::now();
        you = m.name.clone().into();
    }
    let mut j = json_of(h);
    j["you"] = you;
    j["chat"] = h.chat.iter().map(|(n, who, text)| json!({ "n": n, "name": who, "text": text })).collect::<Vec<_>>().into();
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
    let owner_name = user_name(&user).await;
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
        let mut settings = Settings::new(&name);
        settings.countdown = Duration::ZERO;
        // The lobby's idle end is the site's (none of its players are the
        // bot's before the start).
        settings.idle = Duration::from_secs(24 * 3600);
        Game::host(Arc::new(map), settings)
    };
    let id = new_id();
    let mut g = games().lock().expect("the games");
    let mut h = Hosted {
        id: id.clone(),
        game,
        owner: user.clone(),
        owner_name: owner_name.clone(),
        file: file.to_string(),
        file_name,
        created: Instant::now(),
        members: Vec::new(),
        chat: Vec::new(),
        said: 0,
        lobby: Lobby::Open,
        empty_since: None,
    };
    h.enter(&user, &seat(req), &owner_name);
    g.push(h);
    Reply::json(201, json_of(g.last().unwrap()).to_string())
}

/// POST /api/games/<id>/<what>, a player of its lobby: `join` (its
/// players' names in the game for the lobby's name of theirs), `leave`,
/// `say` (JSON `{text}`), `start` (the owner: the countdown).
pub async fn act(req: &Req, id: &str, what: &str) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let site_name = if what == "join" { user_name(&user).await } else { String::new() };
    let seat = seat(req);
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let Some(h) = g.iter_mut().find(|h| h.id == id) else { return Reply::error(404, "no such game") };
    let member = h.members.iter().position(|m| m.user == user && m.seat == seat);
    match what {
        "join" => match h.enter(&user, &seat, &site_name) {
            Some(name) => Reply::json(200, json!({ "you": name }).to_string()),
            None => Reply::error(409, "the game is full or started"),
        },
        _ if member.is_none() => Reply::error(403, "not in this game"),
        "leave" => {
            let m = h.members.remove(member.unwrap());
            if h.lobby == Lobby::Open {
                let line = format!("{} left", m.name);
                h.say("", &line);
            }
            Reply::json(200, "null".into())
        }
        "say" => {
            let Ok(body) = serde_json::from_slice::<Value>(&req.body) else { return Reply::error(400, "JSON") };
            let text = body["text"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                return Reply::error(400, "text");
            }
            let name = h.members[member.unwrap()].name.clone();
            h.say(&name, text);
            Reply::json(200, "null".into())
        }
        "start" if h.owner != user => Reply::error(403, "not your game"),
        "start" if h.lobby != Lobby::Open => Reply::error(409, "started"),
        "start" => {
            h.lobby = Lobby::Countdown(Instant::now());
            h.say("", "The game starts in 5 seconds");
            Reply::json(200, "null".into())
        }
        _ => Reply::error(404, "no such action"),
    }
}

/// GET /api/play?game=<id>: a player's connection to the game, a
/// WebSocket of binary messages (the game's bytes both ways). Signed in
/// by a token (`Authorization: Bearer`, the launcher's): the lobby's
/// players only.
/// No cookies: a page of another site can't act as the user.
pub async fn play(mut request: hyper::Request<hyper::body::Incoming>, req: &Req) -> hyper::Response<crate::http::Body> {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_tungstenite::tungstenite::{Message, handshake::derive_accept_key, protocol::Role};
    let fail = |status: u16, why: &str| Reply::error(status, why).into_response();
    let id = req.query("game").unwrap_or_default();
    let user = match req.header("authorization").is_some() {
        true => crate::auth::user_id(req).await,
        false => None,
    };
    let Some(user) = user else { return fail(401, "sign in") };
    let game = {
        let mut g = games().lock().expect("the games");
        prune(&mut g);
        let seat = seat(req);
        g.iter().find(|h| h.id == id).map(|h| (h.game.clone(), h.owner.clone(), h.members.iter().any(|m| m.user == user && m.seat == seat)))
    };
    let Some((game, owner, member)) = game else { return fail(404, "no such game") };
    if !member {
        return fail(403, "not in this game's lobby");
    }
    let is_owner = user == owner;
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
