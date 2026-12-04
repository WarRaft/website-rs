use super::*;

fn picture(w: u32, h: u32) -> image::RgbaImage {
    image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 37 % 256) as u8, (y * 53 % 256) as u8, ((x ^ y) * 11 % 256) as u8, 255]))
}

fn encode(img: &image::RgbaImage, f: image::ImageFormat) -> Vec<u8> {
    let mut out = Vec::new();
    let img = if f == image::ImageFormat::Jpeg { image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(img.clone()).to_rgb8()) } else { image::DynamicImage::ImageRgba8(img.clone()) };
    img.write_to(&mut std::io::Cursor::new(&mut out), f).unwrap();
    out
}

fn pixels_of(b: &[u8]) -> image::RgbaImage {
    image::load_from_memory(b).unwrap().to_rgba8()
}

fn crc(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

#[test]
fn the_same_picture_one_key() {
    let img = picture(40, 30);
    let a = keep(&encode(&img, image::ImageFormat::Png)).unwrap();
    let b = keep(&encode(&img, image::ImageFormat::WebP)).unwrap();
    assert_eq!(a.key, b.key);
    assert_eq!(pixels_of(&a.bytes), img);
    // The same bytes, another shape: another.
    let turned = image::RgbaImage::from_raw(30, 40, img.as_raw().clone()).unwrap();
    assert_ne!(keep(&encode(&turned, image::ImageFormat::Png)).unwrap().key, a.key);
}

#[test]
fn a_jpeg_stays_a_jpeg_without_its_exif() {
    // A photo's noise: lossless WebP of it is bigger than the JPEG.
    let mut n = 1u32;
    let img = image::RgbaImage::from_fn(256, 256, |_, _| {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12345);
        image::Rgba([(n >> 8) as u8, (n >> 16) as u8, (n >> 24) as u8, 255])
    });
    let plain = encode(&img, image::ImageFormat::Jpeg);
    // EXIF (APP1) and a comment put in after SOI.
    let mut sent = plain[..2].to_vec();
    let exif = b"Exif\0\0GPS secret";
    sent.extend_from_slice(&[0xFF, 0xE1]);
    sent.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    sent.extend_from_slice(exif);
    sent.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x05, b'h', b'i', b'!']);
    sent.extend_from_slice(&plain[2..]);
    let k = keep(&sent).unwrap();
    assert_eq!(k.kind, "image/jpeg");
    assert_eq!(k.bytes, plain);
    assert!(!k.bytes.windows(6).any(|w| w == b"secret"));
    assert_eq!(pixels_of(&k.bytes), pixels_of(&sent));
}

#[test]
fn a_png_without_its_text() {
    let img = picture(64, 64);
    let plain = encode(&img, image::ImageFormat::Png);
    // A tEXt chunk before IEND (its CRC right: the decoder checks).
    let iend = plain.len() - 12;
    let data = b"Comment\0secret";
    let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(data);
    chunk.extend_from_slice(&crc(&chunk[4..]).to_be_bytes());
    let sent = [&plain[..iend], &chunk, &plain[iend..]].concat();
    assert_eq!(png(&sent).unwrap(), plain);
    let k = keep(&sent).unwrap();
    assert!(!k.bytes.windows(6).any(|w| w == b"secret"));
    assert_eq!(pixels_of(&k.bytes), img);
}

#[test]
fn a_webp_without_its_exif() {
    let img = picture(16, 16);
    let simple = encode(&img, image::ImageFormat::WebP);
    // Made extended: VP8X with the EXIF flag, the image, an EXIF chunk.
    let mut vp8x = b"VP8X".to_vec();
    vp8x.extend_from_slice(&10u32.to_le_bytes());
    vp8x.push(0x08 | 0x10);
    vp8x.extend_from_slice(&[0, 0, 0]);
    vp8x.extend_from_slice(&15u32.to_le_bytes()[..3]);
    vp8x.extend_from_slice(&15u32.to_le_bytes()[..3]);
    let mut exif = b"EXIF".to_vec();
    exif.extend_from_slice(&6u32.to_le_bytes());
    exif.extend_from_slice(b"secret");
    let body = [&vp8x[..], &simple[12..], &exif].concat();
    let mut sent = b"RIFF".to_vec();
    sent.extend_from_slice(&(4 + body.len() as u32).to_le_bytes());
    sent.extend_from_slice(b"WEBP");
    sent.extend_from_slice(&body);
    let own = webp_own(&sent).unwrap();
    assert!(!own.windows(6).any(|w| w == b"secret"));
    assert_eq!(own[20] & 0x08, 0);
    assert_eq!(pixels_of(&own), img);
}
