use super::*;

#[test]
fn the_contents_are_its_numbered_links() {
    let id = "6b122cbadce9a7da88599813";
    let text = format!(
        "Intro [[Not this]].\n\n## Parts\n\n1. [[JASS: types|Types]] — words\n2. [Operators](https://warraft.org/post/{id}) and [[Later]]\n3. no link\n2) not an item (the page's lists: `1.`)  [[Not either]]\n- [[A bullet]]\n  10. [[ Nested#Heading ]]\n4. [[#Own heading]]\n"
    );
    assert_eq!(
        contents(&text),
        [Item::Title("JASS: types".into()), Item::Id(ObjectId::parse_str(id).unwrap()), Item::Title("Nested".into())]
    );
}

#[test]
fn a_sidebar_is_its_list_links_and_groups() {
    let id = "6b122cbadce9a7da88599813";
    let text = format!("<title>Book</title>\nIntro.\n<sidebar>\n- [[Start]]\n  - [Child](/post/{id})\n    - [[Grandchild|Its words]]\n- Old versions\n  - [[One]]\n</sidebar>\n1. [[Not this]]\n");
    let s = sidebar(&text).unwrap();
    let got: Vec<(&str, usize, Option<&Item>)> = s.iter().map(|e| (e.label.as_str(), e.depth, e.link.as_ref())).collect();
    let oid = Item::Id(ObjectId::parse_str(id).unwrap());
    assert_eq!(
        got,
        [
            ("Start", 0, Some(&Item::Title("Start".into()))),
            ("Child", 1, Some(&oid)),
            ("Its words", 2, Some(&Item::Title("Grandchild".into()))),
            ("Old versions", 0, None),
            ("One", 1, Some(&Item::Title("One".into()))),
        ]
    );
    assert!(sidebar("1. [[A]]").is_none());
}

#[test]
fn items_nest_under_the_last_shallower() {
    let v = |n: &str| json!({ "label": n, "children": [] });
    let t = nest(vec![(0, v("a")), (1, v("b")), (2, v("c")), (1, v("d")), (0, v("e")), (3, v("f"))]);
    let names = |t: &[Value]| t.iter().map(|x| x["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&t), ["a", "e"]);
    assert_eq!(names(t[0]["children"].as_array().unwrap()), ["b", "d"]);
    assert_eq!(names(t[0]["children"][0]["children"].as_array().unwrap()), ["c"]);
    assert_eq!(names(t[1]["children"].as_array().unwrap()), ["f"]);
    let mut o = Vec::new();
    let tree = vec![json!({ "id": "1", "title": "A", "children": [{ "id": "2", "title": "B", "children": [] }, { "id": "1", "title": "A", "children": [] }] }), json!({ "id": null, "children": [{ "id": "3", "title": "C", "children": [] }] })];
    order(&tree, &mut o);
    assert_eq!(o.iter().map(|(i, _)| i.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
}
