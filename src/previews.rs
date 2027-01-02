//! Models' previews, made by those with the right `previews` on their own
//! machines (the VS Code extension's "WarRaft: Make model previews": the
//! model viewer draws each, the game's textures from their own game) and
//! sent here: a still (square, kept as pixels) and its `Stand` going
//! round (an animated WebP), the asset's (`asset`: `preview`,
//! `animation`), shown with every post of the model.
//!
//! The ones without are handed out a few at a time, each marked taken
//! (`claimed`: who, when) so two makers don't make the same; a mark older
//! than [`CLAIM_MINUTES`] is free again (a maker gone). One that couldn't
//! be made is marked so (`preview_failed`: why), not handed out again.
//! The game's models (known by their keys, game_files.rs: the maker's
//! game has their files, `gamepath`) and users' (`model`: the model with
//! its textures' paths written in, `textures`: each one's path and key,
//! downloaded beside it, the game's from the maker's game). Closed ones
//! (closed.rs) aren't handed out. Those only maps have (map_files.rs)
//! after all the posts': `post` null, their bytes lent for the while.
//!
//! A post's own (`?post=<id>`, as a model is published: wc3-mcp's
//! `warraft_previews` after `create_post`): its models without one, for
//! the right or the post's writers (their own models: who claims one
//! keeps its preview, the right not needed).
//!
//! A preview to be made again is marked `preview_stale`: handed out as one
//! without, its old one shown till the new comes, then its files gone.
//! Marked by hand ([`redo`]: these first, `preview_asked`), by the site (a
//! map's model that found its textures: [`stale`]), or by who draws them
//! now drawing better ([`start`]): each is kept with the version it was
//! drawn by (`preview_v`, a number for models and one for portraits), one
//! that wasn't made with that it failed by (`failed_v`), so it's tried
//! again when that changes and not every time.
//!
//! A look (looks.rs: a post's recolour of a model) has one of its own, all
//! the same: what's said of models here is of looks too, its key a look's
//! (`look`: what it's called), its textures what it wears.
//!
//! What waits, and why others weren't made: [`queue`] (`/previews`).

use crate::http::{Reply, Req};
use crate::roles::Right;
use mongodb::bson::{Bson, DateTime, Document, doc};

/// How long a model handed out stays taken.
pub const CLAIM_MINUTES: i64 = 10;

fn assets() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection::<Document>("asset"))
}

/// The versions of the drawing itself, the maker's: a preview made by a
/// lower one is made again. One not said was the first. `blank`: how well
/// it finds what there is to see: only the empty ones a lower one made
/// ([`BLANK`]) are made again by it. `dress`: whether it dresses the
/// game's models in what they're usually worn in (looks.rs `dress`): only
/// those are made again by it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Drawer {
    model: i32,
    portrait: i32,
    #[serde(default = "first")]
    blank: i32,
    #[serde(default = "first")]
    dress: i32,
}

fn first() -> i32 {
    1
}

/// A still smaller than this, in bytes, has nothing to see in it (an empty
/// one is 142, a speck some 300).
const BLANK: i64 = 600;

impl Drawer {
    fn doc(self) -> Document {
        doc! { "model": self.model, "portrait": self.portrait, "blank": self.blank, "dress": self.dress }
    }
}

/// What a preview is made of: a model (as it's usually worn) and a look.
fn drawn() -> Document {
    doc! { "$in": ["model", crate::looks::KIND] }
}

/// Those waiting for a preview: without one, or to be made again.
fn waiting() -> Document {
    doc! { "kind": drawn(), "preview_failed": { "$exists": false }, "$or": [{ "preview": { "$exists": false } }, { "preview_stale": true }] }
}

/// Why one isn't made that neither a post nor a map has now (one may
/// again: tried at every [`start`]).
const NO_POST: &str = "no post";

/// The order they're handed out in: asked for by hand, then the posts',
/// then what only maps have.
fn order() -> Document {
    doc! { "preview_asked": -1, "from_map": 1 }
}

/// The closed models: none of them is drawn, nor a look of one ([`open`]).
async fn closed(db: &mongodb::Database) -> Vec<Bson> {
    db.collection::<Document>("closed").distinct("_id", doc! {}).await.unwrap_or_default()
}

/// `f` of none of the closed (`shut`).
fn open(mut f: Document, shut: &[Bson]) -> Document {
    f.insert("_id", doc! { "$nin": shut });
    f.insert("model", doc! { "$nin": shut });
    f
}

/// Since when a mark "taken" holds.
fn taken_since() -> DateTime {
    DateTime::from_millis(DateTime::now().timestamp_millis() - CLAIM_MINUTES * 60_000)
}

/// GET /api/previews/claim?n=1..8 (`previews`): models without a preview,
/// each marked taken by the asker, and how many are left without one
/// (those taken too): `{models: [{key, post, name, gamepath} | {key,
/// post, name, model, textures: [{path, key, game}]}], left}` (none
/// left: no models). One of the game's may have `dress`, `[{slot, path}]`:
/// the game's textures put in it first (`0` its first, `r31` in place of
/// its replaceable one); `turn`: from where it's drawn, degrees round it
/// from its front (the maker gives it back, `put`). The looks of the game's models only to who says
/// `?dress=1`: a maker that knows nothing of it would draw them undressed.
pub async fn claim(req: &Req) -> Reply {
    let Some(me) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let n: usize = req.query("n").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 8);
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::json(200, r#"{"models":[],"left":0}"#.into()) };
    // A post's own models: its writers' too.
    let only: Option<Vec<String>> = match req.query("post") {
        Some(id) => {
            let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(&id) else { return Reply::error(404, "no such post") };
            let Ok(Some(p)) = db.collection::<Document>("post").find_one(doc! { "_id": oid, "deleted": { "$exists": false } }).await else { return Reply::error(404, "no such post") };
            if !me.can(Right::Previews) && !crate::authors::writers(&p).await.contains(&me.id) {
                return Reply::error(403, "the post's writers' or the right previews");
            }
            // (Its looks as it's written now.)
            let looks = crate::looks::sync(oid).await;
            Some(models_of(&p).await.into_iter().chain(looks).collect())
        }
        None => None,
    };
    if only.is_none() && !me.can(Right::Previews) {
        return Reply::error(403, "the right previews");
    }
    // Closed (closed.rs): none of them.
    let shut = closed(db).await;
    let mut waiting = waiting();
    if req.query("dress").as_deref() != Some("1") {
        waiting.insert("game", doc! { "$ne": true });
    }
    let free = doc! { "$and": [waiting.clone(), { "$or": [{ "claimed": { "$exists": false } }, { "claimed.at": { "$lt": taken_since() } }] }] };
    let mut out = Vec::new();
    // (Those nothing has any more are passed by, however many.)
    while out.len() < n {
        let mut f = open(free.clone(), &shut);
        if let Some(keys) = &only {
            f.insert("_id", doc! { "$in": keys, "$nin": &shut });
        }
        let got = a.find_one_and_update(f, doc! { "$set": { "claimed": { "by": &me.id, "at": DateTime::now() } } }).sort(order()).await;
        let Ok(Some(asset)) = got else { break };
        let Ok(key) = asset.get_str("_id") else { continue };
        let made = if asset.get_str("kind") == Ok(crate::looks::KIND) { look_of(key, &asset).await } else { post_of(key).await };
        match made {
            Some(m) => out.push(m),
            None => {
                let _ = a.update_one(doc! { "_id": key }, doc! { "$set": { "preview_failed": NO_POST }, "$unset": { "claimed": "" } }).await;
            }
        }
    }
    let mut all = open(waiting, &shut);
    if let Some(keys) = &only {
        all.insert("_id", doc! { "$in": keys, "$nin": &shut });
    }
    let left = a.count_documents(all).await.unwrap_or(0);
    Reply::json(200, serde_json::json!({ "models": out, "left": left }).to_string())
}

/// A post's models: its elements' (their portraits too) and its model files'.
async fn models_of(p: &Document) -> Vec<String> {
    let mut keys: Vec<String> = crate::elements::of_post(p).iter().flat_map(|b| [b.model.clone(), b.portrait.clone()]).flatten().collect();
    let ids: Vec<String> = p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    keys.extend(crate::files::by_ids(&ids).await.iter().filter(|f| f.get_str("as") == Ok("asset")).filter(|f| f.get_str("name").is_ok_and(|n| { let n = n.to_ascii_lowercase(); n.ends_with(".mdx") || n.ends_with(".mdl") })).filter_map(|f| f.get_str("sha256").ok().map(String::from)));
    keys.sort();
    keys.dedup();
    keys
}

/// The model `key` as a maker draws it: its post (none: a map's; in no
/// map either: not drawn), its name; the game's its path in the game, a user's where its bytes are
/// (with its textures' paths written in, assets.rs `given`) and its
/// textures' (the game's: in the maker's game).
async fn post_of(key: &str) -> Option<serde_json::Value> {
    let post = crate::assets::posts_of(&[key.to_string()]).await.remove(key).map(|p| p.0);
    if post.is_none() && !crate::map_files::has(key).await {
        return None;
    }
    let name = file_of(key).await;
    let turn = turn_at(post.as_deref(), key).await;
    if let Some(path) = crate::game_files::path(key) {
        let m = serde_json::json!({ "key": key, "post": post, "name": name, "turn": turn, "gamepath": path });
        return Some(game(key, m, &crate::elements::usual(key).await).await);
    }
    let worn = crate::elements::usual(key).await;
    if post.is_none() {
        crate::map_files::lend(std::iter::once(key.to_string()).chain(worn.iter().filter_map(|s| s.key.clone())));
    }
    Some(serde_json::json!({ "key": key, "post": post, "name": name, "turn": turn, "model": format!("/api/assets/{key}/given"), "textures": textures(&worn) }))
}

/// From where the model `model` is drawn, degrees round it from its front:
/// as the post its preview leads to says (`turn=`, elements.rs); another
/// post with it doesn't turn it for everyone.
async fn turn_at(post: Option<&str>, model: &str) -> i32 {
    let (Some(db), Some(id)) = (crate::db(), post.and_then(|p| mongodb::bson::oid::ObjectId::parse_str(p).ok())) else { return 0 };
    match db.collection::<Document>("post").find_one(doc! { "_id": id }).projection(doc! { "elements": 1 }).await {
        Ok(Some(p)) => crate::elements::turn_in(&crate::elements::of_post(&p), model),
        _ => 0,
    }
}

/// The post `p` written, its looks `looks`: the previews of its models
/// drawn from elsewhere than they're to be now ([`turn_at`]; `preview_turn`
/// what they were drawn by) made again.
pub async fn turned(p: &Document, looks: &[String]) {
    use futures_util::TryStreamExt;
    let Some(a) = assets() else { return };
    let list = crate::elements::of_post(p);
    let keys: Vec<&str> = list.iter().filter_map(|e| e.model.as_deref()).chain(looks.iter().map(String::as_str)).collect();
    if keys.is_empty() {
        return;
    }
    let mut f = doc! { "_id": { "$in": &keys }, "kind": drawn(), "preview": { "$exists": true } };
    // (Most say nothing: only what was turned once is looked at.)
    if list.iter().all(|e| e.turn.is_none()) {
        f.insert("preview_turn", doc! { "$exists": true });
    }
    let Ok(cur) = a.find(f).await else { return };
    let mut again = Vec::new();
    for r in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
        let Ok(key) = r.get_str("_id") else { continue };
        let (post, model) = match r.get_str("kind") == Ok(crate::looks::KIND) {
            true => (crate::looks::post_of(&r).await.map(|p| p.0), r.get_str("model").unwrap_or("")),
            false => (crate::assets::posts_of(&[key.to_string()]).await.remove(key).map(|p| p.0), key),
        };
        if turn_at(post.as_deref(), model).await != r.get_i32("preview_turn").unwrap_or(0) {
            again.push(key.to_string());
        }
    }
    stale(&again).await;
}

/// The game's model `model` handed out as `m`, with what it's dressed in
/// to wear `worn` (`dress`; none: as its file is).
async fn game(model: &str, mut m: serde_json::Value, worn: &[crate::assets::Slot]) -> serde_json::Value {
    let dress = crate::looks::dress(worn, &crate::elements::uploaded(model).await);
    if !dress.is_empty() {
        m["dress"] = dress.into_iter().map(|(slot, path)| serde_json::json!({ "slot": slot, "path": path })).collect();
    }
    m
}

/// A model's file's name.
async fn file_of(key: &str) -> String {
    crate::files::of_shas(&[key.to_string()]).await.first().and_then(|f| f.get_str("name").ok().map(String::from)).unwrap_or_else(|| format!("{key}.mdx"))
}

/// The look `key` (its record `r`) as a maker draws it: as [`post_of`], its
/// model's file's name, what it's called (`look`); none: no post has it.
async fn look_of(key: &str, r: &Document) -> Option<serde_json::Value> {
    let (post, _) = crate::looks::post_of(r).await?;
    let model = r.get_str("model").ok()?;
    let worn = crate::assets::slots_of(r);
    let turn = turn_at(Some(&post), model).await;
    if let Some(path) = crate::game_files::path(model) {
        let m = serde_json::json!({ "key": key, "post": post, "name": file_of(model).await, "look": r.get_str("name").ok(), "turn": turn, "gamepath": path });
        return Some(game(model, m, &worn).await);
    }
    // (A model only maps have, dressed by a post.)
    if crate::assets::posts_of(&[model.to_string()]).await.is_empty() {
        crate::map_files::lend(std::iter::once(model.to_string()).chain(worn.iter().filter_map(|s| s.key.clone())));
    }
    Some(serde_json::json!({ "key": key, "post": post, "name": file_of(model).await, "look": r.get_str("name").ok(), "turn": turn, "model": format!("/api/assets/{key}/given"), "textures": textures(&worn) }))
}

/// What's downloaded beside a model: each texture's path in it, its key,
/// whether it's the game's.
fn textures(worn: &[crate::assets::Slot]) -> Vec<serde_json::Value> {
    worn.iter()
        .filter_map(|s| {
            let k = s.key.as_deref()?;
            Some(serde_json::json!({ "path": s.path(), "key": k, "game": crate::game_files::path(k).is_some() }))
        })
        .collect()
}

/// PUT /api/previews/<key> (`previews`; JSON `{still, animation, turn}`: ids
/// of the asker's files, a still as pixels and its animation, a WebP, or
/// null; or `{failed: why}`): the model's preview kept, its files taking
/// none of the asker's room; or it marked as not made.
pub async fn put(req: &Req, key: &str) -> Reply {
    #[derive(serde::Deserialize)]
    struct Ask {
        still: Option<String>,
        animation: Option<String>,
        failed: Option<String>,
        /// Not in time, nothing said of the model: tried again next time.
        #[serde(default)]
        late: bool,
        drawer: Option<Drawer>,
        /// From where it's drawn (the claim's; an older maker says none).
        #[serde(default)]
        turn: i32,
    }
    let Some(me) = crate::roles::user(req).await else { return Reply::error(401, "sign in") };
    let Ok(ask) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "{still, animation} or {failed}") };
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::error(503, "no database") };
    // The right, else the one who claimed it (a post's writer: claim).
    if !me.can(Right::Previews) && !matches!(a.find_one(doc! { "_id": key, "claimed.by": &me.id }).await, Ok(Some(_))) {
        return Reply::error(403, "the right previews, or claimed by you");
    }
    if let Some(why) = ask.failed {
        let why: String = why.chars().take(300).collect();
        let (mut set, mut unset) = (doc! { "preview_failed": why }, doc! { "claimed": "", "preview_asked": "" });
        match ask.drawer.filter(|_| !ask.late) {
            Some(d) => set.insert("failed_v", d.doc()),
            None => unset.insert("failed_v", ""),
        };
        return match a.update_one(doc! { "_id": key, "kind": drawn() }, doc! { "$set": set, "$unset": unset }).await {
            Ok(r) if r.matched_count == 1 => Reply::json(200, "null".into()),
            _ => Reply::error(404, "no such model"),
        };
    }
    let Some(still) = ask.still else { return Reply::error(400, "a still") };
    let ids: Vec<&String> = std::iter::once(&still).chain(ask.animation.as_ref()).collect();
    let files = db.collection::<Document>("file");
    for id in &ids {
        let ok = files.count_documents(doc! { "_id": id.as_str(), "owner": &me.id, "image": true, "gone": { "$ne": true } }).await.unwrap_or(0) == 1;
        if !ok {
            return Reply::error(403, &format!("{id}: not an image of yours"));
        }
    }
    // The one it replaces (made again): its files gone after.
    let old = a.find_one(doc! { "_id": key, "kind": drawn() }).await.ok().flatten();
    let mut set = doc! { "preview": &still, "preview_by": &me.id, "preview_at": DateTime::now() };
    match &ask.animation {
        Some(an) => set.insert("animation", an),
        None => None,
    };
    let mut unset = doc! { "claimed": "", "preview_failed": "", "failed_v": "", "preview_stale": "", "preview_asked": "" };
    match ask.drawer {
        Some(d) => set.insert("preview_v", d.doc()),
        None => unset.insert("preview_v", ""),
    };
    match ask.turn.rem_euclid(360) {
        0 => unset.insert("preview_turn", ""),
        t => set.insert("preview_turn", t),
    };
    if ask.animation.is_none() {
        unset.insert("animation", "");
    }
    match a.update_one(doc! { "_id": key, "kind": drawn() }, doc! { "$set": set, "$unset": unset }).await {
        Ok(r) if r.matched_count == 1 => {}
        _ => return Reply::error(404, "no such model"),
    }
    // The site's, as the pictures a map's file gives (who made them:
    // `preview_by`): no one's room, and not content (`technical`).
    let _ = files.update_many(doc! { "_id": { "$in": &ids } }, doc! { "$set": { "owner": crate::files::FILE_BOT, "exempt": true, "charged": 0_i64, "technical": "model preview" } }).await;
    // The old preview's files, not the new ones: gone.
    if let Some(old) = &old {
        files_gone(old, &ids).await;
    }
    Reply::json(200, "null".into())
}

/// The files of the preview the record `r` has, but `kept`: gone.
pub async fn files_gone(r: &Document, kept: &[&String]) {
    let Some(db) = crate::db() else { return };
    let files = db.collection::<Document>("file");
    for k in ["preview", "animation"] {
        let Some(id) = r.get_str(k).ok().filter(|id| !kept.iter().any(|n| n.as_str() == *id)) else { continue };
        if let Ok(Some(f)) = files.find_one_and_delete(doc! { "_id": id, "technical": "model preview" }).await
            && let Ok(sha) = f.get_str("sha256")
        {
            crate::files::release(id, sha).await;
        }
    }
}

/// Names of portraits' files (`X_Portrait.mdx`), as a regex.
const PORTRAIT: &str = r"_portrait\.(mdx|mdl)$";

/// Which of `kind`'s previews are made again: those there, or with
/// `before` (ms) only those made before it (when isn't known: too).
fn to_redo(keys: Option<&[String]>, before: Option<i64>) -> Document {
    let mut f = doc! { "kind": drawn(), "preview": { "$exists": true } };
    if let Some(k) = keys {
        f.insert("_id", doc! { "$in": k });
    }
    if let Some(ms) = before {
        f.insert("preview_at", doc! { "$not": { "$gte": DateTime::from_millis(ms) } });
    }
    f
}

/// The previews of `keys` made again (made, or not made that time).
pub async fn stale(keys: &[String]) {
    let Some(a) = assets().filter(|_| !keys.is_empty()) else { return };
    let of = |k: &str| doc! { "_id": { "$in": keys }, "kind": drawn(), k: { "$exists": true } };
    for (which, set) in [("preview", doc! { "$set": { "preview_stale": true } }), ("preview_failed", doc! { "$unset": { "preview_failed": "", "failed_v": "" } })] {
        if let Err(e) = a.update_many(of(which), set).await {
            eprintln!("[previews] not marked: {e}");
        }
    }
}

/// POST /api/previews/again (`previews`): those that couldn't be made
/// (`preview_failed`) handed out once more, whatever failed: `{again}`,
/// how many.
pub async fn again(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let Some(a) = assets() else { return Reply::error(503, "no database") };
    match a.update_many(doc! { "kind": drawn(), "preview_failed": { "$exists": true } }, doc! { "$unset": { "preview_failed": "", "failed_v": "" } }).await {
        Ok(r) => Reply::json(200, serde_json::json!({ "again": r.modified_count }).to_string()),
        Err(e) => Reply::error(500, &e.to_string()),
    }
}

/// The models that are portraits, by any of their files' names, and their looks.
async fn portraits(db: &mongodb::Database) -> mongodb::error::Result<Vec<String>> {
    let named = doc! { "name": { "$regex": PORTRAIT, "$options": "i" }, "gone": { "$ne": true }, "sha256": { "$exists": true } };
    let mut keys = db.collection::<Document>("file").distinct("sha256", named).await?;
    keys.extend(db.collection::<Document>("asset").distinct("_id", doc! { "kind": crate::looks::KIND, "model": { "$in": &keys } }).await?);
    Ok(keys.iter().filter_map(|b| b.as_str().map(String::from)).collect())
}

/// The previews with nothing to see in them ([`BLANK`]): their stills.
async fn blanks(db: &mongodb::Database, a: &mongodb::Collection<Document>) -> mongodb::error::Result<Vec<Bson>> {
    let stills = a.distinct("preview", doc! { "kind": drawn(), "preview": { "$exists": true } }).await?;
    db.collection::<Document>("file").distinct("_id", doc! { "_id": { "$in": stills }, "size": { "$lt": BLANK } }).await
}

/// What a drawer of the version `v` (`of`: `model`, `portrait`, `blank`) makes again
/// among `ids`, and what it tries again: what a lower one made (one not
/// said: the first), what a lower one couldn't (one not said: any).
fn outdated(of: &str, v: i32, ids: &Document) -> (Option<Document>, Document) {
    let lower = doc! { "$not": { "$gte": v } };
    let made = (v > 1).then(|| doc! { "_id": ids, "kind": drawn(), "preview": { "$exists": true }, "preview_stale": { "$ne": true }, format!("preview_v.{of}"): &lower });
    (made, doc! { "_id": ids, "kind": drawn(), "preview_failed": { "$exists": true }, format!("failed_v.{of}"): lower })
}

/// POST /api/previews/start `{model, portrait}` (`previews`): a maker
/// begins, drawing by these versions ([`Drawer`], `blank` and `dress` with them): what lower ones made is
/// marked to be made again, what they couldn't is tried again: how many,
/// `{outdated, again}`.
pub async fn start(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let Ok(d) = serde_json::from_slice::<Drawer>(&req.body) else { return Reply::error(400, "{model, portrait}: the versions they're drawn by") };
    let (Some(a), Some(db)) = (assets(), crate::db()) else { return Reply::error(503, "no database") };
    let done = async {
        // The looks there are, all of them (looks.rs).
        crate::looks::all().await;
        let faces = portraits(db).await?;
        let (mut old, mut again) = (0, 0);
        let dressed = crate::looks::game_dressed().await;
        for (of, v, ids) in [("model", d.model, doc! { "$nin": &faces }), ("portrait", d.portrait, doc! { "$in": &faces }), ("dress", d.dress, doc! { "$in": &dressed })] {
            let (made, failed) = outdated(of, v, &ids);
            if let Some(f) = made {
                old += a.update_many(f, doc! { "$set": { "preview_stale": true } }).await?.modified_count;
            }
            again += a.update_many(failed, doc! { "$unset": { "preview_failed": "", "failed_v": "" } }).await?.modified_count;
        }
        let (made, failed) = outdated("blank", d.blank, &doc! { "$exists": true });
        if let Some(mut f) = made {
            f.insert("preview", doc! { "$in": blanks(db, &a).await? });
            old += a.update_many(f, doc! { "$set": { "preview_stale": true } }).await?.modified_count;
        }
        again += a.update_many(failed, doc! { "$unset": { "preview_failed": "", "failed_v": "" } }).await?.modified_count;
        Ok::<_, mongodb::error::Error>(serde_json::json!({ "outdated": old, "again": again }))
    };
    match done.await {
        Ok(v) => Reply::json(200, v.to_string()),
        Err(e) => Reply::error(500, &e.to_string()),
    }
}

/// The most models marked by hand at once.
const ASKED_MAX: usize = 500;

/// Models marked by hand: made again before all others, or (`off`) not
/// after all (one without a preview still waits for it): how many.
async fn asked(a: &mongodb::Collection<Document>, keys: &[String], off: bool) -> mongodb::error::Result<u64> {
    let of = doc! { "_id": { "$in": keys }, "kind": drawn() };
    if off {
        return Ok(a.update_many(of, doc! { "$unset": { "preview_stale": "", "preview_asked": "" } }).await?.matched_count);
    }
    let mut made = of.clone();
    made.insert("preview", doc! { "$exists": true });
    a.update_many(made, doc! { "$set": { "preview_stale": true } }).await?;
    Ok(a.update_many(of, doc! { "$set": { "preview_asked": DateTime::now() }, "$unset": { "preview_failed": "", "failed_v": "" } }).await?.matched_count)
}

/// GET /api/previews/state/<key> (`previews`): how a model's preview is,
/// `{waiting, failed}` (`failed` why it wasn't made).
pub async fn state(req: &Req, key: &str) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    match crate::assets::record(key).await.filter(|r| matches!(r.get_str("kind"), Ok("model" | crate::looks::KIND))) {
        Some(r) => Reply::json(200, serde_json::json!({ "waiting": waits(&r), "failed": r.get_str("preview_failed").ok() }).to_string()),
        None => Reply::error(404, "no such model"),
    }
}

/// Whether the asset is one of [`waiting`].
fn waits(r: &Document) -> bool {
    !r.contains_key("preview_failed") && (!r.contains_key("preview") || r.get_bool("preview_stale").unwrap_or(false))
}

/// Which of the models `keys` wait to be made again (an old one shown).
pub async fn again_of(keys: &[String]) -> std::collections::HashSet<String> {
    let Some(a) = assets().filter(|_| !keys.is_empty()) else { return Default::default() };
    a.distinct("_id", doc! { "_id": { "$in": keys }, "preview": { "$exists": true }, "preview_stale": true, "preview_failed": { "$exists": false } }).await.unwrap_or_default().iter().filter_map(|b| b.as_str().map(String::from)).collect()
}

/// Models a page of [`queue`].
const PAGE: i64 = 60;

/// GET /api/previews/queue?state=waiting|failed&offset= (`previews`): the
/// models that wait, as they're handed out, or that weren't made:
/// `{files, total, waiting, failed, made}` (tiles, map_files.rs `shown`,
/// and `failed` why, `taken`: being drawn now, `again`: it has an old
/// one); closed ones aside.
pub async fn queue(req: &Req) -> Reply {
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let (Some(db), Some(a)) = (crate::db(), assets()) else { return Reply::error(503, "no database") };
    let shut = closed(db).await;
    let open = |f: Document| open(f, &shut);
    let (wait, fail) = (open(waiting()), open(doc! { "kind": drawn(), "preview_failed": { "$exists": true, "$ne": NO_POST } }));
    let made = open(doc! { "kind": drawn(), "preview": { "$exists": true }, "preview_failed": { "$exists": false }, "preview_stale": { "$ne": true } });
    let failed = req.query("state").as_deref() == Some("failed");
    let offset = req.query("offset").and_then(|o| o.parse::<u64>().ok()).unwrap_or(0);
    let mut order = order();
    order.insert("_id", 1);
    let page = async {
        use futures_util::TryStreamExt;
        let c = a.find(if failed { fail.clone() } else { wait.clone() }).projection(doc! { "kind": 1, "preview": 1, "preview_failed": 1, "claimed": 1 }).sort(order).skip(offset).limit(PAGE).await?;
        let page: Vec<Document> = c.try_collect().await?;
        let (w, f, m) = tokio::try_join!(async { a.count_documents(wait.clone()).await }, async { a.count_documents(fail.clone()).await }, async { a.count_documents(made).await })?;
        Ok::<_, mongodb::error::Error>((page, w, f, m))
    };
    let (page, w, f, m) = match page.await {
        Ok(x) => x,
        Err(e) => return Reply::error(500, &e.to_string()),
    };
    let since = taken_since();
    let keys: Vec<(String, String)> = page.iter().filter_map(|d| Some((d.get_str("_id").ok()?.to_string(), d.get_str("kind").unwrap_or("model").to_string()))).collect();
    let mut tiles = crate::map_files::shown(&keys, &Default::default()).await;
    for (t, d) in tiles.iter_mut().zip(&page) {
        t["failed"] = serde_json::json!(d.get_str("preview_failed").ok());
        t["taken"] = serde_json::json!(d.get_document("claimed").is_ok_and(|c| c.get_datetime("at").is_ok_and(|at| *at > since)));
    }
    Reply::json(200, serde_json::json!({ "files": tiles, "total": if failed { f } else { w }, "waiting": w, "failed": f, "made": m }).to_string())
}

/// POST /api/previews/redo (`previews`): previews to be made again, those
/// not made tried again too: `{keys}` these ([`asked`]; `off`: not after
/// all), else all, with `?portraits=1` portraits' only, `?before=<ms>`
/// those made before a time only: how many are marked, `{marked}`.
pub async fn redo(req: &Req) -> Reply {
    #[derive(serde::Deserialize)]
    struct Ask {
        keys: Vec<String>,
        #[serde(default)]
        off: bool,
    }
    if let Err(r) = crate::roles::need(req, Right::Previews).await {
        return r;
    }
    let (Some(a), Some(db)) = (assets(), crate::db()) else { return Reply::error(503, "no database") };
    if !req.body.is_empty() {
        let Ok(ask) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "{keys, off}") };
        if ask.keys.len() > ASKED_MAX {
            return Reply::error(400, &format!("{ASKED_MAX} at once at most"));
        }
        return match asked(&a, &ask.keys, ask.off).await {
            Ok(n) => Reply::json(200, serde_json::json!({ "marked": n }).to_string()),
            Err(e) => Reply::error(500, &e.to_string()),
        };
    }
    let before = match req.query("before").map(|b| b.parse::<i64>()) {
        Some(Err(_)) => return Reply::error(400, "before: milliseconds"),
        b => b.and_then(Result::ok),
    };
    let keys: Option<Vec<String>> = if req.query("portraits").is_some() {
        match portraits(db).await {
            Ok(k) => Some(k),
            Err(e) => return Reply::error(500, &e.to_string()),
        }
    } else {
        None
    };
    let marked = a.update_many(to_redo(keys.as_deref(), before), doc! { "$set": { "preview_stale": true } }).await.map_or(0, |r| r.modified_count);
    let mut not_made = doc! { "kind": drawn(), "preview_failed": { "$exists": true } };
    if let Some(k) = &keys {
        not_made.insert("_id", doc! { "$in": k });
    }
    let failed = a.update_many(not_made, doc! { "$unset": { "preview_failed": "", "failed_v": "" } }).await.map_or(0, |r| r.modified_count);
    Reply::json(200, serde_json::json!({ "marked": marked, "failed_again": failed }).to_string())
}

/// The previews of the models `keys`: key → (still, animation) file ids.
pub async fn of(keys: &[String]) -> std::collections::HashMap<String, (String, Option<String>)> {
    use futures_util::TryStreamExt;
    let mut out = std::collections::HashMap::new();
    let Some(a) = assets() else { return out };
    if keys.is_empty() {
        return out;
    }
    let Ok(cur) = a.find(doc! { "_id": { "$in": keys }, "preview": { "$exists": true } }).projection(doc! { "preview": 1, "animation": 1 }).await else { return out };
    for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
        if let (Ok(k), Ok(p)) = (d.get_str("_id"), d.get_str("preview")) {
            out.insert(k.to_string(), (p.to_string(), d.get_str("animation").ok().map(String::from)));
        }
    }
    out
}

#[cfg(test)]
#[path = "previews.test.rs"]
mod tests;
