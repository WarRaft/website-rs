use super::*;

#[test]
fn keys() {
    assert_eq!(path_key("Units\\Orc\\HeroBladeMaster\\HeroBladeMaster.blp").unwrap(), "t:units\\orc\\heroblademaster\\heroblademaster");
    assert_eq!(path_key("units/orc/heroblademaster/HEROBLADEMASTER.dds").unwrap(), "t:units\\orc\\heroblademaster\\heroblademaster");
    assert_eq!(path_key(" Units\\Orc\\Grunt\\Grunt.mdl ").unwrap(), "m:units\\orc\\grunt\\grunt");
    assert_eq!(path_key("3f9a.blp").unwrap(), "t:3f9a");
    assert!(path_key("Units\\Orc\\Grunt").is_err());
    assert!(path_key("Sound\\x.wav").is_err());
    assert!(path_key("Units.x\\Grunt").is_err());
}

/// A texture drawn as a BLP by its size and a colour.
fn tga(colour: [u8; 4]) -> Vec<u8> {
    let mut b = vec![0u8; 18];
    (b[2], b[12], b[14], b[16], b[17]) = (2, 8, 8, 32, 0x28);
    b.extend(colour.iter().copied().cycle().take(8 * 8 * 4));
    b
}

fn mdl(paths: &[&str]) -> String {
    let bitmaps: String = paths.iter().map(|p| format!("\tBitmap {{\n\t\tImage \"{p}\",\n\t}}\n")).collect();
    format!("Version {{\n\tFormatVersion 800,\n}}\nModel \"Box\" {{\n\tBlendTime 150,\n}}\nTextures {} {{\n{bitmaps}}}\n", paths.len())
}

fn names(b: &[u8]) -> Vec<String> {
    mdx_rs::parts::files(&mdx_rs::parse(b).unwrap()).into_iter().map(|(_, p)| p).collect()
}

#[test]
fn a_model_kept_by_keys_given_with_the_games_paths() {
    // One of the game's files, one of the user's.
    let (game_key, game_path) = include_str!("game-files.tsv").lines().find_map(|l| l.split_once('\t').filter(|(_, p)| p.eq_ignore_ascii_case("Textures\\Footman.blp"))).unwrap();
    let own = texture(tga([1, 2, 3, 255]), "tga").unwrap();
    assert!(crate::game_files::path(&own.key).is_none());
    let named = HashMap::from([("mine\\skin.tga".to_string(), (own.key.clone(), "tga".to_string())), ("any\\name.blp".to_string(), (game_key.to_string(), "blp".to_string()))]);
    let made = model(mdl(&["mine\\skin.tga", "Any\\Name.blp", "left.blp"]).as_bytes(), "mdl", &named).unwrap();
    assert_eq!(names(&made.bytes), [format!("{}.tga", own.key), format!("{game_key}.blp"), "left.blp".to_string()]);
    assert_eq!(made.record.get_array("uses").unwrap().len(), 2);
    assert_eq!(names(&given(&made.bytes).unwrap()), [format!("{}.tga", own.key), game_path.to_string(), "left.blp".to_string()]);
    // None of the game's: given as it is.
    assert!(given(&model(mdl(&["left.blp"]).as_bytes(), "mdl", &HashMap::new()).unwrap().bytes).is_none());
}
