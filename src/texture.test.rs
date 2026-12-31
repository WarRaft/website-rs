use super::*;

#[test]
fn called_by_the_game_then_its_upload_then_who_asks() {
    assert_eq!(name(Some("Units\\Orc\\Grunt\\Grunt.blp"), Some("mine.blp"), None).as_deref(), Some("Grunt.blp"));
    assert_eq!(name(None, Some("mine.blp"), Some("a\\b.blp")).as_deref(), Some("mine.blp"));
    assert_eq!(name(None, None, Some("war3mapImported/b.blp")).as_deref(), Some("b.blp"));
    assert_eq!(name(None, None, None), None);
}

#[test]
fn a_path_once_whatever_its_case() {
    let of = |l: &[&str]| once(l.iter().map(|s| s.to_string()));
    assert_eq!(of(&["Units\\A.blp", "units/a.BLP", "", "b.blp"]), ["Units\\A.blp", "b.blp"]);
    assert_eq!(once((0..50).map(|i| format!("{i}.blp"))).len(), PATHS);
}
