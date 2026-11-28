//! A code block cut into colored pieces, line by line (for the PDF).

use std::sync::Arc;

use crate::syntax::{self, Group, Lang};

const MAX_HIGHLIGHT_BYTES: usize = 128 * 1024;

#[derive(Debug, Default, PartialEq)]
pub struct Highlighted {
    pub lines: Vec<Vec<(String, Option<Group>)>>,
}

impl Highlighted {
    /// `None` when the language is unknown, the text too big, or the grammar failed.
    pub fn new(lang: Lang, text: &str) -> Option<Highlighted> {
        if text.len() > MAX_HIGHLIGHT_BYTES {
            return None;
        }
        let (_, spans) = syntax::highlight(lang, None, Arc::new(text.to_owned()))?;
        let lines = text
            .split('\n')
            .enumerate()
            .map(|(i, line)| {
                let mut segs: Vec<(String, Option<Group>)> = Vec::new();
                let mut at = 0usize;
                for sp in spans.line(i) {
                    let (s, e) = (sp.start as usize, (sp.end as usize).min(line.len()));
                    if s < at || s >= e || !line.is_char_boundary(s) || !line.is_char_boundary(e) {
                        continue;
                    }
                    if s > at {
                        segs.push((line[at..s].to_owned(), None));
                    }
                    segs.push((line[s..e].to_owned(), Some(sp.group)));
                    at = e;
                }
                if at < line.len() {
                    segs.push((line[at..].to_owned(), None));
                }
                if segs.is_empty() {
                    segs.push((String::new(), None));
                }
                segs
            })
            .collect();
        Some(Highlighted { lines })
    }
}
