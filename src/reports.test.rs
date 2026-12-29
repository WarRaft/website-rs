use super::*;
use std::time::{Duration, Instant};

#[test]
fn letters_have_an_hours_room() {
    let (mut l, now) = (Vec::new(), Instant::now());
    for _ in 0..FROM_ONE {
        assert!(room(&mut l, now, "a"));
    }
    assert!(!room(&mut l, now, "a"));
    // Another address's its own.
    assert!(room(&mut l, now, "b"));
    // An hour later: room again.
    assert!(room(&mut l, now + Duration::from_secs(3600), "a"));
    // All together: a limit too.
    let mut l = Vec::new();
    for n in 0..FROM_ALL {
        assert!(room(&mut l, now, &n.to_string()));
    }
    assert!(!room(&mut l, now, "another"));
}
