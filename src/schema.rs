//! The database's schema: every collection the site keeps, what each of
//! its documents holds. The one place to read it (people and
//! assistants alike); the code writing a collection follows it.
//!
//! At start ([`ensure`]) each collection is made if it isn't there and
//! given its schema as Mongo's validator (`$jsonSchema`, by `collMod`
//! when it is), so the database is as this file says. For now in
//! `warn`: a write that doesn't fit is kept and logged by Mongo, not
//! refused (`error` once every document fits). Then every collection is
//! checked whole: the documents that don't fit counted and a few shown
//! (fields the schema hasn't, required ones missing), and collections
//! the schema doesn't name said.
//!
//! A field's types are BSON's: `string`, `objectId`, `date`, `bool`,
//! `int`/`long` (numbers: either), `array`, `object`, `null`.
//! `additionalProperties: false` everywhere: a field nobody wrote here
//! is a tail, and shows.

use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc};

const NUM: [&str; 2] = ["int", "long"];

/// A field of a type (or types), with what it is.
fn f(types: &[&str], about: &str) -> Document {
    let t: Bson = if types.len() == 1 { types[0].into() } else { types.iter().map(|t| Bson::String((*t).into())).collect::<Vec<_>>().into() };
    doc! { "bsonType": t, "description": about }
}

/// An array of a type.
fn list(of: &[&str], about: &str) -> Document {
    let mut d = f(&["array"], about);
    let t: Bson = if of.len() == 1 { of[0].into() } else { of.iter().map(|t| Bson::String((*t).into())).collect::<Vec<_>>().into() };
    d.insert("items", doc! { "bsonType": t });
    d
}

/// One of some strings.
fn one_of(values: &[&str], about: &str) -> Document {
    doc! { "enum": values.to_vec(), "description": about }
}

/// A document: its fields, the required ones.
fn obj(required: &[&str], fields: Vec<(&str, Document)>) -> Document {
    let mut props = Document::new();
    for (k, v) in fields {
        props.insert(k, v);
    }
    let mut d = doc! { "bsonType": "object", "properties": props, "additionalProperties": false };
    // Mongo refuses an empty `required`.
    if !required.is_empty() {
        d.insert("required", required.to_vec());
    }
    d
}

/// Every collection: its name, what it is, its schema.
pub fn all() -> Vec<(&'static str, &'static str, Document)> {
    let post_fields = || {
        vec![
            ("_id", f(&["objectId"], "the post's id (when it was made)")),
            ("author", f(&["string"], "who posted it: a Discord id, or a bot's (b + 11 of a-zA-Z0-9)")),
            ("text", f(&["string"], "its text, its elements in it (<tags>, <author>, <map> ...)")),
            (
                "access",
                obj(
                    &["closed", "by", "at", "why"],
                    vec![
                        ("closed", f(&["bool"], "its files closed, or opened again (closed.rs): what was done last")),
                        ("by", f(&["string"], "")),
                        ("at", f(&["date"], "")),
                        ("why", f(&["string"], "")),
                    ],
                ),
            ),
            ("title", f(&["string"], "its title (a comment has none)")),
            ("tags", list(&["string"], "its tags' canonical ids (tag)")),
            ("answers", list(&["objectId"], "the posts it answers (a graph)")),
            ("files", list(&["string"], "its files' ids (file)")),
            ("credits", list(&["string"], "the authors its <author>s name, as written")),
            ("credit_keys", list(&["string"], "credits' keys: trimmed, spaces one, lowercase")),
            ("lang", f(&["string", "null"], "the language it's written in (<lang>), none: null")),
            ("kind", f(&["string", "null"], "map, model, texture, declaration, or null")),
            ("idents", list(&["string"], "the names its code has (declarations.rs)")),
            ("gamepaths", list(&["string"], "the game's paths its asset replaces (<gamepath>), as keys: t:/m: and the path without case or extension (assets.rs)")),
            ("replaces", list(&["string"], "the textures it can stand for (<replaces>): their keys (assets.rs)")),
            ("variation", f(&["string"], "a model's post (or a game's texture's) with <replaces>: the key of its own texture, a variation of `replaces` (assets.rs Kin)")),
            ("replaces_posts", list(&["objectId"], "those textures' posts")),
            ("elements", list(&["object"], "what its files are for, worked out of them (elements.rs): {name, model, portrait, icon, at: the point it's worn at, slot: what of the worn it is, slots: [{slot, name, key}], swaps: [{from, to}], paths: [{path, key}]}")),
            ("element_keys", list(&["string"], "every asset its elements name")),
            ("others", list(&["object"], "other posts' models shown with its own (<elements>, elements.rs Other): {post, n: one of its elements; none: all}")),
            ("carrier", f(&["string"], "an attachment's: what it's shown on (<carrier>, carrier.rs): `<post>`, `<post>.<n>`, a model's key or nothing (the site's villager), `?at=<point>&seq=<n>`")),
            ("preview", f(&["string"], "a map's preview: a file's id")),
            ("minimap", f(&["string"], "a map's minimap: a file's id")),
            ("rev", f(&NUM, "its version (post_rev), 0 the first")),
            ("edited", f(&["date"], "when its text last changed")),
            ("book_links", list(&["objectId", "null"], "a book's sidebar links: each a post or null (series.rs)")),
            ("import", obj(&[], vec![("book", f(&["objectId"], "the book's post it was imported into")), ("path", f(&["string"], "its file's path in the book"))])),
        ]
    };
    vec![
        ("post", "Everything on the site: maps, models, articles, comments (posts.rs).", obj(&["_id", "author", "text"], post_fields())),
        (
            "post_rev",
            "Every version of a post's text, whole (history.rs).",
            obj(
                &["_id", "post", "rev", "text"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("post", f(&["objectId"], "the post")),
                    ("rev", f(&NUM, "its number, 0 the first")),
                    ("text", f(&["string"], "the text then")),
                    ("by", f(&["string"], "who wrote it")),
                    ("at", f(&["date"], "when")),
                    ("how", one_of(&["post", "edit", "proposal", "revert", "site", "start"], "made how (site: by the site itself)")),
                    ("of", f(&NUM, "a revert's: the version it went back to")),
                    ("added", f(&NUM, "lines added")),
                    ("removed", f(&NUM, "lines removed")),
                    ("files", list(&["string"], "the files then, in order (none kept: as the text's <files> said)")),
                    ("files_added", f(&NUM, "files added")),
                    ("files_removed", f(&NUM, "files taken out")),
                    ("authors_added", list(&["string"], "<author>s it added")),
                    ("authors_removed", list(&["string"], "<author>s it removed")),
                    ("took", list(&["object"], "the edits proposed it took: {proposal, by}")),
                    ("gone", f(&["date"], "its post deleted: when (swept with it)")),
                ],
            ),
        ),
        (
            "moved",
            "A post put into another: its address leads there (moved.rs).",
            obj(
                &["_id", "to", "keys", "at"],
                vec![
                    ("_id", f(&["objectId"], "the post that was")),
                    ("to", f(&["objectId"], "the post it is in now")),
                    ("keys", list(&["string"], "the assets it had: which of the other's a <replaces> of it means")),
                    ("at", f(&["date"], "when")),
                ],
            ),
        ),
        (
            "post_gone",
            "A deleted post, restorable for 30 days, then swept with its tails (history.rs).",
            obj(
                &["_id", "post", "at"],
                vec![
                    ("_id", f(&["objectId"], "the post's id")),
                    ("post", obj(&["_id", "author", "text"], post_fields())),
                    ("by", f(&["string"], "who deleted it")),
                    ("at", f(&["date"], "when")),
                    ("sweeping", f(&["bool"], "the sweep has it: no restore")),
                    ("restoring", f(&["date"], "a restore has it (since): no sweep")),
                ],
            ),
        ),
        (
            "proposal",
            "A change proposed to a post: tags, an author, an edit, a translation (proposals.rs, edits.rs, translations.rs).",
            obj(
                &["_id", "post", "what", "state"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("post", f(&["objectId"], "the post it changes")),
                    ("from", f(&["objectId"], "the answer proposing it")),
                    ("by", f(&["string"], "who proposed it")),
                    ("what", one_of(&["tags", "author", "edit", "translation"], "what it changes")),
                    ("op", one_of(&["add", "rm", "set"], "")),
                    ("value", f(&["string"], "the tag, the author, the translation's language")),
                    ("state", one_of(&["open", "accepted", "rejected"], "")),
                    ("votes", f(&["object"], "user id: true for, false against")),
                    ("decided_by", f(&["string"], "")),
                    ("decided", f(&["date"], "")),
                    ("base", f(&NUM, "an edit's: the version it was made on")),
                    ("was", f(&["string"], "an edit's: the text it was made on")),
                    ("text", f(&["string"], "an edit's: the text proposed")),
                    ("taken", list(&["object"], "an edit's pieces taken: {rev, changes, by, at}")),
                    ("source", f(&["string"], "a translation's: the language it's from")),
                    ("units", f(&["array", "object"], "a translation's units")),
                ],
            ),
        ),
        (
            "file",
            "An upload: its bytes are a blob's (files.rs).",
            obj(
                &["_id", "owner", "name", "size", "sha256"],
                vec![
                    ("_id", f(&["string"], "11 of a-zA-Z0-9: /files/<id>/<name>")),
                    ("owner", f(&["string"], "who uploaded it")),
                    ("name", f(&["string"], "its name as shown")),
                    ("original", f(&["string"], "its name as it came")),
                    ("size", f(&NUM, "bytes")),
                    ("sha256", f(&["string"], "its blob")),
                    ("as", one_of(&["file", "pixels", "asset"], "kept as its bytes, as what it shows, or as an asset (assets.rs)")),
                    ("type", f(&["string"], "its MIME type")),
                    ("image", f(&["bool"], "")),
                    ("exempt", f(&["bool"], "not counted in its owner's limit")),
                    ("game", f(&["bool"], "the game's file: shown, never given (the right game_files)")),
                    ("created", f(&["date"], "")),
                    ("uploading", f(&["bool"], "not finished")),
                    ("charged", f(&NUM, "what it took of its owner's room")),
                    ("technical", f(&["string"], "made by the site or a tool, not content: what (\"map picture\", \"model preview\")")),
                    ("version", f(&["string"], "a semantic version")),
                    ("map", f(&["string"], "a map's version: the map's post")),
                    ("settle", f(&["string"], "a map whose versions are to be settled")),
                    ("replaced_by", f(&["string"], "the newer version replacing it")),
                    ("replaced", f(&["date"], "")),
                    ("slots", list(&["object"], "a model's (an asset): what this upload is dressed in: {slot, name: as it asked for it, key: the asset, none: missing} (assets.rs)")),
                    ("asset_keys", list(&["string"], "a map's: the assets its assets.bni makes (what keeps them on the site: assets.rs used)")),
                    ("kept", f(&["bool"], "the site's, for what's made of it (an element, a model): nobody's file has it any more")),
                    ("gone", f(&["date", "bool"], "its bytes gone (the record kept, for the links)")),
                ],
            ),
        ),
        (
            "report",
            "A complaint of a post, or a letter from /contact (reports.rs).",
            obj(
                &["_id", "why", "state"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("post", f(&["objectId"], "the post complained of (gone for good: the complaint too); a letter's may be none")),
                    ("by", f(&["string"], "who complained (none: not signed in)")),
                    ("why", f(&["string"], "")),
                    ("contact", f(&["string"], "a letter's: how to answer them, as they wrote it")),
                    ("at", f(&["date"], "when, the last said")),
                    ("state", one_of(&["open", "closed"], "")),
                    ("decided_by", f(&["string"], "who closed it")),
                    ("decided", f(&["date"], "")),
                    ("answer", f(&["string"], "what was done")),
                ],
            ),
        ),
        (
            "asset",
            "A texture or a model of the asset store, gone with its blob (assets.rs).",
            obj(
                &["_id", "kind", "ext"],
                vec![
                    ("_id", f(&["string"], "its key, its blob's: a texture's first mip's pixels1, a model's MDX SHA-256 without the paths it names; a look's: of its model and all it wears (looks.rs)")),
                    ("kind", one_of(&["texture", "model", "look"], "")),
                    ("model", f(&["string"], "a look's: whose, the model's key")),
                    ("slots", list(&["object"], "a look's: what it wears (a file's slots)")),
                    ("name", f(&["string"], "a look's: what its first post calls it")),
                    ("posts", list(&["objectId"], "a look's: the posts it's in (gone with the last)")),
                    ("ext", f(&["string"], "its file's extension (a model's: mdx)")),
                    ("width", f(&NUM, "a texture's")),
                    ("height", f(&NUM, "a texture's")),
                    ("light", f(&NUM, "a texture's perceptual hash of its light (u64 bits)")),
                    ("alpha", f(&NUM, "a texture's 8x8 alpha mask (u64 bits)")),
                    ("small", f(&["binData"], "a texture's light 16x16, a byte each; an icon's without its frame (assets.rs small)")),
                    ("parts", list(&["string"], "a model's parts that weigh in its likeness (mdx-rs parts): kind:hash")),
                    ("parts_v", f(&NUM, "which parts those are (assets.rs PARTS_V)")),
                    ("places", list(&["string"], "a model's places a file goes: a texture's 0, 1 ..., an emitter's model's e0 ... (a file's slots)")),
                    ("preview", f(&["string"], "a model's still (a file id, pixels; previews.rs)")),
                    ("animation", f(&["string"], "a model's Stand going round (a file id, an animated WebP)")),
                    ("preview_by", f(&["string"], "who made them")),
                    ("preview_at", f(&["date"], "")),
                    ("claimed", obj(&["by", "at"], vec![("by", f(&["string"], "")), ("at", f(&["date"], ""))])),
                    ("preview_stale", f(&["bool"], "its preview to be made again")),
                    ("preview_failed", f(&["string"], "why its preview wasn't made (not handed out again)")),
                    ("preview_asked", f(&["date"], "asked by hand to be made again: before others")),
                    ("preview_v", f(&["object"], "the versions of the drawing it was made by (previews.rs Drawer)")),
                    ("failed_v", f(&["object"], "the versions it failed by")),
                    ("from_map", f(&["bool"], "known only from maps: in no post yet (map_files.rs)")),
                ],
            ),
        ),
        (
            "blob",
            "Bytes on disk, once each (files.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["string"], "SHA-256: FILES_DIR/<first 2>/<hash>")),
                    ("files", list(&["string"], "the files with these bytes")),
                    ("size", f(&NUM, "")),
                    ("short", f(&["string"], "its short id (/d/... derived content)")),
                ],
            ),
        ),
        (
            "user",
            "Who signs in: Discord's users and the site's bots (auth.rs, bots.rs, roles.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["string"], "a Discord id, or a bot's (b + 11 of a-zA-Z0-9)")),
                    ("username", f(&["string"], "")),
                    ("global_name", f(&["string", "null"], "the name shown")),
                    ("avatar", f(&["string", "null"], "Discord's avatar hash")),
                    ("picture", f(&["string"], "a bot's avatar: a URL")),
                    ("seen", f(&["date"], "last signed in")),
                    ("joined", f(&["date"], "")),
                    ("superadmin", f(&["bool"], "set by hand only")),
                    ("bot", f(&["bool"], "")),
                    ("made_by", f(&["string"], "a bot's maker")),
                    ("hidden", list(&["array"], "tag sets hidden (hidden.rs)")),
                    ("theme", f(&["object"], "the site's theme (auth.rs theme): mode, light, dark, accent-light, accent-dark, palette-light / palette-dark (the launcher's)")),
                ],
            ),
        ),
        (
            "session",
            "A sign-in: a browser's, or a token (VS Code's, an assistant's, a bot's) (auth.rs, oauth.rs).",
            obj(
                &["_id", "user"],
                vec![
                    ("_id", f(&["string"], "the key's SHA-256")),
                    ("user", f(&["string"], "")),
                    ("created", f(&["date"], "")),
                    ("expires", f(&["date"], "a browser's: gone then (TTL)")),
                    ("kind", one_of(&["token"], "a token's")),
                    ("used", f(&["date"], "a token's: last used")),
                    ("name", f(&["string"], "a token's: what it's for")),
                    ("client", f(&["string"], "an assistant's token: its oauth_client")),
                    ("rights", list(&["string"], "an assistant's token: the rights given it")),
                ],
            ),
        ),
        (
            "oauth_client",
            "An assistant registered (oauth.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["string"], "")),
                    ("name", f(&["string"], "")),
                    ("redirect_uris", list(&["string"], "")),
                    ("created", f(&["date"], "")),
                ],
            ),
        ),
        (
            "oauth_code",
            "An authorization code: 10 minutes, once (oauth.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["string"], "the code's SHA-256")),
                    ("client", f(&["string"], "")),
                    ("user", f(&["string"], "")),
                    ("redirect_uri", f(&["string"], "")),
                    ("challenge", f(&["string"], "PKCE S256")),
                    ("resource", f(&["string", "null"], "")),
                    ("rights", list(&["string"], "")),
                    ("expires", f(&["date"], "gone then (TTL)")),
                ],
            ),
        ),
        (
            "notification",
            "A user answered or mentioned (notify.rs).",
            obj(
                &["_id", "user"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("user", f(&["string"], "whose")),
                    ("kind", f(&["string"], "")),
                    ("post", f(&["objectId"], "")),
                    ("from", f(&["string"], "who")),
                    ("read", f(&["bool"], "")),
                ],
            ),
        ),
        (
            "chat",
            "A line said in a room kept (global, map:<post>) (chat.rs).",
            obj(
                &["_id", "room", "user", "text"],
                vec![
                    ("_id", f(&["objectId"], "when")),
                    ("room", f(&["string"], "")),
                    ("user", f(&["string"], "")),
                    ("name", f(&["string"], "the name then")),
                    ("text", f(&["string"], "")),
                ],
            ),
        ),
        (
            "tag",
            "A tag: its canonical id, names, spellings (tags.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["string"], "the canonical id")),
                    ("names", f(&["object"], "language: name")),
                    ("keys", list(&["string"], "every spelling that means it, normalized")),
                    ("lang", f(&["string"], "a tag made by a post: its poster's language")),
                ],
            ),
        ),
        (
            "author",
            "A person posts name, and their profiles (authors.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("name", f(&["string"], "shown")),
                    ("names", list(&["string"], "")),
                    ("keys", list(&["string"], "names' keys: an alias one person's")),
                    ("hive", f(&NUM, "Hive Workshop's member number")),
                    ("xgm", f(&["string"], "XGM's name")),
                    ("email", f(&["string"], "")),
                    ("site", f(&["string"], "their own site's address")),
                    ("user", f(&["string"], "this site's user")),
                ],
            ),
        ),
        (
            "maps",
            "A map post's row, made of its newest map file (maps.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["objectId"], "the map's post")),
                    ("title", f(&["string"], "")),
                    ("tags", list(&["string"], "")),
                    ("author", f(&["string"], "the poster's id")),
                    ("poster", f(&["string"], "the poster's name")),
                    ("preview", f(&["string", "null"], "a URL")),
                    ("minimap", f(&["string", "null"], "a URL")),
                    ("file", f(&["string"], "")),
                    ("sha", f(&["string", "null"], "its bytes: map_files' record")),
                    ("file_name", f(&["string"], "")),
                    ("size", f(&NUM, "")),
                    ("version", f(&["string", "null"], "")),
                    ("read", f(&["bool"], "its w3i read")),
                    ("name", f(&["string"], "the w3i's")),
                    ("map_author", f(&["string"], "the w3i's")),
                    ("description", f(&["string"], "the w3i's")),
                    ("players", f(&NUM, "")),
                    ("layout", f(&["string"], "")),
                    ("forces", list(&["string"], "")),
                    ("updated", f(&["date"], "")),
                ],
            ),
        ),
        (
            "map_files",
            "What a map is made of: its models and textures (map_files.rs), gone once no map post has these bytes.",
            obj(
                &["_id", "v", "state"],
                vec![
                    ("_id", f(&["string"], "the map's bytes' SHA-256")),
                    ("v", f(&NUM, "how it was read (map_files.rs V)")),
                    ("state", one_of(&["keeping", "read", "failed"], "keeping: its files being put on the disk (a reboot: done again)")),
                    ("why", f(&["string"], "why it wasn't read")),
                    ("at", f(&["date"], "")),
                    ("files", list(&["object"], "each file: {path (none: its name isn't known), key, kind: texture, model; game: the game's own; slots: what a model wears there}")),
                    ("keys", list(&["string"], "its assets, each once, to be found by")),
                    ("unread", list(&["object"], "{path, why}: not what their names say")),
                    ("lost", f(&NUM, "files nobody knows what they are")),
                ],
            ),
        ),
        (
            "declarations",
            "A declaration of the game's scripts and its post: one post a name (declarations.rs).",
            obj(
                &["_id", "post"],
                vec![
                    ("_id", f(&["string"], "its name")),
                    ("post", f(&["objectId"], "")),
                    ("declaration", f(&["string"], "one line of JASS")),
                    ("kind", f(&["string"], "native, function, type, global")),
                    ("params", list(&["string"], "its arguments")),
                ],
            ),
        ),
        (
            "settings",
            "The site's settings, a document a setting (files.rs: limits).",
            obj(
                &["_id"],
                vec![
                    ("_id", one_of(&["limits"], "")),
                    ("user", f(&NUM, "a user's files together, bytes")),
                    ("total", f(&NUM, "the server's")),
                    ("file", f(&NUM, "a file")),
                    ("image", f(&NUM, "an image")),
                ],
            ),
        ),
        (
            "grant",
            "A token of a right (roles.rs): given, never changed; taken back (kept) or run out. The log of rights.",
            obj(
                &["_id", "to", "right", "at"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("to", f(&["string"], "whose")),
                    ("right", f(&["string"], "roles.rs RIGHTS")),
                    ("by", f(&["string", "null"], "who gave it; null: made of the rights users had before tokens")),
                    ("at", f(&["date"], "")),
                    ("expires", f(&["date", "null"], "null: for good")),
                    ("revoked", obj(&["by", "at"], vec![("by", f(&["string"], "")), ("at", f(&["date"], ""))])),
                ],
            ),
        ),
        (
            "closed",
            "A file's bytes closed (closed.rs): given to no one, in whatever post; opened again: gone from here.",
            obj(
                &["_id", "post", "by", "at", "why"],
                vec![
                    ("_id", f(&["string"], "the bytes' SHA-256")),
                    ("post", f(&["objectId"], "the post it was closed at")),
                    ("by", f(&["string"], "")),
                    ("at", f(&["date"], "")),
                    ("why", f(&["string"], "")),
                ],
            ),
        ),
        (
            "meta",
            "Counters. `declarations`: raised as any declaration changes (declarations.rs): what the extension keeps by.",
            obj(&["_id"], vec![("_id", f(&["string"], "")), ("version", f(&NUM, ""))]),
        ),
        (
            "rights_log",
            "Rights given or taken before tokens (roles.rs), kept as it was.",
            obj(
                &["_id"],
                vec![
                    ("_id", f(&["objectId"], "")),
                    ("at", f(&["date"], "")),
                    ("by", f(&["string"], "")),
                    ("user", f(&["string"], "whose")),
                    ("given", list(&["string"], "")),
                    ("taken", list(&["string"], "")),
                ],
            ),
        ),
        (
            "discord_state",
            "The Discord bot's session, resumed after a restart (bot.rs).",
            obj(
                &["_id"],
                vec![
                    ("_id", one_of(&["bot_state"], "")),
                    ("session_id", f(&["string", "null"], "")),
                    ("sequence", f(&["long", "int", "null"], "")),
                ],
            ),
        ),
    ]
}

/// At start, after the migrations: every collection made and given its
/// schema, then checked whole (said, never refused).
pub async fn ensure(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let there = db.list_collection_names().await?;
    let all = all();
    for (name, _, schema) in &all {
        let validator = doc! { "$jsonSchema": schema.clone() };
        if there.iter().any(|n| n == name) {
            db.run_command(doc! { "collMod": *name, "validator": validator, "validationLevel": "strict", "validationAction": "warn" }).await?;
        } else {
            db.create_collection(*name)
                .validator(validator)
                .validation_level(mongodb::options::ValidationLevel::Strict)
                .validation_action(mongodb::options::ValidationAction::Warn)
                .await?;
        }
    }
    for n in &there {
        if !all.iter().any(|(name, ..)| name == n) {
            println!("[schema] {n}: a collection the schema doesn't name");
        }
    }
    for (name, _, schema) in &all {
        check(db, name, schema).await;
    }
    Ok(())
}

/// The documents of `name` that don't fit: counted, a few shown.
async fn check(db: &mongodb::Database, name: &str, schema: &Document) {
    let c = db.collection::<Document>(name);
    let unfit = doc! { "$nor": [{ "$jsonSchema": schema.clone() }] };
    let Ok(n) = c.count_documents(unfit.clone()).await else { return };
    if n == 0 {
        return;
    }
    println!("[schema] {name}: {n} documents don't fit");
    let Ok(cur) = c.find(unfit).limit(3).await else { return };
    let props = schema.get_document("properties").cloned().unwrap_or_default();
    let required: Vec<&str> = schema.get_array("required").map(|a| a.iter().filter_map(Bson::as_str).collect()).unwrap_or_default();
    for d in cur.try_collect::<Vec<_>>().await.unwrap_or_default() {
        let unknown: Vec<&str> = d.keys().map(String::as_str).filter(|k| !props.contains_key(*k)).collect();
        let missing: Vec<&str> = required.iter().copied().filter(|k| !d.contains_key(*k)).collect();
        println!("[schema]   {}: fields not in it {unknown:?}, missing {missing:?} (else a type or a nested field)", d.get("_id").map(|v| v.to_string()).unwrap_or_default());
    }
}

#[cfg(test)]
#[path = "schema.test.rs"]
mod tests;
