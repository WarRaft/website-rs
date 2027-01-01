//! What an attachment (a weapon, a shield) is shown on: a model of the
//! site, by a link, with the point it's attached at and the animation
//! shown: `/post/<id>?look=<n>&at=hand+left&seq=<n>`; a wardrobe's with
//! what's worn at first, `&wear=0,3,7` (`none`: nothing). Its author says it
//! in the post's text (`<carrier>`), who looks may give another (the
//! page's `?on=`, `at`, `seq`: model-card.mjs; the page's address so made
//! can be the author's `<carrier>`). No model in it: the villager of
//! [`VILLAGER`], with every kind of attack.

use mongodb::bson::{Document, oid::ObjectId};
use serde_json::{Value, json};

use crate::http::{Reply, Req};

/// "Villager" by .KC (Hive Workshop, threads/villager.64141): 40
/// animations of a man with empty hands. Its key in the store.
const VILLAGER: &str = "cfbc01891d1ce6b5a1242563a8f231138c3ed82422b7b3d15e947ab1e325ac9f";

/// A link read.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    /// None: the villager.
    pub model: Option<Which>,
    /// The attachment point's name, as `hand left`.
    pub at: Option<String>,
    /// The animation's number, from 0 in the model's order.
    pub seq: Option<usize>,
    /// A wardrobe's (elements.rs `at`, `slot`): what's worn, its looks'
    /// numbers (`<post>.<n>`: another post's). Empty: nothing; none: unsaid.
    pub wear: Option<Vec<String>>,
}

#[derive(Debug, PartialEq)]
pub enum Which {
    /// A post's model (its elements' number; none: its first).
    Post(ObjectId, Option<usize>),
    /// A model of the store or the game by its key.
    Key(String),
}

/// The most things worn at once.
const WEAR_MAX: usize = 40;

/// A look's number, another post's: `<post>.<n>`.
fn is_look(w: &str) -> bool {
    let (post, n) = w.split_once('.').map_or((None, w), |(p, n)| (Some(p), n));
    n.parse::<u16>().is_ok() && post.is_none_or(|p| ObjectId::parse_str(p).is_ok())
}

/// What's written read: an address on the site, its end (`<post>.<n>`, a
/// key), a path in the game; the point and the animation in its query.
pub fn read(s: &str) -> Option<Asked> {
    let s = s.trim().split('#').next()?;
    let (path, query) = s.split_once('?').unwrap_or((s, ""));
    let (mut out, mut look, mut on) = (Asked::default(), None, None);
    for (k, v) in form_urlencoded::parse(query.as_bytes()) {
        match &*k {
            "on" => on = Some(v.into_owned()),
            "look" => look = Some(v.into_owned()),
            "at" => out.at = Some(v.trim().to_lowercase()).filter(|v| !v.is_empty() && v.len() <= 80),
            "seq" => out.seq = v.parse().ok(),
            "wear" => out.wear = Some(v.split(',').map(str::trim).filter(|w| is_look(w)).take(WEAR_MAX).map(String::from).collect()),
            _ => {}
        }
    }
    // An attachment's page with what was picked there: that, not the page's own.
    if let Some(on) = on {
        out.model = read(&on)?.model;
        return Some(out);
    }
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return Some(out);
    }
    if let Some(k) = crate::game_files::key_at(path) {
        out.model = Some(Which::Key(k.into()));
        return Some(out);
    }
    let last = path.rsplit('/').next()?;
    if crate::files::is_sha(&last.to_ascii_lowercase()) {
        out.model = Some(Which::Key(last.to_ascii_lowercase()));
        return Some(out);
    }
    // (`?look=<post>.<n>`: another post's look, shown in that one.)
    let (id, n) = match look.as_deref().map(|l| l.split_once('.')) {
        Some(Some((id, n))) => (id, Some(n)),
        Some(None) => (last, look.as_deref()),
        None => last.split_once('.').map_or((last, None), |(id, n)| (id, Some(n))),
    };
    let n = match n {
        Some(n) => Some(n.parse().ok()?),
        None => None,
    };
    out.model = Some(Which::Post(ObjectId::parse_str(id).ok()?, n));
    Some(out)
}

/// What's asked for found: `{key, worn, of, link, name, at, seq}`: the
/// model and what it's dressed in (view.rs `worn`), how the page's address
/// says it, its page; or why not.
pub async fn find(s: &str) -> Result<Value, String> {
    let a = read(s).ok_or("a model of the site by its link, or a path in the game")?;
    let mut model = a.model.unwrap_or(Which::Key(VILLAGER.into()));
    // A model that's in a post: dressed as it's there.
    if let Which::Key(key) = &model
        && let Some((id, ..)) = crate::assets::posts_of(std::slice::from_ref(key)).await.remove(key)
        && let Ok(id) = ObjectId::parse_str(id)
        && let Ok(Some(p)) = crate::moved::post(id).await
        && let Some(n) = crate::elements::of_post(&p).iter().position(|e| e.model.as_ref() == Some(key))
    {
        model = Which::Post(id, Some(n));
    }
    let mut v = match model {
        Which::Post(id, n) => {
            let Ok(Some(p)) = crate::moved::post(id).await else { return Err("no such post".into()) };
            let id = p.get_object_id("_id").map_err(|_| "no such post")?.to_hex();
            let list = crate::elements::of_post(&p);
            let n = n.or_else(|| list.iter().position(|e| e.model.is_some())).unwrap_or(0);
            let e = list.get(n).filter(|e| e.model.is_some()).ok_or("no model in that post")?;
            let first = list.iter().position(|e| e.model.is_some()) == Some(n);
            json!({
                "key": e.model, "worn": format!("post={id}&n={n}"), "name": e.name.as_deref().or(p.get_str("title").ok()),
                "of": if first { id.clone() } else { format!("{id}.{n}") }, "link": if first { format!("/post/{id}") } else { format!("/post/{id}?look={n}") },
            })
        }
        Which::Key(key) => {
            if !crate::assets::record(&key).await.is_some_and(|r: Document| r.get_str("kind") == Ok("model")) {
                return Err("no such model on the site".into());
            }
            json!({ "key": key, "worn": "", "of": key, "name": null, "link": format!("/model/{key}") })
        }
    };
    (v["at"], v["seq"], v["wear"]) = (json!(a.at), json!(a.seq), json!(a.wear));
    Ok(v)
}

/// `<carrier>` as written checked: how the post keeps it. The post itself
/// named (its page's address, only the point or the animation picked): the
/// villager. What the post `was` had passes though it's gone since.
pub async fn said(s: &str, was: Option<&Document>) -> Result<String, String> {
    let mut a = read(s).ok_or_else(|| format!("<carrier>{s}: a model of the site by its link, or a path in the game"))?;
    let own = was.and_then(|w| w.get_object_id("_id").ok());
    if matches!(&a.model, Some(Which::Post(id, _)) if Some(*id) == own) {
        a.model = None;
    }
    let kept = a.text();
    if a.model.is_some() && was.and_then(|w| w.get_str("carrier").ok()) != Some(&kept) {
        find(&kept).await.map_err(|e| format!("<carrier>{s}: {e}"))?;
    }
    Ok(kept)
}

impl Asked {
    /// As [`read`] reads it, short.
    fn text(&self) -> String {
        let mut q = form_urlencoded::Serializer::new(String::new());
        self.at.iter().for_each(|a| _ = q.append_pair("at", a));
        self.seq.iter().for_each(|n| _ = q.append_pair("seq", &n.to_string()));
        self.wear.iter().for_each(|w| _ = q.append_pair("wear", &if w.is_empty() { "none".into() } else { w.join(",") }));
        let (q, model) = (q.finish(), match &self.model {
            None => String::new(),
            Some(Which::Post(id, None)) => id.to_hex(),
            Some(Which::Post(id, Some(n))) => format!("{}.{n}", id.to_hex()),
            Some(Which::Key(k)) => k.clone(),
        });
        if q.is_empty() { model } else { format!("{model}?{q}") }
    }
}

/// GET /api/carrier?of=<link> ([`find`]).
pub async fn serve(req: &Req) -> Reply {
    match find(&req.query("of").unwrap_or_default()).await {
        Ok(v) => Reply::json(200, v.to_string()),
        Err(e) => Reply::error(404, &e),
    }
}

/// Which of a model's attachment points (`names`) `asked` is: all its
/// words in it, as the game finds one, the one with the fewest others.
pub fn point(names: &[String], asked: &str) -> Option<usize> {
    let words = |s: &str| -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "ref").map(String::from).collect() };
    let want = words(asked);
    let fits = |n: &String| {
        let has = words(n);
        (!want.is_empty() && want.iter().all(|w| has.contains(w))).then(|| has.len())
    };
    names.iter().enumerate().filter_map(|(i, n)| Some((fits(n)?, i))).min().map(|(_, i)| i)
}

#[cfg(test)]
#[path = "carrier.test.rs"]
mod tests;
