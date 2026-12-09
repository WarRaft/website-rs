use super::*;

/// Every collection's required fields are among its fields, each field
/// says what it is, and no collection is named twice.
#[test]
fn schemas_whole() {
    let all = all();
    let mut names: Vec<&str> = all.iter().map(|(n, ..)| *n).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all.len());
    for (name, about, s) in &all {
        assert!(!about.is_empty(), "{name}");
        let props = s.get_document("properties").unwrap();
        for r in s.get_array("required").into_iter().flatten() {
            assert!(props.contains_key(r.as_str().unwrap()), "{name}: {r} required, not a field");
        }
        assert!(props.contains_key("_id"), "{name}: no _id");
    }
}
