//! A guide's text, read into blocks: headings, paragraphs, list items, table rows, pictures and code. A block is the least
//! that is drawn or left out ([`super::page`]), and a place the search goes to.

use ecad_widgets::tokens::line;
use eframe::egui::{self, text::LayoutJob};

use super::links;

/// What a block is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// How deep it is, 1 to 4.
    Heading(usize),
    Para,
    /// A list item, with its mark, and how many lists it stands in.
    Item(String, usize),
    Code,
    /// A picture, by its path; the text is the words under it.
    Picture(String),
    /// A table's heading row and its other rows; the texts are the cells.
    Head,
    Row,
}

/// A part of a guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) kind: Kind,
    /// Its text with its marks; a table's row has one for each cell.
    pub(crate) texts: Vec<String>,
    /// All of it without marks.
    pub(crate) plain: String,
    /// `plain` in small letters, for the search.
    find: String,
}

impl Block {
    fn new(kind: Kind, texts: Vec<String>) -> Block {
        let plain = match kind {
            Kind::Code => texts.join("\n"),
            _ => texts.iter().map(|t| unmarked(t)).collect::<Vec<_>>().join("\n"),
        };
        Block { kind, texts, find: lower(&plain), plain }
    }

    /// Whether it has `find` ([`lower`] case) in it.
    pub(crate) fn holds(&self, find: &str) -> bool {
        self.find.contains(find)
    }

    /// How deep a heading it is.
    pub(crate) fn heading(&self) -> Option<usize> {
        match self.kind {
            Kind::Heading(depth) => Some(depth),
            _ => None,
        }
    }
}

/// `text` in small letters, each letter as long as it was: a place in one is the same place in the other.
pub(super) fn lower(text: &str) -> String {
    let small = |c: char| c.to_lowercase().next().filter(|l| l.len_utf8() == c.len_utf8()).unwrap_or(c);
    text.chars().map(small).collect()
}

/// Where `find` stands in `text`.
fn places<'a>(text: &'a str, find: &'a str) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
    text.match_indices(find).filter(|(_, m)| !m.is_empty()).map(|(i, m)| i..i + m.len())
}

/// `text` without its marks, a link as its words.
fn unmarked(text: &str) -> String {
    let ink = egui::Color32::PLACEHOLDER;
    let mut words = Words::default();
    words.add(text, &Faces::default(), Inks { text: ink, strong: ink, code: ink, link: ink }, false);
    words.job.text
}

/// The cells of a table's line; `\|` is a bar in a cell.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut out = vec![String::new()];
    let mut before = ' ';
    for c in line.chars() {
        if c == '|' && before != '\\' {
            out.push(String::new());
        } else if let Some(cell) = out.last_mut() {
            if c == '|' {
                cell.pop();
            }
            cell.push(c);
        }
        before = c;
    }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// `text`, a guide, read into its blocks.
pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut code: Option<Vec<String>> = None;
    // Whether the next line goes on with the last block.
    let mut open = false;
    let mut last: Option<(Kind, String)> = None;
    // How far in the items stand that the next one may be under.
    let mut deep: Vec<usize> = Vec::new();
    let flush = |last: &mut Option<(Kind, String)>, out: &mut Vec<Block>| {
        out.extend(last.take().map(|(kind, words)| Block::new(kind, vec![words])));
    };
    for line in text.lines() {
        let whole = line.trim_end();
        let lead = whole.trim_start();
        if lead.starts_with("```") {
            flush(&mut last, &mut out);
            match code.take() {
                Some(lines) => out.push(Block::new(Kind::Code, lines)),
                None => code = Some(Vec::new()),
            }
            open = false;
            continue;
        }
        if let Some(lines) = code.as_mut() {
            lines.push(whole.to_string());
            continue;
        }
        // A quoted line is a paragraph's.
        let lead = lead.strip_prefix("> ").unwrap_or(lead);
        let numbered = lead.split_once(". ").filter(|(n, _)| n.len() <= 2 && ecad_model::naming::words::is_digits(n));
        let item = lead.strip_prefix("- ").or_else(|| lead.strip_prefix("* ")).map(|w| ("\u{2022}".to_string(), w));
        let item = item.or_else(|| numbered.map(|(n, w)| (format!("{n}."), w)));
        let alone = if let Some((depth, words)) = links::heading(lead) {
            Some(Block::new(Kind::Heading(depth), vec![words.to_string()]))
        } else if let Some((words, path)) = picture(lead) {
            Some(Block::new(Kind::Picture(path.to_string()), vec![words.to_string()]))
        } else if lead.starts_with('|') {
            // The line under a table's first says that the first is its heading.
            if lead.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                if let Some(b) = out.last_mut().filter(|b| b.kind == Kind::Row) {
                    b.kind = Kind::Head;
                }
                continue;
            }
            Some(Block::new(Kind::Row, cells(lead)))
        } else {
            None
        };
        if let Some(block) = alone {
            flush(&mut last, &mut out);
            out.push(block);
            open = false;
        } else if let Some((mark, words)) = item {
            flush(&mut last, &mut out);
            let indent = whole.len() - whole.trim_start().len();
            // One set in from the item over it is in a list of its own.
            deep.retain(|i| *i < indent);
            deep.push(indent);
            last = Some((Kind::Item(mark, deep.len()), words.to_string()));
            open = true;
        } else if lead.is_empty() {
            flush(&mut last, &mut out);
            open = false;
        } else if let Some((_, words)) = last.as_mut().filter(|_| open) {
            words.push(' ');
            words.push_str(lead);
        } else {
            deep.clear();
            last = Some((Kind::Para, lead.to_string()));
            open = true;
        }
    }
    flush(&mut last, &mut out);
    out.extend(code.map(|lines| Block::new(Kind::Code, lines)));
    out
}

/// The colours of a guide's text.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub(super) text: egui::Color32,
    pub(super) strong: egui::Color32,
    pub(super) code: egui::Color32,
    pub(super) link: egui::Color32,
}

/// The font of a text and of the bold words in it.
#[derive(Clone, Default)]
pub(super) struct Faces {
    pub(super) plain: egui::FontId,
    pub(super) bold: egui::FontId,
}

/// Text with its marks read, and its links: which of its characters each one is, and where it goes.
#[derive(Default)]
pub(super) struct Words {
    pub(super) job: LayoutJob,
    pub(super) links: Vec<(std::ops::Range<usize>, String)>,
}

impl Words {
    /// `text`, its inline marks (`**bold**`, `*stressed*`, `` `code` ``, `[words](link)`, `<address>`) read. `link`: these are a link's words.
    pub(super) fn add(&mut self, text: &str, faces: &Faces, inks: Inks, link: bool) {
        let look = |color: egui::Color32| {
            let color = if link { inks.link } else { color };
            let underline = if link { egui::Stroke::new(line::HAIRLINE_PX, color) } else { egui::Stroke::NONE };
            egui::TextFormat { font_id: faces.plain.clone(), color, underline, ..Default::default() }
        };
        let mut rest = text;
        while !rest.is_empty() {
            // The nearest mark decides what the next run is.
            let next = [("**", 0u8), ("`", 1), ("[", 2), ("<http", 3), ("*", 4)].into_iter().filter_map(|(m, k)| rest.find(m).map(|i| (i, k))).min();
            let Some((i, kind)) = next else {
                self.job.append(rest, 0.0, look(inks.text));
                break;
            };
            self.job.append(&rest[..i], 0.0, look(inks.text));
            let after = &rest[i..];
            let taken = match kind {
                0 => after[2..].find("**").map(|e| {
                    // A link or code may stand in it.
                    let bold = Faces { plain: faces.bold.clone(), bold: faces.bold.clone() };
                    self.add(&after[2..2 + e], &bold, Inks { text: inks.strong, ..inks }, link);
                    e + 4
                }),
                1 => after[1..].find('`').map(|e| {
                    self.job.append(&after[1..1 + e], 0.0, look(inks.code));
                    e + 2
                }),
                2 => bracketed(after).map(|(words, to, n)| {
                    self.link(words, to, faces, inks);
                    n
                }),
                4 => after[1..].find('*').filter(|e| *e > 0 && !after[1..].starts_with(' ')).map(|e| {
                    self.add(&after[1..1 + e], faces, Inks { text: inks.strong, ..inks }, link);
                    e + 2
                }),
                _ => after.find('>').map(|e| {
                    self.link(&after[1..e], &after[1..e], faces, inks);
                    e + 1
                }),
            };
            match taken {
                Some(n) => rest = &after[n..],
                None => {
                    // A mark with no end is text.
                    let n = after.chars().next().map_or(1, char::len_utf8);
                    self.job.append(&after[..n], 0.0, look(inks.text));
                    rest = &after[n..];
                }
            }
        }
    }

    fn link(&mut self, words: &str, to: &str, faces: &Faces, inks: Inks) {
        let from = self.job.text.chars().count();
        self.add(words, faces, inks, true);
        self.links.push((from..self.job.text.chars().count(), to.to_string()));
    }

    /// Put `ground` behind each place `find` ([`lower`] case) stands at.
    pub(super) fn mark(&mut self, find: &str, ground: egui::Color32) {
        let found: Vec<_> = places(&lower(&self.job.text), find).collect();
        if found.is_empty() {
            return;
        }
        let mut out = Vec::with_capacity(self.job.sections.len() + 2 * found.len());
        for section in std::mem::take(&mut self.job.sections) {
            let (mut from, last) = (usize::from(section.byte_range.start), usize::from(section.byte_range.end));
            let mut lead = section.leading_space;
            let mut put = |range: std::ops::Range<usize>, marked: bool| {
                if !range.is_empty() {
                    let mut format = section.format.clone();
                    if marked {
                        format.background = ground;
                    }
                    out.push(egui::text::LayoutSection {
                        leading_space: std::mem::take(&mut lead),
                        byte_range: range.start.into()..range.end.into(),
                        format,
                    });
                }
            };
            for f in &found {
                let (start, end) = (f.start.clamp(from, last), f.end.clamp(from, last));
                put(from..start, false);
                put(start..end, true);
                from = end;
            }
            put(from..last, false);
        }
        self.job.sections = out;
    }
}

/// `[words](to)` at the start of `text`: the words, where it goes, and how long it is.
fn bracketed(text: &str) -> Option<(&str, &str, usize)> {
    let words = text.strip_prefix('[')?;
    let end = words.find(']')?;
    let to = words[end + 1..].strip_prefix('(')?;
    let close = to.find(')')?;
    Some((&words[..end], &to[..close], end + close + 4))
}

/// The picture a line is, `![words](path)`: its words and its path.
fn picture(line: &str) -> Option<(&str, &str)> {
    let (words, path, n) = bracketed(line.strip_prefix('!')?)?;
    (n + 1 == line.len()).then_some((words, path))
}

/// Every link of `text`, and whether it is a picture.
#[cfg(test)]
pub(super) fn links(text: &str) -> Vec<(bool, String)> {
    let mut fenced = false;
    let mut out = Vec::new();
    // A link's words may run on over the end of a line.
    let mut block = String::new();
    for line in text.lines().chain([""]) {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if let Some((_, path)) = picture(line.trim()) {
            out.push((true, path.to_string()));
        } else if !line.trim().is_empty() && !fenced {
            block.push_str(line.trim());
            block.push(' ');
            continue;
        }
        let ink = egui::Color32::PLACEHOLDER;
        let mut words = Words::default();
        words.add(&std::mem::take(&mut block), &Faces::default(), Inks { text: ink, strong: ink, code: ink, link: ink }, false);
        out.extend(words.links.into_iter().map(|(_, to)| (false, to)));
    }
    out
}

/// Where the characters `chars` of `galley`, drawn at `at`, are: a rectangle for each line they are on.
pub(super) fn parts(galley: &egui::Galley, at: egui::Pos2, chars: &std::ops::Range<usize>) -> Vec<egui::Rect> {
    let mut first = 0;
    let mut out = Vec::new();
    for row in &galley.rows {
        let n = row.glyphs.len();
        let (from, to) = (chars.start.saturating_sub(first).min(n), chars.end.saturating_sub(first).min(n));
        let on = row.glyphs[from..to].iter().map(|g| g.logical_rect()).reduce(|a, b| a.union(b));
        out.extend(on.map(|r| r.translate(at.to_vec2() + row.pos.to_vec2())));
        first += n + usize::from(row.ends_with_newline);
    }
    out
}

/// The link `words` over `rects`, the parts of one text. Returns whether it was clicked.
pub(super) fn link(ui: &egui::Ui, id: egui::Id, rects: &[egui::Rect], words: &str, to: &str) -> bool {
    let mut clicked = false;
    for (part, rect) in rects.iter().enumerate() {
        // The keyboard and a screen reader have a link once, however many lines it is on.
        let sense = if part == 0 { egui::Sense::click() } else { egui::Sense::CLICK };
        let mut r = ui.interact(*rect, id.with(part), sense).on_hover_cursor(egui::CursorIcon::PointingHand);
        if part == 0 {
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, words));
            ecad_widgets::prim::author_id(&r, &format!("ecad.help.link.{to}"));
        }
        if to.contains("://") {
            r = r.on_hover_text(to);
        }
        if r.has_focus() {
            let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.accent));
            ui.painter().rect_stroke(rect.expand(1.0), 2.0, edge, egui::StrokeKind::Outside);
        }
        clicked |= r.clicked();
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_end_where_they_are_closed_and_an_open_one_is_text() {
        let c = ecad_widgets::color(ecad_widgets::SHELL.text);
        let inks = Inks { text: c, strong: c, code: c, link: c };
        let mut w = Words::default();
        w.add("a [**x** y](e.md) **b** `c` [d] [e](f.md#g) ** open *so* 2 * 3", &Faces::default(), inks, false);
        assert_eq!(w.job.text, "a x y b c [d] e ** open so 2 * 3");
        assert_eq!(w.links, [(2..5, "e.md".to_string()), (14..15, "f.md#g".to_string())]);
    }

    #[test]
    fn a_picture_is_a_line_of_its_own() {
        assert_eq!(picture("![Two words](../a/b.png)"), Some(("Two words", "../a/b.png")));
        assert_eq!(picture("![Two](b.png) and more"), None);
    }

    /// A line goes on with the paragraph or the item over it, and a table's first row is its heading.
    #[test]
    fn a_guide_is_read_into_its_blocks() {
        let text =
            "# Top\nOne **two**\nthree.\n- a\n  b\n  - in it\n2. c\n\n| A | B |\n|---|:-:|\n| `x \\| y` | [z](z.md) |\n```\n# not one\n```\n> said";
        let read: Vec<_> = blocks(text).into_iter().map(|b| (b.kind, b.plain)).collect();
        let want = [
            (Kind::Heading(1), "Top"),
            (Kind::Para, "One two three."),
            (Kind::Item("\u{2022}".into(), 1), "a b"),
            (Kind::Item("\u{2022}".into(), 2), "in it"),
            (Kind::Item("2.".into(), 1), "c"),
            (Kind::Head, "A\nB"),
            (Kind::Row, "x | y\nz"),
            (Kind::Code, "# not one"),
            (Kind::Para, "said"),
        ];
        assert_eq!(read, want.map(|(k, t)| (k, t.to_string())));
    }

    /// A found word is marked where it stands, over the end of a bold run too, and nothing else of the text changes.
    #[test]
    fn a_found_word_is_marked_in_the_text() {
        let (c, ground) = (ecad_widgets::color(ecad_widgets::SHELL.text), ecad_widgets::color(ecad_widgets::SHELL.accent));
        let mut w = Words::default();
        let faces = Faces { bold: egui::FontId { size: 9.0, ..Default::default() }, ..Faces::default() };
        w.add("a **Wi**re, a wire", &faces, Inks { text: c, strong: c, code: c, link: c }, false);
        let text = w.job.text.clone();
        let said = |s: &egui::text::LayoutSection| text[s.byte_range.start.into()..s.byte_range.end.into()].to_string();
        w.mark("wire", ground);
        assert_eq!(w.job.text, text);
        let marked: Vec<_> = w.job.sections.iter().filter(|s| s.format.background == ground).map(|s| said(s)).collect();
        assert_eq!(marked, ["Wi", "re", "wire"]);
        let all: String = w.job.sections.iter().map(|s| said(s)).collect();
        assert_eq!(all, text);
    }
}
