//! What a link shows where it's posted (Discord first, other sites,
//! search engines): the page's title, a line about it and a picture, as
//! Open Graph and Twitter's tags in index.html's head. They don't run the
//! page's JavaScript, so the server writes them, by the path: a post (its
//! title, who, its tags, a map's version, its text's start, its preview),
//! a section, a tag's page, a user's. The page itself then shows the same
//! (the SPA sets its title).

use crate::http::Req;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};

/// The site's name, the colours (a browser's bar: the site's dark; the
/// line beside Discord's embed: the sail's gold) and the picture of a
/// page without one of its own.
const SITE: &str = "WarRaft";
const BAR: &str = "#1b2430";
const GOLD: &str = "#e8b33c";
const ICON: &str = "/icon-512.png";
/// Discord cuts a description at about 350 characters; a few lines read.
const DESCRIPTION_MAX: usize = 300;

/// What a page says about itself.
#[derive(Default, Debug, PartialEq)]
pub struct Embed {
    pub title: String,
    pub description: String,
    /// The picture's path on the site (or a full URL), and whether it's
    /// the page's own (shown large) or the site's icon (small, beside).
    pub image: Option<String>,
    pub large: bool,
    /// `article` (a post) or `website`.
    pub kind: &'static str,
    /// The page as HTML before the SPA starts (a post's: seo.rs), read
    /// without its JavaScript; none: the page empty till then.
    pub body: String,
}

/// The text in the page's language (ru, en, zh, uk: the site's).
fn tr(lang: &str, ru: &'static str) -> &'static str {
    let [en, zh, uk] = match ru {
        "Игры, карты, модели и текстуры Warcraft III." => ["Warcraft III games, maps, models and textures.", "魔兽争霸 III 的游戏、地图、模型和贴图。", "Ігри, карти, моделі й текстури Warcraft III."],
        "Карты" => ["Maps", "地图", "Карти"],
        "Игры" => ["Games", "游戏", "Ігри"],
        "Во что поиграть: карты Warcraft III и игры, что хостятся сейчас." => ["What to play: Warcraft III maps and the games hosted now.", "玩什么：魔兽争霸 III 地图和正在开的游戏。", "У що пограти: карти Warcraft III та ігри, що хостяться зараз."],
        "Модели" => ["Models", "模型", "Моделі"],
        "Текстуры" => ["Textures", "贴图", "Текстури"],
        "Теги" => ["Tags", "标签", "Теги"],
        "Авторы" => ["Authors", "作者", "Автори"],
        "Пользователи" => ["Users", "用户", "Користувачі"],
        "Уведомления" => ["Notifications", "通知", "Сповіщення"],
        "Правки" => ["Edits", "修改", "Правки"],
        "Найдено в картах" => ["Found in maps", "地图中发现的", "Знайдено в картах"],
        "Объявления" => ["Declarations", "声明", "Оголошення"],
        "Нативы, функции, типы и глобальные переменные JASS для Warcraft III." => ["JASS natives, functions, types and globals for Warcraft III.", "Warcraft III 的 JASS 原生函数、函数、类型和全局变量。", "Нативи, функції, типи й глобальні змінні JASS для Warcraft III."],
        "Новый пост" => ["New post", "新帖子", "Новий пост"],
        "Настройки" => ["Settings", "设置", "Налаштування"],
        "Жалобы" => ["Complaints", "投诉", "Скарги"],
        "Написать нам" => ["Contact us", "联系我们", "Написати нам"],
        "Претензия, вопрос или сообщение об ошибке: без регистрации." => ["A claim, a question or a bug: no account needed.", "投诉、问题或错误报告：无需注册。", "Претензія, запитання чи повідомлення про помилку: без реєстрації."],
        "Карты Warcraft III: скачать, обсудить, выложить свою." => ["Warcraft III maps: download, discuss, publish your own.", "魔兽争霸 III 地图：下载、讨论、发布你自己的。", "Карти Warcraft III: завантажити, обговорити, викласти свою."],
        "Модели Warcraft III." => ["Warcraft III models.", "魔兽争霸 III 模型。", "Моделі Warcraft III."],
        "Текстуры Warcraft III." => ["Warcraft III textures.", "魔兽争霸 III 贴图。", "Текстури Warcraft III."],
        "Посты с тегами {tags}." => ["Posts tagged {tags}.", "带有标签 {tags} 的帖子。", "Пости з тегами {tags}."],
        "Посты и файлы {name} на WarRaft." => ["{name}'s posts and files on WarRaft.", "{name} 在 WarRaft 上的帖子和文件。", "Пости й файли {name} на WarRaft."],
        "Версия {v}" => ["Version {v}", "版本 {v}", "Версія {v}"],
        "МБ" => ["MB", "MB", "МБ"],
        "КБ" => ["KB", "KB", "КБ"],
        _ => return ru,
    };
    match lang {
        "en" => en,
        "zh" => zh,
        "uk" => uk,
        _ => ru,
    }
}

/// The language a link is shown in: the asker's (Accept-Language), else
/// Russian (the site's own, index.html's).
fn lang(req: &Req) -> &'static str {
    let l = req.header("accept-language").unwrap_or("");
    match l.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("en") => "en",
        Some("zh") => "zh",
        Some("uk") => "uk",
        _ => "ru",
    }
}

/// The site's page: for "/" and whatever has nothing of its own.
fn site(lang: &str) -> Embed {
    Embed { title: SITE.into(), description: tr(lang, "Игры, карты, модели и текстуры Warcraft III.").into(), kind: "website", ..Default::default() }
}

/// What `path` shows (the database asked for posts, tags, users).
/// The site's pages (public/js/main.mjs's `routes`; those with a part,
/// its `prefixed`, are [`of`]'s: a test keeps both the same).
pub const PAGES: [&str; 21] = ["/", "/games", "/maps", "/models", "/textures", "/tags", "/authors", "/users", "/declarations", "/new", "/settings", "/contact", "/complaints", "/admin", "/files", "/notifications", "/proposals", "/found", "/previews", "/link", "/oauth/authorize"];

/// What `path` shows, and whether it's a page at all (else the SPA says
/// "not found", and the answer is 404: no address of nothing kept by
/// search engines as a page). A post or a user's page not there: none.
pub async fn of(path: &str, req: &Req) -> (Embed, bool) {
    let lang = lang(req);
    let path = path.trim_end_matches('/');
    let path = if path.is_empty() { "/" } else { path };
    let page = |title: &str, description: &str| Embed { title: format!("{title} · {SITE}"), description: description.into(), kind: "website", ..Default::default() };
    let found = match path {
        "/games" => Some(page(tr(lang, "Игры"), tr(lang, "Во что поиграть: карты Warcraft III и игры, что хостятся сейчас."))),
        "/maps" => Some(page(tr(lang, "Карты"), tr(lang, "Карты Warcraft III: скачать, обсудить, выложить свою."))),
        "/models" => Some(page(tr(lang, "Модели"), tr(lang, "Модели Warcraft III."))),
        "/textures" => Some(page(tr(lang, "Текстуры"), tr(lang, "Текстуры Warcraft III."))),
        "/tags" => Some(page(tr(lang, "Теги"), "")),
        "/authors" => Some(page(tr(lang, "Авторы"), "")),
        "/users" => Some(page(tr(lang, "Пользователи"), "")),
        "/declarations" => Some(page(tr(lang, "Объявления"), tr(lang, "Нативы, функции, типы и глобальные переменные JASS для Warcraft III."))),
        "/new" => Some(page(tr(lang, "Новый пост"), "")),
        "/settings" => Some(page(tr(lang, "Настройки"), "")),
        "/complaints" => Some(page(tr(lang, "Жалобы"), "")),
        "/contact" => Some(page(tr(lang, "Написать нам"), tr(lang, "Претензия, вопрос или сообщение об ошибке: без регистрации."))),
        "/notifications" => Some(page(tr(lang, "Уведомления"), "")),
        "/proposals" => Some(page(tr(lang, "Правки"), "")),
        "/found" => Some(page(tr(lang, "Найдено в картах"), "")),
        "/previews" => Some(page(tr(lang, "Превью моделей"), "")),
        _ => {
            if PAGES.contains(&path) {
                Some(site(lang))
            } else if let Some(id) = path.strip_prefix("/post/") {
                // Its history's page: the post's card (a deleted one's: none).
                post(id.strip_suffix("/history").unwrap_or(id), lang).await
            } else if let Some(tags) = path.strip_prefix("/t/") {
                let names: Vec<String> = tags.split('+').filter(|t| !t.is_empty()).map(|t| format!("#{}", decode(t))).collect();
                (!names.is_empty()).then(|| page(&names.join(" "), &tr(lang, "Посты с тегами {tags}.").replace("{tags}", &names.join(" "))))
            } else if let Some(name) = path.strip_prefix("/u/") {
                user(&decode(name), lang).await
            } else if let Some(name) = path.strip_prefix("/authors/") {
                let name = decode(name);
                Some(page(&name, &tr(lang, "Посты и файлы {name} на WarRaft.").replace("{name}", &name)))
            } else if let Some(key) = path.strip_prefix("/texture/") {
                crate::texture::shown(key).await.map(|(name, image)| Embed { image, ..page(&name, tr(lang, "Текстуры Warcraft III.")) })
            } else if let Some(key) = path.strip_prefix("/model/") {
                crate::map_files::shown_model(key).await.map(|(name, image)| Embed { image, ..page(&name, tr(lang, "Модели Warcraft III.")) })
            } else {
                None
            }
        }
    };
    let page = found.is_some();
    (found.filter(|e| !e.title.is_empty()).unwrap_or_else(|| site(lang)), page)
}

fn decode(s: &str) -> String {
    form_urlencoded::parse(format!("v={s}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// A post: its title (an answer has none: who wrote it), a line of who
/// made it, its tags and a map's version and size, then its text's start;
/// its preview, else its minimap, else its first picture.
async fn post(id: &str, lang: &str) -> Option<Embed> {
    let db = crate::db()?;
    let p = crate::moved::post(ObjectId::parse_str(id).ok()?).await.ok()??;
    let author = p.get_str("author").unwrap_or("");
    let poster = match db.collection::<Document>("user").find_one(doc! { "_id": author }).await {
        Ok(Some(u)) => u.get_str("global_name").or_else(|_| u.get_str("username")).unwrap_or("").to_string(),
        _ => String::new(),
    };
    let tag_ids: Vec<String> = p.get_array("tags").into_iter().flatten().filter_map(Bson::as_str).map(String::from).collect();
    let names = crate::tags::names(&tag_ids, lang).await;
    let tags: Vec<String> = tag_ids.iter().map(|t| format!("#{}", names.get(t).map(String::as_str).unwrap_or(t))).collect();

    // A map's newest version and its size.
    let mut version = None;
    if tag_ids.iter().any(|t| t == "map")
        && let Some(latest) = crate::files::latest(author, &id.to_lowercase()).await
    {
        let size = latest["size"].as_i64().unwrap_or(0);
        let v = latest["version"].as_str().map(|v| tr(lang, "Версия {v}").replace("{v}", v));
        version = Some([v, Some(size_text(size, lang))].into_iter().flatten().collect::<Vec<_>>().join(", "));
    }

    // Who made it (`<author>`, as written), else who posted it.
    let credit = p.get_array("credits").map(|a| a.iter().filter_map(Bson::as_str).collect::<Vec<_>>().join(", ")).ok().filter(|c| !c.is_empty()).unwrap_or_else(|| poster.clone());
    let shown_credit = credit.clone();
    let head = [Some(credit).filter(|c| !c.is_empty()), (!tags.is_empty()).then(|| tags.join(" ")), version].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let words = plain(&crate::meta::parse(p.get_str("text").unwrap_or("")).map(|m| m.body).unwrap_or_default());
    let description = cut(&[head, words].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"), DESCRIPTION_MAX);

    // The picture: the post's own, by these in turn.
    let mut ids: Vec<String> = ["preview", "minimap"].iter().filter_map(|k| p.get_str(k).ok().map(String::from)).collect();
    ids.extend(p.get_array("files").into_iter().flatten().filter_map(Bson::as_str).map(String::from));
    let files = crate::files::by_ids(&ids).await;
    let sha = ids.iter().find_map(|id| {
        let f = files.iter().find(|f| f.get_str("_id") == Ok(id.as_str()))?;
        if !f.get_bool("image").unwrap_or(false) || f.get_bool("gone").unwrap_or(false) {
            return None;
        }
        f.get_str("sha256").ok().map(String::from)
    });
    // Made of its bytes for links (Telegram shows no WebP; derived.rs).
    let image = match sha {
        Some(sha) => crate::files::short_of(&sha).await.map(|short| crate::derived::LINK.url(&short)),
        None => None,
    };

    let title = p.get_str("title").ok().filter(|t| !t.is_empty()).map(String::from).unwrap_or(poster);
    // The page itself: its text as HTML (a declaration's post: the declaration with it).
    let native = match p.get_object_id("_id") {
        Ok(id) if p.get_str("kind") == Ok("declaration") => crate::declarations::of_post(id).await.map(|(_, d)| d),
        _ => None,
    };
    let tag_pairs: Vec<(String, String)> = tag_ids.iter().map(|t| (t.clone(), names.get(t).cloned().unwrap_or_else(|| t.clone()))).collect();
    // Its wiki links' posts (the author's first), then the text as the page draws it.
    let text = p.get_str("text").unwrap_or("");
    let titles = md::wikis(text);
    let found = if titles.is_empty() { Default::default() } else { crate::series::by_titles(&titles, author).await.unwrap_or_default() };
    // Its links with no text to other posts: named by them.
    let empty = md::empty_links(text);
    let links = if empty.is_empty() { Default::default() } else { crate::posts::link_names(&empty).await };
    let opts = md::html::Opts { lang, post: id, wiki: found.into_iter().map(|(t, i)| (t, i.to_hex())).collect(), links };
    let body = crate::seo::post_html(&title, &shown_credit, &tag_pairs, native.as_deref(), &md::html::html(text, &opts));
    Some(Embed { title, description, large: image.is_some(), image, kind: "article", body })
}

/// A user's page: their name and avatar.
async fn user(name: &str, lang: &str) -> Option<Embed> {
    let db = crate::db()?;
    let u = db.collection::<Document>("user").find_one(doc! { "$or": [{ "username": name }, { "_id": name }] }).await.ok()??;
    let id = u.get_str("_id").ok()?;
    let j = crate::auth::user_json(id, &u);
    let shown = j["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(name).to_string();
    // Discord's avatar larger than the page's.
    let avatar = j["avatar"].as_str().map(|a| a.replace("?size=64", "?size=256"));
    Some(Embed {
        title: format!("{shown} · {SITE}"),
        description: tr(lang, "Посты и файлы {name} на WarRaft.").replace("{name}", &shown),
        image: avatar,
        large: false,
        kind: "profile",
        body: String::new(),
    })
}

fn size_text(bytes: i64, lang: &str) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MB { format!("{:.1} {}", b / MB, tr(lang, "МБ")) } else { format!("{} {}", (b / 1024.0).ceil() as i64, tr(lang, "КБ")) }
}

/// A text as plain words (md-rs's `plain`: the marks, the elements and
/// code blocks gone): lines kept, each's spaces one, empty ones left out.
pub fn plain(md: &str) -> String {
    md::plain(md).lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// At most `max` characters, cut at a word with "…".
pub fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max).collect();
    let at = head.rfind(char::is_whitespace).filter(|&i| i > max / 2).unwrap_or(head.len());
    format!("{}…", head[..at].trim_end())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Discord's crawler: its embed's line the sail's gold (theme-color, which
/// is a phone browser's bar for everyone else).
pub fn discord(req: &Req) -> bool {
    req.header("user-agent").is_some_and(|a| a.contains("Discordbot"))
}

/// The head's tags: the page's title and description, and what links
/// show (`origin`: https://warraft.org; `url`: the page's address).
pub fn head(e: &Embed, origin: &str, url: &str, discord: bool) -> String {
    let abs = |p: &str| if p.starts_with("http") { p.to_string() } else { format!("{origin}{p}") };
    let (image, large) = match &e.image {
        Some(i) => (abs(i), e.large),
        None => (abs(ICON), false),
    };
    let (t, d) = (escape(&e.title), escape(&e.description));
    let mut h = format!("<title>{t}</title>\n    <meta name=\"description\" content=\"{d}\">\n");
    for (p, v) in [("og:site_name", SITE.to_string()), ("og:type", e.kind.into()), ("og:title", e.title.clone()), ("og:description", e.description.clone()), ("og:url", url.into()), ("og:image", image)] {
        h += &format!("    <meta property=\"{p}\" content=\"{}\">\n", escape(&v));
    }
    h += &format!("    <meta name=\"twitter:card\" content=\"{}\">\n", if large { "summary_large_image" } else { "summary" });
    h += &format!("    <meta name=\"theme-color\" content=\"{}\">", if discord { GOLD } else { BAR });
    h
}

/// index.html with the page's body (`<main id="page">`'s, which the SPA
/// replaces as it starts).
pub fn with_body(index: &str, body: &str) -> String {
    if body.is_empty() {
        return index.to_string();
    }
    index.replacen("<main id=\"page\"></main>", &format!("<main id=\"page\">{body}</main>"), 1)
}

/// index.html with the page's head: what's between `<!-- meta -->` and
/// `<!-- /meta -->` replaced.
pub fn into_index(index: &str, head: &str) -> String {
    match (index.find("<!-- meta -->"), index.find("<!-- /meta -->")) {
        (Some(a), Some(b)) if a < b => format!("{}{head}{}", &index[..a], &index[b + "<!-- /meta -->".len()..]),
        _ => index.to_string(),
    }
}

#[cfg(test)]
#[path = "embed.test.rs"]
mod tests;
