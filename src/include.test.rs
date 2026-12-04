use super::*;

const POST: &str = "Intro.\n\n## Создание\n\nText one.\n\n```jass\n# not a heading\n```\n\n### Deeper\n\nStill in.\n\n## Next\n\nOut.";

#[test]
fn a_headings_section() {
    assert_eq!(section(POST, &slug("Создание")).unwrap(), "Text one.\n\n```jass\n# not a heading\n```\n\n### Deeper\n\nStill in.");
    assert_eq!(section(POST, "deeper").unwrap(), "Still in.");
    assert_eq!(section(POST, "next").unwrap(), "Out.");
    assert_eq!(section(POST, "none"), None);
    assert_eq!(section(POST, "").unwrap(), POST);
}

#[test]
fn slugs_as_the_page_makes_them() {
    assert_eq!(slug("Округление и сравнение (только #UjAPI)"), "округление-и-сравнение-только-ujapi");
    assert_eq!(slug("**bold** x_y"), "bold-x_y");
}
