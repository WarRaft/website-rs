mod assets;
mod auth;
mod authors;
mod bot;
mod bots;
mod carrier;
mod chat;
mod closed;
mod hidden;
mod map_files;
mod map_read;
mod maps;
mod code;
mod derived;
mod elements;
mod edits;
mod embed;
mod files;
mod for_map;
mod game_files;
mod games;
mod history;
mod http;
mod import;
mod include;
mod looks;
mod mcp;
mod merge;
mod meta;
mod declarations;
mod moved;
mod notify;
mod oauth;
mod packs;
mod pixels;
mod posts;
mod proposals;
mod public;
mod previews;
mod reports;
mod roles;
mod schema;
mod search;
mod seo;
mod series;
mod tags;
mod texture;
mod translations;
mod units;
mod view;

use http::{Reply, Req};
use hyper::{Method, Response, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use mongodb::Database;
use std::net::SocketAddr;
use std::sync::OnceLock;
use tokio::net::TcpListener;

static DB: OnceLock<Database> = OnceLock::new();

/// The site's database (MONGO_URL, MONGO_DATABASE), if it has one.
pub fn db() -> Option<&'static Database> {
    DB.get()
}

const CSP: &str = "default-src 'self'; img-src 'self' data: https://cdn.discordapp.com; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// No HTML made here: `/api/` is JSON (and the sign-in's redirects), a
/// file of `public/` is itself, every other path the SPA's index.html.
async fn handle(req: hyper::Request<hyper::body::Incoming>) -> Result<Response<http::Body>, hyper::http::Error> {
    // The live connection: the request kept whole (it's upgraded).
    if req.uri().path() == "/api/ws" && req.method() == Method::GET {
        let (parts, body) = req.into_parts();
        let head = Req::head(&parts);
        return Ok(notify::socket(hyper::Request::from_parts(parts, body), &head).await);
    }
    // A player's connection to a hosted game (games.rs).
    if req.uri().path() == "/api/play" && req.method() == Method::GET {
        let (parts, body) = req.into_parts();
        let head = Req::head(&parts);
        return Ok(games::play(hyper::Request::from_parts(parts, body), &head).await);
    }
    let (parts, body) = req.into_parts();
    let mut req = Req::head(&parts);
    // One address for the site: www's pages are the same without it.
    if let Some(to) = seo::without_www(&req.method, req.header("host").unwrap_or(""), parts.uri.path_and_query().map_or("/", |p| p.as_str())) {
        return Ok(Reply::new(301, "text/plain", "").header("Location", to).into_response());
    }
    // An upload: the body to the disk as it comes.
    if req.method == Method::POST && req.path == "/api/files" {
        return Ok(files::upload(&req, body).await.into_response());
    }
    let max = if req.path == "/mcp/me" { http::MCP_BODY_MAX } else { http::BODY_MAX };
    if !req.read_body(body, max).await {
        return Ok(Reply::error(413, "too big").into_response());
    }
    let reply = if let Some(path) = req.path.strip_prefix("/files/").filter(|_| req.method == Method::GET || req.method == Method::HEAD) {
        files::serve(path).await
    } else if let Some(path) = req.path.strip_prefix("/d/").filter(|_| req.method == Method::GET || req.method == Method::HEAD) {
        derived::serve(path).await
    } else if let Some(api) = req.path.strip_prefix("/api/") {
        api_reply(api, &req).await
    } else if req.path == "/mcp" || req.path == "/mcp/me" {
        mcp::handle(&req).await
    } else if req.path == "/.well-known/oauth-protected-resource" || req.path == "/.well-known/oauth-protected-resource/mcp/me" {
        oauth::protected_resource(&req)
    } else if req.path == "/.well-known/oauth-authorization-server" {
        oauth::server_metadata(&req)
    } else if req.method != Method::GET && req.method != Method::HEAD {
        Reply::new(405, "text/plain", "")
    } else if req.path == "/sitemap.xml" {
        seo::sitemap(&req).await
    } else if req.path == "/robots.txt" {
        seo::robots(&req)
    } else {
        // A page (no file of that name): index.html, its head the page's
        // own (what a link to it shows).
        let mut status = 200;
        let file = match public::file(&req.path) {
            Some(f) => Some(f),
            None => match public::index() {
                Some(mut f) => {
                    let (e, page) = embed::of(&req.path, &req).await;
                    status = if page { 200 } else { 404 };
                    let origin = format!("https://{}", req.header("host").unwrap_or("warraft.org"));
                    let url = format!("{origin}{}", req.path);
                    let html = embed::into_index(&String::from_utf8_lossy(&f.bytes), &format!("{}{}", embed::head(&e, &origin, &url, embed::discord(&req)), seo::index_tags(&origin, &req.path, page)));
                    f.bytes = embed::with_body(&html, &e.body).into_bytes();
                    Some(f)
                }
                None => None,
            },
        };
        match file {
            Some(f) if f.kind.starts_with("text/html") => Reply::new(status, f.kind, f.bytes)
                .header("Cache-Control", "no-cache".into())
                .header("Content-Security-Policy", CSP.into())
                .header("Referrer-Policy", "strict-origin-when-cross-origin".into()),
            Some(f) => Reply::new(200, f.kind, f.bytes).header("Cache-Control", "no-cache".into()),
            None => Reply::new(404, "text/plain", ""),
        }
    };
    Ok(reply.into_response())
}

async fn api_reply(path: &str, req: &Req) -> Reply {
    // What changes things is JSON only: a form on another site can't send
    // it without asking.
    let json = req.header("content-type") == Some("application/json");
    match (&req.method, path) {
        (&Method::GET, "games") => games::list(),
        (&Method::GET, "maps") => maps::list(req).await,
        (&Method::GET, p) if p.starts_with("maps/") && p.ends_with("/files") => map_files::of_map(req, &p["maps/".len()..p.len() - "/files".len()]).await,
        (&Method::GET, p) if p.starts_with("models/") => map_files::model(req, &p["models/".len()..]).await,
        (&Method::GET, "carrier") => carrier::serve(req).await,
        (&Method::GET, "found") => map_files::found(req).await,
        (&Method::POST, p) if p.starts_with("found/") && p.ends_with("/take") && json => map_files::take(req, &p["found/".len()..p.len() - "/take".len()]).await,
        (&Method::GET, "chat") => chat::lines(req).await,
        (&Method::POST, "chat") if json => chat::say(req).await,
        (&Method::POST, "games") if json => games::create(req).await,
        (&Method::POST, p) if p.starts_with("games/") && p.matches('/').count() == 2 => {
            let (id, what) = p["games/".len()..].split_once('/').unwrap_or_default();
            games::act(req, id, what).await
        }
        (&Method::GET, p) if p.starts_with("games/") => games::one(req, &p["games/".len()..]).await,
        (&Method::GET, "me") => auth::me(req).await,
        (&Method::PUT, "me/theme") if json => auth::set_theme(req).await,
        (&Method::PUT, "me/picture") if json => bots::own_picture(req, true).await,
        (&Method::DELETE, "me/picture") => bots::own_picture(req, false).await,
        (&Method::GET, "auth/login") => auth::login(req),
        (&Method::GET, "auth/discord") => auth::callback(req).await,
        (&Method::POST, "auth/logout") => auth::logout(req).await,
        (&Method::GET, "posts") => posts::list(req).await,
        (&Method::GET, "titles") => posts::titles(req).await,
        (&Method::GET, "links") => posts::links(req).await,
        (&Method::GET, "previews/claim") => previews::claim(req).await,
        (&Method::GET, "previews/queue") => previews::queue(req).await,
        (&Method::GET, p) if p.starts_with("previews/state/") => previews::state(req, &p["previews/state/".len()..]).await,
        (&Method::POST, "previews/start") if json => previews::start(req).await,
        (&Method::POST, "previews/redo") => previews::redo(req).await,
        (&Method::POST, "previews/again") => previews::again(req).await,
        (&Method::PUT, p) if json && p.starts_with("previews/") => previews::put(req, &p["previews/".len()..]).await,
        (&Method::GET, p) if p.starts_with("assets/") && p.ends_with("/view") => view::view(req, &p["assets/".len()..p.len() - "/view".len()]).await,
        (&Method::GET, p) if p.starts_with("assets/") && p.ends_with("/given") => assets::serve_given(&p["assets/".len()..p.len() - "/given".len()]).await,
        (&Method::GET, p) if p.starts_with("assets/") && p.ends_with("/look") => packs::look(req, &p["assets/".len()..p.len() - "/look".len()]).await,
        (&Method::GET, p) if p.strip_prefix("assets/").is_some_and(files::is_sha) => assets::serve(&p["assets/".len()..]).await,
        (&Method::GET, p) if p.starts_with("textures/") => texture::one(req, &p["textures/".len()..]).await,
        (&Method::POST, "elements") if json => packs::pack(req).await,
        (&Method::GET, "declarations") => declarations::list(req).await,
        (&Method::GET, "declarations/all") => declarations::all().await,
        (&Method::GET, "declarations/version") => declarations::version().await,
        (&Method::POST, "declarations/lookup") if json => declarations::lookup(req).await,
        (&Method::GET, p) if p.starts_with("declarations/") => declarations::one(&p["declarations/".len()..]).await,
        (&Method::GET, p) if p.starts_with("books/") => series::get(&p["books/".len()..]).await,
        (&Method::GET, "include") => include::get(req).await,
        (&Method::POST, "code/check") if json => code::check_text(req),
        (&Method::GET, "tags") => tags::list(req).await,
        (&Method::POST, "posts/tags") if json => proposals::tag_many(req).await,
        (&Method::GET, "authors") => authors::search(req).await,
        (&Method::GET, p) if p.starts_with("authors/") => authors::one(req, &p["authors/".len()..]).await,
        (&Method::GET, "users") => roles::list(req).await,
        (&Method::GET, "proposals") => proposals::list(req).await,
        (&Method::GET, "proposals/count") => proposals::counts(req).await,
        (&Method::GET, "proposals/log") => proposals::log(req).await,
        (&Method::GET, "users/search") => roles::search(req).await,
        (&Method::GET, p) if p.starts_with("users/") && p.ends_with("/grants") => roles::grants_of(req, &p["users/".len()..p.len() - "/grants".len()]).await,
        (&Method::GET, p) if p.starts_with("users/") => roles::one(req, &p["users/".len()..]).await,
        (&Method::GET, "notifications") => notify::list(req).await,
        (&Method::POST, "notifications/read") if json => notify::read_all(req).await,
        (&Method::POST, p) if p.starts_with("notifications/") && p.ends_with("/read") && json => notify::read_one(req, &p["notifications/".len()..p.len() - "/read".len()]).await,
        (&Method::GET, "tags/search") => tags::search(req).await,
        (&Method::GET, "files") => files::mine(req).await,
        (&Method::DELETE, p) if p.starts_with("files/") => files::delete(req, &p["files/".len()..]).await,
        (&Method::PUT, p) if p.starts_with("files/") && json => files::set_flags(req, &p["files/".len()..]).await,
        (&Method::GET, "limits") => files::get_limits(req).await,
        (&Method::PUT, "limits") if json => files::set_limits(req).await,
        (&Method::GET, "tokens") => auth::tokens(req).await,
        (&Method::POST, "oauth/register") if json => oauth::register(req).await,
        (&Method::GET, "oauth/client") => oauth::describe(req).await,
        (&Method::POST, "oauth/approve") if json => oauth::approve(req).await,
        (&Method::POST, "oauth/token") => oauth::token(req).await,
        (&Method::GET, "bots") => bots::list(req).await,
        (&Method::POST, "bots") if json => bots::create(req).await,
        (&Method::POST, p) if p.starts_with("bots/") && p.ends_with("/token") => bots::token(req, &p["bots/".len()..p.len() - "/token".len()], true).await,
        (&Method::DELETE, p) if p.starts_with("bots/") && p.ends_with("/token") => bots::token(req, &p["bots/".len()..p.len() - "/token".len()], false).await,
        (&Method::PUT, p) if json && p.starts_with("bots/") && p.ends_with("/picture") => bots::picture(req, &p["bots/".len()..p.len() - "/picture".len()], true).await,
        (&Method::DELETE, p) if p.starts_with("bots/") && p.ends_with("/picture") => bots::picture(req, &p["bots/".len()..p.len() - "/picture".len()], false).await,
        (&Method::POST, "tokens") if json => auth::token_new(req).await,
        (&Method::DELETE, p) if p.starts_with("tokens/") => auth::token_delete(req, &p["tokens/".len()..]).await,
        (&Method::PUT, p) if p.starts_with("tokens/") && json => auth::token_rights(req, &p["tokens/".len()..]).await,
        (&Method::POST, p) if p.starts_with("proposals/") && p.ends_with("/merge") && json => proposals::merge(req, &p["proposals/".len()..p.len() - "/merge".len()]).await,
        (&Method::PUT, p) if p.starts_with("proposals/") && json => proposals::put(req, &p["proposals/".len()..]).await,
        (&Method::PUT, p) if p.starts_with("authors/") && json => authors::edit(req, &p["authors/".len()..]).await,
        (&Method::POST, p) if p.starts_with("users/") && p.ends_with("/grants") && json => roles::grant(req, &p["users/".len()..p.len() - "/grants".len()]).await,
        (&Method::DELETE, p) if p.starts_with("users/") && p.contains("/grants/") => match p["users/".len()..].split_once("/grants/") {
            Some((id, right)) => roles::take(req, id, right).await,
            None => Reply::error(404, "not found"),
        },
        (&Method::DELETE, p) if p.starts_with("grants/") => roles::revoke(req, &p["grants/".len()..]).await,
        (&Method::GET, p) if p.starts_with("tags/") && p.ends_with("/edit") => tags::get_full(req, &p["tags/".len()..p.len() - "/edit".len()]).await,
        (&Method::GET, p) if p.starts_with("tags/") => tags::one(req, &p["tags/".len()..]).await,
        (&Method::PUT, p) if p.starts_with("tags/") && json => tags::edit(req, &p["tags/".len()..]).await,
        (&Method::DELETE, p) if p.starts_with("tags/") => tags::delete(req, &p["tags/".len()..]).await,
        (&Method::POST, "posts") if json => posts::create(req).await,
        (&Method::GET, "deleted-posts") => history::deleted(req).await,
        (&Method::GET, "reports") => reports::list(req).await,
        (&Method::GET, "reports/open") => reports::count(req).await,
        (&Method::POST, "contact") if json => reports::contact(req).await,
        (&Method::PUT, p) if p.starts_with("reports/") && json => reports::close(req, &p["reports/".len()..]).await,
        (m, p) if p.starts_with("posts/") => match (m, p["posts/".len()..].split_once('/')) {
            (&Method::GET, Some((id, "history"))) => history::list(req, id).await,
            (&Method::GET, Some((id, "assets"))) => for_map::of_post(req, id).await,
            (&Method::GET, Some((id, "alike"))) => assets::alike(req, id).await,
            (&Method::GET, Some((id, "source"))) => translations::source(req, id).await,
            (&Method::GET, Some((id, rev))) if rev.starts_with("rev/") => history::one(req, id, &rev["rev/".len()..]).await,
            (&Method::POST, Some((id, "restore"))) if json => history::restore(req, id).await,
            (&Method::POST, Some((id, "report"))) if json => reports::create(req, id).await,
            (&Method::POST, Some((id, "close"))) if json => closed::close(req, id).await,
            (&Method::POST, Some((id, "open"))) if json => closed::open(req, id).await,
            (_, Some(_)) => Reply::error(404, "not found"),
            (&Method::GET, None) => posts::one(req, &p["posts/".len()..]).await,
            (&Method::DELETE, None) => posts::delete(req, &p["posts/".len()..]).await,
            (&Method::PUT, None) if json => posts::edit(req, &p["posts/".len()..]).await,
            _ => Reply::error(405, "not allowed"),
        },
        _ => Reply::error(404, "not found"),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // `warraft read-map <map> <folder>`: a map's files read (map_read.rs),
    // in a process of its own, and nothing else of the site.
    let args: Vec<String> = std::env::args().collect();
    if let [_, what, map, out] = args.as_slice()
        && what == "read-map"
    {
        if let Err(e) = map_read::main(map, out) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // One TLS provider for reqwest, the gateway's WebSocket and Mongo.
    rustls::crypto::aws_lc_rs::default_provider().install_default().expect("the TLS provider");

    // Mongo (MONGO_URL, MONGO_DATABASE: the service's); the bot beside the site.
    if let (Ok(url), Ok(name)) = (std::env::var("MONGO_URL"), std::env::var("MONGO_DATABASE")) {
        let db = mongodb::Client::with_uri_str(&url).await?.database(&name);
        // `warraft new-bot <name>`: a bot of the site made, its token said
        // (new-bot.sh; then nothing else).
        if args.get(1).map(String::as_str) == Some("new-bot") {
            let name = args[2..].join(" ");
            let (id, token) = bots::make(&db, &name, None).await?;
            println!("bot {id}\ntoken {token}");
            return Ok(());
        }
        // Sessions gone once expired (Mongo's TTL index).
        let ttl = mongodb::IndexModel::builder()
            .keys(mongodb::bson::doc! { "expires": 1 })
            .options(mongodb::options::IndexOptions::builder().expire_after(std::time::Duration::ZERO).build())
            .build();
        // Indexes made at start: one that can't be (an old one of its name
        // in the way) is said, never the site down for it.
        let said = |what: &str, r: mongodb::error::Result<()>| {
            if let Err(e) = r {
                eprintln!("[mongo] {what}: {e}");
            }
        };
        said("sessions' index", db.collection::<mongodb::bson::Document>("session").create_index(ttl).await.map(|_| ()));
        said("posts' indexes", posts::indexes(&db).await);
        said("declarations' index", declarations::indexes(&db).await);
        said("posts' history's indexes", history::indexes(&db).await);
        said("tags' index", tags::indexes(&db).await);
        said("files' indexes", files::indexes(&db).await);
        said("assets' indexes", assets::indexes(&db).await);
        said("maps' files' indexes", map_files::indexes(&db).await);
        said("reports' indexes", reports::indexes(&db).await);
        said("closed files' indexes", closed::indexes(&db).await);
        said("notifications' indexes", notify::indexes(&db).await);
        said("authors' indexes", authors::indexes(&db).await);
        said("proposals' indexes", proposals::indexes(&db).await);
        said("OAuth's indexes", oauth::indexes(&db).await);
        said("chat's index", chat::indexes(&db).await);
        let _ = DB.set(db.clone());
        // First: what reads posts of models finds them by their keys.
        said("assets (models kept without the paths they name)", assets::start(&db).await);
        // After DB: it reads posts and files, writes the history.
        said("maps (kinds of posts, the maps' table)", maps::start(&db).await);
        roles::start().await;
        proposals::start().await;
        said("declarations' table", declarations::start(&db).await);
        said("books' links", series::start(&db).await);
        said("the Discord bot's state", bot::start(&db).await);
        // Last: after every migration, the collections as they are now.
        said("schema", schema::ensure(&db).await);
        tokio::spawn(files::repair());
        tokio::spawn(map_files::work());
        // The text search made from the posts (in memory), then kept in step.
        tokio::spawn(search::start());
        let of = db.clone();
        tokio::spawn(async move { said("posts without <files>", posts::files_out(&of).await) });
        tokio::spawn(history::sweep());
        tokio::spawn(bot::run(db));
    } else {
        println!("[mongo] off (no MONGO_URL, MONGO_DATABASE): sign-in and the bot too");
    }

    // Only this machine: on the server nginx in front is what's reached
    // from outside.
    let port = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000);
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let listener = TcpListener::bind(addr).await?;
    println!("http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        let io = TokioIo::new(stream);
        tokio::task::spawn(async move {
            if let Err(err) = http1::Builder::new().serve_connection(io, service_fn(handle)).with_upgrades().await {
                eprintln!("Error serving connection: {err}");
            }
        });
    }
}
