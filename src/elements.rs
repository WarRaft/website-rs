//! A post's elements (README "Asset store", "Elements"): what its files
//! are for, worked out of the files themselves on every write (packs.rs
//! `apart`) and kept beside the text only to be found (`elements`,
//! `element_keys`). Nothing of it is written in the post: a model is
//! dressed as its upload says (a file's `slots`), its portrait and icon
//! are found by their names; what names don't tell a file of the post
//! says, `settings.bni` ([`Section`]):
//!
//! ```text
//! [Runic Witch]
//! model=RunicWitch.mdx
//! portrait=Witch_Face.mdx
//! icon=BTNWitch.blp
//! Textures\Fire.blp=blue.blp
//! ```
//!
//! - the section's name is the thing's;
//! - `model`, `portrait`, `icon`;
//! - `at`: an attachment's point (`at=hand left`; the game's `hand,left`
//!   too); `slot`: what it is of what's worn (`slot=Helm`), one thing of a
//!   slot at a time (none: by the point). A post of such is a wardrobe: one
//!   unit wearing them all, each at its own point (model-card.mjs);
//! - `set`: of a thing of several variations, as the object editor takes
//!   it: what their paths begin with and how many they are
//!   (`set=Doodads\Terrain\LordaeronTree\LordaeronTree,10`: the game puts
//!   the number, `0` on);
//! - `turn`: from where it's first looked at, in degrees round it from its
//!   front (`turn=180`: its back, for one made facing backwards; `90`: its
//!   left side): the viewer begins there, its preview is drawn so. Said
//!   once, it's all its recolours' in the post;
//! - `play`: its animations shown one after another, round and round, as a
//!   film (`play=all`; some of them, by their numbers from 0, in that order:
//!   `play=1-9`, `play=2,0,5-7`); none: the one picked alone. Said once too;
//! - any other key is a texture, its value the one instead of it, wherever
//!   the model or its portrait has it (a skin of a model that's elsewhere);
//! - with no `model`: a set, each key a path in the game.
//!
//! A value (and a texture's key) is a file of the post by its name, else a
//! path in the game, else an asset's key (64 hex digits).

use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use serde_json::{Value, json};

use crate::assets::Slot;

/// The file that says what names don't.
pub const SETTINGS: &str = "settings.bni";
/// Where that's said now, in what's wrong of it.
pub const SAID: &str = "<model>";
/// The most of it read, bytes; the most sections.
const SETTINGS_MAX: u64 = 256 * 1024;
const SECTIONS_MAX: usize = 300;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Element {
    /// None: the post's title is it (the post's only one).
    pub name: Option<String>,
    pub model: Option<String>,
    pub portrait: Option<String>,
    pub icon: Option<String>,
    /// The attachment point it's worn at, its words lower-cased.
    pub at: Option<String>,
    /// What of the worn it is (a helm, a shield), as written.
    pub slot: Option<String>,
    /// The set it's a variation of: `<path>, <how many>` ([`set_of`]).
    pub set: Option<String>,
    /// From where it's first looked at, degrees ([`turn_of`]).
    pub turn: Option<String>,
    /// Its animations one after another ([`play_of`]).
    pub play: Option<String>,
    /// The places filled (assets.rs [`Slot`]): the model's `0`, `e0`, its
    /// emitter's model's `e0.0`, the portrait's `portrait.0`.
    pub slots: Vec<Slot>,
    /// A texture instead of a texture: (which, by which).
    pub swaps: Vec<(String, String)>,
    /// A set's: (the path in the game, the texture).
    pub paths: Vec<(String, String)>,
}

/// A section of `settings.bni`, as written.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub model: Option<String>,
    /// Empty: none, whatever the names say.
    pub portrait: Option<String>,
    pub icon: Option<String>,
    /// An attachment's: the point's name, what of the worn it is.
    pub at: Option<String>,
    pub slot: Option<String>,
    /// The set it's a variation of.
    pub set: Option<String>,
    /// From where it's first looked at.
    pub turn: Option<String>,
    /// Its animations one after another.
    pub play: Option<String>,
    /// The others: a texture (a set's: a path), what's instead of it.
    pub instead: Vec<(String, String)>,
}

/// `settings.bni` read; what's wrong in it, with its line.
pub fn settings(text: &str) -> Result<Vec<Section>, String> {
    let d = bni_rs::parse_text(text);
    let bad = |line: usize, why: &str| Err(format!("{SAID}, line {line}: {why}"));
    if let Some(e) = d.errors.first() {
        return bad(e.line, &e.message);
    }
    if let Some(i) = d.preamble.first() {
        return bad(i.line, "before the first [section]");
    }
    if d.sections.len() > SECTIONS_MAX {
        return Err(format!("{SAID}: up to {SECTIONS_MAX} sections"));
    }
    let mut out: Vec<Section> = Vec::new();
    for s in &d.sections {
        let mut it = Section { name: s.name.text.trim().into(), ..Default::default() };
        if it.name.is_empty() || it.name.chars().count() > 200 {
            return bad(s.line, "a section's name is the thing's, up to 200 characters");
        }
        if out.iter().any(|o| o.name == it.name) {
            return bad(s.line, &format!("[{}] twice", it.name));
        }
        for i in &s.items {
            let (key, value) = (i.key.as_ref().map_or("", |k| k.text.trim()), i.value_text().trim().to_string());
            let slot = match key.to_ascii_lowercase().as_str() {
                "model" => &mut it.model,
                "portrait" => &mut it.portrait,
                "icon" => &mut it.icon,
                "at" | "slot" if value.is_empty() || value.chars().count() > 80 => return bad(i.line, &format!("{key}: a name, up to 80 characters")),
                "at" => &mut it.at,
                "slot" => &mut it.slot,
                "set" if set_of(&value).is_none() => return bad(i.line, "set: the path its variations begin with and how many they are (`set=Doodads\\Tree\\Tree,10`)"),
                "set" => &mut it.set,
                "turn" if turn_of(&value).is_none() => return bad(i.line, "turn: from where it's first looked at, whole degrees from its front, -360 to 360 (`turn=180`)"),
                "turn" => &mut it.turn,
                "play" if play_of(&value).is_none() => return bad(i.line, "play: its animations one after another: all of them (`play=all`), or their numbers from 0 (`play=1-9`, `play=2,0,5-7`)"),
                "play" => &mut it.play,
                k => {
                    if value.is_empty() || it.instead.iter().any(|(a, _)| a.eq_ignore_ascii_case(k)) {
                        return bad(i.line, &format!("{key}: a texture once, and the one instead of it"));
                    }
                    it.instead.push((key.into(), value));
                    continue;
                }
            };
            if slot.replace(value).is_some() {
                return bad(i.line, &format!("{key} twice"));
            }
        }
        if it.model.as_deref() == Some("") || (it.model.is_none() && (it.instead.is_empty() || it.portrait.is_some() || it.icon.is_some() || it.at.is_some() || it.slot.is_some() || it.set.is_some() || it.turn.is_some() || it.play.is_some())) {
            return bad(s.line, &format!("[{}]: `model=`, or a set's paths in the game", it.name));
        }
        out.push(it);
    }
    Ok(out)
}

impl Section {
    /// As it's written.
    pub fn text(&self) -> String {
        let mut out = format!("[{}]\n", named(&self.name));
        for (k, v) in [("model", &self.model), ("portrait", &self.portrait), ("icon", &self.icon), ("at", &self.at), ("slot", &self.slot), ("set", &self.set), ("turn", &self.turn), ("play", &self.play)] {
            if let Some(v) = v {
                out.push_str(&format!("{k}={v}\n"));
            }
        }
        self.instead.iter().for_each(|(a, b)| out.push_str(&format!("{a}={b}\n")));
        out
    }
}

/// A `set=`'s: the path its variations begin with, how many they are.
pub fn set_of(s: &str) -> Option<(String, u32)> {
    let (path, n) = s.rsplit_once(',')?;
    let path = path.trim().replace('/', "\\");
    let n = n.trim().parse().ok().filter(|n| (2..=99).contains(n))?;
    (!path.is_empty() && path.chars().count() <= 260).then_some((path, n))
}

/// A `turn=`'s: the degrees, 0 to 359.
pub fn turn_of(s: &str) -> Option<i32> {
    s.trim().parse().ok().filter(|n| (-360..=360).contains(n)).map(|n: i32| n.rem_euclid(360))
}

/// From where the model `model` of `list` (a post's) is first looked at:
/// the first that says it; nobody: its front.
pub fn turn_in(list: &[Element], model: &str) -> i32 {
    list.iter().filter(|e| e.model.as_deref() == Some(model)).find_map(|e| turn_of(e.turn.as_deref()?)).unwrap_or(0)
}

/// A `play=`'s: the animations' numbers in their order; none of them: all.
pub fn play_of(s: &str) -> Option<Vec<u32>> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("all") {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for part in s.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        if a > b || b > 999 {
            return None;
        }
        out.extend(a..=b);
    }
    (out.len() <= 200).then_some(out)
}

/// How the animations of the model `model` of `list` (a post's) are played:
/// the first that says it; nobody: the one picked alone.
pub fn play_in(list: &[Element], model: &str) -> Option<Vec<u32>> {
    list.iter().filter(|e| e.model.as_deref() == Some(model)).find_map(|e| play_of(e.play.as_deref()?))
}

/// A name a section can have.
pub fn named(name: &str) -> String {
    let n = name.replace('[', "(").replace(']', ")").split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() { "?".into() } else { n }
}

/// The post's `settings.bni`: its text, if it has one.
pub async fn settings_of(files: &[Document]) -> Result<Option<String>, String> {
    let is = |f: &&Document| f.get_str("original").or(f.get_str("name")).is_ok_and(|n| n.eq_ignore_ascii_case(SETTINGS)) && !f.contains_key("gone");
    let mut there = files.iter().filter(is);
    let Some(f) = there.next() else { return Ok(None) };
    if there.next().is_some() {
        return Err(format!("one {SETTINGS} in a post"));
    }
    let at = crate::files::path_of(f.get_str("sha256").unwrap_or(""));
    if tokio::fs::metadata(&at).await.is_ok_and(|m| m.len() > SETTINGS_MAX) {
        return Err(format!("{SETTINGS}: too long"));
    }
    let b = tokio::fs::read(at).await.map_err(|_| format!("{SETTINGS}: not read"))?;
    Ok(Some(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()))
}

impl Element {
    /// Every asset it names, each once.
    pub fn keys(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let all = self.model.iter().chain(&self.portrait).chain(&self.icon).chain(self.slots.iter().filter_map(|s| s.key.as_ref())).chain(self.swaps.iter().flat_map(|(a, b)| [a, b])).chain(self.paths.iter().map(|(_, k)| k));
        for k in all {
            if !out.contains(k) {
                out.push(k.clone());
            }
        }
        out
    }

    /// The places under `part` (`""` the model's, `"portrait."`), without
    /// it, the replaced textures replaced.
    pub fn wear(&self, part: &str) -> Vec<Slot> {
        self.slots
            .iter()
            .filter(|s| !part.is_empty() || !s.slot.starts_with("portrait."))
            // (A replaceable texture, `r31`, is the model's and the portrait's.)
            .filter_map(|s| Some(Slot { slot: s.slot.strip_prefix(part).or(s.slot.starts_with('r').then_some(s.slot.as_str()))?.into(), ..s.clone() }))
            .collect()
    }

    /// `slots` with its replaced textures replaced.
    pub fn swapped(&self, slots: Vec<Slot>) -> Vec<Slot> {
        slots.into_iter().map(|s| match s.key.as_ref().and_then(|k| self.swaps.iter().find(|(a, _)| a == k)) {
            // By the name of the place: what it stands for's in the game.
            Some((_, by)) => Slot { name: if s.name.is_empty() { s.key.as_deref().and_then(crate::game_files::path).unwrap_or("").into() } else { s.name.clone() }, key: Some(by.clone()), ..s },
            None => s,
        }).collect()
    }

    pub fn doc(&self) -> Document {
        let mut d = doc! {};
        for (k, v) in [("name", &self.name), ("model", &self.model), ("portrait", &self.portrait), ("icon", &self.icon), ("at", &self.at), ("slot", &self.slot), ("set", &self.set), ("turn", &self.turn), ("play", &self.play)] {
            if let Some(v) = v {
                d.insert(k, v);
            }
        }
        let pairs = |l: &[(String, String)], a: &str, b: &str| -> Vec<Bson> { l.iter().map(|(x, y)| Bson::Document(doc! { a: x, b: y })).collect() };
        if !self.slots.is_empty() {
            d.insert("slots", self.slots.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>());
        }
        if !self.swaps.is_empty() {
            d.insert("swaps", pairs(&self.swaps, "from", "to"));
        }
        if !self.paths.is_empty() {
            d.insert("paths", pairs(&self.paths, "path", "key"));
        }
        d
    }

    fn of(d: &Document) -> Element {
        let s = |k: &str| d.get_str(k).ok().map(String::from);
        let pairs = |k: &str, a: &str, b: &str| -> Vec<(String, String)> { d.get_array(k).into_iter().flatten().filter_map(Bson::as_document).filter_map(|x| Some((x.get_str(a).ok()?.into(), x.get_str(b).ok()?.into()))).collect() };
        Element { name: s("name"), model: s("model"), portrait: s("portrait"), icon: s("icon"), at: s("at"), slot: s("slot"), set: s("set"), turn: s("turn"), play: s("play"), slots: crate::assets::slots_of(d), swaps: pairs("swaps", "from", "to"), paths: pairs("paths", "path", "key") }
    }

}

/// The elements of a post of `files` (their ids, in their order), `said`
/// in its `<model>`: its fields `elements` and `element_keys`.
pub async fn fields(files: &[String], said: Option<&str>) -> Result<(Vec<Bson>, Vec<String>), String> {
    let found = crate::files::by_ids(files).await;
    let items = crate::packs::items(files, &found, &Default::default());
    // (A post of no kind has no place for it in its text: its file still.)
    let said = match said {
        Some(s) => s.to_string(),
        None => settings_of(&found).await?.unwrap_or_default(),
    };
    let said = settings(&said)?;
    let a = crate::packs::apart(&items, &Default::default(), &said)?;
    let list: Vec<Element> = a.elements.into_iter().map(|b| b.element).collect();
    check(&list).await?;
    let mut keys: Vec<String> = Vec::new();
    for k in list.iter().flat_map(Element::keys) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    Ok((list.iter().map(|e| Bson::Document(e.doc())).collect(), keys))
}

/// Whether the store has what `settings.bni` named by a key, each what it
/// should be.
async fn check(list: &[Element]) -> Result<(), String> {
    for e in list {
        let model = |p: &String| p.to_ascii_lowercase().ends_with(".mdx") || p.to_ascii_lowercase().ends_with(".mdl");
        let all = e.model.iter().chain(&e.portrait).map(|k| (k, "model")).chain(e.icon.iter().map(|k| (k, "texture"))).chain(e.swaps.iter().flat_map(|(a, b)| [(a, "texture"), (b, "texture")])).chain(e.paths.iter().map(|(p, k)| (k, if model(p) { "model" } else { "texture" })));
        for (k, want) in all {
            match crate::assets::kind(k).await {
                None => return Err(format!("{SAID}: {k}: no such asset")),
                Some(is) if is != want => return Err(format!("{SAID}: {k} is a {is}, a {want} is asked for")),
                _ => {}
            }
        }
    }
    Ok(())
}

/// A post's elements (its `elements`).
pub fn of_post(p: &Document) -> Vec<Element> {
    p.get_array("elements").into_iter().flatten().filter_map(Bson::as_document).map(Element::of).collect()
}

/// What the model `key` wears where nothing else is said: the first
/// post's element that dresses it, else its first upload's (the game's
/// own before others').
pub async fn usual(key: &str) -> Vec<Slot> {
    let Some(db) = crate::db() else { return Vec::new() };
    let dressed = doc! { "element_keys": key, "elements": { "$elemMatch": { "model": key, "slots.0": { "$exists": true } } }, "deleted": { "$exists": false } };
    if let Ok(Some(p)) = db.collection::<Document>("post").find_one(dressed).sort(doc! { "_id": 1 }).await
        && let Some(b) = of_post(&p).iter().find(|b| b.model.as_deref() == Some(key) && !b.slots.is_empty())
    {
        return b.swapped(b.wear(""));
    }
    uploaded(key).await
}

/// What the model `key` was uploaded in: the game's own first; nobody's
/// upload, as a map has it (map_files.rs).
pub async fn uploaded(key: &str) -> Vec<Slot> {
    let Some(db) = crate::db() else { return Vec::new() };
    let uploads = doc! { "sha256": key, "as": "asset", "gone": { "$ne": true }, "uploading": { "$ne": true }, "kept": { "$ne": true } };
    match db.collection::<Document>("file").find_one(uploads).sort(doc! { "game": -1, "created": 1 }).await {
        Ok(Some(f)) => crate::assets::slots_of(&f),
        _ => crate::map_files::worn(key).await,
    }
}

/// The model the element `b` shows (its portrait, if asked) and all it
/// wears.
pub async fn dressed(b: &Element, portrait: bool) -> Option<(String, Vec<Slot>)> {
    let (key, part) = if portrait { (b.portrait.clone()?, "portrait.") } else { (b.model.clone()?, "") };
    let mut slots = b.wear(part);
    if slots.is_empty() {
        slots = usual(&key).await;
    }
    Some((key, b.swapped(slots)))
}

/// Another post's models shown with the post's own (`<elements>`): only
/// named, never copied. That post stays its author's, and what's found by
/// an author, by an asset or in the store is found there. Its own
/// `<elements>` aren't followed.
#[derive(Debug, Clone, PartialEq)]
pub struct Other {
    pub post: ObjectId,
    /// One of its elements (an address's `?look=`); none: all its models.
    pub n: Option<usize>,
}

/// The most of them a post names.
const OTHERS_MAX: usize = 100;

impl Other {
    /// As written: a post's id or its address, with a look picked in it
    /// (`?look=2`; `?look=<post>.<n>`: a third post's, that one's).
    fn read(s: &str) -> Option<Other> {
        let (path, query) = s.split('#').next().unwrap_or(s).split_once('?').unwrap_or((s.split('#').next().unwrap_or(s), ""));
        let post = ObjectId::parse_str(path.trim_end_matches('/').rsplit('/').next()?).ok()?;
        let look = form_urlencoded::parse(query.as_bytes()).find(|(k, _)| k == "look").map(|(_, v)| v.into_owned());
        Some(match look.as_deref().map(|l| l.split_once('.').unwrap_or(("", l))) {
            None => Other { post, n: None },
            Some(("", n)) => Other { post, n: Some(n.parse().ok()?) },
            Some((third, n)) => Other { post: ObjectId::parse_str(third).ok()?, n: Some(n.parse().ok()?) },
        })
    }
    fn doc(&self) -> Bson {
        let mut d = doc! { "post": self.post };
        if let Some(n) = self.n {
            d.insert("n", n as i64);
        }
        Bson::Document(d)
    }
    fn of(d: &Document) -> Option<Other> {
        Some(Other { post: d.get_object_id("post").ok()?, n: d.get_i64("n").ok().map(|n| n as usize) })
    }
}

/// The others' models a post shows (its `others`).
fn others_of(p: &Document) -> Vec<Other> {
    p.get_array("others").into_iter().flatten().filter_map(Bson::as_document).filter_map(Other::of).collect()
}

/// `<elements>` as written checked: its field `others`. What the post
/// `was` had passes though it's deleted since: an edit isn't refused for
/// another's deed.
pub async fn others(written: &[String], was: Option<&Document>) -> Result<Vec<Bson>, String> {
    let had = was.map(others_of).unwrap_or_default();
    let own = was.and_then(|w| w.get_object_id("_id").ok());
    let mut out: Vec<Other> = Vec::new();
    for s in written {
        let mut o = Other::read(s).ok_or_else(|| format!("<elements>{s}: a post's id or its address"))?;
        if let Some((to, _)) = crate::moved::to(o.post).await {
            o = Other { post: to, n: None };
        }
        if Some(o.post) == own {
            return Err(format!("<elements>{s}: this post itself (its own models are its files)"));
        }
        if out.contains(&o) {
            continue;
        }
        if !had.contains(&o) {
            let Ok(Some(p)) = crate::moved::post(o.post).await else { return Err(format!("<elements>{s}: no such post")) };
            let models: Vec<bool> = of_post(&p).iter().map(|e| e.model.is_some()).collect();
            if !o.n.map_or(models.contains(&true), |n| models.get(n) == Some(&true)) {
                return Err(format!("<elements>{s}: no model in it"));
            }
        }
        out.push(o);
    }
    // All of a post's: one of them said apart is among them.
    let whole: Vec<ObjectId> = out.iter().filter(|o| o.n.is_none()).map(|o| o.post).collect();
    out.retain(|o| o.n.is_none() || !whole.contains(&o.post));
    if out.len() > OTHERS_MAX {
        return Err(format!("<elements>: up to {OTHERS_MAX}"));
    }
    Ok(out.iter().map(Other::doc).collect())
}

/// Those for its page, in the order written: each a model as [`json`]
/// gives it (without its textures: they're picked at its post), and its
/// `post`, `n` there, `title`, `author` (who made it, else who posted
/// it), `closed` (its access: closed.rs). A post gone since: none.
pub async fn others_json(p: &Document) -> Value {
    use futures_util::StreamExt;
    let own = p.get_object_id("_id").ok();
    let list: Vec<Vec<Value>> = futures_util::stream::iter(others_of(p))
        .map(|o| async move {
            let Ok(Some(q)) = crate::moved::post(o.post).await else { return Vec::new() };
            let Some(id) = q.get_object_id("_id").ok().filter(|id| Some(*id) != own) else { return Vec::new() };
            let credits: Vec<&str> = q.get_array("credits").into_iter().flatten().filter_map(Bson::as_str).collect();
            let author = match credits.is_empty() {
                false => json!(credits.join(", ")),
                true => crate::auth::name_of(q.get_str("author").unwrap_or("")).await.map_or(Value::Null, Value::from),
            };
            let Value::Array(all) = json(&q).await else { return Vec::new() };
            let mut out = Vec::new();
            for (n, mut e) in all.into_iter().enumerate().filter(|(n, e)| e["model"].is_string() && o.n.is_none_or(|one| one == *n)) {
                if let Some(e) = e.as_object_mut() {
                    for k in ["textures", "portrait_textures", "swaps", "paths"] {
                        e.remove(k);
                    }
                }
                e["closed"] = json!(crate::closed::is(e["model"].as_str().unwrap_or("")).await);
                (e["post"], e["n"], e["title"], e["author"]) = (json!(id.to_hex()), json!(n), json!(q.get_str("title").ok()), author.clone());
                out.push(e);
            }
            out
        })
        .buffered(4)
        .collect()
        .await;
    Value::Array(list.concat())
}

/// The posts that show the models of the post `id` with their own, newest
/// first: `[{id, title}]`.
pub async fn shown_in(id: ObjectId) -> Value {
    use futures_util::TryStreamExt;
    let Some(db) = crate::db() else { return json!([]) };
    let list: Vec<Document> = match db.collection::<Document>("post").find(doc! { "others.post": id, "deleted": { "$exists": false } }).projection(doc! { "title": 1 }).sort(doc! { "_id": -1 }).limit(50).await {
        Ok(cur) => cur.try_collect().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    json!(list.iter().map(|p| json!({ "id": p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default(), "title": p.get_str("title").ok() })).collect::<Vec<_>>())
}

/// A post's elements for its page: each as it is, and what its models
/// wear (`textures`, `portrait_textures`: assets.rs `textures_of`); its
/// `preview` (previews.rs) as it's worn here, the model's own or its
/// look's (looks.rs; `look`: whose it is, the model's key or the look's).
pub async fn json(p: &Document) -> Value {
    use futures_util::StreamExt;
    let list = of_post(p);
    let turns: Vec<i32> = list.iter().map(|b| b.model.as_deref().map_or(0, |m| b.turn.as_deref().and_then(turn_of).unwrap_or_else(|| turn_in(&list, m)))).collect();
    let plays: Vec<Option<Vec<u32>>> = list.iter().map(|b| b.play.as_deref().and_then(play_of).or_else(|| play_in(&list, b.model.as_deref()?))).collect();
    // Each one's model as it's worn, by what its preview is kept.
    let mut usually: std::collections::HashMap<String, Vec<Slot>> = Default::default();
    let mut worn = Vec::new();
    for b in &list {
        let Some((key, slots)) = dressed(b, false).await else {
            worn.push((None, Vec::new()));
            continue;
        };
        if !usually.contains_key(&key) {
            usually.insert(key.clone(), usual(&key).await);
        }
        worn.push((crate::looks::drawn_as(&key, &slots, &usually[&key]), slots));
    }
    let keys: Vec<String> = worn.iter().filter_map(|(k, _)| k.clone()).collect();
    let made = crate::previews::of(&keys).await;
    let stills: Vec<Bson> = made.values().map(|(still, _)| Bson::String(still.clone())).collect();
    let stills = crate::files::json_of(&stills).await;
    let (made, stills) = (&made, &stills);
    // (A set of trees in their seasons is 150: several at a time.)
    let out: Vec<Value> = futures_util::stream::iter(list.into_iter().zip(worn).zip(turns).zip(plays)).map(|(((b, (look, slots)), turn), play)| async move {
        let mut v = json!({ "name": b.name, "model": b.model, "portrait": b.portrait, "icon": b.icon, "at": b.at, "slot": b.slot });
        if let Some((path, n)) = b.set.as_deref().and_then(set_of) {
            v["set"] = json!({ "path": path, "variations": n });
        }
        if turn != 0 {
            v["turn"] = json!(turn);
        }
        if let Some(play) = play {
            v["play"] = json!(play);
        }
        if b.model.is_some() {
            v["textures"] = json!(crate::assets::textures_of(&slots).await);
        }
        if let Some((_, slots)) = dressed(&b, true).await {
            v["portrait_textures"] = json!(crate::assets::textures_of(&slots).await);
        }
        if let Some(look) = look {
            if let Some((still, _)) = made.get(&look) {
                v["preview"] = stills.iter().find(|f| f["id"].as_str() == Some(still)).map_or(Value::Null, |f| f["url"].clone());
            }
            v["look"] = json!(look);
        }
        if let Some(k) = &b.icon {
            v["icon_picture"] = json!(crate::assets::texture_url(k).await);
        }
        let mut swaps = Vec::new();
        for (from, to) in &b.swaps {
            swaps.push(json!({ "from": from, "to": to, "picture": crate::assets::texture_url(to).await }));
        }
        let mut paths = Vec::new();
        for (path, key) in &b.paths {
            paths.push(json!({ "path": path, "key": key, "picture": crate::assets::texture_url(key).await }));
        }
        (v["swaps"], v["paths"]) = (json!(swaps), json!(paths));
        v
    }).buffered(8).collect().await;
    json!(out)
}

#[cfg(test)]
#[path = "elements.test.rs"]
mod tests;
