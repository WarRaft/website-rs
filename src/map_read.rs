//! A map's models and textures read out of its archive (map_files.rs), in
//! a process of its own: `warraft read-map <map> <folder>`. Archives come
//! from anyone, many of them broken on purpose by a protector: one that
//! hangs, eats the memory or crashes takes this process with it, never
//! the site.
//!
//! Files without a name (a protected map's) are found from what the map
//! itself mentions (storm-rs `names`), and those left are known by what's
//! in them: a model and a BLP say so in their first bytes. What a model
//! asks for is looked for as the game does: in the map, then in the game.
//! Not there (a map's maker put it in another folder, a model came out of
//! another mod), it's the only file of that name, the map's or the
//! game's: the game itself wouldn't find it, who draws the model does.
//!
//! Into the folder go the bytes of each asset once, by its key, and
//! [`LIST`]: `{files, made, unread, lost}`. `files` each file of the map:
//! `{path, key, kind, game, slots, role, greyed}` (no `path`: its name
//! isn't known; `slots` a model's; `role`, `greyed`: [`Role`]); `made` each asset's record (assets.rs), its size
//! (the game's own too: the site has none of it but what's sent);
//! `unread` those that aren't what their names say; `lost` how many files
//! nobody knows what they are.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use mongodb::bson::{Bson, Document, doc};
use storm_rs::MpqArchive;

use crate::assets::{Made, Slot};

/// What was read, in the folder.
pub const LIST: &str = "list.bson";
/// The most files taken of a map, and their bytes.
const FILES_MAX: usize = 20_000;
const BYTES_MAX: u64 = 1024 * 1024 * 1024;
/// The longest path kept, in characters (Storm's own is 260).
const PATH_MAX: usize = 260;
/// How many of the unread are said.
const UNREAD_MAX: usize = 100;

/// What a file is by its first bytes, else by its name's extension (a
/// .tga has nothing to tell it by): the extension it's read as.
fn ext_of(path: Option<&str>, bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"MDLX") {
        return Some("mdx");
    }
    if bytes.starts_with(b"BLP") {
        return Some("blp");
    }
    if bytes.starts_with(b"DDS ") {
        return Some("dds");
    }
    match path?.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "tga" => Some("tga"),
        "mdl" => Some("mdl"),
        "mdx" => Some("mdx"),
        "blp" => Some("blp"),
        "dds" => Some("dds"),
        _ => None,
    }
}

/// Whether a file called so is looked into (one with no name: always);
/// not the map's own pictures (`war3mapMap.blp`, `war3mapPreview.tga`).
fn wanted(path: Option<&str>) -> bool {
    path.is_none_or(|p| !(p.to_ascii_lowercase().starts_with("war3map") && !p.contains('\\')) && p.rsplit_once('.').is_some_and(|(_, e)| crate::assets::is_asset_ext(&e.to_ascii_lowercase())))
}

/// A file read as what it is; a panic in a parser is only that file's.
fn made(bytes: &[u8], ext: &'static str) -> Result<(Made, Vec<Slot>), String> {
    std::panic::catch_unwind(|| match ext {
        "mdx" | "mdl" => crate::assets::model(bytes, ext, &HashMap::new()),
        _ => crate::assets::texture(bytes.to_vec(), ext).map(|m| (m, Vec::new())),
    })
    .unwrap_or_else(|_| Err("the reader broke on it".into()))
}

/// A file of the map.
struct Found {
    path: Option<String>,
    key: String,
    model: bool,
    square: bool,
    slots: Vec<Slot>,
}

/// The map's files by the paths the game finds them by: the very path,
/// then the same with its kind's other extension (`X.tga` for `X.blp`).
#[derive(Default)]
struct Paths {
    exact: HashMap<String, String>,
    kind: HashMap<String, String>,
    /// By the name alone (none: different files have it).
    name: HashMap<String, Option<String>>,
}

impl Paths {
    fn of(files: &[Found]) -> Paths {
        let named = files.iter().filter_map(|f| Some((crate::assets::name_key(f.path.as_deref()?)?, f.key.clone())));
        let mut p = Paths { name: crate::assets::only_ones(named), ..Paths::default() };
        for f in files {
            let Some(path) = &f.path else { continue };
            p.exact.entry(mdx_rs::parts::game_path(path)).or_insert_with(|| f.key.clone());
            if let Ok(k) = crate::assets::path_key(path) {
                p.kind.entry(k).or_insert_with(|| f.key.clone());
            }
        }
        p
    }

    fn at(&self, name: &str) -> Option<&String> {
        self.exact.get(&mdx_rs::parts::game_path(name)).or_else(|| self.kind.get(&crate::assets::path_key(name).ok()?))
    }

    /// The only file called so, in whatever folder.
    fn named(&self, name: &str) -> Option<&String> {
        self.name.get(&crate::assets::name_key(name)?)?.as_ref()
    }
}

/// What a texture is to the map: a skin or the like; a button's icon,
/// with the key of its greyed twin if the map has one; such a twin.
#[derive(Debug, PartialEq)]
enum Role {
    Texture,
    Icon(Option<String>),
    Greyed,
}

/// Where the game looks for every icon's greyed twin, whatever folder the
/// icon itself is in: `DIS` and the icon's file name.
const GREYED_FOLDER: &str = "replaceabletextures\\commandbuttonsdisabled\\";
/// The game's own folders of icons, and how its icons' names begin.
const ICON_FOLDERS: [&str; 2] = ["replaceabletextures\\commandbuttons\\", "replaceabletextures\\passivebuttons\\"];
const ICON_NAMES: [&str; 4] = ["btn", "pas", "atc", "upg"];

/// What each of the map's files is ([`Role`]; a model: a texture). An icon
/// is what has a greyed twin; of several files of the twin's name those
/// models wear are skins (unless they all are). With no twin it's one by
/// its folder, or by its name if it's square and no model wears it. A twin
/// whose icon isn't in the map (the game's own is greyed anew) is an icon
/// itself.
fn roles(files: &[Found]) -> Vec<Role> {
    let worn: HashSet<&str> = files.iter().flat_map(|f| &f.slots).filter_map(|s| s.key.as_deref()).collect();
    let paths: Vec<Option<String>> = files.iter().map(|f| f.path.as_deref().filter(|_| !f.model).map(mdx_rs::parts::game_path)).collect();
    let stem = |p: &str| crate::assets::name_key(p).and_then(|k| Some(k.split_once(':')?.1.to_string()));
    let greyed = |p: &str| p.strip_prefix(GREYED_FOLDER).and_then(stem).and_then(|s| s.strip_prefix("dis").map(String::from));
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in paths.iter().enumerate() {
        if let Some(s) = p.as_deref().filter(|p| !p.starts_with(GREYED_FOLDER)).and_then(stem) {
            named.entry(s).or_default().push(i);
        }
    }
    let mut out: Vec<Role> = files.iter().map(|_| Role::Texture).collect();
    for (i, p) in paths.iter().enumerate() {
        let Some(p) = p else { continue };
        if p.starts_with(GREYED_FOLDER) {
            let of = greyed(p).and_then(|s| named.get(&s)).map_or(&[][..], Vec::as_slice);
            out[i] = if of.is_empty() { Role::Icon(None) } else { Role::Greyed };
            let bare = of.iter().any(|&j| !worn.contains(files[j].key.as_str()));
            for &j in of.iter().filter(|&&j| !bare || !worn.contains(files[j].key.as_str())) {
                out[j] = Role::Icon(Some(files[i].key.clone()));
            }
        } else if out[i] == Role::Texture {
            let called = || files[i].square && !worn.contains(files[i].key.as_str()) && stem(p).is_some_and(|s| ICON_NAMES.iter().any(|n| s.starts_with(n)));
            if ICON_FOLDERS.iter().any(|f| p.starts_with(f)) || called() {
                out[i] = Role::Icon(None);
            }
        }
    }
    out
}

/// The models and textures of the map at `map`, their bytes put in `out`.
pub fn read(map: &Path, out: &Path) -> Result<Document, String> {
    let archive = MpqArchive::open(map).map_err(|e| format!("not opened: {e}"))?;
    let known: Vec<String> = wc3_build::assets::GAME_FILES.lines().filter_map(|l| Some(l.split_once('\t')?.1.to_string())).collect();
    let names = storm_rs::archive::names::recover(&archive, &known);
    let all = names.names.iter().map(|(n, b)| (Some(n.as_str()), *b)).chain(names.unnamed.iter().map(|b| (None, *b)));
    let (mut files, mut records, mut unread) = (Vec::<Found>::new(), Vec::<Bson>::new(), Vec::<Bson>::new());
    let (mut seen, mut bytes_all, mut lost) = (HashSet::<String>::new(), 0u64, 0i64);
    for (path, block) in all {
        if !wanted(path) || path.is_some_and(|p| p.chars().count() > PATH_MAX) {
            continue;
        }
        let mut not = |why: String| {
            if unread.len() < UNREAD_MAX {
                unread.push(Bson::Document(doc! { "path": path.unwrap_or(""), "why": why.chars().take(200).collect::<String>() }));
            }
        };
        let bytes = match archive.read_block(block, path) {
            // (An empty one: a game's file silenced.)
            Ok(b) if b.is_empty() => continue,
            Ok(b) => b,
            Err(e) => {
                if path.is_some() { not(format!("{e}")) } else { lost += 1 }
                continue;
            }
        };
        let Some(ext) = ext_of(path, &bytes) else {
            lost += 1;
            continue;
        };
        let (m, slots) = match made(&bytes, ext) {
            Ok(x) => x,
            Err(e) => {
                not(e);
                continue;
            }
        };
        if files.len() == FILES_MAX {
            return Err(format!("over {FILES_MAX} models and textures"));
        }
        let model = matches!(ext, "mdx" | "mdl");
        let square = !model && m.record.get_i64("width").is_ok_and(|w| m.record.get_i64("height") == Ok(w));
        if seen.insert(m.key.clone()) {
            bytes_all += m.bytes.len() as u64;
            if bytes_all > BYTES_MAX {
                return Err("too much in it".into());
            }
            std::fs::write(out.join(&m.key), &m.bytes).map_err(|e| format!("the disk: {e}"))?;
            records.push(Bson::Document(doc! { "size": m.bytes.len() as i64, "record": m.record }));
        }
        files.push(Found { path: path.map(String::from), key: m.key, model, square, slots });
    }
    // Dressed as in the game: the map's own file before the game's.
    let at = Paths::of(&files);
    for f in &mut files {
        for s in &mut f.slots {
            s.key = at.at(&s.name).cloned().or_else(|| s.key.take()).or_else(|| at.named(&s.name).cloned()).or_else(|| crate::game_files::key_named(&s.name).map(String::from));
        }
    }
    let files: Vec<Bson> = files
        .iter()
        .zip(roles(&files))
        .map(|(f, role)| {
            let mut d = doc! { "key": &f.key, "kind": if f.model { "model" } else { "texture" } };
            if let Some(p) = &f.path {
                d.insert("path", p);
            }
            if crate::game_files::path(&f.key).is_some() {
                d.insert("game", true);
            }
            if f.model {
                d.insert("slots", f.slots.iter().map(|s| Bson::Document(s.doc())).collect::<Vec<_>>());
            }
            match role {
                Role::Texture => {}
                Role::Greyed => {
                    d.insert("role", "greyed");
                }
                Role::Icon(greyed) => {
                    d.insert("role", "icon");
                    if let Some(k) = greyed {
                        d.insert("greyed", k);
                    }
                }
            }
            Bson::Document(d)
        })
        .collect();
    Ok(doc! { "files": files, "made": records, "unread": unread, "lost": lost })
}

/// `warraft read-map <map> <folder>`: [`LIST`] written, or why not said.
pub fn main(map: &str, out: &str) -> Result<(), String> {
    // A parser's panic is said in `unread`, not in the site's log.
    std::panic::set_hook(Box::new(|_| {}));
    let list = read(Path::new(map), Path::new(out))?;
    let bytes = mongodb::bson::to_vec(&list).map_err(|e| e.to_string())?;
    std::fs::write(Path::new(out).join(LIST), bytes).map_err(|e| format!("the disk: {e}"))
}

#[cfg(test)]
#[path = "map_read.test.rs"]
mod tests;
