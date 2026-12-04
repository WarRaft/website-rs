use super::*;

const POST: &str = "Intro.\n\n## Создание\n\nText one.\n\n```jass\n# not a heading\n```\n\n### Deeper\n\nStill in.\n\n## Next\n\nOut.";

#[test]
fn a_headings_section() {
    let text = |a: &str| section(POST, a).map(|(t, _)| t);
    assert_eq!(text(&slug("Создание")).unwrap(), "Text one.\n\n```jass\n# not a heading\n```\n\n### Deeper\n\nStill in.");
    assert_eq!(section(POST, "deeper").unwrap(), ("Still in.".to_string(), "Deeper".to_string()));
    assert_eq!(text("next").unwrap(), "Out.");
    assert_eq!(text("none"), None);
    assert_eq!(text("").unwrap(), POST);
    // A heading met again: its id `-2`, as the page's.
    assert_eq!(section("## A\n\none\n\n## A\n\ntwo", "a-2").unwrap().0, "two");
}

#[test]
fn slugs_as_the_page_makes_them() {
    assert_eq!(slug("Округление и сравнение (только #UjAPI)"), "округление-и-сравнение-только-ujapi");
    assert_eq!(slug("**bold** x_y"), "bold-x_y");
}
