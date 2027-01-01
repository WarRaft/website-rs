use super::*;

fn texture(name: &str, key: &str) -> Item {
    Item { id: format!("f{name}"), name: name.into(), folder: String::new(), key: key.into(), slots: None }
}

fn model(name: &str, key: &str, places: &[(&str, &str, Option<&str>)]) -> Item {
    let slots = places.iter().map(|(slot, name, key)| Slot { slot: slot.to_string(), name: name.to_string(), key: key.map(String::from) }).collect();
    Item { id: format!("f{name}"), name: name.into(), folder: String::new(), key: key.into(), slots: Some(slots) }
}

fn said(text: &str) -> Vec<Section> {
    crate::elements::settings(text).unwrap()
}

fn places(b: &Element) -> Vec<(&str, Option<&str>)> {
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
    let a = apart(&items, &HashMap::new(), &[]).unwrap();
    assert_eq!(a.elements.len(), 1);
    let b = &a.elements[0].element;
    assert_eq!((b.name.as_deref(), b.model.as_deref(), b.portrait.as_deref(), b.icon.as_deref()), (None, Some("m"), Some("p"), Some("i")));
    assert_eq!(places(b), [("0", Some("s")), ("1", Some("game")), ("2", None), ("e0", Some("b")), ("e0.0", Some("f")), ("portrait.0", Some("s"))]);
    assert_eq!(a.unused, ["freadme.blp"]);
    // Said by the person: what's missing, the icon.
    let a = apart(&items, &HashMap::from([("GONE.blp".into(), "g".into())]), &said("[W]\nmodel=witch.mdx\nicon=readme.blp")).unwrap();
    let b = &a.elements[0].element;
    assert_eq!((places(b)[2], b.icon.as_deref()), (("2", Some("g")), Some("r")));
    assert_eq!(a.unused, ["fBTNAnything.blp"]);
}

#[test]
fn several_models() {
    let items = [model("Red Orc.mdx", "a", &[("0", "orc.blp", None)]), model("Elf.mdx", "b", &[("0", "orc.blp", None)]), model("Tree_Portrait.mdx", "t", &[]), texture("orc.blp", "o"), texture("BTNRedOrc.blp", "i"), texture("BTNOther.blp", "x")];
    let a = apart(&items, &HashMap::new(), &[]).unwrap();
    let got: Vec<_> = a.elements.iter().map(|b| (b.element.name.as_deref().unwrap(), b.element.icon.as_deref())).collect();
    // (A portrait without its model is a model.)
    assert_eq!(got, [("Red Orc", Some("i")), ("Elf", None), ("Tree_Portrait", None)]);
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
    let a = apart(&items, &HashMap::new(), &[]).unwrap();
    assert_eq!(places(&a.elements[0].element), [("0", Some("game")), ("1", Some("own"))]);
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
    let a = apart(&items, &HashMap::new(), &[]).unwrap();
    assert_eq!(places(&a.elements[0].element), [("0", Some("blue")), ("1", Some("common"))]);
    assert_eq!(places(&a.elements[1].element), [("0", Some("red"))]);
}

#[test]
fn what_settings_say() {
    let (jaina, thrall) = ("units\\human\\jaina\\jaina.mdx", crate::game_files::key_at("Units\\Human\\Jaina\\Jaina.mdx").unwrap());
    let items = [
        model("A.mdx", "a", &[("0", "one.blp", None)]),
        model("B.mdx", "b", &[]),
        model("Face.mdx", "f", &[("0", "one.blp", None)]),
        texture("one.blp", "1"),
        texture("two.blp", "2"),
        texture("BTNB.blp", "i"),
        texture("tile.blp", "t"),
    ];
    let a = apart(&items, &HashMap::new(), &said(&format!("[The first]\nmodel=a.mdx\nportrait=face.mdx\none.blp=two.blp\n[Jaina]\nmodel={jaina}\nTextures\\TeamColor00.blp=two.blp\n[Set]\nUI/Console/x.blp=tile.blp"))).unwrap();
    let got: Vec<_> = a.elements.iter().map(|b| (b.element.name.as_deref().unwrap(), b.element.model.as_deref(), b.element.portrait.as_deref(), b.element.icon.as_deref())).collect();
    assert_eq!(got, [("The first", Some("a"), Some("f"), None), ("B", Some("b"), None, Some("i")), ("Jaina", Some(thrall), None, None), ("Set", None, None, None)]);
    assert_eq!(a.elements[0].element.swaps, [("1".to_string(), "2".to_string())]);
    assert_eq!(places(&a.elements[0].element), [("0", Some("1")), ("portrait.0", Some("1"))]);
    assert_eq!(a.elements[3].element.paths, [("UI\\Console\\x.blp".to_string(), "t".to_string())]);
    assert!(a.unused.is_empty(), "{:?}", a.unused);
    // What each was found to wear, for its file.
    assert_eq!(a.worn["fA.mdx"][0].key.as_deref(), Some("1"));
    for (text, why) in [("[A]\nmodel=c.mdx", "c.mdx: no such model"), ("[A]\nmodel=a.mdx\nicon=no.blp", "no.blp: no such texture"), ("[A]\none.blp=two.blp", "a path in the game")] {
        let e = apart(&items, &HashMap::new(), &said(text)).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn icons_picked() {
    let items = [model("A.mdx", "a", &[]), model("B.mdx", "b", &[]), texture("x.blp", "x"), texture("X.blp", "y")];
    let mut s = said("[Bee]\nmodel=B.mdx");
    let twice = apart(&items, &HashMap::new(), &said("[B]\nmodel=B.mdx\n[Again]\nmodel=b.mdx\nicon=X.blp")).map(|_| ()).unwrap_err();
    assert!(twice.contains("two files"), "{twice}");
    let a = apart(&items, &HashMap::new(), &s).unwrap();
    icons_said(&items, &a, &HashMap::from([("a".into(), "x".into()), ("b".into(), "y".into())]), &mut s);
    // (Two files of one name: by their keys.)
    assert_eq!(s.iter().map(Section::text).collect::<Vec<_>>(), ["[Bee]\nmodel=B.mdx\nicon=y\n", "[A]\nmodel=A.mdx\nicon=x\n"]);
}

#[test]
fn a_look() {
    let slot = |slot: &str, key: Option<&str>| Slot { slot: slot.into(), name: "x.blp".into(), key: key.map(String::from) };
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let usual = [slot("0", Some("a")), slot("1", Some("b")), slot("2", None)];
    assert_eq!(instead(&usual, &usual, &[pair("a", "c")]), [pair("a", "c")]);
    // Dressed otherwise, and that replaced again; one the portrait alone has.
    let worn = [slot("0", Some("a")), slot("1", Some("d")), slot("2", None)];
    assert_eq!(instead(&usual, &worn, &[pair("d", "e"), pair("p", "q")]), [pair("b", "e"), pair("p", "q")]);
    assert_eq!(instead(&usual, &worn, &[pair("d", "b")]), []);
}

#[test]
fn one_model_two_things() {
    let items = [model("Kael.mdx", "k", &[]), model("Kael_Portrait.mdx", "p", &[]), texture("BTNOne.blp", "1"), texture("BTNTwo.blp", "2")];
    let a = apart(&items, &HashMap::new(), &said("[Blood Mage]\nmodel=Kael.mdx\nicon=BTNOne.blp\n[Kael]\nmodel=Kael.mdx\nicon=BTNTwo.blp")).unwrap();
    let got: Vec<_> = a.elements.iter().map(|b| (b.element.name.as_deref().unwrap(), b.element.portrait.as_deref(), b.element.icon.as_deref())).collect();
    assert_eq!(got, [("Blood Mage", Some("p"), Some("1")), ("Kael", Some("p"), Some("2"))]);
}

/// A tree's look: its replaceable texture by its number, the portrait's too.
#[test]
fn a_replaceable_texture() {
    let items = [model("Tree0.mdx", "t", &[]), texture("Fall.blp", "f"), texture("Snow.blp", "s")];
    let a = apart(&items, &HashMap::new(), &said("[Fall]\nmodel=Tree0.mdx\n31=Fall.blp\n\n[Snow]\nmodel=Tree0.mdx\n31=Snow.blp")).unwrap();
    assert_eq!(a.elements.iter().map(|e| places(&e.element)).collect::<Vec<_>>(), [[("r31", Some("f"))], [("r31", Some("s"))]]);
    assert_eq!(a.elements[1].element.wear("portrait.")[0].slot, "r31");
    assert!(a.unused.is_empty() && a.elements.iter().all(|e| e.element.swaps.is_empty()));
}
