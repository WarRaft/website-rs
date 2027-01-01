use super::*;

#[test]
fn what_is_made_again() {
    // Models and looks.
    assert_eq!(to_redo(None, None), doc! { "kind": { "$in": ["model", "look"] }, "preview": { "$exists": true } });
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
fn the_versions_a_drawer_says() {
    let of = |s: &str| serde_json::from_str::<Drawer>(s).unwrap().doc();
    assert_eq!(of(r#"{"model":2,"portrait":3,"blank":4}"#), doc! { "model": 2, "portrait": 3, "blank": 4, "dress": 1 });
    // One that knows of no empty ones: the first.
    assert_eq!(of(r#"{"model":2,"portrait":2}"#).get_i32("blank"), Ok(1));
}

#[test]
fn what_waits() {
    assert!(waits(&doc! {}) && waits(&doc! { "preview": "a", "preview_stale": true }));
    assert!(!waits(&doc! { "preview": "a" }) && !waits(&doc! { "preview_failed": "why" }) && !waits(&doc! { "preview": "a", "preview_stale": true, "preview_failed": "why" }));
}

#[test]
fn nothing_of_a_closed_model() {
    let shut = [Bson::String("a".into())];
    // Neither it nor a look of it.
    assert_eq!(open(doc! { "kind": "model" }, &shut), doc! { "kind": "model", "_id": { "$nin": ["a"] }, "model": { "$nin": ["a"] } });
}
