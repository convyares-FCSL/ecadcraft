//! A guide's text on the screen: headings, paragraphs, lists, tables row by row, pictures and links.

use ecad_widgets::tokens::{line, space, ui_type};
use eframe::egui::{self, text::LayoutJob};

use super::links;
use super::pictures::Pictures;
use crate::shell::bar;

/// The widest a guide's text runs: longer lines are hard to read.
const TEXT_W: f32 = 860.0;

/// The colours of a guide's text.
#[derive(Clone, Copy)]
struct Inks {
    text: egui::Color32,
    strong: egui::Color32,
    code: egui::Color32,
    link: egui::Color32,
}

/// Text with its marks read, and its links: which of its characters each one is, and where it goes.
#[derive(Default)]
struct Words {
    job: LayoutJob,
    links: Vec<(std::ops::Range<usize>, String)>,
}

impl Words {
    /// `text`, its inline marks (`**bold**`, `` `code` ``, `[words](link)`, `<address>`) read. `link`: these are a link's words.
    fn add(&mut self, text: &str, font: &egui::FontId, inks: Inks, link: bool) {
        let look = |color: egui::Color32| {
            let color = if link { inks.link } else { color };
            let underline = if link { egui::Stroke::new(line::HAIRLINE_PX, color) } else { egui::Stroke::NONE };
            egui::TextFormat { font_id: font.clone(), color, underline, ..Default::default() }
        };
        let mut rest = text;
        while !rest.is_empty() {
            // The nearest mark decides what the next run is.
            let next = [("**", 0u8), ("`", 1), ("[", 2), ("<http", 3)].into_iter().filter_map(|(m, k)| rest.find(m).map(|i| (i, k))).min();
            let Some((i, kind)) = next else {
                self.job.append(rest, 0.0, look(inks.text));
                break;
            };
            self.job.append(&rest[..i], 0.0, look(inks.text));
            let after = &rest[i..];
            let taken = match kind {
                0 => after[2..].find("**").map(|e| {
                    // A link or code may stand in it.
                    self.add(&after[2..2 + e], font, Inks { text: inks.strong, ..inks }, link);
                    e + 4
                }),
                1 => after[1..].find('`').map(|e| {
                    self.job.append(&after[1..1 + e], 0.0, look(inks.code));
                    e + 2
                }),
                2 => bracketed(after).map(|(words, to, n)| {
                    self.link(words, to, font, inks);
                    n
                }),
                _ => after.find('>').map(|e| {
                    self.link(&after[1..e], &after[1..e], font, inks);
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

    fn link(&mut self, words: &str, to: &str, font: &egui::FontId, inks: Inks) {
        let from = self.job.text.chars().count();
        self.add(words, font, inks, true);
        self.links.push((from..self.job.text.chars().count(), to.to_string()));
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
        words.add(&std::mem::take(&mut block), &egui::FontId::default(), Inks { text: ink, strong: ink, code: ink, link: ink }, false);
        out.extend(words.links.into_iter().map(|(_, to)| (false, to)));
    }
    out
}

/// What a guide is drawn with, and the link clicked in it.
struct Page<'a> {
    inks: Inks,
    /// How wide its lines run.
    wide: f32,
    pictures: &'a mut Pictures,
    clicked: Option<String>,
}

impl Page<'_> {
    /// `text` in the width there is, its links to click.
    fn words(&mut self, ui: &mut egui::Ui, text: &str, style: ui_type::TypeStyle, inks: Inks) -> egui::Response {
        let mut words = Words::default();
        words.add(text, &bar::font(ui, style), inks, false);
        let label = egui::Label::new(words.job).wrap();
        if words.links.is_empty() {
            return ui.add(label);
        }
        let (at, galley, r) = label.layout_in_ui(ui);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, galley.text()));
        if ui.is_rect_visible(r.rect) {
            egui::text_selection::LabelSelectionState::label_text_selection(ui, &r, at, galley.clone(), inks.text, egui::Stroke::NONE);
        }
        for (i, (chars, to)) in words.links.iter().enumerate() {
            if link(ui, r.id.with(i), &parts(&galley, at, chars), &galley.text().chars().skip(chars.start).take(chars.len()).collect::<String>(), to)
            {
                self.clicked = Some(to.clone());
            }
        }
        r
    }

    fn para(&mut self, ui: &mut egui::Ui, text: &str, style: ui_type::TypeStyle, lead: f32, inks: Inks) -> egui::Response {
        // Wrapped at the reading width, whatever the panel's.
        let wide = (self.wide - lead).max(40.0);
        egui::Frame::new()
            .inner_margin(egui::Margin { left: lead as i8, ..Default::default() })
            .show(ui, |ui| {
                ui.set_max_width(wide);
                self.words(ui, text, style, inks);
            })
            .response
    }

    /// The paragraph and the list item read so far, drawn; both are then empty.
    fn flush(&mut self, ui: &mut egui::Ui, block: &mut String, item: &mut Option<(String, String)>) {
        if !block.trim().is_empty() {
            self.para(ui, block.trim(), ui_type::BODY, 0.0, self.inks);
            ui.add_space(space::M);
        }
        block.clear();
        if let Some((mark, words)) = item.take() {
            ui.horizontal_top(|ui| {
                ui.add_space(space::M);
                ui.label(egui::RichText::new(mark).font(bar::font(ui, ui_type::BODY)).color(self.inks.text));
                ui.vertical(|ui| {
                    ui.set_max_width((self.wide - 48.0).max(40.0));
                    self.words(ui, words.trim(), ui_type::BODY, self.inks);
                });
            });
            ui.add_space(space::XS);
        }
    }
}

/// Where the characters `chars` of `galley`, drawn at `at`, are: a rectangle for each line they are on.
fn parts(galley: &egui::Galley, at: egui::Pos2, chars: &std::ops::Range<usize>) -> Vec<egui::Rect> {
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
fn link(ui: &egui::Ui, id: egui::Id, rects: &[egui::Rect], words: &str, to: &str) -> bool {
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

/// Draw `text`, a guide, scrolled to its heading `to`, counted from the first, when one is given. Returns the link clicked.
pub(super) fn show(ui: &mut egui::Ui, text: &str, to: Option<usize>, pictures: &mut Pictures) -> Option<String> {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let inks = Inks { text: col(s.text_2), strong: col(s.text), code: col(s.accent_text), link: col(s.accent_text) };
    let mut page = Page { inks, wide: ui.available_width().min(TEXT_W), pictures, clicked: None };
    let mut block = String::new();
    let mut fenced = false;
    let mut headings = 0;
    // A list item's mark and its own text, joined with the lines that continue it.
    let mut item: Option<(String, String)> = None;
    for line in text.lines() {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            page.flush(ui, &mut block, &mut item);
            fenced = !fenced;
            continue;
        }
        if fenced {
            ui.scope(|ui| {
                ui.set_max_width(page.wide);
                ui.add(egui::Label::new(egui::RichText::new(t).font(bar::font(ui, ui_type::SMALL)).color(inks.code)).wrap());
            });
            continue;
        }
        let lead = t.trim_start();
        let numbered = lead.split_once(". ").filter(|(n, _)| n.len() <= 2 && ecad_model::naming::words::is_digits(n));
        if let Some((depth, words)) = links::heading(lead) {
            page.flush(ui, &mut block, &mut item);
            let (style, above, below) = match depth {
                1 => (ui_type::OBJECT, 0.0, space::M),
                2 => (ui_type::TITLE, space::M, space::S),
                _ => (ui_type::BODY_EMPHASIS, space::S, space::XS),
            };
            ui.add_space(above);
            let drawn = page.para(ui, words, style, 0.0, Inks { text: inks.strong, ..inks });
            if to == Some(headings) {
                ui.scroll_to_rect_animation(drawn.rect, Some(egui::Align::TOP), egui::style::ScrollAnimation::none());
            }
            headings += 1;
            ui.add_space(below);
        } else if let Some((words, path)) = picture(lead) {
            page.flush(ui, &mut block, &mut item);
            page.pictures.show(ui, path, words, page.wide);
            ui.add_space(space::M);
        } else if let Some(words) = lead.strip_prefix("- ").or_else(|| lead.strip_prefix("* ")) {
            page.flush(ui, &mut block, &mut item);
            item = Some(("\u{2022}".into(), words.to_string()));
        } else if let Some((n, words)) = numbered {
            page.flush(ui, &mut block, &mut item);
            item = Some((format!("{n}."), words.to_string()));
        } else if lead.starts_with('|') {
            page.flush(ui, &mut block, &mut item);
            // A table's rule line is not shown; each row is its cells, the first in bold.
            if lead.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                continue;
            }
            let cells: Vec<&str> = lead.trim_matches('|').split('|').map(str::trim).collect();
            let row = cells
                .iter()
                .enumerate()
                .map(|(i, c)| if i == 0 && !c.contains("**") { format!("**{c}**") } else { (*c).to_string() })
                .collect::<Vec<_>>()
                .join("  \u{b7}  ");
            page.para(ui, &row, ui_type::BODY, space::M, inks);
            ui.add_space(space::XS);
        } else if lead.is_empty() {
            page.flush(ui, &mut block, &mut item);
        } else if let Some((_, words)) = item.as_mut() {
            words.push(' ');
            words.push_str(lead);
        } else {
            block.push_str(lead);
            block.push(' ');
        }
    }
    page.flush(ui, &mut block, &mut item);
    page.clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_end_where_they_are_closed_and_an_open_one_is_text() {
        let c = ecad_widgets::color(ecad_widgets::SHELL.text);
        let inks = Inks { text: c, strong: c, code: c, link: c };
        let mut w = Words::default();
        w.add("a [**x** y](e.md) **b** `c` [d] [e](f.md#g) ** open", &egui::FontId::default(), inks, false);
        assert_eq!(w.job.text, "a x y b c [d] e ** open");
        assert_eq!(w.links, [(2..5, "e.md".to_string()), (14..15, "f.md#g".to_string())]);
    }

    #[test]
    fn a_picture_is_a_line_of_its_own() {
        assert_eq!(picture("![Two words](../a/b.png)"), Some(("Two words", "../a/b.png")));
        assert_eq!(picture("![Two](b.png) and more"), None);
    }
}
