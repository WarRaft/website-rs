use super::*;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

#[test]
fn read_and_written() {
    let text = format!("<bundle>\nname = Runic = Witch\nmodel = {A}\n0 = {B}\n1 = ?war3mapImported\\a b.blp\ne0 = {A}\ne0.0 = {B}\nportrait = {C}\nportrait.0 = {B}\nicon = {B}\n{B} = {C}\n</bundle>");
    let inner = text.trim_start_matches("<bundle>").trim_end_matches("</bundle>");
    let b = Bundle::parse(inner).unwrap();
    assert_eq!(b.text(), text);
    assert_eq!(Bundle::of(&b.doc()), b);
    assert_eq!(b.name.as_deref(), Some("Runic = Witch"));
    assert_eq!(b.keys(), [A, C, B]);
    assert_eq!(b.slots[1], Slot { slot: "1".into(), name: "war3mapImported\\a b.blp".into(), key: None });
    // The portrait wears its own, the replaced textures replaced in both.
    let worn = |part| b.swapped(b.wear(part)).iter().map(|s| (s.slot.clone(), s.key.clone())).collect::<Vec<_>>();
    assert_eq!(worn("portrait."), [("0".to_string(), Some(C.to_string()))]);
    assert_eq!(worn("")[0], ("0".to_string(), Some(C.to_string())));
    assert_eq!(worn("").len(), 4);
}

#[test]
fn a_set_and_a_skin() {
    let b = Bundle::parse(&format!("name = Console\nUI/Console/Human/A.blp = {A}\nUI\\Console\\Human\\B.blp = {B}")).unwrap();
    assert_eq!(b.paths[0], ("UI\\Console\\Human\\A.blp".to_string(), A.to_string()));
    let s = Bundle::parse(&format!("model = {}\n{B} = {C}", A.to_uppercase())).unwrap();
    assert_eq!((s.model.as_deref(), s.swaps.len(), s.slots.len()), (Some(A), 1, 0));
}

#[test]
fn refused() {
    for (text, why) in [
        (String::new(), "nothing in it"),
        ("name = x".into(), "nothing in it"),
        (format!("0 = {A}"), "are a model's"),
        (format!("model = {A}\nmodel = {B}"), "twice"),
        (format!("model = {A}\n0 = {A}\n0 = {B}"), "twice"),
        (format!("model = {A}\n0 = skin.blp"), "?name"),
        (format!("model = {A}\nportrait.0 = {B}"), "no `portrait"),
        (format!("model = {A}\nUI\\x.blp = {B}"), "not both"),
        (format!("UI\\x.blp = {B}\nui/X.tga = {A}"), "this path twice"),
        (format!("UI\\x = {B}"), "extension"),
        (format!("model = {A}\nportait = {B}"), "not name, model"),
        (format!("model {A}"), "what = which"),
        ("model = 12".into(), "64 hex"),
    ] {
        let e = Bundle::parse(&text).unwrap_err();
        assert!(e.contains(why), "{text}: {e}");
    }
    for (s, yes) in [("0", true), ("12", true), ("e0", true), ("e0.3", true), ("portrait.0", true), ("portrait.e1.0", true), ("portrait", false), ("e", false), ("e0.portrait.0", false), ("x.0", false), ("0.1", false), ("", false)] {
        assert_eq!(is_place(s), yes, "{s}");
    }
}

#[test]
fn a_look() {
    let slot = |slot: &str, key: &str| Slot { slot: slot.into(), name: "x.blp".into(), key: Some(key.into()) };
    let usual = [slot("0", A), slot("1", B)];
    let skin = [(A.to_string(), C.to_string())];
    // As usual: what's replaced alone.
    let mut b = Bundle { model: Some(A.into()), slots: usual.to_vec(), ..Default::default() };
    b.look(&skin, &usual);
    assert_eq!((b.slots.len(), &b.swaps[..]), (0, &skin[..]));
    // Dressed otherwise: every place, with it in.
    let mut b = Bundle { model: Some(A.into()), slots: vec![slot("0", A), slot("1", C)], ..Default::default() };
    b.look(&skin, &usual);
    assert_eq!((b.slots.iter().map(|s| s.key.as_deref().unwrap()).collect::<Vec<_>>(), b.swaps.len()), (vec![C, C], 0));
    // A skin's texture replaced again, and put back.
    let mut b = Bundle { model: Some(A.into()), swaps: skin.to_vec(), ..Default::default() };
    b.look(&[(C.into(), B.into())], &usual);
    assert_eq!(b.swaps, [(A.to_string(), B.to_string())]);
    b.look(&[(B.into(), A.into())], &usual);
    assert!(b.swaps.is_empty());
}
