//! The game's natives (and functions, types, globals) described by
//! posts: a post says which one it describes by its declaration whole
//! (`<native>native CreateUnit takes player id, integer unitid, real x,
//! real y, real face returns unit</native>`), one line of JASS. Its name
//! is found by it, exactly (`GET /api/natives/<name>`), and the first
//! post naming it is its post: a later post naming it becomes a
//! proposal to edit that one (proposals.rs, `edit`), not a post of its
//! own, so a name can't be taken and left behind. Its `> [!PARAM] x`
//! callouts name its arguments (else the post is refused).

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc};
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

/// The `> [!PARAM] name` callouts of a text naming no argument of `d`: the first.
pub fn unknown_param(d: &Decl, body: &str) -> Option<String> {
    body.lines()
        .filter_map(|l| {
            let r = l.trim_start().strip_prefix("> [!")?;
            r.get(..6).filter(|k| k.eq_ignore_ascii_case("param]")).map(|_| r[6..].trim())
        })
        .filter_map(|r| r.split_whitespace().next())
        .find(|n| !d.params.iter().any(|p| p == n))
        .map(String::from)
}

/// A post's native read from its text: (its name, the declaration as
/// written, one line), checked; none without `<native>`.
pub fn of(m: &crate::meta::Meta) -> Result<Option<(String, String)>, String> {
    let Some(line) = &m.native else { return Ok(None) };
    let d = parse(line)?;
    if let Some(p) = unknown_param(&d, &m.body) {
        return Err(format!("[!PARAM] {p}: {} takes no {p}", d.name));
    }
    Ok(Some((d.name, line.split_whitespace().collect::<Vec<_>>().join(" "))))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// The names a text's code has (its ```jass, ```vjass, ```zinc,
/// ```lua blocks' words, and an `inline` code that's one word): what a
/// native's post is found used by (`idents`), each once, 2000 at most.
pub fn idents(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |w: &str| {
        if w.len() > 1 && w.len() <= 64 && ident(w).is_some() && out.len() < 2000 && !out.iter().any(|x| x == w) {
            out.push(w.to_string());
        }
    };
    let words = |s: &str, add: &mut dyn FnMut(&str)| {
        for w in s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            add(w);
        }
    };
    let mut code: Option<bool> = None;
    for line in text.lines() {
        // A quote's (a callout's) lines: what's after its marks.
        let line = line.trim_start().trim_start_matches(|c: char| c == '>' || c == ' ');
        let t = line;
        if let Some(rest) = t.strip_prefix("```") {
            code = match code {
                Some(_) => None,
                None => Some(matches!(rest.trim().to_lowercase().as_str(), "jass" | "vjass" | "zinc" | "j" | "lua")),
            };
            continue;
        }
        match code {
            Some(true) => {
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
                        None if (c == '/' || c == '-') && cs.peek() == Some(&c) => break,
                        None => s.push(c),
                    }
                }
                words(&s, &mut add);
            }
            Some(false) => {}
            None => {
                for (n, part) in line.split('`').enumerate() {
                    if n % 2 == 1 && ident(part.trim_end_matches("()")).is_some() {
                        add(part.trim_end_matches("()"));
                    }
                }
            }
        }
    }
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
}

/// POST /api/natives/lookup (`{names}`, 500 at most): those a post
/// describes: `[{name, declaration, post}]` (code's names made links).
pub async fn lookup(req: &Req) -> Reply {
    let Ok(l) = serde_json::from_slice::<Lookup>(&req.body) else { return Reply::error(400, "{names: [...]}") };
    let Some(c) = posts() else { return Reply::json(200, "[]".into()) };
    let names: Vec<&String> = l.names.iter().take(500).collect();
    let list: Vec<Document> = match c.find(doc! { "native": { "$in": names } }).projection(doc! { "native": 1, "native_decl": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let out: Vec<_> = list.iter().map(|p| json!({ "name": p.get_str("native").ok(), "declaration": p.get_str("native_decl").ok(), "post": p.get_object_id("_id").map(|o| o.to_hex()).ok() })).collect();
    Reply::json(200, json!(out).to_string())
}

/// The post describing `name`, if one does.
pub async fn owner(name: &str) -> Option<Document> {
    posts()?.find_one(doc! { "native": name }).await.ok().flatten()
}

/// The index: a name described once.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let opts = mongodb::options::IndexOptions::builder().unique(true).partial_filter_expression(doc! { "native": { "$type": "string" } }).build();
    let c = db.collection::<Document>("post");
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "native": 1 }).options(opts).build()).await?;
    c.create_index(mongodb::IndexModel::builder().keys(doc! { "idents": 1, "_id": -1 }).build()).await?;
    // Posts written before `idents`: theirs read.
    let old: Vec<Document> = c.find(doc! { "idents": { "$exists": false } }).projection(doc! { "text": 1 }).await?.try_collect().await?;
    for p in old {
        if let Ok(id) = p.get_object_id("_id") {
            c.update_one(doc! { "_id": id }, doc! { "$set": { "idents": idents(p.get_str("text").unwrap_or("")) } }).await?;
        }
    }
    Ok(())
}

/// GET /api/natives/<name>: its post (`{name, declaration, post, title}`), 404 if none.
pub async fn one(name: &str) -> Reply {
    match owner(name).await {
        Some(p) => Reply::json(200, json!({ "name": name, "declaration": p.get_str("native_decl").ok(), "post": p.get_object_id("_id").map(|o| o.to_hex()).ok(), "title": p.get_str("title").ok() }).to_string()),
        None => Reply::error(404, "no post describes it"),
    }
}

/// GET /api/natives?q=<part>&from=<n>: the names described containing it
/// (any case; none: all), those starting with it first, then by name;
/// 50 from the `from`th.
pub async fn list(req: &Req) -> Reply {
    let Some(c) = posts() else { return Reply::json(200, "[]".into()) };
    let q = req.query("q").unwrap_or_default();
    let filter = if q.is_empty() { doc! { "native": { "$type": "string" } } } else { doc! { "native": { "$regex": regex_escape(&q), "$options": "i" } } };
    let from: usize = req.query("from").and_then(|f| f.parse().ok()).unwrap_or(0);
    let list: Vec<Document> = match c.find(filter).projection(doc! { "native": 1, "native_decl": 1 }).sort(doc! { "native": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ql = q.to_lowercase();
    let mut v: Vec<&Document> = list.iter().collect();
    v.sort_by_key(|d| !d.get_str("native").unwrap_or("").to_lowercase().starts_with(&ql));
    let out: Vec<_> = v.into_iter().skip(from).take(50).map(|p| json!({ "name": p.get_str("native").ok(), "declaration": p.get_str("native_decl").ok(), "post": p.get_object_id("_id").map(|o| o.to_hex()).ok() })).collect();
    Reply::json(200, json!(out).to_string())
}

pub fn regex_escape(s: &str) -> String {
    s.chars().flat_map(|c| if c.is_ascii_alphanumeric() || c == '_' { vec![c] } else { vec!['\\', c] }).collect()
}

#[cfg(test)]
#[path = "natives.test.rs"]
mod tests;
