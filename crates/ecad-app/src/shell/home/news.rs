//! The What's new view: the releases, the newest open and the others folded, each with its areas.

use std::collections::{BTreeMap, BTreeSet};

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, SectionHeader};
use ecad_widgets::tokens::{space, ui_type};
use ecad_widgets::{control, panel};
use eframe::egui::{self, Sense, vec2};

use super::words;
use crate::shell::help::page::{Laid, TEXT_W};
use crate::shell::help::pictures::Pictures;
use crate::shell::whats_new::{self, Area, Release};

/// The plan of what comes, on GitHub.
pub(super) const ROADMAP: &str = "https://github.com/convyares-FCSL/ecadcraft/blob/dev/docs/roadmap.md";
pub(super) const ROADMAP_LINK: &str = "ecad.home.roadmap";

/// What is open, and what is laid out. A release and an area are named by their places.
#[derive(Default)]
pub(crate) struct News {
    /// The older releases that are open.
    releases: BTreeSet<usize>,
    /// The areas opened or closed by hand; the first of the newest release is open until then.
    areas: BTreeMap<(usize, usize), bool>,
    laid: BTreeMap<(usize, usize), Laid>,
    pictures: Pictures,
}

/// A release with the areas shown of it, each with its place in the release.
struct Shown {
    number: &'static str,
    areas: Vec<(usize, &'static Area)>,
}

/// Draw the view; the area about OPC UA only where the program has it. Returns the link clicked, as it is written in the files.
pub(super) fn view(ui: &mut egui::Ui, has_opc_ua: bool, news: &mut News) -> Option<String> {
    let s = ecad_widgets::SHELL;
    let mut clicked = None;
    // Clear of the scroll bar.
    let wide = (ui.available_width() - space::XL).min(TEXT_W);
    ui.set_max_width(wide);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(space::L);
    let own = whats_new::release();
    let shown = |r: &'static Release| Shown {
        number: r.number,
        areas: r.areas.iter().enumerate().filter(|(_, a)| has_opc_ua || a.name != whats_new::OF_OPC_UA).collect(),
    };
    ui.horizontal(|ui| {
        words(ui, own, ui_type::DISPLAY, s.text);
        words(ui, tr!("shell.home.your_version"), ui_type::BODY, s.text_2);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = control::link(ui, tr!("shell.home.what_comes_next"));
            prim::author_id(&r, ROADMAP_LINK);
            if r.on_hover_text(ROADMAP).clicked() {
                clicked = Some(ROADMAP.to_string());
            }
        });
    });
    ui.add_space(space::M);
    let (newest, earlier) = match whats_new::releases().split_first() {
        Some((first, rest)) if first.number == own => (Some(first), rest),
        _ => (None, whats_new::releases()),
    };
    match newest {
        Some(r) => clicked = areas(ui, news, 0, &shown(r), wide).or(clicked),
        None => words(ui, tr!("shell.home.nothing_new_yet"), ui_type::BODY, s.text_2),
    }
    if !earlier.is_empty() {
        ui.add_space(space::XXL);
        words(ui, tr!("shell.home.earlier"), ui_type::CAPTION, s.text_3);
    }
    for (i, r) in earlier.iter().enumerate() {
        let at = i + 1;
        let mut open = news.releases.contains(&at);
        let r = &shown(r);
        let count = r.areas.iter().map(|(_, a)| a.changes().count()).sum::<usize>();
        let summary = tr!("shell.home.n_changes", n = count as u64).to_string();
        let head = SectionHeader::new(&mut open, r.number).summary(&summary).author_id(&format!("ecad.home.news.{}", r.number)).show(ui);
        panel::hairline(ui, head.rect.x_range());
        if open {
            news.releases.insert(at);
            // Set in, under their release.
            ui.horizontal_top(|ui| {
                ui.add_space(space::XL);
                ui.vertical(|ui| clicked = areas(ui, news, at, r, wide - space::XL - ui.spacing().item_spacing.x).or(clicked.take()));
            });
        } else {
            news.releases.remove(&at);
        }
    }
    ui.add_space(space::XXL);
    clicked
}

/// The areas of release `at` that are shown, each a fold.
fn areas(ui: &mut egui::Ui, news: &mut News, at: usize, release: &Shown, wide: f32) -> Option<String> {
    let mut clicked = None;
    ui.set_max_width(wide);
    for &(i, area) in &release.areas {
        let open = news.areas.entry((at, i)).or_insert((at, i) == (0, 0));
        let summary = tr!("shell.home.n_changes", n = area.changes().count() as u64).to_string();
        let id = format!("ecad.home.news.{}.{}", release.number, area.name);
        let head = SectionHeader::new(open, &area.name).summary(&summary).author_id(&id).show(ui);
        panel::hairline(ui, head.rect.x_range());
        if !*open {
            continue;
        }
        ui.add_space(space::M);
        if !news.laid.get(&(at, i)).is_some_and(|l| l.fits(ui, wide)) {
            news.laid.insert((at, i), Laid::new(ui, &area.blocks, wide, 0));
        }
        if let Some(laid) = news.laid.get(&(at, i)) {
            let (rect, _) = ui.allocate_exact_size(vec2(wide, laid.height), Sense::hover());
            clicked = laid.draw(ui, &area.blocks, rect.min, "", &mut news.pictures, &mut 0).or(clicked);
        }
        ui.add_space(space::M);
    }
    clicked
}
