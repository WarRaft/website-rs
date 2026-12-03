//! A post's own elements in its text: `<title>`, `<tags>`, `<reply>`,
//! `<files>`, `<preview>`, `<minimap>`, `<author>` (HTML-like, as GitHub's markdown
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
    /// `<author>`s: each whole (authors.rs reads them).
    pub authors: Vec<String>,
    /// The text without them (whether there's any is what counts).
    pub body: String,
}

const NAMES: [&str; 7] = ["title", "tags", "reply", "files", "preview", "minimap", "author"];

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
                "author" => {
                    if !value.is_empty() {
                        m.authors.push(value.to_string())
                    }
                }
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

/// Who a text mentions, as the page's parser reads it (md.mjs): `@name`
/// (2 to 32 of letters, digits, `_` `.`; not after a letter or digit)
/// and `<@id>` (Discord's), not in code (``` blocks, `inline`).
/// Names and ids, each once.
pub fn mentions(src: &str) -> (Vec<String>, Vec<String>) {
    let word = |c: char| c.is_alphanumeric();
    let name_char = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let (mut names, mut ids) = (Vec::new(), Vec::new());
    let chars: Vec<char> = src.chars().collect();
    let run = |at: usize| chars[at..].iter().take_while(|c| **c == '`').count();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            // Code: to its closing run of as many backticks.
            let n = run(i);
            let mut j = i + n;
            let close = loop {
                if j >= chars.len() {
                    break None;
                }
                if chars[j] == '`' {
                    let m = run(j);
                    if m == n {
                        break Some(j + m);
                    }
                    j += m;
                } else {
                    j += 1;
                }
            };
            i = close.unwrap_or(i + n);
            continue;
        }
        if c == '@' && !(i > 0 && word(chars[i - 1])) {
            let n = chars[i + 1..].iter().take_while(|c| name_char(**c)).count();
            if n >= 2 {
                let name: String = chars[i + 1..i + 1 + n.min(32)].iter().collect();
                if !names.contains(&name) {
                    names.push(name);
                }
                i += 1 + n;
                continue;
            }
        }
        if c == '<' && chars.get(i + 1) == Some(&'@') {
            let n = chars[i + 2..].iter().take_while(|c| c.is_ascii_digit()).count();
            if (5..=20).contains(&n) && chars.get(i + 2 + n) == Some(&'>') {
                let id: String = chars[i + 2..i + 2 + n].iter().collect();
                if !ids.contains(&id) {
                    ids.push(id);
                }
                i += 3 + n;
                continue;
            }
        }
        i += 1;
    }
    (names, ids)
}

#[cfg(test)]
#[path = "meta.test.rs"]
mod tests;
