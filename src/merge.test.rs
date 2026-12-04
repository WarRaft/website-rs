use super::*;

const BASE: &str = "a\nb\nc\nd\ne\n";
const PROP: &str = "a\nB\nc\nd\ne\nf\n";

#[test]
fn pieces_taken() {
    assert_eq!(changes(BASE, PROP).len(), 2);
    // One of two.
    assert_eq!(merge(BASE, PROP, BASE, Some(&[1])), ("a\nb\nc\nd\ne\nf\n".to_string(), vec![State::Ok, State::Ok]));
    assert_eq!(merge(BASE, PROP, BASE, None).0, PROP);
}

#[test]
fn onto_a_changed_text() {
    // The post changed elsewhere since: the change goes where its lines are.
    let now = "title\na\nb\nc\nd\ne\n";
    assert_eq!(merge(BASE, PROP, now, Some(&[0])).0, "title\na\nB\nc\nd\ne\n");
    // Its line changed there: it can't go.
    let (out, st) = merge(BASE, PROP, "a\nX\nc\nd\ne\n", None);
    assert_eq!(st[0], State::Conflict);
    assert_eq!(out, "a\nX\nc\nd\ne\nf\n");
    // Taken already.
    assert_eq!(merge(BASE, PROP, "a\nB\nc\nd\ne\n", None).1[0], State::Same);
}

#[test]
fn no_end_newline_kept() {
    assert_eq!(merge("a\nb", "a\nB", "a\nb", None).0, "a\nB");
}

#[test]
fn deletion() {
    let (out, st) = merge("a\nb\nc\n", "a\nc\n", "a\nb\nc\n", None);
    assert_eq!((out.as_str(), st[0]), ("a\nc\n", State::Ok));
    assert_eq!(merge("a\nb\nc\n", "a\nc\n", "a\nc\n", None).1[0], State::Same);
}
