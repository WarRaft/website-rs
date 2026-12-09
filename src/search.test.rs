use super::*;

fn found(s: &Search, q: &str) -> Vec<String> {
    find_in(s, q).unwrap()
}

#[test]
fn words_forms_typos_prefixes_and_names() {
    let s = index_of(&[
        ("a", "Thrall (Far Seer)", "The Warchief of the Horde.", "Blizzard\nThrall.mdx\nunits orc thrall thrall"),
        ("b", "Модели героев", "Как сделать модель героя для карты.", "Nazar"),
        ("c", "CreateUnit", "native CreateUnit takes player id ...", ""),
        ("d", "Lords_Rock0", "", "doodads lordaeronsummer rocks lords_rock lords_rock0"),
    ]);
    // A word, any case; the title first.
    assert_eq!(found(&s, "thrall"), ["a"]);
    // A form of it (stems): модель / модели, героя / героев.
    assert_eq!(found(&s, "модель героя"), ["b"]);
    // Mistyped by a letter.
    assert_eq!(found(&s, "warchif"), ["a"]);
    // The last word as typed so far.
    assert_eq!(found(&s, "warch"), ["a"]);
    // A name whole, and by its parts.
    assert_eq!(found(&s, "CreateUnit"), ["c"]);
    assert_eq!(found(&s, "create unit"), ["c"]);
    // Every word must be found.
    assert!(found(&s, "thrall модель").is_empty());
    // A file's name, a game path's words.
    assert_eq!(found(&s, "lords rock"), ["d"]);
}
