//! An element of the store for a map (README "Asset store",
//! "`assets.bni`"): `GET /api/posts/<id>/assets?look=&skin=&path=`, what
//! the post shows (its address's `look` and `skin`, as its card has them)
//! as sections of a map's `assets.bni`: `{text, path}`. Read by wc3-build
//! `assets` (`wc3 asset-add`): the hashes of the store's files, the paths
//! of the game's, nothing that a post edited later would change.
//!
//! A model is at `path`, else by its name in `war3mapImported`; its icon,
//! if it's the store's, at that name's `BTN`; a set's files at theirs; a
//! texture alone at `path`.

use mongodb::bson::oid::ObjectId;
use mongodb::bson::Document;
use serde_json::json;

use crate::assets::Slot;
use crate::bundles::Bundle;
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
    let bundles = crate::bundles::of_post(&p);
    let b = match n {
        Some(n) => bundles.get::<usize>(n).cloned(),
        None => bundles.iter().find(|b| b.model.is_some()).or(bundles.first()).cloned(),
    };
    let Some(b) = (match b {
        Some(b) => Some(b),
        None => of_files(&p).await,
    }) else {
        return Reply::error(404, "no model and no texture of the store in this post");
    };
    let skin = crate::packs::skin_of(&q("skin").unwrap_or_default());
    let title = [b.name.as_deref(), p.get_str("title").ok()].into_iter().flatten().find_map(file_name).unwrap_or_else(|| b.keys().first().map_or("Asset".into(), |k| k[..8].into()));
    let post = p.get_object_id("_id").map(|o| o.to_hex()).unwrap_or_default();
    let said = q("path").map(|p| p.trim().replace('/', "\\"));
    if said.as_ref().is_some_and(|p| crate::assets::path_key(p).is_err() || p.contains(['[', ']', '\n', '\r'])) {
        return Reply::error(400, "path: a path of the map's, with .mdx (a model's) or .blp .tga (a texture's)");
    }
    let mut out = Sections { text: String::new(), post };
    let mut path = said.clone();
    if b.model.is_some() {
        let at = said.unwrap_or_else(|| format!("war3mapImported\\{title}.mdx"));
        if !at.to_ascii_lowercase().ends_with(".mdx") {
            return Reply::error(400, "path: a model's is .mdx");
        }
        let mut lines = Vec::new();
        for (portrait, what, part) in [(false, "model", ""), (true, "portrait", "portrait.")] {
            let Some((key, slots)) = crate::bundles::dressed(&b, portrait).await else { continue };
            lines.push((what.to_string(), value(&key).await));
            places(&mut lines, part, &slots, &skin).await;
        }
        out.section(&at, &lines);
        path = Some(at.clone());
        if let Some(k) = b.icon.as_ref().filter(|k| crate::game_files::path(k).is_none()) {
            let v = value(k).await;
            let name = at.rsplit('\\').next().unwrap_or("").trim_end_matches(".mdx").trim_end_matches(".MDX").to_string();
            out.section(&format!("ReplaceableTextures\\CommandButtons\\BTN{name}.{}", v.rsplit('.').next().unwrap_or("blp")), &[("texture".into(), v)]);
        }
    } else if !b.paths.is_empty() {
        for (p, k) in &b.paths {
            let model = p.to_ascii_lowercase().ends_with(".mdx");
            let mut lines = vec![(if model { "model" } else { "texture" }.to_string(), value(k).await)];
            if model {
                places(&mut lines, "", &crate::bundles::usual(k).await, &skin).await;
            }
            out.section(p, &lines);
        }
        path = b.paths.first().map(|(p, _)| p.clone());
    } else if let Some(k) = &b.icon {
        let v = value(k).await;
        let at = said.unwrap_or_else(|| format!("war3mapImported\\{title}.{}", v.rsplit('.').next().unwrap_or("blp")));
        out.section(&at, &[("texture".into(), v)]);
        path = Some(at);
    }
    Reply::json(200, json!({ "text": out.text, "path": path }).to_string())
}

/// A post with no `<bundle>`: its model as it was uploaded, else its
/// texture (as a bundle's `icon`: a texture alone).
async fn of_files(p: &Document) -> Option<Bundle> {
    let ids: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
    let files = crate::files::by_ids(&ids).await;
    let assets: Vec<&Document> = ids.iter().filter_map(|id| files.iter().find(|f| f.get_str("_id") == Ok(id))).filter(|f| f.get_str("as") == Ok("asset")).collect();
    let key = |f: &&Document| f.get_str("sha256").ok().map(String::from);
    match assets.iter().find(|f| f.contains_key("slots")) {
        Some(f) => Some(Bundle { model: key(f), slots: crate::assets::slots_of(f), ..Default::default() }),
        None => Some(Bundle { icon: Some(assets.first().and_then(key)?), ..Default::default() }),
    }
}

/// What a model wears, a line a place; an emitter's model that's the
/// store's with what it wears itself, said or as usual.
async fn places(lines: &mut Vec<(String, String)>, part: &str, slots: &[Slot], skin: &[(String, String)]) {
    let mut all: Vec<Slot> = slots.to_vec();
    for s in slots.iter().filter(|s| !s.slot.contains('.') && s.slot.starts_with('e')) {
        let Some(k) = s.key.as_ref().filter(|k| crate::game_files::path(k).is_none()) else { continue };
        let inner = format!("{}.", s.slot);
        if !slots.iter().any(|x| x.slot.starts_with(&inner)) {
            all.extend(crate::bundles::usual(k).await.into_iter().map(|x| Slot { slot: format!("{inner}{}", x.slot), ..x }));
        }
    }
    for s in &all {
        let v = match &s.key {
            Some(k) => value(skin.iter().find(|(from, _)| from == k).map_or(k, |(_, to)| to)).await,
            None => format!("?{}", s.name),
        };
        lines.push((format!("{part}{}", s.slot), v));
    }
}

/// An asset in a map's file: the game's its path, the store's
/// `<key>.<ext>`.
async fn value(key: &str) -> String {
    match crate::game_files::path(key) {
        Some(p) => p.into(),
        None => format!("{key}.{}", crate::assets::ext_of(key).await.unwrap_or_else(|| "blp".into())),
    }
}

/// A title as a file's name: what every system and 1.26a read (Latin
/// letters, digits), none if nothing of it is.
fn file_name(title: &str) -> Option<String> {
    if !title.is_ascii() {
        return None;
    }
    let words: Vec<String> = title.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-').filter(|w| !w.is_empty()).map(|w| w[..1].to_ascii_uppercase() + &w[1..]).collect();
    Some(words.concat()).filter(|w| w.contains(|c: char| c.is_ascii_alphanumeric())).map(|w| w[..w.len().min(40)].into())
}

struct Sections {
    text: String,
    post: String,
}

impl Sections {
    fn section(&mut self, path: &str, lines: &[(String, String)]) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text += &format!("[{path}]\npost = {}\n", self.post);
        for (a, b) in lines {
            self.text += &format!("{a} = {b}\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(file_name("Orc Blademaster (v2)").as_deref(), Some("OrcBlademasterV2"));
        assert_eq!(file_name("Мечник"), None);
        assert_eq!(file_name("--!"), None);
        let mut s = Sections { text: String::new(), post: "6b".into() };
        s.section("A.mdx", &[("model".into(), "x.mdx".into())]);
        s.section("B.blp", &[("texture".into(), "y.blp".into())]);
        assert_eq!(s.text, "[A.mdx]\npost = 6b\nmodel = x.mdx\n\n[B.blp]\npost = 6b\ntexture = y.blp\n");
    }
}
