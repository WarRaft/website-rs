//! A post's own elements in its text: `<title>`, `<tags>`, `<reply>`,
//! `<files>`, `<preview>`, `<minimap>` (HTML-like, as GitHub's markdown
//! takes HTML: a post is one text, a file's too, a map's README.md).
//! Read by the rules of the page's parser (public/js/md.mjs `META`): at a
//! line's start, outside code blocks and a `>>> ` quote; `<name>` to
//! `</name>`, across lines; what's after it on its line is text.

/// A post's elements read.
#[derive(Debug, Default, PartialEq)]
pub struct Meta {
    pub title: Option<String>,
    /// Lists: split at whitespace, those given more than once together.
    pub tags: Vec<String>,
    pub reply: Vec<String>,
    pub files: Vec<String>,
    pub preview: Option<String>,
    pub minimap: Option<String>,
    /// The text without them (whether there's any is what counts).
    pub body: String,
}

const NAMES: [&str; 6] = ["title", "tags", "reply", "files", "preview", "minimap"];

/// The element at `at` (a line's start): its name, its content's range,
/// its end.
fn element(src: &str, at: usize) -> Option<(&'static str, usize, usize, usize)> {
    let rest = &src[at..];
    let name = NAMES.iter().find(|n| rest.starts_with('<') && rest[1..].starts_with(**n) && rest[1 + n.len()..].starts_with('>'))?;
    let open = at + name.len() + 2;
    let close = open + src[open..].find(&format!("</{name}>"))?;
    Some((name, open, close, close + name.len() + 3))
}

/// The line's end after `at` (its `\n`, or the text's end).
fn line_end(src: &str, at: usize) -> usize {
    src[at..].find('\n').map_or(src.len(), |i| at + i)
}

/// `src` read; an error for an element given twice that's one
/// (a title, a preview, a minimap).
pub fn parse(src: &str) -> Result<Meta, String> {
    let mut m = Meta::default();
    let mut at = 0;
    while at < src.len() {
        let end = line_end(src, at);
        let line = &src[at..end];
        // A code block: to its closing ```, then its line's rest.
        if line.starts_with("```")
            && let Some(c) = src[at + 3..].find("```")
        {
            let e = line_end(src, at + 3 + c + 3);
            m.body.push_str(&src[at..(e + 1).min(src.len())]);
            at = e + 1;
            continue;
        }
        // The rest quoted: nothing in it is the post's.
        if line.starts_with(">>> ") {
            m.body.push_str(&src[at..]);
            break;
        }
        if let Some((name, open, close, after)) = element(src, at) {
            let value = src[open..close].trim();
            let one = |slot: &mut Option<String>| match slot {
                Some(_) => Err(format!("one <{name}>")),
                None => {
                    *slot = Some(value.to_string());
                    Ok(())
                }
            };
            let list = |v: &mut Vec<String>| v.extend(value.split_whitespace().map(String::from));
            match name {
                "title" => one(&mut m.title)?,
                "preview" => one(&mut m.preview)?,
                "minimap" => one(&mut m.minimap)?,
                "tags" => list(&mut m.tags),
                "reply" => list(&mut m.reply),
                _ => list(&mut m.files),
            }
            let e = line_end(src, after);
            m.body.push_str(&src[after..(e + 1).min(src.len())]);
            at = e + 1;
            continue;
        }
        m.body.push_str(&src[at..(end + 1).min(src.len())]);
        at = end + 1;
    }
    Ok(m)
}

#[cfg(test)]
#[path = "meta.test.rs"]
mod tests;
