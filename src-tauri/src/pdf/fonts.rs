//! The fonts of the PDF: found in the font database of the system (the same code on Linux, Windows and
//! macOS), measured with ttf-parser, embedded by krilla.
//!
//! The faces must be static (a variable font cannot be embedded as is) and must have the
//! Turkish letters. A few extra faces are kept for characters the main ones lack (arrows,
//! check marks, ...).

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use krilla::text::Font;
use resvg::usvg::fontdb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Body,
    Bold,
    Italic,
    BoldItalic,
    Mono,
    MonoBold,
}

struct Face {
    font: Font,
    data: Arc<Vec<u8>>,
    index: u32,
    /// Advance in em for each character looked up so far (`None`: the face has no such glyph).
    cache: RefCell<HashMap<char, Option<f32>>>,
}

impl Face {
    /// `None` for a variable font (it cannot be embedded as it is) or data that is not a font.
    fn from_data(data: Vec<u8>, index: u32) -> Option<Face> {
        if ttf_parser::Face::parse(&data, index).ok()?.is_variable() {
            return None;
        }
        let data = Arc::new(data);
        let font = Font::new(data.clone().into(), index)?;
        Some(Face { font, data, index, cache: RefCell::default() })
    }

    /// Advance of `c` in em, or `None` if this face cannot draw it.
    fn advance(&self, c: char) -> Option<f32> {
        if let Some(v) = self.cache.borrow().get(&c) {
            return *v;
        }
        let v = ttf_parser::Face::parse(&self.data, self.index).ok().and_then(|f| {
            let gid = f.glyph_index(c)?;
            let upm = f32::from(f.units_per_em()).max(1.0);
            Some(f32::from(f.glyph_hor_advance(gid).unwrap_or(0)) / upm)
        });
        self.cache.borrow_mut().insert(c, v);
        v
    }

    fn covers(&self, text: &str) -> bool {
        text.chars().all(|c| self.advance(c).is_some())
    }
}

pub struct Fonts {
    faces: Vec<Face>,
    slots: [usize; 6],
    fallbacks: Vec<usize>,
}

/// The static face of `family` in the asked weight and slant, if the system has it. (A family that
/// is not installed is simply not found; nothing quietly stands in for it.)
fn find(family: &str, bold: bool, italic: bool) -> Option<Face> {
    let db = crate::pic::fonts();
    let want = family.to_lowercase();
    let target = if bold { 700i32 } else { 400 };
    let mut candidates: Vec<&fontdb::FaceInfo> = db
        .faces()
        .filter(|f| f.families.iter().any(|(n, _)| n.to_lowercase() == want))
        .filter(|f| matches!(f.style, fontdb::Style::Italic | fontdb::Style::Oblique) == italic)
        .filter(|f| f.stretch == fontdb::Stretch::Normal)
        .filter(|f| if bold { f.weight.0 >= 600 } else { (350..=450).contains(&f.weight.0) })
        .collect();
    candidates.sort_by_key(|f| (i32::from(f.weight.0) - target).abs());
    // (a family often has a variable and a static file: the first one that can be embedded wins)
    candidates.into_iter().find_map(|f| db.with_face_data(f.id, |data, index| Face::from_data(data.to_vec(), index)).flatten())
}

const BODY_FAMILIES: &[&str] = &[
    "Noto Sans", "DejaVu Sans", "Liberation Sans", "Open Sans", "Roboto", "Fira Sans", "Ubuntu", "Cantarell",
    // Windows and macOS
    "Segoe UI", "Arial", "Helvetica Neue", "Helvetica", "Tahoma", "Verdana",
];
const MONO_FAMILIES: &[&str] = &[
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Liberation Mono",
    "JetBrains Mono",
    "Fira Mono",
    "Ubuntu Mono",
    "Source Code Pro",
    // Windows and macOS
    "Cascadia Mono",
    "Consolas",
    "Menlo",
    "Monaco",
    "Courier New",
];
const FALLBACK_FAMILIES: &[&str] =
    &["DejaVu Sans", "Noto Sans Symbols2", "Noto Sans Symbols", "Noto Sans Math", "FreeSans", "Symbola", "Segoe UI Symbol", "Arial Unicode MS", "Apple Symbols"];

/// Letters a Turkish document needs.
const TURKISH: &str = "\u{011F}\u{015F}\u{0131}\u{0130}\u{00E7}\u{00F6}\u{00FC}\u{011E}\u{015E}\u{00C7}\u{00D6}\u{00DC}";

impl Fonts {
    pub fn load(body: Option<&str>, mono: Option<&str>) -> Result<Fonts, String> {
        let mut faces: Vec<Face> = Vec::new();
        let mut add = |f: Face| {
            faces.push(f);
            faces.len() - 1
        };

        let body_candidates: Vec<&str> = body.into_iter().chain(BODY_FAMILIES.iter().copied()).collect();
        let mut regular = None;
        for fam in body_candidates {
            if let Some(f) = find(fam, false, false).filter(|f| f.covers(TURKISH)) {
                regular = Some((fam, f));
                break;
            }
        }
        let (fam, regular) = regular.ok_or("no usable font found (install DejaVu Sans, Noto Sans or Liberation Sans; on Windows and macOS Arial must be present)")?;
        let r = add(regular);
        let b = find(fam, true, false).map(&mut add).unwrap_or(r);
        let i = find(fam, false, true).map(&mut add).unwrap_or(r);
        let bi = find(fam, true, true).map(&mut add).unwrap_or(b);

        let mono_candidates: Vec<&str> = mono.into_iter().chain(MONO_FAMILIES.iter().copied()).collect();
        let mut mono_regular = None;
        for fam in mono_candidates {
            if let Some(f) = find(fam, false, false).filter(|f| f.covers(TURKISH)) {
                mono_regular = Some((fam, f));
                break;
            }
        }
        let (m, mb) = match mono_regular {
            Some((fam, f)) => {
                let m = add(f);
                let mb = find(fam, true, false).map(&mut add).unwrap_or(m);
                (m, mb)
            }
            None => (r, b),
        };

        let mut fallbacks = Vec::new();
        for fam in FALLBACK_FAMILIES {
            if let Some(f) = find(fam, false, false) {
                fallbacks.push(add(f));
            }
            if fallbacks.len() >= 3 {
                break;
            }
        }
        Ok(Fonts { faces, slots: [r, b, i, bi, m, mb], fallbacks })
    }

    fn primary(&self, slot: Slot) -> usize {
        self.slots[slot as usize]
    }

    /// The face that draws `c`: the slot's own, or the first fallback that has it.
    fn pick(&self, primary: usize, c: char) -> usize {
        if self.faces[primary].advance(c).is_some() {
            return primary;
        }
        self.fallbacks.iter().copied().find(|&f| self.faces[f].advance(c).is_some()).unwrap_or(primary)
    }

    pub fn width(&self, text: &str, slot: Slot, size: f32) -> f32 {
        let primary = self.primary(slot);
        text.chars()
            .map(|c| {
                let f = self.pick(primary, c);
                self.faces[f].advance(c).unwrap_or(0.5) * size
            })
            .sum()
    }

    pub fn width_in(&self, text: &str, face: usize, size: f32) -> f32 {
        text.chars().map(|c| self.faces[face].advance(c).unwrap_or(0.5) * size).sum()
    }

    /// `text` cut into pieces that each have one face.
    pub fn segments(&self, text: &str, slot: Slot) -> Vec<(usize, String)> {
        let primary = self.primary(slot);
        let mut out: Vec<(usize, String)> = Vec::new();
        for c in text.chars() {
            let f = self.pick(primary, c);
            match out.last_mut() {
                Some((face, s)) if *face == f => s.push(c),
                _ => out.push((f, c.to_string())),
            }
        }
        out
    }

    pub fn font(&self, face: usize) -> Font {
        self.faces[face].font.clone()
    }
}
