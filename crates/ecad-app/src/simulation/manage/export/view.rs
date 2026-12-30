//! What a person sees of the export: the tests with a tick each at the left, the page as it will print in the middle, the choices and the file at
//! the right.

use ecad_engine::pages::preview::{PreviewView, rasterise};
use ecad_model::Pt;
use ecad_text_macros::{en, tr};
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Button, Checkbox, IconButton, Kind, Radio, Tone};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{Icon, line, radius, size, space};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use super::{Export, LOOK_EVERY, Picture, Unproven, Wrote, is_there, joined, parted};
use crate::shell::app::App;
use crate::shell::home::when_words;
use crate::shell::pick::PickFor;
use crate::simulation::manage::tests_part::{framed, named};
use crate::simulation::manage::{plain_table, renew};
use crate::simulation::stands::Stands;

const TICK: ColumnId = ColumnId(0);
const NAME: ColumnId = ColumnId(1);
const STEPS: ColumnId = ColumnId(2);
const LAST: ColumnId = ColumnId(3);
const WHEN: ColumnId = ColumnId(4);
/// The widths of the list and of the choices, as parts of the room, and at most.
const LIST: (f32, f32) = (0.34, 640.0);
const CHOICES: (f32, f32) = (0.27, 460.0);
/// The room under the list for what its words mean.
const MEANS_H: f32 = 118.0;
/// The most tests without a result that are named one by one.
const MOST_NAMED: usize = 6;
/// The largest picture that is made, in its pixels.
const MOST_PX: f32 = 4096.0;
const LABEL_W: f32 = 78.0;

/// The stable ids of its parts.
const FOLDER: &str = "ecad.simulation.export.folder";
const FILE: &str = "ecad.simulation.export.name";
const PAGE: &str = "ecad.simulation.export.page";
const GO: &str = "ecad.simulation.export.go";

#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    steps: usize,
    stands: Stands,
    when: String,
    is_ticked: bool,
}

/// The tests with a tick each.
#[derive(Default)]
struct List {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
}

impl TableSource for List {
    type Key = usize;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[usize] {
        &self.keys
    }

    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(at) = self.keys.iter().position(|k| *k == key).and_then(|i| self.rows.get(i)) else { return Cell::Empty };
        match col {
            TICK => Cell::Check(at.is_ticked),
            NAME => Cell::Text(named(&at.name).to_string()),
            STEPS => Cell::Number(at.steps as f64, ""),
            LAST => at.stands.cell(),
            WHEN => Cell::read(at.when.clone()),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let at = self.keys.iter().position(|k| *k == key).and_then(|i| self.rows.get(i))?;
        match col {
            LAST | WHEN => at.stands.why(),
            NAME => Some(named(&at.name).to_string()),
            _ => None,
        }
    }
}

/// The list between frames.
pub(super) struct View {
    list: List,
    table: Table<usize>,
}

impl Default for View {
    fn default() -> View {
        let cols = vec![
            Column::set(TICK.0, en!("shell.ribbon.pdf"), Width::Fixed(64.0)).unsorted(),
            Column::read(NAME.0, en!("simulation.script.name"), Width::Remainder).unsorted(),
            Column::read(STEPS.0, en!("simulation.script.steps"), Width::Initial(56.0)).unsorted().align(Align::Right),
            Column::read(LAST.0, en!("simulation.tests.last"), Width::Initial(118.0)).unsorted(),
            Column::read(WHEN.0, en!("simulation.results.when"), Width::Initial(118.0)).unsorted(),
        ];
        View { list: List { cols, ..List::default() }, table: plain_table("ecad.simulation.export", "tests", "") }
    }
}

/// What a person asked for in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Did {
    Close,
    Choose,
    Export,
}

impl App {
    /// The export in place of the tests, while it is open. Whether it is.
    pub(in crate::simulation::manage) fn export_part(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(unproven) = self.simulation.manage.export.as_ref().map(|e| e.unproven) else { return false };
        // While the tests run each result comes in when all are over.
        if self.simulation.manage.export.as_ref().is_some_and(|e| !e.waits) {
            self.make_export(unproven);
        }
        let room = ui.available_rect_before_wrap();
        let [first, last] = [LIST, CHOICES].map(|(part, most)| (room.width() * part).min(most));
        let left = Rect::from_min_max(room.min, pos2(room.left() + first, room.bottom()));
        let right = Rect::from_min_max(pos2(room.right() - last, room.top()), room.max);
        let middle = Rect::from_min_max(pos2(left.right() + space::M, room.top()), pos2(right.left() - space::M, room.bottom()));
        framed(ui, left, "ecad.simulation.export.tests", |ui| self.export_list(ui));
        framed(ui, middle, "ecad.simulation.export.paper", |ui| self.export_paper(ui));
        let mut did = None;
        framed(ui, right, "ecad.simulation.export.choices", |ui| did = self.export_choices(ui));
        // A field that is typed in and a list that is open have the key first.
        let is_free = !crate::shell::keys::text_box_has_keyboard(ui.ctx()) && ui.ctx().memory(|m| m.top_modal_layer().is_none());
        if is_free && crate::shell::keys::escape_pressed(ui.ctx()) {
            did = Some(Did::Close);
        }
        match did {
            Some(Did::Close) => self.close_export(),
            Some(Did::Choose) => self.choose_file(PickFor::TestsPdf),
            Some(Did::Export) => self.export_now(),
            None => {}
        }
        true
    }

    fn export_list(&mut self, ui: &mut egui::Ui) {
        let places: Vec<usize> = self.tests_there().collect();
        let row = |place: &usize| {
            let test = self.simulation.script.tests.get(*place)?;
            let ran = test.kept.ran.as_ref().and_then(|ran| self.simulation.manage.results.run_of(&test.script.test, ran));
            Some(Row {
                name: test.script.test.clone(),
                steps: test.script.steps.len(),
                stands: self.stands(*place),
                when: ran.map(|(ran, _)| when_words(ran.when_ms)).unwrap_or_default(),
                is_ticked: self.simulation.manage.export.as_ref()?.ticked.contains(place),
            })
        };
        let rows: Vec<Row> = places.iter().filter_map(row).collect();
        let failed: Vec<usize> =
            places.iter().zip(&rows).filter(|(_, row)| matches!(row.stands, Stands::Failed { .. })).map(|(place, _)| *place).collect();
        let Some(export) = &mut self.simulation.manage.export else { return };
        let is_busy = export.waits;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::S;
            prim::body(ui, tr!("widgets.table.tick"), true);
            let mut set = |ui: &mut egui::Ui, words: &str, to: &[usize], off: Option<&str>| {
                let button = Button::new(words).small();
                if ui.add(if let Some(why) = off { button.disabled(why) } else { button }).clicked() {
                    export.ticked = to.iter().copied().collect();
                }
            };
            let busy = is_busy.then(|| tr!("simulation.tests.running_now"));
            set(ui, tr!("devices.renumber_dialog.all"), &places, busy);
            set(ui, tr!("cables.editor.none"), &[], busy);
            set(ui, tr!("simulation.export.only_failed"), &failed, busy.or(failed.is_empty().then(|| tr!("simulation.export.none_failed"))));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                prim::body(ui, &tr!("simulation.export.ticked", n = export.ticked.len(), all = places.len()), false);
            });
        });
        ui.add_space(space::S);
        let shown = export.made.as_ref().and_then(|made| made.begins.iter().rev().find(|(_, page)| *page <= export.page)).map(|(place, _)| *place);
        let view = &mut export.view;
        if view.list.rows != rows || view.list.keys != places || !view.table.built() {
            (view.list.keys, view.list.rows) = (places, rows);
            renew(&mut view.table, &view.list);
        }
        view.table.selection.set(shown);
        let height = (ui.available_height() - MEANS_H).max(4.0 * size::ROW_TABLE);
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        ui.allocate_rect(room, Sense::hover());
        let mut events = Vec::new();
        crate::shell::in_rect(ui, room, "ecad.simulation.export.table", |ui| events = view.table.show(ui, &view.list));
        for event in events {
            match event {
                TableEvent::Button { key, .. } if !is_busy => {
                    if !export.ticked.remove(&key) {
                        export.ticked.insert(key);
                    }
                }
                TableEvent::Selected(keys) => {
                    let begins = export.made.as_ref().and_then(|made| made.begins.iter().find(|(place, _)| Some(place) == keys.last()));
                    export.page = begins.map_or(export.page, |(_, page)| *page);
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Button { .. } | TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Commit { .. } => {}
            }
        }
        ui.add_space(space::S);
        prim::caption(ui, tr!("simulation.export.means"));
        for words in [tr!("simulation.export.means_counts"), tr!("simulation.export.means_outdated"), tr!("simulation.export.means_not_run")] {
            wrapped(ui, words, Tone::Neutral);
        }
    }

    /// The page as it will print, and what leads to the others.
    fn export_paper(&mut self, ui: &mut egui::Ui) {
        let Some(export) = &mut self.simulation.manage.export else { return };
        let count = export.made.as_ref().map_or(0, |made| made.pages.count());
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            prim::heading(ui, tr!("simulation.export.as_printed"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let next = IconButton::new(Icon::ChevronRight, tr!("developer.debugger.next_page"));
                if ui.add_enabled(export.page + 1 < count, next).clicked() {
                    export.page += 1;
                }
                let words = tr!("simulation.export.page_of", n = export.page + 1, all = count.max(1));
                let shown = prim::body(ui, &words, false);
                prim::author_id(&shown, PAGE);
                let before = IconButton::new(Icon::ChevronLeft, tr!("developer.debugger.previous_page"));
                if ui.add_enabled(export.page > 0, before).clicked() {
                    export.page -= 1;
                }
            });
        });
        ui.add_space(space::S);
        let room = ui.available_rect_before_wrap();
        let Some(made) = &export.made else { return };
        let [wide, high] = made.pages.size();
        let scale = (f64::from(room.width()) / wide).min(f64::from(room.height()) / high).max(0.0);
        let paper = Rect::from_center_size(room.center(), vec2((wide * scale) as f32, (high * scale) as f32));
        let title = tr!("simulation.export.page_of", n = export.page + 1, all = count);
        if paper.width() < 1.0 || paper.height() < 1.0 {
            return;
        }
        let px = [paper.width(), paper.height()].map(|side| (side * ui.ctx().pixels_per_point()).round().clamp(1.0, MOST_PX) as u32);
        let key = (made.serial, export.page, px);
        if export.picture.as_ref().is_none_or(|picture| picture.of != key) {
            let sheet = ecad_model::palette::sheet::PAPER.sheet;
            let k = made.pages.unit();
            let view = PreviewView { center: Pt::new(wide * k / 2.0, high * k / 2.0), height: high * k };
            let per_mm = f64::from(px[1]) / high;
            let drawn = rasterise(&made.pages.drawing(export.page), view, px[0], px[1], [sheet.r, sheet.g, sheet.b], per_mm as f32);
            export.picture = drawn.ok().map(|drawn| {
                let image = ecad_widgets::rgba_image([drawn.width as usize, drawn.height as usize], &drawn.rgba);
                let texture = ui.ctx().load_texture("ecad.simulation.export.page", image, egui::TextureOptions::LINEAR);
                Picture { of: key, texture, words: format!("{title}\n{}", made.pages.words(export.page)) }
            });
        }
        if let Some(picture) = &export.picture {
            let shown = ui.interact(paper, ui.scope_id().with("paper"), Sense::hover());
            shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &picture.words));
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(picture.texture.id(), paper, whole, ecad_widgets::style::NO_TINT);
        }
        let edge = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
        ui.painter().rect_stroke(paper, 0.0, edge, StrokeKind::Outside);
    }

    fn export_choices(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let is_typed = self.typed_paths();
        let is_running = self.simulation.manage.batch.is_some();
        let export = self.simulation.manage.export.as_mut()?;
        let mut did = None;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            prim::heading(ui, tr!("simulation.export.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(IconButton::new(Icon::Close, tr!("developer.debugger.close"))).clicked() {
                    did = Some(Did::Close);
                }
            });
        });
        let foot = size::CONTROL + space::M;
        let room = ui.available_rect_before_wrap();
        let body = Rect::from_min_max(room.min, pos2(room.right(), room.bottom() - foot));
        ui.allocate_rect(room, Sense::hover());
        crate::inspector::in_scroll(ui, body, "ecad.simulation.export.body", |ui| {
            ui.set_width(ui.available_width() - space::S);
            ui.spacing_mut().item_spacing.y = space::XS;
            ui.add_enabled_ui(!export.waits, |ui| {
                export.choices(ui);
                export.file(ui, is_typed, &mut did);
            });
        });
        let bottom = Rect::from_min_max(pos2(room.left(), body.bottom()), room.max);
        crate::shell::in_rect(ui, bottom, "ecad.simulation.export.foot", |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                let (_, name) = parted(&export.path);
                let off = if export.ticked.is_empty() {
                    Some(tr!("simulation.export.nothing_ticked"))
                } else if is_running {
                    Some(tr!("simulation.tests.running_now"))
                } else if name.trim().is_empty() {
                    Some(tr!("simulation.export.is_folder"))
                } else {
                    None
                };
                let words = export.go_words();
                let button = Button::new(&words).kind(Kind::Primary);
                let go = ui.add(if let Some(why) = off { button.disabled(why) } else { button });
                prim::author_id(&go, GO);
                if go.clicked() && off.is_none() {
                    did = Some(Did::Export);
                }
                if ui.add(Button::new(tr!("agent.undo_session.cancel"))).clicked() {
                    did = Some(Did::Close);
                }
            });
        });
        did
    }
}

/// Words over as many lines as they need.
fn wrapped(ui: &mut egui::Ui, words: &str, tone: Tone) {
    let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::SMALL);
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(ecad_widgets::color(tone.text()))).wrap());
}

impl Export {
    /// How many of the ticked tests run before the file is written.
    fn run_first(&self) -> usize {
        let lacks = self.made.as_ref().filter(|_| self.unproven == Unproven::RunFirst).map(|made| made.lacks.as_slice()).unwrap_or_default();
        lacks.iter().filter(|lack| lack.can_run).count()
    }

    fn go_words(&self) -> String {
        match self.run_first() {
            0 => tr!("publish.export_pdf").trim_end_matches('\u{2026}').to_string(),
            1 => tr!("simulation.export.run_and_export_one").to_string(),
            n => tr!("simulation.export.run_and_export_many", n = n),
        }
    }

    /// The tests without a result that counts, what is done with them, and what goes on the pages.
    fn choices(&mut self, ui: &mut egui::Ui) {
        let Some(made) = &self.made else { return };
        let all = made.of.rows.len();
        wrapped(ui, &tr!("simulation.export.goes_in", n = self.ticked.len(), all = all), Tone::Neutral);
        ui.add_space(space::S);
        if made.lacks.is_empty() {
            if !self.ticked.is_empty() {
                wrapped(ui, tr!("simulation.export.all_count"), Tone::Ok);
            }
        } else {
            let n = made.lacks.len();
            let title = if n == 1 { tr!("simulation.export.no_result_one").to_string() } else { tr!("simulation.export.no_result_many", n = n) };
            egui::Frame::NONE
                .fill(ecad_widgets::color(Tone::Warning.ground()))
                .stroke(Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(Tone::Warning.text())))
                .corner_radius(ecad_widgets::style::corner(radius::CHIP))
                .inner_margin(space::M)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = space::XS;
                    wrapped(ui, &title, Tone::Warning);
                    for lack in made.lacks.iter().take(MOST_NAMED) {
                        let words = format!("{}: {}", lack.name, lack.why);
                        ui.add(egui::Label::new(words.as_str()).wrap());
                    }
                    if n > MOST_NAMED {
                        prim::body(ui, &tr!("checks.which.and_n_more_signals", n = n - MOST_NAMED), true);
                    }
                });
            ui.add_space(space::S);
            let run = if n == 1 { tr!("simulation.export.run_one").to_string() } else { tr!("simulation.export.run_many", n = n) };
            let mut how = tr!("simulation.export.run_how").to_string();
            if made.lacks.iter().any(|lack| !lack.can_run) {
                how = format!("{how} {}", tr!("simulation.export.run_not"));
            }
            let mut marks: Vec<&str> = Vec::new();
            for mark in made.lacks.iter().map(|lack| lack.mark) {
                if !marks.contains(&mark) {
                    marks.push(mark);
                }
            }
            let as_are = tr!("simulation.export.as_are_how", marks = marks.join(", "));
            for (choice, words, how) in [
                (Unproven::RunFirst, run.as_str(), how.as_str()),
                (Unproven::AsTheyAre, tr!("simulation.export.as_are"), as_are.as_str()),
                (Unproven::LeaveOut, tr!("simulation.export.leave_out"), tr!("simulation.export.leave_out_how")),
            ] {
                if Radio::new(self.unproven == choice, words).show(ui).clicked() {
                    self.unproven = choice;
                }
                ui.indent(("ecad.simulation.export", words), |ui| wrapped(ui, how, Tone::Neutral));
            }
        }
        ui.add_space(space::M);
        prim::heading(ui, tr!("simulation.export.on_pages"));
        Checkbox::new(&mut self.graphs, tr!("simulation.export.graphs")).show(ui);
        Checkbox::new(&mut self.sign, tr!("simulation.export.sign")).show(ui);
    }

    /// Where the file goes, what is there, and what came of writing it.
    fn file(&mut self, ui: &mut egui::Ui, is_typed: bool, did: &mut Option<Did>) {
        ui.add_space(space::M);
        prim::heading(ui, tr!("developer.debugger.file"));
        let (mut folder, mut name) = parted(&self.path);
        let fields = [(tr!("devices.renumber_dialog.folder"), &mut folder, FOLDER), (tr!("history.panel.name"), &mut name, FILE)];
        for (words, text, id) in fields {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(LABEL_W, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(LABEL_W);
                    prim::body(ui, words, true);
                });
                TextEntry::new(text, words).author_id(id).read_only(!is_typed).width(ui.available_width()).show(ui);
            });
        }
        ui.horizontal(|ui| {
            ui.add_space(LABEL_W + ui.spacing().item_spacing.x);
            if crate::shell::pick::choose_button(ui, !is_typed) {
                *did = Some(Did::Choose);
            }
        });
        let path = joined(&folder, &name);
        if path != self.path {
            (self.path, self.wrote) = (path, None);
        }
        let (path, now) = (self.path.trim().to_string(), ui.input(|i| i.time));
        if self.there.as_ref().is_none_or(|(at, when, _)| *at != path || now - when > LOOK_EVERY) {
            self.there = Some((path.clone(), now, is_there(&path)));
        }
        let since = self.there.as_ref().and_then(|(.., since)| *since);
        match &self.wrote {
            Some(Wrote::Done(words)) => {
                wrapped(ui, words, Tone::Ok);
                ecad_widgets::live::announce_new(ui.ctx(), GO, words);
            }
            Some(Wrote::Failed(why)) => {
                wrapped(ui, why, Tone::Error);
                ecad_widgets::live::announce_new(ui.ctx(), GO, why);
            }
            None => {
                if let Some(since) = since {
                    wrapped(ui, &tr!("simulation.export.is_there", when = when_words(since)), Tone::Warning);
                }
            }
        }
    }
}
