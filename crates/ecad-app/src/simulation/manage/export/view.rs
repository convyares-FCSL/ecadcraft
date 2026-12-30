//! What a person sees of Results: the tests with a tick each at the left, the page as it will print in the middle, the choices and the file at
//! the right.

use ecad_engine::pages::preview::{PreviewView, rasterise};
use ecad_engine::simulation::results::DrawingAt;
use ecad_model::Pt;
use ecad_simulation::held::Held;
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Button, Checkbox, IconButton, Kind, Radio, Tone};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, Holds, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use super::{At, Export, LOOK_EVERY, Made, Picture, Row, Unproven, Which, Wrote, is_there, joined, parted};
use crate::shell::app::App;
use crate::shell::bar::text_width;
use crate::shell::home::when_words;
use crate::shell::pick::PickFor;
use crate::simulation::manage::results::{went, what};
use crate::simulation::manage::tests_part::{framed, named};
use crate::simulation::manage::{plain_table, renew};
use crate::simulation::stands::Stands;

const TICK: ColumnId = ColumnId(0);
const NAME: ColumnId = ColumnId(1);
const STEPS: ColumnId = ColumnId(2);
const LAST: ColumnId = ColumnId(3);
const WHEN: ColumnId = ColumnId(4);
/// Under this width of the list how long ago a test ran is said where the pointer rests on how it went.
const WIDE_LIST: f32 = 520.0;
/// The widths of the list and of the choices, as parts of the room, and at most.
const LIST: (f32, f32) = (0.36, 640.0);
const CHOICES: (f32, f32) = (0.27, 460.0);
/// The room under the list for what its words mean.
const MEANS_H: f32 = 118.0;
/// The most tests without a result that are named one by one.
const MOST_NAMED: usize = 6;
/// The largest picture that is made, in its pixels.
const MOST_PX: f32 = 4096.0;
const LABEL_W: f32 = 78.0;
/// The room over a page that is not words: its two arrows, the edges of the button and what is between them.
const LEADS_W: f32 = 140.0;
/// How wide the column of the results is at least, and the edges of what stands in it.
const LAST_W: f32 = 118.0;
const BADGE_PAD: f32 = 34.0;

/// The stable ids of its parts.
const FOLDER: &str = "ecad.simulation.export.folder";
const FILE: &str = "ecad.simulation.export.name";
const PAGE: &str = "ecad.simulation.export.page";
const PAPER: &str = "ecad.simulation.export.paper";
const GO: &str = "ecad.simulation.export.go";
const WHICH: &str = "ecad.simulation.results.which";

/// What the columns depend on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Look {
    language: &'static str,
    /// There is room for every column, and for the step a test failed at.
    is_wide: bool,
    /// How wide the results are.
    last: f32,
}

/// The tests with a tick each.
#[derive(Default)]
struct List {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
    /// What the step that failed is about, called as it is now.
    leads: Vec<Option<Held>>,
    /// What the names are of.
    of: Option<DrawingAt>,
    look: Look,
}

impl List {
    fn at(&self, key: usize) -> Option<&Row> {
        self.rows.get(self.keys.iter().position(|k| *k == key)?)
    }

    fn lead(&self, key: usize) -> Option<&Held> {
        self.leads.get(self.keys.iter().position(|k| *k == key)?)?.as_ref()
    }
}

/// The columns of the list.
fn columns(Look { is_wide, last, .. }: Look) -> Vec<Column> {
    let mut cols = vec![
        Column::set(TICK.0, en!("shell.ribbon.pdf"), Width::Fixed(if is_wide { 64.0 } else { 46.0 })).unsorted().holds(Holds::Item).stays(),
        Column::read(NAME.0, en!("simulation.script.name"), Width::Remainder).unsorted().holds(Holds::Item).stays(),
        Column::read(STEPS.0, en!("simulation.script.steps"), Width::Initial(56.0)).unsorted().align(Align::Right),
        Column::read(LAST.0, en!("simulation.script.result"), Width::Fixed(last)).unsorted(),
    ];
    if is_wide {
        cols.push(Column::read(WHEN.0, en!("simulation.results.when"), Width::Initial(118.0)).unsorted());
    }
    cols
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
        let Some(at) = self.at(key) else { return Cell::Empty };
        match col {
            TICK => Cell::Check(at.is_ticked),
            NAME => Cell::Text(named(&at.name).to_string()),
            STEPS => Cell::Number(at.steps as f64, ""),
            LAST => match &at.stands {
                Stands::Failed { .. } if self.look.is_wide => Cell::Badge(at.stands.why().unwrap_or_default(), Tone::Error),
                stands => stands.cell(),
            },
            WHEN => Cell::read(at.when_ms.map(when_words).unwrap_or_default()),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let at = self.at(key)?;
        match col {
            LAST | WHEN => {
                let all: Vec<String> = at.stands.why().into_iter().chain(at.when_ms.map(when_words)).collect();
                (!all.is_empty()).then(|| all.join("\n"))
            }
            NAME => Some(named(&at.name).to_string()),
            _ => None,
        }
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn row_menu(&self, key: usize) -> Vec<MenuItem> {
        let item = |held: &Held| MenuItem { label: tr!("simulation.step.go_to", name = held.name.clone()), greyed: None, key: None };
        self.lead(key).map(item).into_iter().collect()
    }
}

/// The list between frames.
pub(super) struct View {
    list: List,
    table: Table<usize>,
}

impl Default for View {
    fn default() -> View {
        View { list: List::default(), table: plain_table("ecad.simulation.results", "results", "") }
    }
}

/// What a person asked for in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Did {
    /// Back to the last run of each test, to run those that have no result.
    RunFirst,
    Choose,
    Export,
}

impl App {
    /// Results.
    pub(in crate::simulation::manage) fn results_part(&mut self, ui: &mut egui::Ui) {
        self.offer_path();
        // While tests run for the file each result comes in when all are over.
        if !self.simulation.manage.export.waits {
            self.make_export(self.simulation.manage.export.unproven());
            self.make_apart();
        }
        if self.tests_there().next().is_none() && self.simulation.manage.results.runs.is_empty() {
            prim::body(ui, tr!("simulation.results.no_tests"), true);
            return;
        }
        let room = ui.available_rect_before_wrap();
        let [first, last] = [LIST, CHOICES].map(|(part, most)| (room.width() * part).min(most));
        let left = Rect::from_min_max(room.min, pos2(room.left() + first, room.bottom()));
        let right = Rect::from_min_max(pos2(room.right() - last, room.top()), room.max);
        let middle = Rect::from_min_max(pos2(left.right() + space::M, room.top()), pos2(right.left() - space::M, room.bottom()));
        framed(ui, left, "ecad.simulation.results.tests", |ui| self.results_list(ui));
        framed(ui, middle, "ecad.simulation.results.paper", |ui| self.export_paper(ui));
        let mut did = None;
        framed(ui, right, "ecad.simulation.results.choices", |ui| did = self.export_choices(ui));
        match did {
            Some(Did::RunFirst) => self.run_first_instead(),
            Some(Did::Choose) => self.choose_file(PickFor::TestsPdf),
            Some(Did::Export) => self.export_now(),
            None => {}
        }
    }

    /// The box over the list: the last run of each test, and the runs that are kept.
    fn which_run(&mut self, ui: &mut egui::Ui) {
        let now = self.tests_now();
        let runs = &self.simulation.manage.results.runs;
        let line = |ran: &std::sync::Arc<ecad_engine::simulation::results::Ran>| {
            let went = went(&ran.came);
            let went = if now.since(ran).is_some() { tr!("simulation.results.outdated", result = went) } else { went };
            format!("{}  {}, {went}", when_words(ran.when_ms), what(ran))
        };
        let names: Vec<String> = std::iter::once(tr!("simulation.results.last").to_string()).chain(runs.iter().map(line)).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let is_shown = |which: Which| runs.iter().position(|ran| which == Which::Run(ran.when_ms)).map_or(0, |i| i + 1);
        let mut at = is_shown(self.simulation.manage.export.which);
        let was = at;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::S;
            prim::body(ui, tr!("simulation.results.of"), true);
            ui.add_enabled_ui(!self.simulation.manage.export.waits, |ui| {
                Select::new(&mut at, &names, tr!("simulation.results.of")).author_id(WHICH).width(ui.available_width()).show(ui);
            });
        });
        if at != was {
            let which = at.checked_sub(1).and_then(|i| runs.get(i)).map_or(Which::Last, |ran| Which::Run(ran.when_ms));
            self.simulation.manage.export.show(which);
        }
    }

    /// What the step that failed is about, in the test of `row`.
    fn led_to(&mut self, row: &Row) -> Option<Held> {
        let held = {
            let ran = match self.run_shown() {
                Some(ran) => Some((ran.clone(), row.place)),
                None => {
                    let test = self.simulation.script.tests.get(row.place)?;
                    self.simulation.manage.results.run_of(&row.name, test.kept.ran.as_ref()?)
                }
            };
            match (ran, &row.stands) {
                (Some((ran, place)), _) => {
                    let step = ran.came.tests().get(place)?.steps.iter().find(|step| step.ok == Some(false))?;
                    Held { name: step.what.clone()?, id: step.id.clone() }
                }
                // Its result is not kept any more, and where it failed is.
                (None, Stands::Failed { at }) => self.simulation.script.tests.get(row.place)?.script.steps.get(*at)?.step.what()?.clone(),
                (None, _) => return None,
            }
        };
        let name = self.circuit(|_, t| t.thing_held(&held).map(|thing| t.name(thing).to_string()))??;
        Some(Held { name, ..held })
    }

    fn results_list(&mut self, ui: &mut egui::Ui) {
        self.which_run(ui);
        ui.add_space(space::XS);
        let rows = self.simulation.manage.export.made.as_ref().map(|made| made.of.rows.clone()).unwrap_or_default();
        let is_failed = |row: &&Row| matches!(row.stands, Stands::Failed { .. });
        let failed: Vec<usize> = rows.iter().filter(is_failed).map(|row| row.place).collect();
        let all: Vec<usize> = rows.iter().map(|row| row.place).collect();
        let ticked: Vec<usize> = rows.iter().filter(|row| row.is_ticked).map(|row| row.place).collect();
        let is_busy = self.simulation.manage.export.waits;
        let mut set: Option<Vec<usize>> = None;
        let count = tr!("simulation.export.ticked", n = ticked.len(), all = all.len());
        let mut is_beside = true;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::S;
            prim::body(ui, tr!("widgets.table.tick"), true);
            let mut button = |ui: &mut egui::Ui, words: &str, to: &[usize], off: Option<&str>| {
                let button = Button::new(words).small();
                if ui.add(if let Some(why) = off { button.disabled(why) } else { button }).clicked() {
                    set = Some(to.to_vec());
                }
            };
            let busy = is_busy.then(|| tr!("simulation.tests.running_now"));
            button(ui, tr!("devices.renumber_dialog.all"), &all, busy);
            button(ui, tr!("cables.editor.none"), &[], busy);
            button(ui, tr!("simulation.export.only_failed"), &failed, busy.or(failed.is_empty().then(|| tr!("simulation.export.none_failed"))));
            is_beside = text_width(ui, &count, ui_type::BODY) <= ui.available_width();
            if is_beside {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| prim::body(ui, &count, false));
            }
        });
        if !is_beside {
            prim::body(ui, &count, false);
        }
        if let Some(why) = &self.simulation.manage.results.failed {
            wrapped(ui, &tr!("simulation.results.not_kept", why = why.clone()), Tone::Error);
        }
        ui.add_space(space::S);
        let of = self.simulation.today.as_ref().map(|today| today.drawing.clone());
        let is_wide = ui.available_width() >= WIDE_LIST;
        // As wide as the longest of them.
        let says =
            |row: &Row| if is_wide { row.stands.why() } else { None }.filter(|_| is_failed(&row)).unwrap_or_else(|| row.stands.word().to_string());
        let last = rows.iter().map(|row| text_width(ui, &says(row), ui_type::SMALL) + BADGE_PAD).fold(LAST_W, f32::max).round();
        let look = Look { language: crate::text::current(), is_wide, last };
        let list = &self.simulation.manage.export.view.list;
        if list.rows != rows || list.of != of || list.look != look || !self.simulation.manage.export.view.table.built() {
            let leads = rows.iter().map(|row| self.led_to(row)).collect();
            let view = &mut self.simulation.manage.export.view;
            if view.list.look != look {
                (view.list.cols, view.list.look) = (columns(look), look);
                view.table = View::default().table;
            }
            (view.list.keys, view.list.rows, view.list.leads, view.list.of) = (all, rows, leads, of);
            renew(&mut view.table, &view.list);
        }
        let export = &mut self.simulation.manage.export;
        let view = &mut export.view;
        view.table.selection.set(export.at.test);
        let height = (ui.available_height() - MEANS_H).max(4.0 * size::ROW_TABLE);
        let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        ui.allocate_rect(room, Sense::hover());
        let mut events = Vec::new();
        crate::shell::in_rect(ui, room, "ecad.simulation.results.table", |ui| events = view.table.show(ui, &view.list));
        let led = view.table.take_menu().and_then(|(key, _)| view.list.lead(key).cloned());
        for event in events {
            match event {
                TableEvent::Button { key, .. } if !is_busy => {
                    let was = ticked.contains(&key);
                    set = Some(ticked.iter().copied().filter(|place| *place != key).chain((!was).then_some(key)).collect());
                }
                TableEvent::Selected(keys) => {
                    if let Some(place) = keys.last() {
                        export.at = At { test: Some(*place), page: 0 };
                    }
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
        if let Some(ticked) = set {
            self.set_ticks(&ticked);
        }
        if let Some(thing) = led.and_then(|held| self.circuit(|_, t| t.thing_held(&held)).flatten()) {
            self.go_to_drawn_thing(thing);
        }
    }

    /// Ticks these of the tests shown, and no other.
    fn set_ticks(&mut self, ticked: &[usize]) {
        let export = &mut self.simulation.manage.export;
        if let (Which::Run(_), Some(made)) = (export.which, &export.made) {
            export.left_out = made.of.rows.iter().map(|row| row.place).filter(|place| !ticked.contains(place)).collect();
            return;
        }
        for (place, test) in self.simulation.script.tests.iter_mut().enumerate() {
            test.is_left_out = !ticked.contains(&place);
        }
    }

    /// The page as it will print, and what leads to the others.
    fn export_paper(&mut self, ui: &mut egui::Ui) {
        let export = &mut self.simulation.manage.export;
        let nothing = export.nothing();
        let (is_apart, seen) = export.seen().filter(|_| nothing.is_none()).unzip();
        let is_apart = is_apart.unwrap_or(false);
        let mut to = None;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::M;
            let (heading, summary) = (tr!("simulation.export.as_printed"), tr!("printed.simulation.summary"));
            let Some([from, page, end]) = seen else {
                prim::heading(ui, heading);
                return;
            };
            // Where there is no room for all of it, what can be pressed stays.
            let words = page_words(is_apart, page, end);
            let all = [heading, summary, words.as_str()].map(|words| text_width(ui, words, ui_type::BODY_EMPHASIS)).iter().sum::<f32>();
            if all + LEADS_W <= ui.available_width() {
                prim::heading(ui, heading);
            }
            if ui.add(Button::new(summary).small()).clicked() {
                to = Some(At::default());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let at = |page: usize| if is_apart { At { page: page - from, ..export.at } } else { export.at_page(page) };
                let next = IconButton::new(Icon::ChevronRight, tr!("developer.debugger.next_page"));
                if ui.add_enabled(page + 1 < end, next).clicked() {
                    to = Some(at(page + 1));
                }
                let shown = prim::body(ui, &words, false);
                prim::author_id(&shown, PAGE);
                let before = IconButton::new(Icon::ChevronLeft, tr!("developer.debugger.previous_page"));
                if ui.add_enabled(page > from, before).clicked() {
                    to = Some(at(page - 1));
                }
            });
        });
        ui.add_space(space::S);
        if let Some(words) = nothing {
            wrapped(ui, words, Tone::Neutral);
        }
        if let Some([_, page, end]) = seen {
            export.paint_page(ui, page, &page_words(is_apart, page, end));
        }
        if let Some(to) = to {
            export.at = to;
        }
    }

    fn export_choices(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let is_typed = self.typed_paths();
        let off = self.export_off();
        let export = &mut self.simulation.manage.export;
        let mut did = None;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            prim::heading(ui, tr!("simulation.export.title"));
        });
        let foot = size::CONTROL + space::M;
        let room = ui.available_rect_before_wrap();
        let body = Rect::from_min_max(room.min, pos2(room.right(), room.bottom() - foot));
        ui.allocate_rect(room, Sense::hover());
        crate::inspector::in_scroll(ui, body, "ecad.simulation.export.body", |ui| {
            ui.set_width(ui.available_width() - space::S);
            ui.spacing_mut().item_spacing.y = space::XS;
            ui.add_enabled_ui(!export.waits, |ui| {
                export.choices(ui, &mut did);
                export.file(ui, is_typed, &mut did);
            });
        });
        let bottom = Rect::from_min_max(pos2(room.left(), body.bottom()), room.max);
        crate::shell::in_rect(ui, bottom, "ecad.simulation.export.foot", |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                let words = export.go_words();
                let button = Button::new(&words).kind(Kind::Primary);
                let go = ui.add(if let Some(why) = off { button.disabled(why) } else { button });
                prim::author_id(&go, GO);
                if go.clicked() && off.is_none() {
                    did = Some(Did::Export);
                }
            });
        });
        did
    }
}

/// Which page is seen: of how many, or that it does not go in.
fn page_words(is_apart: bool, page: usize, end: usize) -> String {
    if is_apart { tr!("simulation.export.apart").to_string() } else { tr!("simulation.export.page_of", n = page + 1, all = end) }
}

/// Words over as many lines as they need.
fn wrapped(ui: &mut egui::Ui, words: &str, tone: Tone) {
    let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::SMALL);
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(ecad_widgets::color(tone.text()))).wrap());
}

impl Export {
    /// Why there is no page to see, and what to do.
    fn nothing(&self) -> Option<&'static str> {
        let rows = &self.made.as_ref()?.of.rows;
        let never_ran = |row: &Row| matches!(row.stands, Stands::NotRun { why: None } | Stands::Running { .. });
        if rows.is_empty() {
            Some(tr!("simulation.results.no_tests"))
        } else if self.which == Which::Last && rows.iter().all(never_ran) {
            Some(tr!("simulation.results.none_how"))
        } else if self.at.test.is_none() && self.ticked() == 0 {
            Some(tr!("simulation.export.nothing_ticked"))
        } else {
            None
        }
    }

    /// The pages that are seen, and whether they stand apart.
    fn seen_of(&self) -> Option<(bool, &Made)> {
        self.apart.as_ref().map(|apart| (true, apart)).or_else(|| Some((false, self.made.as_ref()?)))
    }

    /// Whether the page that is seen stands apart; the first that can be gone to, the one that is seen, and the one after the last.
    fn seen(&self) -> Option<(bool, [usize; 3])> {
        let (is_apart, made) = self.seen_of()?;
        let [first, next] = made.room_of(self.at.test)?;
        let page = (first + self.at.page).min(next.saturating_sub(1)).max(first);
        Some((is_apart, if is_apart { [first, page, next] } else { [0, page, made.pages.count()] }))
    }

    /// Where the page at this place is.
    fn at_page(&self, page: usize) -> At {
        self.made.as_ref().map(|made| made.at(page)).unwrap_or_default()
    }

    /// Paints the page at this place, as large as there is room.
    fn paint_page(&mut self, ui: &mut egui::Ui, page: usize, title: &str) {
        let room = ui.available_rect_before_wrap();
        let Some((_, made)) = self.seen_of() else { return };
        let [wide, high] = made.pages.size();
        let scale = (f64::from(room.width()) / wide).min(f64::from(room.height()) / high).max(0.0);
        let paper = Rect::from_center_size(room.center(), vec2((wide * scale) as f32, (high * scale) as f32));
        if paper.width() < 1.0 || paper.height() < 1.0 {
            return;
        }
        let px = [paper.width(), paper.height()].map(|side| (side * ui.ctx().pixels_per_point()).round().clamp(1.0, MOST_PX) as u32);
        let key = (made.serial, page, px);
        if self.picture.as_ref().is_none_or(|picture| picture.of != key) {
            let sheet = ecad_model::palette::sheet::PAPER.sheet;
            let k = made.pages.unit();
            let view = PreviewView { center: Pt::new(wide * k / 2.0, high * k / 2.0), height: high * k };
            let per_mm = f64::from(px[1]) / high;
            let drawn = rasterise(&made.pages.drawing(page), view, px[0], px[1], [sheet.r, sheet.g, sheet.b], per_mm as f32);
            self.picture = drawn.ok().map(|drawn| {
                let image = ecad_widgets::rgba_image([drawn.width as usize, drawn.height as usize], &drawn.rgba);
                let texture = ui.ctx().load_texture(PAGE, image, egui::TextureOptions::LINEAR);
                Picture { of: key, texture, words: format!("{title}\n{}", made.pages.words(page)) }
            });
        }
        if let Some(picture) = &self.picture {
            let shown = ui.interact(paper, ui.scope_id().with("paper"), Sense::hover());
            shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &picture.words));
            prim::author_id(&shown, PAPER);
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(picture.texture.id(), paper, whole, ecad_widgets::style::NO_TINT);
        }
        let edge = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
        ui.painter().rect_stroke(paper, 0.0, edge, StrokeKind::Outside);
    }

    /// How many of the ticked tests run before the file is written.
    fn run_first(&self) -> usize {
        let lacks = self.made.as_ref().filter(|_| self.unproven() == Unproven::RunFirst).map(|made| made.lacks.as_slice()).unwrap_or_default();
        lacks.iter().filter(|lack| lack.can_run).count()
    }

    fn go_words(&self) -> String {
        match self.run_first() {
            0 => tr!("simulation.export.title").to_string(),
            1 => tr!("simulation.export.run_and_export_one").to_string(),
            n => tr!("simulation.export.run_and_export_many", n = n),
        }
    }

    /// The tests without a result that counts, what is done with them, and what goes on the pages.
    fn choices(&mut self, ui: &mut egui::Ui, did: &mut Option<Did>) {
        let (chosen, n_ticked) = (self.unproven(), self.ticked());
        let Some(made) = &self.made else { return };
        let all = made.of.rows.len();
        wrapped(ui, &tr!("simulation.export.goes_in", n = n_ticked, all = all), Tone::Neutral);
        ui.add_space(space::S);
        if made.lacks.is_empty() {
            if n_ticked > 0 {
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
                let is_last = self.which == Which::Last;
                // Of an earlier run there must be a test in the project that can run.
                if choice == Unproven::RunFirst && !is_last && !made.lacks.iter().any(|lack| lack.can_run) {
                    continue;
                }
                if Radio::new(chosen == choice, words).show(ui).clicked() {
                    self.wrote = None;
                    match (choice, is_last) {
                        (Unproven::RunFirst, false) => *did = Some(Did::RunFirst),
                        (_, true) => self.unproven = choice,
                        (_, false) => self.unproven_then = choice,
                    }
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
            (self.path, self.is_given, self.wrote) = (path, true, None);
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
