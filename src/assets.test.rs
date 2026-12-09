use super::*;

#[test]
fn keys() {
    assert_eq!(path_key("Units\\Orc\\HeroBladeMaster\\HeroBladeMaster.blp").unwrap(), "t:units\\orc\\heroblademaster\\heroblademaster");
    assert_eq!(path_key("units/orc/heroblademaster/HEROBLADEMASTER.dds").unwrap(), "t:units\\orc\\heroblademaster\\heroblademaster");
    assert_eq!(path_key(" Units\\Orc\\Grunt\\Grunt.mdl ").unwrap(), "m:units\\orc\\grunt\\grunt");
    assert_eq!(path_key("3f9a.blp").unwrap(), "t:3f9a");
    assert!(path_key("Units\\Orc\\Grunt").is_err());
    assert!(path_key("Sound\\x.wav").is_err());
    assert!(path_key("Units.x\\Grunt").is_err());
}
