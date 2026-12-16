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
fn a_model_is_one_whatever_it_wears() {
    let own = texture(tga([1, 2, 3, 255]), "tga").unwrap();
    assert!(crate::game_files::path(&own.key).is_none());
    let footman = crate::game_files::key_at("textures/footman.tga").unwrap();
    assert!(crate::game_files::path(footman).unwrap().eq_ignore_ascii_case("Textures\\Footman.blp"));
    // One sent under any name is what it is; the game's by its path, sent or not.
    let named = HashMap::from([("mine\\skin.tga".to_string(), own.key.clone()), ("any\\name.blp".to_string(), footman.to_string())]);
    let (made, slots) = model(mdl(&["mine\\skin.tga", "Any\\Name.blp", "left.blp", "textures\\FOOTMAN.blp"]).as_bytes(), "mdl", &named).unwrap();
    assert!(names(&made.bytes).is_empty());
    assert_eq!(slots.iter().map(|s| (s.slot.as_str(), s.key.as_deref())).collect::<Vec<_>>(), [("0", Some(own.key.as_str())), ("1", Some(footman)), ("2", None), ("3", Some(footman))]);
    let (other, _) = model(mdl(&["a.blp", "b.blp", "c.blp", "d.blp"]).as_bytes(), "mdl", &HashMap::new()).unwrap();
    assert_eq!(made.key, other.key);
    assert_ne!(made.key, model(mdl(&["a.blp"]).as_bytes(), "mdl", &HashMap::new()).unwrap().0.key);
    // Given out: the names it had, the game's files their paths.
    assert_eq!(names(&given(&made.bytes, &slots).unwrap()), ["mine\\skin.tga", crate::game_files::path(footman).unwrap(), "left.blp", "textures\\FOOTMAN.blp"]);
}
