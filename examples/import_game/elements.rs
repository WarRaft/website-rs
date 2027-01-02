//! The game's models put together as elements of the store (README
//! "Asset store", "The game's posts"; examples/import_game): a model with its
//! portrait, its icon and the textures only it has, one post. Files known
//! by what they are (their keys): the same model at several paths is one
//! element, each way it's dressed a variant (a section of its `<model>`).
//! So are models the same but for the name inside and the textures (the
//! two villagers: the first's model in the other's texture), and the looks
//! the destructables' table gives one (a tree's seasons: `texFile`).
//! The variations of one thing of the tables (`numVar`: ten trees of a
//! wall, their dead and lightweight ones) are one element too: a set ([`join`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::game_data::{Info, Look};

/// A model of the game as it's read.
pub struct Model {
    /// Its path in the game.
    pub path: String,
    /// Its key (its bytes without the paths they name).
    pub key: String,
    /// The same without its name too ([`nameless`]).
    pub twin: String,
    /// The replaceable textures it has (11 a cliff's, 31 a tree's).
    pub replaceable: Vec<u32>,
    /// Its places (`0`, `e0`): the path each names.
    pub slots: Vec<(String, String)>,
}

/// One way an element is dressed.
#[derive(Debug, Clone, Default)]
pub struct Variant {
    pub name: String,
    /// Paths (lowercase).
    pub model: String,
    pub portrait: Option<String>,
    pub icon: Option<String>,
    /// The paths that are just the same (the model's again).
    pub same: Vec<String>,
    /// Another model's paths, the same but for its name and textures: this
    /// one's model in `swaps` (texture, by which) is it.
    pub alike: Vec<String>,
    pub swaps: Vec<(String, String)>,
    /// Its replaceable texture (`texID`, `texFile`).
    pub replaced: Option<(u32, String)>,
    /// The set it's of: what its variations' paths begin with, how many they are.
    pub set: Option<(String, usize)>,
}

/// A model's bytes with its name blanked (`MODL`'s first 80).
pub fn nameless(b: &[u8]) -> Vec<u8> {
    let mut b = b.to_vec();
    let mut at = 4;
    while at + 8 <= b.len() {
        let len = u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]) as usize;
        if &b[at..at + 4] == b"MODL" {
            let end = (at + 8 + len.min(80)).min(b.len());
            b[at + 8..end].fill(0);
            break;
        }
        at += 8 + len;
    }
    b
}

#[derive(Debug)]
pub struct Element {
    /// Its first model's path (lowercase): what it's known by here.
    pub path: String,
    pub variants: Vec<Variant>,
    /// The textures only it has, icons too (lowercase paths), each once.
    pub own: Vec<String>,
}

/// A post's files at most (the site's: files.rs, `POST_FILES`).
const FILES: usize = 300;

/// The portraits whose model isn't there by their name, nor in a table: whose they are.
const PORTRAITS: [(&str, &str); 1] = [("units\\undead\\herolichcin\\herolich_v1_portrait.mdx", "units\\undead\\herolichcin\\herolichcin_v1.mdx")];

/// `x_portrait.mdx`: `x.mdx`, if it's there (a variation's, its).
fn portrayed(path: &str, all: &BTreeSet<&str>) -> Option<String> {
    let base = path.strip_suffix("_portrait.mdx")?;
    let by_hand = PORTRAITS.iter().find(|(p, _)| *p == path).map(|(_, m)| m.to_string());
    by_hand.or_else(|| Some(format!("{base}.mdx"))).filter(|m| all.contains(m.as_str()))
}

/// The elements of `models`; `given` the portraits a table gives (a model: its); `looks` the destructables'; `sets` the tables' things of several variations; `key_of` a texture's key by its path (lowercase; none: not in the game).
pub fn elements(models: &[Model], infos: &HashMap<String, Info>, looks_of: &HashMap<String, Vec<Look>>, given: &BTreeMap<String, String>, sets: &BTreeMap<String, usize>, key_of: &dyn Fn(&str) -> Option<String>) -> Vec<Element> {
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
    let mut twins: HashMap<&str, usize> = HashMap::new(); // without its name
    // `a` is `b` in other textures: which by which (none: it isn't).
    let differ = |a: &str, b: &str| -> Option<Vec<(String, String)>> {
        let (a, b) = (by_path[a], by_path[b]);
        if a.twin != b.twin {
            return None;
        }
        let mut out = Vec::new();
        for ((_, x), (slot, y)) in a.slots.iter().zip(&b.slots) {
            let (x, y) = (x.to_lowercase(), y.to_lowercase());
            match (key_of(&x), key_of(&y)) {
                (x, y) if x == y => {}
                (Some(_), Some(_)) if !slot.starts_with('e') => out.push((x, y)),
                _ => return None,
            }
        }
        Some(out)
    };
    // (`VillagerMan\\` before `VillagerMan1\\`: the plain one is the post's.)
    let mut order: Vec<&String> = lower.iter().filter(|p| !taken.contains(p)).collect();
    order.sort_by_key(|p| p.replace('\\', "\u{1}"));
    for path in order {
        let m = by_path[path.as_str()];
        let portrait = portraits.get(path).cloned();
        let info = infos.get(path);
        let icon = info.and_then(|i| i.icon.clone()).filter(|i| key_of(i).is_some());
        let name = info.map(|i| i.title.clone()).unwrap_or_else(|| stem(&m.path).to_string());
        let v = Variant { name, model: path.clone(), portrait, icon, ..Default::default() };
        let Some(&n) = at.get(m.key.as_str()) else {
            // The same but for its name: that one's model in its textures.
            if let Some(&n) = twins.get(m.twin.as_str())
                && let Some(t) = twin(&out[n].variants[0], &v, &differ, key_of)
            {
                let as_is = |o: &Variant| (o.swaps.iter().filter_map(|(a, b)| Some((key_of(a)?, key_of(b)?))).collect::<Vec<_>>(), o.portrait.clone(), o.icon.as_deref().and_then(key_of));
                match out[n].variants.iter_mut().find(|o| o.model == t.model && as_is(o) == as_is(&t)) {
                    Some(o) => o.alike.extend(t.alike),
                    None => out[n].variants.push(t),
                }
                continue;
            }
            at.insert(&m.key, out.len());
            twins.entry(&m.twin).or_insert(out.len());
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
    // The looks the table gives a model: each a variant.
    for e in &mut out {
        let first = e.variants[0].clone();
        let Some(looks) = looks_of.get(&first.model) else { continue };
        let looks: Vec<&Look> = looks.iter().filter(|l| by_path[first.model.as_str()].replaceable.contains(&l.id) && key_of(&l.texture).is_some()).collect();
        // (`Fall Tree Wall 1 (dead)`: each look's name, its number kept.)
        let number = looks.iter().find_map(|l| first.name.strip_prefix(l.name.as_str())).unwrap_or("").to_string();
        let each = looks.iter().enumerate().map(|(i, l)| Variant {
            name: format!("{}{number}", l.name),
            replaced: Some((l.id, l.texture.clone())),
            same: if i == 0 { first.same.clone() } else { Vec::new() },
            alike: if i == 0 { first.alike.clone() } else { Vec::new() },
            ..first.clone()
        });
        if !looks.is_empty() {
            e.variants.splice(0..1, each.collect::<Vec<_>>());
        }
    }
    let mut out = join(out, sets);
    // A texture one element has (by its key, whatever its paths): its own.
    let mut users: HashMap<String, BTreeSet<usize>> = HashMap::new();
    let mut named: Vec<Vec<String>> = Vec::new();
    for (n, e) in out.iter().enumerate() {
        let mut list: Vec<String> = Vec::new();
        for v in &e.variants {
            for m in std::iter::once(&v.model).chain(&v.portrait).chain(&v.same).chain(&v.alike) {
                list.extend(by_path[m.as_str()].slots.iter().filter(|(s, _)| !s.starts_with('e')).map(|(_, p)| p.to_lowercase()));
            }
            list.extend(v.replaced.iter().map(|(_, p)| p.clone()));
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
        let models = e.variants.iter().flat_map(|v| std::iter::once(&v.model).chain(&v.portrait)).collect::<BTreeSet<_>>().len();
        e.own = list.into_iter().filter(|p| key_of(p).is_some_and(|k| users[&k].len() == 1)).collect();
        // (More than a post has: each its own post.)
        if models + e.own.len() > FILES {
            e.own.clear();
        }
    }
    out
}

/// The set a path is of, its place there: `lordaerontree3`, `…3d` (dead),
/// `…3s` (its lightweight model): those living first, each by its number.
fn of_set(path: &str, sets: &BTreeMap<String, usize>) -> Option<(String, usize, (usize, usize))> {
    let p = path.strip_suffix(".mdx")?;
    let (p, kind) = match p.strip_suffix('d').map(|p| (p, 1)).or(p.strip_suffix('s').map(|p| (p, 2))) {
        Some((q, k)) if q.ends_with(|c: char| c.is_ascii_digit()) => (q, k),
        _ => (p, 0),
    };
    // (One digit: ten variations are the most the game has.)
    let n = p.chars().last()?.to_digit(10)? as usize;
    let base = &p[..p.len() - 1];
    sets.get(base).filter(|most| n < **most).map(|most| (base.to_string(), *most, (kind, n)))
}

/// The elements that are variations of one thing put together, in its
/// order; two things that share one (the same rocks in two tilesets) are
/// one element, each model in all its looks.
fn join(elements: Vec<Element>, sets: &BTreeMap<String, usize>) -> Vec<Element> {
    let paths = |v: &Variant| std::iter::once(v.model.clone()).chain(v.same.clone()).chain(v.alike.clone()).collect::<Vec<_>>();
    // Each set's: the first set it's joined with.
    let mut to: BTreeMap<String, String> = BTreeMap::new();
    fn root(to: &BTreeMap<String, String>, s: &str) -> String {
        let mut s = s.to_string();
        while let Some(n) = to.get(&s).filter(|n| **n != s) {
            s = n.clone();
        }
        s
    }
    let mut of: Vec<Option<String>> = Vec::new();
    for e in &elements {
        let mine: BTreeSet<String> = e.variants.iter().flat_map(&paths).filter_map(|p| Some(of_set(&p, sets)?.0)).collect();
        let first = mine.first().map(|s| root(&to, s));
        for s in &mine {
            let (a, b) = (root(&to, s), first.clone().unwrap());
            let (a, b) = if a < b { (b, a) } else { (a, b) };
            to.insert(a, b.clone());
            to.entry(b.clone()).or_insert(b);
        }
        of.push(first);
    }
    let mut out: Vec<Element> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut place: HashMap<usize, Vec<((usize, usize), Element)>> = HashMap::new();
    for (mut e, set) in elements.into_iter().zip(of) {
        let Some(set) = set.map(|s| root(&to, &s)) else {
            out.push(e);
            continue;
        };
        // (Each look by the thing it's of: its twin's path, else its own.)
        let mut order = (usize::MAX, usize::MAX);
        for v in &mut e.variants {
            let own = if v.swaps.is_empty() { paths(v) } else { v.alike.clone() };
            if let Some((base, n, o)) = own.iter().find_map(|p| of_set(p, sets)) {
                v.set = Some((base, n));
                order = order.min(o);
            }
        }
        let n = *at.entry(set).or_insert_with(|| {
            out.push(Element { path: e.path.clone(), variants: Vec::new(), own: Vec::new() });
            out.len() - 1
        });
        place.entry(n).or_default().push((order, e));
    }
    for (n, mut list) in place {
        list.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
        out[n].path = list[0].1.path.clone();
        out[n].variants = list.into_iter().flat_map(|(_, e)| e.variants).collect();
    }
    out
}

/// `v` as the variant `base`'s model in other textures, if it's the same
/// but for them (`differ`) and its portrait is too, or wears none of those.
fn twin(base: &Variant, v: &Variant, differ: &dyn Fn(&str, &str) -> Option<Vec<(String, String)>>, key_of: &dyn Fn(&str) -> Option<String>) -> Option<Variant> {
    let mut swaps = differ(&base.model, &v.model)?;
    let mut alike = vec![v.model.clone()];
    let mut portrait = v.portrait.clone();
    if let (Some(b), Some(p)) = (&base.portrait, &v.portrait)
        && b != p
    {
        // (One of its own: its post's alone, two portraits to tell apart.)
        swaps.extend(differ(b, p)?);
        alike.push(p.clone());
        portrait = Some(b.clone());
    }
    let mut by: BTreeMap<String, String> = BTreeMap::new();
    for (a, b) in &swaps {
        let to = key_of(b)?;
        if *by.entry(key_of(a)?).or_insert_with(|| to.clone()) != to {
            return None;
        }
    }
    let mut seen = BTreeSet::new();
    swaps.retain(|(a, _)| seen.insert(key_of(a)));
    Some(Variant { name: v.name.clone(), model: base.model.clone(), portrait, icon: v.icon.clone(), alike, swaps, ..Default::default() })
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
        Model { path: path.into(), key: key.into(), twin: key.trim_end_matches('1').into(), replaceable: if key == "t" { vec![31] } else { Vec::new() }, slots: slots.iter().enumerate().map(|(i, p)| (i.to_string(), p.to_string())).collect() }
    }

    /// One but for the name inside (`v`, `v1`): the first's model in the
    /// other's texture; a tree's looks by the table.
    #[test]
    fn twins_and_looks() {
        let models = [
            model("Units\\V\\V.mdx", "v", &["Units\\V\\V.blp", "Textures\\Gutz.blp"]),
            model("Units\\V\\V_Portrait.mdx", "vp", &["Units\\V\\V.blp"]),
            model("Units\\V1\\V1.mdx", "v1", &["Units\\V1\\V1.blp", "Textures\\Gutz.blp"]),
            model("Units\\V1\\V1_Portrait.mdx", "vp1", &["Units\\V1\\V1.blp"]),
            model("Doodads\\Tree0.mdx", "t", &[]),
        ];
        let look = |n: &str| Look { name: n.into(), id: 31, texture: format!("{}.blp", n.to_lowercase()) };
        let looks = HashMap::from([("doodads\\tree0.mdx".to_string(), vec![look("Fall"), look("Snow")])]);
        let e = elements(&models, &HashMap::new(), &looks, &BTreeMap::new(), &BTreeMap::new(), &|p| Some(p.to_string()));
        assert_eq!(e.len(), 2);
        let v = &e[1].variants[1];
        assert_eq!((v.model.as_str(), v.portrait.as_deref()), ("units\\v\\v.mdx", Some("units\\v\\v_portrait.mdx")));
        assert_eq!(v.swaps, [("units\\v\\v.blp".to_string(), "units\\v1\\v1.blp".to_string())]);
        assert_eq!(v.alike, ["units\\v1\\v1.mdx", "units\\v1\\v1_portrait.mdx"]);
        assert_eq!(e[0].variants.iter().map(|v| (v.name.as_str(), v.replaced.clone().unwrap().1)).collect::<Vec<_>>(), [("Fall", "fall.blp".to_string()), ("Snow", "snow.blp".to_string())]);
    }

    /// A tree's variations, its lightweight ones after them, one element; the same
    /// rock in two tilesets joins their sets; others stay.
    #[test]
    fn sets() {
        let models = [
            model("D\\Tree0.mdx", "x0", &[]),
            model("D\\Tree0S.mdx", "x0s", &[]),
            model("D\\Tree1.mdx", "x1", &[]),
            model("D\\Tree2.mdx", "x2", &[]),
            model("D\\RockA0.mdx", "r0", &["a.blp"]),
            model("D\\RockA1.mdx", "ra", &["a.blp"]),
            model("D\\RockB0.mdx", "r0", &["b.blp"]),
            model("D\\RockB1.mdx", "rb", &["b.blp"]),
        ];
        let sets = BTreeMap::from([("d\\tree", 2), ("d\\rocka", 2), ("d\\rockb", 2)].map(|(s, n)| (s.to_string(), n)));
        let e = elements(&models, &HashMap::new(), &HashMap::new(), &BTreeMap::new(), &sets, &|p| Some(p.to_string()));
        let mut all: Vec<Vec<(&str, Option<&str>)>> = e.iter().map(|e| e.variants.iter().map(|v| (v.same.first().or(v.alike.first()).unwrap_or(&v.model).as_str(), v.set.as_ref().map(|s| s.0.as_str()))).collect()).collect();
        all.sort();
        assert_eq!(all, [
            vec![("d\\rocka0.mdx", Some("d\\rocka")), ("d\\rockb0.mdx", Some("d\\rockb")), ("d\\rocka1.mdx", Some("d\\rocka")), ("d\\rockb1.mdx", Some("d\\rockb"))],
            vec![("d\\tree0.mdx", Some("d\\tree")), ("d\\tree1.mdx", Some("d\\tree")), ("d\\tree0s.mdx", Some("d\\tree"))],
            // (More than the table says: by itself.)
            vec![("d\\tree2.mdx", None)],
        ]);
        assert!(e.iter().any(|e| e.own == ["a.blp", "b.blp"]));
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
        let e = elements(&models, &HashMap::new(), &HashMap::new(), &given, &BTreeMap::new(), &key);
        assert_eq!(e.len(), 3);
        assert_eq!(e[2].variants.iter().map(|v| (v.name.as_str(), v.portrait.as_deref())).collect::<Vec<_>>(), [("A", Some("units\\a\\a_portrait.mdx")), ("B", None)]);
        assert_eq!(e[2].variants[1].same, ["units\\c\\c.mdx"]);
        assert_eq!(e[2].own, ["units\\a\\a.blp", "units\\b\\b.blp"]);
        assert!(e[0].own.is_empty() && e[0].variants[0].portrait.is_some());
        assert!( e[0].variants[0].portrait == e[1].variants[0].portrait && e[0].variants[0].portrait.is_some());
    }
}
