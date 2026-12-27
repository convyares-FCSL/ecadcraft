//! Help: the user guides, read inside ECAD. The guides are the files of `docs/user`, built into the program,
//! so what Help shows is the guide of this build and needs nothing else on the computer. Home's **Help** view
//! lists them in groups at the left and shows the picked one at the right; Home's search box filters the list
//! to the guides that hold what is typed, those with it in their title first, then the checks. F1 opens the guide of the workspace shown.
//!
//! The checks are listed too, by their groups: each opens at its own heading. A group has a page of its own, or a
//! table in the Checks guide. A row's **?** on the Checks screen opens the check it is of ([`App::open_help_on`]).
//!
//! # Semantics
//! - The text is shown plainly: headings, paragraphs, lists, tables row by row, bold and `code`. A link shows
//!   its words; it does not open.
//! - The guides are in English. In another interface language a line at the top says so.
//! - A check's topic is the heading with the check's own words ([`CheckKind::words`]). One with no topic opens at its
//!   group.
//!
//! Excludes: pictures, links between guides, marking the words found inside a guide.

use ecad_model::objects::checks::{CheckGroup, CheckKind};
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

/// The group of the pages about checks: the list shows the groups of checks under it, and the checks under theirs.
const CHECKS: &str = "Checks";

/// The page that has the topics of a group of checks, by its file name.
fn page_of(group: CheckGroup) -> usize {
    guide_at(match group {
        CheckGroup::Faults => "checks/wiring",
        CheckGroup::Wires => "checks/nets",
        CheckGroup::Devices => "checks/devices",
        CheckGroup::Parts => "checks/parts",
        CheckGroup::Ratings => "checks/ratings",
        CheckGroup::TerminalStrips => "checks/terminals",
        CheckGroup::Cables => "checks/cables",
        CheckGroup::Plc => "checks/plc",
        CheckGroup::Connectors => "checks/connectors",
        CheckGroup::Pages => "checks/pages",
        CheckGroup::Panel => "checks/panel",
        CheckGroup::Power => "checks/power",
    })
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
    guide!("Checks", "Wiring that can't work", "checks/wiring"),
    guide!("Checks", "Wires, nets and numbers", "checks/nets"),
    guide!("Checks", "Devices, tags, locations and functions", "checks/devices"),
    guide!("Checks", "Parts and the BOM", "checks/parts"),
    guide!("Checks", "Ratings", "checks/ratings"),
    guide!("Checks", "Terminal strips", "checks/terminals"),
    guide!("Checks", "Cables", "checks/cables"),
    guide!("Checks", "PLC", "checks/plc"),
    guide!("Checks", "Connectors", "checks/connectors"),
    guide!("Checks", "Pages, styles and title blocks", "checks/pages"),
    guide!("Checks", "Panel layout", "checks/panel"),
    guide!("Checks", "Power and heat", "checks/power"),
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

/// Whether guide `g` holds `find` (lower case) in its title, in either language.
fn titled(g: &Guide, find: &str) -> bool {
    crate::text::label(g.title).to_lowercase().contains(find) || g.title.to_lowercase().contains(find)
}

/// Whether guide `i` holds `find` (lower case) in its text.
fn tells(i: usize, find: &str) -> bool {
    static TEXTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let texts = TEXTS.get_or_init(|| GUIDES.iter().map(|g| g.text.to_lowercase()).collect());
    texts.get(i).is_some_and(|t| t.contains(find))
}

/// The guide's place in [`GUIDES`] by its file name.
fn guide_at(file: &str) -> usize {
    GUIDES.iter().position(|g| g.file == file).unwrap_or(0)
}

/// A check or a group of checks, as the list picks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Group(CheckGroup),
    Check(CheckKind),
}

impl Topic {
    fn group(self) -> CheckGroup {
        match self {
            Topic::Group(g) => g,
            Topic::Check(k) => k.group(),
        }
    }

    /// The guide it is in and its heading there; no heading for a group, whose page is its own.
    fn place(self) -> (usize, Option<&'static str>) {
        let heading = match self {
            Topic::Group(_) => None,
            Topic::Check(k) => Some(k.words()),
        };
        (page_of(self.group()), heading)
    }
}

/// A row of Help's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Head(&'static str),
    Guide(usize),
    Topic(Topic),
}

/// The list's rows with `find` (lower case) typed and `topic` picked. With nothing typed: every guide under its group, and
/// under Checks each group of checks, the picked one with its checks below it. Else what is found, the nearest first: the
/// guides with it in their title, those with it in their text, then the checks.
fn lines(find: &str, topic: Option<Topic>) -> Vec<Line> {
    let mut checks = check_lines(find, topic);
    if !checks.is_empty() {
        checks.insert(0, Line::Head(CHECKS));
    }
    let guides = GUIDES.iter().enumerate().filter(|(_, g)| g.group != CHECKS);
    if !find.is_empty() {
        let (first, rest): (Vec<_>, Vec<_>) = guides.partition(|(_, g)| titled(g, find));
        let rest = rest.into_iter().filter(|(i, _)| tells(*i, find));
        return first.into_iter().chain(rest).map(|(i, _)| Line::Guide(i)).chain(checks).collect();
    }
    let mut out = Vec::new();
    let mut group = "";
    for (i, g) in GUIDES.iter().enumerate() {
        if g.group != group {
            group = g.group;
            if group == CHECKS {
                out.append(&mut checks);
            } else {
                out.push(Line::Head(group));
            }
        }
        if group != CHECKS {
            out.push(Line::Guide(i));
        }
    }
    out
}

fn check_lines(find: &str, topic: Option<Topic>) -> Vec<Line> {
    let said = |k: &CheckKind| {
        k.name().contains(find) || k.words().to_lowercase().contains(find) || crate::checks::kind_words(*k).to_lowercase().contains(find)
    };
    let mut out = Vec::new();
    for g in CheckGroup::ALL {
        let open = topic.is_some_and(|t| t.group() == g);
        let shown = CheckKind::ALL.iter().filter(|k| k.group() == g && if find.is_empty() { open } else { said(k) });
        let mut kinds: Vec<Line> = shown.map(|k| Line::Topic(Topic::Check(*k))).collect();
        let named = find.is_empty() || g.label().to_lowercase().contains(find) || crate::text::label(g.label()).to_lowercase().contains(find);
        let page = page_of(g);
        if named || !kinds.is_empty() || GUIDES.get(page).is_some_and(|p| titled(p, find) || tells(page, find)) {
            out.push(Line::Topic(Topic::Group(g)));
            out.append(&mut kinds);
        }
    }
    out
}

/// A line's heading: how deep it is (1 to 4) and its words.
fn heading(line: &str) -> Option<(usize, &str)> {
    let words = line.trim().trim_start_matches('#');
    let depth = line.trim().len() - words.len();
    (1..=4).contains(&depth).then(|| words.strip_prefix(' ')).flatten().map(|w| (depth, w.trim()))
}

/// The guide for a workspace and its tab.
pub(crate) fn guide_for(w: Workspace, tab: Tab) -> usize {
    guide_at(match (w, tab) {
        (Workspace::Draw, Tab::Pages) => "pages",
        (Workspace::Draw, Tab::Check) => "checks",
        (Workspace::Draw, _) => "drawing",
        (Workspace::Devices, _) => "devices",
        (Workspace::Terminals, Tab::Connectors) => "connectors",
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

/// Draw `text`, a guide, as plain reading text, scrolled to the heading `to` when one is given.
fn guide_text(ui: &mut egui::Ui, text: &str, to: Option<&str>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let (ink, strong, code) = (col(s.text_2), col(s.text), col(s.accent_text));
    let wrap = ui.available_width().min(TEXT_W);
    let para = |ui: &mut egui::Ui, text: &str, style: ui_type::TypeStyle, lead: f32, head: bool| {
        let mut job = LayoutJob::default();
        inline(&mut job, text, bar::font(ui, style), if head { strong } else { ink }, strong, code);
        // Wrapped at the reading width, whatever the panel's.
        egui::Frame::new()
            .inner_margin(egui::Margin { left: lead as i8, ..Default::default() })
            .show(ui, |ui| {
                ui.set_max_width((wrap - lead).max(40.0));
                ui.add(egui::Label::new(job).wrap());
            })
            .response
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
        if let Some((depth, words)) = heading(lead) {
            flush(ui, &mut block);
            end_item(ui, &mut item);
            let (style, above, below) = match depth {
                1 => (ui_type::OBJECT, 0.0, space::M),
                2 => (ui_type::TITLE, space::M, space::S),
                _ => (ui_type::BODY_EMPHASIS, space::S, space::XS),
            };
            ui.add_space(above);
            let drawn = para(ui, words, style, 0.0, true);
            if to == Some(words) {
                ui.scroll_to_rect_animation(drawn.rect, Some(egui::Align::TOP), egui::style::ScrollAnimation::none());
            }
            ui.add_space(below);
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
        let guide = if self.project_open() { guide_for(self.shell.state.workspace, self.shell.state.tab()) } else { 0 };
        self.show_help(guide, None);
    }

    /// Open Help at what check `kind` means.
    pub fn open_help_on(&mut self, kind: CheckKind) {
        let topic = Topic::Check(kind);
        // What was typed in the search may hide it from the list.
        self.shell.home.guides.clear();
        self.show_help(topic.place().0, Some(topic));
    }

    fn show_help(&mut self, guide: usize, topic: Option<Topic>) {
        let home = &mut self.shell.home;
        (home.guide, home.topic, home.go_to) = (guide, topic, true);
        home.view = crate::shell::home::View::Learn;
        home.open = true;
    }
}

/// One row of the list. Returns whether it was clicked.
fn list_row(ui: &mut egui::Ui, line: Line, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let (words, id, lead) = match line {
        Line::Head(name) => {
            ui.label(egui::RichText::new(crate::text::label(name)).font(bar::font(ui, ui_type::CAPTION)).color(col(s.text_3)));
            return false;
        }
        Line::Guide(i) => {
            let Some(g) = GUIDES.get(i) else { return false };
            (crate::text::label(g.title).to_string(), format!("ecad.help.guide.{}", g.file), space::M)
        }
        Line::Topic(Topic::Group(g)) => (crate::text::label(g.label()).to_string(), format!("ecad.help.checks.{}", g.label()), space::M),
        Line::Topic(Topic::Check(k)) => (crate::checks::kind_words(k), format!("ecad.help.check.{}", k.name()), space::XL),
    };
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &words));
    ecad_widgets::prim::author_id(&resp, &id);
    if on {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), col(s.accent_soft));
    } else if resp.hovered() {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), col(s.hover));
    }
    // A check's words are often longer than the list is wide: cut, with the whole in the tip.
    let mut job = LayoutJob::simple_singleline(words.clone(), bar::font(ui, ui_type::BODY), col(if on { s.text } else { s.text_2 }));
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - lead - space::S).max(0.0));
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    ui.painter().galley(egui::pos2(r.left() + lead, r.center().y - galley.size().y / 2.0), galley, col(s.text_2));
    let resp = if cut { resp.on_hover_text(words) } else { resp };
    resp.clicked()
}

/// Home's Help view in `ui`: the guides in groups at the left, the picked guide at the right.
pub(crate) fn view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let find = t.shell.home.guides.trim().to_lowercase();
    let picked = t.shell.home.guide.min(GUIDES.len() - 1);
    let topic = t.shell.home.topic;
    // Only as it is opened: after that the list and the text stay where they are scrolled.
    let go_to = std::mem::take(&mut t.shell.home.go_to);
    let mut pick = None;
    let rect = ui.available_rect_before_wrap();
    let list = egui::Rect::from_min_size(rect.min, egui::vec2(LIST_W, rect.height()));
    let text = egui::Rect::from_min_max(egui::pos2(list.right() + space::XL, rect.top()), rect.max);
    ui.painter().vline(list.right() + space::M, rect.y_range(), egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, col(s.line)));
    crate::shell::in_rect(ui, list, "ecad.help.list", |ui| {
        let lines = lines(&find, topic);
        let on = topic.map_or(Line::Guide(picked), Line::Topic);
        let jump = lines.iter().position(|l| *l == on).filter(|_| go_to);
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
            if let Some(line) = lines.get(row)
                && list_row(ui, *line, *line == on)
            {
                pick = Some(*line);
            }
        });
    });
    let to = topic.filter(|_| go_to).and_then(|t| t.place().1);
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
            guide_text(ui, GUIDES[picked].text, to);
            ui.add_space(space::XL);
        });
    });
    match pick {
        Some(Line::Guide(i)) => (t.shell.home.guide, t.shell.home.topic) = (i, None),
        Some(Line::Topic(topic)) => t.show_help(topic.place().0, Some(topic)),
        Some(Line::Head(_)) | None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A check with no topic would open Help at the top of a long page: write its topic on its group's page.
    #[test]
    fn every_check_has_its_topic_on_its_groups_page() {
        let headings = |page: usize| GUIDES[page].text.lines().filter_map(heading).filter(|(depth, _)| *depth == 2).map(|(_, words)| words);
        let missing: Vec<_> = CheckKind::ALL.iter().filter(|k| headings(page_of(k.group())).filter(|w| *w == k.words()).count() != 1).collect();
        assert!(missing.is_empty(), "checks with no topic, or with two: {missing:?}");
        for g in CheckGroup::ALL {
            let stray: Vec<_> = headings(page_of(g)).filter(|w| !CheckKind::ALL.iter().any(|k| k.group() == g && k.words() == *w)).collect();
            assert!(stray.is_empty(), "topics of no check of {g:?}: {stray:?}");
        }
    }

    #[test]
    fn a_search_lists_guides_by_title_then_by_text_then_the_checks() {
        let found = lines("cable", None);
        let rank = |l: &Line| match l {
            Line::Guide(i) if titled(&GUIDES[*i], "cable") => 0,
            Line::Guide(_) => 1,
            Line::Head(_) | Line::Topic(_) => 2,
        };
        let ranks: Vec<_> = found.iter().map(rank).collect();
        assert!(ranks.is_sorted(), "{found:?}");
        assert!([0, 1, 2].iter().all(|r| ranks.contains(r)), "{found:?}");
    }

    #[test]
    fn inline_marks_end_where_they_are_closed_and_an_open_one_is_text() {
        let mut job = LayoutJob::default();
        let c = ecad_widgets::color(ecad_widgets::SHELL.text);
        inline(&mut job, "a **b** `c` [d](e.md) and ** open", egui::FontId::default(), c, c, c);
        assert_eq!(job.text, "a b c d and ** open");
    }
}
