//! The game's models and textures put into the asset store (README
//! "Asset store", step 5): Warcraft III 1.26a's unit and doodad models
//! (`Units\`, `Doodads\`, portraits too) and the textures they name, each
//! uploaded as an asset marked the game's (`X-As: asset`, `X-Game: 1`:
//! shown, never given) and not counted in the uploader's room (`exempt`),
//! each a post of its own: its path the title and `<gamepath>`, author
//! Blizzard, a model's or a texture's (`<model></model>`,
//! `<texture></texture>`: its tag with it); a model's post links its
//! textures'. The models as the game has them (their paths the game's:
//! nothing renamed). The uploader needs the rights `game_files` and
//! `files` (a bot's token: new-bot.sh, its rights given in Administration).
//!
//!   cargo run --release --example import_game -- <game folder> <site> <token> <state.json> [limit]
//!
//! What's done is kept in `state.json` (a path: its file and post): run
//! again, it goes on where it stopped; `limit`: at most this many models
//! this run (a try).

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// The game's archives, lowest first (a later one's file wins).
const ARCHIVES: [&str; 3] = ["War3.mpq", "War3x.mpq", "War3Patch.mpq"];

struct Game(Vec<storm_rs::MpqArchive>);

impl Game {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.iter().rev().find(|a| a.has_file(name)).and_then(|a| a.read_file(name).ok())
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct State {
    /// A path as the game names it, lowercase: `[file id, post id]`.
    done: BTreeMap<String, (String, String)>,
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, site, token, state_path, rest @ ..] = &args[..] else {
        eprintln!("usage: import_game <game folder> <site> <token> <state.json> [limit]");
        std::process::exit(2);
    };
    let limit: usize = rest.first().and_then(|l| l.parse().ok()).unwrap_or(usize::MAX);
    let archives: Vec<storm_rs::MpqArchive> = ARCHIVES.iter().filter_map(|n| storm_rs::MpqArchive::open(Path::new(game).join(n)).ok()).collect();
    if archives.len() != ARCHIVES.len() {
        eprintln!("{game}: not 1.26a's folder (War3.mpq, War3x.mpq, War3Patch.mpq)");
        std::process::exit(1);
    }
    let names: std::collections::BTreeSet<String> = archives
        .iter()
        .flat_map(|a| a.list_files())
        .filter(|f| {
            let l = f.to_ascii_lowercase();
            (l.starts_with("units\\") || l.starts_with("doodads\\")) && l.ends_with(".mdx")
        })
        .collect();
    let game = Game(archives);
    let mut state: State = std::fs::read(state_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let http = reqwest::Client::new();
    let site = site.trim_end_matches('/');
    let save = |s: &State| std::fs::write(state_path, serde_json::to_vec_pretty(s).unwrap()).expect("the state file");
    // The rights first: nothing uploaded that couldn't be finished.
    let me: Value = match http.get(format!("{site}/api/me")).bearer_auth(token).send().await {
        Ok(r) => r.json().await.unwrap_or(Value::Null),
        Err(e) => {
            eprintln!("{site}: {e}");
            std::process::exit(1);
        }
    };
    let rights: Vec<&str> = me["rights"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let lacking: Vec<&str> = ["game_files", "files"].into_iter().filter(|r| !rights.contains(r)).collect();
    if !lacking.is_empty() {
        eprintln!("{}: the token's user lacks the rights {}", me["name"].as_str().unwrap_or("?"), lacking.join(", "));
        std::process::exit(1);
    }
    eprintln!("{} models", names.len());

    // A request sent, kept under the site's rate (nginx: 10 a second):
    // one each 150 ms, and on 429 again after a pause.
    async fn send(make: impl Fn() -> reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        for wait in [0u64, 2, 5, 10, 30, 60] {
            tokio::time::sleep(std::time::Duration::from_millis(150 + wait * 1000)).await;
            let r = make().send().await.map_err(|e| e.to_string())?;
            if r.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
                return Ok(r);
            }
        }
        Err("429 Too Many Requests, again and again".into())
    }

    // An upload (the game's, exempt) and its post: kept in the state.
    async fn put(http: &reqwest::Client, site: &str, token: &str, path: &str, bytes: Vec<u8>, kind: &str, text: &str) -> Result<(String, String), String> {
        let name = path.rsplit('\\').next().unwrap_or(path).to_string();
        let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect();
        let r = send(|| {
            http.post(format!("{site}/api/files"))
                .bearer_auth(token)
                .header("X-Name", &enc)
                .header("X-As", "asset")
                .header("X-Game", "1")
                .header("Content-Length", bytes.len())
                .body(bytes.clone())
        })
        .await?;
        let ok = r.status().is_success();
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if !ok {
            return Err(format!("{path}: {}", v["error"]));
        }
        let file = v["id"].as_str().unwrap_or("").to_string();
        let r = send(|| http.put(format!("{site}/api/files/{file}")).bearer_auth(token).json(&json!({"exempt": true}))).await?;
        if !r.status().is_success() {
            return Err(format!("{path}: exempt: {}", r.text().await.unwrap_or_default()));
        }
        let head = format!("<title>{path}</title>\n<{kind}></{kind}>\n<author>Blizzard</author>\n<gamepath>{path}</gamepath>\n<files>{file}</files>");
        let body = if text.is_empty() { head } else { format!("{head}\n\n{text}") };
        let r = send(|| http.post(format!("{site}/api/posts")).bearer_auth(token).json(&json!({"text": &body}))).await?;
        let ok = r.status().is_success();
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if !ok {
            return Err(format!("{path}: the post: {}", v["error"]));
        }
        Ok((file, v["id"].as_str().unwrap_or("").to_string()))
    }

    let (mut models, mut textures, mut missing, mut failed) = (0, 0, Vec::new(), Vec::new());
    for model in &names {
        if models >= limit {
            break;
        }
        let key = model.to_ascii_lowercase();
        if state.done.contains_key(&key) {
            continue;
        }
        let Some(bytes) = game.read(model) else { continue };
        let m = match mdx_rs::parse(&bytes) {
            Ok(m) => m,
            Err(e) => {
                failed.push(format!("{model}: {e}"));
                continue;
            }
        };
        // Its textures first (each once), their posts linked from its.
        let mut links = Vec::new();
        for (_, path) in mdx_rs::parts::files(&m) {
            let path = path.replace('/', "\\");
            let tkey = path.to_ascii_lowercase();
            if !tkey.ends_with(".blp") && !tkey.ends_with(".tga") {
                continue;
            }
            if !state.done.contains_key(&tkey) {
                let Some(b) = game.read(&path) else {
                    missing.push(format!("{model}: {path}"));
                    continue;
                };
                match put(&http, site, token, &path, b, "texture", "").await {
                    Ok(done) => {
                        state.done.insert(tkey.clone(), done);
                        textures += 1;
                        save(&state);
                    }
                    Err(e) => {
                        failed.push(e);
                        continue;
                    }
                }
            }
            let line = format!("- [{path}](/post/{})", state.done[&tkey].1);
            if !links.contains(&line) {
                links.push(line);
            }
        }
        let text = if links.is_empty() { String::new() } else { format!("Textures:\n\n{}", links.join("\n")) };
        match put(&http, site, token, model, bytes, "model", &text).await {
            Ok(done) => {
                state.done.insert(key, done);
                models += 1;
                save(&state);
                if models % 50 == 0 {
                    eprintln!("{models} models, {textures} textures");
                }
            }
            Err(e) => failed.push(e),
        }
    }
    eprintln!("this run: {models} models, {textures} textures; {} named but not in the game, {} failed", missing.len(), failed.len());
    for f in failed.iter().chain(&missing).take(30) {
        eprintln!("  {f}");
    }
}
