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
