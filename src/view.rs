//! The model viewer's (README "Asset store": the model viewer on the
//! site): `GET /api/assets/<key>/view?seq=<n>` (`&file=<id>`,
//! `&post=<id>&n=<n>`: dressed as that upload, that element of it; else
//! as usual) a model of the store as
//! the page draws it, mdx-rs `view`'s (the extension's viewer's form:
//! its animation baked, its particles), and what the page needs beside:
//! its animations, its attachment points, and each texture it draws with: its picture (the
//! site's, the first mip), its post, what can stand for it
//! (`<replaces>`). The textures aren't in it: the page loads their
//! pictures, so a variant picked is drawn at once.
//!
//! The body: `u32` the JSON's length, the JSON, then the `OBJECTS`
//! message's body (its textures named, without pixels). Made once a
//! model and animation, kept (the newest few).

use std::collections::HashMap;
use std::sync::Mutex;

use mongodb::bson::{Document, doc};
use serde_json::{Value, json};

use crate::http::{Reply, Req};

/// The models' views kept, newest last.
static KEPT: Mutex<Vec<((String, i64), std::sync::Arc<Made>)>> = Mutex::new(Vec::new());
const KEEP: usize = 32;
/// Frames baked a second, at most frames an animation (the extension's
/// viewer's `RATE`).
const RATE: mdx_rs::view::anim::Rate = mdx_rs::view::anim::Rate::Play(60.0, 1800);

/// A model made ([`made`]).
type Made = (Value, Vec<String>, Vec<u8>);

/// A store key: 64 hex digits.
fn is_key(k: &str) -> bool {
    k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit())
}

pub async fn view(req: &Req, key: &str) -> Reply {
    if !is_key(key) {
        return Reply::error(404, "no such model");
    }
    // Access closed (closed.rs): what it is isn't drawn either.
    if crate::closed::is(key).await {
        return crate::closed::reply();
    }
    // (`portrait`: its first Portrait animation.)
    let seq: i64 = req.query("seq").and_then(|s| if s == "portrait" { Some(PORTRAIT) } else { s.parse().ok() }).unwrap_or(-1);
    // What it's dressed in: an upload's, a post's element's, else as usual.
    let worn = worn(req, key).await;
    let worn = match worn {
        Some(w) => w,
        None => crate::elements::usual(key).await,
    };
    let kept_as = (worn.iter().map(|s| format!("{key} {}={}:{}", s.slot, s.name, s.key.as_deref().unwrap_or(""))).collect::<Vec<_>>().join("\n"), seq);
    let mut kept_as = if kept_as.0.is_empty() { (key.to_string(), seq) } else { kept_as };
    // What's attached to it where (`at`: a point's name).
    let at = req.query("at").filter(|a| a.len() <= 80 * PLACES_MAX);
    if let Some(a) = &at {
        kept_as.0.push_str(&format!("\nat {a}"));
    }
    let paths_of: HashMap<String, String> = worn.iter().filter_map(|s| Some((s.key.clone()?, s.path()))).collect();
    let kept = KEPT.lock().unwrap().iter().find(|(k, _)| *k == kept_as).map(|(_, m)| m.clone());
    let m = match kept {
        Some(m) => m,
        None => {
            let Some(db) = crate::db() else { return Reply::error(503, "no database") };
            if !matches!(db.collection::<Document>("asset").find_one(doc! { "_id": key, "kind": "model" }).await, Ok(Some(_))) {
                return Reply::error(404, "no such model");
            }
            let Ok(bytes) = tokio::fs::read(crate::files::path_of(key)).await else { return Reply::error(404, "the model's file is gone") };
            // Each place its asset's key, so the textures drawn say which they are.
            let names: HashMap<String, String> = worn.iter().map(|s| (s.slot.clone(), s.key.as_ref().map_or(s.name.clone(), |k| format!("{k}.{}", if s.slot.starts_with('e') { "mdx" } else { "blp" })))).collect();
            let replaceable = replaceables(&names);
            let made = tokio::task::spawn_blocking(move || made(&crate::assets::dressed(&bytes, |at| names.get(at).cloned()).ok_or("not read")?, seq, at.as_deref(), &replaceable)).await;
            let Ok(Ok(m)) = made else { return Reply::error(422, "not a model the viewer reads") };
            let m = std::sync::Arc::new(m);
            let mut kept = KEPT.lock().unwrap();
            kept.retain(|(k, _)| *k != kept_as);
            kept.push((kept_as, m.clone()));
            if kept.len() > KEEP {
                kept.remove(0);
            }
            m
        }
    };
    // Its textures as they are now (a skin posted since is among them).
    let (info, paths, objects) = &*m;
    let mut info = info.clone();
    let skin: HashMap<String, String> = crate::packs::skin_of(&req.query("skin").unwrap_or_default()).into_iter().collect();
    info["textures"] = json!(textures(paths, &paths_of, &skin).await);
    let info = info.to_string();
    let mut out = Vec::with_capacity(4 + info.len() + objects.len());
    out.extend_from_slice(&(info.len() as u32).to_le_bytes());
    out.extend_from_slice(info.as_bytes());
    out.extend_from_slice(objects);
    // Asked again each time, sent only if it's another (a post edited).
    let tag = format!("\"{}\"", &crate::files::sha_hex(&out)[..32]);
    if req.header("if-none-match").is_some_and(|t| t.trim_start_matches("W/") == tag) {
        return Reply::new(304, "application/octet-stream", "").header("ETag", tag).header("Cache-Control", "no-cache".into());
    }
    Reply::new(200, "application/octet-stream", out).header("ETag", tag).header("Cache-Control", "no-cache".into())
}

/// What replaceable textures are where nothing says (a cliff's, each kind
/// of tree's): the first of their kind in `DestructableData.slk`.
const REPLACEABLE: [(u32, &str); 8] = [
    (11, r"ReplaceableTextures\Cliff\Cliff0.blp"),
    (31, r"ReplaceableTextures\LordaeronTree\LordaeronSummerTree.blp"),
    (32, r"ReplaceableTextures\AshenvaleTree\AshenTree.blp"),
    (33, r"ReplaceableTextures\BarrensTree\BarrensTree.blp"),
    (34, r"ReplaceableTextures\NorthrendTree\NorthTree.blp"),
    (35, r"ReplaceableTextures\Mushroom\MushroomTree.blp"),
    (36, r"ReplaceableTextures\RuinsTree\RuinsTree.blp"),
    (37, r"ReplaceableTextures\OutlandMushroomTree\MushroomTree.blp"),
];

/// The replaceable textures a model is drawn with: those its look gives
/// (the places `r31`, packs.rs), then the usual.
fn replaceables(names: &HashMap<String, String>) -> Vec<(u32, String)> {
    let said = names.iter().filter_map(|(slot, n)| Some((slot.strip_prefix('r')?.parse().ok()?, n.clone())));
    said.chain(REPLACEABLE.iter().map(|(id, p)| (*id, p.to_string()))).collect()
}

/// The most points asked for at once.
const PLACES_MAX: usize = 16;

/// `seq` of a model's first Portrait animation.
const PORTRAIT: i64 = -2;

/// Which of a cinematic's cameras films the frames `start..=end`: of
/// several (`keys`: each one's tracks' frames) the one with the most keys
/// there (the Arthas and Illidan fight has one a scene; one of them goes on
/// into the next ones). None of a lone one: a portrait's, or what an artist
/// left.
fn films(keys: &[Vec<i32>], start: u32, end: u32) -> Option<usize> {
    let within = |k: &Vec<i32>| k.iter().filter(|f| (i64::from(start)..=i64::from(end)).contains(&i64::from(**f))).count();
    (keys.len() > 1).then(|| keys.iter().map(within).enumerate().max_by_key(|(i, n)| (*n, std::cmp::Reverse(*i))))?.filter(|(_, n)| *n > 0).map(|(i, _)| i)
}

/// The scene's own camera while `shown` (its one animation) plays: `{fov,
/// fps, rows: [[eye, target, roll]…]}`, a row a frame baked.
fn scene(shown: &mdx_rs::Model) -> Option<Value> {
    use mdx_rs::view::anim;
    let keys: Vec<Vec<i32>> = shown.camera_tracks().iter().map(|t| [&t.position, &t.target].into_iter().flatten().flat_map(|t| t.keys.iter().map(|k| k.frame)).collect()).collect();
    let tl = anim::Timeline::of_rate(shown, RATE);
    let i = films(&keys, tl.start, tl.end)?;
    let round = |v: f32| (f64::from(v) * 1000.0).round() / 1000.0;
    let rows: Vec<Vec<f64>> = anim::camera(shown, &tl, i)?.iter().map(|c| c.position.iter().chain(&c.target).chain([&c.roll]).map(|v| round(*v)).collect()).collect();
    Some(json!({ "fov": shown.cameras().get(i)?.field_of_view, "fps": tl.fps(), "rows": rows }))
}

/// The model drawn at its animation `seq` (-1: its Stand, else its
/// first; [`PORTRAIT`], if it has one): the JSON's start (its animations, which is shown), the
/// textures' paths in their order, the `OBJECTS` body. Its attachment
/// points (`points`, their names); where the one asked for (`at`) is at
/// each frame baked: `{point, fps, rows, seen}` (mdx-rs `attached`; `seen`
/// null: always). Several asked for (`;` between them): `places`, each so,
/// null one it has not.
fn made(bytes: &[u8], seq: i64, at: Option<&str>, replaceable: &[(u32, String)]) -> Result<Made, String> {
    use mdx_rs::view;
    let m = mdx_rs::parse_file(bytes).map_err(|e| e.to_string())?;
    let seqs = m.sequences();
    let named = |name: &str| seqs.iter().position(|s| s.name.text().to_ascii_lowercase().starts_with(name));
    let chosen = if seq >= 0 && (seq as usize) < seqs.len() {
        Some(seq as usize)
    } else {
        named("portrait").filter(|_| seq == PORTRAIT).or_else(|| named("stand")).or((!seqs.is_empty()).then_some(0))
    };
    let shown = view::only(&m, chosen);
    let (mut paths, mut index) = (Vec::<String>::new(), HashMap::<String, i32>::new());
    let mut texture = |file: &str| -> i32 {
        let k = file.to_ascii_lowercase();
        if let Some(&i) = index.get(&k) {
            return i;
        }
        paths.push(file.to_string());
        index.insert(k, paths.len() as i32 - 1);
        paths.len() as i32 - 1
    };
    let mut model = view::draw("model", &shown, replaceable, &mut texture, RATE, &[]);
    // One, where the model is: red's team colour.
    let mut one = vec![0.0f32; view::INSTANCE];
    one[4..7].copy_from_slice(&[1.0, 1.0, 1.0]);
    one[7..10].copy_from_slice(&[1.0, 1.0, 1.0]);
    one[10..13].copy_from_slice(&[1.0, 0.012, 0.012]);
    model.instances = one;
    let textures: Vec<view::Texture> = paths.iter().map(|p| view::Texture { path: p.clone(), ..Default::default() }).collect();
    let objects = view::encode_objects(0, 0, &textures, &[model], &[]);
    let sequences: Vec<Value> = seqs.iter().map(|s| json!({ "name": s.name.text(), "start": s.start, "end": s.end, "looping": s.flags & 1 == 0 })).collect();
    // A portrait's own camera: what the game shows it by.
    let portrait = named("portrait").is_some();
    let camera = m.cameras().into_iter().next().filter(|_| portrait).map(|c| json!({ "position": c.position, "target": c.target, "fov": c.field_of_view }));
    let attachments = m.attachments();
    let points: Vec<String> = attachments.iter().map(|a| a.node.name.text().trim().to_string()).collect();
    let place = |a: &str| crate::carrier::point(&points, a).map(|i| {
        let view::anim::Attached { fps, rows, seen } = view::anim::attached(&shown, RATE, attachments[i].node.object_id);
        // (A thousandth is enough, and shorter.)
        let rows: Vec<f64> = rows.iter().flatten().map(|v| (f64::from(*v) * 1000.0).round() / 1000.0).collect();
        json!({ "point": points[i], "fps": fps, "rows": rows, "seen": seen.contains(&false).then_some(seen) })
    });
    let places = at.filter(|a| a.contains(';')).map(|a| a.split(';').take(PLACES_MAX).map(place).collect::<Vec<_>>());
    let at = at.filter(|_| places.is_none()).and_then(place);
    Ok((json!({ "sequences": sequences, "sequence": chosen, "camera": camera, "scene": scene(&shown), "points": points, "at": at, "places": places }), paths, objects))
}

/// What the model is asked dressed in: `file=<id>` an upload of it,
/// `post=<id>&n=<n>` (`&portrait=1`) a post's element; none asked,
/// or not this model's: none.
pub async fn worn(req: &Req, key: &str) -> Option<Vec<crate::assets::Slot>> {
    if let Some(id) = req.query("file") {
        let f = crate::files::by_ids(&[id]).await.into_iter().next()?;
        return (f.get_str("sha256") == Ok(key)).then(|| crate::assets::slots_of(&f));
    }
    let b = element_asked(req).await?;
    let (model, slots) = crate::elements::dressed(&b, req.query("portrait").as_deref() == Some("1")).await?;
    (model == key).then_some(slots)
}

/// The element asked for (`post=<id>&n=<n>`).
pub async fn element_asked(req: &Req) -> Option<crate::elements::Element> {
    let post = mongodb::bson::oid::ObjectId::parse_str(req.query("post")?).ok()?;
    let n: usize = req.query("n").and_then(|n| n.parse().ok()).unwrap_or(0);
    let p = crate::moved::post(post).await.ok()??;
    crate::elements::of_post(&p).into_iter().nth(n)
}

/// Each texture drawn: `{path, key, picture, drawn, post, variants}`: the
/// store's by its key (a `<key>.blp` the model is dressed in; its path
/// in `named`), the game's by its path (a team's glow: no place's);
/// what can stand for it, and what's asked to (`skin`) though nobody said
/// it can; how many models wear it (`models`).
async fn textures(paths: &[String], named: &HashMap<String, String>, skin: &HashMap<String, String>) -> Vec<Value> {
    let key_of = |p: &str| -> Option<String> {
        let (stem, _) = p.rsplit_once('.')?;
        if is_key(stem) { Some(stem.to_ascii_lowercase()) } else { crate::game_files::key_at(p).map(String::from) }
    };
    let keys: Vec<String> = paths.iter().filter_map(|p| key_of(p)).collect();
    let posts = crate::assets::posts_of(&keys).await;
    let mut can = crate::assets::replacements(&keys).await;
    let mut out: Vec<Value> = Vec::new();
    for p in paths {
        let Some(k) = key_of(p) else {
            out.push(json!({ "path": p }));
            continue;
        };
        let mut v = json!({ "path": named.get(&k).unwrap_or(p), "picture": crate::assets::texture_url(&k).await, "key": k });
        if let Some((id, title, kind)) = posts.get(&k) {
            v["post"] = json!({ "id": id, "title": title, "kind": kind });
        }
        let mut list = can.remove(&k).unwrap_or_default();
        if let Some(by) = skin.get(&k).filter(|by| !list.iter().any(|x| x["key"] == ***by))
            && let Some(picture) = crate::assets::texture_url(by).await
        {
            let of = crate::assets::posts_of(std::slice::from_ref(by)).await.remove(by);
            list.push(json!({ "key": by, "picture": picture, "id": of.as_ref().map(|p| &p.0), "title": of.as_ref().map(|p| &p.1), "kind": of.as_ref().map(|p| &p.2) }));
        }
        // As the model wears them: whole (`picture`: the tile's).
        v["drawn"] = json!(crate::assets::skin_url(&k).await);
        for x in &mut list {
            if let Some(k) = x["key"].as_str().map(String::from) {
                x["drawn"] = json!(crate::assets::skin_url(&k).await);
            }
        }
        if !list.is_empty() {
            v["variants"] = json!(list);
        }
        v["models"] = json!(crate::assets::worn_by(&k).await);
        out.push(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::films;

    #[test]
    fn a_scenes_camera_is_the_one_with_most_keys_in_it() {
        // The first goes on into the second's scene.
        let keys = [vec![100, 200, 300, 1100], vec![1000, 1100, 1200], vec![]];
        assert_eq!(films(&keys, 100, 900), Some(0));
        assert_eq!(films(&keys, 1000, 1900), Some(1));
        assert_eq!(films(&keys, 2000, 2900), None);
        // As many: the first. A lone one: none.
        assert_eq!(films(&[vec![1], vec![1]], 0, 5), Some(0));
        assert_eq!(films(&[vec![1, 2, 3]], 0, 5), None);
    }
}
