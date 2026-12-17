use super::*;

#[test]
fn ids_are_short_and_youtubes() {
    let ids: Vec<String> = (0..1000).map(|_| new_id()).collect();
    assert!(ids.iter().all(|i| is_id(i)));
    let mut seen = ids.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), ids.len());
    // Every kind of character comes.
    let all: String = ids.concat();
    assert!(all.bytes().any(|c| c.is_ascii_uppercase()) && all.bytes().any(|c| c.is_ascii_lowercase()) && all.bytes().any(|c| c.is_ascii_digit()));
    assert!(!is_id("6b11361c718b63299981af00") && !is_id("abc/def_ghi") && !is_id("short"));
}

/// A map's assets: the store's files its `assets.bni` names (not the
/// game's); none in it, none; not a map, not read.
#[tokio::test]
async fn a_maps_assets() {
    let dir = std::env::temp_dir().join(format!("warraft-map-assets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (m, t) = ("a".repeat(64), "b".repeat(64));
    let map = |name: &str, files: Vec<(&str, String)>| {
        let path = dir.join(name);
        let mut b = storm_rs::archive::MpqArchiveBuilder::new(&path).options(storm_rs::archive::create::MpqCreateOptions::v1().max_files(16));
        for (n, text) in files {
            b = b.add_file_with_flags(n.to_string(), text.into_bytes(), storm_rs::MPQ_FILE_EXISTS);
        }
        b.build().unwrap();
        path
    };
    let with = map("with.w3x", vec![("war3map.j", String::new()), ("assets.bni", format!("[model]\nname=K\nhash={m}\ntextures={t}\n\n[model]\ningame=Units\\Human\\Footman\\Footman.mdx\n"))]);
    let mut keys = map_assets("w3x", &with).await.unwrap();
    keys.sort();
    assert_eq!(keys, [m.clone(), t.clone()]);
    let without = map("without.w3m", vec![("war3map.j", String::new())]);
    assert_eq!(map_assets("w3m", &without).await, Some(vec![]));
    assert_eq!(map_assets("blp", &with).await, None);
    std::fs::remove_dir_all(dir).unwrap();
}
