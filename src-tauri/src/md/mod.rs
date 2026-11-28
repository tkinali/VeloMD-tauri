//! Markdown as a tree of blocks that remember the source lines they came from.
//!
//! One model, three users: the preview pane draws it, the jumps between the panes use the line ranges to
//! tell where a source line is in the rendered page (and back), and the PDF export lays it out
//! on paper. Pure code: no I/O, no UI.

use std::{ops::Range, path::Path};

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::syntax::Lang;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
}

/// A block and the source lines it covers (`line..end`, 0-based, `end` exclusive).
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub line: usize,
    pub end: usize,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Heading { level: u8, text: Vec<Inline> },
    Paragraph(Vec<Inline>),
    Code { lang: String, text: String },
    Quote(Vec<Block>),
    List { start: Option<u64>, items: Vec<Item> },
    Table(Table),
    Rule,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub line: usize,
    pub end: usize,
    /// `Some` for a task list entry (`- [ ]` / `- [x]`).
    pub checked: Option<bool>,
    /// The item's text is not wrapped in a paragraph of its own (a tight list): a list inside it
    /// follows the text without a gap.
    pub tight: bool,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub aligns: Vec<Align>,
    pub head: Vec<Vec<Inline>>,
    pub rows: Vec<Vec<Vec<Inline>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(Run),
    /// `link`: the address the picture is wrapped in (`[![badge](img)](page)`).
    Image { url: String, alt: String, link: Option<String> },
    /// A hard line break.
    Break,
}

/// A stretch of text in one style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Run {
    fn same_style(&self, o: &Run) -> bool {
        (self.bold, self.italic, self.strike, self.code, &self.link) == (o.bold, o.italic, o.strike, o.code, &o.link)
    }
}

impl Block {
    /// How many anchor slots this block uses (itself, its list items and everything inside).
    pub fn slot_count(&self) -> usize {
        1 + match &self.kind {
            Kind::Quote(inner) => inner.iter().map(Block::slot_count).sum(),
            Kind::List { items, .. } => items.iter().map(|it| 1 + it.blocks.iter().map(Block::slot_count).sum::<usize>()).sum(),
            _ => 0,
        }
    }

    /// How many code blocks are in this block (itself included).
    pub fn code_count(&self) -> usize {
        match &self.kind {
            Kind::Code { .. } => 1,
            Kind::Quote(inner) => inner.iter().map(Block::code_count).sum(),
            Kind::List { items, .. } => items.iter().flat_map(|it| &it.blocks).map(Block::code_count).sum(),
            _ => 0,
        }
    }
}

impl Doc {
    pub fn parse(src: &str) -> Doc {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        let ev: Vec<_> = Parser::new_ext(src, options).into_offset_iter().collect();
        let mut b = Builder { src, ev, i: 0, starts };
        let mut blocks = Vec::new();
        while b.i < b.ev.len() {
            blocks.extend(b.blocks());
        }
        Doc { blocks }
    }

    /// The source lines of every block *in render order*: a block, then (for a list) each item,
    /// then the blocks inside. The preview wraps its widgets in the same order, so slot `i` of
    /// this list is the `i`-th anchor.
    pub fn slots(&self) -> Vec<(usize, usize)> {
        fn go(blocks: &[Block], out: &mut Vec<(usize, usize)>) {
            for b in blocks {
                out.push((b.line, b.end));
                match &b.kind {
                    Kind::Quote(inner) => go(inner, out),
                    Kind::List { items, .. } => {
                        for it in items {
                            out.push((it.line, it.end));
                            go(&it.blocks, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        go(&self.blocks, &mut out);
        out
    }

    /// What a search looks through, per slot (the order of [`Doc::slots`]): the text of a heading or
    /// paragraph, each line of a code block, each cell of a table (head first, then row by row).
    pub fn slot_texts(&self) -> Vec<Vec<String>> {
        self.texts().into_iter().map(|slot| slot.into_iter().map(|(t, _)| t).collect()).collect()
    }

    /// The same texts, each with what a copy puts after it (when another text follows): a line
    /// break between lines of code, a tab between cells and a line break between rows, a blank
    /// line between blocks (a plain line break inside lists and quotes).
    pub fn texts(&self) -> Vec<Vec<(String, &'static str)>> {
        fn own(b: &Block, nested: bool) -> Vec<(String, &'static str)> {
            let end = if nested { "\n" } else { "\n\n" };
            let mut v: Vec<(String, &'static str)> = match &b.kind {
                Kind::Heading { text, .. } | Kind::Paragraph(text) => vec![(plain(text), end)],
                Kind::Code { text, .. } => text.split('\n').map(|l| (l.trim_end_matches('\r').to_owned(), "\n")).collect(),
                Kind::Table(t) => {
                    // (the preview draws as many columns as the table declares)
                    let n = t.aligns.len().max(t.head.len());
                    let mut cells: Vec<(String, &'static str)> = Vec::new();
                    for row in std::iter::once(&t.head).chain(&t.rows) {
                        let row: Vec<_> = row.iter().take(n).collect();
                        let last = row.len().saturating_sub(1);
                        for (i, c) in row.into_iter().enumerate() {
                            cells.push((plain(c), if i == last { "\n" } else { "\t" }));
                        }
                    }
                    cells
                }
                Kind::Quote(_) | Kind::List { .. } | Kind::Rule => Vec::new(),
            };
            if let Some(last) = v.last_mut() {
                last.1 = end; // (the last text of a block ends the block)
            }
            v
        }
        fn go(blocks: &[Block], nested: bool, out: &mut Vec<Vec<(String, &'static str)>>) {
            for b in blocks {
                out.push(own(b, nested));
                match &b.kind {
                    Kind::Quote(inner) => go(inner, true, out),
                    Kind::List { items, .. } => {
                        for it in items {
                            out.push(Vec::new());
                            go(&it.blocks, true, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        go(&self.blocks, false, &mut out);
        out
    }

    /// The addresses of the pictures in the document (each once), as written.
    pub fn images(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut take = |inlines: &[Inline]| {
            for i in inlines {
                if let Inline::Image { url, .. } = i {
                    if !out.contains(url) {
                        out.push(url.clone());
                    }
                }
            }
        };
        self.walk(&mut |b, _| match &b.kind {
            Kind::Heading { text, .. } | Kind::Paragraph(text) => take(text),
            Kind::Table(t) => t.head.iter().chain(t.rows.iter().flatten()).for_each(|c| take(c)),
            _ => {}
        });
        out
    }

    /// Every block with its nesting depth, outer blocks first (document order).
    pub fn walk(&self, f: &mut impl FnMut(&Block, usize)) {
        fn go(blocks: &[Block], depth: usize, f: &mut impl FnMut(&Block, usize)) {
            for b in blocks {
                f(b, depth);
                match &b.kind {
                    Kind::Quote(inner) => go(inner, depth + 1, f),
                    Kind::List { items, .. } => {
                        for it in items {
                            go(&it.blocks, depth + 1, f);
                        }
                    }
                    _ => {}
                }
            }
        }
        go(&self.blocks, 0, f);
    }
}

/// Every place `needle` is in `text`, ignoring case, as non-overlapping `(start, end)` ranges of
/// characters. (Case is folded one character at a time, so offsets stay the text's own.)
pub fn find_all(text: &str, needle: &str) -> Vec<(usize, usize)> {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let hay: Vec<char> = text.chars().map(fold).collect();
    let pat: Vec<char> = needle.chars().map(fold).collect();
    let mut out = Vec::new();
    if pat.is_empty() || pat.len() > hay.len() {
        return out;
    }
    let mut i = 0;
    while i + pat.len() <= hay.len() {
        if hay[i..i + pat.len()] == pat[..] {
            out.push((i, i + pat.len()));
            i += pat.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The text of some inlines without any styling.
pub fn plain(inlines: &[Inline]) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Text(r) => s.push_str(&r.text),
            Inline::Image { alt, .. } => s.push_str(alt),
            Inline::Break => s.push('\n'),
        }
    }
    s
}

struct Builder<'a> {
    src: &'a str,
    ev: Vec<(Event<'a>, Range<usize>)>,
    i: usize,
    /// Byte offset of the start of every source line.
    starts: Vec<usize>,
}

fn is_inline_start(tag: &Tag) -> bool {
    matches!(tag, Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. })
}

impl Builder<'_> {
    fn line_of(&self, byte: usize) -> usize {
        match self.starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    /// The source lines of a range, without the blank lines a block's range may end with.
    fn lines(&self, r: &Range<usize>) -> (usize, usize) {
        let first = self.line_of(r.start);
        let body = self.src.get(r.clone()).unwrap_or("");
        let end = r.start + body.trim_end().len();
        let last = self.line_of(end.saturating_sub(1).max(r.start));
        (first, last + 1)
    }

    /// Blocks up to the end tag that closes the enclosing container (consumed), or to the end.
    fn blocks(&mut self) -> Vec<Block> {
        let mut out = Vec::new();
        while let Some((event, range)) = self.ev.get(self.i).cloned() {
            let (line, end) = self.lines(&range);
            match event {
                Event::End(_) => {
                    self.i += 1;
                    return out;
                }
                Event::Start(tag) if is_inline_start(&tag) => self.implicit_paragraph(&mut out, line, end),
                Event::Start(tag) => {
                    self.i += 1;
                    match tag {
                        Tag::Paragraph => {
                            let text = self.inlines(true);
                            out.push(Block { line, end, kind: Kind::Paragraph(text) });
                        }
                        Tag::Heading { level, .. } => {
                            let text = self.inlines(true);
                            out.push(Block { line, end, kind: Kind::Heading { level: level as u8, text } });
                        }
                        Tag::BlockQuote(_) => {
                            let inner = self.blocks();
                            out.push(Block { line, end, kind: Kind::Quote(inner) });
                        }
                        Tag::CodeBlock(kind) => {
                            let lang = match kind {
                                CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or("").to_owned(),
                                CodeBlockKind::Indented => String::new(),
                            };
                            let mut text = String::new();
                            while let Some((e, _)) = self.ev.get(self.i) {
                                self.i += 1;
                                match e {
                                    Event::Text(t) => text.push_str(t),
                                    Event::End(_) => break,
                                    _ => {}
                                }
                            }
                            if text.ends_with('\n') {
                                text.pop();
                            }
                            out.push(Block { line, end, kind: Kind::Code { lang, text } });
                        }
                        Tag::List(start) => {
                            let items = self.items();
                            out.push(Block { line, end, kind: Kind::List { start, items } });
                        }
                        Tag::Table(aligns) => {
                            let table = self.table(&aligns);
                            out.push(Block { line, end, kind: Kind::Table(table) });
                        }
                        Tag::HtmlBlock => {
                            let mut html = String::new();
                            while let Some((e, _)) = self.ev.get(self.i) {
                                self.i += 1;
                                match e {
                                    Event::Html(t) | Event::Text(t) => html.push_str(t),
                                    Event::End(_) => break,
                                    _ => {}
                                }
                            }
                            if let Some(inlines) = html_inlines(&html) {
                                out.push(Block { line, end, kind: Kind::Paragraph(inlines) });
                            }
                        }
                        _ => self.skip_container(),
                    }
                }
                Event::Rule => {
                    self.i += 1;
                    out.push(Block { line, end, kind: Kind::Rule });
                }
                Event::Html(html) => {
                    self.i += 1;
                    if let Some(inlines) = html_inlines(&html) {
                        out.push(Block { line, end, kind: Kind::Paragraph(inlines) });
                    }
                }
                // A tight list item has its text with no paragraph around it.
                Event::Text(_) | Event::Code(_) | Event::SoftBreak | Event::HardBreak | Event::InlineHtml(_) => {
                    self.implicit_paragraph(&mut out, line, end)
                }
                _ => self.i += 1,
            }
        }
        out
    }

    /// Inline events that sit directly in a container (a tight list item): a paragraph of their own.
    fn implicit_paragraph(&mut self, out: &mut Vec<Block>, line: usize, end: usize) {
        let before = self.i;
        let text = self.inlines(false);
        if self.i == before {
            self.i += 1; // never stand still
        }
        if !text.is_empty() {
            out.push(Block { line, end, kind: Kind::Paragraph(text) });
        }
    }

    /// Skips a container this model has no use for (footnotes, definition lists, metadata).
    fn skip_container(&mut self) {
        let mut depth = 1;
        while let Some((e, _)) = self.ev.get(self.i) {
            self.i += 1;
            match e {
                Event::Start(_) => depth += 1,
                Event::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn items(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        while let Some((event, range)) = self.ev.get(self.i).cloned() {
            self.i += 1;
            match event {
                Event::Start(Tag::Item) => {
                    let (line, end) = self.lines(&range);
                    let mut checked = None;
                    if let Some((Event::TaskListMarker(c), _)) = self.ev.get(self.i) {
                        checked = Some(*c);
                        self.i += 1;
                    }
                    let tight = !matches!(self.ev.get(self.i), Some((Event::Start(Tag::Paragraph), _)));
                    let blocks = self.blocks();
                    items.push(Item { line, end, checked, tight, blocks });
                }
                Event::End(_) => break,
                _ => {}
            }
        }
        items
    }

    fn table(&mut self, aligns: &[Alignment]) -> Table {
        let mut t = Table {
            aligns: aligns
                .iter()
                .map(|a| match a {
                    Alignment::Center => Align::Center,
                    Alignment::Right => Align::Right,
                    _ => Align::Left,
                })
                .collect(),
            ..Table::default()
        };
        while let Some((event, _)) = self.ev.get(self.i).cloned() {
            self.i += 1;
            match event {
                Event::Start(Tag::TableHead) => t.head = self.cells(),
                Event::Start(Tag::TableRow) => {
                    let row = self.cells();
                    t.rows.push(row);
                }
                Event::End(_) => break,
                _ => {}
            }
        }
        t
    }

    fn cells(&mut self) -> Vec<Vec<Inline>> {
        let mut cells = Vec::new();
        while let Some((event, _)) = self.ev.get(self.i).cloned() {
            self.i += 1;
            match event {
                Event::Start(Tag::TableCell) => cells.push(self.inlines(true)),
                Event::End(_) => break,
                _ => {}
            }
        }
        cells
    }

    /// Inline content up to the end tag of the paragraph / heading / cell that holds it.
    /// `close`: consume that end tag (a container without a paragraph must see its own end).
    fn inlines(&mut self, close: bool) -> Vec<Inline> {
        let mut out: Vec<Inline> = Vec::new();
        let (mut bold, mut italic, mut strike) = (0u32, 0u32, 0u32);
        let mut links: Vec<String> = Vec::new();
        let mut depth = 0usize;
        let push = |out: &mut Vec<Inline>, run: Run| {
            if run.text.is_empty() {
                return;
            }
            if let Some(Inline::Text(last)) = out.last_mut() {
                if !run.code && last.same_style(&run) {
                    last.text.push_str(&run.text);
                    return;
                }
            }
            out.push(Inline::Text(run));
        };
        while let Some((event, _)) = self.ev.get(self.i).cloned() {
            let style = |text: String, code: bool| Run {
                text,
                bold: bold > 0,
                italic: italic > 0,
                strike: strike > 0,
                code,
                link: links.last().cloned(),
            };
            match event {
                Event::Text(t) => push(&mut out, style(t.into_string(), false)),
                Event::Code(t) => push(&mut out, style(t.into_string(), true)),
                Event::SoftBreak => push(&mut out, style(" ".to_owned(), false)),
                Event::HardBreak => out.push(Inline::Break),
                Event::InlineHtml(h) => {
                    let h = h.to_ascii_lowercase();
                    if h.starts_with("<br") {
                        out.push(Inline::Break);
                    }
                }
                Event::Start(Tag::Emphasis) => (depth, italic) = (depth + 1, italic + 1),
                Event::Start(Tag::Strong) => (depth, bold) = (depth + 1, bold + 1),
                Event::Start(Tag::Strikethrough) => (depth, strike) = (depth + 1, strike + 1),
                Event::Start(Tag::Link { dest_url, .. }) => {
                    depth += 1;
                    links.push(dest_url.into_string());
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    // The alt text is the text up to the matching end.
                    self.i += 1;
                    let mut alt = String::new();
                    let mut d = 1;
                    while let Some((e, _)) = self.ev.get(self.i) {
                        match e {
                            Event::Start(_) => d += 1,
                            Event::End(_) => {
                                d -= 1;
                                if d == 0 {
                                    break;
                                }
                            }
                            Event::Text(t) | Event::Code(t) => alt.push_str(t),
                            _ => {}
                        }
                        self.i += 1;
                    }
                    out.push(Inline::Image { url: dest_url.into_string(), alt, link: links.last().cloned() });
                }
                Event::End(end) => {
                    if depth == 0 {
                        if close {
                            self.i += 1;
                        }
                        break;
                    }
                    depth -= 1;
                    match end {
                        TagEnd::Emphasis => italic = italic.saturating_sub(1),
                        TagEnd::Strong => bold = bold.saturating_sub(1),
                        TagEnd::Strikethrough => strike = strike.saturating_sub(1),
                        TagEnd::Link => {
                            links.pop();
                        }
                        _ => {}
                    }
                }
                // A block starts: the inline run is over.
                Event::Start(_) | Event::Rule | Event::Html(_) => break,
                _ => {}
            }
            self.i += 1;
        }
        out
    }
}

/// The part of a raw HTML block worth showing: `<img>` tags become images, `<br>` a line break,
/// every other tag is dropped, the text between them stays. `None` when nothing is left.
fn html_inlines(html: &str) -> Option<Vec<Inline>> {
    let mut out: Vec<Inline> = Vec::new();
    let mut text = String::new();
    let flush = |text: &mut String, out: &mut Vec<Inline>| {
        let t = decode_entities(text.trim_matches(|c: char| c == '\n' || c == '\r'));
        if !t.trim().is_empty() {
            out.push(Inline::Text(Run { text: t, ..Run::default() }));
        }
        text.clear();
    };
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        text.push_str(&rest[..lt]);
        let Some(gt) = rest[lt..].find('>') else {
            text.push_str(&rest[lt..]);
            rest = "";
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        match name.to_ascii_lowercase().as_str() {
            "img" => {
                flush(&mut text, &mut out);
                if let Some(url) = attr(tag, "src") {
                    out.push(Inline::Image { url, alt: attr(tag, "alt").unwrap_or_default(), link: None });
                }
            }
            "br" => {
                flush(&mut text, &mut out);
                out.push(Inline::Break);
            }
            "!--" => {}
            _ => {}
        }
        rest = &rest[lt + gt + 1..];
    }
    text.push_str(rest);
    flush(&mut text, &mut out);
    while matches!(out.last(), Some(Inline::Break)) {
        out.pop();
    }
    (!out.is_empty()).then_some(out)
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[at..];
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        Some(decode_entities(&inner[..inner.find(quote)?]))
    } else {
        Some(rest.split(|c: char| c.is_whitespace() || c == '>').next()?.to_owned())
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// The language of a code fence (` ```python `, ` ```js `, ` ```sh `).
pub fn fence_lang(name: &str) -> Option<Lang> {
    let n = name.trim().to_ascii_lowercase();
    let ext = match n.as_str() {
        "" | "text" | "txt" | "plain" | "plaintext" | "console" | "output" => return None,
        "python" | "python3" | "py3" => "py",
        "javascript" | "node" => "js",
        "typescript" => "ts",
        "shell" | "shell-session" | "sh" | "zsh" | "bash" => "sh",
        "rust" => "rs",
        "golang" => "go",
        "ruby" => "rb",
        "yml" => "yaml",
        "markdown" => "md",
        "c++" => "cpp",
        "c#" | "csharp" => "cs",
        "objective-c" => "m",
        "dockerfile" => return Lang::detect(Path::new("Dockerfile")),
        "makefile" => return Lang::detect(Path::new("Makefile")),
        other => other,
    };
    Lang::detect(Path::new(&format!("code.{ext}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(blocks: &[Inline]) -> String {
        plain(blocks)
    }

    #[test]
    fn blocks_know_their_source_lines() {
        let d = Doc::parse("# Title\n\npara one\nstill one\n\n- a\n- b\n\n```rs\nfn x() {}\n```\n");
        let lines: Vec<_> = d.blocks.iter().map(|b| (b.line, b.end)).collect();
        assert_eq!(lines, vec![(0, 1), (2, 4), (5, 7), (8, 11)]);
        assert!(matches!(&d.blocks[0].kind, Kind::Heading { level: 1, .. }));
        match &d.blocks[3].kind {
            Kind::Code { lang, text } => assert_eq!((lang.as_str(), text.as_str()), ("rs", "fn x() {}")),
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn tight_and_loose_list_items_both_become_paragraphs() {
        let d = Doc::parse("- one\n- **two** x\n\n1. first\n\n   more\n2. second\n");
        let Kind::List { start: None, items } = &d.blocks[0].kind else { panic!() };
        assert_eq!(items.len(), 2);
        let Kind::Paragraph(p) = &items[1].blocks[0].kind else { panic!("{:?}", items[1]) };
        assert_eq!(text(p), "two x");
        assert!(matches!(&p[0], Inline::Text(r) if r.bold));
        let Kind::List { start: Some(1), items } = &d.blocks[1].kind else { panic!() };
        assert_eq!(items[0].blocks.len(), 2, "a loose item holds two paragraphs");
        assert_eq!((items[1].line, items[1].end), (6, 7));
    }

    #[test]
    fn items_know_whether_they_are_tight() {
        let d = Doc::parse("- a\n- b\n\n1. x\n\n   more\n2. y\n");
        let Kind::List { items, .. } = &d.blocks[0].kind else { panic!() };
        assert!(items.iter().all(|i| i.tight));
        let Kind::List { items, .. } = &d.blocks[1].kind else { panic!() };
        assert!(items.iter().all(|i| !i.tight), "a list with paragraphs in it is loose");
    }

    #[test]
    fn inline_styles_links_and_images() {
        let d = Doc::parse("a *b **c** d* ~~e~~ `f` [g](http://x) ![alt](p.png)\n");
        let Kind::Paragraph(p) = &d.blocks[0].kind else { panic!() };
        let runs: Vec<&Run> = p.iter().filter_map(|i| if let Inline::Text(r) = i { Some(r) } else { None }).collect();
        assert!(runs.iter().any(|r| r.text == "c" && r.bold && r.italic));
        assert!(runs.iter().any(|r| r.text == "e" && r.strike));
        assert!(runs.iter().any(|r| r.text == "f" && r.code));
        assert!(runs.iter().any(|r| r.text == "g" && r.link.as_deref() == Some("http://x")));
        assert!(p.iter().any(|i| matches!(i, Inline::Image { url, alt, .. } if url == "p.png" && alt == "alt")));
    }

    #[test]
    fn tables_quotes_rules_and_tasks() {
        let d = Doc::parse("| A | B |\n|:-:|--:|\n| 1 | **2** |\n\n> quote\n> more\n\n---\n\n- [x] done\n- [ ] todo\n");
        let Kind::Table(t) = &d.blocks[0].kind else { panic!() };
        assert_eq!(t.aligns, vec![Align::Center, Align::Right]);
        assert_eq!((t.head.len(), t.rows.len()), (2, 1));
        assert_eq!(text(&t.rows[0][1]), "2");
        assert!(matches!(&d.blocks[1].kind, Kind::Quote(q) if q.len() == 1));
        assert!(matches!(d.blocks[2].kind, Kind::Rule));
        let Kind::List { items, .. } = &d.blocks[3].kind else { panic!() };
        assert_eq!((items[0].checked, items[1].checked), (Some(true), Some(false)));
    }

    #[test]
    fn raw_html_keeps_its_text_images_and_breaks() {
        let d = Doc::parse("<p align=\"center\">\n<img src=\"logo.png\" alt=\"Logo\" width=\"80\">\n</p>\n\n<b>bold</b> text<br>next\n");
        let Kind::Paragraph(p) = &d.blocks[0].kind else { panic!("{:?}", d.blocks) };
        assert!(matches!(&p[0], Inline::Image { url, alt, .. } if url == "logo.png" && alt == "Logo"));
    }

    #[test]
    fn search_ignores_case_and_keeps_character_offsets() {
        assert_eq!(find_all("Ab ab AB", "ab"), vec![(0, 2), (3, 5), (6, 8)]);
        assert_eq!(find_all("aaaa", "aa"), vec![(0, 2), (2, 4)], "no overlaps");
        assert_eq!(find_all("\u{0130}stanbul i\u{015F}", "i"), vec![(0, 1), (9, 10)]);
        assert_eq!(find_all("\u{00E7}ay", "\u{00C7}"), vec![(0, 1)]);
        assert!(find_all("abc", "").is_empty());
    }

    #[test]
    fn copied_texts_get_the_separators_a_browser_would_put() {
        let d = Doc::parse("# H\n\npara\n\n- a\n- b\n\n```\nx\ny\n```\n\n| h1 | h2 |\n|--|--|\n| c1 | c2 |\n");
        let flat: Vec<(String, &str)> = d.texts().into_iter().flatten().collect();
        let seps: Vec<(&str, &str)> = flat.iter().map(|(t, s)| (t.as_str(), *s)).collect();
        assert_eq!(
            seps,
            vec![
                ("H", "\n\n"),
                ("para", "\n\n"),
                ("a", "\n"),
                ("b", "\n"),
                ("x", "\n"),
                ("y", "\n\n"),
                ("h1", "\t"),
                ("h2", "\n"),
                ("c1", "\t"),
                ("c2", "\n\n"),
            ]
        );
    }

    #[test]
    fn slot_texts_line_up_with_the_slots() {
        let d = Doc::parse("# Title\n\ntext *here*\n\n- a\n- b\n\n```\nx\ny\n```\n\n| h1 | h2 |\n|--|--|\n| c1 | c2 |\n");
        let texts = d.slot_texts();
        assert_eq!(texts.len(), d.slots().len());
        assert_eq!(texts[0], vec!["Title"]);
        assert_eq!(texts[1], vec!["text here"]);
        assert!(texts.iter().any(|t| t == &vec!["x".to_owned(), "y".to_owned()]));
        assert!(texts.iter().any(|t| t == &vec!["h1", "h2", "c1", "c2"]));
    }

    #[test]
    fn a_picture_inside_a_link_keeps_the_link() {
        let d = Doc::parse("[![badge](https://img/x.svg)](https://page)\n");
        let Kind::Paragraph(p) = &d.blocks[0].kind else { panic!() };
        assert!(matches!(&p[0], Inline::Image { url, link: Some(l), .. } if url == "https://img/x.svg" && l == "https://page"), "{p:?}");
    }

    #[test]
    fn slot_and_code_counts_match_the_walk() {
        let d = Doc::parse("# T\n\n- a\n  ```rs\n  x\n  ```\n- b\n\n> q\n> ```py\n> y\n> ```\n\n```\nz\n```\n");
        let slots: usize = d.blocks.iter().map(Block::slot_count).sum();
        assert_eq!(slots, d.slots().len());
        let mut codes = 0;
        d.walk(&mut |b, _| codes += usize::from(matches!(b.kind, Kind::Code { .. })));
        assert_eq!(codes, d.blocks.iter().map(Block::code_count).sum::<usize>());
    }

    #[test]
    fn fence_names_map_to_languages() {
        assert_eq!(fence_lang("python"), Some(Lang::Python));
        assert_eq!(fence_lang("JS"), Some(Lang::JavaScript));
        assert_eq!(fence_lang("bash"), Some(Lang::Bash));
        assert_eq!(fence_lang("php"), Some(Lang::Php));
        assert_eq!(fence_lang(""), None);
        assert_eq!(fence_lang("text"), None);
    }

    #[test]
    fn empty_and_odd_input_never_panics() {
        for src in ["", "\n\n", "#", "```", "| a |", "- ", "> ", "<", "![", "[x](", "***", "\u{0}"] {
            let _ = Doc::parse(src);
        }
    }
}
