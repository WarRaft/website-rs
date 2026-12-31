use super::*;

#[test]
fn plain_markdown() {
    let md = "# Last Guards\n\nA **survival** map: [download](https://x/y) it.\n![shot](/files/a/b.png)\n```\ncode()\n```\n> quoted _words_\n- one\n* two";
    // No pictures in the site's Markdown (a post's files are): `!` and a link, as the page shows it.
    assert_eq!(plain(md), "Last Guards\nA survival map: download it.\n!shot\nquoted words\none\ntwo");
    // A callout is its quote's first line: a later `[!note]` is its text.
    assert_eq!(plain("> [!WARNING] Careful\n> [!note]\n> words"), "Careful\n[!note]\nwords");
    assert_eq!(plain("See [[JASS: types#null]], [[#Loops|below]] and [[Maps]]."), "See JASS: types › null, below and Maps.");
}

#[test]
fn cut_at_a_word() {
    assert_eq!(cut("short", 10), "short");
    assert_eq!(cut("one two three four", 12), "one two…");
    // Russian: characters, not bytes.
    assert_eq!(cut("карта для выживания", 12), "карта для…");
}

#[test]
fn head_escapes_and_picks_the_card() {
    let e = Embed { title: "A \"map\" <b>".into(), description: "x & y".into(), image: Some("/files/1/p.png".into()), large: true, kind: "article", body: String::new() };
    let h = head(&e, "https://warraft.org", "https://warraft.org/post/1", true);
    assert!(h.contains("<title>A &quot;map&quot; &lt;b&gt;</title>"));
    assert!(h.contains(r#"<meta property="og:description" content="x &amp; y">"#));
    assert!(h.contains(r#"<meta property="og:image" content="https://warraft.org/files/1/p.png">"#));
    assert!(h.contains(r#"<meta name="twitter:card" content="summary_large_image">"#));
    assert!(h.contains(&format!(r#"<meta name="theme-color" content="{GOLD}">"#)));
    // No picture of its own: the site's icon, small; a browser's bar dark.
    let h = head(&Embed { title: "t".into(), kind: "website", ..Default::default() }, "https://warraft.org", "https://warraft.org/", false);
    assert!(h.contains(r#"content="https://warraft.org/icon-512.png""#));
    assert!(h.contains(r#"<meta name="twitter:card" content="summary">"#));
    assert!(h.contains(&format!(r#"<meta name="theme-color" content="{BAR}">"#)));
}

#[test]
fn into_the_index() {
    let index = "<head>\n    <!-- meta --><title>WarRaft</title><!-- /meta -->\n</head>";
    assert_eq!(into_index(index, "<title>X</title>"), "<head>\n    <title>X</title>\n</head>");
    // The site's own index.html has the two marks.
    let real = include_str!("../public/index.html");
    assert!(into_index(real, "<title>X</title>").contains("<title>X</title>") && !into_index(real, "").contains("<!-- meta -->"));
}

#[test]
fn the_pages_are_the_spas() {
    // main.mjs's `routes` and `prefixed` keys, in order.
    let js = include_str!("../public/js/main.mjs");
    let keys = |block: &str| -> Vec<String> {
        let start = js.find(block).unwrap();
        let body = &js[start..start + js[start..].find("\n}").unwrap()];
        body.lines().filter_map(|l| l.trim().strip_prefix('\'')).filter_map(|l| l.split_once("':")).map(|(k, _)| k.to_string()).collect()
    };
    assert_eq!(keys("const routes = {"), PAGES);
    // Those `of` reads a part of.
    assert_eq!(keys("const prefixed = {"), ["/t/", "/post/", "/u/", "/authors/", "/texture/", "/model/"]);
}
