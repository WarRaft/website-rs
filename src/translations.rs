//! Translations: a post's text in other languages, a unit at a time
//! (units.rs). A post says its language (`<lang>ru</lang>`); an answer
//! translating it says from what into what (`<translation>ru →
//! en</translation>`, `->` too) and is the post's text translated, as
//! much of it as the translator did: its units are the original's in
//! order (else it's refused, the first that differs said), a unit left
//! as the source has it isn't translated, and what a unit's words don't
//! change stays (inline code, links' addresses, formulas, `@words`).
//! The source is the post as the translator reads it in that language
//! (its translations into it, else the original): a translation from a
//! translation (ru → en → zh) is of the English, and goes when the
//! English it was made of does.
//!
//! It's a proposal (proposals.rs, `what: translation`): the post's
//! author or the right `translations` accepts it (theirs at once). Each
//! unit's translation is kept by the hash of the text it translates: the
//! author changes a unit, its translations no longer match and the
//! readers see it in the next language they read, or the original; the
//! text coming back, they match again. Of a unit translated twice the
//! last accepted is shown.
//!
//! A reader's languages (`?langs=uk,ru,en`, else the browser's
//! Accept-Language): for each unit the first of them it's in.

use crate::http::{Reply, Req};
use crate::units::{Kind, Unit, hash, units};
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use std::collections::HashMap;

/// A language's code as written (`ru`, `en`, `pt-BR`, `zh-Hant`): its
/// first part 2 or 3 letters (lower case), the rest 2 to 8 letters or
/// digits each.
pub fn code(s: &str) -> Option<String> {
    let mut parts = s.trim().split('-');
    let first = parts.next()?.to_ascii_lowercase();
    if !(2..=3).contains(&first.len()) || !first.bytes().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let mut out = first;
    for p in parts {
        if !(2..=8).contains(&p.len()) || !p.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        out.push('-');
        out.push_str(p);
    }
    Some(out)
}

/// `<translation>`'s `ru → en` (`->` too): from, into.
pub fn pair(s: &str) -> Option<(String, String)> {
    let (a, b) = s.split_once('→').or_else(|| s.split_once("->"))?;
    let (a, b) = (code(a)?, code(b)?);
    (a != b).then_some((a, b))
}

/// The accepted translations of a post: (into, from, the source's hash)
/// → the text (the last accepted).
#[derive(Default, Debug)]
pub struct Table(HashMap<(String, String, String), String>);

impl Table {
    /// From a list of accepted translations (`value` into, `source` from,
    /// `units` [{lang, src, text}]) in the order they were accepted.
    pub fn of(list: &[Document]) -> Table {
        let mut t = HashMap::new();
        for d in list {
            let into = d.get_str("value").unwrap_or("").to_string();
            for u in d.get_array("units").into_iter().flatten().filter_map(Bson::as_document) {
                let (Ok(from), Ok(src), Ok(text)) = (u.get_str("lang"), u.get_str("src"), u.get_str("text")) else { continue };
                t.insert((into.clone(), from.to_string(), src.to_string()), text.to_string());
            }
        }
        Table(t)
    }

    /// The languages it has translations into.
    pub fn langs(&self) -> Vec<String> {
        let mut v: Vec<String> = self.0.keys().map(|k| k.0.clone()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// A unit (`text`, in the post's language `base`) in `lang`, if it's
    /// there: the original, or a translation of it, or of a translation
    /// of it (to 4 steps).
    pub fn resolve(&self, text: &str, base: &str, lang: &str) -> Option<String> {
        self.resolve_at(text, base, lang, 0)
    }

    fn resolve_at(&self, text: &str, base: &str, lang: &str, depth: u8) -> Option<String> {
        if lang == base {
            return Some(text.to_string());
        }
        if depth > 4 {
            return None;
        }
        let mut froms: Vec<&String> = self.0.keys().filter(|k| k.0 == lang).map(|k| &k.1).collect();
        froms.sort();
        froms.dedup();
        // The original first: a translation of it before one of a translation.
        froms.sort_by_key(|f| *f != base);
        for from in froms {
            if let Some(s) = self.resolve_at(text, base, from, depth + 1)
                && let Some(t) = self.0.get(&(lang.to_string(), from.clone(), hash(&s)))
            {
                return Some(t.clone());
            }
        }
        None
    }
}

/// A post's text as a reader of `chain` reads it: each unit in the first
/// of the languages it's in (the original's last); and each unit's
/// language.
pub fn compose(src: &str, base: &str, table: &Table, chain: &[String]) -> (String, Vec<String>) {
    let us = units(src);
    let mut langs = Vec::with_capacity(us.len());
    let text = crate::units::replaced(src, &us, |i| {
        let original = us[i].text(src);
        for l in chain {
            if let Some(t) = table.resolve(original, base, l) {
                langs.push(l.clone());
                return (l != base).then_some(t);
            }
        }
        langs.push(base.to_string());
        None
    });
    (text, langs)
}

/// How much of the post each language has (the original's 100): per
/// cent of its units' letters, the original's.
pub fn progress(src: &str, base: &str, table: &Table) -> Vec<(String, u32)> {
    let us = units(src);
    let weight = |u: &Unit| u.text(src).chars().count().max(1);
    let total: usize = us.iter().map(weight).sum::<usize>().max(1);
    let mut out = vec![(base.to_string(), 100)];
    for l in table.langs().into_iter().filter(|l| l != base) {
        let done: usize = us.iter().filter(|u| table.resolve(u.text(src), base, &l).is_some()).map(weight).sum();
        out.push((l, (done * 100 / total) as u32));
    }
    out
}

/// A reader's languages: `?langs=` (comma-separated), else the
/// browser's Accept-Language (by its order); each followed by its first
/// part (`pt-BR`, `pt`), once.
pub fn chain(req: &Req) -> Vec<String> {
    let given = req.query("langs").map(String::from).unwrap_or_else(|| {
        let mut l: Vec<(f32, String)> = req
            .header("accept-language")
            .unwrap_or("")
            .split(',')
            .filter_map(|p| {
                let mut it = p.split(';');
                let tag = it.next()?.trim().to_string();
                let q = it.find_map(|x| x.trim().strip_prefix("q=").and_then(|v| v.parse().ok())).unwrap_or(1.0);
                Some((q, tag))
            })
            .collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        l.into_iter().map(|(_, t)| t).collect::<Vec<_>>().join(",")
    });
    chain_of(&given)
}

/// `uk,pt-BR,en`'s chain (see [`chain`]), at most 8.
pub fn chain_of(given: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in given.split(',').filter_map(code) {
        let first = c.split('-').next().unwrap_or("").to_string();
        for l in [c, first] {
            if !out.contains(&l) {
                out.push(l);
            }
        }
    }
    out.truncate(8);
    out
}

/// What the words of a unit keep: its inline code, links' addresses,
/// formulas and `@words` (sorted: their order may change).
fn fixed(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    // `code`: to the same run of backticks.
    while let Some(i) = rest.find('`') {
        let n = rest[i..].bytes().take_while(|c| *c == b'`').count();
        let ticks = "`".repeat(n);
        match rest[i + n..].find(&ticks) {
            Some(j) => {
                out.push(rest[i..i + n + j + n].to_string());
                rest = &rest[i + n + j + n..];
            }
            None => break,
        }
    }
    let plain: String = {
        // The text without its code (its words aren't these).
        let mut s = text.to_string();
        for c in &out {
            s = s.replacen(c.as_str(), " ", 1);
        }
        s
    };
    let mut at = 0;
    while let Some(i) = plain[at..].find("](") {
        let start = at + i + 2;
        let Some(j) = plain[start..].find(')') else { break };
        out.push(format!("]({})", &plain[start..start + j]));
        at = start + j;
    }
    let mut at = 0;
    while let Some(i) = plain[at..].find("<math>") {
        let start = at + i;
        let Some(j) = plain[start..].find("</math>") else { break };
        out.push(plain[start..start + j + 7].to_string());
        at = start + j + 7;
    }
    for w in plain.split_whitespace() {
        if (w.starts_with("https://") || w.starts_with("http://")) && !w.contains("](") {
            out.push(w.trim_end_matches([')', '.', ',', ';', ':']).to_string());
        }
        if let Some(rest) = w.strip_prefix('@')
            && rest.chars().next().is_some_and(char::is_alphanumeric)
        {
            out.push(w.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_').to_string());
        }
    }
    out.sort();
    out
}

/// One unit translated: the language of the text it translates, that
/// text's hash, the translation.
#[derive(Debug, PartialEq)]
pub struct Done {
    pub lang: String,
    pub src: String,
    pub text: String,
}

/// An answer's translation read against its source: `source`, the post
/// in the source's language (`compose` with [from, base]) and each unit's
/// language; `answer`, the answer's text. What it translates, or what's
/// wrong (the first unit that differs).
pub fn read(source: &str, source_langs: &[String], answer: &str) -> Result<Vec<Done>, String> {
    let (s, a) = (units(source), units(answer));
    // The title: translated if the answer has one.
    let titled = |v: &[Unit]| v.first().is_some_and(|u| u.kind == Kind::Title);
    let (s_title, a_title) = (titled(&s), titled(&a));
    let mut pairs: Vec<(usize, &Unit)> = Vec::new();
    let (s0, a0) = (usize::from(s_title), usize::from(a_title));
    if s_title && a_title {
        pairs.push((0, &a[0]));
    } else if a_title {
        return Err("<title>: the post has none".into());
    }
    let (sb, ab) = (&s[s0..], &a[a0..]);
    for (i, (x, y)) in sb.iter().zip(ab).enumerate() {
        if x.kind != y.kind {
            return Err(format!("unit {}: the source's is {} («{}»), the translation's {}", i + 1, x.kind.name(), short(x.text(source)), y.kind.name()));
        }
        pairs.push((s0 + i, y));
    }
    if sb.len() != ab.len() {
        let (n, m) = (sb.len(), ab.len());
        let what = if m < n { format!("its unit {} («{}») isn't in the translation", m + 1, short(sb[m].text(source))) } else { format!("the translation's unit {} («{}») isn't in it", n + 1, short(ab[n].text(answer))) };
        return Err(format!("the source has {n} units, the translation {m}: {what}"));
    }
    let mut out = Vec::new();
    for (si, y) in pairs {
        let (from, to) = (s[si].text(source), y.text(answer));
        if from == to {
            continue;
        }
        if fixed(from) != fixed(to) {
            let (a, b) = (fixed(from), fixed(to));
            let gone: Vec<&String> = a.iter().filter(|x| !b.contains(x)).collect();
            let new: Vec<&String> = b.iter().filter(|x| !a.contains(x)).collect();
            return Err(format!("unit «{}»: code, links, formulas and @words stay as they are (missing: {gone:?}, new: {new:?})", short(from)));
        }
        out.push(Done { lang: source_langs.get(si).cloned().unwrap_or_default(), src: hash(from), text: to.to_string() });
    }
    Ok(out)
}

/// A text's start, to name it in an error.
fn short(t: &str) -> String {
    let mut s: String = t.chars().take(40).collect();
    if t.chars().count() > 40 {
        s.push('…');
    }
    s.replace('\n', " ")
}

fn proposals() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("proposal"))
}

/// A post's accepted translations, as a table.
pub async fn table(post: ObjectId) -> Table {
    let Some(c) = proposals() else { return Table::default() };
    let list: Vec<Document> = match c.find(doc! { "post": post, "what": "translation", "state": "accepted" }).sort(doc! { "decided": 1 }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    Table::of(&list)
}

/// A translation asked by an answer: of which post, into what, from
/// what, its units.
pub struct Wanted {
    pub post: ObjectId,
    pub into: String,
    pub from: String,
    pub units: Vec<Done>,
}

/// An answer's `<translation>` read (none without one): one post
/// answered, which says its language; checked against the post as it
/// is in the source's language.
pub async fn wanted(text: &str, m: &crate::meta::Meta) -> Result<Option<Wanted>, Reply> {
    let Some(t) = &m.translation else { return Ok(None) };
    let Some((from, into)) = pair(t) else { return Err(Reply::error(400, "<translation>: two languages' codes, from → into (ru → en)")) };
    let [answered] = m.reply.as_slice() else { return Err(Reply::error(400, "<translation>: an answer to the one post it translates (one <reply>)")) };
    let Ok(post) = ObjectId::parse_str(answered) else { return Err(Reply::error(400, "<reply>: not a post's id")) };
    let Some(db) = crate::db() else { return Err(Reply::error(503, "no database")) };
    let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": post }).await else { return Err(Reply::error(400, "the post translated isn't there")) };
    let Ok(base) = p.get_str("lang") else { return Err(Reply::error(400, "the post says no language (<lang>): it isn't translated")) };
    if into == base {
        return Err(Reply::error(400, &format!("the post is in {base} already")));
    }
    let src = p.get_str("text").unwrap_or("");
    let table = table(post).await;
    let (source, langs) = compose(src, base, &table, &[from.clone(), base.to_string()]);
    let units = read(&source, &langs, text).map_err(|e| Reply::error(400, &format!("<translation>: {e}")))?;
    if units.is_empty() {
        return Err(Reply::error(400, "<translation>: nothing translated (each unit as the source has it)"));
    }
    Ok(Some(Wanted { post, into, from, units }))
}

/// An answer's translation made a proposal (accepted at once if its
/// poster decides it).
pub async fn make(answer: ObjectId, user: &crate::roles::User, w: Wanted) {
    let Some(c) = proposals() else { return };
    let units: Vec<Document> = w.units.iter().map(|u| doc! { "lang": &u.lang, "src": &u.src, "text": &u.text }).collect();
    let d = doc! { "post": w.post, "from": answer, "by": &user.id, "what": "translation", "op": "add", "value": &w.into, "source": &w.from, "units": units, "state": "open" };
    if let Ok(r) = c.insert_one(d).await
        && let Some(id) = r.inserted_id.as_object_id()
    {
        crate::proposals::decide_if_theirs(id, user).await;
    }
}

/// The text a translation from `from` is made of: the post in that
/// language (its translations into it, else the original), its own
/// elements but the title taken out.
pub fn source_text(src: &str, base: &str, table: &Table, from: &str) -> String {
    let (mut text, _) = compose(src, base, table, &[from.to_string(), base.to_string()]);
    for e in crate::meta::spans(&text).iter().rev().filter(|e| e.name != "title") {
        text = crate::meta::without(&text, e);
    }
    text
}

/// GET /api/posts/<id>/source?from=<lang>: what a translation from that
/// language is made of (`{text, lang}`: the post's language); the
/// original without `from`.
pub async fn source(req: &Req, id: &str) -> Reply {
    let Ok(id) = ObjectId::parse_str(id) else { return Reply::error(404, "no such post") };
    let Some(db) = crate::db() else { return Reply::error(503, "no database") };
    let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": id }).await else { return Reply::error(404, "no such post") };
    let Ok(base) = p.get_str("lang") else { return Reply::error(400, "the post says no language (<lang>)") };
    let from = req.query("from").and_then(|f| code(&f)).unwrap_or_else(|| base.to_string());
    let text = source_text(p.get_str("text").unwrap_or(""), base, &table(id).await, &from);
    Reply::json(200, serde_json::json!({ "text": text, "lang": base }).to_string())
}

#[cfg(test)]
#[path = "translations.test.rs"]
mod tests;
