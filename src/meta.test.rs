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
fn a_tags_mark_is_not_its_name() {
    let m = parse("<tags>#Herodef ##jass # map</tags>\n<tags add>#pve</tags>\n<tags rm>#pvp</tags>\n").unwrap();
    assert_eq!(m.tags, ["Herodef", "jass", "map"]);
    assert_eq!(m.tags_add, ["pve"]);
    assert_eq!(m.tags_rm, ["pvp"]);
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
    let (names, ids) = mentions("hi @Nazar_punk and @nazar_punk, mail a@b.c, `@code`\n```\n@block\n```\n<@466179529573138440> @x @два");
    assert_eq!(names, ["Nazar_punk", "nazar_punk", "два"]);
    assert_eq!(ids, ["466179529573138440"]);
}

#[test]
fn proposals_read_apart_from_its_own() {
    let m = parse("<reply>a</reply>\n<tags>own</tags>\n<tags add>map  pve</tags>\n<tags rm>pvp</tags>\n<author add>Мой  кот</author>\nwhy").unwrap();
    assert_eq!(m.tags, ["own"]);
    assert_eq!(m.tags_add, ["map", "pve"]);
    assert_eq!(m.tags_rm, ["pvp"]);
    assert_eq!(m.author_add.as_deref(), Some("Мой кот"));
    assert!(m.authors.is_empty());
    assert_eq!(m.body.trim(), "why");
}

#[test]
fn texts_changed_by_meaning() {
    let src = "<title>T</title>\n<tags>map</tags>\n\ntext <tags>no</tags>\n<tags>pvp x</tags> after\n";
    assert_eq!(tag_added(src, "pve"), "<title>T</title>\n<tags>map pve</tags>\n\ntext <tags>no</tags>\n<tags>pvp x</tags> after\n");
    assert_eq!(tags_removed(src, |w| w == "map" || w == "pvp"), "<title>T</title>\n\ntext <tags>no</tags>\n<tags>x</tags> after\n");
    assert_eq!(tag_added("<title>T</title>\nbody", "map"), "<title>T</title>\n<tags>map</tags>\nbody");
    assert_eq!(author_added("<title>T</title>\nbody", "Василий"), "<title>T</title>\n<author>Василий</author>\nbody");
    assert_eq!(author_added("<title>T</title>\n<author>A</author>\nbody", "B"), "<title>T</title>\n<author>A</author>\n<author>B</author>\nbody");
    assert_eq!(authors_without("<title>T</title>\n<author>A</author>\n<author>B</author>\nbody", |n| n == "A"), "<title>T</title>\n<author>B</author>\nbody");
    let m = parse("<author>Мой  кот</author>\n<author>мой кот</author>\n<author>B</author>\nx").unwrap();
    assert_eq!(m.authors, ["Мой кот", "B"]);
}

#[test]
fn map_is_an_empty_pair() {
    let m = parse("<title>Last Guards</title>\n<map></map>\n<files>a</files>").unwrap();
    assert!(m.map);
    assert_eq!(m.files, ["a"]);
    assert!(parse("<map>x</map>").is_err());
    assert!(parse("<map></map>\n<map></map>").is_err());
    assert!(!parse("<map>").unwrap().map);
    assert_eq!(map_added("<title>A</title>\ntext"), "<title>A</title>\n<map></map>\ntext");
    assert_eq!(map_added("<title>A</title>"), "<title>A</title>\n<map></map>\n");
}

#[test]
fn one_carrier() {
    let m = parse("<carrier>?at=hand left&seq=3</carrier>\nText.").unwrap();
    assert_eq!((m.carrier.as_deref(), m.body.trim()), (Some("?at=hand left&seq=3"), "Text."));
    assert_eq!(parse("<carrier></carrier>\n<carrier></carrier>"), Err("one <carrier>".into()));
}

#[test]
fn others_elements_by_lines() {
    let m = parse("<model></model>\n<elements>\nhttps://warraft.org/post/a\nhttps://warraft.org/post/b?look=2\n</elements>\nText.").unwrap();
    assert_eq!(m.elements, ["https://warraft.org/post/a", "https://warraft.org/post/b?look=2"]);
    assert_eq!(m.body, "\n\nText.");
}

#[test]
fn what_is_said_in_a_model() {
    let said = "[Blue, one]\nmodel=Shield.mdx\nshield.blp=blue.blp\n\n[UI]\nUI\\Console\\Human\\a.blp=tile.blp";
    let text = format!("<title>A</title>\n<model>\n{said}\n</model>\n<files>a b</files>\nText.");
    let m = parse(&text).unwrap();
    assert_eq!((m.model, m.said.as_deref(), m.body.trim()), (true, Some(said), "Text."));
    // Its files out of the text, the rest as it was.
    let out = files_out(&text);
    assert_eq!(out, format!("<title>A</title>\n<model>\n{said}\n</model>\nText."));
    assert_eq!(files_out(&out), out);
    // Put in an empty one; nowhere to: none.
    let put = said_in("<title>A</title>\n<model></model>\nText.", said).unwrap();
    assert_eq!(parse(&put).unwrap().said.as_deref(), Some(said));
    assert_eq!(said_in("Text.", said), None);
    // (Only the element: a word about it stays.)
    assert_eq!(files_out("See `<files>a</files>` there."), "See `<files>a</files>` there.");
}
