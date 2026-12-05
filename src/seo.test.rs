use super::*;

#[test]
fn raw_html_is_text() {
    let h = markdown("hi <script>alert(1)</script>\n\n<img src=x onerror=alert(1)>");
    assert!(!h.contains("<script>") && !h.contains("<img src=x"), "{h}");
    assert!(h.contains("&lt;script&gt;"), "{h}");
}

#[test]
fn only_safe_addresses() {
    let h = markdown("[a](javascript:alert(1)) [b](https://x.org) [c](/post/1) ![d](data:image/png;base64,AA)");
    assert!(!h.contains("javascript:") && !h.contains("data:"), "{h}");
    assert!(h.contains("href=\"https://x.org\"") && h.contains("href=\"/post/1\""), "{h}");
}

#[test]
fn a_post_page() {
    let h = post_html("CreateUnit", "jassdoc", &[("jass".into(), "JASS".into())], Some("native CreateUnit takes nothing returns unit"), "Makes a **unit**.");
    assert!(h.contains("<h1>CreateUnit</h1>") && h.contains("href=\"/t/jass\">#JASS</a>") && h.contains("<strong>unit</strong>") && h.contains("language-jass"), "{h}");
}

#[test]
fn a_callout_its_title() {
    let h = markdown("> [!PARAM] id\n> The owner.");
    assert!(h.contains("<strong>id</strong>") && !h.contains("[!PARAM]"), "{h}");
}
