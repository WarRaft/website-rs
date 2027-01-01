//! An element of the store for a map (README "Asset store",
//! "`assets.bni`"): `GET /api/posts/<id>/assets?look=&skin=`, what the
//! post shows (its address's `look` and `skin`, as its card has them) as
//! sections of a map's `assets.bni` (wc3-build `assets`: its form):
//! `{text, name}`, and the model as it's worn, for its viewer in VS Code:
//! `model` `{key, gamepath, worn: [{slot, key, gamepath}]}` (`gamepath`: the
//! game's, else null). `at`: the point it's worn at, if it says one (an
//! attachment's; else null). Nothing that a post edited later would change.
//!
//! - A model of the store's says every texture; one of the game's
//!   (`ingame=`) only those that aren't as the game has them.
//! - Its icon, if it's the store's: a `[texture]` of the same name; a
//!   set's files in place of the game's; a texture alone.

use mongodb::bson::Document;
use mongodb::bson::oid::ObjectId;
use serde_json::json;
use wc3_build::assets::Asset;

use crate::assets::Slot;
use crate::elements::Element;
use crate::http::{Reply, Req};

pub async fn of_post(req: &Req, id: &str) -> Reply {
    let q = |k: &str| req.query(k).filter(|v| !v.trim().is_empty());
    // Another post's look worn: `<post>.<n>`.
    let look = q("look").unwrap_or_default();
    let (from, n) = match look.split_once('.') {
        Some((post, n)) => (post, n.parse().ok()),
        None => (id, look.parse().ok()),
    };
    let Ok(Some(p)) = (match ObjectId::parse_str(from) {
        Ok(o) => crate::moved::post(o).await,
        Err(_) => Ok(None),
    }) else {
        return Reply::error(404, "no such post");
    };
    let list = crate::elements::of_post(&p);
    let b = match n {
        Some(n) => list.get::<usize>(n).cloned(),
        None => list.iter().find(|b| b.model.is_some()).or(list.first()).cloned(),
    };
    let Some(b) = (match b {
        Some(b) => Some(b),
        None => of_files(&p).await,
    }) else {
        return Reply::error(404, "no model and no texture of the store in this post");
    };
    let skin = crate::packs::skin_of(&q("skin").unwrap_or_default());
    // (A wardrobe's thing is called by its own name: "Steel helm T1" says it all.)
    let title = if b.at.is_some() && b.name.is_some() { "" } else { p.get_str("title").unwrap_or("") };
    let name = named(b.name.as_deref(), title).unwrap_or_else(|| b.keys().first().map_or("Asset".into(), |k| k[..8].into()));
    let mut out: Vec<Asset> = Vec::new();
    let mut whole = json!(null);
    if let Some((key, slots)) = crate::elements::dressed(&b, false).await {
        // Its access closed: the map couldn't have its file.
        if crate::closed::is(&key).await {
            return crate::closed::reply();
        }
        whole = json!({ "key": key, "gamepath": crate::game_files::path(&key), "worn": worn(&slots, &skin) });
        let mut a = model(&key, &slots, &skin, &name, &mut out).await;
        if let Some((key, slots)) = crate::elements::dressed(&b, true).await {
            let of = model(&key, &slots, &skin, &name, &mut out).await;
            // The game's own portrait of the game's model: not said.
            let own = a.ingame.as_deref().map(wc3_build::assets::portrait_of);
            a.portrait = of.hash.or(of.ingame).filter(|p| own.as_ref().is_none_or(|o| !o.eq_ignore_ascii_case(p)));
            a.portrait_textures = of.textures;
        }
        a.name = Some(name.clone());
        out.insert(0, a);
        if let Some(k) = b.icon.as_ref().filter(|k| crate::game_files::path(k).is_none()) {
            out.push(texture(k, &name));
        }
    } else if !b.paths.is_empty() {
        for (p, k) in &b.paths {
            out.push(match p.to_ascii_lowercase().ends_with(".mdx") {
                // (A whole model in place of the game's isn't one of the
                // game's read with other textures: beside it.)
                true => Asset { name: Some(p.rsplit('\\').next().unwrap_or(p).into()), ..model(k, &crate::elements::usual(k).await, &skin, &name, &mut Vec::new()).await },
                false => Asset { ingame: Some(p.clone()), hash: Some(k.clone()), ..Default::default() },
            });
        }
    } else if let Some(k) = &b.icon {
        out.push(texture(k, &name));
    }
    let text = out.iter().map(Asset::text).collect::<Vec<_>>().join("\n");
    Reply::json(200, json!({ "text": text, "name": name, "model": whole, "at": b.at }).to_string())
}

/// The textures of `slots`, those picked in `skin` in their place.
fn worn(slots: &[Slot], skin: &[(String, String)]) -> Vec<serde_json::Value> {
    let said = |s: &Slot| {
        let k = s.key.as_ref()?;
        let k = skin.iter().find(|(from, _)| from == k).map_or(k, |(_, to)| to);
        Some(json!({ "slot": s.slot, "key": k, "gamepath": crate::game_files::path(k) }))
    };
    slots.iter().filter_map(said).collect()
}

/// A post with no element: its model as it was uploaded, else its
/// texture (as an element's `icon`: a texture alone).
async fn of_files(p: &Document) -> Option<Element> {
    let ids: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
    let files = crate::files::by_ids(&ids).await;
    let assets: Vec<&Document> = ids.iter().filter_map(|id| files.iter().find(|f| f.get_str("_id") == Ok(id))).filter(|f| f.get_str("as") == Ok("asset")).collect();
    let key = |f: &&Document| f.get_str("sha256").ok().map(String::from);
    match assets.iter().find(|f| f.contains_key("slots")) {
        Some(f) => Some(Element { model: key(f), slots: crate::assets::slots_of(f), ..Default::default() }),
        None => Some(Element { icon: Some(assets.first().and_then(key)?), ..Default::default() }),
    }
}

fn texture(key: &str, name: &str) -> Asset {
    Asset { name: Some(name.into()), hash: Some(key.into()), ..Default::default() }
}

/// The model `key` in what `slots` fill. Its emitters' models that are
/// the store's: each a section of its own in `more`, worn as it's said
/// (`e0.1`) or as usual, named by its reference.
async fn model(key: &str, slots: &[Slot], skin: &[(String, String)], name: &str, more: &mut Vec<Asset>) -> Asset {
    let game = crate::game_files::path(key);
    // What the game's model has itself isn't said.
    let has = if game.is_some() { crate::elements::uploaded(key).await } else { Vec::new() };
    let worn = |slots: &[Slot], has: &[Slot], emitters: bool| {
        let mut out: Vec<String> = Vec::new();
        for s in slots {
            let place = if emitters { s.slot.strip_prefix('e') } else { Some(s.slot.as_str()) };
            let (Some(n), Some(k)) = (place.and_then(|p| p.parse::<usize>().ok()), &s.key) else { continue };
            let k = skin.iter().find(|(from, _)| from == k).map_or(k, |(_, to)| to);
            if has.iter().any(|h| h.slot == s.slot && h.key.as_ref() == Some(k)) {
                continue;
            }
            if out.len() <= n {
                out.resize(n + 1, String::new());
            }
            out[n] = k.clone();
        }
        out
    };
    let mut a = Asset { model: true, ingame: game.map(String::from), hash: game.is_none().then(|| key.to_string()), textures: worn(slots, &has, false), emitters: worn(slots, &has, true), ..Default::default() };
    for (i, k) in a.emitters.iter_mut().enumerate().filter(|(_, k)| crate::game_files::path(k).is_none() && !k.is_empty()) {
        let inner = format!("e{i}.");
        let mut own: Vec<Slot> = slots.iter().filter_map(|s| Some(Slot { slot: s.slot.strip_prefix(&inner)?.into(), ..s.clone() })).collect();
        if own.is_empty() {
            own = crate::elements::usual(k).await;
        }
        let of = Asset { model: true, name: Some(format!("{name}: e{i}")), hash: Some(k.clone()), textures: worn(&own, &[], false), ..Default::default() };
        *k = of.reference();
        more.push(of);
    }
    a
}

/// What it's called in the map's list: the element's name after the
/// post's title, on one line.
fn named(look: Option<&str>, title: &str) -> Option<String> {
    let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (look, title) = (one(look.unwrap_or("")), one(title));
    Some(match (title.is_empty(), look.is_empty() || look == title) {
        (false, false) => format!("{title}: {look}"),
        (false, true) => title,
        _ => look,
    })
    .filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sections() {
        assert_eq!(named(Some("Blue"), " Jaina\n2").as_deref(), Some("Jaina 2: Blue"));
        assert_eq!((named(Some("A"), "A").as_deref(), named(None, "")), (Some("A"), None));
        let k = |c: &str| c.repeat(64);
        let slot = |s: &str, k: Option<String>| Slot { slot: s.into(), name: "x.blp".into(), key: k };
        let mut more = Vec::new();
        let slots = [slot("0", Some(k("a"))), slot("1", None), slot("2", Some(k("b"))), slot("e0", Some(k("c"))), slot("e0.0", Some(k("d")))];
        let a = model(&k("f"), &slots, &[(k("b"), k("e"))], "N", &mut more).await;
        assert_eq!(a.textures, [k("a"), String::new(), k("e")]);
        // (For the viewer: what's missing isn't said, each by its place.)
        let of: Vec<_> = worn(&slots, &[(k("b"), k("e"))]).iter().map(|w| format!("{} {}", w["slot"].as_str().unwrap(), &w["key"].as_str().unwrap()[..1])).collect();
        assert_eq!(of, ["0 a", "2 e", "e0 c", "e0.0 d"]);
        assert_eq!(a.emitters, [more[0].reference()]);
        assert_eq!(more[0].text(), format!("[model]\nname=N: e0\nhash={}\ntextures={}\n", k("c"), k("d")));
        let text = a.text() + &more[0].text();
        assert_eq!(wc3_build::assets::parse(&text).1, vec![]);
    }
}
