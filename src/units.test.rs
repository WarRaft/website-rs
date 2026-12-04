use super::*;

fn texts(src: &str) -> Vec<(Kind, &str)> {
    units(src).iter().map(|u| (u.kind, u.text(src))).collect()
}

#[test]
fn units_of_a_post() {
    let src = "<title>Типы</title>\n<lang>ru</lang>\n<tags>jass</tags>\nПервый абзац\nего вторая строка.\n\nВторой.\n## Заголовок\n- пункт `код`\n1. второй\n-# мелко\n```jass\nlocal integer i\n```\n<math>\nx^2\n</math>\n<include>/post/6b122d97c7a4cf025156b45f#x</include>\n> [!NOTE] Заметка\n> в выноске\n<table>\n<tr><th>Тип</th><td colspan=\"2\">`<td>` в коде</td></tr>\n</table>\nконец";
    assert_eq!(
        texts(src),
        [
            (Kind::Title, "Типы"),
            (Kind::Paragraph, "Первый абзац\nего вторая строка."),
            (Kind::Paragraph, "Второй."),
            (Kind::Heading(2), "Заголовок"),
            (Kind::Item, "пункт `код`"),
            (Kind::Item, "второй"),
            (Kind::Subtext, "мелко"),
            (Kind::CalloutTitle, "Заметка"),
            (Kind::Quoted, "в выноске"),
            (Kind::Cell, "Тип"),
            (Kind::Cell, "`<td>` в коде"),
            (Kind::Paragraph, "конец"),
        ]
    );
}

#[test]
fn the_rest_quoted_and_code_in_a_quote() {
    let src = "a\n> ```\n> code\n> ```\n> # h\n>>> b\n# c";
    assert_eq!(texts(src), [(Kind::Paragraph, "a"), (Kind::Heading(1), "h"), (Kind::Paragraph, "b"), (Kind::Heading(1), "c")]);
}

#[test]
fn replaced_in_place() {
    let src = "<title>A</title>\n# B\nc";
    let u = units(src);
    assert_eq!(replaced(src, &u, |i| (i != 1).then(|| format!("<{i}>"))), "<title><0></title>\n# B\n<2>");
    assert_eq!(hash("a\r\nb"), hash("a\nb"));
    assert_ne!(hash("a"), hash("b"));
}

#[test]
fn a_lang_element() {
    let m = crate::meta::parse("<lang>ru</lang>\n<translation>ru → en</translation>\ntext").unwrap();
    assert_eq!(m.lang.as_deref(), Some("ru"));
    assert_eq!(m.translation.as_deref(), Some("ru → en"));
}
