//! The asset store (README "Asset store"): what posts say of the game's
//! files they replace (`<gamepath>`, kept as keys), and, next, the
//! assets themselves.

/// A path's key: its kind, `:`, the path without its extension, `\\`,
/// lowercase (the game's names have no case): `t:units\\orc\\x` for
/// `Units/Orc/X.blp`. Kinds by the extension: `t` textures (.blp .tga
/// .dds), `m` models (.mdx .mdl). Found by the path alone, any of a
/// kind's formats; the assets layer reads extensions strictly all the
/// same (this is for finding).
pub fn path_key(path: &str) -> Result<String, String> {
    let p = path.trim().replace('/', "\\").to_ascii_lowercase();
    let (stem, ext) = match p.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !s.ends_with('\\') && !e.contains('\\') => (s, e),
        _ => return Err(format!("<gamepath>{path}: a file's path with its extension (.blp, .mdx ...)")),
    };
    let kind = match ext {
        "blp" | "tga" | "dds" => "t",
        "mdx" | "mdl" => "m",
        _ => return Err(format!("<gamepath>{path}: a texture (.blp .tga .dds) or a model (.mdx .mdl)")),
    };
    Ok(format!("{kind}:{}", stem.trim_start_matches('\\')))
}

#[cfg(test)]
#[path = "assets.test.rs"]
mod tests;
