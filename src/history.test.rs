use super::*;

#[test]
fn lines_counted() {
    assert_eq!(counts("", "a\nb\n"), (2, 0));
    assert_eq!(counts("a\nb\nc\n", "a\nB\nc\nd\n"), (2, 1));
}

#[test]
fn a_changed_line_its_words_marked() {
    let d = diff("<title>Map</title>\n\none\ntwo\nthree\nfour\nfive\nsix\nseven\n", "<title>Map 2</title>\n\none\ntwo\nthree\nfour\nfive\nsix\nseven\n");
    let hunks = d.as_array().unwrap();
    assert_eq!(hunks.len(), 1);
    // The change and 3 lines after it.
    let lines = hunks[0]["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 5);
    assert_eq!((lines[0]["t"].as_str(), lines[0]["o"].as_u64()), (Some("-"), Some(1)));
    assert_eq!((lines[1]["t"].as_str(), lines[1]["n"].as_u64()), (Some("+"), Some(1)));
    let marked: Vec<&str> = lines[1]["parts"].as_array().unwrap().iter().filter(|p| p[0] == true).map(|p| p[1].as_str().unwrap()).collect();
    assert_eq!(marked.concat().trim(), "2");
    assert_eq!(unified(&d).lines().next(), Some("@@ -1 +1 @@"));
    assert!(unified(&d).contains("+<title>Map 2</title>\n"));
}

#[test]
fn far_changes_apart() {
    let old: String = (1..=20).map(|i| format!("{i}\n")).collect();
    let new = old.replacen("2\n", "two\n", 1).replacen("19\n", "nineteen\n", 1);
    assert_eq!(diff(&old, &new).as_array().unwrap().len(), 2);
    assert_eq!(diff(&old, &old), json!([]));
}

#[test]
fn russian_words_marked() {
    let d = diff("Карта для выживания на четверых.\n", "Карта для выживания на шестерых.\n");
    let parts = &d[0]["lines"][1]["parts"];
    let marked: Vec<&str> = parts.as_array().unwrap().iter().filter(|p| p[0] == true).map(|p| p[1].as_str().unwrap()).collect();
    assert!(!marked.is_empty() && marked == ["шестерых"]);
}

#[test]
fn a_rewritten_line_not_in_pieces() {
    let d = diff("one two three\n", "completely other words here\n");
    assert!(d[0]["lines"].as_array().unwrap().iter().all(|l| l["parts"].as_array().unwrap().iter().all(|p| p[0] == false)));
    assert_eq!(tokens("a_b, c  d"), ["a_b", ",", " ", "c", "  ", "d"]);
}

#[test]
fn the_last_line_not_changed_by_one_after_it() {
    assert_eq!(counts("a\nb", "a\nb\nc"), (1, 0));
}
