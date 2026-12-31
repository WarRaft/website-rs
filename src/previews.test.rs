use super::*;

#[test]
fn what_is_made_again() {
    assert_eq!(to_redo(None, None), doc! { "kind": "model", "preview": { "$exists": true } });
    let keys = ["a".to_string()];
    let f = to_redo(Some(&keys), Some(5));
    assert_eq!(f.get_document("_id").unwrap(), &doc! { "$in": ["a"] });
    // No time kept: made before any.
    assert_eq!(f.get_document("preview_at").unwrap(), &doc! { "$not": { "$gte": DateTime::from_millis(5) } });
}

#[test]
fn what_a_better_drawer_makes_again() {
    let ids = doc! { "$in": ["a"] };
    let lower = doc! { "$not": { "$gte": 2 } };
    let (made, failed) = outdated("portrait", 2, &ids);
    let made = made.unwrap();
    // One already waiting isn't counted; of no version: the first's.
    assert_eq!((made.get_document("preview_v.portrait").unwrap(), made.get_document("preview_stale").unwrap()), (&lower, &doc! { "$ne": true }));
    assert_eq!(failed.get_document("failed_v.portrait").unwrap(), &lower);
    // The first has nobody's to make again; what failed unsaid is tried.
    let (made, failed) = outdated("model", 1, &ids);
    assert!(made.is_none() && failed.contains_key("failed_v.model"));
}

#[test]
fn what_waits() {
    assert!(waits(&doc! {}) && waits(&doc! { "preview": "a", "preview_stale": true }));
    assert!(!waits(&doc! { "preview": "a" }) && !waits(&doc! { "preview_failed": "why" }) && !waits(&doc! { "preview": "a", "preview_stale": true, "preview_failed": "why" }));
}
