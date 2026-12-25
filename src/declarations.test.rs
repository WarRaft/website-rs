use super::*;

#[test]
fn declarations_read() {
    let d = parse("native  CreateUnit takes player id, integer unitid, real x, real y, real face returns unit").unwrap();
    assert_eq!((d.kind, d.name.as_str(), d.params.len()), ("native", "CreateUnit", 5));
    assert_eq!(parse("constant native GetTriggerUnit takes nothing returns unit").unwrap().params, Vec::<String>::new());
    assert_eq!(parse("function BJDebugMsg takes string msg returns nothing").unwrap().kind, "function");
    assert_eq!(parse("type unit extends widget").unwrap().name, "unit");
    assert_eq!(parse("constant integer bj_MAX_PLAYERS = 12").unwrap().name, "bj_MAX_PLAYERS");
    assert_eq!(parse("unit array udg_u").unwrap().name, "udg_u");
    assert!(parse("CreateUnit").is_err());
    assert!(parse("native X takes integer returns nothing").is_err());
}

#[test]
fn params_named() {
    let d = parse("native A takes integer unitid returns nothing").unwrap();
    assert_eq!(unknown_param(&d, "Text.\n> [!PARAM] unitid\n> The unit's type.\n"), None);
    assert_eq!(unknown_param(&d, "> [!param] id\n> the owner"), Some("id".into()));
}

#[test]
fn code_names() {
    let t = "Text `CreateUnit` and `x`.\n```jass\ncall KillUnit(u) // RemoveUnit\nset s = \"GetOwningPlayer\"\nset r = 'hfoo'\n```\n```text\nNotCode\n```";
    assert_eq!(idents(t), ["CreateUnit", "call", "KillUnit", "set"]);
    assert_eq!(idents("> [!NOTE]\n> ```jass\n> call KillUnit(u)\n> ```"), ["call", "KillUnit"]);
    assert_eq!(idents("```angelscript\ni--; Jass::KillUnit(u1); // RemoveUnit\n```\n```lua\nlocal a1 = b1 -- RemoveUnit\n```"), ["Jass", "KillUnit", "u1", "local", "a1", "b1"]);
}

#[test]
fn a_version_says_whose_and_an_effect_is_known() {
    let r = bad_callout("> [!PATCH] Blizzard 1.29.2.9231\n\n> [!PATCH] UjAPI 1.0.1.9 or earlier\n\n> [!EFFECT] read");
    assert!(r.is_ok(), "{r:?}");
    assert!(bad_callout("> [!PATCH] 1.00").unwrap_err().contains("whose version"));
    assert!(bad_callout("> [!PATCH] UjAPI").is_err());
    assert!(bad_callout("> [!EFFECT] reads").unwrap_err().contains("one of"));
}
