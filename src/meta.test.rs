use super::*;

#[test]
fn elements_read_and_left_out_of_the_body() {
    let m = parse("<title>Last Guards</title>\n<tags>map  jass\nvjass</tags>\n<reply>a b</reply>\nThe text.\n<tags>zinc</tags> after\n").unwrap();
    assert_eq!(m.title.as_deref(), Some("Last Guards"));
    assert_eq!(m.tags, ["map", "jass", "vjass", "zinc"]);
    assert_eq!(m.reply, ["a", "b"]);
    // The newlines after the elements stay (as in the page's parser).
    assert_eq!(m.body, "\n\n\nThe text.\n after\n");
}

#[test]
fn only_at_a_lines_start_outside_code_and_quotes() {
    let src = "x <title>no</title>\n```\n<title>no</title>\n```\n> <tags>no</tags>\n<foo>x</foo>\n>>> q\n<title>no</title>";
    let m = parse(src).unwrap();
    assert_eq!(m, Meta { body: src.to_string(), ..Meta::default() });
}

#[test]
fn unclosed_is_text_and_one_title() {
    assert_eq!(parse("<title>open\ntext").unwrap().title, None);
    assert!(parse("<title>a</title>\n<title>b</title>").is_err());
}

#[test]
fn mentions_outside_code() {
    let (names, ids) = mentions("hi @Nazar_punk and @nazar_punk, mail a@b.c, `@code` ```\n@block\n``` <@466179529573138440> @x @два");
    assert_eq!(names, ["Nazar_punk", "nazar_punk", "два"]);
    assert_eq!(ids, ["466179529573138440"]);
}
