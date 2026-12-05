use super::*;

#[test]
fn a_post_page() {
    let body = md::html::html("Makes a **unit**.", &md::html::Opts::default());
    let h = post_html("CreateUnit", "jassdoc", &[("jass".into(), "JASS".into())], Some("native CreateUnit takes nothing returns unit"), &body);
    assert!(h.contains("<h1>CreateUnit</h1>") && h.contains("href=\"/t/jass\">#JASS</a>") && h.contains("<strong>unit</strong>") && h.contains("language-jass"), "{h}");
}
