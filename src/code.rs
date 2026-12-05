//! A post's code checked: its ```jass (and ```vjass) blocks (md-rs's,
//! as the page shows them) read by the plugin's parser (jass-rs), in
//! quotes too. Only what's written wrong
//! (the syntax): the game's natives aren't known here, so a name isn't
//! checked. A block may be a piece of a function (a post's example): read
//! whole, else as a function's body. Never refused for it: told (the
//! editor before it's sent, an assistant in what it gets back).

use crate::http::{Reply, Req};
use jass_rs::Dialect;
use serde_json::{Value, json};

/// A problem: the block's language, where (the post's text: line and
/// column from 1) and what.
#[derive(Debug, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

/// A code block (md-rs's, in quotes too): its language's dialect, its
/// first line's number (from 1), its lines' indent in the text (a quote's
/// `> `) and its code.
fn blocks(text: &str) -> Vec<(Dialect, usize, usize, String)> {
    let doc = md::Doc::new(text);
    let mut out = Vec::new();
    doc.root.each(&mut |n, depth| {
        let md::Kind::Codeblock { lang } = &n.kind else { return };
        let dialect = match lang.trim() {
            "jass" => Dialect::JassVm,
            "vjass" => Dialect::VJass,
            _ => return,
        };
        let texts: Vec<(usize, usize)> = n.parts.iter().filter_map(|p| if let md::Part::Text(a, b) = p { Some((*a, *b)) } else { None }).collect();
        let code: String = texts.iter().map(|(a, b)| doc.text(*a, *b)).collect();
        let code = code.strip_suffix('\n').unwrap_or(&code).to_string();
        // Its first line: the one after the line it opens on.
        let open = n.parts.first().map_or(n.from, |p| if let md::Part::Mark(_, b) = p { *b } else { n.from });
        let first = 1 + doc.chars()[..open.min(doc.chars().len())].iter().filter(|c| **c == '\n').count();
        out.push((dialect, first, if depth > 1 { 2 } else { 0 }, code));
    });
    out
}

/// The problem of one block, if it has one (its lines from 1).
fn check(dialect: Dialect, code: &str) -> Option<(usize, usize, String)> {
    let whole = match jass_rs::parse_with(code, dialect) {
        Ok(_) => return None,
        Err(e) => e,
    };
    // A function's body (`set`, `call`, `loop` ... alone).
    let body = format!("function snippet__ takes nothing returns nothing\n{code}\nendfunction");
    let inner = match jass_rs::parse_with(&body, dialect) {
        Ok(_) => return None,
        Err(e) => e,
    };
    let lines = code.lines().count().max(1);
    // The reading that went further is the one meant.
    let e = if inner.line > whole.line + 1 && inner.line - 1 <= lines { (inner.line - 1, inner.col, inner.message) } else { (whole.line, whole.col, whole.message) };
    Some((e.0.clamp(1, lines), e.1, e.2))
}

/// A post's text's problems, in its order.
pub fn problems(text: &str) -> Vec<Problem> {
    blocks(text)
        .into_iter()
        .filter_map(|(dialect, first, indent, code)| check(dialect, &code).map(|(line, col, message)| Problem { line: first + line - 1, col: col + indent, message }))
        .collect()
}

/// As JSON (`[{line, col, message}]`).
pub fn json(problems: &[Problem]) -> Value {
    problems.iter().map(|p| json!({ "line": p.line, "col": p.col, "message": p.message })).collect()
}

/// POST /api/code/check (JSON `{text}`): the text's problems.
pub fn check_text(req: &Req) -> Reply {
    let Ok(v) = serde_json::from_slice::<Value>(&req.body) else { return Reply::error(400, "{text}") };
    Reply::json(200, json(&problems(v["text"].as_str().unwrap_or(""))).to_string())
}

#[cfg(test)]
#[path = "code.test.rs"]
mod tests;
