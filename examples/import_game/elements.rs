//! The game's models put together as elements of the store (README
//! "Asset store", "The game's posts"; examples/import_game): a model with its
//! portrait, its icon and the textures only it has, one post. Files known
//! by what they are (their keys): the same model at several paths is one
//! element, each way it's dressed a variant (a section of `settings.bni`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::game_data::Info;

/// A model of the game as it's read.
pub struct Model {
    /// Its path in the game.
    pub path: String,
    /// Its key (its bytes without the paths they name).
    pub key: String,
    /// Its places (`0`, `e0`): the path each names.
    pub slots: Vec<(String, String)>,
}

/// One way an element is dressed.
#[derive(Debug, Clone)]
pub struct Variant {
    pub name: String,
    /// Paths (lowercase).
    pub model: String,
    pub portrait: Option<String>,
    pub icon: Option<String>,
    /// The paths that are just the same (the model's again).
    pub same: Vec<String>,
}

#[derive(Debug)]
pub struct Element {
    /// Its first model's path (lowercase): what it's known by here.
    pub path: String,
    pub variants: Vec<Variant>,
    /// The textures only it has, icons too (lowercase paths), each once.
    pub own: Vec<String>,
}

/// A post's files at most (the site's).
const FILES: usize = 10;

/// The portraits whose model isn't there by their name, nor in a table: whose they are.
const PORTRAITS: [(&str, &str); 1] = [("units\\undead\\herolichcin\\herolich_v1_portrait.mdx", "units\\undead\\herolichcin\\herolichcin_v1.mdx")];

/// `x_portrait.mdx`: `x.mdx`, if it's there (a variation's, its).
fn portrayed(path: &str, all: &BTreeSet<&str>) -> Option<String> {
    let base = path.strip_suffix("_portrait.mdx")?;
    let by_hand = PORTRAITS.iter().find(|(p, _)| *p == path).map(|(_, m)| m.to_string());
    by_hand.or_else(|| Some(format!("{base}.mdx"))).filter(|m| all.contains(m.as_str()))
}

/// The elements of `models`; `given` the portraits a table gives (a model: its); `key_of` a texture's key by its path (lowercase; none: not in the game).
pub fn elements(models: &[Model], infos: &HashMap<String, Info>, given: &BTreeMap<String, String>, key_of: &dyn Fn(&str) -> Option<String>) -> Vec<Element> {
    let lower: Vec<String> = models.iter().map(|m| m.path.to_lowercase()).collect();
    let all: BTreeSet<&str> = lower.iter().map(String::as_str).collect();
    let by_path: HashMap<&str, &Model> = lower.iter().map(String::as_str).zip(models).collect();
    let mut portraits: BTreeMap<String, String> = lower.iter().filter_map(|p| Some((portrayed(p, &all)?, p.clone()))).collect();
    for (m, p) in given.iter().filter(|(m, p)| m != p && all.contains(m.as_str()) && all.contains(p.as_str())) {
        portraits.entry(m.clone()).or_insert_with(|| p.clone());
    }
    // (A thing's own model may be another's portrait: an element all the same.)
    let taken: BTreeSet<&String> = portraits.values().filter(|p| p.ends_with("_portrait.mdx")).collect();
    // What it wears, by keys: two the same are one.
    let worn = |path: &str| -> Vec<(String, Option<String>)> { by_path[path].slots.iter().map(|(s, p)| (s.clone(), key_of(&p.to_lowercase()))).collect() };
    let mut out: Vec<Element> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new(); // a model's key: its element
    for path in lower.iter().filter(|p| !taken.contains(p)) {
        let m = by_path[path.as_str()];
        let portrait = portraits.get(path).cloned();
        let info = infos.get(path);
        let icon = info.and_then(|i| i.icon.clone()).filter(|i| key_of(i).is_some());
        let name = info.map(|i| i.title.clone()).unwrap_or_else(|| stem(&m.path).to_string());
        let v = Variant { name, model: path.clone(), portrait, icon, same: Vec::new() };
        let Some(&n) = at.get(m.key.as_str()) else {
            at.insert(&m.key, out.len());
            out.push(Element { path: path.clone(), variants: vec![v], own: Vec::new() });
            continue;
        };
        let looks = |v: &Variant| (worn(&v.model), v.portrait.as_ref().map(|p| (by_path[p.as_str()].key.clone(), worn(p))), v.icon.as_deref().and_then(key_of));
        match out[n].variants.iter_mut().find(|o| looks(o) == looks(&v)) {
            Some(o) => {
                o.same.push(v.model);
                o.same.extend(v.portrait);
            }
            None => out[n].variants.push(v),
        }
    }
    // A texture one element has (by its key, whatever its paths): its own.
    let mut users: HashMap<String, BTreeSet<usize>> = HashMap::new();
    let mut named: Vec<Vec<String>> = Vec::new();
    for (n, e) in out.iter().enumerate() {
        let mut list: Vec<String> = Vec::new();
        for v in &e.variants {
            for m in std::iter::once(&v.model).chain(&v.portrait).chain(v.same.iter()) {
                list.extend(by_path[m.as_str()].slots.iter().filter(|(s, _)| !s.starts_with('e')).map(|(_, p)| p.to_lowercase()));
            }
            list.extend(v.icon.clone());
        }
        let mut seen = BTreeSet::new();
        list.retain(|p| key_of(p).is_some_and(|k| {
            users.entry(k.clone()).or_default().insert(n);
            seen.insert(k)
        }));
        named.push(list);
    }
    for (e, list) in out.iter_mut().zip(named) {
        let models = e.variants.iter().map(|v| 1 + v.portrait.is_some() as usize).sum::<usize>();
        e.own = list.into_iter().filter(|p| key_of(p).is_some_and(|k| users[&k].len() == 1)).collect();
        // (A cinematic's hundred: more than a post has, each its own post.)
        if models + e.own.len() > FILES {
            e.own.clear();
        }
    }
    out
}

/// A path's file without its extension.
pub fn stem(path: &str) -> &str {
    let f = path.rsplit('\\').next().unwrap_or(path);
    f.rsplit_once('.').map_or(f, |(s, _)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(path: &str, key: &str, slots: &[&str]) -> Model {
        Model { path: path.into(), key: key.into(), slots: slots.iter().enumerate().map(|(i, p)| (i.to_string(), p.to_string())).collect() }
    }

    #[test]
    fn put_together() {
        let models = [
            model("Units\\A\\A.mdx", "a", &["Units\\A\\A.blp", "Textures\\Glow.blp"]),
            model("Units\\A\\A_Portrait.mdx", "ap", &["units\\a\\a.blp"]),
            // The same in another texture: a variant; with the same: the same.
            model("Units\\B\\B.mdx", "a", &["Units\\B\\B.blp", "Textures\\Glow.blp"]),
            model("Units\\C\\C.mdx", "a", &["Units\\C\\Copy of B.blp", "Textures\\Glow.blp"]),
            model("Doodads\\Gate.mdx", "g", &["Textures\\Glow.blp", "Gone.blp"]),
            model("Doodads\\Gate45.mdx", "g45", &["Textures\\Glow.blp"]),
            model("Doodads\\Portraits\\Gate_Portrait.mdx", "gp", &[]),
        ];
        let key = |p: &str| match p {
            "gone.blp" => None,
            "units\\c\\copy of b.blp" => Some("units\\b\\b.blp".to_string()),
            p => Some(p.to_string()),
        };
        let mut given = BTreeMap::from(["doodads\\gate.mdx", "doodads\\gate45.mdx"].map(|m| (m.to_string(), "doodads\\portraits\\gate_portrait.mdx".to_string())));
        // Its own portrait (the tables say so of some): an element, of no portrait.
        given.insert("units\\c\\c.mdx".into(), "units\\c\\c.mdx".into());
        let e = elements(&models, &HashMap::new(), &given, &key);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].variants.iter().map(|v| (v.name.as_str(), v.portrait.as_deref())).collect::<Vec<_>>(), [("A", Some("units\\a\\a_portrait.mdx")), ("B", None)]);
        assert_eq!(e[0].variants[1].same, ["units\\c\\c.mdx"]);
        assert_eq!(e[0].own, ["units\\a\\a.blp", "units\\b\\b.blp"]);
        assert!(e[1].own.is_empty() && e[1].variants[0].portrait == e[2].variants[0].portrait && e[1].variants[0].portrait.is_some());
    }
}
