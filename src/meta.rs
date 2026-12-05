//! A post's own elements in its text: `<title>`, `<tags>`, `<reply>`,
//! `<files>`, `<preview>`, `<minimap>`, `<author>`, `<lang>` (the
//! language it's written in), `<translation>` (an answer translating the
//! post it answers: `ru → en`; translations.rs), `<native>` (the
//! declaration it describes; natives.rs), `<map></map>` (the post is a
//! map's: what the map is, its file says; maps.rs), `<edit>` (a post's new text
//! proposed: `<id> <rev>`; edits.rs) (HTML-like, as GitHub's
//! markdown takes HTML: a post is one text, a file's too, a map's
//! README.md); and in an answer, proposals to the post it answers:
//! `<tags add>`, `<tags rm>`, `<author add>`, `<author rm>` (closed by
//! `</tags>`, `</author>`; proposals.rs).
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
    /// `<author>`s: who made it, one name each, as written (spaces one;
    /// a name given twice, any case, once).
    pub authors: Vec<String>,
    /// Proposed to the answered post: tags added, taken away.
    pub tags_add: Vec<String>,
    pub tags_rm: Vec<String>,
    /// Proposed to the answered post: its author (one), its author taken away.
    pub author_add: Option<String>,
    pub author_rm: Option<String>,
    /// `<lang>`: the language it's written in (`ru`, `en`, `pt-BR` ...).
    pub lang: Option<String>,
    /// `<translation>`: an answer translating the post it answers, from
    /// a language to another (`ru → en`, `ru -> en`), as written.
    pub translation: Option<String>,
    /// `<native>`: the JASS declaration it describes, whole.
    pub native: Option<String>,
    /// `<edit>`: its text is proposed as a post's (`<id> <rev>`).
    pub edit: Option<String>,
    /// `<map></map>`: the post is a map's (its file's, one).
    pub map: bool,
    /// The text without them (whether there's any is what counts).
    pub body: String,
}

/// The elements: each as it opens (`<tags add>`) and the name it closes with (`</tags>`).
const NAMES: [(&str, &str); 16] = [
    ("title", "title"),
    ("tags", "tags"),
    ("tags add", "tags"),
    ("tags rm", "tags"),
    ("reply", "reply"),
    ("files", "files"),
    ("preview", "preview"),
    ("minimap", "minimap"),
    ("author", "author"),
    ("author add", "author"),
    ("author rm", "author"),
    ("lang", "lang"),
    ("translation", "translation"),
    ("native", "native"),
    ("map", "map"),
    ("edit", "edit"),
];

/// An element in a text: its name, where it starts, its content's
/// range, where it ends, where its line ends.
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub name: &'static str,
    pub start: usize,
    pub open: usize,
    pub close: usize,
    pub after: usize,
    pub line_end: usize,
}

/// The element at `at` (a line's start).
fn element(src: &str, at: usize) -> Option<Span> {
    let rest = &src[at..];
    let (name, closer) = NAMES.iter().find(|(n, _)| rest.starts_with('<') && rest[1..].starts_with(*n) && rest[1 + n.len()..].starts_with('>'))?;
    let open = at + name.len() + 2;
    let close = open + src[open..].find(&format!("</{closer}>"))?;
    let after = close + closer.len() + 3;
    Some(Span { name, start: at, open, close, after, line_end: line_end(src, after) })
}

/// The line's end after `at` (its `\n`, or the text's end).
fn line_end(src: &str, at: usize) -> usize {
    src[at..].find('\n').map_or(src.len(), |i| at + i)
}

/// A text's pieces in order: its elements, and the text between (what's
/// after an element on its line is text).
enum Piece<'a> {
    Text(&'a str),
    Element(Span),
}

fn walk<'a>(src: &'a str, mut f: impl FnMut(Piece<'a>) -> Result<(), String>) -> Result<(), String> {
    let mut at = 0;
    let upto = |e: usize| (e + 1).min(src.len());
    while at < src.len() {
        let end = line_end(src, at);
        let line = &src[at..end];
        // A code block: to its closing ```, then its line's rest.
        if line.starts_with("```")
            && let Some(c) = src[at + 3..].find("```")
        {
            let e = line_end(src, at + 3 + c + 3);
            f(Piece::Text(&src[at..upto(e)]))?;
            at = e + 1;
            continue;
        }
        // The rest quoted: nothing in it is the post's.
        if line.starts_with(">>> ") {
            return f(Piece::Text(&src[at..]));
        }
        if let Some(e) = element(src, at) {
            f(Piece::Element(e))?;
            f(Piece::Text(&src[e.after..upto(e.line_end)]))?;
            at = e.line_end + 1;
            continue;
        }
        f(Piece::Text(&src[at..upto(end)]))?;
        at = end + 1;
    }
    Ok(())
}

/// The elements of `src`, in order.
pub fn spans(src: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let _ = walk(src, |p| {
        if let Piece::Element(e) = p {
            out.push(e);
        }
        Ok(())
    });
    out
}

/// `src` read; an error for an element given twice that's one
/// (a title, a preview, a minimap, an author proposed).
pub fn parse(src: &str) -> Result<Meta, String> {
    let mut m = Meta::default();
    walk(src, |p| {
        let e = match p {
            Piece::Text(t) => {
                m.body.push_str(t);
                return Ok(());
            }
            Piece::Element(e) => e,
        };
        let name = e.name;
        let value = src[e.open..e.close].trim();
        let one = |slot: &mut Option<String>| match slot {
            Some(_) => Err(format!("one <{name}>")),
            None => {
                *slot = Some(value.split_whitespace().collect::<Vec<_>>().join(" "));
                Ok(())
            }
        };
        let list = |v: &mut Vec<String>| v.extend(value.split_whitespace().map(String::from));
        match name {
            "title" => one(&mut m.title)?,
            "preview" => one(&mut m.preview)?,
            "minimap" => one(&mut m.minimap)?,
            "tags" => list(&mut m.tags),
            "tags add" => list(&mut m.tags_add),
            "tags rm" => list(&mut m.tags_rm),
            "reply" => list(&mut m.reply),
            "author" => {
                let name = value.split_whitespace().collect::<Vec<_>>().join(" ");
                if !name.is_empty() && !m.authors.iter().any(|a| a.to_lowercase() == name.to_lowercase()) {
                    m.authors.push(name);
                }
            }
            "author add" => one(&mut m.author_add)?,
            "author rm" => one(&mut m.author_rm)?,
            "lang" => one(&mut m.lang)?,
            "translation" => one(&mut m.translation)?,
            "native" => one(&mut m.native)?,
            "edit" => one(&mut m.edit)?,
            // Nothing in it: what the map is its file says (kept apart, maps.rs).
            "map" if !value.is_empty() => return Err("<map></map>: nothing in it (what the map is, its file says)".into()),
            "map" if m.map => return Err("one <map>".into()),
            "map" => m.map = true,
            _ => list(&mut m.files),
        }
        Ok(())
    })?;
    Ok(m)
}

/// Where a new element goes: after the title's line, else first.
fn insert_at(src: &str) -> usize {
    spans(src).iter().find(|e| e.name == "title").map_or(0, |e| (e.line_end + 1).min(src.len()))
}

/// `src` with the element `e` taken out (its line too, if nothing else is on it).
pub fn without(src: &str, e: &Span) -> String {
    let rest = &src[e.after..e.line_end];
    let end = if rest.trim().is_empty() { (e.line_end + 1).min(src.len()) } else { e.after };
    format!("{}{}", &src[..e.start], &src[end..])
}

/// `src` with `word` added to its first `<tags>` (one made if none).
pub fn tag_added(src: &str, word: &str) -> String {
    match spans(src).into_iter().find(|e| e.name == "tags") {
        Some(e) => {
            let inner = src[e.open..e.close].trim_end();
            let gap = if inner.trim().is_empty() { "" } else { " " };
            format!("{}{inner}{gap}{word}{}", &src[..e.open], &src[e.close..])
        }
        None => {
            let at = insert_at(src);
            format!("{}<tags>{word}</tags>\n{}", &src[..at], &src[at..])
        }
    }
}

/// `src` with the words of its `<tags>` that `gone` says taken out (an
/// element left empty taken out too).
pub fn tags_removed(src: &str, gone: impl Fn(&str) -> bool) -> String {
    let mut out = src.to_string();
    for e in spans(src).iter().rev().filter(|e| e.name == "tags") {
        let words: Vec<&str> = src[e.open..e.close].split_whitespace().collect();
        let kept: Vec<&str> = words.iter().copied().filter(|w| !gone(w)).collect();
        if kept.len() == words.len() {
            continue;
        }
        out = if kept.is_empty() { without(&out, e) } else { format!("{}{}{}", &out[..e.open], kept.join(" "), &out[e.close..]) };
    }
    out
}

/// `src` with `<map></map>` added (after its title's line).
pub fn map_added(src: &str) -> String {
    let at = insert_at(src);
    let gap = if at == src.len() && !src.is_empty() && !src.ends_with('\n') { "\n" } else { "" };
    format!("{}{gap}<map></map>\n{}", &src[..at], &src[at..])
}

/// `src` with `<author>name</author>` added: after its last `<author>`'s
/// line, else after the title's.
pub fn author_added(src: &str, name: &str) -> String {
    let at = spans(src).iter().rfind(|e| e.name == "author").map_or_else(|| insert_at(src), |e| (e.line_end + 1).min(src.len()));
    let gap = if at == src.len() && !src.is_empty() && !src.ends_with('\n') { "\n" } else { "" };
    format!("{}{gap}<author>{name}</author>\n{}", &src[..at], &src[at..])
}

/// `src` without the `<author>`s whose name `gone` says.
pub fn authors_without(src: &str, gone: impl Fn(&str) -> bool) -> String {
    let mut out = src.to_string();
    for e in spans(src).iter().rev().filter(|e| e.name == "author") {
        if gone(&src[e.open..e.close].split_whitespace().collect::<Vec<_>>().join(" ")) {
            out = without(&out, e);
        }
    }
    out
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
