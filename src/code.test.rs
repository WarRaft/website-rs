use super::*;

#[test]
fn a_blocks_syntax() {
    let text = "Intro\n\n```jass\nfunction main takes nothing returns nothing\n    call TimerStart(CreateTimer(), 1. false, function F)\nendfunction\n```\n";
    let p = problems(text);
    assert_eq!(p.len(), 1, "{p:?}");
    assert_eq!(p[0].line, 5);
}

#[test]
fn pieces_of_a_function_are_fine() {
    let text = "```jass\nloop\n    exitwhen i > 9\n    set i = i + 1\nendloop\n```\n\n```jass\nglobals\n    integer a = 1\nendglobals\n```\n\n```jass\nnative ExecuteFunc takes string funcName returns nothing\n```";
    assert_eq!(problems(text), []);
}

#[test]
fn in_a_quote_and_other_languages_not() {
    let text = "> [!TIP] Extended\n> ```jass\n> if a then\n>     call F(\n> endif\n> ```\n\n```lua\nlocal x = (\n```\n```jass\nnot closed";
    let p = problems(text);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!((3..=5).contains(&p[0].line), "{p:?}");
}
