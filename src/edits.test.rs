use super::*;

#[test]
fn an_edit_element() {
    let id = "6b122d97c7a4cf025156b45f";
    assert_eq!(target(&format!("{id} 3")), Some((ObjectId::parse_str(id).unwrap(), 3)));
    assert_eq!(target(id), None);
    assert_eq!(proposed(&format!("<edit>{id} 3</edit>\n<title>T</title>\ntext")), "<title>T</title>\ntext");
}
