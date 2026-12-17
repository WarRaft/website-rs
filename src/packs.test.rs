use super::*;

fn texture(name: &str, key: &str) -> Item {
    Item { id: format!("f{name}"), name: name.into(), folder: String::new(), key: key.into(), slots: None }
}

fn model(name: &str, key: &str, places: &[(&str, &str, Option<&str>)]) -> Item {
    let slots = places.iter().map(|(slot, name, key)| Slot { slot: slot.to_string(), name: name.to_string(), key: key.map(String::from) }).collect();
    Item { id: format!("f{name}"), name: name.into(), folder: String::new(), key: key.into(), slots: Some(slots) }
}

fn places(b: &Bundle) -> Vec<(&str, Option<&str>)> {
    b.slots.iter().map(|s| (s.slot.as_str(), s.key.as_deref())).collect()
}

#[test]
fn a_model_with_all_its_own() {
    let items = [
        model("Witch.mdx", "m", &[("0", "war3mapImported\\Skin.tga", None), ("1", "Textures\\Clouds8x8.blp", Some("game")), ("2", "gone.blp", None), ("e0", "Units\\Bolt.mdl", None)]),
        model("witch_Portrait.mdx", "p", &[("0", "skin.blp", None)]),
        model("bolt.mdx", "b", &[("0", "fire.blp", None)]),
        texture("skin.blp", "s"),
        texture("Fire.dds", "f"),
        texture("BTNAnything.blp", "i"),
        texture("readme.blp", "r"),
    ];
    let a = apart(&items, &HashMap::new(), &HashMap::new());
    assert_eq!(a.elements.len(), 1);
    let b = &a.elements[0].1;
    assert_eq!((b.name.as_deref(), b.model.as_deref(), b.portrait.as_deref(), b.icon.as_deref()), (None, Some("m"), Some("p"), Some("i")));
    assert_eq!(places(b), [("0", Some("s")), ("1", Some("game")), ("2", None), ("e0", Some("b")), ("e0.0", Some("f")), ("portrait.0", Some("s"))]);
    assert_eq!(a.unused, ["freadme.blp"]);
    // Said by the person: what's missing, the icon.
    let a = apart(&items, &HashMap::from([("GONE.blp".into(), "g".into())]), &HashMap::from([("m".into(), "r".into())]));
    let b = &a.elements[0].1;
    assert_eq!((places(b)[2], b.icon.as_deref()), (("2", Some("g")), Some("r")));
    assert_eq!(a.unused, ["fBTNAnything.blp"]);
}

#[test]
fn several_models() {
    let items = [model("Red Orc.mdx", "a", &[("0", "orc.blp", None)]), model("Elf.mdx", "b", &[("0", "orc.blp", None)]), model("Tree_Portrait.mdx", "t", &[]), texture("orc.blp", "o"), texture("BTNRedOrc.blp", "i"), texture("BTNOther.blp", "x")];
    let a = apart(&items, &HashMap::new(), &HashMap::new());
    let said: Vec<_> = a.elements.iter().map(|(_, b)| (b.name.as_deref().unwrap(), b.icon.as_deref())).collect();
    // (A portrait without its model is a model.)
    assert_eq!(said, [("Red Orc", Some("i")), ("Elf", None), ("Tree_Portrait", None)]);
    assert_eq!(a.unused, ["fBTNOther.blp"]);
}

#[test]
fn skins() {
    let (a, b) = ("a".repeat(64), "B".repeat(64));
    assert_eq!(skin_of(&format!("{a}~{b},x~y,{a}")), [(a, b.to_lowercase())]);
}

#[test]
fn the_file_a_model_was_uploaded_with() {
    let items = [texture("Fire.blp", "game"), texture("fire.blp", "own"), model("a.mdx", "m", &[("0", "Textures\\Fire.blp", Some("game")), ("1", "fire.blp", Some("own"))])];
    let a = apart(&items, &HashMap::new(), &HashMap::new());
    assert_eq!(places(&a.elements[0].1), [("0", Some("game")), ("1", Some("own"))]);
    assert!(a.unused.is_empty(), "{:?}", a.unused);
}

#[test]
fn folders() {
    let at = |folder: &str, i: Item| Item { id: format!("{folder}/{}", i.id), folder: folder.into(), ..i };
    let items = [
        at("Pack/Red", texture("skin.blp", "red")),
        at("Pack/Blue/Textures", texture("skin.blp", "blue")),
        at("Pack", texture("common.blp", "common")),
        at("Pack/Blue", model("b.mdx", "b", &[("0", "skin.blp", None), ("1", "common.blp", None)])),
        at("Pack/Red", model("a.mdx", "a", &[("0", "skin.blp", None)])),
    ];
    let a = apart(&items, &HashMap::new(), &HashMap::new());
    assert_eq!(places(&a.elements[0].1), [("0", Some("blue")), ("1", Some("common"))]);
    assert_eq!(places(&a.elements[1].1), [("0", Some("red"))]);
}
