//! `../wc3-build/src/game-files.tsv` made: every texture and model of Warcraft III
//! 1.26a by its key as the asset store knows it (assets.rs), and its path
//! in the game. The site knows the game's own files by it whoever uploads
//! them (game_files.rs).
//!
//!   cargo run --release --example game_files -- <1.26a folder> > ../wc3-build/src/game-files.tsv
//!
//! A file as the game reads it (the patch's over War3.mpq's: what's under
//! isn't at its path any more); a file at several paths: a line each, the
//! paths in their order. A model's key is without the paths it names.
//!
//! The archives' own lists aren't whole (War3Patch.mpq's says nothing of
//! the Tinker, the Alchemist and the Firelord, some 90 files): names are
//! also taken from what the game's tables, scripts and models mention.

use std::collections::BTreeMap;
use std::path::Path;

const ARCHIVES: [&str; 4] = ["War3Patch.mpq", "War3xlocal.mpq", "War3x.mpq", "War3.mpq"];

fn main() {
    let game = std::env::args().nth(1).expect("usage: game_files <1.26a folder>");
    let mut keys: BTreeMap<String, String> = BTreeMap::new(); // path: key
    let (mut read, mut not) = (0, 0);
    let mut seen = std::collections::HashSet::new();
    let archives = ARCHIVES.map(|name| (name, storm_rs::MpqArchive::open(Path::new(&game).join(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"))));
    let mut known = std::collections::BTreeSet::new();
    for (_, a) in &archives {
        mentioned(a, a.list_files().into_iter(), &mut known);
    }
    for (name, a) in &archives {
        let found = storm_rs::archive::names::recover(a, &known.iter().cloned().collect::<Vec<_>>());
        // (The patch's own tables aren't in its list either.)
        mentioned(a, found.names.keys().cloned(), &mut known);
        let listed: std::collections::HashSet<String> = a.list_files().into_iter().map(|f| f.to_ascii_lowercase()).collect();
        let mut files: Vec<String> = a.list_files().into_iter().map(|f| f.to_string()).collect();
        // (A file at two paths is one name's to `recover`: here each.)
        let there = known.iter().filter(|n| a.read_file(n).is_ok()).cloned();
        let mut more: Vec<String> = found.names.into_keys().chain(there).filter(|f| !listed.contains(&f.to_ascii_lowercase())).collect();
        more.sort_unstable_by_key(|f| f.to_ascii_lowercase());
        more.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        eprintln!("{name}: {} listed, {} more found, {} without a name", files.len(), more.len(), found.unnamed.len());
        files.extend(more);
        files.sort_unstable_by_key(|f| f.to_ascii_lowercase());
        for f in files {
            let l = f.to_ascii_lowercase();
            let texture = l.ends_with(".blp") || l.ends_with(".tga");
            if !texture && !l.ends_with(".mdx") {
                continue;
            }
            if !seen.insert(l.replace('/', "\\")) {
                continue;
            }
            let Ok(b) = a.read_file(&f) else { continue };
            let key = if texture { blp::key::texture_key(&b).ok() } else { mdx_rs::parse(&b).ok().and_then(|mut m| {
                mdx_rs::parts::undress(&mut m);
                m.to_bytes().ok()
            }).map(|b| sha(&b)) };
            match key {
                Some(k) => {
                    read += 1;
                    keys.insert(f.replace('/', "\\"), k);
                }
                None => {
                    not += 1;
                    eprintln!("{name}: {f}: not read");
                }
            }
        }
    }
    let mut out: Vec<(&String, &String)> = keys.iter().collect();
    out.sort_by_key(|(p, _)| p.to_ascii_lowercase());
    for (p, k) in &out {
        println!("{k}\t{p}");
    }
    eprintln!("{read} files read, {not} not; {} different", keys.values().collect::<std::collections::BTreeSet<_>>().len());
}

/// Every path the `files` of the archive mention, into `out`: a table's
/// have no extension, so with a model's, its portrait's and a texture's.
fn mentioned(a: &storm_rs::MpqArchive, files: impl Iterator<Item = String>, out: &mut std::collections::BTreeSet<String>) {
    for f in files {
        let l = f.to_ascii_lowercase();
        if ![".slk", ".txt", ".j", ".ai", ".fdf", ".mdx"].iter().any(|e| l.ends_with(e)) {
            continue;
        }
        let Ok(b) = a.read_file(&f) else { continue };
        for n in storm_rs::archive::names::mentioned(&b) {
            let root = n.rsplit_once('.').filter(|(_, e)| e.len() == 3).map_or(n.as_str(), |(r, _)| r);
            for e in [".mdx", "_Portrait.mdx", ".blp", ".tga"] {
                out.insert(format!("{root}{e}"));
            }
        }
    }
}

fn sha(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}
