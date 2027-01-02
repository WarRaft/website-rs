use super::*;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

#[test]
fn kept_and_worn() {
    let slot = |slot: &str, key: Option<&str>| Slot { slot: slot.into(), name: "a b.blp".into(), key: key.map(String::from) };
    let e = Element {
        name: Some("Witch".into()),
        model: Some(A.into()),
        portrait: Some(C.into()),
        icon: Some(B.into()),
        slots: vec![slot("0", Some(B)), slot("1", None), slot("e0", Some(A)), slot("e0.0", Some(B)), slot("portrait.0", Some(B))],
        swaps: vec![(B.into(), C.into())],
        ..Default::default()
    };
    assert_eq!(Element::of(&e.doc()), e);
    assert_eq!(e.keys(), [A, C, B]);
    // The portrait wears its own, the replaced textures replaced in both.
    let worn = |part| e.swapped(e.wear(part)).iter().map(|s| (s.slot.clone(), s.key.clone())).collect::<Vec<_>>();
    assert_eq!(worn("portrait."), [("0".to_string(), Some(C.to_string()))]);
    assert_eq!(worn("")[0], ("0".to_string(), Some(C.to_string())));
    assert_eq!(worn("").len(), 4);
}

#[test]
fn settings_read() {
    let text = "[Runic Witch]\nmodel=Runic Witch.mdx\nportrait=\nicon=BTNWitch.blp\nTextures\\Fire.blp=blue.blp\n";
    let s = settings(&format!("// What names don't tell\n{text}\n[Console] // a set\nUI\\Console\\Human\\A b.blp = tile.blp\n")).unwrap();
    assert_eq!(s[0].text(), text);
    assert_eq!((s[0].model.as_deref(), s[0].portrait.as_deref()), (Some("Runic Witch.mdx"), Some("")));
    assert_eq!((s[1].name.as_str(), &s[1].instead[..]), ("Console", &[("UI\\Console\\Human\\A b.blp".to_string(), "tile.blp".to_string())][..]));
    assert_eq!(settings("").unwrap(), []);
    assert_eq!(named(" [A]\n b"), "(A) b");
}

#[test]
fn settings_refused() {
    for (text, why) in [
        ("model=a.mdx", "before the first"),
        ("[A]\nmodel=a.mdx\nmodel=b.mdx", "3: model twice"),
        ("[A]\nmodel=a.mdx\n[A]\nmodel=b.mdx", "3: [A] twice"),
        ("[A]\nicon=b.blp", "`model=`, or a set"),
        ("[A]", "`model=`, or a set"),
        ("[A]\nmodel=", "`model=`, or a set"),
        ("[A]\nmodel=a.mdx\nx.blp=", "the one instead"),
        ("[A]\nmodel=a.mdx\nx.blp=y.blp\nX.blp=z.blp", "4: X.blp"),
        ("[]\nmodel=a.mdx", "name is the thing's"),
        ("[A]\nmodel=a.mdx\nat=", "3: at: a name"),
        ("[A]\nmodel=a.mdx\nslot=x\nslot=y", "4: slot twice"),
        ("[A]\nmodel=a.mdx\nset=D\\Tree", "3: set: the path"),
        ("[A]\nmodel=a.mdx\nset=D\\Tree, 1", "3: set: the path"),
        ("[A]\nmodel=a.mdx\nturn=back", "3: turn: from where"),
        ("[A]\nmodel=a.mdx\nturn=400", "3: turn: from where"),
        ("[A]\nmodel=a.mdx\nplay=some", "3: play: its animations"),
        ("[A]\nplay=all\nA\\b.blp=b.blp", "`model=`, or a set"),
        ("[A]\nturn=90\nA\\b.blp=b.blp", "`model=`, or a set"),
        ("[A]\nslot=Helm\nA\\b.blp=b.blp", "`model=`, or a set"),
    ] {
        let e = settings(text).unwrap_err();
        assert!(e.contains(why) && e.starts_with("<model>"), "{text}: {e}");
    }
}

/// A wardrobe's thing: its point and what of the worn it is, kept and written back.
#[test]
fn worn_at_a_point() {
    let text = "[Shield]\nmodel=Shield.mdx\nat=hand,left\nslot=Щит\n";
    let s = settings(text).unwrap();
    assert_eq!((s[0].at.as_deref(), s[0].slot.as_deref(), s[0].instead.len()), (Some("hand,left"), Some("Щит"), 0));
    assert_eq!(s[0].text(), text);
    let e = Element { model: Some("a".into()), at: Some("hand left".into()), slot: Some("Щит".into()), ..Default::default() };
    assert_eq!(Element::of(&e.doc()), e);
}

/// Another post's: its id or address, one of its models by the look in it.
#[test]
fn others_written() {
    let (a, b) = ("6b35b7615385cf5a6b4c4ec8", "6b196b85ed38eac2f5faa4ca");
    let id = |s| ObjectId::parse_str(s).unwrap();
    let read = |s: String| Other::read(&s).map(|o| (o.post, o.n));
    assert_eq!(read(a.into()), Some((id(a), None)));
    assert_eq!(read(format!("https://warraft.org/post/{a}/#files")), Some((id(a), None)));
    assert_eq!(read(format!("https://warraft.org/post/{a}?look=3&part=portrait#x")), Some((id(a), Some(3))));
    assert_eq!(read(format!("https://warraft.org/post/{a}?look={b}.2")), Some((id(b), Some(2))));
    assert_eq!(read(format!("https://warraft.org/post/{a}?look=x")), None);
    assert_eq!(read("https://warraft.org/t/map".into()), None);
    for o in [Other { post: id(a), n: None }, Other { post: id(b), n: Some(4) }] {
        assert_eq!(Other::of(o.doc().as_document().unwrap()), Some(o));
    }
}

/// From where it's first seen: kept and written back; said once, all the model's.
#[test]
fn turn_read() {
    let text = "[Statue]\nmodel=Statue.mdx\nturn=-90\n";
    let s = settings(text).unwrap();
    assert_eq!((s[0].text().as_str(), s[0].instead.len()), (text, 0));
    assert_eq!(["-90", "360", "0", "180", "361", "1.5", ""].map(turn_of), [Some(270), Some(0), Some(0), Some(180), None, None, None]);
    let e = Element { model: Some("a".into()), turn: s[0].turn.clone(), ..Default::default() };
    assert_eq!(Element::of(&e.doc()), e);
    let list = [Element { model: Some("a".into()), ..Default::default() }, e, Element { model: Some("b".into()), ..Default::default() }];
    assert_eq!(["a", "b", "c"].map(|m| turn_in(&list, m)), [270, 0, 0]);
}

/// Its animations in turn: kept and written back; said once, all the model's.
#[test]
fn play_read() {
    let text = "[Film]\nmodel=Film.mdx\nplay=1-3,0\n";
    let s = settings(text).unwrap();
    assert_eq!((s[0].text().as_str(), s[0].instead.len()), (text, 0));
    assert_eq!(["All", "1-3, 0", "4", "3-1", "", "1,", "-1", "0-500", "1000"].map(play_of), [Some(vec![]), Some(vec![1, 2, 3, 0]), Some(vec![4]), None, None, None, None, None, None]);
    let e = Element { model: Some("a".into()), play: s[0].play.clone(), ..Default::default() };
    assert_eq!(Element::of(&e.doc()), e);
    let list = [Element { model: Some("a".into()), ..Default::default() }, e];
    assert_eq!(["a", "b"].map(|m| play_in(&list, m)), [Some(vec![1, 2, 3, 0]), None]);
}

/// A variation of a set: kept and written back as said, read by both.
#[test]
fn set_read() {
    let text = "[Tree 1]\nmodel=Tree0.mdx\nset=D\\Tree\\Tree,10\n31=D\\Fall.blp\n";
    let s = settings(text).unwrap();
    assert_eq!((s[0].text().as_str(), s[0].instead.len()), (text, 1));
    assert_eq!(set_of(s[0].set.as_deref().unwrap()), Some(("D\\Tree\\Tree".into(), 10)));
    let e = Element { set: s[0].set.clone(), ..Default::default() };
    assert_eq!(Element::of(&e.doc()), e);
}
