//! A folder of Markdown (plain, or Writerside's topics) made posts: MCP's
//! `import_docs` (mcp.rs) sends its files; here each file's text is made
//! a post's. Its first `# Heading` its title; links to the folder's other
//! files their posts' addresses (`/post/<id>#anchor`; `[](x.md)` the
//! post's title), its pictures the uploaded ones'. Writerside's made ours:
//! `{style="note"}` under a quote a callout; `$x$` and ```tex formulas;
//! `<code-block>` a code block; `[[[text|x.md]]]` a link; `<include
//! from element-id>` the snippet's text (copied: imported again, again);
//! `%var%` its `<var>`'s value; a label (labels.list) `#ShortName`;
//! `<format>`, `<a>`, `<tooltip>`, `<compare>` as Markdown; `<table
//! style>` ours (a header row's cells `<th>`); `<procedure>`'s `<step>`s
//! numbered; a picture found by its name too (Writerside's images folder); attribute
//! lines, `{id=…}` and `<show-structure/>` gone.
//! Which file a post is, kept on it (`import: {book, path}`): imported
//! again, the same posts change.

use std::collections::HashMap;

/// `path` (a file's link, `../a/b.md`) from the file at `from`, as the
/// folder's path (`a/b.md`), or None out of it.
pub fn resolve(from: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// A Writerside `.tree`: its topics in order (`<toc-element topic="x.md">`)
/// and its start page.
pub fn tree(text: &str) -> (Vec<String>, Option<String>) {
    let mut order = Vec::new();
    let mut start = None;
    for tag in text.split('<').skip(1) {
        if tag.starts_with("toc-element") {
            if let Some(t) = attr(tag, "topic") {
                order.push(t);
            }
        } else if tag.starts_with("instance-profile") {
            start = attr(tag, "start-page");
        }
    }
    (order, start)
}

/// What a file's text made a post's gave: its title (its first `#`), the
/// text, links to files not sent, pictures not uploaded.
#[derive(Debug, Default, PartialEq)]
pub struct Made {
    pub title: Option<String>,
    pub text: String,
    pub broken: Vec<String>,
    pub no_picture: Vec<String>,
    /// The uploaded pictures it shows (their paths).
    pub pictures: Vec<String>,
}

/// A Writerside label (`labels.list`): its name, short name, link.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Label {
    pub name: String,
    pub short: String,
    pub href: Option<String>,
}

/// The folder imported: its files' texts, their posts and titles (those
/// known), the uploaded pictures, code blocks' languages renamed
/// (`sql` → `jass`: Writerside highlights no JASS), its labels.
#[derive(Default)]
pub struct Folder {
    pub texts: HashMap<String, String>,
    pub posts: HashMap<String, String>,
    pub titles: HashMap<String, String>,
    pub pictures: HashMap<String, String>,
    pub languages: HashMap<String, String>,
    pub labels: HashMap<String, Label>,
}

/// An element's attribute (`name="value"`) in `tag`.
fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let mut from = 0;
    // The name whole: not the end of another's (`id` in `element-id`).
    while let Some(i) = tag[from..].find(&key) {
        let at = from + i;
        if at == 0 || tag.as_bytes()[at - 1].is_ascii_whitespace() {
            let v = at + key.len();
            return Some(tag[v..v + tag[v..].find('"')?].to_string());
        }
        from = at + key.len();
    }
    None
}

/// Writerside's `labels.list`: by id.
pub fn labels(text: &str) -> HashMap<String, Label> {
    let mut out = HashMap::new();
    for tag in text.split('<').skip(1) {
        if !(tag.starts_with("primary-label") || tag.starts_with("secondary-label")) {
            continue;
        }
        let Some(id) = attr(tag, "id") else { continue };
        let name = attr(tag, "name").unwrap_or_else(|| id.clone());
        out.insert(id, Label { short: attr(tag, "short-name").unwrap_or_else(|| name.clone()), name, href: attr(tag, "href") });
    }
    out
}

/// A file's title: its first `# Heading` (before any other text).
pub fn title(text: &str) -> Option<String> {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty() && !(l.starts_with('<') && l.ends_with('>')))?;
    first.strip_prefix("# ").map(|t| attributes_off(t).trim().to_string())
}

impl Folder {
    /// The file at `path` as a post's text.
    pub fn convert(&self, path: &str) -> Made {
        let mut made = Made::default();
        let text = self.texts.get(path).map(String::as_str).unwrap_or("");
        made.title = title(text);
        made.text = unwrap(&self.text(path, text, &mut made, 0));
        made
    }

    /// `text` (of the file at `path`, or a snippet of it) made ours.
    fn text(&self, path: &str, text: &str, made: &mut Made, depth: usize) -> String {
        // `<var name="x" value="y"/>`: `%x%` its value.
        let vars: Vec<(String, String)> = text.lines().filter(|l| l.trim_start().starts_with("<var ")).filter_map(|l| Some((format!("%{}%", attr(l, "name")?), attr(l, "value")?))).collect();
        let mut out: Vec<String> = Vec::new();
        // In a code block: its closing fence (``` or </code-block>), whether it's a formula's.
        let mut fence: Option<(&str, bool)> = None;
        let mut compare: Vec<String> = Vec::new();
        let mut titled = made.title.is_none() || depth > 0;
        // In a table's first row whose cells are its header (Writerside's
        // `header-row`, its default, and `both`): `<td>` made `<th>`.
        let mut head_row = false;
        // `<procedure>`'s `<step>`s numbered, a step's number (bold: its parts may be apart) on its first line.
        let (mut steps, mut step_open) = (0, false);
        for line in text.lines() {
            let t = line.trim();
            if let Some((close, math)) = fence {
                if t == close {
                    out.push(if math { "</math>".into() } else { "```".into() });
                    fence = None;
                } else if !(math && t.starts_with("\\begin{") || math && t.starts_with("\\end{")) {
                    out.push(code_links(line));
                }
                continue;
            }
            let open = t.strip_prefix("```").map(|l| (l.trim().to_string(), "```")).or_else(|| t.strip_prefix("<code-block").map(|r| (attr(r, "lang").unwrap_or_default(), "</code-block>")));
            if let Some((lang, close)) = open {
                if let Some(title) = (!compare.is_empty()).then(|| compare.remove(0)) {
                    out.push(format!("**{title}**"));
                }
                let lang = lang.to_lowercase();
                if lang == "tex" || lang == "latex" || lang == "math" {
                    out.push("<math>".into());
                    fence = Some((close, true));
                } else {
                    out.push(format!("```{}", self.languages.get(&lang).cloned().unwrap_or(lang)));
                    fence = Some((close, false));
                }
                continue;
            }
            // The title: the first `# Heading`, taken off.
            if !titled && t.starts_with("# ") {
                titled = true;
                continue;
            }
            // `{style="note"}` under a quote: it a callout; other attributes gone.
            if t.starts_with('{') && t.ends_with('}') {
                if let Some(kind) = style(t) {
                    let start = out.iter().rposition(|l| !l.trim_start().starts_with('>')).map_or(0, |i| i + 1);
                    if start < out.len() {
                        out.insert(start, format!("> [!{kind}]"));
                    }
                }
                continue;
            }
            if t.starts_with("<compare") {
                compare = [attr(t, "first-title"), attr(t, "second-title")].into_iter().flatten().collect();
                continue;
            }
            // Another file's snippet: its text here (imported again, again).
            if t.starts_with("<include ") {
                if let (Some(from), Some(id)) = (attr(t, "from"), attr(t, "element-id")) {
                    let file = resolve(path, &from).unwrap_or(from);
                    match self.texts.get(&file).and_then(|f| snippet(f, &id)).filter(|_| depth < 4) {
                        Some(part) => out.push(self.text(&file, part, made, depth + 1)),
                        None => made.broken.push(format!("{file}#{id}")),
                    }
                }
                continue;
            }
            // A label: its short name a tag (`#UjAPI`) if it's a word, else its name.
            if t.starts_with("<primary-label") || t.starts_with("<secondary-label") {
                if let Some(l) = attr(t, "ref").and_then(|r| self.labels.get(&r)) {
                    out.push(if l.short.chars().all(|c| c.is_alphanumeric() || c == '_') { format!("#{}", l.short) } else { format!("**{}**", l.name) });
                }
                continue;
            }
            // Elements of Writerside's on lines of their own, no text of theirs.
            let bare = ["</compare>", "</snippet>", "</include>"];
            if (t.starts_with('<') && t.ends_with("/>") && !t.contains("</")) || bare.contains(&t) || t.starts_with("<snippet ") || t.starts_with("<var ") {
                continue;
            }
            if t.starts_with("<procedure") && t.ends_with('>') {
                steps = 0;
                if let Some(title) = attr(t, "title") {
                    out.push(format!("**{title}**"));
                }
                continue;
            }
            if t == "<step>" {
                steps += 1;
                step_open = true;
                continue;
            }
            if t == "</step>" || t == "</procedure>" {
                step_open = false;
                continue;
            }
            // `<table style="…">`: ours, `<table>` (and `</table>`) a line of its own.
            if t.starts_with("<table") && t.ends_with('>') {
                head_row = !matches!(attr(t, "style").as_deref(), Some("none" | "header-column"));
                out.push("<table>".into());
                continue;
            }
            if t == "</table>" {
                head_row = false;
                out.push(t.into());
                continue;
            }
            let headed;
            let line = if head_row && t.contains("<td") {
                headed = line.replace("<td", "<th").replace("</td>", "</th>");
                &headed
            } else {
                line
            };
            if head_row && t.starts_with("</tr>") {
                head_row = false;
            }
            let mut line = if t.starts_with('#') { attributes_off(line).to_string() } else { line.to_string() };
            for (k, v) in &vars {
                line = line.replace(k.as_str(), v);
            }
            let line = inline_elements(&line);
            let line = math(&triple_links(&line));
            let line = self.links(path, &line, made);
            if step_open && !t.is_empty() {
                step_open = false;
                // A paragraph of its own (not joined to the one before).
                if out.last().is_some_and(|l| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                out.push(format!("**{steps}.** {}", line.trim_start()));
                continue;
            }
            out.push(line);
        }
        if fence.is_some() {
            out.push("```".into());
        }
        out.join("\n").trim().to_string()
    }

    /// A line's `](target)`s: the folder's files their posts' (an empty
    /// text their title), pictures the uploaded ones'.
    fn links(&self, path: &str, line: &str, made: &mut Made) -> String {
        let mut out = String::new();
        let mut rest = line;
        while let Some(a) = rest.find("](") {
            let Some(b) = rest[a + 2..].find(')') else { break };
            let target = &rest[a + 2..a + 2 + b];
            let open = rest[..a].rfind('[');
            let picture = open.is_some_and(|i| i > 0 && &rest[i - 1..i] == "!");
            out.push_str(&rest[..a]);
            let resolved = self.target(path, target, picture, made);
            if open == Some(a - 1).filter(|_| a > 0) && !picture {
                // `[](x.md)`: the text the post's title, as Writerside's.
                let file = resolve(path, target.split('#').next().unwrap_or("")).unwrap_or_default();
                out.push_str(self.titles.get(&file).map(String::as_str).unwrap_or(target));
            }
            out.push_str("](");
            out.push_str(&resolved);
            out.push(')');
            rest = &rest[a + 3 + b..];
        }
        out.push_str(rest);
        out
    }

    fn target(&self, path: &str, target: &str, picture: bool, made: &mut Made) -> String {
        let outside = target.contains("://") || target.starts_with('#') || target.starts_with('/') || target.starts_with("mailto:");
        if outside {
            return target.to_string();
        }
        let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
        let Some(full) = resolve(path, file) else { return target.to_string() };
        if picture {
            // Writerside's: a picture's name, found in its images folder.
            let named = || {
                let mut it = self.pictures.iter().filter(|(p, _)| p.rsplit('/').next() == full.rsplit('/').next());
                it.next().filter(|_| it.next().is_none()).map(|(p, u)| (p.clone(), u))
            };
            return match self.pictures.get(&full).map(|u| (full.clone(), u)).or_else(named) {
                Some((found, url)) => {
                    made.pictures.push(found);
                    url.clone()
                }
                None => {
                    made.no_picture.push(full);
                    target.to_string()
                }
            };
        }
        match self.posts.get(&full) {
            Some(id) => format!("/post/{id}{}", if anchor.is_empty() { String::new() } else { format!("#{}", crate::include::slug(anchor)) }),
            None => {
                if full.ends_with(".md") || full.ends_with(".topic") {
                    made.broken.push(full);
                }
                target.to_string()
            }
        }
    }
}

/// A paragraph's lines joined (Markdown's soft breaks; the site's text
/// breaks a line where it's broken): in a quote and a list's item too;
/// not code, formulas, tables, headings, a line ending in a hard break.
fn unwrap(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut fenced = false;
    let mut math = false;
    // A line's quote marks (`> > `) and its text.
    let split = |l: &str| -> (usize, String) {
        let mut depth = 0;
        let mut rest = l.trim_start();
        while let Some(r) = rest.strip_prefix('>') {
            depth += 1;
            rest = r.trim_start();
        }
        (depth, rest.to_string())
    };
    let starts_block = |t: &str| {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        t.is_empty()
            || t.starts_with(['#', '<', '|', '>'])
            || t.starts_with("```")
            || t.starts_with("[!")
            || ["- ", "* ", "+ "].iter().any(|m| t.starts_with(m))
            || (digits > 0 && t[digits..].starts_with(['.', ')']) && t[digits + 1..].starts_with(' '))
    };
    let mut joinable = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            fenced = !fenced;
            joinable = false;
            out.push(line.to_string());
            continue;
        }
        if !fenced && t == "<math>" {
            math = true;
        }
        if fenced || math {
            math &= t != "</math>";
            joinable = false;
            out.push(line.to_string());
            continue;
        }
        let (depth, body) = split(line);
        let prev_depth = out.last().map(|l| split(l).0);
        // A list's item goes on indented: still the item.
        let continues = !starts_block(body.trim()) || (line.starts_with("  ") && depth == 0 && !body.trim().is_empty() && !starts_block(body.trim()));
        if joinable && continues && prev_depth == Some(depth) {
            let last = out.last_mut().unwrap();
            last.push(' ');
            last.push_str(body.trim());
        } else {
            out.push(line.to_string());
        }
        let b = body.trim();
        joinable = !b.is_empty() && !b.starts_with(['#', '<', '|']) && !b.starts_with("[!") && !line.ends_with("  ") && !line.ends_with('\\');
    }
    out.join("\n")
}

/// A file's `<snippet id="…">` text.
fn snippet<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    let open = text.find(&format!("<snippet id=\"{id}\""))?;
    let body = open + text[open..].find('>')? + 1;
    Some(&text[body..body + text[body..].find("</snippet>")?])
}

/// Inline elements of Writerside's: `<format style="bold">` bold,
/// `<a href>` a link, `<tooltip>` its text.
fn inline_elements(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(a) = rest.find('<') {
        out.push_str(&rest[..a]);
        rest = &rest[a..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        let name = tag.split_whitespace().next().unwrap_or("");
        let close = format!("</{name}>");
        let inner_end = rest[end + 1..].find(&close).map(|i| end + 1 + i);
        match (name, inner_end) {
            ("format" | "tooltip" | "a", Some(ie)) => {
                let inner = inline_elements(&rest[end + 1..ie]);
                let style = attr(tag, "style").unwrap_or_default();
                out.push_str(&match name {
                    "a" => format!("[{inner}]({})", attr(tag, "href").unwrap_or_default()),
                    "format" if style.contains("bold") => format!("**{inner}**"),
                    "format" if style.contains("italic") => format!("_{inner}_"),
                    _ => inner,
                });
                rest = &rest[ie + close.len()..];
            }
            _ => {
                out.push_str(&rest[..end + 1]);
                rest = &rest[end + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `[[[text|file.md]]]` (Writerside's link) as Markdown's.
fn triple_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(a) = rest.find("[[[") {
        let Some(b) = rest[a + 3..].find("]]]") else { break };
        let inner = &rest[a + 3..a + 3 + b];
        let (text, target) = inner.split_once('|').unwrap_or(("", inner));
        out.push_str(&rest[..a]);
        out.push_str(&format!("[{text}]({target})"));
        rest = &rest[a + 6 + b..];
    }
    out.push_str(rest);
    out
}

/// In code, `[[[text|file.md]]]` its text.
fn code_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(a) = rest.find("[[[") {
        let Some(b) = rest[a + 3..].find("]]]") else { break };
        let inner = &rest[a + 3..a + 3 + b];
        out.push_str(&rest[..a]);
        out.push_str(inner.split_once('|').map_or(inner, |(t, _)| t));
        rest = &rest[a + 6 + b..];
    }
    out.push_str(rest);
    out
}

/// `$x$` (Writerside's formula; as pandoc reads it: no space inside the
/// `$`s, no digit after) as `<math>x</math>`; not in `` `code` ``.
fn math(line: &str) -> String {
    let c: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut code = false;
    while i < c.len() {
        if c[i] == '`' {
            code = !code;
        }
        if !code && c[i] == '$' && c.get(i + 1).is_some_and(|n| !n.is_whitespace() && *n != '$') && (i == 0 || !c[i - 1].is_alphanumeric()) {
            // Its end: not across code.
            let end = (i + 1..c.len()).take_while(|&j| c[j] != '`').skip(1).find(|&j| c[j] == '$' && !c[j - 1].is_whitespace() && c[j - 1] != '\\' && !c.get(j + 1).is_some_and(char::is_ascii_digit));
            if let Some(j) = end {
                out.push_str("<math>");
                out.extend(&c[i + 1..j]);
                out.push_str("</math>");
                i = j + 1;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// A heading's `{id="…"}` (Writerside's) taken off its end.
fn attributes_off(s: &str) -> &str {
    match s.trim_end().strip_suffix('}').and_then(|r| r.rfind(" {").map(|a| &s[..a])) {
        Some(head) => head,
        None => s,
    }
}

/// Writerside's quote style as a callout's kind.
fn style(attrs: &str) -> Option<&'static str> {
    Some(match attr(attrs.trim_matches(['{', '}']), "style")?.as_str() {
        "note" => "NOTE",
        "tip" => "TIP",
        "warning" => "WARNING",
        _ => return None,
    })
}

/// A post's source: its elements and its text.
pub fn source(title: &str, tags: &[String], reply: Option<&str>, files: &[String], text: &str) -> String {
    let mut head = vec![format!("<title>{}</title>", title.replace(['\n', '\r'], " ").replace('<', "‹"))];
    if !tags.is_empty() {
        head.push(format!("<tags>{}</tags>", tags.join(" ")));
    }
    if let Some(r) = reply {
        head.push(format!("<reply>{r}</reply>"));
    }
    if !files.is_empty() {
        head.push(format!("<files>{}</files>", files.join(" ")));
    }
    format!("{}\n\n{text}", head.join("\n"))
}

#[cfg(test)]
#[path = "import.test.rs"]
mod tests;
