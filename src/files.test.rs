use super::*;

#[test]
fn ids_are_short_and_youtubes() {
    let ids: Vec<String> = (0..1000).map(|_| new_id()).collect();
    assert!(ids.iter().all(|i| is_id(i)));
    let mut seen = ids.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), ids.len());
    // Every kind of character comes.
    let all: String = ids.concat();
    assert!(all.bytes().any(|c| c.is_ascii_uppercase()) && all.bytes().any(|c| c.is_ascii_lowercase()) && all.bytes().any(|c| c.is_ascii_digit()));
    assert!(!is_id("6b11361c718b63299981af00") && !is_id("abc/def_ghi") && !is_id("short"));
}
