//! The page of the checks: a fold for each group, with a table of its checks. A row opens the check's own page.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::objects::checks::{CheckGroup, CheckKind, Severity};
use ecad_text_macros::tr;
use ecad_widgets::prim::SectionHeader;
use ecad_widgets::table::{Align, Cell, cells, read};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, Sense, vec2};

use super::page::Laid;
use super::pictures::Pictures;
use super::text::{Block, Kind};
use super::{blocks_of_check, blocks_of_guide, page_of};
use crate::shell::bar;

/// The widest the tables are.
const TABLE_W: f32 = 1200.0;
/// The parts of a row the check's words, what it means and its severity take.
const PARTS: [f32; 2] = [0.36, 0.54];

/// Which groups are open, and where the words over their tables stand.
#[derive(Default)]
pub(super) struct Folds {
    pub(super) open: [bool; CheckGroup::ALL.len()],
    intros: BTreeMap<usize, Laid>,
}

impl Folds {
    pub(super) fn open(&mut self, group: CheckGroup) {
        if let Some(on) = CheckGroup::ALL.iter().position(|g| *g == group).and_then(|i| self.open.get_mut(i)) {
            *on = true;
        }
    }
}

/// What a click asked for.
#[derive(Default)]
pub(super) struct Asked {
    pub(super) check: Option<CheckKind>,
    pub(super) link: Option<(usize, String)>,
}

/// What the words of a check mean in one sentence: the first of its page.
pub(super) fn in_short(kind: CheckKind) -> &'static str {
    static ALL: OnceLock<BTreeMap<CheckKind, String>> = OnceLock::new();
    let read = |k: CheckKind| {
        let first = blocks_of_check(k).iter().find(|b| b.kind == Kind::Para)?;
        let words = first.plain.split_once(". ").map_or("", |(_, rest)| rest);
        Some(first_sentence(words).to_string())
    };
    let all = ALL.get_or_init(|| CheckKind::ALL.iter().map(|k| (*k, read(*k).unwrap_or_default())).collect());
    all.get(&kind).map_or("", String::as_str)
}

/// `text` up to the end of its first sentence.
fn first_sentence(text: &str) -> &str {
    let ends = text.match_indices(['.', '?', '!']).find(|(i, _)| {
        let mut after = text[i + 1..].chars();
        after.next().is_none_or(|c| c == ' ') && after.next().is_none_or(char::is_uppercase)
    });
    ends.map_or(text, |(i, _)| &text[..=i])
}

/// The words over a group's table: its page up to its first check.
fn intro(group: CheckGroup) -> &'static [Block] {
    let all = blocks_of_guide(page_of(group));
    let from = all.iter().position(|b| b.heading().is_none()).unwrap_or(0);
    let to = all.iter().position(|b| b.heading() == Some(2)).unwrap_or(all.len());
    all.get(from..to).unwrap_or_default()
}

/// Draw the page in a scroll area's `ui`. `to`: the group to bring into view.
pub(super) fn show(ui: &mut egui::Ui, folds: &mut Folds, to: Option<CheckGroup>, pictures: &mut Pictures, drawn: &mut usize) -> Asked {
    let mut asked = Asked::default();
    // Clear of the scroll bar.
    let wide = (ui.available_width() - space::L).min(TABLE_W);
    ui.set_max_width(wide);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.label(
        egui::RichText::new(tr!("cables.list.checks")).font(bar::font(ui, ui_type::DISPLAY)).color(ecad_widgets::color(ecad_widgets::SHELL.text)),
    );
    ui.add_space(space::S);
    ui.label(
        egui::RichText::new(tr!("shell.help.checks_lead")).font(bar::font(ui, ui_type::BODY)).color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
    );
    ui.add_space(space::L);
    let Folds { open, intros } = folds;
    for (group, open) in CheckGroup::ALL.into_iter().zip(open) {
        let kinds = || CheckKind::ALL.iter().copied().filter(move |k| k.group() == group);
        let count = tr!("shell.help.n_checks", n = kinds().count() as u64).to_string();
        let title = crate::text::label(group.label());
        let head = SectionHeader::new(open, title).summary(&count).author_id(&format!("ecad.help.group.{}", group.label())).show(ui);
        if to == Some(group) {
            ui.scroll_to_rect_animation(head.rect, Some(egui::Align::TOP), egui::style::ScrollAnimation::none());
        }
        if !*open {
            ecad_widgets::panel::hairline(ui, head.rect.x_range());
            continue;
        }
        let guide = page_of(group);
        let text = intro(group);
        let run = wide.min(super::page::TEXT_W);
        if !intros.get(&guide).is_some_and(|l| l.fits(ui, run)) {
            intros.insert(guide, Laid::new(ui, text, run, 0));
        }
        if let Some(laid) = intros.get(&guide) {
            let (rect, _) = ui.allocate_exact_size(vec2(wide, laid.height), Sense::hover());
            asked.link = laid.draw(ui, text, rect.min, "", pictures, drawn).map(|l| (guide, l)).or(asked.link);
        }
        let widths = [PARTS[0] * wide, PARTS[1] * wide, (1.0 - PARTS[0] - PARTS[1]) * wide];
        let (row, _) = ui.allocate_exact_size(vec2(wide, size::ROW_TABLE), Sense::hover());
        let titles = [tr!("shell.help.what_checks_says"), tr!("shell.help.in_short"), tr!("checks.list.severity")];
        ui.push_id(guide, |ui| read::head(ui, row, &widths, &titles));
        for kind in kinds() {
            let (row, r) = ui.allocate_exact_size(vec2(wide, size::ROW_TABLE), Sense::click());
            if ui.is_rect_visible(row) {
                *drawn += 1;
                if show_row(ui, row, r, &widths, kind) {
                    asked.check = Some(kind);
                }
            }
        }
        ui.add_space(space::XL);
    }
    ui.add_space(space::XXL);
    asked
}

/// The row of `kind`. Returns whether it was clicked.
fn show_row(ui: &mut egui::Ui, row: Rect, r: egui::Response, widths: &[f32], kind: CheckKind) -> bool {
    let (s, col) = (ecad_widgets::SHELL, ecad_widgets::color);
    let (words, short) = (crate::checks::kind_words(kind), in_short(kind));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &words));
    ecad_widgets::prim::author_id(&r, &format!("ecad.help.row.{}", kind.name()));
    read::ground(ui, row, r.hovered() || r.has_focus());
    let severity = match kind.severity() {
        Severity::Error => tr!("checks.list.error"),
        Severity::Warning => tr!("checks.list.warning"),
        Severity::Note => tr!("checks.list.note"),
    };
    let mut cut = false;
    for (i, cell) in read::cells_of(row, widths).enumerate() {
        match i {
            0 | 1 => {
                let (text, ink) = if i == 0 { (words.as_str(), s.accent_text) } else { (short, s.text_2) };
                let g = cells::fitted(ui, text, ui_type::BODY, col(ink), cell.width() - 2.0 * read::PAD.x);
                cut |= g.elided;
                ui.painter().galley(cell.left_center() + vec2(read::PAD.x, -g.size().y / 2.0), g, col(ink));
            }
            _ => {
                let mark = Cell::Badge(severity.into(), crate::checks::tone(kind.severity()));
                cells::draw(ui, cell, &mark, Align::Left, false);
            }
        }
    }
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    let r = if cut { r.on_hover_text(format!("{words}\n{short}")) } else { r };
    r.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the page has a sentence for each check, read from the check's own page.
    #[test]
    fn every_check_is_said_in_one_sentence() {
        for k in CheckKind::ALL {
            let short = in_short(k);
            assert!(short.len() > 15 && short.ends_with(['.', '?', '!']), "{}: {short:?}", k.name());
        }
        assert_eq!(first_sentence("Is 0.5 mm. The rest."), "Is 0.5 mm.");
        assert_eq!(first_sentence("With no end"), "With no end");
    }
}
