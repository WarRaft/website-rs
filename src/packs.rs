//! Files taken apart into `<bundle>`s (README "Asset store", "Bundles"):
//! the one place for it, the site's form, the extension and the assistants
//! ask here. What's made is offered as text; the person puts it in a post.
//!
//! `POST /api/bundles/pack {files, fill, icons}`: files uploaded as assets
//! (the asker's, or a post's), by their names, the only time names say
//! anything: a model asks for `skin.blp`, the file called so is it
//! (whatever its folder or extension, as the game looks); one it was
//! uploaded with (`X-Asset-Files`) before one only called so.
//!
//! (`paths`: where each file lay, by its id: of several called alike, the
//! one in the model's folder, else the nearest.)
//!
//! - an element a model, with its portrait (`X_Portrait.mdx` of `X.mdx`)
//!   and its icon (`BTN…`: the only one of an only element, else the one
//!   named after it; or as `icons` says: a model's key → a texture's). A
//!   model another one's emitter throws is that one's, no element;
//! - what a model asks for and nobody sent is said missing, with the
//!   asker's own textures uploaded under that name before (`maybe`);
//!   `fill` (the name → a texture's key) is the person's choice;
//! - the files nothing names are said too (`unused`).
//!
//! `GET /api/assets/<model>/bundle?skin=<from>~<to>,…` (and what it's
//! dressed in, as its `view`): the text of a post with that look.

use std::collections::{BTreeMap, HashMap, HashSet};

use mongodb::bson::{Bson, Document, doc};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::assets::Slot;
use crate::bundles::Bundle;
use crate::http::{Reply, Req};

/// The most files taken apart at once.
const FILES_MAX: usize = 300;
/// Emitters' models inside emitters' models, at most.
const DEEP: usize = 4;

#[derive(Deserialize)]
struct Asked {
    files: Vec<String>,
    #[serde(default)]
    paths: HashMap<String, String>,
    #[serde(default)]
    fill: HashMap<String, String>,
    #[serde(default)]
    icons: HashMap<String, String>,
}

/// A file of the pack.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// The folder it lay in, if it's said (`Pack/Red`).
    pub folder: String,
    pub key: String,
    /// A model's places as it was uploaded; none: a texture.
    pub slots: Option<Vec<Slot>>,
}

/// A path's file, without folder and extension, lowercase.
fn stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(s, _)| s).to_lowercase()
}

/// Of `from`, the one `is` says that lies nearest to `m` (the most of its
/// folders shared, then the fewest of its own), the first of equals.
fn nearest<'a>(m: &Item, from: &[&'a Item], is: impl Fn(&Item) -> bool) -> Option<&'a Item> {
    let parts = |f: &str| f.to_lowercase().split(['/', '\\']).filter(|p| !p.is_empty()).map(String::from).collect::<Vec<_>>();
    let at = parts(&m.folder);
    from.iter().filter(|i| is(i)).copied().min_by_key(|i| {
        let its = parts(&i.folder);
        let shared = at.iter().zip(&its).take_while(|(a, b)| a == b).count();
        (at.len() - shared, its.len() - shared)
    })
}

/// `x` of `x_portrait`.
fn portrait_of(stem: &str) -> Option<&str> {
    stem.strip_suffix("_portrait")
}

#[derive(Debug, Default)]
pub struct Apart {
    /// Each element: its model's file's name without its extension, what
    /// it is.
    pub elements: Vec<(String, Bundle)>,
    /// Ids of the files nothing names.
    pub unused: Vec<String>,
}

/// The pack's elements (their names left out when there's one: the
/// post's title is its).
pub fn apart(items: &[Item], fill: &HashMap<String, String>, icons: &HashMap<String, String>) -> Apart {
    let fill: HashMap<String, &String> = fill.iter().map(|(n, k)| (n.to_lowercase(), k)).collect();
    let textures: Vec<&Item> = items.iter().filter(|i| i.slots.is_none()).collect();
    let models: Vec<&Item> = items.iter().filter(|i| i.slots.is_some()).collect();
    let mut taken: HashSet<&str> = HashSet::new();
    // A model's places with the pack's files in them, its emitters' models' after each.
    fn dress<'a>(m: &'a Item, part: &str, deep: usize, textures: &[&'a Item], models: &[&'a Item], fill: &HashMap<String, &String>, taken: &mut HashSet<&'a str>) -> Vec<Slot> {
        let mut out = Vec::new();
        for s in m.slots.iter().flatten() {
            let emitter = s.slot.starts_with('e');
            let from = if emitter { models } else { textures };
            // The very file it was uploaded with, else by the name (two may
            // be called alike, in different folders).
            let exact = from.iter().find(|i| s.key.as_ref() == Some(&i.key));
            let here = exact.copied().or_else(|| nearest(m, from, |i| stem(&i.name) == stem(&s.name) && i.key != m.key));
            let key = match here {
                Some(i) => {
                    taken.insert(&i.id);
                    Some(i.key.clone())
                }
                None => s.key.clone().or_else(|| fill.get(&s.name.to_lowercase()).map(|k| k.to_string())),
            };
            let slot = format!("{part}{}", s.slot);
            out.push(Slot { slot: slot.clone(), name: s.name.clone(), key });
            if let Some(i) = here.filter(|_| emitter && deep > 0) {
                out.extend(dress(i, &format!("{slot}."), deep - 1, textures, models, fill, taken));
            }
        }
        out
    }
    // The models thrown by others' emitters aren't elements.
    let thrown: HashSet<String> = models.iter().flat_map(|m| m.slots.iter().flatten().filter(|s| s.slot.starts_with('e')).map(|s| stem(&s.name))).collect();
    let stems: HashSet<String> = models.iter().map(|m| stem(&m.name)).collect();
    let mut out = Apart::default();
    let mut seen = HashSet::new();
    for m in &models {
        let at = stem(&m.name);
        if thrown.contains(&at) || portrait_of(&at).is_some_and(|of| stems.contains(of)) || !seen.insert(&m.key) {
            continue;
        }
        taken.insert(&m.id);
        let mut b = Bundle { model: Some(m.key.clone()), slots: dress(m, "", DEEP, &textures, &models, &fill, &mut taken), ..Default::default() };
        if let Some(p) = nearest(m, &models, |p| portrait_of(&stem(&p.name)) == Some(&at)) {
            taken.insert(&p.id);
            b.portrait = Some(p.key.clone());
            b.slots.extend(dress(p, "portrait.", DEEP, &textures, &models, &fill, &mut taken));
        }
        out.elements.push((m.name.rsplit_once('.').map_or(m.name.as_str(), |(s, _)| s).to_string(), b));
    }
    // The icons: what's asked, else the buttons nothing names.
    let buttons: Vec<&Item> = textures.iter().filter(|t| !taken.contains(t.id.as_str()) && stem(&t.name).starts_with("btn")).copied().collect();
    let one = out.elements.len() == 1;
    for (name, b) in &mut out.elements {
        let name = name.to_lowercase().replace(['_', ' '], "");
        let named = |t: &&&Item| stem(&t.name)["btn".len()..].replace(['_', ' '], "") == name;
        let chosen = b.model.as_ref().and_then(|m| icons.get(m));
        let icon = match chosen {
            Some(k) => textures.iter().find(|t| t.key == *k),
            None if one && buttons.len() == 1 => buttons.first(),
            None => buttons.iter().find(named),
        };
        if let Some(t) = icon {
            taken.insert(&t.id);
            b.icon = Some(t.key.clone());
        }
    }
    if !one {
        for (name, b) in &mut out.elements {
            b.name = Some(name.clone());
        }
    }
    out.unused = items.iter().filter(|i| !taken.contains(i.id.as_str())).map(|i| i.id.clone()).collect();
    out
}

/// The asker's textures uploaded under these names before (stems), newest
/// first, each key once: stem → `{key, name, picture}`.
async fn maybe(user: &str, names: &HashSet<String>) -> HashMap<String, Vec<Value>> {
    use futures_util::TryStreamExt;
    let mut out: HashMap<String, Vec<Value>> = HashMap::new();
    let Some(db) = crate::db() else { return out };
    if names.is_empty() {
        return out;
    }
    let mine = doc! { "owner": user, "as": "asset", "slots": { "$exists": false }, "gone": { "$ne": true }, "uploading": { "$ne": true } };
    let Ok(cur) = db.collection::<Document>("file").find(mine).projection(doc! { "name": 1, "sha256": 1 }).sort(doc! { "created": -1 }).await else { return out };
    for f in cur.try_collect::<Vec<Document>>().await.unwrap_or_default() {
        let (name, key) = (f.get_str("name").unwrap_or(""), f.get_str("sha256").unwrap_or(""));
        let at = stem(name);
        if !names.contains(&at) {
            continue;
        }
        let list = out.entry(at).or_default();
        if list.len() < 8 && !list.iter().any(|v| v["key"] == key) {
            list.push(json!({ "key": key, "name": name, "picture": crate::assets::texture_url(key).await }));
        }
    }
    out
}

/// POST /api/bundles/pack.
pub async fn pack(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Ok(asked) = serde_json::from_slice::<Asked>(&req.body) else { return Reply::error(400, "{files: [ids], fill: {name: key}, icons: {model's key: texture's key}}") };
    if asked.files.len() > FILES_MAX {
        return Reply::error(400, &format!("{FILES_MAX} files at most"));
    }
    let found = crate::files::by_ids(&asked.files).await;
    // In the order asked, the assets only (a post has other files too).
    let items: Vec<Item> = asked
        .files
        .iter()
        .filter_map(|id| found.iter().find(|f| f.get_str("_id") == Ok(id)))
        .filter(|f| f.get_str("as") == Ok("asset") && !f.contains_key("gone"))
        .filter_map(|f| {
            let slots = f.contains_key("slots").then(|| crate::assets::slots_of(f));
            let id = f.get_str("_id").ok()?;
            let folder = asked.paths.get(id).and_then(|p| p.rsplit_once(['/', '\\'])).map_or(String::new(), |(f, _)| f.into());
            Some(Item { id: id.into(), folder, name: f.get_str("original").or(f.get_str("name")).ok()?.into(), key: f.get_str("sha256").ok()?.into(), slots })
        })
        .collect();
    let a = apart(&items, &asked.fill, &asked.icons);
    // What's missing, a name once, with the elements that ask for it.
    let mut missing: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
    for (n, (_, b)) in a.elements.iter().enumerate() {
        for s in b.slots.iter().filter(|s| s.key.is_none()) {
            let (_, of) = missing.entry(s.name.to_lowercase()).or_insert_with(|| (s.name.clone(), Vec::new()));
            if !of.contains(&n) {
                of.push(n);
            }
        }
    }
    let mut can = maybe(&user, &missing.values().map(|(n, _)| stem(n)).collect()).await;
    let missing: Vec<Value> = missing.into_values().map(|(name, of)| json!({ "maybe": can.remove(&stem(&name)).unwrap_or_default(), "name": name, "elements": of })).collect();
    let mut elements = Vec::new();
    for (name, b) in &a.elements {
        let icon = match &b.icon {
            Some(k) => crate::assets::texture_url(k).await,
            None => None,
        };
        // Its textures, each once.
        let mut textures: Vec<Value> = Vec::new();
        for s in &b.slots {
            let Some(k) = s.key.as_ref().filter(|k| !textures.iter().any(|t| t["key"] == ***k)) else { continue };
            if s.slot.rsplit('.').next().is_some_and(|p| p.starts_with('e')) {
                continue;
            }
            textures.push(json!({ "key": k, "name": s.name, "picture": crate::assets::texture_url(k).await, "game": crate::game_files::path(k).is_some() }));
        }
        elements.push(json!({ "name": name, "model": b.model, "portrait": b.portrait, "icon": b.icon, "icon_picture": icon, "textures": textures, "text": b.text() }));
    }
    let mut unused = Vec::new();
    for i in items.iter().filter(|i| a.unused.contains(&i.id)) {
        let picture = if i.slots.is_none() { crate::assets::texture_url(&i.key).await } else { None };
        unused.push(json!({ "id": i.id, "key": i.key, "name": i.name, "picture": picture, "model": i.slots.is_some() }));
    }
    Reply::json(200, json!({ "elements": elements, "missing": missing, "unused": unused }).to_string())
}

/// `<from>~<to>,…`: textures instead of textures, by their keys.
pub fn skin_of(text: &str) -> Vec<(String, String)> {
    let key = |k: &str| Some(k.to_ascii_lowercase()).filter(|k| crate::files::is_sha(k));
    text.split(',').filter_map(|p| p.split_once('~')).filter_map(|(a, b)| Some((key(a)?, key(b)?))).take(256).collect()
}

/// GET /api/assets/<model>/bundle: `{text}`, what a post of this look says.
/// Dressed as usual: the model and the textures replaced. Dressed as a
/// post's `<bundle>` or an upload that isn't the usual: every place said.
pub async fn look(req: &Req, key: &str) -> Reply {
    if crate::assets::kind(key).await.as_deref() != Some("model") {
        return Reply::error(404, "no such model");
    }
    let skin = skin_of(&req.query("skin").unwrap_or_default());
    let mut b = match crate::view::bundle_asked(req).await {
        Some(b) if b.model.as_deref() == Some(key) => b,
        _ => Bundle { model: Some(key.into()), slots: crate::view::worn(req, key).await.unwrap_or_default(), ..Default::default() },
    };
    (b.name, b.icon) = (None, None);
    b.look(&skin, &crate::bundles::usual(key).await);
    Reply::json(200, json!({ "text": b.text() }).to_string())
}

/// The looks other posts give these models (a `<bundle>` of one of them
/// in a post that isn't `but`), newest first: each `{post, n, name,
/// author, picture, swaps}`: `swaps` the textures replaced, if that's all
/// it says (else it dresses the model whole: shown as that bundle).
pub async fn looks(models: &[String], but: &Bson) -> Vec<Value> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    if models.is_empty() {
        return Vec::new();
    }
    let others = doc! { "bundle_keys": { "$in": models }, "bundles.model": { "$in": models }, "_id": { "$ne": but }, "deleted": { "$exists": false } };
    let Ok(cur) = db.collection::<Document>("post").find(others).sort(doc! { "_id": -1 }).projection(doc! { "title": 1, "author": 1, "bundles": 1 }).limit(100).await else { return Vec::new() };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let ids: Vec<&str> = posts.iter().filter_map(|p| p.get_str("author").ok()).collect();
    let users: Vec<Document> = match db.collection::<Document>("user").find(doc! { "_id": { "$in": ids } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let mut out = Vec::new();
    for p in &posts {
        let author = users.iter().find(|u| u.get_str("_id").ok() == p.get_str("author").ok()).map(|u| crate::auth::user_json(u.get_str("_id").unwrap_or(""), u)["name"].clone());
        for (n, b) in crate::bundles::of_post(p).iter().enumerate().filter(|(_, b)| b.model.as_ref().is_some_and(|m| models.contains(m))) {
            let picture = match b.swaps.first().map(|(_, to)| to).or(b.icon.as_ref()).or(b.slots.iter().find_map(|s| s.key.as_ref().filter(|_| !s.slot.contains('e')))) {
                Some(k) => crate::assets::texture_url(k).await,
                None => None,
            };
            let swaps = (b.slots.is_empty() && !b.swaps.is_empty()).then_some(&b.swaps);
            out.push(json!({ "post": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "n": n, "model": b.model, "portrait": b.portrait, "name": b.name.as_deref().or(p.get_str("title").ok()), "author": author, "picture": picture, "swaps": swaps }));
        }
    }
    out
}

#[cfg(test)]
#[path = "packs.test.rs"]
mod tests;
