//! A post's own elements in its text: `<title>`, `<tags>`, `<reply>`,
//! `<files>`, `<preview>`, `<minimap>`, `<author>`, `<lang>` (the
//! language it's written in), `<translation>` (an answer translating the
//! post it answers: `ru → en`; translations.rs), `<declaration>` (the
//! JASS declaration it describes; declarations.rs), `<map></map>` (the post is a
//! map's: what the map is, its file says; maps.rs), `<edit>` (a post's new text
//! proposed: `<id> <rev>`; edits.rs), `<sidebar>` (a book's tree: a
//! list of links and groups; series.rs) (HTML-like, as GitHub's
//! markdown takes HTML: a post is one text, a file's too, a map's
//! README.md); and in an answer, proposals to the post it answers:
//! `<tags add>`, `<tags rm>`, `<author add>`, `<author rm>` (closed by
//! `</tags>`, `</author>`; proposals.rs).
//! Read by md-rs (the site's Markdown, `META`): at a line's start of the
//! document's own level (not in code, quotes, tables, formulas); `<name>`
//! to `</name>`, across lines; what's after it on its line is text.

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
    /// `<declaration>`: the JASS declaration it describes, whole.
    pub declaration: Option<String>,
    /// `<edit>`: its text is proposed as a post's (`<id> <rev>`).
    pub edit: Option<String>,
    /// `<sidebar>`: a book's tree, its list as written (series.rs).
    pub sidebar: Option<String>,
    /// `<map></map>`: the post is a map's (its file's, one).
    pub map: bool,
    /// `<model></model>`, `<texture></texture>`: the post is a model's, a
    /// texture's (its files'; assets.rs): only those in Models, Textures.
    pub model: bool,
    pub texture: bool,
    /// What's in that element: what the files' names don't tell of the
    /// things in them (sections, elements.rs `settings`), as written.
    pub said: Option<String>,
    /// `<gamepath>`s: the game's paths its asset replaces, one an element
    /// (a path may have spaces), as written (assets.rs).
    pub gamepaths: Vec<String>,
    /// `<replaces>`: the textures (their posts' ids) a texture can stand
    /// for, wherever a model uses them (assets.rs): the game's or
    /// another's.
    pub replaces: Vec<String>,
    /// `<elements>`: the posts (ids, addresses) whose models are shown with
    /// its own (elements.rs `Other`).
    pub elements: Vec<String>,
    /// `<carrier>`: an attachment's: the model it's shown on, a link with
    /// the point and the animation (carrier.rs).
    pub carrier: Option<String>,
    /// The text without them (whether there's any is what counts).
    pub body: String,
}

/// The elements: each as it opens (`<tags add>`) and the name it closes with (`</tags>`).
const NAMES: [(&str, &str); 23] = [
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
    ("declaration", "declaration"),
    ("map", "map"),
    ("edit", "edit"),
    ("sidebar", "sidebar"),
    ("gamepath", "gamepath"),
    ("replaces", "replaces"),
    ("elements", "elements"),
    ("carrier", "carrier"),
    ("model", "model"),
    ("texture", "texture"),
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

/// The line's end after `at` (its `\n`, or the text's end).
fn line_end(src: &str, at: usize) -> usize {
    src[at..].find('\n').map_or(src.len(), |i| at + i)
}

/// The elements of `src`, in order (md-rs's: at a line's start of the
/// document's own level, not in code, quotes or tables).
pub fn spans(src: &str) -> Vec<Span> {
    let doc = md::Doc::new(src);
    doc.root
        .parts
        .iter()
        .filter_map(|p| match p {
            md::Part::Node(n) => match &n.kind {
                md::Kind::Meta { name } => {
                    let name = NAMES.iter().find(|(n, _)| n == name)?.0;
                    let open = match n.parts.first() {
                        Some(md::Part::Mark(_, e)) => *e,
                        _ => n.from,
                    };
                    let close = match n.parts.last() {
                        Some(md::Part::Mark(c, _)) => *c,
                        _ => n.to,
                    };
                    let after = doc.byte(n.to);
                    Some(Span { name, start: doc.byte(n.from), open: doc.byte(open), close: doc.byte(close), after, line_end: line_end(src, after) })
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `src` read; an error for an element given twice that's one
/// (a title, a preview, a minimap, an author proposed).
pub fn parse(src: &str) -> Result<Meta, String> {
    let mut m = Meta::default();
    let mut at = 0;
    for e in spans(src) {
        // The text without them.
        m.body.push_str(&src[at..e.start]);
        at = e.after;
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
        // A tag's `#` is its mark, not its name (`<tags>#map</tags>`).
        let tags = |v: &mut Vec<String>| v.extend(value.split_whitespace().map(|w| w.trim_start_matches('#')).filter(|w| !w.is_empty()).map(String::from));
        match name {
            "title" => one(&mut m.title)?,
            "preview" => one(&mut m.preview)?,
            "minimap" => one(&mut m.minimap)?,
            "tags" => tags(&mut m.tags),
            "tags add" => tags(&mut m.tags_add),
            "tags rm" => tags(&mut m.tags_rm),
            "reply" => list(&mut m.reply),
            "author" => {
                let name = value.split_whitespace().collect::<Vec<_>>().join(" ");
                if !name.is_empty() && !m.authors.iter().any(|a| a.to_lowercase() == name.to_lowercase()) {
                    m.authors.push(name);
                }
            }
            "author add" => one(&mut m.author_add)?,
            "author rm" => one(&mut m.author_rm)?,
            "carrier" => one(&mut m.carrier)?,
            "lang" => one(&mut m.lang)?,
            "translation" => one(&mut m.translation)?,
            "declaration" => one(&mut m.declaration)?,
            "edit" => one(&mut m.edit)?,
            "sidebar" if m.sidebar.is_some() => return Err("one <sidebar>".into()),
            "sidebar" => m.sidebar = Some(src[e.open..e.close].to_string()),
            // Nothing in it: what the map is its file says (kept apart, maps.rs).
            "map" if !value.is_empty() => return Err("<map></map>: nothing in it (what the map is, its file says)".into()),
            "map" if m.map => return Err("one <map>".into()),
            "map" => m.map = true,
            "model" if m.model => return Err("one <model>".into()),
            "texture" if m.texture => return Err("one <texture>".into()),
            "model" | "texture" => {
                *(if name == "model" { &mut m.model } else { &mut m.texture }) = true;
                if !value.is_empty() {
                    m.said = Some(value.to_string());
                }
            }
            "gamepath" if !value.is_empty() && !m.gamepaths.iter().any(|p| p == value) => m.gamepaths.push(value.to_string()),
            "gamepath" => {}
            "replaces" => list(&mut m.replaces),
            "elements" => list(&mut m.elements),
            _ => list(&mut m.files),
        }
    }
    m.body.push_str(&src[at..]);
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

/// `src` without its `<files>` (a post's files are kept beside its text,
/// posts.rs; those who write it in are understood).
pub fn files_out(src: &str) -> String {
    let mut out = src.to_string();
    for e in spans(src).iter().rev().filter(|e| e.name == "files") {
        out = without(&out, e);
    }
    out.trim().to_string()
}

/// `src` with `said` in its `<model>` or `<texture>` (none of them: None).
pub fn said_in(src: &str, said: &str) -> Option<String> {
    let e = spans(src).into_iter().find(|e| e.name == "model" || e.name == "texture")?;
    Some(format!("{}\n{}\n{}", &src[..e.open], said.trim(), &src[e.close..]))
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

/// `src` with `<name>value</name>` added after its title's line (a map's
/// `<preview>`, `<minimap>`).
pub fn element_added(src: &str, name: &str, value: &str) -> String {
    let at = insert_at(src);
    let gap = if at == src.len() && !src.is_empty() && !src.ends_with('\n') { "\n" } else { "" };
    format!("{}{gap}<{name}>{value}</{name}>\n{}", &src[..at], &src[at..])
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

/// Who a text mentions (md-rs's `@name`, `<@id>`; not in code): names
/// and ids, each once.
pub fn mentions(src: &str) -> (Vec<String>, Vec<String>) {
    let (mut names, mut ids) = (Vec::new(), Vec::new());
    md::Doc::new(src).root.each(&mut |n, _| {
        if let md::Kind::Mention { name, id } = &n.kind {
            let (list, v): (&mut Vec<String>, _) = match (name, id) {
                (Some(v), _) => (&mut names, v),
                (_, Some(v)) => (&mut ids, v),
                _ => return,
            };
            if !list.contains(v) {
                list.push(v.clone());
            }
        }
    });
    (names, ids)
}

#[cfg(test)]
#[path = "meta.test.rs"]
mod tests;
