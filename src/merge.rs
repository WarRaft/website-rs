//! An edit proposed (edits.rs) taken in pieces: its changes (what it
//! changes of the text it was made of, each a run of lines, as its diff
//! numbers them: history.rs `diff`, `c`) put into another text: the
//! post as it is now, or a text being written of it (pieces of several
//! proposals put together). A change goes where the lines it changes
//! are, if they're there unchanged; one whose lines are already as it
//! makes them is there already; else it can't be put (the text has
//! changed there).

use similar::{DiffTag, TextDiff};
use std::ops::Range;
use std::time::Duration;

/// A change's state against a text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// It can be put in.
    Ok,
    /// The text has it already.
    Same,
    /// The lines it changes are changed there.
    Conflict,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Same => "same",
            State::Conflict => "conflict",
        }
    }
}

fn ended(s: &str) -> String {
    if s.is_empty() || s.ends_with('\n') { s.to_string() } else { format!("{s}\n") }
}

fn diff<'a>(a: &'a str, b: &'a str) -> TextDiff<'a, 'a, str> {
    TextDiff::configure().timeout(Duration::from_secs(1)).diff_lines(a, b)
}

/// `old` to `new`'s changes, in order: the lines of `old` each changes,
/// those of `new` it makes them (as history.rs `diff` numbers them).
pub fn changes(old: &str, new: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let (old, new) = (ended(old), ended(new));
    diff(&old, &new).ops().iter().filter(|op| op.tag() != DiffTag::Equal).map(|op| (op.old_range(), op.new_range())).collect()
}

/// Where each line of `a` is in `b`, if it's there unchanged.
fn map(a: &str, b: &str) -> Vec<Option<usize>> {
    let d = diff(a, b);
    let mut out = vec![None; a.split_inclusive('\n').count()];
    for op in d.ops() {
        if op.tag() == DiffTag::Equal {
            for (i, j) in op.old_range().zip(op.new_range()) {
                out[i] = Some(j);
            }
        }
    }
    out
}

/// `base` to `proposed`'s changes put into `onto`: those `take` names
/// (none: all) that can be; the text made, and each change's state
/// against `onto`.
pub fn merge(base: &str, proposed: &str, onto: &str, take: Option<&[usize]>) -> (String, Vec<State>) {
    let had_end = onto.is_empty() || onto.ends_with('\n');
    let (base, proposed, onto) = (ended(base), ended(proposed), ended(onto));
    let lines = |s: &str| s.split_inclusive('\n').map(String::from).collect::<Vec<_>>();
    let (p, mut c) = (lines(&proposed), lines(&onto));
    let (b_in_c, p_in_c) = (map(&base, &onto), map(&proposed, &onto));
    let all = changes(&base, &proposed);
    let mut states = Vec::new();
    let mut puts: Vec<(Range<usize>, Range<usize>, usize)> = Vec::new();
    for (k, (old, new)) in all.iter().enumerate() {
        // Where it goes in `onto`: the lines it changes there in a run.
        let at: Option<Range<usize>> = if old.is_empty() {
            match (old.start.checked_sub(1).map(|i| b_in_c[i]), b_in_c.get(old.start).copied()) {
                (Some(Some(i)), _) => Some(i + 1..i + 1),
                (None, Some(Some(j))) | (Some(None), Some(Some(j))) => Some(j..j),
                (None, None) => Some(0..0),
                _ => None,
            }
        } else {
            let at: Vec<Option<usize>> = old.clone().map(|i| b_in_c[i]).collect();
            match (at.first().copied().flatten(), at.iter().all(Option::is_some)) {
                (Some(first), true) if at.iter().enumerate().all(|(n, j)| *j == Some(first + n)) => Some(first..first + at.len()),
                _ => None,
            }
        };
        // There already: what it makes is there, what it takes away isn't.
        let made = !new.is_empty() && new.clone().all(|j| p_in_c[j].is_some());
        let gone = new.is_empty() && old.clone().all(|i| b_in_c[i].is_none());
        let state = if made || gone && at.is_none() {
            State::Same
        } else if let Some(at) = at {
            if take.is_none_or(|t| t.contains(&k)) {
                puts.push((at, new.clone(), k));
            }
            State::Ok
        } else {
            State::Conflict
        };
        states.push(state);
    }
    // Two changes in the same place: the first one put.
    puts.sort_by_key(|(at, _, _)| (at.start, at.end));
    let mut last_end = 0;
    let mut kept = Vec::new();
    for (at, new, k) in puts {
        if at.start < last_end {
            states[k] = State::Conflict;
            continue;
        }
        last_end = at.end;
        kept.push((at, new));
    }
    for (at, new) in kept.into_iter().rev() {
        c.splice(at, p[new].iter().cloned());
    }
    let mut out: String = c.concat();
    if !had_end && out.ends_with('\n') {
        out.pop();
    }
    (out, states)
}

#[cfg(test)]
#[path = "merge.test.rs"]
mod tests;
