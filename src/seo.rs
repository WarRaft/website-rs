//! What search engines read: `/sitemap.xml` (the site's sections, every
//! post with a title, every tag's page; a post's last change its
//! `lastmod`), `/robots.txt` (everything allowed, the sitemap named), and
//! a post's text as HTML in the page itself (embed.rs puts it in `<main
//! id="page">`, which the SPA replaces as it starts), so it's read
//! without running the page's JavaScript. The text's HTML is md-rs's (the
//! site's Markdown, as the page draws it).

use crate::http::{Reply, Req};
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc};

/// The site's address as asked (nginx's host).
pub fn origin(req: &Req) -> String {
    format!("https://{}", req.header("host").unwrap_or("warraft.org"))
}

/// Where a page asked at `www.` is: at the same address without it (the
/// site's one address: else it's there twice for search engines). Only
/// what's read by an address: the API, the assistants', files stay.
pub fn without_www(method: &hyper::Method, host: &str, path: &str) -> Option<String> {
    let host = host.strip_prefix("www.")?;
    let read = matches!(*method, hyper::Method::GET | hyper::Method::HEAD);
    let page = !["/api/", "/mcp", "/.well-known/", "/files/", "/d/"].iter().any(|p| path.starts_with(p));
    (read && page).then(|| format!("https://{host}{path}"))
}

/// Pages with nothing for a search: a user's own, the sign-in's.
const OWN: [&str; 11] = ["/new", "/settings", "/complaints", "/admin", "/files", "/notifications", "/proposals", "/found", "/previews", "/link", "/oauth/authorize"];

/// The head's tags for search engines alone: a page's one address (no
/// query, no `/` at the end; a post's history is its post's), or that it
/// isn't to be found. None for what's no page (it's 404).
pub fn index_tags(origin: &str, path: &str, page: bool) -> String {
    let path = path.trim_end_matches('/');
    if !page {
        return String::new();
    }
    // (A texture's page, a model's of no post: its picture and links, no words of its own.)
    if OWN.contains(&path) || path.starts_with("/texture/") || path.starts_with("/model/") {
        return "\n    <meta name=\"robots\" content=\"noindex\">".into();
    }
    let path = if path.starts_with("/post/") { path.strip_suffix("/history").unwrap_or(path) } else { path };
    let path = if path.is_empty() { "/" } else { path };
    format!("\n    <link rel=\"canonical\" href=\"{}\">", text(&format!("{origin}{path}")))
}

/// GET /robots.txt.
pub fn robots(req: &Req) -> Reply {
    Reply::new(200, "text/plain; charset=utf-8", format!("User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n", origin(req)))
}

/// The sections a sitemap names (the site's pages with content).
const SECTIONS: [&str; 8] = ["/", "/games", "/maps", "/models", "/textures", "/tags", "/authors", "/declarations"];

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

fn text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A post as its page's HTML before the SPA: its title, who made it, its
/// tags (links), the declaration a declaration's post makes, its text (`body`:
/// its HTML, md-rs's).
pub fn post_html(title: &str, credit: &str, tags: &[(String, String)], declaration: Option<&str>, body: &str) -> String {
    let mut h = format!("<article class=\"post\">\n<h1>{}</h1>\n", text(title));
    if !credit.is_empty() {
        h += &format!("<p>{}</p>\n", text(credit));
    }
    if !tags.is_empty() {
        let links: Vec<String> = tags.iter().map(|(id, name)| format!("<a class=\"tag\" href=\"/t/{}\">#{}</a>", form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>(), text(name))).collect();
        h += &format!("<p class=\"tags\">{}</p>\n", links.join(" "));
    }
    if let Some(n) = declaration {
        h += &format!("<pre><code class=\"language-jass\">{}</code></pre>\n", text(n));
    }
    h += body;
    h += "</article>";
    h
}

#[cfg(test)]
#[path = "seo.test.rs"]
mod tests;
