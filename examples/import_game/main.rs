//! The game's models and textures put into the asset store (README
//! "Asset store", step 5): Warcraft III 1.26a's unit and doodad models
//! (`Units\`, `Doodads\`, portraits too) and the textures they name, each
//! uploaded as an asset marked the game's (`X-As: asset`, `X-Game: 1`:
//! shown, never given) and not counted in the uploader's room (`exempt`),
//! each a post of its own: author Blizzard, `<gamepath>` its path, a
//! model's or a texture's (`<model></model>`, `<texture></texture>`: its
//! tag with it); a model named, described and tagged as the game's
//! tables say (game_data.rs: its race, a unit, hero, building, doodad,
//! destructable, its category and tilesets), a texture by its file, its
//! tags its models' (the site shows a model's textures and a texture's
//! models by themselves, their posts' text says nothing of them). The
//! models as the game has them (their paths the game's: nothing renamed).
//! The uploader needs the rights `game_files` and `files` (a bot's token:
//! new-bot.sh, its rights given in Administration).
//!
//!   cargo run --release --example import_game -- <game folder> <site> <token> <state.json> [limit] [--update]
//!
//! What's done is kept in `state.json` (a path: its file and post): run
//! again, it goes on where it stopped; `limit`: at most this many models
//! this run (a try). `--update`: the posts done already written again as
//! they'd be written now (those that differ; their uploader's).

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// The game's archives, lowest first (a later one's file wins).
const ARCHIVES: [&str; 4] = ["War3.mpq", "War3x.mpq", "War3xlocal.mpq", "War3Patch.mpq"];

mod game_data;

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
    let all: Vec<String> = std::env::args().skip(1).collect();
    let update = all.iter().any(|a| a == "--update");
    let args: Vec<String> = all.into_iter().filter(|a| a != "--update").collect();
    let [game, site, token, state_path, rest @ ..] = &args[..] else {
        eprintln!("usage: import_game <game folder> <site> <token> <state.json> [limit] [--update]");
        std::process::exit(2);
    };
    let limit: usize = rest.first().and_then(|l| l.parse().ok()).unwrap_or(usize::MAX);
    let archives: Vec<storm_rs::MpqArchive> = ARCHIVES.iter().filter_map(|n| storm_rs::MpqArchive::open(Path::new(game).join(n)).ok()).collect();
    if archives.len() != ARCHIVES.len() {
        eprintln!("{game}: not 1.26a's folder (War3.mpq, War3x.mpq, War3xlocal.mpq, War3Patch.mpq)");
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
    // (A try: only the models under these folders, `IMPORT_ONLY=Units\Human,Doodads\Ashenvale`.)
    let only: Vec<String> = std::env::var("IMPORT_ONLY").map(|v| v.split(',').map(|p| p.to_ascii_lowercase()).collect()).unwrap_or_default();
    let names: std::collections::BTreeSet<String> = names.into_iter().filter(|n| only.is_empty() || only.iter().any(|o| n.to_ascii_lowercase().starts_with(o.as_str()))).collect();
    let game = Game(archives);
    let mut infos = game_data::infos(|n| game.read(n));
    game_data::fill(&mut infos, &names.iter().cloned().collect::<Vec<_>>());
    // Each model's textures (as it names them), and each texture's models.
    let mut textures_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut models_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for model in &names {
        let Some(m) = game.read(model).and_then(|b| mdx_rs::parse(&b).ok()) else { continue };
        let mut list = Vec::new();
        for (_, path) in mdx_rs::parts::files(&m) {
            let path = path.replace('/', "\\");
            let l = path.to_ascii_lowercase();
            if (l.ends_with(".blp") || l.ends_with(".tga")) && !list.contains(&path) {
                models_of.entry(l).or_default().push(model.to_ascii_lowercase());
                list.push(path);
            }
        }
        textures_of.insert(model.to_ascii_lowercase(), list);
    }
    eprintln!("{} of {} models named by the game's tables", names.iter().filter(|n| infos.contains_key(&n.to_ascii_lowercase())).count(), names.len());
    if std::env::var("IMPORT_TAGS").is_ok() {
        let mut all: BTreeMap<String, usize> = BTreeMap::new();
        for i in infos.values() {
            for t in &i.tags {
                *all.entry(t.clone()).or_default() += 1;
            }
        }
        for (t, n) in all {
            println!("{n}\t{t}");
        }
    }
    if std::env::var("IMPORT_UNNAMED").is_ok() {
        for n in names.iter().filter(|n| !infos.contains_key(&n.to_ascii_lowercase())) {
            println!("{n}");
        }
    }
    // A post's text: a model's as its tables say, a texture's tags its models'.
    let text_of = |path: &str, file: &str| -> String {
        let l = path.to_ascii_lowercase();
        let stem = path.rsplit('\\').next().unwrap_or(path);
        let model = l.ends_with(".mdx");
        let (title, about, tags) = if model {
            match infos.get(&l) {
                Some(i) => {
                    let mut about = i.about.clone();
                    if !i.also.is_empty() {
                        about = format!("{about}{}Also: {}.", if about.is_empty() { "" } else { "\n\n" }, i.also.join(", "));
                    }
                    (i.title.clone(), about, i.tags.iter().cloned().collect::<Vec<_>>())
                }
                None => (stem.trim_end_matches(".mdx").trim_end_matches(".MDX").to_string(), String::new(), Vec::new()),
            }
        } else {
            let mut tags = std::collections::BTreeSet::new();
            for m in models_of.get(&l).into_iter().flatten() {
                if let Some(i) = infos.get(m) {
                    tags.extend(i.tags.iter().filter(|t| !matches!(t.as_str(), "portrait" | "campaign")).cloned());
                }
            }
            (stem.to_string(), String::new(), tags.into_iter().collect())
        };
        let kind = if model { "model" } else { "texture" };
        let tags: Vec<String> = tags.iter().map(|t| t.replace(' ', "-")).collect();
        let tags = tags.join(" ");
        let mut head = format!("<title>{title}</title>\n<{kind}></{kind}>\n<author>Blizzard</author>\n<gamepath>{path}</gamepath>\n");
        if !tags.is_empty() {
            head.push_str(&format!("<tags>{tags}</tags>\n"));
        }
        head.push_str(&format!("<files>{file}</files>"));
        if about.is_empty() { head } else { format!("{head}\n\n{about}") }
    };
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
    async fn put(http: &reqwest::Client, site: &str, token: &str, path: &str, bytes: Vec<u8>, text_of: &dyn Fn(&str, &str) -> String) -> Result<(String, String), String> {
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
        let body = text_of(path, &file);
        let r = send(|| http.post(format!("{site}/api/posts")).bearer_auth(token).json(&json!({"text": &body}))).await?;
        let ok = r.status().is_success();
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if !ok {
            return Err(format!("{path}: the post: {}", v["error"]));
        }
        Ok((file, v["id"].as_str().unwrap_or("").to_string()))
    }

    // The posts done already, written again as they'd be now (those that
    // differ): the game's paths as the state keeps them (lowercase) found
    // again in their own case.
    if update {
        let cased: HashMap<String, String> = names.iter().map(|n| (n.to_ascii_lowercase(), n.clone())).chain(textures_of.values().flatten().map(|t| (t.to_ascii_lowercase(), t.clone()))).collect();
        let (mut changed, mut same, mut skipped) = (0, 0, Vec::new());
        for (key, (file, post)) in &state.done {
            let Some(path) = cased.get(key) else {
                skipped.push(format!("{key}: not in the game now"));
                continue;
            };
            let r = send(|| http.get(format!("{site}/api/posts/{post}")).bearer_auth(token)).await;
            let v: Value = match r {
                Ok(r) if r.status().is_success() => r.json().await.unwrap_or(Value::Null),
                _ => {
                    skipped.push(format!("{key}: its post not read"));
                    continue;
                }
            };
            let p = if v["post"].is_object() { &v["post"] } else { &v };
            let (Some(now), Some(rev)) = (p["text"].as_str(), p["rev"].as_i64()) else {
                skipped.push(format!("{key}: its post has no text"));
                continue;
            };
            let new = text_of(path, file);
            if now == new {
                same += 1;
                continue;
            }
            let r = send(|| http.put(format!("{site}/api/posts/{post}")).bearer_auth(token).json(&json!({"text": &new, "rev": rev}))).await;
            match r {
                Ok(r) if r.status().is_success() => {
                    changed += 1;
                    if changed % 100 == 0 {
                        eprintln!("{changed} posts written again");
                    }
                }
                Ok(r) => skipped.push(format!("{key}: {}", r.text().await.unwrap_or_default())),
                Err(e) => skipped.push(format!("{key}: {e}")),
            }
        }
        eprintln!("--update: {changed} written again, {same} as they were, {} not", skipped.len());
        for s in skipped.iter().take(30) {
            eprintln!("  {s}");
        }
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
        if let Err(e) = mdx_rs::parse(&bytes) {
            failed.push(format!("{model}: {e}"));
            continue;
        }
        // Its textures first (each once).
        for path in textures_of.get(&key).into_iter().flatten() {
            let tkey = path.to_ascii_lowercase();
            if state.done.contains_key(&tkey) {
                continue;
            }
            let Some(b) = game.read(path) else {
                missing.push(format!("{model}: {path}"));
                continue;
            };
            match put(&http, site, token, path, b, &text_of).await {
                Ok(done) => {
                    state.done.insert(tkey.clone(), done);
                    textures += 1;
                    save(&state);
                }
                Err(e) => failed.push(e),
            }
        }
        match put(&http, site, token, model, bytes, &text_of).await {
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
