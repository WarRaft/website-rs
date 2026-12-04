//! A post's text cut into what's translated, a unit at a time: its
//! title, each heading, small text (`-# `), list item, table cell,
//! callout's title, quoted line, and paragraph (plain lines between empty
//! ones). Code blocks, formulas' blocks, includes, the post's other
//! elements and the marks (`# `, `- `, `> `, a cell's tags) aren't: they
//! stay as the original has them. Cut by the rules of the page's parser
//! (public/js/md.mjs `blocks`): a unit is a range of the text, so a
//! translation is put in its place and the page shows the text so made.
//!
//! A unit's translation is found by the hash of the text it translates
//! (`hash`): the author changes a unit, its translations stop matching
//! (and match again if the text comes back).

use crate::meta::Span;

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

/// The units of `src`, in order.
pub fn units(src: &str) -> Vec<Unit> {
    let elements = crate::meta::spans(src);
    let mut out = Vec::new();
    blocks(src, 0, src.len(), true, Some(&elements), &mut out);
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

/// A line's block (md.mjs `lineBlock`): its kind and its mark's length.
fn line_block(line: &str) -> Option<(Kind, usize)> {
    let b = line.as_bytes();
    let spaces_then_word = |at: usize| {
        let n = b[at..].iter().take_while(|c| **c == b' ').count();
        (n > 0 && at + n < b.len() && !b[at + n].is_ascii_whitespace()).then_some(at + n)
    };
    let hashes = b.iter().take_while(|c| **c == b'#').count();
    if (1..=3).contains(&hashes)
        && let Some(m) = spaces_then_word(hashes)
    {
        return Some((Kind::Heading(hashes as u8), m));
    }
    if line.starts_with("-#")
        && let Some(m) = spaces_then_word(2)
    {
        return Some((Kind::Subtext, m));
    }
    let indent = b.iter().take_while(|c| **c == b' ').count();
    let rest = &b[indent..];
    let marker = if rest.first().is_some_and(|c| *c == b'-' || *c == b'*') {
        1
    } else {
        let d = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&d) && rest.get(d) == Some(&b'.') { d + 1 } else { 0 }
    };
    if marker > 0
        && let Some(m) = spaces_then_word(indent + marker)
    {
        return Some((Kind::Item, m));
    }
    None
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

fn quoted_line(src: &str, a: usize, b: usize) -> bool {
    src[a..b].starts_with("> ") || &src[a..b] == ">"
}

/// md.mjs `blocks`: `quotes`, whether `>` quotes here; `elements`, the
/// post's own (the document's level only).
fn blocks(src: &str, from: usize, to: usize, quotes: bool, elements: Option<&[Span]>, out: &mut Vec<Unit>) {
    let ls = lines(src, from, to);
    let element = |a: usize| elements.and_then(|e| e.iter().find(|s| s.start == a)).copied();
    // Where a line ending at or after `at` is (the next to read).
    let past = |k: &mut usize, at: usize| {
        while *k < ls.len() && ls[*k].1 < at {
            *k += 1;
        }
        *k += 1;
    };
    let mut k = 0;
    while k < ls.len() {
        let (a, b) = ls[k];
        let line = &src[a..b];
        if line.starts_with("```")
            && let Some(c) = src[a + 3..to].find("```")
        {
            past(&mut k, a + 3 + c + 3);
            continue;
        }
        if include(line) {
            k += 1;
            continue;
        }
        if line.trim() == "<math>"
            && let Some(e) = (k + 1..ls.len()).find(|&e| src[ls[e].0..ls[e].1].trim() == "</math>")
        {
            k = e + 1;
            continue;
        }
        if let Some(end) = table(src, a, to, out) {
            past(&mut k, end);
            continue;
        }
        if let Some(e) = element(a) {
            if e.name == "title" {
                push(out, src, Kind::Title, e.open, e.close);
            }
            past(&mut k, e.after);
            continue;
        }
        if quotes && line.starts_with(">>> ") {
            blocks(src, a + 4, to, false, None, out);
            return;
        }
        if quotes && quoted_line(src, a, b) {
            // `> [!KIND] title`: a callout, its first line its title.
            let callout = callout(line);
            let mut first = true;
            while k < ls.len() && quoted_line(src, ls[k].0, ls[k].1) {
                let (qa, qb) = ls[k];
                let m = (qa + 2).min(qb);
                if first && let Some(t) = callout {
                    push(out, src, Kind::CalloutTitle, qa + t, qb);
                } else if src[m..qb].starts_with("```") && let Some(e) = quoted_code_end(src, &ls, k) {
                    k = e + 1;
                    continue;
                } else {
                    quoted(src, m, qb, out);
                }
                first = false;
                k += 1;
            }
            continue;
        }
        if let Some((kind, mark)) = line_block(line) {
            push(out, src, kind, a + mark, b);
            k += 1;
            continue;
        }
        // Plain lines together, to what starts a block.
        let mut end = k;
        while end + 1 < ls.len() {
            let (na, nb) = ls[end + 1];
            let next = &src[na..nb];
            if next.starts_with("```") || next.trim() == "<math>" || next.starts_with("<include>") || (quotes && next.starts_with('>')) || line_block(next).is_some() || element(na).is_some() || table_start(src, na, to) {
                break;
            }
            end += 1;
        }
        paragraphs(out, src, a, ls[end].1);
        k = end + 1;
    }
}

/// A quoted line's content: its block (a heading, an item ...), else the
/// line quoted.
fn quoted(src: &str, a: usize, b: usize, out: &mut Vec<Unit>) {
    match line_block(&src[a..b]) {
        Some((kind, mark)) => push(out, src, kind, a + mark, b),
        None => push(out, src, Kind::Quoted, a, b),
    }
}

/// A callout's kinds (md.mjs `CALLOUTS`): GitHub's, and a doc comment's tags.
const CALLOUTS: [&str; 12] = ["note", "tip", "important", "warning", "caution", "param", "bug", "patch", "event", "async", "pure", "commonai"];

/// A callout's first line (`> [!note] title`): where its title starts.
fn callout(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("> [!")?;
    let n = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let kind = rest[..n].to_ascii_lowercase();
    if !rest[n..].starts_with(']') || !CALLOUTS.contains(&kind.as_str()) {
        return None;
    }
    let after = 4 + n + 1;
    Some(after + line[after..].bytes().take_while(|c| *c == b' ' || *c == b'\t').count())
}

/// A code block in a quote from line `k`: the line it closes on.
fn quoted_code_end(src: &str, ls: &[(usize, usize)], k: usize) -> Option<usize> {
    let (qa, qb) = ls[k];
    let lang = &src[(qa + 2 + 3).min(qb)..qb];
    if !lang.bytes().all(|c| c.is_ascii_alphanumeric() || b"_+#.-".contains(&c)) {
        return None;
    }
    let mut e = k + 1;
    while e < ls.len() && quoted_line(src, ls[e].0, ls[e].1) && !src[(ls[e].0 + 2).min(ls[e].1)..ls[e].1].starts_with("```") {
        e += 1;
    }
    (e < ls.len() && quoted_line(src, ls[e].0, ls[e].1) && e > k + 1).then_some(e)
}

/// `<include>…/post/<id>…</include>` alone on its line.
fn include(line: &str) -> bool {
    let l = line.trim_end();
    l.starts_with("<include>") && l.ends_with("</include>") && l.contains("/post/")
}

fn table_start(src: &str, a: usize, to: usize) -> bool {
    table_bounds(src, a, to).is_some()
}

/// A table at `a` (md.mjs `tableAt`): its first row's start, its closing
/// line's start and its end.
fn table_bounds(src: &str, a: usize, to: usize) -> Option<(usize, usize, usize)> {
    if !src[a..to].starts_with("<table>") {
        return None;
    }
    let first = a + src[a..to].find('\n')?;
    if !src[a + 7..first].trim().is_empty() {
        return None;
    }
    let close = first - 1 + src[first - 1..to].find("\n</table>")?;
    let end = close + 9;
    (end <= to).then_some((first + 1, close, end))
}

/// A table's cells as units; where it ends.
fn table(src: &str, a: usize, to: usize, out: &mut Vec<Unit>) -> Option<usize> {
    let (body, close, end) = table_bounds(src, a, to)?;
    let mut cell: Option<usize> = None;
    let mut at = body;
    let mut i = body;
    while i <= close {
        let Some(t) = (src.as_bytes()[i] == b'<').then(|| cell_tag(src, i)).flatten() else {
            i += 1;
            continue;
        };
        // In code (`...`) a tag is a cell's text.
        if cell.is_some() && src[at..i].matches('`').count() % 2 == 1 {
            i += 1;
            continue;
        }
        if let Some(c) = cell.take() {
            push(out, src, Kind::Cell, c, i);
        }
        let (closing, name, len) = t;
        if !closing && name != "tr" {
            cell = Some(i + len);
        }
        i += len;
        at = i;
    }
    if let Some(c) = cell {
        push(out, src, Kind::Cell, c, close + 1);
    }
    Some(end)
}

/// `<tr>`, `</td>`, `<th colspan="2">` … at `i`: closing, its name, its length.
fn cell_tag(src: &str, i: usize) -> Option<(bool, &'static str, usize)> {
    let rest = src[i..].strip_prefix('<')?;
    let (closing, rest) = match rest.strip_prefix('/') {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let name = ["tr", "th", "td"].into_iter().find(|n| rest.starts_with(n))?;
    let mut r = &rest[2..];
    // Attributes: colspan / rowspan with a number, quoted or not.
    loop {
        let t = r.trim_start();
        if t.len() == r.len() {
            break;
        }
        let Some(a) = ["colspan", "rowspan"].into_iter().find(|a| t.starts_with(a)) else {
            r = t;
            break;
        };
        let v = t[a.len()..].strip_prefix('=')?;
        let v = v.strip_prefix('"').unwrap_or(v);
        let d = v.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=2).contains(&d) {
            return None;
        }
        let v = &v[d..];
        r = v.strip_prefix('"').unwrap_or(v);
    }
    let r = r.strip_prefix('>')?;
    Some((closing, name, src.len() - i - r.len()))
}

#[cfg(test)]
#[path = "units.test.rs"]
mod tests;
