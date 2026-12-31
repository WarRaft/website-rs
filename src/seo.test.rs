use super::*;

#[test]
fn a_post_page() {
    let body = md::html::html("Makes a **unit**.", &md::html::Opts::default());
    let h = post_html("CreateUnit", "jassdoc", &[("jass".into(), "JASS".into())], Some("native CreateUnit takes nothing returns unit"), &body);
    assert!(h.contains("<h1>CreateUnit</h1>") && h.contains("href=\"/t/jass\">#JASS</a>") && h.contains("<strong>unit</strong>") && h.contains("language-jass"), "{h}");
}

#[test]
fn one_address() {
    use hyper::Method;
    assert_eq!(without_www(&Method::GET, "www.warraft.org", "/post/1?a=b").as_deref(), Some("https://warraft.org/post/1?a=b"));
    assert_eq!(without_www(&Method::GET, "www.warraft.org", "/sitemap.xml").as_deref(), Some("https://warraft.org/sitemap.xml"));
    assert_eq!(without_www(&Method::GET, "warraft.org", "/post/1"), None);
    // A section `/files`, not a file; the API and what's sent stay.
    assert!(without_www(&Method::HEAD, "www.warraft.org", "/files").is_some());
    assert_eq!(without_www(&Method::GET, "www.warraft.org", "/files/1/a.png"), None);
    assert_eq!(without_www(&Method::GET, "www.warraft.org", "/api/me"), None);
    assert_eq!(without_www(&Method::POST, "www.warraft.org", "/mcp"), None);
}

#[test]
fn a_pages_address() {
    let of = |path: &str, page: bool| index_tags("https://warraft.org", path, page);
    assert!(of("/", true).contains("href=\"https://warraft.org/\""));
    assert!(of("/maps/", true).contains("href=\"https://warraft.org/maps\""));
    assert!(of("/post/1/history", true).contains("href=\"https://warraft.org/post/1\""));
    assert!(of("/settings", true).contains("noindex") && !of("/settings", true).contains("canonical"));
    assert!(of("/texture/1", true).contains("noindex"));
    assert_eq!(of("/nothing", false), "");
    // Every one of them is a page of the site.
    assert!(OWN.iter().all(|p| crate::embed::PAGES.contains(p)));
}
