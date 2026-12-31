use super::*;

#[test]
fn called_by_its_path_there() {
    let key = "0123456789abcdef".repeat(4);
    assert_eq!(file_name("war3mapImported\\Ogre.mdl", &key, "mdx"), "Ogre.mdx");
    assert_eq!(file_name("a/b.c.tga", &key, "blp"), "b.c.blp");
    assert_eq!(file_name("", &key, "mdx"), "0123456789ab.mdx");
    assert_eq!(file_name("x\\.blp", &key, "blp"), "0123456789ab.blp");
}

#[test]
fn greyed_buttons() {
    assert!(greyed("ReplaceableTextures\\CommandButtonsDisabled\\DISx.blp"));
    for p in ["ReplaceableTextures\\CommandButtons\\BTNx.blp", "DISBTNOgre.blp", "disk.blp", ""] {
        assert!(!greyed(p), "{p}");
    }
}

#[test]
fn a_post_of_a_model_needs_all_it_wears() {
    let file = |key: &str, kind: &str, path: &str, wears: &[&str]| {
        let slots: Vec<Bson> = wears.iter().enumerate().map(|(i, k)| Bson::Document(doc! { "slot": i.to_string(), "name": "", "key": *k })).collect();
        doc! { "key": key, "kind": kind, "path": path, "slots": slots }
    };
    let mut game = file("game", "texture", "Textures\\gutz.blp", &[]);
    game.insert("game", true);
    let files = [
        file("other", "model", "Other.mdx", &["skin"]),
        file("m", "model", "Units\\Ogre.mdx", &["skin", "game", "thrown", "nowhere"]),
        file("face", "model", "units\\OGRE_portrait.mdx", &["face skin"]),
        file("skin", "texture", "Skin.blp", &[]),
        file("face skin", "texture", "Face.blp", &[]),
        file("thrown", "model", "Axe.mdx", &["axe skin", "m"]),
        file("axe skin", "texture", "Axe.blp", &[]),
        game,
    ];
    let of = |key: &str| needed(&files, key).iter().map(|f| f.get_str("key").unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(of("m"), ["m", "face", "skin", "thrown", "face skin", "axe skin"]);
    assert_eq!(of("skin"), ["skin"]);
    assert!(of("not there").is_empty());
}

#[test]
fn a_model_that_found_what_it_lacked() {
    let model = |key: &str, wears: &[Option<&str>]| {
        let slot = |(i, k): (usize, &Option<&str>)| crate::assets::Slot { slot: i.to_string(), name: "x.blp".into(), key: k.map(String::from) };
        Bson::Document(doc! { "key": key, "kind": "model", "slots": wears.iter().enumerate().map(slot).map(|s| Bson::Document(s.doc())).collect::<Vec<_>>() })
    };
    let before = [model("found", &[None, Some("a")]), model("whole", &[Some("a")]), model("still", &[None]), model("gone", &[None])];
    let now = [model("found", &[Some("b"), Some("a")]), model("whole", &[Some("c")]), model("still", &[None]), model("new", &[None])];
    assert_eq!(dressed_more(&before, &now), ["found"]);
    assert!(dressed_more(&[], &now).is_empty());
}

#[test]
fn icons_apart_from_textures() {
    let file = |key: &str, path: &str, role: Option<&str>, greyed: Option<&str>| {
        let mut d = doc! { "key": key, "kind": if path.ends_with("mdx") { "model" } else { "texture" }, "path": path };
        d.extend(role.map(|r| ("role".to_string(), Bson::from(r))));
        d.extend(greyed.map(|k| ("greyed".to_string(), Bson::from(k))));
        d
    };
    let files = [
        file("ogre", "Ogre.mdx", None, None),
        file("skin", "Skin.blp", None, None),
        file("axe", "copy.blp", None, None),
        file("grey", "ReplaceableTextures\\CommandButtonsDisabled\\DISAxe.blp", Some("greyed"), None),
        file("axe", "Items\\Axe.blp", Some("icon"), Some("grey")),
        file("alone", "ReplaceableTextures\\CommandButtonsDisabled\\DISBTNx.blp", Some("icon"), None),
    ];
    let bson: Vec<Bson> = files.iter().cloned().map(Bson::Document).collect();
    let of = |k: Kind| once(&bson).into_iter().filter(|f| listed(f) == Some(k)).map(|f| f.get_str("key").unwrap()).collect::<Vec<_>>();
    assert_eq!((of(Kind::Model), of(Kind::Texture), of(Kind::Icon)), (vec!["ogre"], vec!["skin"], vec!["axe", "alone"]));
    // A post of an icon has its greyed twin too.
    assert_eq!(needed(&files, "axe").iter().map(|f| f.get_str("key").unwrap()).collect::<Vec<_>>(), ["axe", "grey"]);
}
