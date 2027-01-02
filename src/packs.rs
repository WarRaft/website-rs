//! Files taken apart into elements (README "Asset store", "Elements"):
//! the one place for it: every write of a post (elements.rs `fields`), the
//! site's form, the extension and the assistants before one.
//!
//! - an element a model, with its portrait (`X_Portrait.mdx` of `X.mdx`)
//!   and its icon (`BTN…`: the only one of an only element, else the one
//!   named after it). A model another one's emitter throws is that one's,
//!   no element;
//! - a model asks for `skin.blp`, the file called so is it (whatever its
//!   folder or extension, as the game looks); one it was uploaded with
//!   before one only called so;
//! - what names don't tell the post's `settings.bni` says (elements.rs
//!   [`Section`]).
//!
//! `POST /api/elements {files, paths, fill, icons, settings}`: the asker's
//! files, before they're a post's:
//!
//! - `paths`: where each lay, by its id: of several called alike, the one
//!   in the model's folder, else the nearest;
//! - what a model asks for and nobody sent is said missing, with the
//!   asker's own textures uploaded under that name before (`maybe`);
//!   `fill` (the name → a texture's key) is the person's choice. What a
//!   model of the asker's is found to wear so is kept on its file
//!   (`slots`): the post, and whoever takes it, have it from there;
//! - `icons` (a model's key → a texture's) go in `settings`: the text to
//!   put in the post as `settings.bni` (given: as it's being written; none:
//!   the one among the files; none said back: nothing to say);
//! - the files nothing names are said too (`unused`).
//!
//! `GET /api/assets/<model>/look?skin=<from>~<to>,…` (and what it's
//! dressed in, as its `view`): the `settings.bni` of a post of that look.

use std::collections::{BTreeMap, HashMap, HashSet};

use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::assets::Slot;
use crate::elements::{Element, Section};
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
    #[serde(default)]
    settings: Option<String>,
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

/// The files `ids` (`found`: their records) that are assets, in this order.
pub fn items(ids: &[String], found: &[Document], paths: &HashMap<String, String>) -> Vec<Item> {
    ids.iter()
        .filter_map(|id| found.iter().find(|f| f.get_str("_id") == Ok(id)))
        .filter(|f| f.get_str("as") == Ok("asset") && !f.contains_key("gone"))
        .filter_map(|f| {
            let slots = f.contains_key("slots").then(|| crate::assets::slots_of(f));
            let id = f.get_str("_id").ok()?;
            let folder = paths.get(id).and_then(|p| p.rsplit_once(['/', '\\'])).map_or(String::new(), |(f, _)| f.into());
            Some(Item { id: id.into(), folder, name: f.get_str("original").or(f.get_str("name")).ok()?.into(), key: f.get_str("sha256").ok()?.into(), slots })
        })
        .collect()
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

/// A file named in `settings.bni`: one of the pack by its name, else the
/// game's by its path, else an asset's key.
fn which<'a>(items: &'a [Item], said: &str, model: bool) -> Result<(String, Option<&'a Item>), String> {
    let of: Vec<&Item> = items.iter().filter(|i| i.slots.is_some() == model).collect();
    let mut found: Vec<&Item> = of.iter().filter(|i| i.name.eq_ignore_ascii_case(said)).copied().collect();
    if found.is_empty() && !said.contains(['\\', '/']) && said.contains('.') {
        // (An .mdl kept as its .mdx.)
        found = of.iter().filter(|i| stem(&i.name) == stem(said)).copied().collect();
    }
    if let Some(i) = found.first() {
        if found.iter().any(|o| o.key != i.key) {
            return Err(format!("{}: {said}: two files are called so", crate::elements::SAID));
        }
        return Ok((i.key.clone(), Some(i)));
    }
    let key = said.to_ascii_lowercase();
    if crate::files::is_sha(&key) {
        return Ok((key.clone(), items.iter().find(|i| i.key == key)));
    }
    match crate::game_files::key_at(said) {
        Some(k) => Ok((k.into(), None)),
        None => Err(format!("{}: {said}: no such {} in the post or in the game", crate::elements::SAID, if model { "model" } else { "texture" })),
    }
}

/// An element of a pack.
#[derive(Debug)]
pub struct Built {
    /// What it's called: its section's name, else its model's file's.
    pub title: String,
    pub element: Element,
    /// Its section of `settings.bni`, by its number.
    pub said: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Apart {
    pub elements: Vec<Built>,
    /// Ids of the files nothing names.
    pub unused: Vec<String>,
    /// What each model of the pack was found to wear, by its file's id.
    pub worn: HashMap<String, Vec<Slot>>,
}

/// A model's places with the pack's files in them.
struct Dress<'a> {
    textures: Vec<&'a Item>,
    models: Vec<&'a Item>,
    fill: HashMap<String, &'a String>,
    taken: HashSet<&'a str>,
    worn: HashMap<String, Vec<Slot>>,
}

impl<'a> Dress<'a> {
    /// `m`'s places under `part`, its emitters' models' after each.
    fn of(&mut self, m: &'a Item, part: &str, deep: usize) -> Vec<Slot> {
        let (mut out, mut own) = (Vec::new(), Vec::new());
        for s in m.slots.iter().flatten() {
            let emitter = s.slot.starts_with('e');
            let from = if emitter { &self.models } else { &self.textures };
            // The very file it was uploaded with, else by the name (two may
            // be called alike, in different folders).
            let exact = from.iter().find(|i| s.key.as_ref() == Some(&i.key)).copied();
            let here = exact.or_else(|| nearest(m, from, |i| stem(&i.name) == stem(&s.name) && i.key != m.key));
            let key = match here {
                Some(i) => {
                    self.taken.insert(&i.id);
                    Some(i.key.clone())
                }
                None => s.key.clone().or_else(|| self.fill.get(&s.name.to_lowercase()).map(|k| k.to_string())),
            };
            let slot = format!("{part}{}", s.slot);
            own.push(Slot { key: key.clone(), ..s.clone() });
            out.push(Slot { slot: slot.clone(), name: s.name.clone(), key });
            if let Some(i) = here.filter(|_| emitter && deep > 0) {
                out.extend(self.of(i, &format!("{slot}."), deep - 1));
            }
        }
        self.worn.insert(m.id.clone(), own);
        out
    }
}

/// The pack's elements, as the names and `said` (`settings.bni`) tell
/// (their names left out when there's one: the post's title is its).
pub fn apart(items: &[Item], fill: &HashMap<String, String>, said: &[Section]) -> Result<Apart, String> {
    let textures: Vec<&Item> = items.iter().filter(|i| i.slots.is_none()).collect();
    let models: Vec<&Item> = items.iter().filter(|i| i.slots.is_some()).collect();
    // Whose each section is; the portraits given.
    let mut of: Vec<Option<(String, Option<&Item>)>> = Vec::new();
    let mut portraits: Vec<Option<Option<(String, Option<&Item>)>>> = Vec::new();
    for s in said {
        of.push(s.model.as_deref().map(|m| which(items, m, true)).transpose()?);
        portraits.push(match s.portrait.as_deref() {
            None => None,
            Some("") => Some(None),
            Some(p) => Some(Some(which(items, p, true)?)),
        });
    }
    let says = |m: &Item| of.iter().position(|o| o.as_ref().is_some_and(|(_, i)| i.is_some_and(|i| i.id == m.id)));
    let given: HashSet<&str> = portraits.iter().flatten().flatten().filter_map(|(_, i)| i.map(|i| i.id.as_str())).collect();
    // The models thrown by others' emitters aren't elements.
    let thrown: HashSet<String> = models.iter().flat_map(|m| m.slots.iter().flatten().filter(|s| s.slot.starts_with('e')).map(|s| stem(&s.name))).collect();
    let stems: HashSet<String> = models.iter().map(|m| stem(&m.name)).collect();
    let mut dress = Dress { textures: textures.clone(), models: models.clone(), fill: fill.iter().map(|(n, k)| (n.to_lowercase(), k)).collect(), taken: HashSet::new(), worn: HashMap::new() };
    let mut out = Apart::default();
    let mut seen: Vec<(&str, Vec<Slot>)> = Vec::new();
    for m in &models {
        let at = stem(&m.name);
        let section = says(m);
        if section.is_none() && (thrown.contains(&at) || given.contains(m.id.as_str()) || portrait_of(&at).is_some_and(|of| stems.contains(of))) {
            continue;
        }
        dress.taken.insert(&m.id);
        let slots = dress.of(m, "", DEEP);
        // The same thing sent twice.
        let same = seen.iter().any(|(k, s)| *k == m.key && s.iter().map(|s| (&s.slot, &s.key)).eq(slots.iter().map(|s| (&s.slot, &s.key))));
        seen.push((&m.key, slots.clone()));
        if same && section.is_none() {
            continue;
        }
        let mut b = Element { model: Some(m.key.clone()), slots, ..Default::default() };
        let own = section.and_then(|n| portraits[n].clone());
        let portrait = own.unwrap_or_else(|| named_portrait(m, &models));
        portrayed(&mut b, portrait, &mut dress);
        out.elements.push(Built { title: section.map_or_else(|| file_stem(&m.name), |n| said[n].name.clone()), element: b, said: section });
    }
    // Those of models that aren't among the files, and the sets.
    for (n, s) in said.iter().enumerate().filter(|(n, _)| !out.elements.iter().any(|e| e.said == Some(*n))).map(|(n, s)| (n, s)).collect::<Vec<_>>() {
        let mut b = Element { model: of[n].as_ref().map(|(k, _)| k.clone()), ..Default::default() };
        // (A second section of one file: that model again, with its portrait.)
        let mut portrait = portraits[n].clone();
        if let Some((_, Some(i))) = &of[n] {
            b.slots = dress.of(i, "", DEEP);
            portrait = portrait.or_else(|| Some(named_portrait(i, &models)));
        }
        portrayed(&mut b, portrait.flatten(), &mut dress);
        out.elements.push(Built { title: s.name.clone(), element: b, said: Some(n) });
    }
    // The textures instead of others, a set's paths, the icons said.
    for e in &mut out.elements {
        let Some(s) = e.said.map(|n| &said[n]) else { continue };
        // (The point as the game's own fields have it too: `hand,left`.)
        e.element.at = s.at.as_deref().map(|a| a.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
        e.element.slot = s.slot.clone();
        e.element.set = s.set.clone();
        e.element.turn = s.turn.clone();
        e.element.play = s.play.clone();
        for (a, b) in &s.instead {
            let (to, item) = which(items, b, s.model.is_none() && crate::assets::path_key(a).is_ok_and(|k| k.starts_with("m:")))?;
            item.map(|i| dress.taken.insert(&i.id));
            // A replaceable texture, by its id (the tables' texID): a tree's.
            if s.model.is_some() && let Ok(id) = a.parse::<u32>() {
                let name = crate::game_files::path(&to).map_or_else(|| b.replace('/', "\\"), String::from);
                e.element.slots.push(Slot { slot: format!("r{id}"), name, key: Some(to) });
                continue;
            }
            if s.model.is_some() {
                e.element.swaps.push((which(items, a, false)?.0, to));
                continue;
            }
            let path = a.replace('/', "\\");
            if !path.contains('\\') || crate::assets::path_key(&path).is_err() {
                return Err(format!("{}: [{}] {a}: a path in the game with its extension (it says no `model=`)", crate::elements::SAID, s.name));
            }
            e.element.paths.push((path, to));
        }
        if let Some(i) = s.icon.as_deref().filter(|i| !i.is_empty()) {
            let (key, item) = which(items, i, false)?;
            item.map(|i| dress.taken.insert(&i.id));
            e.element.icon = Some(key);
        }
    }
    // The others': the buttons nothing names.
    let buttons: Vec<&Item> = textures.iter().filter(|t| !dress.taken.contains(t.id.as_str()) && stem(&t.name).starts_with("btn")).copied().collect();
    let one = out.elements.len() == 1;
    for e in out.elements.iter_mut().filter(|e| e.element.model.is_some() && e.said.is_none_or(|n| said[n].icon.is_none())) {
        let flat = |s: &str| s.to_lowercase().replace(['_', ' '], "");
        // By the model's file, whatever the thing is called.
        let file = models.iter().find(|m| Some(&m.key) == e.element.model.as_ref()).map_or(flat(&e.title), |m| flat(&stem(&m.name)));
        let named = |t: &&&Item| flat(&stem(&t.name)["btn".len()..]) == file;
        if let Some(t) = if one && buttons.len() == 1 { buttons.first() } else { buttons.iter().find(named) } {
            dress.taken.insert(&t.id);
            e.element.icon = Some(t.key.clone());
        }
    }
    if !one {
        out.elements.iter_mut().for_each(|e| e.element.name = Some(e.title.clone()));
    }
    out.unused = items.iter().filter(|i| !dress.taken.contains(i.id.as_str())).map(|i| i.id.clone()).collect();
    out.worn = dress.worn;
    Ok(out)
}

/// `m`'s portrait by its name.
fn named_portrait<'a>(m: &Item, models: &[&'a Item]) -> Option<(String, Option<&'a Item>)> {
    let at = stem(&m.name);
    nearest(m, models, |p| portrait_of(&stem(&p.name)) == Some(&at)).map(|p| (p.key.clone(), Some(p)))
}

/// `b` given its portrait, dressed.
fn portrayed<'a>(b: &mut Element, portrait: Option<(String, Option<&'a Item>)>, dress: &mut Dress<'a>) {
    let Some((key, item)) = portrait else { return };
    b.portrait = Some(key);
    if let Some(p) = item {
        dress.taken.insert(&p.id);
        b.slots.extend(dress.of(p, "portrait.", DEEP));
    }
}

/// A file's name without its extension.
fn file_stem(name: &str) -> String {
    name.rsplit_once('.').map_or(name, |(s, _)| s).to_string()
}

/// What `settings.bni` calls a file of the pack: its name, if no other is
/// called so, else its key.
pub fn called(items: &[Item], i: &Item) -> String {
    let alike = items.iter().any(|o| o.key != i.key && o.slots.is_some() == i.slots.is_some() && o.name.eq_ignore_ascii_case(&i.name));
    if alike || i.name.contains(['=', '"', ',']) { i.key.clone() } else { i.name.clone() }
}

/// The icons picked (`icons`: a model's key → a texture's) put in `said`:
/// in the element's section, one made if it has none.
fn icons_said(items: &[Item], a: &Apart, icons: &HashMap<String, String>, said: &mut Vec<Section>) {
    for e in &a.elements {
        let Some((model, icon)) = e.element.model.as_ref().and_then(|m| Some((m, icons.get(m)?))) else { continue };
        let icon = items.iter().find(|i| i.key == *icon && i.slots.is_none()).map_or(icon.clone(), |i| called(items, i));
        match e.said {
            Some(n) => said[n].icon = Some(icon),
            None => {
                let model = items.iter().find(|i| i.key == *model).map_or(model.clone(), |i| called(items, i));
                let mut name = crate::elements::named(&e.title);
                while said.iter().any(|s| s.name == name) {
                    name.push('\'');
                }
                said.push(Section { name, model: Some(model), icon: Some(icon), ..Default::default() });
            }
        }
    }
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

/// POST /api/elements.
pub async fn pack(req: &Req) -> Reply {
    let Some(user) = crate::auth::user_id(req).await else { return Reply::error(401, "sign in") };
    let Ok(asked) = serde_json::from_slice::<Asked>(&req.body) else { return Reply::error(400, "{files: [ids], fill: {name: key}, icons: {model's key: texture's key}, settings: text}") };
    if asked.files.len() > FILES_MAX {
        return Reply::error(400, &format!("{FILES_MAX} files at most"));
    }
    let found = crate::files::by_ids(&asked.files).await;
    let items = items(&asked.files, &found, &asked.paths);
    let text = match &asked.settings {
        Some(t) => Ok(t.clone()),
        None => crate::elements::settings_of(&found).await.map(Option::unwrap_or_default),
    };
    let text = match text {
        Ok(t) => t,
        Err(e) => return Reply::error(400, &e),
    };
    let made = crate::elements::settings(&text).and_then(|mut said| {
        let was = said.clone();
        let mut a = apart(&items, &asked.fill, &said)?;
        icons_said(&items, &a, &asked.icons, &mut said);
        if said != was {
            a = apart(&items, &asked.fill, &said)?;
        }
        Ok((a, said, was))
    });
    let (a, said, was) = match made {
        Ok(v) => v,
        Err(e) => return Reply::error(400, &e),
    };
    // What the asker's models were found to wear: on their files.
    for i in items.iter().filter(|i| found.iter().any(|f| f.get_str("_id") == Ok(&i.id) && f.get_str("owner") == Ok(&user))) {
        if let Some(w) = a.worn.get(&i.id).filter(|w| i.slots.as_ref() != Some(w)) {
            crate::files::wear(&i.id, w).await;
        }
    }
    // What's missing, a name once, with the elements that ask for it.
    let mut missing: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
    for (n, b) in a.elements.iter().enumerate() {
        for s in b.element.slots.iter().filter(|s| s.key.is_none()) {
            let (_, of) = missing.entry(s.name.to_lowercase()).or_insert_with(|| (s.name.clone(), Vec::new()));
            if !of.contains(&n) {
                of.push(n);
            }
        }
    }
    let mut can = maybe(&user, &missing.values().map(|(n, _)| stem(n)).collect()).await;
    let missing: Vec<Value> = missing.into_values().map(|(name, of)| json!({ "maybe": can.remove(&stem(&name)).unwrap_or_default(), "name": name, "elements": of })).collect();
    let mut elements = Vec::new();
    for Built { title, element: b, said: section } in &a.elements {
        let icon = match &b.icon {
            Some(k) => crate::assets::texture_url(k).await,
            None => None,
        };
        // Its textures, each once: what it wears, what's instead of others, a set's.
        let worn = b.slots.iter().filter(|s| !s.slot.rsplit('.').next().is_some_and(|p| p.starts_with('e'))).filter_map(|s| Some((s.key.as_ref()?, s.name.as_str())));
        let mut textures: Vec<Value> = Vec::new();
        for (k, name) in worn.chain(b.swaps.iter().map(|(_, k)| (k, ""))).chain(b.paths.iter().map(|(p, k)| (k, p.as_str()))) {
            if textures.iter().any(|t| t["key"] == **k) {
                continue;
            }
            let name = if name.is_empty() { items.iter().find(|i| i.key == *k).map_or("", |i| i.name.as_str()) } else { name };
            textures.push(json!({ "key": k, "name": name, "picture": crate::assets::texture_url(k).await, "game": crate::game_files::path(k).is_some() }));
        }
        let file = b.model.as_ref().and_then(|m| items.iter().find(|i| i.key == *m)).map(|i| called(&items, i));
        elements.push(json!({ "name": title, "file": file, "model": b.model, "portrait": b.portrait, "icon": b.icon, "at": b.at, "slot": b.slot, "icon_picture": icon, "textures": textures, "settings": section.map(|n| said[n].text()) }));
    }
    let mut unused = Vec::new();
    for i in items.iter().filter(|i| a.unused.contains(&i.id)) {
        let picture = if i.slots.is_none() { crate::assets::texture_url(&i.key).await } else { None };
        unused.push(json!({ "id": i.id, "key": i.key, "name": i.name, "picture": picture, "model": i.slots.is_some() }));
    }
    let settings = (!said.is_empty()).then(|| if said == was { text.clone() } else { said.iter().map(Section::text).collect::<Vec<_>>().join("\n") });
    Reply::json(200, json!({ "elements": elements, "missing": missing, "unused": unused, "settings": settings }).to_string())
}

/// `<from>~<to>,…`: textures instead of textures, by their keys.
pub fn skin_of(text: &str) -> Vec<(String, String)> {
    let key = |k: &str| Some(k.to_ascii_lowercase()).filter(|k| crate::files::is_sha(k));
    text.split(',').filter_map(|p| p.split_once('~')).filter_map(|(a, b)| Some((key(a)?, key(b)?))).take(256).collect()
}

/// What dresses a model of `usual` as `worn`, with `skin` over it:
/// textures instead of textures.
pub fn instead(usual: &[Slot], worn: &[Slot], skin: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for u in usual {
        let (Some(from), Some(to)) = (&u.key, worn.iter().find(|w| w.slot == u.slot).and_then(|w| w.key.as_ref())) else { continue };
        let to = skin.iter().find(|(a, _)| a == to).map_or(to, |(_, b)| b);
        if from != to && !out.iter().any(|(a, _)| a == from) {
            out.push((from.clone(), to.clone()));
        }
    }
    // (What the portrait alone has.)
    for (a, b) in skin.iter().filter(|(a, b)| a != b && !worn.iter().any(|w| w.key.as_ref() == Some(a))) {
        if !out.iter().any(|(x, _)| x == a) {
            out.push((a.clone(), b.clone()));
        }
    }
    out
}

/// What `settings.bni` calls an asset that's no file of the post: the
/// game's path, else its key.
pub fn elsewhere(key: &str) -> String {
    crate::game_files::path(key).map_or(key.into(), String::from)
}

/// GET /api/assets/<model>/look: `{settings}`, what a post of this look
/// has as its `settings.bni`: the model, the textures instead of its.
pub async fn look(req: &Req, key: &str) -> Reply {
    if crate::assets::kind(key).await.as_deref() != Some("model") {
        return Reply::error(404, "no such model");
    }
    let skin = skin_of(&req.query("skin").unwrap_or_default());
    let usual = crate::elements::usual(key).await;
    let from = crate::view::element_asked(req).await.filter(|b| b.model.as_deref() == Some(key));
    let worn = crate::view::worn(req, key).await.unwrap_or_else(|| usual.clone());
    let s = Section {
        name: "Look".into(),
        model: Some(elsewhere(key)),
        portrait: from.and_then(|b| b.portrait).map(|p| elsewhere(&p)),
        instead: instead(&usual, &worn, &skin).iter().map(|(a, b)| (elsewhere(a), elsewhere(b))).collect(),
        ..Default::default()
    };
    Reply::json(200, json!({ "settings": s.text() }).to_string())
}

/// The looks other posts give these models (a element of one of them
/// in a post that isn't `but`), newest first: each `{post, n, name,
/// author, picture, preview, swaps}`: `preview` its own (looks.rs), `swaps`
/// the textures replaced, if that's all it says (else it dresses the
/// model whole: shown as that element).
pub async fn looks(models: &[String], but: &Bson) -> Vec<Value> {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return Vec::new() };
    if models.is_empty() {
        return Vec::new();
    }
    let others = doc! { "element_keys": { "$in": models }, "elements.model": { "$in": models }, "_id": { "$ne": but }, "deleted": { "$exists": false } };
    let Ok(cur) = db.collection::<Document>("post").find(others).sort(doc! { "_id": -1 }).projection(doc! { "title": 1, "author": 1, "elements": 1 }).limit(100).await else { return Vec::new() };
    let posts: Vec<Document> = cur.try_collect().await.unwrap_or_default();
    let ids: Vec<&str> = posts.iter().filter_map(|p| p.get_str("author").ok()).collect();
    let users: Vec<Document> = match db.collection::<Document>("user").find(doc! { "_id": { "$in": ids } }).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    // Each one's preview, by what it's kept.
    let mut usual: HashMap<&String, Vec<Slot>> = HashMap::new();
    for m in models {
        usual.insert(m, crate::elements::usual(m).await);
    }
    let mut drawn: HashMap<(ObjectId, usize), String> = HashMap::new();
    for p in &posts {
        let Ok(id) = p.get_object_id("_id") else { continue };
        for (n, b) in crate::elements::of_post(p).iter().enumerate() {
            if let Some(usual) = b.model.as_ref().and_then(|m| usual.get(m))
                && let Some((m, slots)) = crate::elements::dressed(b, false).await
                && let Some(key) = crate::looks::drawn_as(&m, &slots, usual)
            {
                drawn.insert((id, n), key);
            }
        }
    }
    let made = crate::previews::of(&drawn.values().cloned().collect::<Vec<_>>()).await;
    let stills = crate::files::json_of(&made.values().map(|(s, _)| Bson::String(s.clone())).collect::<Vec<_>>()).await;
    let preview = |id: ObjectId, n: usize| {
        let (still, _) = made.get(drawn.get(&(id, n))?)?;
        stills.iter().find(|f| f["id"].as_str() == Some(still)).map(|f| f["url"].clone())
    };
    let mut out = Vec::new();
    for p in &posts {
        let author = users.iter().find(|u| u.get_str("_id").ok() == p.get_str("author").ok()).map(|u| crate::auth::user_json(u.get_str("_id").unwrap_or(""), u)["name"].clone());
        for (n, b) in crate::elements::of_post(p).iter().enumerate().filter(|(_, b)| b.model.as_ref().is_some_and(|m| models.contains(m))) {
            let picture = match b.swaps.first().map(|(_, to)| to).or(b.icon.as_ref()).or(b.slots.iter().find_map(|s| s.key.as_ref().filter(|_| !s.slot.contains('e')))) {
                Some(k) => crate::assets::texture_url(k).await,
                None => None,
            };
            let swaps = (b.slots.is_empty() && !b.swaps.is_empty()).then_some(&b.swaps);
            out.push(json!({ "post": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "n": n, "model": b.model, "portrait": b.portrait, "name": b.name.as_deref().or(p.get_str("title").ok()), "author": author, "picture": picture, "preview": p.get_object_id("_id").ok().and_then(|id| preview(id, n)), "swaps": swaps }));
        }
    }
    out
}

#[cfg(test)]
#[path = "packs.test.rs"]
mod tests;
