//! The game's own files, known by their content: every texture and model
//! of 1.26a by its key (`game-files.tsv`, made by examples/game_files)
//! and its path in the game. Whoever uploads one, by whatever name: it's
//! the game's, kept for its picture and the models that use it, never
//! given out (files.rs), and named by its path in a model that is
//! (assets.rs `given`).

use std::collections::HashMap;
use std::sync::LazyLock;

static FILES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| include_str!("game-files.tsv").lines().filter_map(|l| l.split_once('\t')).collect());

/// The path in the game of the file with this key, if it's the game's.
pub fn path(key: &str) -> Option<&'static str> {
    FILES.get(key).copied()
}
