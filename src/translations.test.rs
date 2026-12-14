use super::*;

const POST: &str = "<title>Типы</title>\n<lang>ru</lang>\nВ JASS есть `integer` и [ссылка](https://x.y).\n\nВторой абзац.\n## Заголовок\n```jass\nlocal integer i\n```";

fn answer(title: &str, a: &str, b: &str, h: &str) -> String {
    format!("<reply>6b122d97c7a4cf025156b45f</reply>\n<translation>ru → en</translation>\n<title>{title}</title>\n{a}\n\n{b}\n## {h}\n```jass\nlocal integer i\n```")
}

fn ru(n: usize) -> Vec<String> {
    vec!["ru".to_string(); n]
}

#[test]
fn codes_and_pairs() {
    assert_eq!(code("pt-BR").as_deref(), Some("pt-BR"));
    assert_eq!(code("RU").as_deref(), Some("ru"));
    assert_eq!(code("russian"), None);
    assert_eq!(pair("ru → en"), Some(("ru".into(), "en".into())));
    assert_eq!(pair("ru->zh-Hant"), Some(("ru".into(), "zh-Hant".into())));
    assert_eq!(pair("ru → ru"), None);
    assert_eq!(chain_of("uk,pt-BR,en-US,en"), ["uk", "pt-BR", "pt", "en-US", "en"]);
}

#[test]
fn a_translation_read_unit_by_unit() {
    let a = answer("Types", "JASS has `integer` and [a link](https://x.y).", "Второй абзац.", "Heading");
    let done = read(POST, &ru(4), &a).unwrap();
    // The second paragraph left as it was: not translated.
    assert_eq!(done.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["Types", "JASS has `integer` and [a link](https://x.y).", "Heading"]);
    assert_eq!(done[0].src, crate::units::hash("Типы"));
}

#[test]
fn what_stays_and_the_structure() {
    let a = answer("Types", "JASS has `int` and [a link](https://x.y).", "Second.", "Heading");
    assert!(read(POST, &ru(4), &a).unwrap_err().contains("`int`"));
    let a = answer("Types", "JASS has `integer` and [a link](https://x.y).", "- Second.", "Heading");
    assert!(read(POST, &ru(4), &a).unwrap_err().contains("a list item"));
}

#[test]
fn shown_in_the_readers_languages_and_dropped_when_changed() {
    let a = answer("Types", "JASS has `integer` and [a link](https://x.y).", "Second paragraph.", "Heading");
    let units: Vec<Document> = read(POST, &ru(4), &a).unwrap().into_iter().map(|d| doc! { "lang": d.lang, "src": d.src, "text": d.text }).collect();
    let en = doc! { "value": "en", "units": units };
    let table = Table::of(&[en.clone()]);
    let (text, langs) = compose(POST, "ru", &table, &["en".into(), "ru".into()]);
    assert!(text.starts_with("<title>Types</title>\n<lang>ru</lang>\nJASS has"));
    assert_eq!(langs, ["en"; 4]);
    assert_eq!(progress(POST, "ru", &table), [("ru".to_string(), 100), ("en".to_string(), 100)]);
    // The author changes a paragraph: its translation goes, the rest stays.
    let changed = POST.replace("Второй абзац.", "Второй абзац, исправлен.");
    let (text, langs) = compose(&changed, "ru", &table, &["en".into(), "ru".into()]);
    assert!(text.contains("Второй абзац, исправлен.") && text.contains("Heading"));
    assert_eq!(langs, ["en", "en", "ru", "en"]);
    // Chinese from the English: there while the English is.
    let (source, slangs) = compose(POST, "ru", &table, &["en".into(), "ru".into()]);
    let zh_answer = source.replace("<lang>ru</lang>\n", "").replace("Second paragraph.", "第二段。");
    let zh: Vec<Document> = read(&source, &slangs, &zh_answer).unwrap().into_iter().map(|d| doc! { "lang": d.lang, "src": d.src, "text": d.text }).collect();
    let table = Table::of(&[en, doc! { "value": "zh", "units": zh }]);
    let (text, _) = compose(POST, "ru", &table, &["zh".into(), "ru".into()]);
    assert!(text.contains("第二段。"));
    let (text, _) = compose(&changed, "ru", &table, &["zh".into(), "en".into(), "ru".into()]);
    assert!(text.contains("Второй абзац, исправлен.") && !text.contains("第二段"));
}

#[test]
fn what_a_translation_is_of() {
    let src = "Первая.\n\nВторая.";
    let t = Table::of(&[doc! { "value": "en", "units": [{ "lang": "ru", "src": hash("Первая."), "text": "First." }] }]);
    let of = originals(src, "ru", &t);
    // The post's own texts, and those it's translated into (one into `uk` may be from `en`).
    assert_eq!(of.get(&hash("Вторая.")).map(String::as_str), Some("Вторая."));
    assert_eq!(of.get(&hash("First.")).map(String::as_str), Some("First."));
    assert_eq!(of.get(&hash("Была другая.")), None);
}
