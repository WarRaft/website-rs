use super::*;

#[test]
fn ids_are_short_and_youtubes() {
    let ids: Vec<String> = (0..1000).map(|_| new_id()).collect();
    assert!(ids.iter().all(|i| is_id(i)));
    let mut seen = ids.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), ids.len());
    // Every kind of character comes.
    let all: String = ids.concat();
    assert!(all.bytes().any(|c| c.is_ascii_uppercase()) && all.bytes().any(|c| c.is_ascii_lowercase()) && all.bytes().any(|c| c.is_ascii_digit()));
    assert!(!is_id("6b11361c718b63299981af00") && !is_id("abc/def_ghi") && !is_id("short"));
}

#[test]
fn pixels_key_is_what_it_shows() {
    let dir = std::env::temp_dir().join(format!("pixels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = image::RgbaImage::from_fn(3, 2, |x, y| image::Rgba([x as u8 * 80, y as u8 * 120, 7, 255]));
    let (png, webp) = (dir.join("a"), dir.join("b"));
    img.save_with_format(&png, image::ImageFormat::Png).unwrap();
    let mut w = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut w).encode(img.as_raw(), 3, 2, image::ExtendedColorType::Rgba8).unwrap();
    std::fs::write(&webp, &w).unwrap();
    let (k1, kept) = as_pixels(&png).unwrap();
    let (k2, _) = as_pixels(&webp).unwrap();
    // The same picture in two formats: one.
    assert_eq!(k1, k2);
    // What's kept shows the same.
    assert_eq!(image::load_from_memory(&kept).unwrap().to_rgba8(), img);
    // The same bytes, another shape: another.
    let turned = image::RgbaImage::from_raw(2, 3, img.as_raw().clone()).unwrap();
    turned.save_with_format(&png, image::ImageFormat::Png).unwrap();
    assert_ne!(as_pixels(&png).unwrap().0, k1);
    std::fs::remove_dir_all(&dir).unwrap();
}
