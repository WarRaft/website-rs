//! The game's natives (and functions, types, globals) described by
//! posts: a post says which one it describes by its declaration whole
//! (`<native>native CreateUnit takes player id, integer unitid, real x,
//! real y, real face returns unit</native>`), one line of JASS. Its name
//! is found by it, exactly (`GET /api/natives/<name>`), and the first
//! post naming it is its post: a later post naming it becomes a
//! proposal to edit that one (proposals.rs, `edit`), not a post of its
//! own, so a name can't be taken and left behind. Its `@param` lines
//! name its arguments (else the post is refused).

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

/// The `@param` lines of a text naming no argument of `d`: the first.
pub fn unknown_param(d: &Decl, body: &str) -> Option<String> {
    body.lines().filter_map(|l| l.trim_start().strip_prefix("@param ")).filter_map(|r| r.split_whitespace().next()).find(|n| !d.params.iter().any(|p| p == n)).map(String::from)
}

/// A post's native read from its text: (its name, the declaration as
/// written, one line), checked; none without `<native>`.
pub fn of(m: &crate::meta::Meta) -> Result<Option<(String, String)>, String> {
    let Some(line) = &m.native else { return Ok(None) };
    let d = parse(line)?;
    if let Some(p) = unknown_param(&d, &m.body) {
        return Err(format!("@param {p}: {} takes no {p}", d.name));
    }
    Ok(Some((d.name, line.split_whitespace().collect::<Vec<_>>().join(" "))))
}

fn posts() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("post"))
}

/// The post describing `name`, if one does.
pub async fn owner(name: &str) -> Option<Document> {
    posts()?.find_one(doc! { "native": name }).await.ok().flatten()
}

/// The index: a name described once.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let opts = mongodb::options::IndexOptions::builder().unique(true).partial_filter_expression(doc! { "native": { "$type": "string" } }).build();
    db.collection::<Document>("post").create_index(mongodb::IndexModel::builder().keys(doc! { "native": 1 }).options(opts).build()).await?;
    Ok(())
}

/// GET /api/natives/<name>: its post (`{name, declaration, post, title}`), 404 if none.
pub async fn one(name: &str) -> Reply {
    match owner(name).await {
        Some(p) => Reply::json(200, json!({ "name": name, "declaration": p.get_str("native_decl").ok(), "post": p.get_object_id("_id").map(|o| o.to_hex()).ok(), "title": p.get_str("title").ok() }).to_string()),
        None => Reply::error(404, "no post describes it"),
    }
}

/// GET /api/natives?q=<part>: the names described containing it (any
/// case), those starting with it first; at most 50.
pub async fn list(req: &Req) -> Reply {
    let Some(c) = posts() else { return Reply::json(200, "[]".into()) };
    let q = req.query("q").unwrap_or_default();
    let filter = if q.is_empty() { doc! { "native": { "$type": "string" } } } else { doc! { "native": { "$regex": regex_escape(&q), "$options": "i" } } };
    let list: Vec<Document> = match c.find(filter).projection(doc! { "native": 1, "native_decl": 1, "title": 1 }).sort(doc! { "native": 1 }).limit(500).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => return Reply::error(500, "the database"),
    };
    let ql = q.to_lowercase();
    let mut v: Vec<&Document> = list.iter().collect();
    v.sort_by_key(|d| !d.get_str("native").unwrap_or("").to_lowercase().starts_with(&ql));
    let out: Vec<_> = v.into_iter().take(50).map(|p| json!({ "name": p.get_str("native").ok(), "declaration": p.get_str("native_decl").ok(), "post": p.get_object_id("_id").map(|o| o.to_hex()).ok() })).collect();
    Reply::json(200, json!(out).to_string())
}

fn regex_escape(s: &str) -> String {
    s.chars().flat_map(|c| if c.is_ascii_alphanumeric() || c == '_' { vec![c] } else { vec!['\\', c] }).collect()
}

#[cfg(test)]
#[path = "natives.test.rs"]
mod tests;
