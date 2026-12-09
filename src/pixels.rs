//! An image kept as pixels (`X-As: pixels`, files.rs): its worth is
//! what it shows. Known by what it shows (the SHA-256 of `pixels1`, its
//! width, height and RGBA, turned as its EXIF says: as a browser shows
//! it), kept as the smaller of two files that show exactly that: the one
//! sent with nothing but the picture (a JPEG without its EXIF, XMP, IPTC,
//! comments; a PNG without its text and time; a WebP without its EXIF and
//! XMP: the colour profile kept), or lossless WebP. A JPEG photo stays a
//! JPEG (lossless WebP of its pixels is several times bigger: its noise
//! kept exactly); a screenshot, a minimap mostly WebP. Never encoded with
//! loss: the same pixels, the same file, every time.

use sha2::{Digest, Sha256};

/// What's kept: its key, its bytes, their type and extension.
pub struct Kept {
    pub key: String,
    pub bytes: Vec<u8>,
    pub kind: &'static str,
    pub ext: &'static str,
}

/// The image `bytes` as pixels. At most 8192 px a side, 512 MB decoded;
/// of an animation its first frame.
pub fn keep(bytes: &[u8]) -> Result<Kept, String> {
    use image::ImageDecoder;
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = r.format();
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(8192);
    lim.max_image_height = Some(8192);
    lim.max_alloc = Some(512 * 1024 * 1024);
    r.limits(lim);
    let mut decoder = r.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    img.apply_orientation(orientation);
    let rgba = img.to_rgba8();

    let mut hash = Sha256::new();
    hash.update(b"pixels1");
    hash.update(rgba.width().to_le_bytes());
    hash.update(rgba.height().to_le_bytes());
    hash.update(rgba.as_raw());
    let key: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();

    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp).encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    let mut best = Kept { key: key.clone(), bytes: webp, kind: "image/webp", ext: "webp" };

    // The one sent, its picture only: shown turned as it is (no EXIF to
    // turn it), and not an animation (its pixels the first frame's).
    if orientation == image::metadata::Orientation::NoTransforms {
        let own = match format {
            Some(image::ImageFormat::Jpeg) => jpeg(bytes).map(|b| (b, "image/jpeg", "jpg")),
            Some(image::ImageFormat::Png) => png(bytes).map(|b| (b, "image/png", "png")),
            Some(image::ImageFormat::WebP) => webp_own(bytes).map(|b| (b, "image/webp", "webp")),
            _ => None,
        };
        if let Some((b, kind, ext)) = own
            && b.len() < best.bytes.len()
        {
            best = Kept { key, bytes: b, kind, ext };
        }
    }
    Ok(best)
}

/// A picture made here (a map's preview out of its file ...): known by its
/// pixels, kept as lossless WebP.
pub fn keep_rgba(rgba: &image::RgbaImage) -> Result<Kept, String> {
    let mut hash = Sha256::new();
    hash.update(b"pixels1");
    hash.update(rgba.width().to_le_bytes());
    hash.update(rgba.height().to_le_bytes());
    hash.update(rgba.as_raw());
    let key: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp).encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(Kept { key, bytes: webp, kind: "image/webp", ext: "webp" })
}

/// A JPEG's segments but those of nothing seen: APP0 (JFIF), APP2's ICC
/// profile and APP14 (Adobe: how its colours are read) kept; EXIF and XMP
/// (APP1), IPTC (APP13), the other APPs and comments gone. None: not read.
pub fn jpeg(b: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut out = vec![0xFF, 0xD8];
    let mut at = 2;
    loop {
        if *b.get(at)? != 0xFF {
            return None;
        }
        while *b.get(at + 1)? == 0xFF {
            at += 1;
        }
        let m = b[at + 1];
        // The scan: the rest is the picture.
        if m == 0xDA {
            out.extend_from_slice(&b[at..]);
            return Some(out);
        }
        if m == 0x01 || (0xD0..=0xD7).contains(&m) {
            out.extend_from_slice(&b[at..at + 2]);
            at += 2;
            continue;
        }
        let len = u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) as usize;
        let end = at + 2 + len;
        let seg = b.get(at..end)?;
        let keep = match m {
            0xE0 | 0xEE => true,
            0xE2 => seg.get(4..16) == Some(b"ICC_PROFILE\0"),
            0xE1 | 0xE3..=0xED | 0xEF | 0xFE => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(seg);
        }
        at = end;
    }
}

/// A PNG's chunks of the picture (and how its colours are read); text,
/// time, EXIF and the rest gone. None: not read, an animation (APNG), a
/// critical chunk not known.
pub fn png(b: &[u8]) -> Option<Vec<u8>> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !b.starts_with(SIG) {
        return None;
    }
    let mut out = SIG.to_vec();
    let mut at = SIG.len();
    while at < b.len() {
        let len = u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
        let kind = b.get(at + 4..at + 8)?;
        let end = at + 12 + len;
        let chunk = b.get(at..end)?;
        match kind {
            b"IHDR" | b"PLTE" | b"IDAT" | b"IEND" | b"tRNS" | b"gAMA" | b"cHRM" | b"sRGB" | b"iCCP" | b"sBIT" => out.extend_from_slice(chunk),
            b"acTL" => return None,
            k if k[0].is_ascii_uppercase() => return None,
            _ => {}
        }
        at = end;
        if kind == b"IEND" {
            return Some(out);
        }
    }
    None
}

/// A WebP without its EXIF and XMP (its colour profile and alpha kept).
/// None: not read, an animation.
pub fn webp_own(b: &[u8]) -> Option<Vec<u8>> {
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WEBP" {
        return None;
    }
    let mut chunks = Vec::new();
    let mut at = 12;
    while at + 8 <= b.len() {
        let size = u32::from_le_bytes(b.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let end = at + 8 + size + (size & 1);
        let fourcc: &[u8] = &b[at..at + 4];
        let mut chunk = b.get(at..end.min(b.len()))?.to_vec();
        match fourcc {
            b"VP8X" => {
                let flags = *chunk.get(8)?;
                if flags & 0x02 != 0 {
                    return None;
                }
                // No EXIF, no XMP now.
                chunk[8] = flags & !(0x08 | 0x04);
                chunks.push(chunk);
            }
            b"VP8 " | b"VP8L" | b"ALPH" | b"ICCP" => chunks.push(chunk),
            b"ANIM" | b"ANMF" => return None,
            _ => {}
        }
        at = end;
    }
    let body: Vec<u8> = chunks.concat();
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(4 + body.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Some(out)
}

#[cfg(test)]
#[path = "pixels.test.rs"]
mod tests;
