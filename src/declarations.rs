//! The game's declarations (natives, functions, types, globals)
//! described by posts: a post says which one it describes by its
//! declaration whole (`<declaration>native CreateUnit takes player id, integer unitid, real x,
//! real y, real face returns unit</declaration>`), one line of JASS. Its name
//! is found by it, exactly (`GET /api/declarations/<name>`), and the first
//! post naming it is its post: a later post naming it becomes a
//! proposal to edit that one (proposals.rs, `edit`), not a post of its
//! own, so a name can't be taken and left behind. Its `> [!PARAM] x`
//! callouts name its arguments (else the post is refused).
//!
//! The table `declarations` (the post's `kind` is `declaration`, maps.rs): a row a
//! name (its `_id`: a name described once), the post, the declaration,
//! what it is (native, function, type, global), its arguments; made from
//! the post's text whenever it's written (a name it no longer says let
//! go). The text stays as written.

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc, oid::ObjectId};
use serde_json::json;

/// A declaration read: what it is, its name, its arguments' names.
#[derive(Debug, PartialEq)]
pub struct Decl {
    /// `native`, `function`, `type`, `global`.
    pub kind: &'static str,
    pub name: String,
    pub params: Vec<String>,
}

fn ident(s: &str) -> Option<&str> {
    let ok = !s.is_empty() && s.bytes().next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_') && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    ok.then_some(s)
}

/// `native|function NAME takes ARGS returns T`, `type NAME extends T`,
/// `[constant] T [array] NAME [= value]` (`constant` before a native too).
pub fn parse(line: &str) -> Result<Decl, String> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let rest = line.strip_prefix("constant ").unwrap_or(&line);
    let bad = || format!("<native>: a JASS declaration (native, function, type or a global): «{line}»");
    for kind in ["native", "function"] {
        let Some(r) = rest.strip_prefix(kind).and_then(|r| r.strip_prefix(' ')) else { continue };
        let (name, r) = r.split_once(" takes ").ok_or_else(bad)?;
        let (args, ret) = r.rsplit_once(" returns ").ok_or_else(bad)?;
        ident(name).ok_or_else(bad)?;
        ident(ret.trim()).ok_or_else(bad)?;
        let mut params = Vec::new();
        if args.trim() != "nothing" {
            for a in args.split(',') {
                let w: Vec<&str> = a.split_whitespace().collect();
                let [t, n] = w.as_slice() else { return Err(bad()) };
                ident(t).ok_or_else(bad)?;
                params.push(ident(n).ok_or_else(bad)?.to_string());
            }
        }
        return Ok(Decl { kind, name: name.to_string(), params });
    }
    if let Some(r) = rest.strip_prefix("type ") {
        let (name, parent) = r.split_once(" extends ").ok_or_else(bad)?;
        ident(name).ok_or_else(bad)?;
        ident(parent.trim()).ok_or_else(bad)?;
        return Ok(Decl { kind: "type", name: name.to_string(), params: Vec::new() });
    }
    let head = rest.split_once('=').map_or(rest, |(h, _)| h);
    let w: Vec<&str> = head.split_whitespace().collect();
    let name = match w.as_slice() {
        [t, n] | [t, "array", n] => {
            ident(t).ok_or_else(bad)?;
            *n
        }
        _ => return Err(bad()),
    };
    Ok(Decl { kind: "global", name: ident(name).ok_or_else(bad)?.to_string(), params: Vec::new() })
}

/// The `> [!PARAM] name` callouts of a text (md-rs's) naming no argument
/// of `d`: the first.
pub fn unknown_param(d: &Decl, body: &str) -> Option<String> {
    let doc = md::Doc::new(body);
    let mut out = None;
    doc.root.each(&mut |n, _| {
        if out.is_some() || !matches!(&n.kind, md::Kind::CalloutTitle { kind } if kind == "param") {
            return;
        }
        let words = doc.words(n);
        if let Some(name) = words.split_whitespace().next()
            && !d.params.iter().any(|p| p == name)
        {
            out = Some(name.to_string());
        }
    });
    out
}

/// What a call does besides its value (jass-rs `effect`): `[!EFFECT]`'s word.
pub const EFFECTS: [&str; 4] = ["read", "create", "write", "wait"];

/// `[!PATCH]` and `[!EFFECT]` as they're read: a version is whose it is
/// first (`Blizzard 1.29.2`, `UjAPI 1.0.12.57`, `jass-vm 0.1`: the
/// declaration came with it there; the rest a note), an effect one of
/// [`EFFECTS`].
pub fn bad_callout(body: &str) -> Result<(), String> {
    let doc = md::Doc::new(body);
    let mut out = Ok(());
    doc.root.each(&mut |n, _| {
        let md::Kind::CalloutTitle { kind } = &n.kind else { return };
        if out.is_err() {
            return;
        }
        let words = doc.words(n);
        let mut w = words.split_whitespace();
        match kind.as_str() {
            "patch" => match (w.next(), w.next()) {
                (Some(who), Some(_)) if !who.starts_with(|c: char| c.is_ascii_digit()) => {}
                _ => out = Err(format!("[!PATCH] {words}: whose version, then it (`[!PATCH] Blizzard 1.29`, `[!PATCH] UjAPI 1.0.12.57`)")),
            },
            "effect" => {
                if !w.next().is_some_and(|e| EFFECTS.contains(&e)) {
                    out = Err(format!("[!EFFECT] {words}: one of {}", EFFECTS.join(", ")));
                }
            }
            _ => {}
        }
    });
    out
}

/// A post's native read from its text: (its name, the declaration as
/// written, one line), checked; none without `<native>`.
pub fn of(m: &crate::meta::Meta) -> Result<Option<(String, String)>, String> {
    let Some(line) = &m.declaration else { return Ok(None) };
    let d = parse(line)?;
    if let Some(p) = unknown_param(&d, &m.body) {
        return Err(format!("[!PARAM] {p}: {} takes no {p}", d.name));
    }
    bad_callout(&m.body)?;
    Ok(Some((d.name, line.split_whitespace().collect::<Vec<_>>().join(" "))))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

fn table() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("declarations"))
}

/// The name of the declaration `line` claimed for `post`: false if another
/// post has it (the name its row's `_id`: two at once, one wins).
pub async fn claim(post: ObjectId, line: &str) -> Result<bool, String> {
    let d = parse(line)?;
    let Some(c) = table() else { return Err("no database".into()) };
    let row = doc! { "_id": &d.name, "post": post, "declaration": line.split_whitespace().collect::<Vec<_>>().join(" "), "kind": d.kind, "params": &d.params };
    match c.replace_one(doc! { "_id": &d.name, "post": post }, row).upsert(true).await {
        Ok(_) => {}
        Err(e) if matches!(*e.kind, mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(ref w)) if w.code == 11000) => return Ok(false),
        Err(e) => return Err(e.to_string()),
    }
    // The names it said before let go.
    let _ = c.delete_many(doc! { "post": post, "_id": { "$ne": &d.name } }).await;
    Ok(true)
}

/// A declaration's post written or gone: the base's version on (after
/// the post's written: one asking then gets its text).
pub async fn changed() {
    if let Some(db) = crate::db() {
        let _ = db.collection::<Document>("meta").update_one(doc! { "_id": "declarations" }, doc! { "$inc": { "version": 1_i64 } }).upsert(true).await;
    }
}

/// The post's row as its text says now (none: gone, or no `<declaration>`).
pub async fn sync(post: ObjectId) {
    let (Some(c), Some(p)) = (table(), posts()) else { return };
    let line = p.find_one(doc! { "_id": post }).await.ok().flatten().and_then(|d| crate::meta::parse(d.get_str("text").unwrap_or("")).ok()).and_then(|m| m.declaration);
    match line {
        Some(l) => match claim(post, &l).await {
            Ok(true) => changed().await,
            Ok(false) => eprintln!("[declarations] {post}: its name is another post's"),
            Err(e) => eprintln!("[declarations] {post}: {e}"),
        },
        None => {
            if c.delete_many(doc! { "post": post }).await.is_ok_and(|r| r.deleted_count > 0) {
                changed().await;
            }
        }
    }
}

/// GET /api/declarations/version: `{version}`, a number on whenever a
/// declaration's post is written or goes: a tool keeping some checks it,
/// and only when it's changed asks for their `rev`s (`lookup`).
pub async fn version() -> Reply {
    let v = match crate::db() {
        Some(db) => db.collection::<Document>("meta").find_one(doc! { "_id": "declarations" }).await.ok().flatten().and_then(|d| d.get_i64("version").ok().or_else(|| d.get_i32("version").ok().map(i64::from))).unwrap_or(0),
        None => 0,
    };
    Reply::json(200, json!({ "version": v }).to_string())
}

/// The declaration a post describes: (its name, the declaration).
pub async fn of_post(post: ObjectId) -> Option<(String, String)> {
    let d = table()?.find_one(doc! { "post": post }).await.ok().flatten()?;
    Some((d.get_str("_id").ok()?.to_string(), d.get_str("declaration").unwrap_or("").to_string()))
}

/// A row as the API gives it.
fn row_json(d: &Document) -> serde_json::Value {
    json!({ "name": d.get_str("_id").ok(), "declaration": d.get_str("declaration").ok(), "post": d.get_object_id("post").map(|o| o.to_hex()).ok() })
}

/// The names a text's code has (md-rs's ```jass, ```vjass, ```zinc,
/// ```lua, ```angelscript blocks' words, and an `inline` code that's one word): what a
/// native's post is found used by (`idents`), each once, 2000 at most.
pub fn idents(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |w: &str| {
        if w.len() > 1 && w.len() <= 64 && ident(w).is_some() && out.len() < 2000 && !out.iter().any(|x| x == w) {
            out.push(w.to_string());
        }
    };
    let doc = md::Doc::new(text);
    let texts = |n: &md::Node| -> String { n.parts.iter().filter_map(|p| if let md::Part::Text(a, b) = p { Some(doc.text(*a, *b)) } else { None }).collect() };
    doc.root.each(&mut |n, _| match &n.kind {
        md::Kind::Codeblock { lang } if matches!(lang.trim().to_lowercase().as_str(), "jass" | "vjass" | "zinc" | "j" | "lua" | "angelscript" | "as") => {
            // `i--` is no comment but Lua's, `a // b` its division.
            let comment = if lang.trim().eq_ignore_ascii_case("lua") { '-' } else { '/' };
            for line in texts(n).lines() {
                // Not in its comments, strings and rawcodes.
                let mut s = String::new();
                let mut quote: Option<char> = None;
                let mut cs = line.chars().peekable();
                while let Some(c) = cs.next() {
                    match quote {
                        Some(_) if c == '\\' => {
                            cs.next();
                        }
                        Some(q) if c == q => quote = None,
                        Some(_) => {}
                        None if c == '"' || c == '\'' => quote = Some(c),
                        None if c == comment && cs.peek() == Some(&c) => break,
                        None => s.push(c),
                    }
                }
                for w in s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                    add(w);
                }
            }
        }
        md::Kind::Code => {
            let t = texts(n);
            let w = t.trim_end_matches("()");
            if ident(w).is_some() {
                add(w);
            }
        }
        _ => {}
    });
    out
}

/// Posts whose code has `name` but `not` (the native's own): `[{id,
/// title, of}]` (an answer's: the post it answers, its title), the
/// newest first, 50 at most.
pub async fn used_in(name: &str, not: mongodb::bson::oid::ObjectId) -> Vec<serde_json::Value> {
    let Some(c) = posts() else { return Vec::new() };
    let list: Vec<Document> = match c.find(doc! { "idents": name, "_id": { "$ne": not } }).projection(doc! { "title": 1, "answers": 1, "text": 1 }).sort(doc! { "_id": -1 }).limit(50).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for p in &list {
        let of = match p.get_str("title") {
            Ok(_) => None,
            Err(_) => match p.get_array("answers").ok().and_then(|a| a.first()).and_then(|b| b.as_object_id()) {
                Some(a) => c.find_one(doc! { "_id": a }).projection(doc! { "title": 1 }).await.ok().flatten().map(|d| json!({ "id": a.to_hex(), "title": d.get_str("title").ok() })),
                None => None,
            },
        };
        out.push(json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).ok(), "title": p.get_str("title").ok(), "of": of }));
    }
    out
}

#[derive(serde::Deserialize)]
struct Lookup {
    names: Vec<String>,
    #[serde(default)]
    text: bool,
}

/// POST /api/declarations/lookup (`{names, text}`, 500 names at most):
/// those a post describes: `[{name, declaration, post, rev}]` (code's
/// names made links; a tool keeping them compares `rev`), with `text`
/// each post's text (a name not there: no post describes it).
pub async fn lookup(req: &Req) -> Reply {
    let Ok(l) = serde_json::from_slice::<Lookup>(&req.body) else { return Reply::error(400, "{names: [...], text: false}") };
    let (Some(c), Some(p)) = (table(), posts()) else { return Reply::json(200, "[]".into()) };
    let names: Vec<&String> = l.names.iter().take(500).collect();
    let list: Vec<Document> = match c.find(doc! { "_id": { "$in": names } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ids: Vec<ObjectId> = list.iter().filter_map(|r| r.get_object_id("post").ok()).collect();
    let fields = if l.text { doc! { "rev": 1, "text": 1 } } else { doc! { "rev": 1 } };
    let found: std::collections::HashMap<ObjectId, Document> = match p.find(doc! { "_id": { "$in": &ids } }).projection(fields).await {
        Ok(cur) => cur.try_collect::<Vec<Document>>().await.unwrap_or_default().into_iter().filter_map(|d| Some((d.get_object_id("_id").ok()?, d))).collect(),
        Err(_) => return Reply::error(500, "the database"),
    };
    // A name claimed by a post not written yet (or gone meanwhile): not there.
    let out: Vec<_> = list
        .iter()
        .filter_map(|r| {
            let post = found.get(&r.get_object_id("post").ok()?)?;
            let mut j = row_json(r);
            j["rev"] = json!(crate::posts::rev_of(post));
            if l.text {
                j["text"] = json!(post.get_str("text").ok());
            }
            Some(j)
        })
        .collect();
    Reply::json(200, json!(out).to_string())
}

/// The post describing `name`, if one does.
pub async fn owner(name: &str) -> Option<Document> {
    let row = table()?.find_one(doc! { "_id": name }).await.ok().flatten()?;
    posts()?.find_one(doc! { "_id": row.get_object_id("post").ok()? }).await.ok().flatten()
}

/// The table at start: its index; and what natives were called before
/// made declarations (once, when the old table is there): `<native>` in
/// every text (posts, their versions, the gone, proposals) made
/// `<declaration>`, the posts' kind `declaration`, the rows moved.
pub async fn start(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let t = db.collection::<Document>("declarations");
    t.create_index(mongodb::IndexModel::builder().keys(doc! { "post": 1 }).build()).await?;
    // What posts kept of a native before (`native`, `native_decl`): left
    // in a deleted post (a restore would bring it back).
    for (c, p) in [("post", ""), ("post_gone", "post.")] {
        let (a, b) = (format!("{p}native"), format!("{p}native_decl"));
        db.collection::<Document>(c).update_many(doc! { "$or": [{ &a: { "$exists": true } }, { &b: { "$exists": true } }] }, doc! { "$unset": { &a: "", &b: "" } }).await?;
    }
    let names = db.list_collection_names().await?;
    if !names.iter().any(|n| n == "natives") {
        return Ok(());
    }
    let swap = |f: &str| doc! { "$replaceAll": { "input": { "$replaceAll": { "input": format!("${f}"), "find": "<native>", "replacement": "<declaration>" } }, "find": "</native>", "replacement": "</declaration>" } };
    for (c, fields) in [("post", &["text"][..]), ("post_rev", &["text"]), ("post_gone", &["text"]), ("proposal", &["text", "was"])] {
        for f in fields {
            let filter = doc! { *f: { "$regex": "<native>" } };
            let n = db.collection::<Document>(c).update_many(filter, vec![doc! { "$set": { *f: swap(f) } }]).await?.modified_count;
            if n > 0 {
                println!("[declarations] {c}.{f}: <native> made <declaration> in {n}");
            }
        }
    }
    db.collection::<Document>("post").update_many(doc! { "kind": "native" }, doc! { "$set": { "kind": "declaration" } }).await?;
    let old: Vec<Document> = db.collection::<Document>("natives").find(doc! {}).await?.try_collect().await?;
    if !old.is_empty() {
        let _ = t.insert_many(&old).ordered(false).await;
    }
    db.collection::<Document>("natives").drop().await?;
    println!("[declarations] {} rows moved from natives", old.len());
    Ok(())
}

/// The index: the names posts' code has.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let c = db.collection::<Document>("post");
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "idents": 1, "_id": -1 }).build()).await?;
    // Posts written before `idents`, or before AngelScript's blocks were read: theirs read.
    let old: Vec<Document> = c.find(doc! { "$or": [{ "idents": { "$exists": false } }, { "text": { "$regex": "```(angelscript|as)\\s", "$options": "i" } }] }).projection(doc! { "text": 1, "idents": 1 }).await?.try_collect().await?;
    for p in old {
        let names = idents(p.get_str("text").unwrap_or(""));
        let same = p.get_array("idents").is_ok_and(|a| a.iter().filter_map(|b| b.as_str()).eq(names.iter().map(String::as_str)));
        if let (Ok(id), false) = (p.get_object_id("_id"), same) {
            c.update_one(doc! { "_id": id }, doc! { "$set": { "idents": names } }).await?;
        }
    }
    Ok(())
}

/// GET /api/declarations/<name>: its post (`{name, declaration, post, title}`), 404 if none.
pub async fn one(name: &str) -> Reply {
    let row = match table() {
        Some(t) => t.find_one(doc! { "_id": name }).await.ok().flatten(),
        None => None,
    };
    let Some(row) = row else { return Reply::error(404, "no post describes it") };
    let title = match (posts(), row.get_object_id("post")) {
        (Some(p), Ok(id)) => p.find_one(doc! { "_id": id }).projection(doc! { "title": 1 }).await.ok().flatten().and_then(|d| d.get_str("title").ok().map(String::from)),
        _ => None,
    };
    let mut j = row_json(&row);
    j["title"] = json!(title);
    Reply::json(200, j.to_string())
}

/// The rows whose names have `q` in them (any case; none: all).
fn named(q: &str) -> Document {
    if q.is_empty() { doc! {} } else { doc! { "_id": { "$regex": regex_escape(q), "$options": "i" } } }
}

/// The posts of the names `q` is in: what narrows their tags (tags.rs).
pub async fn posts_named(q: &str) -> Vec<ObjectId> {
    let Some(c) = table() else { return Vec::new() };
    let Ok(cur) = c.find(named(q)).projection(doc! { "post": 1 }).await else { return Vec::new() };
    cur.try_collect::<Vec<Document>>().await.unwrap_or_default().iter().filter_map(|r| r.get_object_id("post").ok()).collect()
}

/// The declarations' posts with the tags asked (`tags` all, `not` none);
/// none asked: None.
async fn tagged(req: &Req) -> Result<Option<Vec<ObjectId>>, Reply> {
    let list = |k: &str| req.query(k).unwrap_or_default().split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect::<Vec<_>>();
    let mut on = Document::new();
    let (mut all, mut none) = (Vec::new(), Vec::new());
    for t in list("tags") {
        // A tag nobody has: nothing has it either.
        let Some(id) = crate::tags::find(&t).await else { return Ok(Some(Vec::new())) };
        all.push(id);
    }
    for t in list("not") {
        none.extend(crate::tags::find(&t).await);
    }
    if !all.is_empty() {
        on.insert("$all", all);
    }
    if !none.is_empty() {
        on.insert("$nin", none);
    }
    if on.is_empty() {
        return Ok(None);
    }
    let Some(p) = posts() else { return Ok(Some(Vec::new())) };
    let bad = |_| Reply::error(500, "the database");
    let found: Vec<Document> = p.find(doc! { "kind": "declaration", "tags": on }).projection(doc! { "_id": 1 }).await.map_err(bad)?.try_collect().await.map_err(bad)?;
    Ok(Some(found.iter().filter_map(|d| d.get_object_id("_id").ok()).collect()))
}

/// GET /api/declarations?q=<part>&from=<n>: the names described containing it
/// (any case; none: all), those starting with it first, then by name;
/// 50 from the `from`th. `tags`, `not` (spellings, comma-separated): those
/// whose posts have all of the first, none of the second.
pub async fn list(req: &Req) -> Reply {
    let Some(c) = table() else { return Reply::json(200, "[]".into()) };
    let q = req.query("q").unwrap_or_default();
    let mut filter = named(&q);
    match tagged(req).await {
        Ok(Some(ids)) => drop(filter.insert("post", doc! { "$in": ids })),
        Ok(None) => {}
        Err(r) => return r,
    }
    let from: usize = req.query("from").and_then(|f| f.parse().ok()).unwrap_or(0);
    let list: Vec<Document> = match c.find(filter).sort(doc! { "_id": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ql = q.to_lowercase();
    let mut v: Vec<&Document> = list.iter().collect();
    v.sort_by_key(|d| !d.get_str("_id").unwrap_or("").to_lowercase().starts_with(&ql));
    let out: Vec<_> = v.into_iter().skip(from).take(50).map(row_json).collect();
    Reply::json(200, json!(out).to_string())
}

/// GET /api/declarations/all: every declaration described, with its
/// post's text (`[{name, declaration, post, text}]`, by name): what a
/// tool keeps to read them without the site (jass-rs's natives.sh).
pub async fn all() -> Reply {
    let (Some(c), Some(p)) = (table(), posts()) else { return Reply::json(200, "[]".into()) };
    let rows: Vec<Document> = match c.find(doc! {}).sort(doc! { "_id": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ids: Vec<ObjectId> = rows.iter().filter_map(|r| r.get_object_id("post").ok()).collect();
    let texts: std::collections::HashMap<ObjectId, String> = match p.find(doc! { "_id": { "$in": &ids } }).projection(doc! { "text": 1 }).await {
        Ok(cur) => cur.try_collect::<Vec<Document>>().await.unwrap_or_default().into_iter().filter_map(|d| Some((d.get_object_id("_id").ok()?, d.get_str("text").ok()?.to_string()))).collect(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let out: Vec<_> = rows
        .iter()
        .map(|r| {
            let mut j = row_json(r);
            j["text"] = json!(r.get_object_id("post").ok().and_then(|id| texts.get(&id)));
            j
        })
        .collect();
    Reply::json(200, json!(out).to_string())
}

pub fn regex_escape(s: &str) -> String {
    s.chars().flat_map(|c| if c.is_ascii_alphanumeric() || c == '_' { vec![c] } else { vec!['\\', c] }).collect()
}

#[cfg(test)]
#[path = "declarations.test.rs"]
mod tests;
