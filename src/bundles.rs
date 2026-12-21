//! A post's `<bundle>`s (README "Asset store", "Bundles"): what its files
//! are for, so the post is an element of the store. Its text a line a
//! thing, `what = which`, `which` an asset's key (the SHA-256 the file's
//! record gives, `asset`):
//!
//! ```text
//! <bundle>
//! name = Runic Witch
//! model = 8343…
//! 0 = 028f…
//! 1 = ?Clouds8x8.blp
//! portrait = acaa…
//! portrait.0 = 028f…
//! icon = 5d20…
//! </bundle>
//! ```
//!
//! - `name`: the variant's (none: the post's title);
//! - `model`, `portrait`, `icon`;
//! - a place in the model (assets.rs [`Slot`]): `0`, `e0`, a portrait's
//!   `portrait.0`, an emitter's model's own `e0.0`; `?name` one that's
//!   missing, by the name the model asks for;
//! - a texture's key: another instead of it, wherever it is (a skin: a
//!   `model` as it's dressed elsewhere, these textures for those);
//! - a path in the game (`UI\Console\Human\…\X.blp`): a set's.
//!
//! The post's text is all there is of it: kept beside it in the post
//! (`bundles`, `bundle_keys`) only to be found. Read by posts.rs on every
//! write, refused with what's wrong (a key that isn't an asset's, a place
//! the model hasn't, one left out).

use mongodb::bson::{Bson, Document, doc};
use serde_json::{Value, json};

use crate::assets::Slot;

/// The most bundles a post has, the most lines one has.
const BUNDLES_MAX: usize = 100;
const LINES_MAX: usize = 2000;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Bundle {
    pub name: Option<String>,
    pub model: Option<String>,
    pub portrait: Option<String>,
    pub icon: Option<String>,
    /// The places filled, as written (`portrait.0`), in their order.
    pub slots: Vec<Slot>,
    /// A texture instead of a texture: (which, by which).
    pub swaps: Vec<(String, String)>,
    /// A set's: (the path in the game, the texture).
    pub paths: Vec<(String, String)>,
}

/// Whether it's a place: `0`, `e0`, any after `portrait.`, `e0.`.
fn is_place(s: &str) -> bool {
    let n = |p: &str| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit());
    let mut parts: Vec<&str> = s.split('.').collect();
    let last = parts.pop().unwrap_or("");
    let inner = |p: &&str| p.strip_prefix('e').is_some_and(n);
    let first = parts.first() == Some(&"portrait");
    parts.iter().skip(first as usize).all(inner) && (n(last) || inner(&last))
}

impl Bundle {
    /// A `<bundle>`'s content read.
    pub fn parse(text: &str) -> Result<Bundle, String> {
        let mut b = Bundle::default();
        if text.lines().count() > LINES_MAX {
            return Err(format!("<bundle>: {LINES_MAX} lines at most"));
        }
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let bad = |why: &str| Err(format!("<bundle>: `{line}`: {why}"));
            let Some((what, which)) = line.split_once('=').map(|(a, b)| (a.trim(), b.trim())) else { return bad("a line is `what = which`") };
            if what == "name" {
                if b.name.is_some() {
                    return bad("one name");
                }
                if which.is_empty() || which.chars().count() > 200 {
                    return bad("a name up to 200 characters");
                }
                b.name = Some(which.into());
                continue;
            }
            let key = which.to_ascii_lowercase();
            let key = crate::files::is_sha(&key).then_some(key);
            if is_place(what) {
                if b.slots.iter().any(|s| s.slot == what) {
                    return bad("this place twice");
                }
                let missing = which.strip_prefix('?').map(str::trim);
                if key.is_none() && missing.is_none() {
                    return bad("an asset's key (64 hex digits), or ?name for one that's missing");
                }
                b.slots.push(Slot { slot: what.into(), name: missing.unwrap_or("").into(), key });
                continue;
            }
            let Some(key) = key else { return bad("an asset's key (64 hex digits)") };
            let of = what.to_ascii_lowercase();
            if let Some(slot) = match what {
                "model" => Some(&mut b.model),
                "portrait" => Some(&mut b.portrait),
                "icon" => Some(&mut b.icon),
                _ => None,
            } {
                if slot.is_some() {
                    return bad("given twice");
                }
                *slot = Some(key);
            } else if crate::files::is_sha(&of) {
                if b.swaps.iter().any(|(a, _)| *a == of) {
                    return bad("this texture twice");
                }
                b.swaps.push((of, key));
            } else if what.contains(['\\', '/']) {
                let path = what.replace('/', "\\");
                let Ok(k) = crate::assets::path_key(&path) else { return bad("a path in the game with its extension (.blp .tga)") };
                if b.paths.iter().any(|(p, _)| crate::assets::path_key(p).as_deref() == Ok(&k)) {
                    return bad("this path twice");
                }
                b.paths.push((path, key));
            } else {
                return bad("not name, model, portrait, icon, a place (0, e0, portrait.0), a texture's key or a path in the game");
            }
        }
        if b.model.is_none() {
            if !b.slots.is_empty() || !b.swaps.is_empty() || b.portrait.is_some() {
                return Err("<bundle>: places, replaced textures and a portrait are a model's: `model = …`".into());
            }
            if b.paths.is_empty() && b.icon.is_none() {
                return Err("<bundle>: nothing in it (a model, or paths in the game)".into());
            }
        } else if !b.paths.is_empty() {
            return Err("<bundle>: a model or a set of paths in the game, not both".into());
        }
        if b.portrait.is_none() && b.slots.iter().any(|s| s.slot.starts_with("portrait.")) {
            return Err("<bundle>: the portrait's places, but no `portrait = …`".into());
        }
        Ok(b)
    }

    /// As it's written.
    pub fn text(&self) -> String {
        let mut out = String::from("<bundle>\n");
        let mut line = |a: &str, b: &str| out.push_str(&format!("{a} = {b}\n"));
        if let Some(n) = &self.name {
            line("name", n);
        }
        let slot = |s: &Slot| s.key.clone().unwrap_or_else(|| format!("?{}", s.name));
        if let Some(m) = &self.model {
            line("model", m);
        }
        self.slots.iter().filter(|s| !s.slot.starts_with("portrait.")).for_each(|s| line(&s.slot, &slot(s)));
        if let Some(p) = &self.portrait {
            line("portrait", p);
        }
        self.slots.iter().filter(|s| s.slot.starts_with("portrait.")).for_each(|s| line(&s.slot, &slot(s)));
        if let Some(i) = &self.icon {
            line("icon", i);
        }
        self.swaps.iter().chain(&self.paths).for_each(|(a, b)| line(a, b));
        out.push_str("</bundle>");
        out
    }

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
    fn wear(&self, part: &str) -> Vec<Slot> {
        self.slots
            .iter()
            .filter(|s| !part.is_empty() || !s.slot.starts_with("portrait."))
            .filter_map(|s| Some(Slot { slot: s.slot.strip_prefix(part)?.into(), ..s.clone() }))
            .collect()
    }

    /// `slots` with its replaced textures replaced.
    fn swapped(&self, slots: Vec<Slot>) -> Vec<Slot> {
        slots.into_iter().map(|s| match s.key.as_ref().and_then(|k| self.swaps.iter().find(|(a, _)| a == k)) {
            // By the name of the place: what it stands for's in the game.
            Some((_, by)) => Slot { name: if s.name.is_empty() { s.key.as_deref().and_then(crate::game_files::path).unwrap_or("").into() } else { s.name.clone() }, key: Some(by.clone()), ..s },
            None => s,
        }).collect()
    }

    /// Its look with `skin` (textures instead of textures) over it, said
    /// the shortest: dressed as `usual` says, only what's replaced; else
    /// every place.
    pub fn look(&mut self, skin: &[(String, String)], usual: &[Slot]) {
        let keys = |l: &[Slot]| l.iter().map(|s| (s.slot.clone(), s.key.clone())).collect::<std::collections::BTreeSet<_>>();
        if keys(&self.wear("")) == keys(usual) {
            self.slots.clear();
        }
        // What's replaced already is replaced again by what it's worn as.
        for (from, to) in skin {
            let mut worn = false;
            for (_, by) in self.swaps.iter_mut().filter(|(_, by)| by == from) {
                (*by, worn) = (to.clone(), true);
            }
            if !worn && !self.swaps.iter().any(|(a, _)| a == from) {
                self.swaps.push((from.clone(), to.clone()));
            }
        }
        self.swaps.retain(|(a, b)| a != b);
        if !self.slots.is_empty() {
            self.slots = self.swapped(self.slots.clone());
            self.swaps.clear();
        }
    }

    fn doc(&self) -> Document {
        let mut d = doc! {};
        for (k, v) in [("name", &self.name), ("model", &self.model), ("portrait", &self.portrait), ("icon", &self.icon)] {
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

    fn of(d: &Document) -> Bundle {
        let s = |k: &str| d.get_str(k).ok().map(String::from);
        let pairs = |k: &str, a: &str, b: &str| -> Vec<(String, String)> { d.get_array(k).into_iter().flatten().filter_map(Bson::as_document).filter_map(|x| Some((x.get_str(a).ok()?.into(), x.get_str(b).ok()?.into()))).collect() };
        Bundle { name: s("name"), model: s("model"), portrait: s("portrait"), icon: s("icon"), slots: crate::assets::slots_of(d), swaps: pairs("swaps", "from", "to"), paths: pairs("paths", "path", "key") }
    }

    /// Whether the store has what it names, each what it should be, and a
    /// model dressed whole (or not at all: as it's dressed elsewhere).
    async fn check(&self) -> Result<(), String> {
        let mut records = std::collections::HashMap::new();
        for k in self.keys() {
            let r = match crate::assets::record(&k).await {
                Some(r) => Some(r),
                None => crate::assets::kind(&k).await.map(|kind| doc! { "kind": kind }),
            };
            let Some(r) = r else { return Err(format!("<bundle>: {k}: no such asset (a file uploaded as one: its `asset`)")) };
            records.insert(k, r);
        }
        let kind = |k: &String| records.get(k).and_then(|r| r.get_str("kind").ok()).unwrap_or("").to_string();
        let a = |k: &String, want: &str, what: &str| if kind(k) == want { Ok(()) } else { Err(format!("<bundle>: {what}: a {want}, and {k} is a {}", kind(k))) };
        for (k, what) in self.model.iter().map(|k| (k, "model")).chain(self.portrait.iter().map(|k| (k, "portrait"))) {
            a(k, "model", what)?;
        }
        if let Some(k) = &self.icon {
            a(k, "texture", "icon")?;
        }
        for (x, y) in &self.swaps {
            a(x, "texture", "a replaced texture")?;
            a(y, "texture", "a texture instead")?;
        }
        for (p, k) in &self.paths {
            a(k, if p.to_ascii_lowercase().ends_with(".mdx") || p.to_ascii_lowercase().ends_with(".mdl") { "model" } else { "texture" }, p)?;
        }
        // Each model's places: those it has, all of them.
        let mut models: Vec<(String, String)> = self.model.iter().map(|k| (String::new(), k.clone())).chain(self.portrait.iter().map(|k| ("portrait.".to_string(), k.clone()))).collect();
        let mut known = std::collections::HashSet::new();
        let mut at = 0;
        while at < models.len() {
            let (part, key) = models[at].clone();
            at += 1;
            let places: Vec<String> = records.get(&key).and_then(|r| r.get_array("places").ok()).into_iter().flatten().filter_map(Bson::as_str).map(|p| format!("{part}{p}")).collect();
            let said = self.slots.iter().any(|s| s.slot.starts_with(&part) && (!part.is_empty() || !s.slot.starts_with("portrait.")));
            for p in &places {
                known.insert(p.clone());
                match self.slots.iter().find(|s| s.slot == *p) {
                    None if said => return Err(format!("<bundle>: the place {p} isn't said (its texture, or ?name if it's missing)")),
                    Some(Slot { key: Some(k), .. }) => {
                        let emitter = p.rsplit('.').next().unwrap_or(p).starts_with('e');
                        a(k, if emitter { "model" } else { "texture" }, p)?;
                        if emitter {
                            models.push((format!("{p}."), k.clone()));
                        }
                    }
                    _ => {}
                }
            }
        }
        match self.slots.iter().find(|s| !known.contains(&s.slot)) {
            Some(s) => Err(format!("<bundle>: {}: no such place in the model", s.slot)),
            None => Ok(()),
        }
    }
}

/// A post's `<bundle>`s (`texts`) read and checked: its fields `bundles`
/// and `bundle_keys`.
pub async fn fields(texts: &[String]) -> Result<(Vec<Bson>, Vec<String>), String> {
    if texts.len() > BUNDLES_MAX {
        return Err(format!("up to {BUNDLES_MAX} <bundle>s"));
    }
    let (mut out, mut keys) = (Vec::new(), Vec::<String>::new());
    for t in texts {
        let b = Bundle::parse(t)?;
        b.check().await?;
        for k in b.keys() {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        out.push(Bson::Document(b.doc()));
    }
    Ok((out, keys))
}

/// A post's bundles (its `bundles`).
pub fn of_post(p: &Document) -> Vec<Bundle> {
    p.get_array("bundles").into_iter().flatten().filter_map(Bson::as_document).map(Bundle::of).collect()
}

/// What an upload of the model `key` is, as a bundle's text: offered to
/// its uploader for a post.
pub fn offered(key: &str, slots: &[Slot]) -> String {
    Bundle { model: Some(key.into()), slots: slots.to_vec(), ..Default::default() }.text()
}

/// What the model `key` wears where nothing else is said: the first
/// post's bundle that dresses it, else its first upload's (the game's
/// own before others').
pub async fn usual(key: &str) -> Vec<Slot> {
    let Some(db) = crate::db() else { return Vec::new() };
    let dressed = doc! { "bundles": { "$elemMatch": { "model": key, "slots.0": { "$exists": true } } }, "deleted": { "$exists": false } };
    if let Ok(Some(p)) = db.collection::<Document>("post").find_one(dressed).sort(doc! { "_id": 1 }).await
        && let Some(b) = of_post(&p).iter().find(|b| b.model.as_deref() == Some(key) && !b.slots.is_empty())
    {
        return b.swapped(b.wear(""));
    }
    uploaded(key).await
}

/// What the model `key` was uploaded in: the game's own first.
pub async fn uploaded(key: &str) -> Vec<Slot> {
    let Some(db) = crate::db() else { return Vec::new() };
    let uploads = doc! { "sha256": key, "as": "asset", "gone": { "$ne": true }, "uploading": { "$ne": true } };
    match db.collection::<Document>("file").find_one(uploads).sort(doc! { "game": -1, "created": 1 }).await {
        Ok(Some(f)) => crate::assets::slots_of(&f),
        _ => Vec::new(),
    }
}

/// The model the bundle `b` shows (its portrait, if asked) and all it
/// wears.
pub async fn dressed(b: &Bundle, portrait: bool) -> Option<(String, Vec<Slot>)> {
    let (key, part) = if portrait { (b.portrait.clone()?, "portrait.") } else { (b.model.clone()?, "") };
    let mut slots = b.wear(part);
    if slots.is_empty() {
        slots = usual(&key).await;
    }
    Some((key, b.swapped(slots)))
}

/// A post's bundles for its page: each as it's said, and what its models
/// wear (`textures`, `portrait_textures`: assets.rs `textures_of`); its
/// model's `preview` (previews.rs: drawn as it's usually worn, so not of
/// a bundle that wears it otherwise).
pub async fn json(p: &Document) -> Value {
    let mut out = Vec::new();
    let bundles = of_post(p);
    let models: Vec<String> = bundles.iter().filter_map(|b| b.model.clone()).collect();
    let made = crate::previews::of(&models).await;
    let stills: Vec<Bson> = made.values().map(|(still, _)| Bson::String(still.clone())).collect();
    let stills = crate::files::json_of(&stills).await;
    let worn = |slots: &[Slot]| slots.iter().map(|s| (s.slot.clone(), s.key.clone())).collect::<std::collections::BTreeMap<_, _>>();
    for b in bundles {
        let mut v = json!({ "name": b.name, "model": b.model, "portrait": b.portrait, "icon": b.icon });
        for (portrait, to) in [(false, "textures"), (true, "portrait_textures")] {
            if let Some((_, slots)) = dressed(&b, portrait).await {
                v[to] = json!(crate::assets::textures_of(&slots).await);
                if !portrait
                    && let Some((key, (still, _))) = b.model.as_ref().and_then(|k| made.get_key_value(k))
                    && worn(&slots) == worn(&usual(key).await)
                {
                    v["preview"] = stills.iter().find(|f| f["id"].as_str() == Some(still)).map_or(Value::Null, |f| f["url"].clone());
                }
            }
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
        out.push(v);
    }
    json!(out)
}

#[cfg(test)]
#[path = "bundles.test.rs"]
mod tests;
