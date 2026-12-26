//! Help: the user guides, read inside ECAD. The guides are the files of `docs/user`, built into the program,
//! so what Help shows is the guide of this build and needs nothing else on the computer. Home's **Help** view
//! lists them in groups at the left and shows the picked one at the right; Home's search box filters the list
//! to the guides whose title or text holds what is typed. F1 opens the guide of the workspace shown.
//!
//! # Semantics
//! - The text is shown plainly: headings, paragraphs, lists, tables row by row, bold and `code`. A link shows
//!   its words; it does not open.
//! - The guides are in English. In another interface language a line at the top says so.
//!
//! Excludes: pictures, links between guides, marking the words found inside a guide.

use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, text::LayoutJob};

use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::{Tab, Workspace};

/// The list's width.
const LIST_W: f32 = 240.0;
/// The widest a guide's text runs: longer lines are hard to read.
const TEXT_W: f32 = 860.0;
const ROW_H: f32 = 26.0;

/// One guide: its group, its title, its file's name and its text.
pub(crate) struct Guide {
    pub(crate) group: &'static str,
    pub(crate) title: &'static str,
    pub(crate) file: &'static str,
    text: &'static str,
}

macro_rules! guide {
    ($group:literal, $title:literal, $file:literal) => {
        Guide { group: $group, title: $title, file: $file, text: include_str!(concat!("../../../../docs/user/", $file, ".md")) }
    };
}

/// Every guide, in the order listed.
pub(crate) const GUIDES: &[Guide] = &[
    guide!("Start", "Quick start", "quick-start"),
    guide!("Start", "The workspace", "workspace"),
    guide!("Start", "The panels", "panels"),
    guide!("Start", "Projects", "projects"),
    guide!("Drawing", "Drawing", "drawing"),
    guide!("Drawing", "Pages", "pages"),
    guide!("Drawing", "Devices", "devices"),
    guide!("Drawing", "Connectors", "connectors"),
    guide!("Drawing", "References", "references"),
    guide!("Drawing", "Locations", "locations"),
    guide!("Drawing", "Properties", "properties"),
    guide!("Drawing", "Styles", "styles"),
    guide!("Data", "Wires", "wires"),
    guide!("Data", "Cables", "cables"),
    guide!("Data", "Terminal strips", "terminal-strips"),
    guide!("Data", "PLC", "plc"),
    guide!("Data", "Circuits", "circuits"),
    guide!("Data", "Power and heat", "power"),
    guide!("Data", "Checks", "checks"),
    guide!("Panels", "Panel layout", "panel-layout"),
    guide!("Panels", "Panel layout in 3D", "panel-3d"),
    guide!("Release", "Publish", "publish"),
    guide!("Release", "Reports", "reports"),
    guide!("Release", "Labels", "labels"),
    guide!("Release", "Releases", "releases"),
    guide!("Project", "Library", "library"),
    guide!("Project", "History", "history"),
    guide!("Project", "Saving", "saving"),
    guide!("Project", "Recovery", "recovery"),
    guide!("Project", "Agent access", "agent-access"),
];

/// Whether guide `g` holds `find` (lower case) in its title, in either language, or in its text.
fn holds(i: usize, g: &Guide, find: &str) -> bool {
    static TEXTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let texts = TEXTS.get_or_init(|| GUIDES.iter().map(|g| g.text.to_lowercase()).collect());
    crate::text::label(g.title).to_lowercase().contains(find)
        || g.title.to_lowercase().contains(find)
        || texts.get(i).is_some_and(|t| t.contains(find))
}

/// The guide's place in [`GUIDES`] by its file name.
fn guide_at(file: &str) -> usize {
    GUIDES.iter().position(|g| g.file == file).unwrap_or(0)
}

/// The guide for a workspace and its tab.
pub(crate) fn guide_for(w: Workspace, tab: Tab) -> usize {
    guide_at(match (w, tab) {
        (Workspace::Draw, Tab::Pages) => "pages",
        (Workspace::Draw, Tab::Check) => "checks",
        (Workspace::Draw, _) => "drawing",
        (Workspace::Devices, _) => "devices",
        (Workspace::Terminals, _) => "terminal-strips",
        (Workspace::Plc, _) => "plc",
        (Workspace::Wiring, Tab::Cables) => "cables",
        (Workspace::Wiring, _) => "wires",
        (Workspace::Panels, Tab::ThreeD) => "panel-3d",
        (Workspace::Panels, _) => "panel-layout",
        (Workspace::Calculations, _) => "power",
        (Workspace::Library, _) => "library",
        (Workspace::Release, Tab::Revisions) => "releases",
        (Workspace::Release, _) => "publish",
    })
}

/// A line's inline marks (`**bold**`, `` `code` ``, `[words](link)`) as runs of text.
fn inline(job: &mut LayoutJob, text: &str, font: egui::FontId, ink: egui::Color32, strong: egui::Color32, code: egui::Color32) {
    let plain = egui::TextFormat { font_id: font.clone(), color: ink, ..Default::default() };
    let bold = egui::TextFormat { font_id: font.clone(), color: strong, ..Default::default() };
    let mono = egui::TextFormat { font_id: font, color: code, ..Default::default() };
    let mut rest = text;
    while !rest.is_empty() {
        // The nearest mark decides what the next run is.
        let next = [("**", 0u8), ("`", 1), ("[", 2)].into_iter().filter_map(|(m, k)| rest.find(m).map(|i| (i, k))).min();
        let Some((i, kind)) = next else {
            job.append(rest, 0.0, plain.clone());
            break;
        };
        job.append(&rest[..i], 0.0, plain.clone());
        let after = &rest[i..];
        let taken = match kind {
            0 => after[2..].find("**").map(|e| {
                job.append(&after[2..2 + e], 0.0, bold.clone());
                e + 4
            }),
            1 => after[1..].find('`').map(|e| {
                job.append(&after[1..1 + e], 0.0, mono.clone());
                e + 2
            }),
            _ => after.find("](").and_then(|m| {
                after[m..].find(')').map(|e| {
                    job.append(&after[1..m], 0.0, plain.clone());
                    m + e + 1
                })
            }),
        };
        match taken {
            Some(n) => rest = &after[n..],
            None => {
                // A mark with no end is text.
                let n = after.chars().next().map_or(1, char::len_utf8);
                job.append(&after[..n], 0.0, plain.clone());
                rest = &after[n..];
            }
        }
    }
}

/// Draw `text`, a guide, as plain reading text.
fn guide_text(ui: &mut egui::Ui, text: &str) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let (ink, strong, code) = (col(s.text_2), col(s.text), col(s.accent_text));
    let wrap = ui.available_width().min(TEXT_W);
    let para = |ui: &mut egui::Ui, text: &str, style: ui_type::TypeStyle, lead: f32, head: bool| {
        let mut job = LayoutJob::default();
        inline(&mut job, text, bar::font(ui, style), if head { strong } else { ink }, strong, code);
        // Wrapped at the reading width, whatever the panel's.
        egui::Frame::new().inner_margin(egui::Margin { left: lead as i8, ..Default::default() }).show(ui, |ui| {
            ui.set_max_width((wrap - lead).max(40.0));
            ui.add(egui::Label::new(job).wrap());
        });
    };
    let mut block = String::new();
    let mut fenced = false;
    let flush = |ui: &mut egui::Ui, block: &mut String| {
        if !block.trim().is_empty() {
            para(ui, block.trim(), ui_type::BODY, 0.0, false);
            ui.add_space(space::M);
        }
        block.clear();
    };
    // A list item's own text, joined with the lines that continue it.
    let mut item: Option<(String, String)> = None;
    let end_item = |ui: &mut egui::Ui, item: &mut Option<(String, String)>| {
        if let Some((mark, words)) = item.take() {
            ui.horizontal_top(|ui| {
                ui.add_space(space::M);
                ui.label(egui::RichText::new(mark).font(bar::font(ui, ui_type::BODY)).color(ink));
                let mut job = LayoutJob::default();
                inline(&mut job, words.trim(), bar::font(ui, ui_type::BODY), ink, strong, code);
                ui.vertical(|ui| {
                    ui.set_max_width((wrap - 48.0).max(40.0));
                    ui.add(egui::Label::new(job).wrap());
                });
            });
            ui.add_space(space::XS);
        }
    };
    for line in text.lines() {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            fenced = !fenced;
            continue;
        }
        if fenced {
            ui.scope(|ui| {
                ui.set_max_width(wrap);
                ui.add(egui::Label::new(egui::RichText::new(t).font(bar::font(ui, ui_type::SMALL)).color(code)).wrap());
            });
            continue;
        }
        let lead = t.trim_start();
        let numbered = lead.split_once(". ").filter(|(n, _)| n.len() <= 2 && ecad_model::naming::words::is_digits(n));
        if let Some(h) = lead.strip_prefix("# ") {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            para(ui, h, ui_type::OBJECT, 0.0, true);
            ui.add_space(space::M);
        } else if let Some(h) = lead.strip_prefix("## ") {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            ui.add_space(space::M);
            para(ui, h, ui_type::TITLE, 0.0, true);
            ui.add_space(space::S);
        } else if let Some(h) = lead.strip_prefix("### ") {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            ui.add_space(space::S);
            para(ui, h, ui_type::BODY_EMPHASIS, 0.0, true);
            ui.add_space(space::XS);
        } else if let Some(words) = lead.strip_prefix("- ").or_else(|| lead.strip_prefix("* ")) {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            item = Some(("\u{2022}".into(), words.to_string()));
        } else if let Some((n, words)) = numbered {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            item = Some((format!("{n}."), words.to_string()));
        } else if lead.starts_with('|') {
            flush(ui, &mut block);
            end_item(ui, &mut item);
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
            para(ui, &row, ui_type::BODY, space::M, false);
            ui.add_space(space::XS);
        } else if lead.is_empty() {
            flush(ui, &mut block);
            end_item(ui, &mut item);
        } else if let Some((_, words)) = item.as_mut() {
            words.push(' ');
            words.push_str(lead);
        } else {
            block.push_str(lead);
            block.push(' ');
        }
    }
    flush(ui, &mut block);
    end_item(ui, &mut item);
}

impl App {
    /// Open Help at the guide of the workspace shown (Quick start with no project open).
    pub fn open_help(&mut self) {
        self.shell.home.guide = if self.project_open() { guide_for(self.shell.state.workspace, self.shell.state.tab()) } else { 0 };
        self.shell.home.view = crate::shell::home::View::Learn;
        self.shell.home.open = true;
    }
}

/// Home's Help view in `ui`: the guides in groups at the left, the picked guide at the right.
pub(crate) fn view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let find = t.shell.home.guides.trim().to_lowercase();
    let picked = t.shell.home.guide.min(GUIDES.len() - 1);
    let mut pick = None;
    let rect = ui.available_rect_before_wrap();
    let list = egui::Rect::from_min_size(rect.min, egui::vec2(LIST_W, rect.height()));
    let text = egui::Rect::from_min_max(egui::pos2(list.right() + space::XL, rect.top()), rect.max);
    ui.painter().vline(list.right() + space::M, rect.y_range(), egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, col(s.line)));
    crate::shell::in_rect(ui, list, "ecad.help.list", |ui| {
        // The guides under their group names, one row each; the group name is a row of its own.
        let mut lines: Vec<Option<usize>> = Vec::new();
        let mut group = "";
        for (i, g) in GUIDES.iter().enumerate() {
            if !find.is_empty() && !holds(i, g, &find) {
                continue;
            }
            if g.group != group {
                group = g.group;
                lines.push(None);
            }
            lines.push(Some(i));
        }
        let jump = lines.iter().position(|l| *l == Some(picked)).filter(|_| find.is_empty());
        ui.add_space(space::M);
        if lines.is_empty() {
            ui.label(
                egui::RichText::new(ecad_text_macros::tr!("shell.help.no_guide_has_that_in_its"))
                    .font(bar::font(ui, ui_type::SMALL))
                    .color(col(s.text_3)),
            );
        }
        ecad_widgets::paging::list(ui, egui::Id::unique("ecad.help.list.scroll"), lines.len(), ROW_H, jump, |ui, row| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let Some(line) = lines.get(row) else { return };
            let Some(i) = *line else {
                // The group name: the one of the next guide under it.
                if let Some(g) = lines.get(row + 1).and_then(|l| l.and_then(|i| GUIDES.get(i))) {
                    ui.label(egui::RichText::new(crate::text::label(g.group)).font(bar::font(ui, ui_type::CAPTION)).color(col(s.text_3)));
                }
                return;
            };
            let Some(g) = GUIDES.get(i) else { return };
            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
            let on = i == picked;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, crate::text::label(g.title)));
            ecad_widgets::prim::author_id(&resp, &format!("ecad.help.guide.{}", g.file));
            if on {
                ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), col(s.accent_soft));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), col(s.hover));
            }
            bar::text_at(ui, r.left() + space::M, r.center().y, crate::text::label(g.title), ui_type::BODY, col(if on { s.text } else { s.text_2 }));
            if resp.clicked() {
                pick = Some(i);
            }
        });
    });
    crate::shell::in_rect(ui, text, "ecad.help.text", |ui| {
        egui::ScrollArea::vertical().id_salt(("ecad.help.text.scroll", picked)).auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(space::L);
            if crate::text::current() != "en" {
                ui.label(
                    egui::RichText::new(ecad_text_macros::tr!("shell.help.the_guides_are_in_english_for"))
                        .font(bar::font(ui, ui_type::SMALL))
                        .color(col(s.text_3)),
                );
                ui.add_space(space::S);
            }
            guide_text(ui, GUIDES[picked].text);
            ui.add_space(space::XL);
        });
    });
    if let Some(i) = pick {
        t.shell.home.guide = i;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_end_where_they_are_closed_and_an_open_one_is_text() {
        let mut job = LayoutJob::default();
        let c = ecad_widgets::color(ecad_widgets::SHELL.text);
        inline(&mut job, "a **b** `c` [d](e.md) and ** open", egui::FontId::default(), c, c, c);
        assert_eq!(job.text, "a b c d and ** open");
    }
}
