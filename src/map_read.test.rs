use super::*;

/// A 1x1 TGA of one colour.
fn tga(blue: u8) -> Vec<u8> {
    let mut b = vec![0u8; 18];
    (b[2], b[12], b[14], b[16], b[17]) = (2, 1, 1, 32, 0x28);
    b.extend([blue, 0, 0, 255]);
    b
}

/// A model of nothing but the textures it names.
fn mdx(textures: &[&str]) -> Vec<u8> {
    let mut texs = Vec::new();
    for t in textures {
        let mut one = vec![0u8; 268];
        one[4..4 + t.len()].copy_from_slice(t.as_bytes());
        texs.extend(one);
    }
    let mut b = b"MDLXVERS\x04\0\0\0\x20\x03\0\0TEXS".to_vec();
    b.extend((texs.len() as u32).to_le_bytes());
    b.extend(texs);
    b
}

fn map(name: &str, files: Vec<(&str, Vec<u8>)>) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("warraft-map-read-{}-{name}", std::process::id()));
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let path = dir.join("map.w3x");
    let mut b = storm_rs::archive::MpqArchiveBuilder::new(&path).options(storm_rs::archive::create::MpqCreateOptions::v1().max_files(32));
    for (n, bytes) in files {
        b = b.add_file_with_flags(n.to_string(), bytes, storm_rs::MPQ_FILE_EXISTS);
    }
    b.build().unwrap();
    (dir, out)
}

#[test]
fn a_maps_models_wear_its_textures_then_the_games() {
    let (dir, out) = map("worn", vec![
        ("war3map.j", b"function main takes nothing returns nothing\nendfunction".to_vec()),
        ("war3mapImported\\Ogre.mdx", mdx(&["WAR3MAPIMPORTED/skin.blp", "Textures\\gutz.blp", "nowhere.blp"])),
        ("war3mapImported\\Same.mdx", mdx(&["Textures\\gutz.blp", "war3mapImported\\skin.tga", "x.blp"])),
        ("war3mapImported\\skin.tga", tga(200)),
        ("copy.tga", tga(200)),
        ("broken.blp", b"BLP1 and no more".to_vec()),
        ("sound.wav", b"RIFF....".to_vec()),
    ]);
    let list = read(&dir.join("map.w3x"), &out).unwrap();
    let files: Vec<&Document> = list.get_array("files").unwrap().iter().filter_map(Bson::as_document).collect();
    let at = |p: &str| *files.iter().find(|f| f.get_str("path").is_ok_and(|x| x.eq_ignore_ascii_case(p))).unwrap_or_else(|| panic!("{p}: {files:?}"));
    let key = |p: &str| at(p).get_str("key").unwrap().to_string();
    assert_eq!(files.len(), 4);
    // One model whatever it's dressed in, one texture whatever it's called.
    assert_eq!(key("war3mapImported\\Ogre.mdx"), key("war3mapImported\\Same.mdx"));
    assert_eq!(key("copy.tga"), key("war3mapImported\\skin.tga"));
    let worn = |p: &str| crate::assets::slots_of(at(p)).into_iter().map(|s| s.key).collect::<Vec<_>>();
    let (skin, gutz) = (Some(key("copy.tga")), crate::game_files::key_at("Textures\\gutz.blp").map(String::from));
    assert!(gutz.is_some());
    assert_eq!(worn("war3mapImported\\Ogre.mdx"), [skin.clone(), gutz.clone(), None]);
    assert_eq!(worn("war3mapImported\\Same.mdx"), [gutz, skin, None]);
    // Each asset's bytes once, by its key; what can't be read is said.
    let made = list.get_array("made").unwrap();
    assert_eq!(made.len(), 2);
    assert!(out.join(key("copy.tga")).is_file() && out.join(key("war3mapImported\\Ogre.mdx")).is_file());
    let unread = list.get_array("unread").unwrap();
    assert_eq!((unread.len(), unread[0].as_document().unwrap().get_str("path").unwrap().to_lowercase().as_str()), (1, "broken.blp"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_texture_in_another_folder() {
    let (dir, out) = map("elsewhere", vec![
        ("war3map.j", b"function main takes nothing returns nothing\nendfunction".to_vec()),
        ("a.mdx", mdx(&["Skins\\one.blp", "two.blp", "ToonSmokeX.blp", "none.blp"])),
        ("war3mapImported\\one.tga", tga(1)),
        ("x\\two.tga", tga(2)),
        ("y\\two.tga", tga(3)),
    ]);
    let list = read(&dir.join("map.w3x"), &out).unwrap();
    let files: Vec<&Document> = list.get_array("files").unwrap().iter().filter_map(Bson::as_document).collect();
    let at = |p: &str| *files.iter().find(|f| f.get_str("path").is_ok_and(|x| x.eq_ignore_ascii_case(p))).unwrap();
    let worn: Vec<_> = crate::assets::slots_of(at("a.mdx")).into_iter().map(|s| s.key).collect();
    // The only one of its name; two different: neither; the game's own.
    let smoke = crate::game_files::key_at("Textures\\ToonSmokeX.blp").map(String::from);
    assert_eq!(worn, [Some(at("war3mapImported\\one.tga").get_str("key").unwrap().to_string()), None, smoke, None]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_a_file_is() {
    assert_eq!(ext_of(None, b"MDLX...."), Some("mdx"));
    assert_eq!(ext_of(Some("a.tga"), b"BLP1...."), Some("blp"));
    assert_eq!(ext_of(Some("a.TGA"), b"\0\0\x02"), Some("tga"));
    assert_eq!((ext_of(None, b"\0\0\x02"), ext_of(Some("a.txt"), b"hi")), (None, None));
    assert!(wanted(None) && wanted(Some("x.BLP")) && !wanted(Some("x.wav")) && !wanted(Some("noext")));
    assert!(!wanted(Some("war3mapMap.blp")) && wanted(Some("war3mapImported\\x.blp")));
}

#[test]
fn not_a_map() {
    let dir = std::env::temp_dir().join(format!("warraft-map-read-{}-no", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("map.w3x"), b"nothing of a map").unwrap();
    assert!(read(&dir.join("map.w3x"), &dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn icons_and_their_greyed_twins() {
    let file = |path: &str, square: bool, wears: &[&str]| Found {
        path: Some(path.into()),
        key: path.into(),
        model: path.ends_with(".mdx"),
        square,
        slots: wears.iter().map(|k| Slot { slot: "0".into(), name: k.to_string(), key: Some(k.to_string()) }).collect(),
    };
    let dis = |n: &str| format!("ReplaceableTextures\\CommandButtonsDisabled\\{n}");
    let icon = |k: &str| Role::Icon(Some(dis(k)));
    let files = [
        file(&dis("DISAxe.blp"), true, &[]),
        file("Items\\Axe.blp", true, &[]),
        file("Heroes\\Learn\\axe.tga", true, &[]),
        // A model's skin of the same name isn't the icon.
        file("Textures\\Axe.blp", true, &[]),
        file("Axe.mdx", false, &["Textures\\Axe.blp", "BTNSkin.blp"]),
        // With no twin: by the folder, or by the name.
        file("ReplaceableTextures\\PassiveButtons\\Any.blp", true, &[]),
        file("war3mapImported\\PASMagister50.blp", true, &[]),
        file("BTNSkin.blp", true, &[]),
        file("Passage.blp", false, &[]),
        // The game's own icon greyed anew, and one not called as they are.
        file(&dis("DISBTNPeon.blp"), true, &[]),
        file("war3mapImported\\DISk.blp", true, &[]),
    ];
    let of = roles(&files);
    let want = [Role::Greyed, icon("DISAxe.blp"), icon("DISAxe.blp"), Role::Texture, Role::Texture, Role::Icon(None), Role::Icon(None), Role::Texture, Role::Texture, Role::Icon(None), Role::Texture];
    for (f, (r, w)) in files.iter().zip(of.iter().zip(&want)) {
        assert_eq!(r, w, "{:?}", f.path);
    }
}
