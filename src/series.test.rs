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
