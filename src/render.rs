use crate::token::token_gen;
use maud::{DOCTYPE, Markup, PreEscaped, html};
use std::fs;

pub fn render() -> Markup {
    let nonce = token_gen(16);
    // The files' names change once a start (a deploy restarts): kept by
    // browsers till then.
    static CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| token_gen(10));

    /*
        title: 'WarRaft',
        description: 'WebSite for WarRaft community!',
        image: 'https://warraft.org/public/images/opengraph/repository-open-graph-template.png'
     */
    html! {
        (DOCTYPE)
        html lang="ru" {
            head {
                meta charset="UTF-8";
                meta name="viewport" content="width=device-width, initial-scale=1";

                link rel="manifest" href="/cache-2/site.webmanifest";
                meta name="msapplication-config" content="/cache-1/browserconfig.xml";

                link rel="apple-touch-icon" sizes="180x180" href="/cache-2/images/icons/app/apple-touch-icon.png";
                link rel="icon" type="image/png" sizes="32x32" href="/cache-2/images/icons/app/favicon-32x32.png";
                link rel="icon" type="image/png" sizes="16x16" href="/cache-2/images/icons/app/favicon-16x16.png";
                link rel="mask-icon" href="/cache-2/images/icons/app/safari-pinned-tab.svg" color="#5bbad5";

                meta name="msapplication-TileColor" content="#da532c";
                meta name="theme-color" content="#ffffff";

                meta http-equiv="Content-Security-Policy" content=(format!("default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'unsafe-inline';"));

                (script_inline("sw.mjs", &nonce))
                (script_inline("theme.mjs", &nonce))

                link rel="stylesheet" href=(format!("/cache-{cache}/css/main.css"));
                script type="module" defer src=(format!("/cache-{cache}/js/main.mjs")) {}
            }
            body {
                header class="main-header block" {
                    day-night {}
                }
                main class="main-content" {
                    (theme_form())
                }
            }
        }
    }
}

/// The theme's settings: light, dark or the system's; each theme's
/// background (the page's other colours are made of it, main.css); back
/// to the defaults. main.mjs makes it work.
fn theme_form() -> Markup {
    html! {
        form class="theme-form block" {
            fieldset {
                legend { "Тема" }
                label { input type="radio" name="theme-mode" value="light" autocomplete="off"; " Светлая" }
                label { input type="radio" name="theme-mode" value="dark" autocomplete="off"; " Тёмная" }
                label { input type="radio" name="theme-mode" value="auto" autocomplete="off"; " Как в системе" }
            }
            fieldset {
                legend { "Фон" }
                label { input type="color" name="base-light"; " Светлой темы" }
                label { input type="color" name="base-dark"; " Тёмной темы" }
            }
            button type="reset" { "Цвета по умолчанию" }
        }
    }
}

fn script_inline(rel_path: &str, nonce: &str) -> Markup {
    let path = crate::public::dir().join("js").join("inline").join(rel_path);

    let content = fs::read_to_string(&path)
        .unwrap_or_else(|_| format!("console.error('Failed to read {}');", path.display()));

    html! {
        script type="text/javascript" nonce=(nonce) {
            (PreEscaped(content))
        }
    }
}
