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

use std::collections::BTreeMap;
use std::path::Path;

const ARCHIVES: [&str; 4] = ["War3Patch.mpq", "War3xlocal.mpq", "War3x.mpq", "War3.mpq"];

fn main() {
    let game = std::env::args().nth(1).expect("usage: game_files <1.26a folder>");
    let mut keys: BTreeMap<String, String> = BTreeMap::new(); // path: key
    let (mut read, mut not) = (0, 0);
    let mut seen = std::collections::HashSet::new();
    for name in ARCHIVES {
        let a = storm_rs::MpqArchive::open(Path::new(&game).join(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let mut files: Vec<String> = a.list_files().into_iter().map(|f| f.to_string()).collect();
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

fn sha(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}
