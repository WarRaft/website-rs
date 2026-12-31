//! The game's own files, known by their content: every texture and model
//! of 1.26a by its key (wc3-build's `game-files.tsv`, made by
//! examples/game_files) and its paths in the game. Whoever uploads one, by whatever name: it's
//! the game's, kept for its picture and the models that use it, never
//! given out (files.rs), and named by its path in a model that is
//! (assets.rs `given`).

use std::collections::HashMap;
use std::sync::LazyLock;

use wc3_build::assets::GAME_FILES as FILES;
/// The path in the game of the file with this key (its first, if it's
/// there more than once), if it's the game's.
pub use wc3_build::assets::game_path as path;

/// By the path's key (assets.rs `path_key`: no case, no extension).
static KEYS: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| FILES.lines().filter_map(|l| l.split_once('\t')).filter_map(|(key, path)| Some((crate::assets::path_key(path).ok()?, key))).collect());

/// The key of the game's file at `path`, found as the game does (any
/// case; its kind's other extensions: `X.tga` is `X.blp`).
pub fn key_at(path: &str) -> Option<&'static str> {
    KEYS.get(&crate::assets::path_key(path).ok()?).copied()
}

/// By the name alone, in whatever folder: a name several different files
/// have is nobody's (`None`).
static NAMES: LazyLock<HashMap<String, Option<&'static str>>> = LazyLock::new(|| {
    let all = FILES.lines().filter_map(|l| l.split_once('\t')).filter_map(|(key, path)| Some((crate::assets::name_key(path)?, key)));
    crate::assets::only_ones(all)
});

/// The key of the game's only file called as the one at `path`, wherever
/// it is.
pub fn key_named(path: &str) -> Option<&'static str> {
    *NAMES.get(&crate::assets::name_key(path)?)?
}
