//! What search engines read: `/sitemap.xml` (the site's sections, every
//! post with a title, every tag's page; a post's last change its
//! `lastmod`), `/robots.txt` (everything allowed, the sitemap named), and
//! a post's text as HTML in the page itself (embed.rs puts it in `<main
//! id="page">`, which the SPA replaces as it starts), so it's read
//! without running the page's JavaScript. The text's Markdown as HTML
//! here: raw HTML in it shown as text, links and pictures only to
//! http(s), mailto and the site's own paths.

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc};
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag};

/// The site's address as asked (nginx's host).
pub fn origin(req: &Req) -> String {
    format!("https://{}", req.header("host").unwrap_or("warraft.org"))
}

/// GET /robots.txt.
pub fn robots(req: &Req) -> Reply {
    Reply::new(200, "text/plain; charset=utf-8", format!("User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n", origin(req)))
}

/// The sections a sitemap names (the site's pages with content).
const SECTIONS: [&str; 8] = ["/", "/games", "/maps", "/models", "/textures", "/tags", "/authors", "/natives"];

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// GET /sitemap.xml.
pub async fn sitemap(req: &Req) -> Reply {
    let o = origin(req);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    let mut url = |path: &str, lastmod: Option<String>| {
        out += &format!("<url><loc>{}{}</loc>{}</url>\n", xml(&o), xml(path), lastmod.map(|l| format!("<lastmod>{l}</lastmod>")).unwrap_or_default());
    };
    for s in SECTIONS {
        url(s, None);
    }
    if let Some(db) = crate::db() {
        let posts = db.collection::<Document>("post");
        // A sitemap names 50,000 at most.
        let list: Vec<Document> = match posts.find(doc! { "title": { "$type": "string" } }).projection(doc! { "edited": 1 }).sort(doc! { "_id": -1 }).limit(45_000).await {
            Ok(cur) => cur.try_collect().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        for p in &list {
            let Ok(id) = p.get_object_id("_id") else { continue };
            let at = p.get_datetime("edited").map(|d| d.timestamp_millis()).unwrap_or(id.timestamp().timestamp_millis());
            let day = mongodb::bson::DateTime::from_millis(at).try_to_rfc3339_string().ok().map(|s| s[..10].to_string());
            url(&format!("/post/{}", id.to_hex()), day);
        }
        let tags: Vec<Bson> = posts.distinct("tags", doc! {}).await.unwrap_or_default();
        for t in tags.iter().filter_map(Bson::as_str).take(4_000) {
            url(&format!("/t/{}", form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>()), None);
        }
    }
    out += "</urlset>\n";
    Reply::new(200, "application/xml; charset=utf-8", out).header("Cache-Control", "max-age=3600".into())
}

/// A link's or a picture's address kept: http(s), mailto, the site's own
/// (a path, `#…`, `?…`), a relative one without a scheme; else none.
fn safe(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    match u.find(':') {
        None => true,
        Some(c) => ["http", "https", "mailto"].contains(&&u[..c]) || u[..c].contains(['/', '?', '#']),
    }
}

/// A callout's first line (`> [!PARAM] x`, `> [!NOTE]`) as its title in
/// bold, its kind dropped (the site's page draws it as a box).
fn callouts(md: &str) -> String {
    md.lines()
        .map(|l| {
            let start = l.len() - l.trim_start().len();
            let Some(r) = l[start..].strip_prefix('>').map(str::trim_start).and_then(|r| r.strip_prefix("[!")) else { return l.to_string() };
            match r.split_once(']') {
                Some((kind, rest)) if !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphabetic()) => {
                    let rest = rest.trim();
                    format!("{}> {}", &l[..start], if rest.is_empty() { String::new() } else { format!("**{rest}**") })
                }
                _ => l.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Markdown as HTML (CommonMark, tables, strikethrough, task lists): its
/// raw HTML as text, unsafe addresses `#`.
pub fn markdown(md: &str) -> String {
    let md = callouts(md);
    let parser = Parser::new_ext(&md, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS).map(|e| match e {
        Event::Html(s) | Event::InlineHtml(s) => Event::Text(s),
        Event::Start(Tag::Link { link_type, dest_url, title, id }) => Event::Start(Tag::Link { link_type, dest_url: if safe(&dest_url) { dest_url } else { CowStr::from("#") }, title, id }),
        Event::Start(Tag::Image { link_type, dest_url, title, id }) => Event::Start(Tag::Image { link_type, dest_url: if safe(&dest_url) { dest_url } else { CowStr::from("#") }, title, id }),
        e => e,
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

fn text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A post as its page's HTML before the SPA: its title, who made it, its
/// tags (links), the declaration a native's post makes, its text.
pub fn post_html(title: &str, credit: &str, tags: &[(String, String)], native: Option<&str>, body: &str) -> String {
    let mut h = format!("<article class=\"post\">\n<h1>{}</h1>\n", text(title));
    if !credit.is_empty() {
        h += &format!("<p>{}</p>\n", text(credit));
    }
    if !tags.is_empty() {
        let links: Vec<String> = tags.iter().map(|(id, name)| format!("<a class=\"tag\" href=\"/t/{}\">#{}</a>", form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>(), text(name))).collect();
        h += &format!("<p class=\"tags\">{}</p>\n", links.join(" "));
    }
    if let Some(n) = native {
        h += &format!("<pre><code class=\"language-jass\">{}</code></pre>\n", text(n));
    }
    h += &markdown(body);
    h += "</article>";
    h
}

#[cfg(test)]
#[path = "seo.test.rs"]
mod tests;
