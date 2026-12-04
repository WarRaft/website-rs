//! A post's code checked: its ```jass (and ```vjass) blocks read by the
//! plugin's parser (jass-rs), in quotes too. Only what's written wrong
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

/// A code block: its language's dialect, its first line's number (from
/// 1), its lines' indent in the text (a quote's `> `) and its code.
fn blocks(text: &str) -> Vec<(Dialect, usize, usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    // A line's content (after a quote's `> `) and whether it's quoted.
    let content = |l: &str| -> (bool, String) {
        match l.strip_prefix("> ") {
            Some(c) => (true, c.to_string()),
            None if l == ">" => (true, String::new()),
            None => (false, l.to_string()),
        }
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let (quoted, c) = content(lines[i]);
        let dialect = match c.strip_prefix("```").map(str::trim) {
            Some("jass") => Some(Dialect::Jass),
            Some("vjass") => Some(Dialect::VJass),
            _ => None,
        };
        let Some(dialect) = dialect else {
            i += 1;
            continue;
        };
        let mut code = Vec::new();
        let mut j = i + 1;
        let mut closed = false;
        while j < lines.len() {
            let (q, c) = content(lines[j]);
            if q != quoted {
                break;
            }
            if c.trim_start().starts_with("```") {
                closed = true;
                break;
            }
            code.push(c);
            j += 1;
        }
        if closed {
            out.push((dialect, i + 2, if quoted { 2 } else { 0 }, code.join("\n")));
        }
        i = j + 1;
    }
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
