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

/// Each post once, by its likest asset, the likest first; not the post itself.
#[test]
fn posts_alike_by_their_likest() {
    let a = |score: f64, posts: &[&str]| serde_json::json!({ "score": score, "kind": "model", "posts": posts.iter().map(|p| serde_json::json!({ "id": p, "title": p })).collect::<Vec<_>>() });
    let out = by_post(vec![a(0.2, &["x", "own"]), a(0.9, &["own", "y"]), a(0.5, &["x"]), a(0.3, &["x"])], "own");
    let said: Vec<(&str, f64)> = out.iter().map(|o| (o["id"].as_str().unwrap(), o["score"].as_f64().unwrap())).collect();
    assert_eq!(said, [("y", 0.9), ("x", 0.5)]);
}

/// Geometry weighs the most; what hundreds of models have nearly nothing.
#[test]
fn models_alike_by_weight() {
    let set = |l: &[&'static str]| l.iter().copied().collect::<std::collections::HashSet<&str>>();
    // One rock and another: a motion and a material in common, no geometry.
    let common = likeness(&set(&["geoset:a", "geoset_shape:a", "motion:s", "material:m", "texture:t"]), &set(&["geoset:b", "geoset_shape:b", "motion:s", "material:m", "texture:t"]));
    assert!(common < MODEL_ALIKE, "{common}");
    // The same geometry, everything else its own.
    let same = likeness(&set(&["geoset:a", "geoset_shape:a", "sequence:s", "material:m"]), &set(&["geoset:a", "geoset_shape:a", "sequence:z", "material:n"]));
    assert!(same > 0.9, "{same}");
    // Edited: its shape left.
    let edited = likeness(&set(&["geoset:a", "geoset_shape:a"]), &set(&["geoset:b", "geoset_shape:a"]));
    assert!(edited > 0.3 && edited < same, "{edited}");
    // What an animation is called: nothing.
    assert_eq!(likeness(&set(&["sequence_shape:s", "texture:t"]), &set(&["sequence_shape:s", "texture:t"])), 0.0);
}

/// Textures alike: the picture's, whatever its colours; not one that's only near by its hashes.
#[test]
fn textures_alike_by_their_pictures() {
    // A picture by its light at (x, y) of 64 and its colour, as an icon or a texture four times as big.
    let of = |side: u32, light: &dyn Fn(u32, u32) -> f64, colour: [f64; 3], frame: bool| {
        let img = blp::RgbaImage::from_fn(side, side, |x, y| {
            if frame && [x, y].iter().any(|&v| v < ICON_FRAME || v >= side - ICON_FRAME) {
                let v = if (x + y) % 9 < 5 { 255 } else { 30 };
                return [v, v, v, 255].into();
            }
            let l = light(x * 64 / side, y * 64 / side);
            [(l * colour[0]) as u8, (l * colour[1]) as u8, (l * colour[2]) as u8, 255].into()
        });
        let (light, alpha) = blp::key::perceptual(&img);
        doc! { "width": side as i64, "height": side as i64, "light": light as i64, "alpha": alpha as i64, "small": small(&img) }
    };
    let one = |x: u32, y: u32| 128.0 + 60.0 * (x as f64 / 7.0).sin() + 60.0 * (y as f64 / 5.0 + x as f64 / 11.0).cos();
    let two = |x: u32, y: u32| 128.0 + 60.0 * (y as f64 / 4.0).sin() + 60.0 * (x as f64 / 13.0 - y as f64 / 9.0).cos();
    let skin = of(256, &one, [1.0, 0.6, 0.4], false);
    assert!(textures_alike(&skin, &of(256, &one, [0.3, 0.5, 1.0], false)).unwrap() > 0.95);
    assert!(textures_alike(&skin, &of(128, &one, [1.0, 1.0, 1.0], false)).unwrap() > 0.95);
    assert_eq!(textures_alike(&skin, &of(256, &two, [1.0, 0.6, 0.4], false)), None);
    // Icons: the frame's no likeness.
    let icon = of(64, &one, [1.0, 0.6, 0.4], true);
    assert_eq!(textures_alike(&icon, &of(64, &two, [1.0, 0.6, 0.4], true)), None);
    // The hashes the same, the pictures not.
    let mut near = of(256, &two, [1.0, 0.6, 0.4], false);
    near.insert("light", skin.get_i64("light").unwrap());
    assert_eq!(textures_alike(&skin, &near), None);
    // One not remade yet.
    near.remove("small");
    assert_eq!(textures_alike(&skin, &near), None);
}

#[test]
fn variations_are_one_group() {
    let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let kin = Kin::of([v(&["man", "man1"]), v(&["orc", "orc1"]), v(&["man", "man2"])].into_iter());
    assert_eq!(kin.others("man1").cloned().collect::<Vec<_>>(), v(&["man", "man2"]));
    assert_eq!(kin.all(&v(&["orc", "elf", "orc1"])), v(&["orc", "orc1", "elf"]));
    assert_eq!(kin.others("elf").count(), 0);
}
