//! At start: the posts whose text says `<bundle>` (before 2026-12-29)
//! written without it (README "Asset store", "Elements"): the element out
//! of the text; what the post's files and their names don't tell by
//! themselves in a `settings.bni`, put among its files as its author's (no
//! one's room). A post whose elements would come out other than they were
//! is left as it is, and said. Broken off: gone on with at the next start.
//! To be deleted once warraft.org has been through it.

use mongodb::bson::{Bson, Document, doc};
use std::collections::BTreeMap;

use crate::assets::Slot;
use crate::elements::{Element, Section};
use crate::packs::{Item, called, elsewhere};

/// `text` without its `<bundle>`s, how many there were.
fn without(text: &str) -> (String, usize) {
    let (mut out, mut rest, mut n) = (String::new(), text, 0);
    while let Some(at) = rest.find("<bundle>") {
        let Some(end) = rest[at..].find("</bundle>") else { break };
        let (before, after) = (&rest[..at], &rest[at + end + "</bundle>".len()..]);
        if !(before.is_empty() && out.is_empty() || before.ends_with('\n') || before.is_empty()) {
            // Not at a line's start: a word about it.
            out.push_str(&rest[..at + 1]);
            rest = &rest[at + 1..];
            continue;
        }
        n += 1;
        out.push_str(before);
        // Its line with it.
        rest = after.strip_prefix('\n').unwrap_or(after);
    }
    out.push_str(rest);
    (out.trim_end().to_string(), n)
}

/// An element as it's seen: its name, its parts, what it and its portrait
/// wear.
type Seen = (Option<String>, Option<String>, Option<String>, Option<String>, BTreeMap<String, Option<String>>, BTreeMap<String, Option<String>>, Vec<(String, String)>);

async fn seen(e: &Element) -> Seen {
    let mut worn = [BTreeMap::new(), BTreeMap::new()];
    for (n, w) in worn.iter_mut().enumerate() {
        if let Some((_, slots)) = crate::elements::dressed(e, n == 1).await {
            *w = slots.into_iter().map(|s| (s.slot, s.key)).collect();
        }
    }
    let [model, portrait] = worn;
    let mut paths = e.paths.clone();
    paths.sort();
    (e.name.as_deref().map(crate::elements::named), e.model.clone(), e.portrait.clone(), e.icon.clone(), model, portrait, paths)
}

async fn all_seen(list: &[Element]) -> Vec<Seen> {
    let mut out = Vec::new();
    for e in list {
        out.push(seen(e).await);
    }
    out.sort();
    out
}

/// The sections that make `was` of the post's files.
async fn sections(items: &[Item], was: &[Element], title: &str) -> Result<Vec<Section>, String> {
    let bare = crate::packs::apart(items, &Default::default(), &[])?.elements;
    let mut as_is = Vec::new();
    for b in &bare {
        as_is.push(seen(&Element { name: (was.len() > 1).then(|| b.title.clone()), ..b.element.clone() }).await);
    }
    let mut out: Vec<Section> = Vec::new();
    for e in was {
        let mine = seen(e).await;
        if as_is.contains(&mine) {
            continue;
        }
        let of = |k: &String, model: bool| items.iter().find(|i| i.key == *k && i.slots.is_some() == model).map_or_else(|| elsewhere(k), |i| called(items, i));
        let name = crate::elements::named(e.name.as_deref().unwrap_or(title));
        let mut s = Section { name, icon: e.icon.as_ref().map(|k| of(k, false)), instead: e.paths.iter().map(|(p, k)| (p.clone(), of(k, false))).collect(), ..Default::default() };
        if let Some(m) = &e.model {
            s.model = Some(of(m, true));
            let has = bare.iter().find(|b| b.element.model.as_ref() == Some(m));
            if has.and_then(|b| b.element.portrait.as_ref()) != e.portrait.as_ref() {
                s.portrait = Some(e.portrait.as_ref().map_or(String::new(), |k| of(k, true)));
            }
            if has.is_some_and(|b| b.element.icon == e.icon) {
                s.icon = None;
            }
            // What it wears that it wouldn't by itself.
            let mut swaps = Vec::new();
            for portrait in [false, true] {
                let base = Element { model: Some(m.clone()), portrait: e.portrait.clone(), slots: has.map(|b| b.element.slots.clone()).unwrap_or_default(), ..Default::default() };
                let (Some((_, base)), Some((_, worn))) = (crate::elements::dressed(&base, portrait).await, crate::elements::dressed(e, portrait).await) else { continue };
                for x in crate::packs::instead(&base, &worn, &[]) {
                    if !swaps.contains(&x) {
                        swaps.push(x);
                    }
                }
            }
            s.instead = swaps.iter().map(|(a, b)| (of(a, false), of(b, false))).collect();
        }
        out.push(s);
    }
    Ok(out)
}

/// What's to be written of a post.
pub struct Made {
    /// Its fields.
    set: Document,
    /// Its `settings.bni`, if it needs one.
    settings: Option<String>,
    /// Its models' files whose record lacked a texture the post knew.
    worn: Vec<(String, Vec<Slot>)>,
}

/// The post `p` without `<bundle>`.
pub async fn made(p: &Document) -> Result<Made, String> {
    let mut was = crate::elements::of_post(p);
    // (The only one's name: the post's title.)
    if let [one] = &mut was[..] {
        one.name = None;
    }
    let (text, n) = without(p.get_str("text").unwrap_or(""));
    if n != was.len() {
        return Err(format!("{n} <bundle>s in the text, {} kept", was.len()));
    }
    // (In the order its text has them, as a post written now is read.)
    let ids: Vec<String> = text.split("<files>").skip(1).filter_map(|t| t.split_once("</files>")).flat_map(|(ids, _)| ids.split_whitespace().map(String::from)).collect();
    let found = crate::files::by_ids(&ids).await;
    let mut items = crate::packs::items(&ids, &found, &Default::default());
    let mut worn = Vec::new();
    for i in &mut items {
        let Some(slots) = &mut i.slots else { continue };
        let mut more = false;
        for s in slots.iter_mut().filter(|s| s.key.is_none()) {
            let place = |e: &Element| match (e.model.as_ref(), e.portrait.as_ref()) {
                (Some(m), _) if *m == i.key => e.slots.iter().find(|o| o.slot == s.slot)?.key.clone(),
                (_, Some(p)) if *p == i.key => e.slots.iter().find(|o| o.slot.strip_prefix("portrait.") == Some(&s.slot))?.key.clone(),
                _ => None,
            };
            s.key = was.iter().find_map(place);
            more |= s.key.is_some();
        }
        if more {
            worn.push((i.id.clone(), slots.clone()));
        }
    }
    let said = sections(&items, &was, p.get_str("title").unwrap_or("Look")).await?;
    let settings = (!said.is_empty()).then(|| said.iter().map(Section::text).collect::<Vec<_>>().join("\n"));
    // Read back as a post's is.
    let said = crate::elements::settings(settings.as_deref().unwrap_or(""))?;
    let now: Vec<Element> = crate::packs::apart(&items, &Default::default(), &said)?.elements.into_iter().map(|b| b.element).collect();
    let (a, b) = (all_seen(&was).await, all_seen(&now).await);
    if a != b {
        return Err(format!("its elements would be others:\n  were {a:?}\n  are  {b:?}\n{}", settings.unwrap_or_default()));
    }
    let mut keys: Vec<String> = now.iter().flat_map(Element::keys).collect();
    let mut once = std::collections::HashSet::new();
    keys.retain(|k| once.insert(k.clone()));
    let set = doc! { "text": text, "elements": now.iter().map(|e| Bson::Document(e.doc())).collect::<Vec<_>>(), "element_keys": keys };
    Ok(Made { set, settings, worn })
}

pub async fn start(db: &mongodb::Database) -> mongodb::error::Result<()> {
    use futures_util::{StreamExt, TryStreamExt};
    let c = db.collection::<Document>("post");
    c.update_many(doc! { "bundles": { "$exists": true } }, doc! { "$rename": { "bundles": "elements", "bundle_keys": "element_keys" } }).await?;
    db.collection::<Document>("post_gone").update_many(doc! { "post.bundles": { "$exists": true } }, doc! { "$rename": { "post.bundles": "post.elements", "post.bundle_keys": "post.element_keys" } }).await?;
    let _ = c.drop_index("bundle_keys_1__id_-1").await;
    let old: Vec<Document> = c.find(doc! { "elements.0": { "$exists": true }, "text": { "$regex": "(^|\n)<bundle>" } }).sort(doc! { "_id": 1 }).await?.try_collect().await?;
    if old.is_empty() {
        return Ok(());
    }
    let (mut done, mut files, mut left) = (0, 0, 0);
    // All worked out before any is changed: what a model usually wears is
    // the posts' too.
    let worked: Vec<_> = futures_util::stream::iter(&old).map(|p| async move { (p, made(p).await) }).buffered(16).collect().await;
    let mut all = Vec::new();
    for (p, m) in worked {
        match m {
            Ok(m) => all.push((p, m)),
            Err(e) => {
                eprintln!("[elements] {}: left as it is: {e}", p.get_object_id("_id").map(|i| i.to_hex()).unwrap_or_default());
                left += 1;
            }
        }
    }
    let wrote: Vec<_> = futures_util::stream::iter(all).map(|(p, m)| written(&c, p, m)).buffer_unordered(16).collect().await;
    for w in wrote {
        match w? {
            Some(with) => (done, files) = (done + 1, files + with as usize),
            None => left += 1,
        }
    }
    println!("[elements] {done} posts without <bundle>, {files} of them with a settings.bni; {left} left as they were");
    Ok(())
}

/// The post `p` written so; whether it got a `settings.bni` (none: that
/// couldn't be kept, the post left as it was).
async fn written(c: &mongodb::Collection<Document>, p: &Document, m: Made) -> mongodb::error::Result<Option<bool>> {
    let Made { mut set, settings, worn } = m;
    for (id, slots) in &worn {
        crate::files::wear(id, slots).await;
    }
    let with = settings.is_some();
    if let Some(t) = settings {
        let Some(id) = crate::files::keep_text(p.get_str("author").unwrap_or(crate::files::FILE_BOT), crate::elements::SETTINGS, t.as_bytes()).await else { return Ok(None) };
        // Said in the text too: after the others.
        let text = set.get_str("text").unwrap_or("").to_string();
        let text = match text.find("</files>") {
            Some(at) => format!("{} {id}{}", text[..at].trim_end(), &text[at..]),
            None => crate::meta::element_added(&text, "files", &id),
        };
        set.insert("text", text);
        let mut list: Vec<Bson> = p.get_array("files").cloned().unwrap_or_default();
        list.push(Bson::String(id));
        set.insert("files", list);
    }
    // (As it was read: one written meanwhile is taken at the next start.)
    c.update_one(doc! { "_id": p.get("_id"), "text": p.get_str("text").unwrap_or("") }, doc! { "$set": set }).await?;
    Ok(Some(with))
}

#[cfg(test)]
mod tests {
    #[test]
    fn out_of_the_text() {
        let (t, n) = super::without("<title>A</title>\n<files>x</files>\n<bundle>\nmodel = 1\n</bundle>\n<bundle>\nmodel = 2\n</bundle>\n\nWords, a `<bundle>`</bundle>.");
        assert_eq!((t.as_str(), n), ("<title>A</title>\n<files>x</files>\n\nWords, a `<bundle>`</bundle>.", 2));
    }
}
