use super::*;
use serde_json::json;

#[test]
fn a_theme_with_a_palette() {
    let base = json!({"mode": "auto", "light": "#CCCCCC", "dark": "#18191a", "accent-light": "#2563eb", "accent-dark": "#60a5fa"});
    let t = theme(&base).unwrap();
    assert_eq!(t.get_str("light").unwrap(), "#cccccc");
    assert!(t.get("palette-dark").is_none());
    // The launcher's palette kept as it came.
    let mut with = base.clone();
    with["palette-dark"] = json!({"background": "#1A1625", "block": "#201a2d", "text": "#e6dcff", "link": "#7c5cff", "border": "#3a3050"});
    let t = theme(&with).unwrap();
    let p = t.get_document("palette-dark").unwrap();
    assert_eq!((p.get_str("background").unwrap(), p.get_str("link").unwrap()), ("#1a1625", "#7c5cff"));
    // A palette short of a colour: not a theme.
    with["palette-dark"]["border"] = json!("blue");
    assert!(theme(&with).is_none());
}
