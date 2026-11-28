//! "Save the preview as PDF": the document laid out on A4 pages and written with krilla.
//!
//! Always on white paper in the colors of the GitHub Light preview theme, whatever the screen
//! looks like. Text stays text (selectable, searchable): headings, paragraphs, lists, quotes,
//! tables with wrapping cells, code blocks with their syntax colors and long lines wrapped,
//! pictures, working links and a table of contents in the viewer's sidebar.
//!
//! Layout is plain greedy line breaking on glyph advances; the fonts come from the system.

mod fonts;

use std::path::PathBuf;

use krilla::{
    Document,
    action::LinkAction,
    annotation::{Annotation, LinkAnnotation, Target},
    color::rgb,
    destination::XyzDestination,
    geom::{PathBuilder, Point, Rect, Size},
    metadata::Metadata,
    num::NormalizedF32,
    outline::{Outline, OutlineNode},
    page::PageSettings,
    paint::{Fill, Stroke},
    text::TextDirection,
};

use self::fonts::{Fonts, Slot};
use crate::{
    highlighted::Highlighted,
    md::{self, Align, Block, Doc, Inline, Item, Kind, Table},
    theme::{self as preview_theme, Color, PreviewTheme},
};

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN_X: f32 = 56.0;
const MARGIN_TOP: f32 = 60.0;
const MARGIN_BOTTOM: f32 = 64.0;

const BODY: f32 = 10.5;
const CODE: f32 = 8.8;

pub struct Options {
    pub title: String,
    /// Where relative picture addresses start (the document's folder).
    pub base_dir: Option<PathBuf>,
    /// The user's preferred families (tried first).
    pub body_font: Option<String>,
    pub mono_font: Option<String>,
    /// Footer text before the page number ("Page"), already translated.
    pub language: String,
    /// The bytes of the pictures that live at web addresses (the app has fetched them already).
    pub web_images: std::collections::HashMap<String, std::sync::Arc<Vec<u8>>>,
}

type Rgb = [u8; 3];

fn rgb8(c: Color) -> Rgb {
    // Colors with transparency (inline code on the page) are blended over white paper.
    let over = |v: f32| ((v * c.a + (1.0 - c.a)) * 255.0).round().clamp(0.0, 255.0) as u8;
    [over(c.r), over(c.g), over(c.b)]
}

struct Palette {
    text: Rgb,
    heading: Rgb,
    rule: Rgb,
    link: Rgb,
    quote_text: Rgb,
    quote_bar: Rgb,
    code_bg: Rgb,
    pre_bg: Rgb,
    pre_text: Rgb,
    table_border: Rgb,
    table_head: Rgb,
    table_stripe: Rgb,
    dim: Rgb,
    theme: &'static PreviewTheme,
}

impl Palette {
    fn new() -> Self {
        let t = &preview_theme::GITHUB_LIGHT;
        Self {
            text: rgb8(t.text),
            heading: rgb8(t.heading),
            rule: rgb8(t.heading_rule),
            link: rgb8(t.link),
            quote_text: rgb8(t.quote_text),
            quote_bar: rgb8(t.quote_bar),
            code_bg: rgb8(t.code_bg),
            pre_bg: rgb8(t.pre_bg),
            pre_text: rgb8(t.pre_text),
            table_border: rgb8(t.table_border),
            table_head: rgb8(t.table_head),
            table_stripe: rgb8(t.table_stripe),
            dim: [0x8c, 0x95, 0x9f],
            theme: t,
        }
    }
}

// ---------------------------------------------------------------- drawing list

enum Op {
    Text { x: f32, y: f32, slot: Slot, size: f32, color: Rgb, text: String },
    Rect { x: f32, y: f32, w: f32, h: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>, radius: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, color: Rgb, width: f32 },
    Image { x: f32, y: f32, w: f32, h: f32, id: usize },
    Link { x: f32, y: f32, w: f32, h: f32, uri: String },
}

// ---------------------------------------------------------------- inline layout

#[derive(Clone, PartialEq)]
struct Style {
    bold: bool,
    italic: bool,
    mono: bool,
    strike: bool,
    code_bg: bool,
    size: f32,
    color: Rgb,
    link: Option<String>,
}

#[derive(Clone)]
struct Frag {
    text: String,
    style: Style,
    width: f32,
}

struct Word {
    frags: Vec<Frag>,
    width: f32,
}

enum Tok {
    Word(Word),
    Space(Style),
    Break,
}

/// A frag with its place on a line (`x` from the line's left edge).
struct Placed {
    x: f32,
    frag: Frag,
}

struct LineBox {
    items: Vec<Placed>,
    height: f32,
    size: f32,
}

struct Image {
    id: usize,
    w: f32,
    h: f32,
}

struct Heading {
    level: u8,
    text: String,
    page: usize,
    y: f32,
}

struct Cx<'a> {
    fonts: &'a Fonts,
    pal: Palette,
    opts: &'a Options,
    pages: Vec<Vec<Op>>,
    y: f32,
    images: Vec<krilla::image::Image>,
    headings: Vec<Heading>,
}

impl Cx<'_> {
    fn ops(&mut self) -> &mut Vec<Op> {
        self.pages.last_mut().expect("a page exists")
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = MARGIN_TOP;
    }

    fn bottom(&self) -> f32 {
        PAGE_H - MARGIN_BOTTOM
    }

    fn ensure(&mut self, h: f32) {
        if self.y + h > self.bottom() && self.y > MARGIN_TOP + 1.0 {
            self.new_page();
        }
    }

    fn style(&self, size: f32, color: Rgb) -> Style {
        Style { bold: false, italic: false, mono: false, strike: false, code_bg: false, size, color, link: None }
    }

    fn slot(&self, s: &Style) -> Slot {
        match (s.mono, s.bold, s.italic) {
            (true, true, _) => Slot::MonoBold,
            (true, false, _) => Slot::Mono,
            (false, true, true) => Slot::BoldItalic,
            (false, true, false) => Slot::Bold,
            (false, false, true) => Slot::Italic,
            (false, false, false) => Slot::Body,
        }
    }

    fn text_width(&self, text: &str, s: &Style) -> f32 {
        self.fonts.width(text, self.slot(s), s.size)
    }

    // ---------------------------------------------------------- tokens and lines

    fn tokens(&self, inlines: &[Inline], base: &Style) -> Vec<Tok> {
        let mut out = Vec::new();
        let mut word: Vec<Frag> = Vec::new();
        let flush = |word: &mut Vec<Frag>, out: &mut Vec<Tok>| {
            if !word.is_empty() {
                let frags = std::mem::take(word);
                let width = frags.iter().map(|f| f.width).sum();
                out.push(Tok::Word(Word { frags, width }));
            }
        };
        for i in inlines {
            match i {
                Inline::Break => {
                    flush(&mut word, &mut out);
                    out.push(Tok::Break);
                }
                Inline::Image { alt, url, .. } => {
                    let label = if alt.is_empty() { url.as_str() } else { alt.as_str() };
                    let mut s = base.clone();
                    s.italic = true;
                    s.color = self.pal.dim;
                    let text = format!("[{label}]");
                    let width = self.text_width(&text, &s);
                    word.push(Frag { text, style: s, width });
                }
                Inline::Text(run) => {
                    let mut s = base.clone();
                    s.bold |= run.bold;
                    s.italic |= run.italic;
                    s.strike |= run.strike;
                    if run.code {
                        s.mono = true;
                        s.code_bg = true;
                        s.size = base.size * 0.9;
                    }
                    if let Some(url) = &run.link {
                        s.color = self.pal.link;
                        s.link = Some(url.clone());
                    }
                    let mut cur = String::new();
                    let push = |cur: &mut String, word: &mut Vec<Frag>| {
                        if !cur.is_empty() {
                            let text = std::mem::take(cur);
                            let width = self.text_width(&text, &s);
                            word.push(Frag { text, style: s.clone(), width });
                        }
                    };
                    for ch in run.text.chars() {
                        if ch.is_whitespace() {
                            push(&mut cur, &mut word);
                            flush(&mut word, &mut out);
                            if !matches!(out.last(), Some(Tok::Space(_))) {
                                out.push(Tok::Space(s.clone()));
                            }
                        } else {
                            cur.push(ch);
                        }
                    }
                    push(&mut cur, &mut word);
                }
            }
        }
        flush(&mut word, &mut out);
        out
    }

    /// Greedy line breaking of `inlines` into `width` points.
    fn lines(&self, inlines: &[Inline], base: &Style, width: f32) -> Vec<LineBox> {
        let toks = self.tokens(inlines, base);
        let mut lines: Vec<LineBox> = Vec::new();
        let mut items: Vec<Placed> = Vec::new();
        let mut x = 0.0f32;
        let mut size = base.size;
        let mut space: Option<Style> = None;

        let line_h = |size: f32| (size * 1.5).round();
        let finish = |items: &mut Vec<Placed>, size: &mut f32, lines: &mut Vec<LineBox>, base_size: f32| {
            lines.push(LineBox { items: std::mem::take(items), height: line_h(*size), size: *size });
            *size = base_size;
        };

        for tok in toks {
            match tok {
                Tok::Space(s) => {
                    if !items.is_empty() {
                        space = Some(s);
                    }
                }
                Tok::Break => {
                    finish(&mut items, &mut size, &mut lines, base.size);
                    x = 0.0;
                    space = None;
                }
                Tok::Word(w) => {
                    let sp_w = space.as_ref().map_or(0.0, |s| self.text_width(" ", s));
                    let lead = if items.is_empty() { 0.0 } else { sp_w };
                    if !items.is_empty() && x + lead + w.width > width + 0.01 {
                        finish(&mut items, &mut size, &mut lines, base.size);
                        x = 0.0;
                    } else if let (Some(s), false) = (&space, items.is_empty()) {
                        items.push(Placed { x, frag: Frag { text: " ".into(), style: s.clone(), width: sp_w } });
                        x += sp_w;
                    }
                    space = None;
                    // A word wider than the line (a long address, a hash) is cut where it hits the edge.
                    for frag in w.frags {
                        let mut rest = frag;
                        loop {
                            if x + rest.width <= width + 0.01 || rest.text.chars().count() <= 1 {
                                size = size.max(rest.style.size);
                                x += rest.width;
                                items.push(Placed { x: x - rest.width, frag: rest });
                                break;
                            }
                            // How many characters fit?
                            let mut fit = 0usize;
                            let mut acc = 0.0f32;
                            for (n, ch) in rest.text.chars().enumerate() {
                                let cw = self.text_width(&ch.to_string(), &rest.style);
                                if x + acc + cw > width + 0.01 && (n > 0 || x > 0.0) {
                                    break;
                                }
                                acc += cw;
                                fit = n + 1;
                            }
                            if fit == 0 {
                                finish(&mut items, &mut size, &mut lines, base.size);
                                x = 0.0;
                                continue;
                            }
                            let head: String = rest.text.chars().take(fit).collect();
                            let tail: String = rest.text.chars().skip(fit).collect();
                            let hw = self.text_width(&head, &rest.style);
                            items.push(Placed { x, frag: Frag { text: head, style: rest.style.clone(), width: hw } });
                            size = size.max(rest.style.size);
                            finish(&mut items, &mut size, &mut lines, base.size);
                            x = 0.0;
                            let tw = self.text_width(&tail, &rest.style);
                            rest = Frag { text: tail, style: rest.style, width: tw };
                        }
                    }
                }
            }
        }
        if !items.is_empty() || lines.is_empty() {
            finish(&mut items, &mut size, &mut lines, base.size);
        }
        lines
    }

    /// Puts one line on the page at `(x0, self.y)`; the caller has made room.
    fn emit_line(&mut self, line: &LineBox, x0: f32) {
        let y = self.y;
        let baseline = y + (line.height - line.size * 1.17) / 2.0 + line.size * 0.92;
        // Neighbours in one style become one piece of text (and one background / underline).
        let mut i = 0;
        while i < line.items.len() {
            let first = &line.items[i];
            let mut text = first.frag.text.clone();
            let mut end = first.x + first.frag.width;
            let mut j = i + 1;
            while j < line.items.len() && line.items[j].frag.style == first.frag.style && (line.items[j].x - end).abs() < 0.05 {
                text.push_str(&line.items[j].frag.text);
                end = line.items[j].x + line.items[j].frag.width;
                j += 1;
            }
            let st = &first.frag.style;
            let x = x0 + first.x;
            let w = end - first.x;
            let slot = self.slot(st);
            if st.code_bg && !text.trim().is_empty() {
                let bg = self.pal.code_bg;
                self.ops().push(Op::Rect {
                    x: x - 1.5,
                    y: baseline - st.size * 0.98,
                    w: w + 3.0,
                    h: st.size * 1.3,
                    fill: Some(bg),
                    stroke: None,
                    radius: 2.5,
                });
            }
            self.ops().push(Op::Text { x, y: baseline, slot, size: st.size, color: st.color, text });
            if st.link.is_some() {
                self.ops().push(Op::Line { x1: x, y1: baseline + 1.4, x2: x + w, y2: baseline + 1.4, color: st.color, width: 0.6 });
            }
            if st.strike {
                self.ops().push(Op::Line { x1: x, y1: baseline - st.size * 0.3, x2: x + w, y2: baseline - st.size * 0.3, color: st.color, width: 0.7 });
            }
            if let Some(uri) = &st.link {
                let uri = uri.clone();
                self.ops().push(Op::Link { x, y: baseline - st.size * 0.95, w, h: st.size * 1.25, uri });
            }
            i = j;
        }
        self.y += line.height;
    }

    /// Lays out a run of inlines as a paragraph at `(x0, width)` across page breaks.
    fn paragraph(&mut self, inlines: &[Inline], base: &Style, x0: f32, width: f32) {
        let lines = self.lines(inlines, base, width);
        for line in &lines {
            self.ensure(line.height);
            self.emit_line(line, x0);
        }
    }

    // --------------------------------------------------------------- blocks

    fn blocks(&mut self, blocks: &[Block], x0: f32, width: f32, color: Rgb, gap: f32) {
        for (n, b) in blocks.iter().enumerate() {
            if n > 0 && self.y > MARGIN_TOP + 0.5 {
                self.y += gap;
            }
            self.block(b, x0, width, color, n == 0);
        }
    }

    fn block(&mut self, b: &Block, x0: f32, width: f32, color: Rgb, first: bool) {
        match &b.kind {
            Kind::Heading { level, text } => self.heading(*level, text, x0, width, first),
            Kind::Paragraph(inlines) => {
                if let Some(images) = only_images(inlines) {
                    for (url, alt) in images {
                        self.picture(url, alt, x0, width);
                    }
                } else {
                    let base = self.style(BODY, color);
                    self.paragraph(inlines, &base, x0, width);
                }
            }
            Kind::Code { lang, text } => self.code(lang, text, x0, width),
            Kind::Quote(inner) => {
                let (page, y0) = (self.pages.len() - 1, self.y);
                let bar = self.pal.quote_bar;
                let dim = self.pal.quote_text;
                let mark = self.ops().len();
                self.blocks(inner, x0 + 14.0, width - 14.0, dim, 6.0);
                self.bar(page, mark, y0, x0, bar);
            }
            Kind::List { start, items } => {
                for (n, item) in items.iter().enumerate() {
                    if n > 0 {
                        self.y += 3.0;
                    }
                    self.item(item, start.map(|s| s + n as u64), x0, width, color);
                }
            }
            Kind::Table(t) => self.table(t, x0, width),
            Kind::Rule => {
                self.ensure(14.0);
                let y = self.y + 7.0;
                let c = self.pal.rule;
                self.ops().push(Op::Line { x1: x0, y1: y, x2: x0 + width, y2: y, color: c, width: 1.2 });
                self.y += 14.0;
            }
        }
    }

    fn heading(&mut self, level: u8, text: &[Inline], x0: f32, width: f32, first: bool) {
        let size = [22.0, 17.0, 13.5, 11.5, 10.5, 10.0][usize::from(level).clamp(1, 6) - 1];
        if !first && self.y > MARGIN_TOP + 0.5 {
            self.y += size * 0.55;
        }
        let mut base = self.style(size, self.pal.heading);
        base.bold = true;
        let lines = self.lines(text, &base, width);
        // A heading never ends a page: it moves with what follows.
        let need: f32 = lines.iter().map(|l| l.height).sum::<f32>() + 40.0;
        self.ensure(need);
        self.headings.push(Heading {
            level,
            text: md::plain(text),
            page: self.pages.len() - 1,
            y: self.y,
        });
        for line in &lines {
            self.emit_line(line, x0);
        }
        if level <= 2 {
            let y = self.y + 3.0;
            let c = self.pal.rule;
            self.ops().push(Op::Line { x1: x0, y1: y, x2: x0 + width, y2: y, color: c, width: 0.8 });
            self.y += 7.0;
        } else {
            self.y += 1.0;
        }
    }

    /// The vertical bar of a quote, once its end is known: one piece per page it covers.
    fn bar(&mut self, start_page: usize, _mark: usize, y0: f32, x: f32, color: Rgb) {
        let end_page = self.pages.len() - 1;
        let (top, bottom) = (MARGIN_TOP, self.bottom());
        for p in start_page..=end_page {
            let a = if p == start_page { y0 } else { top };
            let b = if p == end_page { self.y } else { bottom };
            if b > a {
                self.pages[p].push(Op::Rect { x, y: a, w: 3.0, h: b - a, fill: Some(color), stroke: None, radius: 1.0 });
            }
        }
    }

    fn item(&mut self, item: &Item, number: Option<u64>, x0: f32, width: f32, color: Rgb) {
        const INDENT: f32 = 20.0;
        self.ensure(BODY * 1.5);
        let (page, y) = (self.pages.len() - 1, self.y);
        let baseline = y + (BODY * 1.5 - BODY * 1.17) / 2.0 + BODY * 0.92;
        let base = self.style(BODY, color);
        match (item.checked, number) {
            (Some(done), _) => {
                let s = 8.5;
                let (bx, by) = (x0 + 2.0, baseline - s + 0.5);
                let c = self.pal.quote_text;
                let ops = &mut self.pages[page];
                ops.push(Op::Rect { x: bx, y: by, w: s, h: s, fill: None, stroke: Some((c, 0.9)), radius: 1.5 });
                if done {
                    let link = self.pal.link;
                    let ops = &mut self.pages[page];
                    ops.push(Op::Line { x1: bx + 1.8, y1: by + 4.4, x2: bx + 3.6, y2: by + 6.3, color: link, width: 1.3 });
                    ops.push(Op::Line { x1: bx + 3.6, y1: by + 6.3, x2: bx + 7.0, y2: by + 1.8, color: link, width: 1.3 });
                }
            }
            (None, Some(n)) => {
                let text = format!("{n}.");
                let w = self.text_width(&text, &base);
                self.pages[page].push(Op::Text { x: x0 + INDENT - 6.0 - w, y: baseline, slot: Slot::Body, size: BODY, color: self.pal.quote_text, text });
            }
            (None, None) => {
                self.pages[page].push(Op::Text { x: x0 + 6.0, y: baseline, slot: Slot::Body, size: BODY, color: self.pal.quote_text, text: "\u{2022}".into() });
            }
        }
        self.blocks(&item.blocks, x0 + INDENT, width - INDENT, color, 4.0);
    }

    fn code(&mut self, lang: &str, text: &str, x0: f32, width: f32) {
        const PAD: f32 = 8.0;
        let lh = (CODE * 1.42).round();
        let adv = self.fonts.width("M", Slot::Mono, CODE);
        let cols = (((width - 2.0 * PAD) / adv).floor() as usize).max(8);
        let colored = md::fence_lang(lang).and_then(|l| Highlighted::new(l, text));
        let light = self.pal.theme;
        let plain = self.pal.pre_text;
        // Visual lines: (text, color) pieces, wrapped at `cols` characters (at a space when there is
        // one in the last stretch of the line, in the middle of a word otherwise).
        let mut visual: Vec<Vec<(String, Rgb)>> = Vec::new();
        for (n, line) in text.split('\n').enumerate() {
            let pieces: Vec<(String, Rgb)> = match &colored {
                Some(h) => h.lines[n]
                    .iter()
                    .map(|(s, g)| (s.replace('\t', "    "), g.map_or(plain, |g| rgb8(light.syntax(g)))))
                    .collect(),
                None => vec![(line.trim_end_matches('\r').replace('\t', "    "), plain)],
            };
            let chars: Vec<(char, Rgb)> = pieces.iter().flat_map(|(s, c)| s.chars().map(move |ch| (ch, *c))).collect();
            let mut at = 0usize;
            loop {
                let rest = &chars[at..];
                if rest.len() <= cols {
                    visual.push(group(rest));
                    break;
                }
                // Cut after the last space that leaves at least a third of the line.
                let cut = rest[..cols]
                    .iter()
                    .rposition(|(c, _)| *c == ' ')
                    .filter(|&i| i >= cols / 3)
                    .map_or(cols, |i| i + 1);
                visual.push(group(&rest[..cut]));
                at += cut;
            }
        }

        self.ensure(lh * 2.0 + 2.0 * PAD);
        let pre_bg = self.pal.pre_bg;
        // Background pieces are inserted *under* the text of their page once the block is laid out.
        let mut chunks: Vec<(usize, usize, f32)> = vec![(self.pages.len() - 1, self.ops().len(), self.y)];
        self.y += PAD;
        let mut cuts: Vec<(usize, f32)> = Vec::new();
        for pieces in &visual {
            if self.y + lh + PAD > self.bottom() && self.y > MARGIN_TOP + PAD + 1.0 {
                cuts.push((self.pages.len() - 1, self.y + PAD * 0.5));
                self.new_page();
                chunks.push((self.pages.len() - 1, 0, self.y));
                self.y += PAD;
            }
            let baseline = self.y + (lh - CODE * 1.17) / 2.0 + CODE * 0.92;
            let mut x = x0 + PAD;
            for (s, c) in pieces {
                if s.is_empty() {
                    continue;
                }
                let w = self.fonts.width(s, Slot::Mono, CODE);
                self.ops().push(Op::Text { x, y: baseline, slot: Slot::Mono, size: CODE, color: *c, text: s.clone() });
                x += w;
            }
            self.y += lh;
        }
        self.y += PAD;
        // Close the chunks: each runs from its start to the cut (or to the end of the block).
        let end_page = self.pages.len() - 1;
        let mut inserts: Vec<(usize, usize, Op)> = Vec::new();
        for (k, &(page, idx, top)) in chunks.iter().enumerate() {
            let bottom = if page == end_page && k + 1 == chunks.len() { self.y } else { cuts.get(k).map_or(self.y, |c| c.1) };
            inserts.push((page, idx, Op::Rect { x: x0, y: top, w: width, h: (bottom - top).max(1.0), fill: Some(pre_bg), stroke: None, radius: 5.0 }));
        }
        for (page, idx, op) in inserts.into_iter().rev() {
            let at = idx.min(self.pages[page].len());
            self.pages[page].insert(at, op);
        }
    }

    fn table(&mut self, t: &Table, x0: f32, width: f32) {
        const PAD_X: f32 = 6.0;
        const PAD_Y: f32 = 4.5;
        let n = t.aligns.len().max(t.head.len()).max(1);
        let base = {
            let mut s = self.style(BODY * 0.95, self.pal.text);
            s.bold = false;
            s
        };
        let head_style = Style { bold: true, ..base.clone() };

        // Column widths: what each column wants on one line, squeezed to the page.
        let cell_inlines = |row: &[Vec<Inline>], i: usize| row.get(i).cloned().unwrap_or_default();
        let mut want = vec![0.0f32; n];
        let mut least = vec![0.0f32; n];
        for (r, row) in std::iter::once(&t.head).chain(&t.rows).enumerate() {
            let st = if r == 0 { &head_style } else { &base };
            for i in 0..n {
                let toks = self.tokens(&cell_inlines(row, i), st);
                let (mut line, mut longest, sp) = (0.0f32, 0.0f32, self.text_width(" ", st));
                for tk in &toks {
                    match tk {
                        Tok::Word(w) => {
                            line += w.width + sp;
                            longest = longest.max(w.width);
                        }
                        Tok::Break => {}
                        Tok::Space(_) => {}
                    }
                }
                want[i] = want[i].max(line);
                least[i] = least[i].max(longest.min(width / 3.0));
            }
        }
        let inner = width - 2.0 * PAD_X * n as f32;
        // Short columns (numbers, names, marks) keep what they want on one line; the others
        // share the rest: all of what they want if it fits, else their longest word plus a share.
        let short: Vec<bool> = want.iter().map(|w| *w <= 90.0).collect();
        let fixed: f32 = want.iter().zip(&short).filter(|(_, s)| **s).map(|(w, _)| *w).sum();
        let room = (inner - fixed).max(0.0);
        let flex_want: f32 = want.iter().zip(&short).filter(|(_, s)| !**s).map(|(w, _)| *w).sum();
        let flex_least: f32 = least.iter().zip(&short).filter(|(_, s)| !**s).map(|(w, _)| *w).sum();
        let mut col: Vec<f32> = (0..n)
            .map(|i| {
                if short[i] {
                    want[i]
                } else if flex_want <= room {
                    want[i] + (room - flex_want) * want[i] / flex_want.max(1.0)
                } else {
                    let extra: f32 = (0..n).filter(|&k| !short[k]).map(|k| (want[k] - least[k]).max(0.0)).sum::<f32>().max(1.0);
                    least[i] + (room - flex_least).max(0.0) * (want[i] - least[i]).max(0.0) / extra
                }
            })
            .collect();
        for c in &mut col {
            *c = c.max(14.0);
        }
        let scale = inner / col.iter().sum::<f32>().max(1.0);
        for c in &mut col {
            *c *= scale;
        }
        let col_w: Vec<f32> = col.iter().map(|c| c + 2.0 * PAD_X).collect();

        let border = self.pal.table_border;
        // The frame and the column lines are drawn per page: (page, top, bottom).
        let mut segs: Vec<(usize, f32, f32)> = Vec::new();
        let mut seg_top = self.y;
        let rows: Vec<(&[Vec<Inline>], bool)> =
            std::iter::once((&t.head[..], true)).chain(t.rows.iter().map(|r| (&r[..], false))).collect();
        for (r, (row, head)) in rows.iter().enumerate() {
            let st = if *head { &head_style } else { &base };
            let cells: Vec<Vec<LineBox>> =
                (0..n).map(|i| self.lines(&cell_inlines(row, i), st, col[i])).collect();
            let h = cells.iter().map(|ls| ls.iter().map(|l| l.height).sum::<f32>()).fold(0.0, f32::max) + 2.0 * PAD_Y;
            let need = if *head { h + rows.get(1).map_or(0.0, |_| 24.0) } else { h };
            if self.y + need > self.bottom() && self.y > MARGIN_TOP + 1.0 {
                segs.push((self.pages.len() - 1, seg_top, self.y));
                self.new_page();
                seg_top = self.y;
                // The header is repeated on the next page.
                if !*head {
                    self.table_row(rows[0].0, &head_style, &col, &col_w, x0, t, true, PAD_X, PAD_Y, border);
                }
            }
            let fill = if *head {
                Some(self.pal.table_head)
            } else if r % 2 == 0 {
                Some(self.pal.table_stripe)
            } else {
                None
            };
            let y = self.y;
            if let Some(f) = fill {
                self.ops().push(Op::Rect { x: x0, y, w: width, h, fill: Some(f), stroke: None, radius: 0.0 });
            }
            let mut x = x0;
            for (i, lines) in cells.iter().enumerate() {
                let align = t.aligns.get(i).copied().unwrap_or(Align::Left);
                let mut cy = y + PAD_Y;
                for line in lines {
                    let lw = line.items.last().map_or(0.0, |p| p.x + p.frag.width);
                    let dx = match align {
                        Align::Left => 0.0,
                        Align::Center => ((col[i] - lw) / 2.0).max(0.0),
                        Align::Right => (col[i] - lw).max(0.0),
                    };
                    let save = self.y;
                    self.y = cy;
                    self.emit_line(line, x + PAD_X + dx);
                    self.y = save;
                    cy += line.height;
                }
                x += col_w[i];
            }
            self.y += h;
            // The line under the row.
            let yb = self.y;
            self.ops().push(Op::Line { x1: x0, y1: yb, x2: x0 + width, y2: yb, color: border, width: 0.6 });
        }
        segs.push((self.pages.len() - 1, seg_top, self.y));
        for (page, top, bottom) in segs {
            let mut x = x0;
            for w in col_w.iter().take(n.saturating_sub(1)) {
                x += w;
                self.pages[page].push(Op::Line { x1: x, y1: top, x2: x, y2: bottom, color: border, width: 0.6 });
            }
            self.pages[page].push(Op::Rect { x: x0, y: top, w: width, h: bottom - top, fill: None, stroke: Some((border, 0.8)), radius: 0.0 });
        }
    }

    /// A row drawn again at the top of a new page (the header of a table that goes on).
    #[allow(clippy::too_many_arguments)]
    fn table_row(
        &mut self,
        row: &[Vec<Inline>],
        st: &Style,
        col: &[f32],
        col_w: &[f32],
        x0: f32,
        t: &Table,
        head: bool,
        pad_x: f32,
        pad_y: f32,
        border: Rgb,
    ) {
        let n = col.len();
        let cells: Vec<Vec<LineBox>> = (0..n).map(|i| self.lines(row.get(i).map_or(&[][..], |c| &c[..]), st, col[i])).collect();
        let h = cells.iter().map(|ls| ls.iter().map(|l| l.height).sum::<f32>()).fold(0.0, f32::max) + 2.0 * pad_y;
        let y = self.y;
        let fill = if head { self.pal.table_head } else { self.pal.table_stripe };
        let w: f32 = col_w.iter().sum();
        self.ops().push(Op::Rect { x: x0, y, w, h, fill: Some(fill), stroke: None, radius: 0.0 });
        let mut x = x0;
        for (i, lines) in cells.iter().enumerate() {
            let align = t.aligns.get(i).copied().unwrap_or(Align::Left);
            let mut cy = y + pad_y;
            for line in lines {
                let lw = line.items.last().map_or(0.0, |p| p.x + p.frag.width);
                let dx = match align {
                    Align::Left => 0.0,
                    Align::Center => ((col[i] - lw) / 2.0).max(0.0),
                    Align::Right => (col[i] - lw).max(0.0),
                };
                let save = self.y;
                self.y = cy;
                self.emit_line(line, x + pad_x + dx);
                self.y = save;
                cy += line.height;
            }
            x += col_w[i];
        }
        self.y += h;
        let yb = self.y;
        self.ops().push(Op::Line { x1: x0, y1: yb, x2: x0 + w, y2: yb, color: border, width: 0.6 });
    }

    // --------------------------------------------------------------- pictures

    fn picture(&mut self, url: &str, alt: &str, x0: f32, width: f32) {
        match self.load_image(url) {
            Some(img) => {
                let max_h = (self.bottom() - MARGIN_TOP) * 0.7;
                let k = (width / img.w).min(max_h / img.h).min(1.0);
                let (w, h) = (img.w * k, img.h * k);
                self.ensure(h + 6.0);
                let y = self.y;
                self.ops().push(Op::Image { x: x0, y, w, h, id: img.id });
                self.y += h + 6.0;
            }
            None => {
                let mut s = self.style(BODY, self.pal.dim);
                s.italic = true;
                let label = if alt.is_empty() { url } else { alt };
                let inl = [Inline::Text(md::Run { text: format!("[{label}]"), ..md::Run::default() })];
                self.paragraph(&inl, &s, x0, width);
            }
        }
    }

    fn load_image(&mut self, url: &str) -> Option<Image> {
        let bytes: Vec<u8> = match crate::pic::classify(url, self.opts.base_dir.as_deref())? {
            crate::pic::Source::Web(u) => self.opts.web_images.get(&u)?.as_ref().clone(),
            source @ crate::pic::Source::File(_) => crate::pic::read(&source).ok()?,
        };
        // (96 pixels to the inch; an SVG is drawn at twice its size, which prints sharply)
        let (mut w, mut h, mut data, k) = if crate::pic::is_svg(&bytes) {
            let (w, h, d) = crate::pic::rasterize_svg(&bytes, 2.0)?;
            (w, h, d, 0.5)
        } else {
            let img = image::load_from_memory(&bytes).ok()?.into_rgba8();
            let (w, h) = img.dimensions();
            (w, h, img.into_raw(), 1.0)
        };
        let natural = (w as f32 * k * 0.75, h as f32 * k * 0.75);
        // Print resolution is plenty at ~1600 pixels across.
        if w > 1600 {
            let nh = (h as f32 * 1600.0 / w as f32).round().max(1.0) as u32;
            let img = image::RgbaImage::from_raw(w, h, data)?;
            data = image::imageops::resize(&img, 1600, nh, image::imageops::FilterType::Triangle).into_raw();
            (w, h) = (1600, nh);
        }
        let id = self.images.len();
        self.images.push(krilla::image::Image::from_rgba8(data, w, h));
        Some(Image { id, w: natural.0, h: natural.1 })
    }
}

/// Characters with their colors, regrouped into runs of one color.
fn group(chars: &[(char, Rgb)]) -> Vec<(String, Rgb)> {
    let mut out: Vec<(String, Rgb)> = Vec::new();
    for &(c, color) in chars {
        match out.last_mut() {
            Some((s, col)) if *col == color => s.push(c),
            _ => out.push((c.to_string(), color)),
        }
    }
    out
}

/// `Some(pictures)` when a paragraph holds nothing but pictures (a README banner, a row of badges).
fn only_images(inlines: &[Inline]) -> Option<Vec<(&str, &str)>> {
    let mut out = Vec::new();
    for i in inlines {
        match i {
            Inline::Image { url, alt, .. } => out.push((url.as_str(), alt.as_str())),
            Inline::Break => {}
            Inline::Text(r) if r.text.trim().is_empty() => {}
            Inline::Text(_) => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

// ---------------------------------------------------------------- writing

fn fill(c: Rgb) -> Fill {
    Fill { paint: rgb::Color::new(c[0], c[1], c[2]).into(), opacity: NormalizedF32::ONE, rule: Default::default() }
}

fn stroke(c: Rgb, w: f32) -> Stroke {
    Stroke { paint: rgb::Color::new(c[0], c[1], c[2]).into(), width: w, ..Default::default() }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<krilla::geom::Path> {
    let mut p = PathBuilder::new();
    if r <= 0.1 {
        p.push_rect(Rect::from_xywh(x, y, w, h)?);
        return p.finish();
    }
    let r = r.min(w / 2.0).min(h / 2.0);
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.quad_to(x + w, y, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.quad_to(x + w, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.quad_to(x, y + h, x, y + h - r);
    p.line_to(x, y + r);
    p.quad_to(x, y, x + r, y);
    p.close();
    p.finish()
}

fn footer_text(language: &str, page: usize, total: usize) -> String {
    let word = if language == "tr" { "Sayfa" } else { "Page" };
    format!("{word} {page} / {total}")
}

/// Lays out `doc` and returns the bytes of the PDF.
pub fn render(doc: &Doc, opts: &Options) -> Result<Vec<u8>, String> {
    let fonts = Fonts::load(opts.body_font.as_deref(), opts.mono_font.as_deref())?;
    let mut cx = Cx {
        fonts: &fonts,
        pal: Palette::new(),
        opts,
        pages: vec![Vec::new()],
        y: MARGIN_TOP,
        images: Vec::new(),
        headings: Vec::new(),
    };
    let width = PAGE_W - 2.0 * MARGIN_X;
    let text = cx.pal.text;
    cx.blocks(&doc.blocks, MARGIN_X, width, text, 9.0);

    // Footers: now the number of pages is known.
    let total = cx.pages.len();
    let dim = cx.pal.dim;
    for (i, ops) in cx.pages.iter_mut().enumerate() {
        let label = footer_text(&opts.language, i + 1, total);
        let w = fonts.width(&label, Slot::Body, 8.0);
        ops.push(Op::Text { x: (PAGE_W - w) / 2.0, y: PAGE_H - 34.0, slot: Slot::Body, size: 8.0, color: dim, text: label });
    }

    let mut document = Document::new();
    let size = Size::from_wh(PAGE_W, PAGE_H).ok_or("bad page size")?;
    for ops in &cx.pages {
        let mut page = document.start_page_with(PageSettings::new(size));
        let mut links: Vec<(Rect, String)> = Vec::new();
        {
            let mut s = page.surface();
            for op in ops {
                match op {
                    Op::Text { x, y, slot, size, color, text } => {
                        s.set_fill(Some(fill(*color)));
                        s.set_stroke(None);
                        // Characters the face lacks come from a fallback face, piece by piece.
                        let mut px = *x;
                        for (face, piece) in fonts.segments(text, *slot) {
                            s.draw_text(Point::from_xy(px, *y), fonts.font(face), *size, &piece, false, TextDirection::Auto);
                            px += fonts.width_in(&piece, face, *size);
                        }
                    }
                    Op::Rect { x, y, w, h, fill: f, stroke: st, radius } => {
                        if let Some(path) = rounded(*x, *y, *w, *h, *radius) {
                            s.set_fill(f.map(fill));
                            s.set_stroke(st.map(|(c, w)| stroke(c, w)));
                            s.draw_path(&path);
                        }
                    }
                    Op::Line { x1, y1, x2, y2, color, width } => {
                        let mut p = PathBuilder::new();
                        p.move_to(*x1, *y1);
                        p.line_to(*x2, *y2);
                        if let Some(path) = p.finish() {
                            s.set_fill(None);
                            s.set_stroke(Some(stroke(*color, *width)));
                            s.draw_path(&path);
                        }
                    }
                    Op::Image { x, y, w, h, id } => {
                        if let (Some(img), Some(sz)) = (cx.images.get(*id), Size::from_wh(*w, *h)) {
                            s.push_transform(&krilla::geom::Transform::from_translate(*x, *y));
                            s.draw_image(img.clone(), sz);
                            s.pop();
                        }
                    }
                    Op::Link { x, y, w, h, uri } => {
                        if let Some(r) = Rect::from_xywh(*x, *y, *w, *h) {
                            links.push((r, uri.clone()));
                        }
                    }
                }
            }
            s.finish();
        }
        for (rect, uri) in links {
            page.add_annotation(Annotation::new_link(LinkAnnotation::new(rect, Target::Action(LinkAction::new(uri).into())), None));
        }
        page.finish();
    }

    // The viewer's table of contents: the headings, nested by level.
    let mut outline = Outline::new();
    let mut stack: Vec<(u8, OutlineNode)> = Vec::new();
    for h in &cx.headings {
        let node = OutlineNode::new(h.text.clone(), XyzDestination::new(h.page, Point::from_xy(0.0, (h.y - 8.0).max(0.0))));
        while let Some((lvl, _)) = stack.last() {
            if *lvl >= h.level {
                let (_, done) = stack.pop().expect("non-empty");
                match stack.last_mut() {
                    Some((_, parent)) => parent.push_child(done),
                    None => outline.push_child(done),
                }
            } else {
                break;
            }
        }
        stack.push((h.level, node));
    }
    while let Some((_, done)) = stack.pop() {
        match stack.last_mut() {
            Some((_, parent)) => parent.push_child(done),
            None => outline.push_child(done),
        }
    }
    document.set_outline(outline);
    document.set_metadata(Metadata::new().title(opts.title.clone()).creator("VeloMD".to_owned()).language(opts.language.clone()));
    document.finish().map_err(|e| format!("{e:?}"))
}

/// Convenience for the app: parse `source` and render it.
pub fn render_source(source: &str, opts: &Options) -> Result<Vec<u8>, String> {
    render(&Doc::parse(source), opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const BIG: &str = "# VeloMD \u{2014} test belgesi\n\nBu bir **kal\u{0131}n**, *e\u{011F}ik*, ~~\u{00FC}st\u{00FC} \u{00E7}izili~~ ve `sat\u{0131}r i\u{00E7}i kod` \u{00F6}rne\u{011F}idir: \u{015E}\u{00FC}\u{011F}\u{00FC}rt \u{0130}\u{00E7}in. Bir [ba\u{011F}lant\u{0131}](https://example.com/uzun/adres) da var.\n\n## Listeler\n\n- Birinci madde\n  - \u{0130}\u{00E7} madde bir\n  - \u{0130}\u{00E7} madde iki, bu madde biraz uzun olsun ki sat\u{0131}r sonuna gelip bir sonraki sat\u{0131}ra ge\u{00E7}sin ve hizalamay\u{0131} g\u{00F6}relim\n- \u{0130}kinci madde\n\n1. Bir\n2. \u{0130}ki\n3. \u{00DC}\u{00E7}\n\n- [x] yap\u{0131}ld\u{0131}\n- [ ] yap\u{0131}lacak\n\n> Al\u{0131}nt\u{0131} metni burada. Birden fazla sat\u{0131}ra yay\u{0131}l\u{0131}yor ve gri renkte g\u{00F6}r\u{00FC}n\u{00FC}yor.\n> \u{0130}kinci sat\u{0131}r.\n\n### Kod\n\n```python\ndef selam(ad: str) -> str:\n    \"\"\"Selam verir.\"\"\"\n    return f\"Merhaba, {ad}!\"  # \u{00E7}ok uzun bir yorum sat\u{0131}r\u{0131} ki kod blo\u{011F}unun geni\u{015F}li\u{011F}ini a\u{015F}\u{0131}p bir sonraki sat\u{0131}ra sarmas\u{0131} gerekiyor, b\u{00F6}ylece ta\u{015F}ma olmayacak\n\nprint(selam(\"d\u{00FC}nya\"))\n```\n\n| Kestirme | \u{0130}\u{015F}lem | A\u{00E7}\u{0131}klama |\n|:--|:-:|--:|\n| Ctrl+S | Kaydet | Dosyay\u{0131} diske yazar; uzun bir a\u{00E7}\u{0131}klama h\u{00FC}cre i\u{00E7}inde sar\u{0131}l\u{0131}r ve sat\u{0131}r y\u{00FC}ksekli\u{011F}i artar |\n| Ctrl+F | Bul | Arama \u{00E7}ubu\u{011F}u |\n| Ctrl+P | PDF | \u{00D6}nizlemeyi PDF yapar |\n\n---\n\nSon paragraf.\n";

    #[test]
    fn a_document_becomes_a_pdf_with_text_pages_and_an_outline() {
        let opts = Options { title: "t".into(), base_dir: None, body_font: None, mono_font: None, language: "tr".into(), web_images: Default::default() };
        let bytes = render_source(BIG, &opts).expect("renders");
        assert!(bytes.starts_with(b"%PDF-"), "a PDF");
        assert!(bytes.len() > 5_000, "{} bytes", bytes.len());
        if let Ok(dir) = std::env::var("VELOMD_SNAPSHOT_DIR") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join("sample.pdf"), &bytes).unwrap();
        } else {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-snapshots");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("sample.pdf"), &bytes).unwrap();
        }
    }

    #[test]
    fn an_empty_document_is_one_blank_page() {
        let opts = Options { title: String::new(), base_dir: None, body_font: None, mono_font: None, language: "en".into(), web_images: Default::default() };
        let bytes = render_source("", &opts).expect("renders");
        assert!(bytes.starts_with(b"%PDF-"));
    }

    #[test]
    fn a_long_document_flows_over_pages_with_pictures_and_wide_tables() {
        let dir = std::env::temp_dir().join(format!("velomd-pdf-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut img = image::RgbaImage::new(320, 160);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([(x * 255 / 320) as u8, (y * 255 / 160) as u8, 150, 255]);
        }
        img.save(dir.join("pic.png")).unwrap();
        let mut src = String::from("![A gradient](pic.png)\n\n");
        for n in 1..=7 {
            src.push_str(&format!("## Section {n}\n\n"));
            src.push_str(&"Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore. ".repeat(6));
            src.push_str("\n\n- one\n- two\n  1. nested number\n  2. another\n\n> a quote\n> > nested quote\n\n");
            src.push_str("```sh\n# a line with no spaces to break at\necho aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nls -la\n```\n\n");
            src.push_str("| a | b | c | d | e | f |\n|---|---|---|---|---|---|\n");
            for r in 0..14 {
                src.push_str(&format!("| row {r} | long text in the second column of the row | 3 | four | five | https://example.com/a/very/long/address/{r} |\n"));
            }
            src.push('\n');
        }
        let opts = Options { title: "long".into(), base_dir: Some(dir.clone()), body_font: None, mono_font: None, language: "en".into(), web_images: Default::default() };
        let bytes = render_source(&src, &opts).expect("renders");
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-snapshots");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("long.pdf"), &bytes).unwrap();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn svg_and_web_pictures_are_embedded_as_images() {
        let dir = std::env::temp_dir().join(format!("velomd-pdf-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="30"><rect width="120" height="30" fill="#3776ab"/><text x="8" y="20" fill="#fff" font-size="14" font-family="DejaVu Sans,sans-serif">badge</text></svg>"##;
        std::fs::write(dir.join("logo.svg"), svg).unwrap();
        let mut png = image::RgbaImage::new(40, 40);
        for px in png.pixels_mut() {
            *px = image::Rgba([200, 30, 30, 255]);
        }
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(png).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let mut web = std::collections::HashMap::new();
        web.insert("https://example.com/x.png".to_owned(), std::sync::Arc::new(bytes));
        web.insert("https://example.com/b.svg".to_owned(), std::sync::Arc::new(svg.as_bytes().to_vec()));
        let opts = Options { title: "p".into(), base_dir: Some(dir.clone()), body_font: None, mono_font: None, language: "en".into(), web_images: web };
        let src = "![svg](logo.svg)\n\n![web](https://example.com/x.png)\n\n![web svg](https://example.com/b.svg)\n\n![not fetched](https://example.com/other.png)\n";
        let pdf = render_source(src, &opts).expect("renders");
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-snapshots");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("pictures.pdf"), &pdf).unwrap();
        std::fs::remove_dir_all(dir).ok();
    }
}
