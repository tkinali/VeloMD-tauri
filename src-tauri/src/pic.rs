//! Pictures of a document: where an address points, what the bytes are, and what they become
//! (a bitmap or an SVG for the screen; pixels for the PDF).

use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

/// Where a picture lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    Web(String),
}

/// The place `url` (as written in the document) points to. `base`: the folder of the document.
/// `None` for what is not loaded (`data:` addresses, a relative address of an unsaved document).
pub fn classify(url: &str, base: Option<&Path>) -> Option<Source> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(Source::Web(url.to_owned()));
    }
    if lower.starts_with("data:") {
        return None;
    }
    let decoded = url.split(['?', '#']).next()?.replace("%20", " ");
    let raw = decoded.strip_prefix("file://").unwrap_or(&decoded);
    // file:///C:/dir/a.png: the slash before the drive letter is part of the URL, not of the path
    #[cfg(windows)]
    let raw = match raw.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => &raw[1..],
        _ => raw,
    };
    let p = PathBuf::from(raw);
    if p.is_absolute() { Some(Source::File(p)) } else { base.map(|b| Source::File(b.join(p))) }
}

/// Is this an SVG document?
pub fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(head);
    text.trim_start_matches('\u{feff}').contains("<svg")
}

/// Blocking: the bytes of a picture.
pub fn read(source: &Source) -> Result<Vec<u8>, String> {
    match source {
        Source::File(path) => {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            if bytes.len() as u64 > crate::net::MAX_BYTES * 3 {
                return Err("too big".to_owned());
            }
            Ok(bytes)
        }
        Source::Web(url) => crate::net::fetch(url),
    }
}

/// The installed fonts, loaded once (SVG text, the PDF and the font lists all use this).
pub(crate) fn fonts() -> Arc<resvg::usvg::fontdb::Database> {
    static DB: OnceLock<Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

/// An SVG as straight RGBA pixels at `scale` times its size (for the PDF): `(width, height, data)`.
pub fn rasterize_svg(bytes: &[u8], scale: f32) -> Option<(u32, u32, Vec<u8>)> {
    let opt = resvg::usvg::Options { fontdb: fonts(), ..Default::default() };
    let tree = resvg::usvg::Tree::from_data(bytes, &opt).ok()?;
    let size = tree.size();
    let (w, h) = ((size.width() * scale).ceil().max(1.0) as u32, (size.height() * scale).ceil().max(1.0) as u32);
    if w > 4000 || h > 4000 {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia keeps premultiplied alpha; PDF images want straight alpha.
    let mut data = pixmap.take();
    for px in data.chunks_exact_mut(4) {
        let a = u32::from(px[3]);
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some((w, h, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#ff0000"/></svg>"##;

    #[test]
    fn addresses_are_told_apart() {
        let base = Path::new("/doc");
        assert_eq!(classify("https://x.io/a.svg?b=1", Some(base)), Some(Source::Web("https://x.io/a.svg?b=1".into())));
        assert_eq!(classify("pics/a%20b.png", Some(base)), Some(Source::File("/doc/pics/a b.png".into())));
        // (an absolute path looks different on Windows: `/abs/a.png` has no drive there)
        let abs = if cfg!(windows) { "C:\\abs\\a.png" } else { "/abs/a.png" };
        assert_eq!(classify(abs, None), Some(Source::File(abs.into())));
        assert_eq!(classify("a.png", None), None, "no folder to start from");
        assert_eq!(classify("data:image/png;base64,AAAA", Some(base)), None);
    }

    #[test]
    fn svg_is_recognized_and_rasterized() {
        assert!(is_svg(SVG));
        assert!(is_svg(b"<?xml version=\"1.0\"?>\n<!-- c -->\n<svg width=\"1\"/>"));
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n"));
        let (w, h, px) = rasterize_svg(SVG, 2.0).expect("rasterizes");
        assert_eq!((w, h), (80, 40));
        assert_eq!(&px[..4], &[255, 0, 0, 255], "straight red, opaque");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_url_with_a_drive_letter_is_a_windows_path() {
        assert_eq!(classify("file:///C:/docs/a%20b.png", None), Some(Source::File("C:/docs/a b.png".into())));
    }
}
