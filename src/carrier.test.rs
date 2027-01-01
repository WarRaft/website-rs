use super::*;

#[test]
fn links_read() {
    let id = "6b36fb0194c36e6a1fe39f2c";
    let post = |n| Some(Which::Post(ObjectId::parse_str(id).unwrap(), n));
    let a = read(&format!("https://warraft.org/post/{id}?look=3&at=Hand+Left&seq=12#x")).unwrap();
    assert_eq!((a.model, a.at.as_deref(), a.seq), (post(Some(3)), Some("hand left"), Some(12)));
    assert_eq!(read(id).unwrap().model, post(None));
    assert_eq!(read(&format!("{id}.2")).unwrap().model, post(Some(2)));
    // The villager, but where and doing what.
    let a = read("?at=hand left&seq=33").unwrap();
    assert_eq!((a.model, a.at.as_deref(), a.seq), (None, Some("hand left"), Some(33)));
    assert_eq!(read("").unwrap(), Asked::default());
    let key = "a".repeat(64);
    assert_eq!(read(&format!("/model/{key}")).unwrap().model, Some(Which::Key(key)));
    assert!(matches!(read("units\\human\\Footman\\Footman.mdx").unwrap().model, Some(Which::Key(_))));
    // An attachment's page as picked there: what it's on.
    let a = read(&format!("https://warraft.org/post/{}?look=4&on={id}.2&at=hand+left&seq=7", "b".repeat(24))).unwrap();
    assert_eq!((&a.model, a.seq), (&post(Some(2)), Some(7)));
    assert_eq!(a.text(), format!("{id}.2?at=hand+left&seq=7"));
    assert_eq!(read(&a.text()), Some(a));
    assert_eq!(read("").unwrap().text(), "");
    // What's worn: the looks' numbers; nothing; not a number: left out.
    let a = read(&format!("?seq=3&wear=0,12,{id}.4,x,")).unwrap();
    assert_eq!(a.wear, Some(vec!["0".into(), "12".into(), format!("{id}.4")]));
    assert_eq!(read(&a.text()), Some(a));
    let none = read("?wear=none").unwrap();
    assert_eq!((none.wear.clone(), none.text().as_str()), (Some(vec![]), "?wear=none"));
    // Another site's: no model of ours.
    assert_eq!(read("https://www.hiveworkshop.com/threads/villager.64141/"), None);
}

#[test]
fn points_by_their_words() {
    let names: Vec<String> = ["Hand Left Ref ", "Hand Right Ref ", "Head - Ref", "Weapon Ref", "Hand Right Alternate Ref"].map(String::from).into();
    let of = |s: &str| point(&names, s);
    assert_eq!((of("hand left"), of("Hand Right"), of("head"), of("weapon"), of("right alternate hand")), (Some(0), Some(1), Some(2), Some(3), Some(4)));
    assert_eq!((of("chest"), of("")), (None, None));
}
