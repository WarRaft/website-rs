use super::*;

fn slot(slot: &str, name: &str, key: Option<&str>) -> Slot {
    Slot { slot: slot.into(), name: name.into(), key: key.map(String::from) }
}

#[test]
fn a_look_is_what_it_wears() {
    let (red, blue) = ("a".repeat(64), "b".repeat(64));
    let one = [slot("0", "x.blp", Some(&red)), slot("1", "y.blp", None)];
    // Their order and the names asked for by are nothing to it.
    let same = [slot("1", "", None), slot("0", "other.blp", Some(&red))];
    assert_eq!(key_of("m", &one), key_of("m", &same));
    assert!(crate::files::is_sha(&key_of("m", &one)));
    // Another texture, another model, a place more: another look.
    let other_texture = [slot("0", "x.blp", Some(&blue)), slot("1", "y.blp", None)];
    assert_ne!(key_of("m", &one), key_of("m", &other_texture));
    assert_ne!(key_of("m", &one), key_of("n", &one));
    assert_ne!(key_of("m", &one), key_of("m", &one[..1]));
}

#[test]
fn as_usual_is_no_look() {
    let (red, blue) = ("a".repeat(64), "b".repeat(64));
    let model = "c".repeat(64);
    let usual = [slot("0", "x.blp", Some(&red))];
    assert_eq!(other(&model, &[slot("0", "", Some(&red))], &usual), None);
    let worn = [slot("0", "x.blp", Some(&blue))];
    assert_eq!(other(&model, &worn, &usual), Some(key_of(&model, &worn)));
}
