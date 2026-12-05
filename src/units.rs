//! A post's text cut into what's translated, a unit at a time: its
//! title, each heading, small text (`-# `), list item, table cell,
//! callout's title, quoted line, and paragraph (plain lines between empty
//! ones). Code blocks, formulas' blocks, includes, the post's other
//! elements and the marks (`# `, `- `, `> `, a cell's tags) aren't: they
//! stay as the original has them. Cut by md-rs's tree (the site's
//! Markdown, as the page reads it): a unit is a range of the text, so a
//! translation is put in its place and the page shows the text so made.
//!
//! A unit's translation is found by the hash of the text it translates
//! (`hash`): the author changes a unit, its translations stop matching
//! (and match again if the text comes back).

/// What a unit is: a translation's units are the original's, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Title,
    Heading(u8),
    Subtext,
    Item,
    Cell,
    CalloutTitle,
    Quoted,
    Paragraph,
}

impl Kind {
    /// As a translator reads it (an error's).
    pub fn name(self) -> String {
        match self {
            Kind::Title => "the title".into(),
            Kind::Heading(n) => format!("a heading ({})", "#".repeat(n as usize)),
            Kind::Subtext => "small text (-#)".into(),
            Kind::Item => "a list item".into(),
            Kind::Cell => "a table cell".into(),
            Kind::CalloutTitle => "a callout's title".into(),
            Kind::Quoted => "a quoted line".into(),
            Kind::Paragraph => "a paragraph".into(),
        }
    }
}

/// A unit: what it is, its range in the text (its words, trimmed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

impl Unit {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }
}

/// A unit's text's hash (FNV-1a, 64 bits; `\r` left out): what its
/// translations are found by.
pub fn hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes().filter(|b| *b != b'\r') {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The units of `src`, in order (md-rs's tree's blocks).
pub fn units(src: &str) -> Vec<Unit> {
    let doc = md::Doc::new(src);
    let mut out = Vec::new();
    blocks(&doc, src, &doc.root.parts, false, &mut out);
    out
}

/// `src` with each unit's text replaced (`with`: by the unit's index; None
/// keeps it).
pub fn replaced(src: &str, units: &[Unit], mut with: impl FnMut(usize) -> Option<String>) -> String {
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for (i, u) in units.iter().enumerate() {
        if let Some(t) = with(i) {
            out.push_str(&src[at..u.start]);
            out.push_str(&t);
            at = u.end;
        }
    }
    out.push_str(&src[at..]);
    out
}

/// The lines from `from` to `to`: each `(start, end)`, end before its `\n`.
fn lines(src: &str, from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = from;
    loop {
        let end = src[at..to].find('\n').map_or(to, |i| at + i);
        out.push((at, end));
        if end >= to {
            break;
        }
        at = end + 1;
    }
    out
}

/// A unit of `src[a..b]`'s words (none if it's only spaces).
fn push(out: &mut Vec<Unit>, src: &str, kind: Kind, a: usize, b: usize) {
    let s = &src[a..b];
    let start = a + (s.len() - s.trim_start().len());
    let end = b - (s.len() - s.trim_end().len());
    if start < end {
        out.push(Unit { kind, start, end });
    }
}

/// Paragraphs of `src[a..b]` (plain lines): split at empty lines.
fn paragraphs(out: &mut Vec<Unit>, src: &str, a: usize, b: usize) {
    let mut start = a;
    for (la, lb) in lines(src, a, b) {
        if src[la..lb].trim().is_empty() {
            push(out, src, Kind::Paragraph, start, la);
            start = lb;
        }
    }
    push(out, src, Kind::Paragraph, start, b);
}

/// A run of parts: its blocks each, the text between them paragraphs
/// (`lines`: a quote's, each line a unit).
fn blocks(doc: &md::Doc, src: &str, parts: &[md::Part], lines: bool, out: &mut Vec<Unit>) {
    let mut run: Option<(usize, usize)> = None;
    let flush = |run: &mut Option<(usize, usize)>, out: &mut Vec<Unit>| {
        let Some((a, b)) = run.take() else { return };
        if !lines {
            return paragraphs(out, src, a, b);
        }
        let mut at = a;
        for line in src[a..b].split('\n') {
            push(out, src, Kind::Quoted, at, at + line.len());
            at += line.len() + 1;
        }
    };
    for p in parts {
        let (a, b) = match p {
            md::Part::Text(a, b) => (*a, *b),
            md::Part::Node(n) if !n.kind.block() => (n.from, n.to),
            md::Part::Mark(..) => {
                flush(&mut run, out);
                continue;
            }
            md::Part::Node(n) => {
                flush(&mut run, out);
                block(doc, src, n, out);
                continue;
            }
        };
        let (a, b) = (doc.byte(a), doc.byte(b));
        run = Some(run.map_or((a, b), |(s, _)| (s, b)));
    }
    flush(&mut run, out);
}

/// A block's units.
fn block(doc: &md::Doc, src: &str, n: &md::Node, out: &mut Vec<Unit>) {
    let inner = |kind: Kind, out: &mut Vec<Unit>| {
        let (a, b) = n.inner();
        push(out, src, kind, doc.byte(a), doc.byte(b));
    };
    match &n.kind {
        md::Kind::Meta { name } if name == "title" => inner(Kind::Title, out),
        md::Kind::Heading { level } => inner(Kind::Heading(*level as u8), out),
        md::Kind::Subtext => inner(Kind::Subtext, out),
        md::Kind::Item { .. } => inner(Kind::Item, out),
        md::Kind::CalloutTitle { .. } => push(out, src, Kind::CalloutTitle, doc.byte(n.from), doc.byte(n.to)),
        md::Kind::Table => n.each(&mut |c, _| {
            if let md::Kind::Cell { .. } = c.kind {
                push(out, src, Kind::Cell, doc.byte(c.from), doc.byte(c.to));
            }
        }),
        md::Kind::List { .. } => blocks(doc, src, &n.parts, false, out),
        // `>>> `: the rest quoted, its blocks as the document's.
        md::Kind::Quote if matches!(n.parts.first(), Some(md::Part::Mark(a, b)) if b - a == 4) => blocks(doc, src, &n.parts[1..], false, out),
        md::Kind::Quote | md::Kind::Callout { .. } => blocks(doc, src, &n.parts, true, out),
        // The post's other elements, code, formulas, includes: as they are.
        _ => {}
    }
}

#[cfg(test)]
#[path = "units.test.rs"]
mod tests;
