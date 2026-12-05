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
use wc3_host::{Change, Game, Kind, Lobby as Slots, Map, Scripts, Settings, State};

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
    /// The map's post (the one its file is a version of).
    post: Option<String>,
    created: Instant,
    members: Vec<Member>,
    /// (number, who, text).
    chat: Vec<(u64, String, String)>,
    said: u64,
    lobby: Lobby,
    /// The map's slots: who's in which, what each chose (the game's
    /// lobby's rules, wc3-host's `Lobby`); the bot's when the game starts.
    slots: Slots,
    /// Since when the lobby has had nobody in it.
    empty_since: Option<Instant>,
}

impl Hosted {
    /// The lobby as time goes: who's gone, the countdown's end.
    fn tick(&mut self) {
        if self.lobby == Lobby::Open {
            for m in self.members.iter().filter(|m| m.seen.elapsed() >= GONE) {
                self.slots.leave(&m.name);
            }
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
                self.game.arrange(&self.slots);
                gather(self.game.clone(), self.members.len());
            }
        }
    }

    fn say(&mut self, who: &str, text: &str) {
        self.said += 1;
        let text: String = text.chars().take(200).collect();
        crate::chat::publish(&format!("game:{}", self.id), &json!({ "id": self.said.to_string(), "user": "", "name": who, "text": &text, "at": Value::Null }));
        self.chat.push((self.said, who.to_string(), text));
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
        if self.lobby != Lobby::Open || self.slots.room() == 0 {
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
        self.slots.enter(&name)?;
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
pub async fn user_name(user: &str) -> String {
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
        "post": h.post,
        "owner": h.owner,
        "owner_name": h.owner_name,
        "state": s.state.name(),
        "players": s.players,
        // Before the game: the site's lobby's (its players and computers, its slots not closed).
        "slots": if s.state == State::Lobby { h.slots.slots.slots.iter().filter(|x| x.status != wc3_host::packet::SLOT_CLOSED).count() } else { s.slots as usize },
        "taken": if s.state == State::Lobby { (0..h.slots.names.len()).filter(|&i| h.slots.names[i].is_some() || h.slots.slots.slots[i].computer == 1).count() } else { s.taken as usize },
        "age": h.created.elapsed().as_secs(),
        "file_name": h.file_name,
        "members": h.members.iter().map(|m| json!({ "name": m.name, "owner": m.user == h.owner })).collect::<Vec<_>>(),
        "layout": match h.slots.slots.layout { 0 => "melee", 3 => "fixed", _ => "forces" },
        // The forces' names (custom forces; melee: "Team 1" ... the launcher's).
        "teams": if h.slots.melee() { Vec::new() } else { h.slots.forces.clone() },
        "lobby_slots": slots_json(h),
        "lobby": match h.lobby { Lobby::Open => "open", Lobby::Countdown(_) => "countdown", Lobby::Go => "go" },
        "left": match h.lobby { Lobby::Countdown(t) => COUNTDOWN.saturating_sub(t.elapsed()).as_secs_f32().ceil() as u64, _ => 0 },
    })
}

/// The lobby's slots: each `kind` (player, open, closed, computer), its
/// player's name (and whether they own the game) or computer's level
/// (`ai`: 0 easy, 1 normal, 2 insane), team, colour (0 red .. 11 brown),
/// race (human, orc, undead, nightelf, random; `race_chosen`: the map lets
/// it be chosen), handicap.
fn slots_json(h: &Hosted) -> Value {
    let l = &h.slots;
    l.slots
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let name = l.names[i].as_deref();
            let kind = match (name, s.status, s.computer) {
                (Some(_), ..) => "player",
                (None, _, 1) => "computer",
                (None, 1, _) => "closed",
                _ => "open",
            };
            let race = match s.race & 0x3F {
                0x01 => "human",
                0x02 => "orc",
                0x04 => "nightelf",
                0x08 => "undead",
                _ => "random",
            };
            let owner = name.is_some_and(|n| h.members.iter().any(|m| m.name == n && m.user == h.owner));
            json!({ "kind": kind, "name": name, "owner": owner, "ai": s.ai, "team": s.team, "color": s.color, "race": race, "race_chosen": l.race_chosen(i), "handicap": s.handicap })
        })
        .collect::<Vec<_>>()
        .into()
}

fn race_of(name: &str) -> Option<u8> {
    Some(match name {
        "human" => 0x01,
        "orc" => 0x02,
        "nightelf" => 0x04,
        "undead" => 0x08,
        "random" => 0x20,
        _ => return None,
    })
}

/// GET /api/games: the games, newest first.
pub fn list() -> Reply {
    Reply::json(200, list_value().to_string())
}

/// The games, newest first (`/api/games`'s, the live connection's `games`).
pub fn list_value() -> Value {
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    Value::Array(g.iter().rev().map(json_of).collect())
}

/// Woken when a game changed by someone's act (the live connections send
/// what they watch again; what time changes they see within 300 ms).
pub fn changed() -> &'static tokio::sync::Notify {
    static CHANGED: tokio::sync::Notify = tokio::sync::Notify::const_new();
    &CHANGED
}

/// GET /api/games/<id>: a game with its lobby's chat, and its LAN
/// announcement (GAMEINFO, its port 0: the launcher puts in its own) in
/// base64. Asked by a player of its lobby, it keeps them in it, and says
/// their name in the game (`you`).
pub async fn one(req: &Req, id: &str) -> Reply {
    let user = crate::auth::user_id(req).await;
    match one_value(id, user.as_deref(), &seat(req)) {
        Some(j) => Reply::json(200, j.to_string()),
        None => Reply::error(404, "no such game"),
    }
}

/// A game as `user`'s window `seat` sees it (`/api/games/<id>`'s, the live
/// connection's `game`): watched by a player of its lobby, it keeps them in it.
pub fn one_value(id: &str, user: Option<&str>, seat: &str) -> Option<Value> {
    use base64::Engine;
    let mut g = games().lock().expect("the games");
    prune(&mut g);
    let h = g.iter_mut().find(|h| h.id == id)?;
    let mut you = Value::Null;
    if let Some(m) = user.and_then(|u| h.members.iter_mut().find(|m| m.user == u && m.seat == seat)) {
        m.seen = Instant::now();
        you = m.name.clone().into();
    }
    let mut j = json_of(h);
    j["you"] = you;
    j["chat"] = h.chat.iter().map(|(n, who, text)| json!({ "n": n, "name": who, "text": text })).collect::<Vec<_>>().into();
    j["gameinfo"] = base64::engine::general_purpose::STANDARD.encode(h.game.gameinfo(0)).into();
    Some(j)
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
    let map_post = crate::posts::map_of_file(file).await;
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
    let (map_slots, map_forces) = (map.slots.clone(), map.forces.clone());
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
        post: map_post,
        created: Instant::now(),
        members: Vec::new(),
        chat: Vec::new(),
        said: 0,
        lobby: Lobby::Open,
        slots: Slots::new(&map_slots, &map_forces),
        empty_since: None,
    };
    h.enter(&user, &seat(req), &owner_name);
    g.push(h);
    changed().notify_waiters();
    Reply::json(201, json_of(g.last().unwrap()).to_string())
}

/// POST /api/games/<id>/<what>, a player of its lobby: `join` (its
/// players' names in the game for the lobby's name of theirs), `leave`,
/// `say` (JSON `{text}`), `start` (the owner: the countdown).
pub async fn act(req: &Req, id: &str, what: &str) -> Reply {
    let r = act_on(req, id, what).await;
    changed().notify_waiters();
    r
}

async fn act_on(req: &Req, id: &str, what: &str) -> Reply {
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
            h.slots.leave(&m.name);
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
        // The slots (JSON `{slot, ...}`), while the lobby's open: `slot`
        // a free one taken; `set` a slot's `team`, `color`, `race` or
        // `handicap` (one's own; a computer's, the owner); `kind` (the
        // owner) a slot without a player made `open`, `closed` or a
        // `computer` (`ai`).
        "slot" | "set" | "kind" => {
            if h.lobby != Lobby::Open {
                return Reply::error(409, "started");
            }
            let Ok(body) = serde_json::from_slice::<Value>(&req.body) else { return Reply::error(400, "JSON") };
            let Some(slot) = body["slot"].as_u64().map(|s| s as usize) else { return Reply::error(400, "slot") };
            let name = h.members[member.unwrap()].name.clone();
            let owner = h.owner == user;
            let r = match what {
                "slot" => h.slots.take(&name, slot),
                "set" => {
                    let mine = h.slots.slot_of(&name) == Some(slot);
                    let computer = h.slots.slots.slots.get(slot).is_some_and(|s| s.computer == 1);
                    if !(mine || owner && computer) {
                        return Reply::error(403, "not your slot");
                    }
                    let n = |k: &str| body[k].as_u64().map(|v| v.min(255) as u8);
                    let change = if let Some(t) = n("team") {
                        Change::Team(t)
                    } else if let Some(c) = n("color") {
                        Change::Color(c)
                    } else if let Some(r) = body["race"].as_str().and_then(race_of) {
                        Change::Race(r)
                    } else if let Some(v) = n("handicap") {
                        Change::Handicap(v)
                    } else {
                        return Reply::error(400, "team, color, race or handicap");
                    };
                    h.slots.change(slot, change)
                }
                _ if !owner => return Reply::error(403, "not your game"),
                _ => {
                    let kind = match body["kind"].as_str() {
                        Some("open") => Kind::Open,
                        Some("closed") => Kind::Closed,
                        Some("computer") => Kind::Computer(body["ai"].as_u64().unwrap_or(1).min(255) as u8),
                        _ => return Reply::error(400, "kind: open, closed or computer"),
                    };
                    h.slots.set_kind(slot, kind)
                }
            };
            match r {
                Ok(()) => Reply::json(200, slots_json(h).to_string()),
                Err(e) => Reply::error(409, e),
            }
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

/// GET /api/maps: the one list where people look for what to play (the
/// site's Games page, the launcher's list): the posts tagged #map, each its
/// newest map file (.w3x, .w3m), what the map's w3i says (`map`: its name,
/// author, description, the players it takes, its layout and forces; none
/// if it can't be read) and the games hosted from it now (`games`, each as
/// `/api/games` gives it). Asked: `q` (words, as `/api/posts` finds them),
/// `players=<from>-<to>` (the players the map takes), `layout=melee|custom`,
/// `hosted=1` (only those with a game now); the hosted first, then the
/// newest; `offset` and `limit` (60, at most 200) a page of them. JSON
/// `{maps, total}`.
pub async fn maps(req: &Req) -> Reply {
    let mut query = vec![("tags", "map".to_string())];
    if let Some(q) = req.query("q") {
        query.push(("q", q));
    }
    let lang = crate::tags::lang(req);
    let is_map = |n: &str| {
        let n = n.to_ascii_lowercase();
        n.ends_with(".w3x") || n.ends_with(".w3m")
    };
    let players = req.query("players").and_then(|p| {
        let (a, b) = p.split_once('-').unwrap_or((&p, &p));
        Some((a.trim().parse::<u64>().ok()?, b.trim().parse::<u64>().ok()?))
    });
    let layout = req.query("layout").filter(|l| l == "melee" || l == "custom");
    let hosted = req.query("hosted").is_some_and(|h| h == "1");
    let games = list_value();
    let games = games.as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    // Every map post (a page of `/api/posts` at a time): what's asked is
    // what the maps' files say, not the posts.
    let mut before: Option<String> = None;
    for _ in 0..40 {
        let mut q = query.clone();
        if let Some(b) = &before {
            q.push(("before", b.clone()));
        }
        let (status, body) = crate::posts::list(&Req::internal("posts", &q, &lang)).await.read().await;
        if status >= 400 {
            return Reply::json(status, String::from_utf8_lossy(&body).into_owned());
        }
        let posts: Vec<Value> = serde_json::from_slice(&body).unwrap_or_default();
        before = posts.last().and_then(|p| p["id"].as_str()).map(String::from);
        for p in &posts {
            let file = if p["latest"].is_object() { &p["latest"] } else { p["files"].as_array().and_then(|f| f.iter().find(|f| f["name"].as_str().is_some_and(is_map))).unwrap_or(&Value::Null) };
            let (Some(id), Some(name)) = (file["id"].as_str(), file["name"].as_str()) else { continue };
            if !is_map(name) {
                continue;
            }
            let info = map_info(id).await;
            if let Some((a, b)) = players {
                let n = info["players"].as_u64().unwrap_or(0);
                if n < a || n > b {
                    continue;
                }
            }
            if let Some(l) = &layout {
                if (info["layout"] == "melee") != (l == "melee") {
                    continue;
                }
            }
            let here: Vec<Value> = games.iter().filter(|g| g["post"] == p["id"]).cloned().collect();
            if hosted && here.is_empty() {
                continue;
            }
            out.push(json!({
                "post": p["id"],
                "title": p["title"],
                "author": p["author"]["name"],
                "preview": p["preview"]["url"],
                "minimap": p["minimap"]["url"],
                "file": id,
                "file_name": name,
                "size": file["size"],
                "version": file["version"],
                "map": info,
                "games": here,
            }));
        }
        if posts.len() < crate::posts::PAGE as usize || before.is_none() {
            break;
        }
    }
    // The hosted first (stable: the newest first among each).
    out.sort_by_key(|m| std::cmp::Reverse(m["games"].as_array().map_or(0, Vec::len)));
    let total = out.len();
    let offset = req.query("offset").and_then(|o| o.parse::<usize>().ok()).unwrap_or(0);
    let limit = req.query("limit").and_then(|o| o.parse::<usize>().ok()).unwrap_or(60).min(200);
    let page: Vec<Value> = out.into_iter().skip(offset).take(limit).collect();
    Reply::json(200, json!({ "maps": page, "total": total }).to_string())
}

/// What a map file's w3i says (kept by its bytes' hash: read once).
async fn map_info(file: &str) -> Value {
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Value>>> = OnceLock::new();
    static BY_FILE: OnceLock<Mutex<std::collections::HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    // A file's bytes never change: its info kept by its id too (no asking the database).
    let by_file = BY_FILE.get_or_init(Default::default);
    if let Some(v) = by_file.lock().expect("the maps' info").get(file) {
        return v.clone();
    }
    let v = map_info_read(file, cache).await;
    by_file.lock().expect("the maps' info").insert(file.to_string(), v.clone());
    v
}

async fn map_info_read(file: &str, cache: &Mutex<std::collections::HashMap<String, Value>>) -> Value {
    let Some(db) = crate::db() else { return Value::Null };
    let Ok(Some(f)) = db.collection::<Document>("file").find_one(doc! { "_id": file }).await else { return Value::Null };
    let Ok(sha) = f.get_str("sha256").map(String::from) else { return Value::Null };
    if let Some(v) = cache.lock().expect("the maps' info").get(&sha) {
        return v.clone();
    }
    let path = crate::files::path_of(&sha);
    let v = match tokio::task::spawn_blocking(move || wc3_host::map::info(&path)).await {
        Ok(Ok(i)) => json!({
            "name": i.name,
            "author": i.author,
            "description": i.description.chars().take(1000).collect::<String>(),
            "players": i.players,
            "layout": match i.slots.layout { 0 => "melee", 3 => "fixed", _ => "forces" },
            "forces": i.forces,
        }),
        _ => Value::Null,
    };
    cache.lock().expect("the maps' info").insert(sha, v.clone());
    v
}

/// A game's chat (its lobby's, on through the game), the lines after `after`
/// (their `n`), or none: no such game.
pub fn chat(id: &str, after: u64) -> Option<Vec<Value>> {
    let g = games().lock().expect("the games");
    let h = g.iter().find(|h| h.id == id)?;
    Some(h.chat.iter().filter(|(n, ..)| *n > after).map(|(n, who, text)| json!({ "id": n.to_string(), "user": "", "name": who, "text": text, "at": Value::Null })).collect())
}

/// `text` said in game `id`'s chat by `user`'s window `seat` (a player of it).
pub fn say_as(user: &str, seat: &str, id: &str, text: &str) -> Result<(), (u16, &'static str)> {
    let mut g = games().lock().expect("the games");
    let h = g.iter_mut().find(|h| h.id == id).ok_or((404, "no such game"))?;
    let m = h.members.iter().find(|m| m.user == user && m.seat == seat).ok_or((403, "not in this game"))?;
    let name = m.name.clone();
    h.say(&name, text);
    Ok(())
}
