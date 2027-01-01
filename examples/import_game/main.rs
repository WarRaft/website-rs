//! The game's models and textures put into the asset store (README
//! "Asset store", "The game's posts"): Warcraft III 1.26a's
//! unit and doodad models (`Units\`, `Doodads\`), each an element of the
//! store, one post (elements.rs): the model with its portrait, its icon
//! and the textures only it has; what their names don't tell in its
//! `<model>` (the same model as another thing: a section more). A
//! texture or an icon several have is a post of its own, outside the
//! store. Every file uploaded as an asset
//! marked the game's (`X-As: asset`, `X-Game: 1`: shown, never given) and
//! not counted in the uploader's room (`exempt`); author Blizzard,
//! `<gamepath>` every path the post's files are at; a model named,
//! described and tagged as the game's tables say (game_data.rs), a
//! texture by its file, its tags its models'.
//! The uploader needs the rights `game_files` and `files` (a bot's token:
//! new-bot.sh, its rights given in Administration).
//!
//!   cargo run --release --example import_game -- <game folder> <site> <token> <state.json> [limit] [--update]
//!   cargo run --release --example import_game -- <game folder> --plan
//!   cargo run --release --example import_game -- <site> <state.json> --found <whose>
//!
//! What's done is kept in `state.json` (a path: its file and post; the
//! posts put together): run again, it goes on where it stopped; `limit`:
//! at most this many posts this run (a try). Posts made before one each
//! for a model, a portrait, a texture are put together: the model's stays
//! (its address, its previews), the others are put into it (`DELETE
//! …?into=`: their addresses lead there). One that somebody else edited
//! is left as it is with its element, and said. `--update`: the posts
//! done already written again as they'd be written now (those that
//! differ). `--plan`: what would be put together, nothing sent.
//! `--found`: the state file lost, made again of the site's posts (only
//! read, no token): the game's models' and textures' of that user, each
//! file by its `<gamepath>`; never over a file that's there.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// The game's archives, lowest first (a later one's file wins).
const ARCHIVES: [&str; 4] = ["War3.mpq", "War3x.mpq", "War3xlocal.mpq", "War3Patch.mpq"];

mod elements;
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
    /// The posts as they are now made (an element's, a shared texture's):
    /// the first path: the post.
    #[serde(default)]
    posts: BTreeMap<String, String>,
}

/// A post to be: the first path it's known by, its files (a path each,
/// the first its first), every path in the game they are at.
struct Want {
    path: String,
    files: Vec<String>,
    paths: Vec<String>,
    /// Its text.
    text: String,
    /// What its `<model>` says; empty: nothing.
    settings: String,
}

#[tokio::main]
async fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let update = all.iter().any(|a| a == "--update");
    let plan = all.iter().any(|a| a == "--plan");
    let found = all.iter().position(|a| a == "--found").map(|i| all.get(i + 1).cloned().unwrap_or_default());
    let mut args: Vec<String> = all.into_iter().filter(|a| a != "--update" && a != "--plan").collect();
    // `--found <whose>` `<site> <state.json>`: the state made of the site's posts.
    if let Some(whose) = found {
        let [site, state, ..] = &args[..] else {
            eprintln!("usage: import_game <site> <state.json> --found <whose posts: a user's id>");
            std::process::exit(2);
        };
        return find_state(site.trim_end_matches('/'), state, &whose).await;
    }
    if plan {
        args.resize(4, String::new());
    }
    let [game, site, token, state_path, rest @ ..] = &args[..] else {
        eprintln!("usage: import_game <game folder> <site> <token> <state.json> [limit] [--update] | <game folder> --plan");
        std::process::exit(2);
    };
    let limit: usize = rest.first().and_then(|l| l.parse().ok()).unwrap_or(usize::MAX);
    let archives: Vec<storm_rs::MpqArchive> = ARCHIVES.iter().filter_map(|n| storm_rs::MpqArchive::open(Path::new(game).join(n)).ok()).collect();
    if archives.len() != ARCHIVES.len() {
        eprintln!("{game}: not 1.26a's folder (War3.mpq, War3x.mpq, War3xlocal.mpq, War3Patch.mpq)");
        std::process::exit(1);
    }
    // Every path as the game writes it (an archive may have it in another case too: the patch's).
    let listed: BTreeMap<String, String> = archives.iter().flat_map(|a| a.list_files()).map(|f| (f.to_lowercase().replace('/', "\\"), f.replace('/', "\\"))).collect();
    let names: std::collections::BTreeSet<String> = listed
        .values()
        .cloned()
        .filter(|f| {
            let l = f.to_ascii_lowercase().replace('/', "\\");
            (l.starts_with("units\\") || l.starts_with("doodads\\")) && l.ends_with(".mdx")
        })
        .collect();
    let game = Game(archives);
    let mut infos = game_data::infos(|n| game.read(n));
    game_data::fill(&mut infos, &names.iter().cloned().collect::<Vec<_>>());
    // Each model without the paths it names, and those; every texture's key.
    let mut models: Vec<elements::Model> = Vec::new();
    for path in &names {
        let Some(mut m) = game.read(path).and_then(|b| mdx_rs::parse(&b).ok()) else { continue };
        let replaceable = m.textures().iter().map(|t| t.replaceable_id).filter(|id| *id > 2).collect();
        let slots = mdx_rs::parts::undress(&mut m).into_iter().map(|(at, p)| (match at { mdx_rs::parts::Named::Texture(i) => i.to_string(), mdx_rs::parts::Named::EmitterModel(i) => format!("e{i}") }, p.replace('/', "\\"))).collect();
        let Ok(b) = m.to_bytes() else { continue };
        models.push(elements::Model { path: path.clone(), key: sha(&b), twin: sha(&elements::nameless(&b)), replaceable, slots });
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
    // Every texture's key by its path (as the game finds it), and the path as the game has it.
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut cased: HashMap<String, String> = listed.into_iter().collect();
    let looks = game_data::looks(|n| game.read(n));
    let wanted = models.iter().flat_map(|m| m.slots.iter().map(|(_, p)| p.clone())).chain(infos.values().filter_map(|i| i.icon.clone())).chain(looks.values().flatten().map(|l| l.texture.clone()));
    for p in wanted {
        let l = p.to_lowercase();
        if keys.contains_key(&l) {
            continue;
        }
        let k = if l.ends_with(".blp") || l.ends_with(".tga") {
            game.read(&l).and_then(|b| blp::key::texture_key(&b).ok())
        } else {
            game.read(&format!("{}.mdx", l.trim_end_matches(".mdl").trim_end_matches(".mdx"))).and_then(|b| mdx_rs::parse(&b).ok()).and_then(|mut m| {
                mdx_rs::parts::undress(&mut m);
                m.to_bytes().ok()
            }).map(|b| sha(&b))
        };
        if let Some(k) = k {
            keys.insert(l.clone(), k);
            cased.entry(l).or_insert(p);
        }
    }
    let elements = elements::elements(&models, &infos, &looks, &game_data::portraits(|n| game.read(n)), &game_data::sets(|n| game.read(n)), &|p| keys.get(p).cloned());
    if plan {
        print_plan(&elements, &infos, &models, &keys);
        for w in wants(&elements, &infos, &models, &keys, &cased).iter().filter(|w| std::env::var("IMPORT_TEXT").is_ok_and(|t| w.path.contains(&t.to_lowercase()))) {
            println!("\n--- {} {:?}\n{}", w.path, w.files, w.text);
        }
        return;
    }
    let missed: Vec<&String> = { let all: std::collections::HashSet<&String> = elements.iter().flat_map(|e| &e.variants).flat_map(|v| std::iter::once(&v.model).chain(&v.portrait).chain(&v.same).chain(&v.alike)).collect(); names.iter().filter(|n| !all.contains(&n.to_lowercase())).collect() };
    if !missed.is_empty() {
        eprintln!("in no element (not read as a model?): {missed:?}");
    }
    let mut wants = wants(&elements, &infos, &models, &keys, &cased);
    let elements_at: std::collections::HashSet<String> = wants.iter().map(|w| w.path.clone()).collect();
    // (A try: only the elements under these folders and the textures they
    // name, `IMPORT_ONLY=Units\Human,Doodads\Ashenvale`.)
    if let Ok(only) = std::env::var("IMPORT_ONLY") {
        let only: Vec<String> = only.split(',').map(str::to_lowercase).collect();
        let (mine, rest): (Vec<Want>, Vec<Want>) = wants.into_iter().partition(|w| only.iter().any(|o| w.path.starts_with(o.as_str())));
        wants = rest.into_iter().filter(|w| w.path.ends_with(".blp") || w.path.ends_with(".tga")).filter(|w| {
            // Named by one of them: worn by its model, or its icon.
            let named = |m: &Want| m.settings.to_lowercase().contains(w.path.as_str()) || models.iter().any(|x| m.files.contains(&x.path.to_lowercase()) && x.slots.iter().any(|(_, p)| p.eq_ignore_ascii_case(&w.path)));
            mine.iter().any(named)
        }).collect();
        wants.extend(mine);
    }
    let mut state: State = std::fs::read(state_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // A post whose element is another's look now is no element's: put into that one.
    state.posts.retain(|p, _| elements_at.contains(p));
    // The post each first path is in is that one's: no other takes it (a
    // gate's turned one, whose post has the portrait they share).
    let models: std::collections::HashSet<String> = state.done.iter().filter(|(p, _)| p.ends_with(".mdx")).map(|(_, (_, id))| id.clone()).collect();
    let claims: HashMap<String, String> = state.done.iter().filter(|(p, (_, id))| elements_at.contains(*p) && !id.is_empty() && (p.ends_with(".mdx") || !models.contains(id))).map(|(p, (_, id))| (p.clone(), id.clone())).collect();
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
    eprintln!("{} models, {} posts", names.len(), wants.len());

    // A request sent, kept under the site's rate (nginx: 10 a second):
    // one each 150 ms, and on 429 again after a pause.
    async fn send(make: impl Fn() -> reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        for wait in [0u64, 2, 5, 10, 30, 60] {
            tokio::time::sleep(std::time::Duration::from_millis(pause() + wait * 1000)).await;
            let r = make().send().await.map_err(|e| e.to_string())?;
            if r.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
                return Ok(r);
            }
        }
        Err("429 Too Many Requests, again and again".into())
    }

    async fn json_of(r: Result<reqwest::Response, String>) -> Result<Value, String> {
        let r = r?;
        let ok = r.status().is_success();
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if ok { Ok(v) } else { Err(v["error"].as_str().unwrap_or("?").to_string()) }
    }

    // A file uploaded (the game's, exempt): its id.
    async fn upload(http: &reqwest::Client, site: &str, token: &str, path: &str, bytes: Vec<u8>) -> Result<String, String> {
        let name = path.rsplit('\\').next().unwrap_or(path).to_string();
        let enc: String = form_urlencoded::byte_serialize(name.as_bytes()).collect();
        let v = json_of(
            send(|| {
                http.post(format!("{site}/api/files"))
                    .bearer_auth(token)
                    .header("X-Name", &enc)
                    .header("X-As", "asset")
                    .header("X-Game", "1")
                    .header("Content-Length", bytes.len())
                    .body(bytes.clone())
            })
            .await,
        )
        .await
        .map_err(|e| format!("{path}: {e}"))?;
        let file = v["id"].as_str().unwrap_or("").to_string();
        json_of(send(|| http.put(format!("{site}/api/files/{file}")).bearer_auth(token).json(&json!({"exempt": true}))).await).await.map_err(|e| format!("{path}: exempt: {e}"))?;
        Ok(file)
    }

    // A post as it is: its text, its files, its version; refused if somebody else
    // than the token's user has written it since.
    async fn ours(http: &reqwest::Client, site: &str, token: &str, me: &str, post: &str) -> Result<(String, Vec<String>, i64), String> {
        let v = json_of(send(|| http.get(format!("{site}/api/posts/{post}")).bearer_auth(token)).await).await.map_err(|e| format!("the post {post}: {e}"))?;
        let (Some(text), Some(rev)) = (v["post"]["text"].as_str(), v["post"]["rev"].as_i64()) else { return Err(format!("the post {post}: not read")) };
        if rev > 0 {
            let h = json_of(send(|| http.get(format!("{site}/api/posts/{post}/history")).bearer_auth(token)).await).await.map_err(|e| format!("the history of {post}: {e}"))?;
            let Some(list) = h["revs"].as_array() else { return Err(format!("the history of {post}: not read")) };
            if let Some(r) = list.iter().find(|r| r["how"] != "site" && r["by"]["id"].as_str() != Some(me)) {
                return Err(format!("the post {post}: edited by {}: left as it is", r["by"]["name"].as_str().unwrap_or("?")));
            }
        }
        let files = v["post"]["files"].as_array().into_iter().flatten().filter_map(|f| f["id"].as_str().map(String::from)).collect();
        Ok((text.to_string(), files, rev))
    }

    let my_id = me["id"].as_str().unwrap_or("").to_string();
    let (mut made, mut changed, mut same, mut uploaded, mut put_in, mut failed) = (0, 0, 0, 0, 0, Vec::new());
    let mut doing = 0;
    for w in &wants {
        if state.posts.contains_key(&w.path) && !update {
            continue;
        }
        if doing == limit {
            break;
        }
        doing += 1;
        if doing % 100 == 0 {
            eprintln!("{doing} posts: {made} new, {changed} written again, {put_in} put into others, {uploaded} files");
        }
        let taken: std::collections::HashSet<String> = state.posts.iter().chain(&claims).filter(|(p, _)| **p != w.path).map(|(_, id)| id.clone()).collect();
        // The posts its paths had, one each: the first's stays. All of
        // them read before anything is changed.
        // (A model's post is never put into a texture's: what it is goes to its model's.)
        let model = |p: &str| p.ends_with(".mdx");
        let free = |p: &String| !p.is_empty() && !taken.contains(p) && (model(&w.path) || !models.contains(p));
        let of = |path: &String| state.done.get(path).map(|(_, p)| p.clone()).filter(free);
        let post = state.posts.get(&w.path).cloned().or_else(|| of(&w.path)).or_else(|| w.paths.iter().filter(|p| model(p) == model(&w.path)).find_map(of));
        // (A post that's another element's already: not this one's.)
        let mut others: Vec<String> = Vec::new();
        for p in w.paths.iter().filter_map(of) {
            if Some(&p) != post.as_ref() && !others.contains(&p) {
                others.push(p);
            }
        }
        let done = async {
            let was = match &post {
                Some(p) => Some(ours(&http, site, token, &my_id, p).await?),
                None => None,
            };
            for p in &others {
                ours(&http, site, token, &my_id, p).await?;
            }
            let mut ids: Vec<String> = Vec::new();
            for f in &w.files {
                if let Some((id, _)) = state.done.get(f) {
                    ids.push(id.clone());
                    continue;
                }
                let bytes = game.read(f).ok_or_else(|| format!("{f}: not in the game"))?;
                let id = upload(&http, site, token, cased.get(f).unwrap_or(f), bytes).await?;
                // (Its post not made yet: none.)
                state.done.insert(f.clone(), (id.clone(), String::new()));
                save(&state);
                uploaded += 1;
                ids.push(id);
            }
            let post = match (post, was) {
                (Some(p), Some((now, has, _))) if now == w.text && has == ids => {
                    same += 1;
                    p
                }
                (Some(p), Some((_, _, rev))) => {
                    json_of(send(|| http.put(format!("{site}/api/posts/{p}")).bearer_auth(token).json(&json!({"text": &w.text, "files": &ids, "rev": rev}))).await).await?;
                    changed += 1;
                    p
                }
                _ => {
                    let v = json_of(send(|| http.post(format!("{site}/api/posts")).bearer_auth(token).json(&json!({"text": &w.text, "files": &ids}))).await).await?;
                    made += 1;
                    v["id"].as_str().unwrap_or("").to_string()
                }
            };
            for f in &w.files {
                if let Some(d) = state.done.get_mut(f).filter(|d| d.1.is_empty()) {
                    d.1 = post.clone();
                }
            }
            save(&state);
            for p in &others {
                json_of(send(|| http.delete(format!("{site}/api/posts/{p}?into={post}")).bearer_auth(token)).await).await.map_err(|e| format!("{p} into {post}: {e}"))?;
                put_in += 1;
                state.done.values_mut().filter(|d| d.1 == *p).for_each(|d| d.1 = post.clone());
                save(&state);
            }
            state.posts.insert(w.path.clone(), post);
            save(&state);
            Ok::<(), String>(())
        }
        .await;
        if let Err(e) = done {
            failed.push(format!("{}: {e}", w.path));
        }
    }
    eprintln!("this run: {made} posts made, {changed} written again, {same} as they were, {put_in} put into others; {uploaded} files; {} failed", failed.len());
    for f in failed.iter().take(50) {
        eprintln!("  {f}");
    }
}

/// Between requests, ms: the site's rate (nginx: 10 a second); a site of
/// one's own needs none (`IMPORT_PAUSE=0`).
fn pause() -> u64 {
    std::env::var("IMPORT_PAUSE").ok().and_then(|p| p.parse().ok()).unwrap_or(150)
}

/// Where a post's files' ids go in its text.

/// Every post to be: the textures several elements have first (the
/// settings name them), then the elements.
fn wants(elements: &[elements::Element], infos: &HashMap<String, game_data::Info>, models: &[elements::Model], keys: &HashMap<String, String>, cased: &HashMap<String, String>) -> Vec<Want> {
    let by_path: HashMap<String, &elements::Model> = models.iter().map(|m| (m.path.to_lowercase(), m)).collect();
    let name = |p: &str| cased.get(p).cloned().unwrap_or_else(|| p.to_string());
    let texture = |p: &str| p.ends_with(".blp") || p.ends_with(".tga");
    // A texture's paths (the same one may be at several).
    let mut at: BTreeMap<&String, Vec<String>> = BTreeMap::new();
    let mut sorted: Vec<(&String, &String)> = keys.iter().filter(|(p, _)| texture(p)).collect();
    sorted.sort();
    for (p, k) in sorted {
        at.entry(k).or_default().push(p.clone());
    }
    let own: std::collections::HashSet<&String> = elements.iter().flat_map(|e| &e.own).filter_map(|p| keys.get(p)).collect();
    // Who has each: their tags; whether it's anybody's button.
    let mut tags_of: HashMap<&String, std::collections::BTreeSet<String>> = HashMap::new();
    for e in elements {
        for v in &e.variants {
            for m in std::iter::once(&v.model).chain(&v.portrait).chain(&v.same).chain(&v.alike) {
                let tags = infos.get(m).map(|i| i.tags.clone()).unwrap_or_default();
                for k in by_path[m].slots.iter().filter_map(|(_, p)| keys.get(&p.to_lowercase())) {
                    tags_of.entry(k).or_default().extend(tags.iter().filter(|t| !matches!(t.as_str(), "portrait" | "campaign")).cloned());
                }
            }
            if let Some(k) = v.replaced.as_ref().and_then(|(_, p)| keys.get(p)) {
                tags_of.entry(k).or_default().extend(infos.get(&v.model).into_iter().flat_map(|i| i.tags.clone()));
            }
            if let Some(k) = v.icon.as_ref().and_then(|i| keys.get(i)) {
                tags_of.entry(k).or_default().insert("icon".into());
            }
        }
    }
    let head = |title: &str, kind: &str, paths: &[String], tags: &std::collections::BTreeSet<String>| {
        let mut t = format!("<title>{title}</title>\n<{kind}></{kind}>\n<author>Blizzard</author>\n");
        paths.iter().for_each(|p| t.push_str(&format!("<gamepath>{}</gamepath>\n", name(p))));
        if !tags.is_empty() {
            t.push_str(&format!("<tags>{}</tags>\n", tags.iter().map(|t| t.replace(' ', "-")).collect::<Vec<_>>().join(" ")));
        }
        t.trim_end().to_string()
    };
    let mut out = Vec::new();
    for (k, paths) in &at {
        // (One no model has and no button is: an icon's of a model the tables name twice.)
        let Some(tags) = tags_of.get(*k).filter(|_| !own.contains(*k)) else { continue };
        let first = name(&paths[0]);
        let title = first.rsplit('\\').next().unwrap_or(&first).to_string();
        out.push(Want { path: paths[0].clone(), files: vec![paths[0].clone()], paths: paths.clone(), settings: String::new(), text: head(&title, "texture", paths, tags) });
    }
    // A model in one post only (a portrait several have: the first's; the rest name it in their settings).
    let mut known: std::collections::HashSet<&String> = std::collections::HashSet::new();
    let themselves: std::collections::HashSet<&String> = elements.iter().flat_map(|e| &e.variants).map(|v| &v.model).collect();
    let mut placed: std::collections::HashSet<&String> = std::collections::HashSet::new();
    for e in elements {
        let mut files: Vec<String> = Vec::new();
        let mut paths: Vec<String> = Vec::new();
        let add = |list: &mut Vec<String>, p: &String| if !list.contains(p) { list.push(p.clone()) };
        let mut tags = std::collections::BTreeSet::new();
        let mut also: Vec<String> = Vec::new();
        for v in &e.variants {
            for m in std::iter::once(&v.model).chain(&v.portrait).chain(&v.same).chain(&v.alike) {
                // (Another's own model as a portrait here: in that one's post.)
                if *m != v.model && !v.same.contains(m) && !v.alike.contains(m) && themselves.contains(m) {
                    continue;
                }
                // (A twin's file: the first's is it, in its textures.)
                if !v.alike.contains(m) && known.insert(&by_path[m].key) {
                    files.push(m.clone());
                }
                if placed.insert(m) {
                    add(&mut paths, m);
                }
                if let Some(i) = infos.get(m).filter(|_| !m.ends_with("_portrait.mdx") || *m == v.model) {
                    tags.extend(i.tags.iter().cloned());
                    for n in std::iter::once(&i.title).chain(&i.also) {
                        add(&mut also, n);
                    }
                }
            }
        }
        for p in &e.own {
            files.push(p.clone());
            at[&keys[p]].iter().for_each(|p| add(&mut paths, p));
        }
        // One of the melee's in it: not the campaign's.
        if e.variants.iter().any(|v| infos.get(&v.model).is_some_and(|i| !i.tags.contains("campaign"))) {
            tags.remove("campaign");
        }
        // (A set's: its first's name without the number, `Rock Chunks 1`.)
        let bare = |n: &str| n.rsplit_once(' ').filter(|(_, i)| i.parse::<usize>().is_ok()).map(|(t, _)| t.to_string());
        let set = e.variants.iter().any(|v| v.set.is_some());
        let title = e.variants.iter().filter(|v| v.set.is_some()).find_map(|v| bare(&v.name)).unwrap_or_else(|| e.variants[0].name.clone());
        let names: Vec<&String> = e.variants.iter().map(|v| &v.name).collect();
        also.retain(|n| !names.contains(&n));
        if set {
            // (`Village Tree Wall`, not each of its ten.)
            let mut seen = std::collections::BTreeSet::from([title.clone()]);
            seen.extend(names.iter().filter_map(|n| bare(n)));
            also = also.iter().map(|n| bare(n.split(" (").next().unwrap_or(n)).unwrap_or_else(|| n.clone())).filter(|n| seen.insert(n.clone())).collect();
        }
        let mut text = head(&title, "model", &paths, &tags);
        // What the files' names don't tell (website-rs README "Elements"):
        // a section for each such thing, all of them when there are several.
        // (Two of one name: told apart by their files.)
        let mut settings: Vec<String> = Vec::new();
        let called = |p: &String| if files.contains(p) { at_name(cased, p).rsplit('\\').next().unwrap_or(p).to_string() } else { at_name(cased, p) };
        let buttons = files.iter().filter(|p| p.rsplit('\\').next().is_some_and(|n| n.starts_with("btn"))).count();
        for v in &e.variants {
            // (By its replaceable texture, by the twin it is, else by its file.)
            let file = v.replaced.as_ref().map(|(_, p)| p).or(v.alike.first().filter(|_| !v.swaps.is_empty())).unwrap_or(&v.model);
            let name = if names.iter().filter(|n| **n == &v.name).count() > 1 { format!("{} ({})", v.name, elements::stem(&at_name(cased, file))) } else { v.name.clone() };
            let mut said = format!("[{name}]\nmodel={}\n", called(&v.model));
            let bare = said.len();
            let by_name = format!("{}_portrait.mdx", elements::stem(&v.model));
            let by_name = files.iter().find(|f| f.rsplit('\\').next() == Some(by_name.as_str()));
            if v.portrait.as_ref() != by_name {
                said.push_str(&format!("portrait={}\n", v.portrait.as_ref().map(called).unwrap_or_default()));
            }
            if let Some(i) = v.icon.as_ref().filter(|i| keys.contains_key(*i) && (e.variants.len() > 1 || buttons != 1 || !files.contains(i))) {
                said.push_str(&format!("icon={}\n", called(i)));
            }
            if let Some((id, p)) = &v.replaced {
                said.push_str(&format!("{id}={}\n", called(p)));
            }
            for (a, b) in &v.swaps {
                said.push_str(&format!("{}={}\n", called(a), called(b)));
            }
            if let Some((base, n)) = &v.set {
                // (As the game writes it: one of its files' path, cut.)
                let of = cased.get(&format!("{base}0.mdx")).map_or(base.as_str(), |p| &p[..base.len()]);
                said.push_str(&format!("set={of},{n}\n"));
            }
            if e.variants.len() > 1 || said.len() > bare {
                settings.push(said);
            }
        }
        let about = infos.get(&e.path).map(|i| i.about.clone()).unwrap_or_default();
        if !about.is_empty() {
            text.push_str(&format!("\n\n{about}"));
        }
        if !also.is_empty() {
            text.push_str(&format!("\n\nAlso: {}.", also.join(", ")));
        }
        let settings = settings.join("\n").trim().to_string();
        if !settings.is_empty() {
            text = text.replacen("<model></model>", &format!("<model>\n{settings}\n</model>"), 1);
        }
        out.push(Want { path: e.path.clone(), settings, files, paths, text });
    }
    out
}

fn at_name(cased: &HashMap<String, String>, p: &str) -> String {
    cased.get(p).cloned().unwrap_or_else(|| p.to_string())
}

fn sha(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}

/// `--plan`: what would be put together, nothing sent.
fn print_plan(elements: &[elements::Element], infos: &HashMap<String, game_data::Info>, models: &[elements::Model], keys: &HashMap<String, String>) {
    for e in elements {
        println!("{}  [{}]", infos.get(&e.path).map_or("", |i| &i.title), e.path);
        for v in &e.variants {
            println!("    {}: {} portrait {} icon {} same {:?}", v.name, v.model, v.portrait.as_deref().unwrap_or("-"), v.icon.as_deref().unwrap_or("-"), v.same);
            if !v.swaps.is_empty() || v.replaced.is_some() {
                println!("        {:?} {:?} alike {:?}", v.swaps, v.replaced, v.alike);
            }
        }
        for o in &e.own {
            println!("    own {o}");
        }
    }
    let files = |e: &elements::Element| 1 + e.variants.iter().filter_map(|v| v.portrait.as_ref()).collect::<std::collections::BTreeSet<_>>().len() + e.own.len();
    let mut by: BTreeMap<usize, usize> = BTreeMap::new();
    elements.iter().for_each(|e| *by.entry(files(e)).or_default() += 1);
    let own: usize = elements.iter().map(|e| e.own.len()).sum();
    let lone: Vec<&String> = elements.iter().flat_map(|e| &e.variants).map(|v| &v.model).filter(|m| m.ends_with("_portrait.mdx")).collect();
    eprintln!("{} models: {} elements, {} variants; {} textures and icons, {own} of one element; icons on {}", models.len(), elements.len(), elements.iter().map(|e| e.variants.len()).sum::<usize>(), keys.iter().filter(|(p, _)| p.ends_with(".blp") || p.ends_with(".tga")).map(|(_, k)| k).collect::<std::collections::BTreeSet<_>>().len(), elements.iter().flat_map(|e| &e.variants).filter(|v| v.icon.is_some()).count());
    eprintln!("files in a post: {by:?}; portraits of no model: {lone:?}");
}

/// `--found`: the state file made of the posts the user `whose` has on the site.
async fn find_state(site: &str, path: &str, whose: &str) {
    if Path::new(path).exists() {
        eprintln!("{path}: there already");
        std::process::exit(1);
    }
    let http = reqwest::Client::new();
    let mut state = State::default();
    let (mut read, mut twice, mut other) = (0, Vec::new(), Vec::new());
    for kind in ["model", "texture"] {
        let mut before = String::new();
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(pause())).await;
            let mut q = vec![("kind", kind.to_string()), ("author", whose.to_string())];
            if !before.is_empty() {
                q.push(("before", before.clone()));
            }
            let url = format!("{site}/api/posts?{}", form_urlencoded::Serializer::new(String::new()).extend_pairs(q).finish());
            let list: Vec<Value> = match http.get(&url).send().await.and_then(reqwest::Response::error_for_status) {
                Ok(r) => r.json().await.unwrap_or_default(),
                Err(e) => {
                    eprintln!("{url}: {e}: nothing written");
                    std::process::exit(1);
                }
            };
            let Some(last) = list.last().and_then(|p| p["id"].as_str()) else { break };
            before = last.to_string();
            for p in &list {
                read += 1;
                let (id, text) = (p["id"].as_str().unwrap_or(""), p["text"].as_str().unwrap_or(""));
                // (`settings.bni`, as it was said once: no file of the game's, nor of the post's.)
                let files: Vec<&Value> = p["files"].as_array().into_iter().flatten().filter(|f| f["name"] != "settings.bni").collect();
                let paths: Vec<String> = text.split("<gamepath>").skip(1).filter_map(|t| t.split_once("</gamepath>")).map(|(p, _)| p.trim().replace('/', "\\").to_lowercase()).collect();
                if paths.is_empty() || files.is_empty() || files.iter().any(|f| f["game"] != true) {
                    other.push(format!("{id} {}", p["title"].as_str().unwrap_or("?")));
                    continue;
                }
                // Each path its file, by the name (one file: every path's).
                for path in &paths {
                    let name = path.rsplit('\\').next().unwrap_or(path);
                    let Some(f) = files.iter().find(|f| f["name"].as_str().is_some_and(|n| n.to_lowercase() == name)).or((files.len() == 1).then_some(&files[0])) else { continue };
                    let is = (f["id"].as_str().unwrap_or("").to_string(), id.to_string());
                    // Newest first: an older one of the same path is the one kept.
                    if let Some((_, was)) = state.done.insert(path.clone(), is) {
                        twice.push(format!("{path}: {was} and {id}"));
                    }
                }
                if text.contains("<model></model>") {
                    state.posts.insert(paths[0].clone(), id.to_string());
                }
            }
        }
    }
    std::fs::write(path, serde_json::to_vec_pretty(&state).unwrap()).expect("the state file");
    eprintln!("{read} posts read: {} paths, {} elements; {} of two posts (the older kept), {} not the game's", state.done.len(), state.posts.len(), twice.len(), other.len());
    for l in twice.iter().chain(&other).take(30) {
        eprintln!("  {l}");
    }
}
