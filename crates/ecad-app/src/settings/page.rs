//! The settings pages that are made of lines ([`crate::settings::lines`]): Sheets, Text and tags, Wires and cables, Terminals
//! and connectors, PLC, Panel and power, and Lists and release.
//!
//! A setting has its plain name and what it changes at the left, what sets it in the middle, and where its value comes from at
//! the right, with **Put back** where the project sets it. A group or a table is a heading with what it is for under it, then its
//! rows from the left edge of the page; the values of a group start where those of the single settings do ([`group_row`]). A default is written when its field is left, as one `setdefault`;
//! Esc puts back what was typed. The project's own fields are written in the same way ([`crate::settings::leave`]).
//! Fine measures stand folded at the foot, under **More** and **Sizes**.
//!
//! **What is in view is worked out, and nothing else.** A line outside the scrolled part takes the room it had and is not
//! drawn, and a default's value is read from the project when its line is first drawn, then kept until the next change.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::defaults::pages::COVER_BLOCKS;
use ecad_electrical::defaults::plc::TypeColour;
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_electrical::styles::commands::restore::{Restoredefaults, RestoredefaultsParams};
use ecad_model::registry::{Entry, Kind, Level, Scope, Source};
use ecad_model::{LengthUnit, StyleCatalogue, UserFieldNo, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim;
use ecad_widgets::tokens::{Icon, line as line_px, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::lines::{self, Fold, Line, Own};
use crate::settings::sheets::Popout;
use crate::settings::standards_list::{self, blank_of, box_text, choice_shown, is_connector_type, source_word, typed_value, value_text};
use crate::settings::texts::Sample;
use crate::settings::{Section, connector_types, cover};
use crate::shell::app::App;
use crate::shell::bar;

/// Stable ids (author ids): a default's value, its Put back and the link to where its value comes from, each followed by
/// `.<key>`.
pub const VALUE: &str = "ecad.setting.value";
pub const RESET: &str = "ecad.setting.put_back";
pub const CHAIN: &str = "ecad.setting.from";
/// The heading of a line that opens, followed by the word of what it opens.
pub const OPENS: &str = "ecad.setting.open";
/// A tab of a page with several subjects, followed by the message id of its name.
pub const TAB: &str = "ecad.setting.tab";

/// The widest a page's lines grow; the column of names, up to where the values start; a value.
const MAX_W: f32 = 1120.0;
const WORDS_W: f32 = 330.0;
const WORDS_MIN_W: f32 = 220.0;
const VALUE_W: f32 = 240.0;
/// The height a single setting is taken to have until it is drawn, and those of a group's heading and of each of its rows.
const LINE_H: f32 = 48.0;
const GROUP_H: f32 = 70.0;
const ROW_H: f32 = 32.0;
/// The height of the tabs.
const TABS_H: f32 = 32.0;
/// The room under a table for the heading of More, and the least a table with pages is given.
const MORE_H: f32 = 76.0;
const TABLE_MIN_H: f32 = 200.0;
/// The room of a table that opens from its line.
const TABLE_H: f32 = 460.0;

/// The value of a default as its line shows it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shown {
    pub(super) text: String,
    pub(super) from: Source,
}

/// What the pages have read of the project at one change count.
#[derive(Debug, Default)]
pub(super) struct Kept {
    pub(super) seen: Option<(u64, u64)>,
    unit: LengthUnit,
    connector_types: Vec<connector_types::OwnType>,
    pub(super) user_fields: Vec<(UserFieldNo, String)>,
    values: BTreeMap<&'static str, Shown>,
    /// The styles of a catalogue, id and name.
    styles: BTreeMap<StyleCatalogue, Vec<(String, String)>>,
    /// The words each text is shown with, from the project, and its tag letters.
    pub(super) words: Option<crate::settings::texts::Words>,
    pub(super) letters: Option<Vec<crate::settings::tag_letters::Row>>,
}

/// The line to show, and the default in it that takes the keyboard.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Go {
    pub(crate) line: &'static Line,
    pub(crate) key: Option<&'static str>,
}

/// The pages' state.
#[derive(Debug, Default)]
pub struct PageView {
    pub(super) kept: Kept,
    /// The texts of the table as they print, by their row.
    pub(super) samples: BTreeMap<String, Sample>,
    /// Where the page's lines start, and the width of the texts' samples as last drawn.
    top: f32,
    pub(super) sample_w: f32,
    /// The letter being added, and what it stands for.
    pub(super) new_letter: (String, String),
    /// Registry key → (the value it was typed over, the text). A value changed elsewhere drops the typing.
    edits: BTreeMap<&'static str, (String, String)>,
    pub(super) error: Option<(&'static str, String)>,
    /// The name being typed for a connector type of one's own.
    naming: Option<String>,
    /// The cover's tab.
    pub(super) cover: cover::CoverView,
    /// The tab each page was left at, for as long as the program runs.
    tabs: BTreeMap<&'static str, &'static str>,
    /// What is unfolded, by its stable id.
    open: BTreeSet<String>,
    /// The height each line had when it was last drawn, by its id, and the line with the keyboard.
    heights: BTreeMap<&'static str, f32>,
    typing: Option<&'static str>,
    /// The line to scroll to, once.
    pub(crate) go: Option<Go>,
    /// How many values have been read from the project (tests).
    pub reads: u64,
}

/// What a line asked for this frame.
pub(super) enum Do {
    Apply(&'static Entry, String),
    Reset(&'static Entry),
    /// Several put back in one step.
    ResetAll(&'static [&'static Entry]),
    Chain(&'static str),
    Potentials,
    WireTypes,
}

/// The height `line` is taken to have until it is drawn.
fn height_until_drawn(line: &Line) -> f32 {
    match line.keys.len() {
        0 | 1 => LINE_H,
        n => GROUP_H + ROW_H * n as f32,
    }
}

/// Whether `sec` is a page of lines drawn by [`show`], with its own scroll and foot.
pub fn is_page(sec: Section) -> bool {
    sec != Section::Standard && lines::of(sec).next().is_some()
}

/// The widget id of what opens from the line of `own`.
pub fn opens_id(own: Own) -> String {
    match own {
        Own::Catalogue(word) => format!("{OPENS}.{}", ecad_model::Word::word(word)),
        _ => format!("{OPENS}.page_types"),
    }
}

/// Draw page `sec`.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, sec: Section) {
    if !t.project_open() {
        prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let tab = tab(t, ui, sec);
    let copy = lines::of(sec).any(|l| l.own.is_some_and(Own::in_copy));
    if copy {
        t.follow_project_props(Popout::Settings);
    }
    let body = Rect::from_min_max(pos2(ui.max_rect().left(), ui.cursor().top()), ui.max_rect().max);
    let mut todo = None;
    let mut view = std::mem::take(&mut t.settings.page);
    crate::settings::in_rect(ui, body, "ecad.setting.body", |ui| {
        egui::ScrollArea::vertical().id_salt(("ecad.setting.scroll", sec.name(), tab)).auto_shrink([false, false]).show(ui, |ui| {
            if tab != Some(lines::COVER) {
                ui.set_max_width(ui.available_width().min(MAX_W));
            }
            if tab == Some(lines::COVER) {
                cover::beside_picture(t, ui, &mut view, |t, ui, view| view.lines(t, ui, sec, tab, &mut todo));
            } else {
                view.lines(t, ui, sec, tab, &mut todo);
            }
            ui.add_space(space::L);
        });
    });
    // A list drawn in a line may have asked for another place.
    let go = t.settings.page.go.take();
    t.settings.page = view;
    if go.is_some() {
        t.settings.page.go = go;
    }
    act(t, todo);
    if copy {
        t.settle_project_props(ui.ctx());
    }
}

/// The tabs of page `sec` and the one that is shown: the one of the line to go to, the one clicked, or the one the page was left
/// at. What is typed is written before another is shown.
fn tab(t: &mut App, ui: &mut egui::Ui, sec: Section) -> Option<&'static str> {
    let tabs = lines::tabs(sec);
    let first = *tabs.first()?;
    let was = t.settings.page.tabs.get(sec.name()).copied().unwrap_or(first);
    let ids: Vec<String> = tabs.iter().map(|tab| format!("{TAB}.{tab}")).collect();
    let words = tabs.iter().map(|tab| crate::text::by_id(tab));
    let named: Vec<prim::Tab<'_>> = ids.iter().map(String::as_str).zip(words).collect();
    let wanted = t.settings.page.go.filter(|g| g.line.section == sec).and_then(|g| g.line.tab);
    let shown = wanted.unwrap_or(was);
    let clicked = prim::tabs(ui, TABS_H, &named, tabs.iter().position(|x| *x == shown).unwrap_or(0));
    hairline(ui);
    ui.add_space(space::M);
    if let Some(i) = clicked {
        t.settings.page.go = None;
        t.settings.page.tabs.insert(sec.name(), tabs.get(i).copied().unwrap_or(first));
        leave(t);
        // This frame shows the page as it was; the next one shows the tab.
        ui.ctx().request_repaint();
        return Some(shown);
    }
    if shown != was {
        t.settings.page.tabs.insert(sec.name(), shown);
    }
    Some(shown)
}

/// The one line `line`, drawn on a page of its own making (Standard).
pub(crate) fn show_line(t: &mut App, ui: &mut egui::Ui, line: &'static Line) {
    let mut todo = None;
    let mut view = std::mem::take(&mut t.settings.page);
    view.sync(t);
    view.line(t, ui, line, &mut todo);
    t.settings.page = view;
    act(t, todo);
}

fn act(t: &mut App, todo: Option<Do>) {
    match todo {
        Some(Do::Chain(key)) => t.open_standard(Some(key)),
        Some(Do::Potentials) => t.open_potentials(),
        Some(Do::WireTypes) => t.open_wire_types(),
        Some(Do::Apply(e, typed)) => {
            let refusal = apply(t, e, &typed);
            settle(t, e, refusal);
        }
        Some(Do::Reset(e)) => {
            let refusal = t.run_typed::<default_cmds::Setdefault>(&default_cmds::call(e.key, Level::Project, Target::Project, None));
            settle(t, e, refusal);
        }
        Some(Do::ResetAll(all)) => {
            let keys = all.iter().map(|e| e.key.to_string()).collect();
            let refusal = t.run_typed::<Restoredefaults>(&RestoredefaultsParams { keys, ..RestoredefaultsParams::default() });
            if let Some(e) = all.first() {
                settle(t, e, refusal);
            }
        }
        None => {}
    }
}

/// Set the project's value of `e` to what was typed; the refusal, if there is one.
fn apply(t: &mut App, e: &'static Entry, typed: &str) -> Option<String> {
    let call = typed_value(e, typed, t.settings.page.kept.unit)
        .and_then(|v| default_cmds::json_stored_text(e, &serde_json::Value::String(v)))
        .map(|s| default_cmds::call(e.key, Level::Project, Target::Project, Some(&s)));
    match call {
        Ok(c) => t.run_typed::<default_cmds::Setdefault>(&c),
        Err(why) => Some(why.to_string()),
    }
}

/// After a default was set or put back: its typing is dropped, unless it was refused.
fn settle(t: &mut App, e: &'static Entry, refusal: Option<String>) {
    let v = &mut t.settings.page;
    v.error = refusal.map(|why| (e.key, why));
    if v.error.is_none() {
        v.edits.remove(e.key);
    }
}

/// Write what is typed in a field that goes away before it was left: another page is opened, or Settings is closed.
pub(crate) fn leave(t: &mut App) {
    let order = t.settings.page.kept.values.get(COVER_BLOCKS.key).map(|v| v.text.clone()).unwrap_or_default();
    let share = cover::left(&mut t.settings.page.cover, &order).map(|order| (COVER_BLOCKS.key, order));
    let typed: Vec<(&'static str, String)> = std::mem::take(&mut t.settings.page.edits)
        .into_iter()
        .filter(|(_, (was, now))| was.trim() != now.trim())
        .map(|(k, (_, now))| (k, now.trim().to_string()))
        .chain(share)
        .collect();
    let writable = t.project_open() && !t.header().read_only;
    for (key, typed) in typed.into_iter().filter(|_| writable) {
        if let Some(e) = ecad_drawing_style::REGISTRY.find(key)
            && let Some(why) = apply(t, e, &typed)
        {
            t.cad.session.echo(why);
        }
    }
    t.settings.page.error = None;
    crate::settings::frames::leave(t);
    crate::settings::user_fields::leave(t);
    t.drop_project_props();
}

impl PageView {
    /// Drop what was read before the project changed.
    fn sync(&mut self, t: &mut App) {
        let serial = t.seen.project_serial;
        let Some(p) = t.project.clone() else { return };
        let seen = self.kept.seen;
        let fresh = p.read(&mut t.cad.session, |p, _| {
            let now = (serial, p.change_count());
            (seen != Some(now)).then(|| {
                let doc = p.ledger.document();
                Kept {
                    seen: Some(now),
                    unit: doc.settings().length_unit,
                    connector_types: connector_types::read(doc),
                    user_fields: ecad_electrical::user_fields::named(doc, ecad_model::objects::fields::Object::Device),
                    ..Kept::default()
                }
            })
        });
        if let Ok(Some(kept)) = fresh {
            self.kept = kept;
        }
    }

    /// The value of `e`, read once for each state of the project.
    pub(super) fn value(&mut self, t: &mut App, e: &'static Entry) -> Option<Shown> {
        if let Some(v) = self.kept.values.get(e.key) {
            return Some(v.clone());
        }
        self.reads += 1;
        let (unit, styled) = (self.kept.unit, style_of(e).filter(|c| !self.kept.styles.contains_key(&c.catalogue)));
        let (shown, styles) = t.read_doc(|doc| {
            let r = ecad_model::registry::resolve(doc, e, Scope::project());
            let shown = Shown { text: value_text(e, &r, unit), from: r.from };
            let styles = styled.map(|c| {
                let rows = ecad_model::registry::styles::rows(doc, c);
                (c.catalogue, rows.into_iter().map(|r| (r.id.text(), r.name)).collect::<Vec<_>>())
            });
            (shown, styles)
        })?;
        self.kept.values.insert(e.key, shown.clone());
        self.kept.styles.extend(styles);
        Some(shown)
    }

    /// The lines of `sec` on its tab `tab`, those in view drawn.
    fn lines(&mut self, t: &mut App, ui: &mut egui::Ui, sec: Section, tab: Option<&'static str>, todo: &mut Option<Do>) {
        self.sync(t);
        self.top = ui.cursor().top();
        if let Some(Go { line, .. }) = self.go.filter(|g| g.line.section == sec) {
            self.open.extend(line.fold.map(|f| fold_id(sec, line.tab, f)));
            if let Some(own) = line.own.filter(|o| o.opens() && !line.named_by_tab()) {
                self.unfold(&opens_id(own));
            }
        }
        // A line is scrolled to until it is in view and those around it have the height they are drawn with.
        let (mut shown, mut settled) = (false, true);
        for fold in std::iter::once(None).chain(Fold::ALL.map(Some)) {
            let mut lines = lines::of(sec).filter(|l| l.fold == fold && l.tab == tab).peekable();
            if lines.peek().is_none() {
                continue;
            }
            if let Some(f) = fold {
                ui.add_space(space::M);
                if !self.heading(ui, &fold_id(sec, tab, f), f.name(), fold_words(f)) {
                    continue;
                }
            }
            for line in lines {
                let height = self.heights.get(line.id()).copied().unwrap_or_else(|| height_until_drawn(line));
                let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
                let wanted = self.go.is_some_and(|g| g.line == line) || self.typing == Some(line.id());
                if !wanted && !ui.is_rect_visible(room) {
                    ui.allocate_space(room.size());
                    continue;
                }
                let r = ui.scope(|ui| self.line(t, ui, line, todo)).response;
                let was = self.heights.insert(line.id(), r.rect.height());
                settled &= was.is_some_and(|h| (h - r.rect.height()).abs() < 0.5);
                if self.go.is_some_and(|g| g.line == line) {
                    // A line taller than the room is shown from its top.
                    let tall = r.rect.height() > ui.clip_rect().height();
                    r.scroll_to_me_animation(Some(if tall { egui::Align::Min } else { egui::Align::Center }), egui::style::ScrollAnimation::none());
                    let seen = if tall { r.rect.center_top() + vec2(0.0, LINE_H) } else { r.rect.center() };
                    shown = ui.clip_rect().contains(seen);
                }
                let typing = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).is_some_and(|f| r.rect.contains_rect(f.rect));
                if typing {
                    self.typing = Some(line.id());
                } else if self.typing == Some(line.id()) {
                    self.typing = None;
                }
            }
        }
        if shown && settled {
            self.go = None;
        }
    }

    /// Unfold `id`. One table is open at a time: they share the style picked in them and its detail.
    fn unfold(&mut self, id: &str) {
        if id.starts_with(OPENS) {
            self.open.retain(|o| !o.starts_with(OPENS));
        }
        self.open.insert(id.to_string());
    }

    /// The heading of a closed part of the page; whether it is open.
    fn heading(&mut self, ui: &mut egui::Ui, id: &str, name: &str, words: &str) -> bool {
        let open = self.open.contains(id);
        if opener(ui, open, words, name) {
            if open {
                self.open.remove(id);
            } else {
                self.unfold(id);
            }
        }
        self.open.contains(id)
    }

    /// One line, over a hairline.
    fn line(&mut self, t: &mut App, ui: &mut egui::Ui, line: &'static Line, todo: &mut Option<Do>) {
        let group = line.own.map_or(line.keys.len() > 1, Own::group);
        if let (Some(Own::Catalogue(word)), true) = (line.own, line.named_by_tab()) {
            // The tab is the table's own: it stands open, down to the foot of the page.
            small(ui, line.what());
            ui.add_space(space::S);
            let room = to_the_foot(ui, TABLE_MIN_H);
            crate::settings::in_rect(ui, room, &opens_id(Own::Catalogue(word)), |ui| crate::settings::standards::catalogue(t, ui, word));
        } else if let Some(own) = line.own.filter(|o| o.opens()) {
            ui.add_space(space::S);
            let id = opens_id(own);
            let open = self.heading(ui, &id, &id, line.name());
            small(ui, line.what());
            if open {
                ui.add_space(space::S);
                let (_, room) = ui.allocate_space(vec2(ui.available_width(), TABLE_H));
                crate::settings::in_rect(ui, room, &id, |ui| {
                    if let Own::Catalogue(word) = own {
                        crate::settings::standards::catalogue(t, ui, word);
                    }
                });
            }
        } else if matches!(line.own, Some(Own::PageTypes | Own::Frames | Own::Cover)) {
            // Each writes its own heading: the tab has its name.
            ui.add_space(space::S);
            self.controls(t, ui, line, todo);
        } else if group && line.named_by_tab() {
            small(ui, line.what());
            ui.add_space(space::S);
            self.controls(t, ui, line, todo);
        } else if group && self.headed_by_first(line) {
            self.group_of_first(t, ui, line, todo);
        } else if group {
            group_heading(ui, line.name(), line.what());
            self.controls(t, ui, line, todo);
        } else {
            framed(ui, line.name(), line.what(), |ui| self.controls(t, ui, line, todo));
        }
        ui.add_space(space::S);
        hairline(ui);
    }

    /// Whether the first default of the group `line` has the group's own name.
    fn headed_by_first(&self, line: &Line) -> bool {
        let first = line.own.is_none().then(|| line.keys.first()).flatten();
        first.and_then(|k| ecad_drawing_style::REGISTRY.find(k)).is_some_and(|e| short_name(e) == line.name())
    }

    /// A group whose first default has its name: the name stands once, with that default's value beside it.
    fn group_of_first(&mut self, t: &mut App, ui: &mut egui::Ui, line: &'static Line, todo: &mut Option<Do>) {
        let defaults: Vec<&'static Entry> = line.keys.iter().filter_map(|k| ecad_drawing_style::REGISTRY.find(k)).collect();
        let Some((first, rest)) = defaults.split_first() else { return };
        framed(ui, line.name(), line.what(), |ui| self.default(t, ui, line, first, false, todo));
        ui.add_space(space::S);
        for e in rest {
            self.default(t, ui, line, e, true, todo);
        }
    }

    /// What sets the line.
    fn controls(&mut self, t: &mut App, ui: &mut egui::Ui, line: &'static Line, todo: &mut Option<Do>) {
        match line.own {
            None => {
                let several = line.keys.len() > 1;
                for e in line.keys.iter().filter_map(|k| ecad_drawing_style::REGISTRY.find(k)) {
                    self.default(t, ui, line, e, several, todo);
                }
            }
            Some(Own::TextTable) => self.texts(t, ui, todo),
            Some(Own::LetterWords) => self.tag_letters(t, ui),
            Some(Own::Frames) => crate::settings::frames::show(t, ui),
            Some(Own::Cover) => self.cover(t, ui, todo),
            Some(Own::PageTypes) => {
                let room = to_the_foot(ui, crate::settings::pages::height(t));
                crate::settings::in_rect(ui, room, "ecad.setting.page_types", |ui| crate::settings::pages::show(t, ui));
            }
            Some(Own::StripParts) => {
                let room = height_to_foot(ui);
                crate::settings::strip_defaults::parts(t, ui, room);
            }
            Some(Own::StripSizes) => crate::settings::strip_defaults::sizes(t, ui),
            Some(Own::PowerGroups) => crate::settings::power_groups::show(t, ui),
            Some(Own::Wiring) => {
                ui.horizontal(|ui| {
                    if ui.add(prim::Button::new(tr!("shell.workspace.potentials")).small()).clicked() {
                        *todo = Some(Do::Potentials);
                    }
                    if ui.add(prim::Button::new(tr!("generated.wire_types")).small()).clicked() {
                        *todo = Some(Do::WireTypes);
                    }
                });
            }
            Some(own) => {
                if let Some(d) = t.dialogs.project_props.as_mut() {
                    d.own(ui, own, line.name());
                }
            }
        }
    }

    /// The default `e`: its own name where the line holds `several`, its value, and where that comes from.
    fn default(&mut self, t: &mut App, ui: &mut egui::Ui, line: &Line, e: &'static Entry, several: bool, todo: &mut Option<Do>) {
        let Some(Shown { text: current, from }) = self.value(t, e) else { return };
        let on = t.writable() && e.allows(Level::Project);
        let own_name = short_name(e);
        let label = if several { own_name.as_str() } else { line.name() };
        let value = |ui: &mut egui::Ui| {
            let left = ui.cursor().left();
            self.control(ui, e, &current, label, on, VALUE_W, todo);
            // The source stands in a column of its own, whatever the value's width.
            let gap = VALUE_W - (ui.cursor().left() - ui.spacing().item_spacing.x - left);
            ui.add_space(gap.max(0.0) + space::S);
            source(ui, e, from, label, on, todo);
        };
        if several {
            group_row(ui, label, value);
        } else {
            ui.horizontal(value);
        }
        self.refusal(ui, e);
    }

    /// Why what was typed for `e` last was refused, if it was.
    pub(super) fn refusal(&self, ui: &mut egui::Ui, e: &'static Entry) {
        if let Some((_, why)) = self.error.as_ref().filter(|(k, _)| *k == e.key) {
            prim::note(ui, why, prim::Tone::Error);
        }
    }

    /// The height a table has from here to the foot of the page, with room for `under` it and for the heading of More: the page
    /// needs no scrolling while More is closed.
    pub(super) fn room_for_table(&self, ui: &egui::Ui, under: f32) -> f32 {
        let above = ui.cursor().top() - self.top;
        (ui.clip_rect().height() - above - under - MORE_H).max(TABLE_MIN_H)
    }

    /// Whether the default `key` is what the page was opened at.
    pub(super) fn goes_to(&self, key: &str) -> bool {
        self.go.is_some_and(|g| g.key == Some(key))
    }

    /// The control of `e`: a choice is picked and a switch flipped, each at once; anything else is typed, and written when it is
    /// left.
    pub(super) fn control(&mut self, ui: &mut egui::Ui, e: &'static Entry, current: &str, label: &str, on: bool, width: f32, todo: &mut Option<Do>) {
        let id = format!("{VALUE}.{}", e.key);
        let go = self.goes_to(e.key);
        let r = match e.kind {
            Kind::Choice(words) => {
                let shown: Vec<&str> = words.iter().map(|w| choice_shown(e, w)).collect();
                let mut at = words.iter().position(|w| w.eq_ignore_ascii_case(current)).unwrap_or(usize::MAX);
                let colour = TypeColour::parse(current)
                    .filter(|_| words == TypeColour::WORDS)
                    .and_then(crate::plc::colours::hue_of)
                    .map(|h| ecad_model::palette::wire::WireColors::one(h.shown()));
                let r = ui.add_enabled_ui(on, |ui| Select::new(&mut at, &shown, label).author_id(&id).swatch(colour).width(width).show(ui)).inner;
                if r.changed()
                    && let Some(w) = words.get(at)
                {
                    *todo = Some(Do::Apply(e, (*w).to_string()));
                }
                r
            }
            Kind::Flag => {
                let yes = ecad_model::naming::words::flag(current).unwrap_or(false);
                let r = crate::settings::pages::switch(ui, yes, on, label);
                prim::author_id(&r, &id);
                if r.clicked() && on {
                    *todo = Some(Do::Apply(e, ecad_model::naming::words::flag_word(!yes).to_string()));
                }
                r
            }
            Kind::Style(c) => {
                let styles = self.kept.styles.get(&c.catalogue).map(Vec::as_slice).unwrap_or_default();
                let shown: Vec<&str> = styles.iter().map(|(_, name)| crate::text::label(name)).collect();
                let mut at = styles.iter().position(|(id, _)| id.eq_ignore_ascii_case(current)).unwrap_or(usize::MAX);
                let r = ui.add_enabled_ui(on, |ui| Select::new(&mut at, &shown, label).author_id(&id).width(width).show(ui)).inner;
                if r.changed()
                    && let Some((style, _)) = styles.get(at)
                {
                    *todo = Some(Do::Apply(e, style.clone()));
                }
                r
            }
            _ if is_connector_type(e) => {
                let (naming, types) = (&mut self.naming, &self.kept.connector_types);
                let pick = |ui: &mut egui::Ui| connector_types::pick(ui, &id, label, width, types, current, naming);
                let (r, picked) = ui.add_enabled_ui(on, pick).inner;
                if let Some(w) = picked {
                    *todo = Some(Do::Apply(e, w));
                }
                r
            }
            _ => {
                let current = box_text(e.key, current);
                let slot = self.edits.entry(e.key).or_insert_with(|| (current.clone(), current.clone()));
                if slot.0 != current {
                    *slot = (current.clone(), current.clone());
                }
                let hint = blank_of(e.key).map_or("", |b| b.words);
                let entry = TextEntry::new(&mut slot.1, label).author_id(&id).placeholder(hint).width(width);
                let entry = match unit_after(e, label) {
                    Some(unit) => entry.number(unit),
                    None => entry,
                };
                let r = ui.add_enabled_ui(on, |ui| entry.show(ui)).inner;
                if r.lost_focus() {
                    if ecad_widgets::keys::take_escape(ui.ctx()) {
                        slot.1.clone_from(&slot.0);
                    } else if on && slot.1.trim() != current {
                        *todo = Some(Do::Apply(e, slot.1.trim().to_string()));
                    }
                }
                r
            }
        };
        if go {
            r.request_focus();
        }
    }
}

/// The unit a number is shown with: the one its own name ends with (`Warn level (%)`), where `label` does not say it.
fn unit_after(e: &'static Entry, label: &str) -> Option<&'static str> {
    let Kind::Number { .. } = e.kind else { return None };
    let (_, unit) = e.label.strip_suffix(')')?.rsplit_once(" (")?;
    (!unit.contains(' ') && !label.ends_with(')')).then_some(unit)
}

/// The catalogue a style default picks from.
fn style_of(e: &Entry) -> Option<&'static ecad_model::registry::styles::Catalogue> {
    match e.kind {
        Kind::Style(c) => Some(c),
        _ => None,
    }
}

fn fold_id(sec: Section, tab: Option<&str>, fold: Fold) -> String {
    format!("{}.{}.{}", fold.name(), sec.name(), tab.unwrap_or_default())
}

fn fold_words(fold: Fold) -> &'static str {
    match fold {
        Fold::More => tr!("inspector.device.more"),
        Fold::Sizes => tr!("settings.fold.sizes"),
    }
}

/// Where the value of `e` comes from, which leads to its chain on Standard, and **Put back** where the project sets it.
pub(super) fn source(ui: &mut egui::Ui, e: &'static Entry, from: Source, label: &str, on: bool, todo: &mut Option<Do>) {
    let s = ecad_widgets::SHELL;
    let words = if from == Source::Project { tr!("connectors.builder.this_project") } else { source_word(from) };
    let ink = if from == Source::Project { s.accent_text } else { s.text_3 };
    let text = egui::RichText::new(words).small().color(ecad_widgets::color(ink));
    let r = ui.add(egui::Label::new(text).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
    let said = tr!("settings.line.where_from", from = words.to_string());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &said));
    prim::author_id(&r, &format!("{CHAIN}.{}", e.key));
    if r.on_hover_text(&said).clicked() {
        *todo = Some(Do::Chain(e.key));
    }
    if from == Source::Project {
        let r = ui.add_enabled(on, prim::Button::new(tr!("shell.cards.home")).kind(prim::Kind::Quiet).small());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, tr!("settings.line.put_back_name", name = label.to_string())));
        prim::author_id(&r, &format!("{RESET}.{}", e.key));
        if r.clicked() {
            *todo = Some(Do::Reset(e));
        }
    }
}

/// A default's name under the line that names its group: what stands after `Level names:`.
pub(super) fn short_name(e: &Entry) -> String {
    if e.label.contains(": ") { crate::text::name_in_item(e.label) } else { crate::text::capital(&standards_list::name_of(e)) }
}

/// The room of a table that has a tab to itself, with what is picked in it beside it: at least `least` high, down to the line
/// under it and out to the right of the page.
fn to_the_foot(ui: &mut egui::Ui, least: f32) -> Rect {
    let (_, mut room) = ui.allocate_space(vec2(ui.available_width(), least.max(height_to_foot(ui))));
    room.set_right(room.right().max(ui.clip_rect().right() - space::XL));
    room
}

/// The height from here down to the line under what a tab holds alone.
fn height_to_foot(ui: &egui::Ui) -> f32 {
    ui.clip_rect().bottom() - ui.cursor().top() - 2.0 * space::S - space::L - 2.0 * ui.spacing().item_spacing.y
}

/// Small words.
fn small(ui: &mut egui::Ui, words: &str) {
    ui.add(egui::Label::new(egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3))).wrap());
}

/// The width of the column of names on a page as wide as `ui`: the values start at its right.
pub(crate) fn names_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() * 0.34).clamp(WORDS_MIN_W, WORDS_W)
}

/// The heading of a group or a table, over what it is for. Its rows follow, from the left edge of the page.
pub(crate) fn group_heading(ui: &mut egui::Ui, name: &str, what: &str) {
    ui.add_space(space::L);
    prim::heading(ui, name);
    small(ui, what);
    ui.add_space(space::S);
}

/// A row of a group: its name at the left, and its value where the value of a single setting starts ([`framed`]).
pub(crate) fn group_row<R>(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let names = names_width(ui);
    named_row(ui, name, names, add)
}

/// [`group_row`] with its name in a column `names` wide ([`names_width`] of the page), for a group narrower than the page.
pub(crate) fn named_row<R>(ui: &mut egui::Ui, name: &str, names: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        words(ui, name, names);
        ui.add_space(space::M);
        add(ui)
    })
    .inner
}

/// `text` in a column `width` wide, on as many lines as it needs.
fn words(ui: &mut egui::Ui, text: &str, width: f32) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
    let g = ui.painter().layout(text.to_string(), bar::font(ui, ui_type::BODY), ink, width - space::S);
    let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y.max(size::CONTROL)), egui::Sense::hover());
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, ink);
}

/// A line's words at the left, `name` over `what`, and what sets it beside them.
pub(crate) fn framed(ui: &mut egui::Ui, name: &str, what: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(space::S);
    let width = names_width(ui);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = space::XXS;
            prim::body(ui, name, false);
            small(ui, what);
        });
        ui.add_space(space::M);
        ui.vertical(add);
    });
}

/// The line under a setting.
pub(crate) fn hairline(ui: &mut egui::Ui) {
    let (x, y) = (ui.max_rect().x_range(), ui.cursor().top());
    ui.painter().hline(x, y, egui::Stroke::new(line_px::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line)));
}

/// A heading that opens and closes what is under it; whether it was clicked.
pub(crate) fn opener(ui: &mut egui::Ui, open: bool, words: &str, id: &str) -> bool {
    const CHEVRON: f32 = 12.0;
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, words));
    prim::author_id(&resp, id);
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 4.0, ecad_widgets::color(s.hover));
    }
    let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
    let at = Rect::from_center_size(pos2(r.left() + CHEVRON / 2.0, r.center().y), egui::Vec2::splat(CHEVRON));
    ecad_widgets::icons::paint(ui.painter(), at, icon, ecad_widgets::color(s.text_2));
    bar::text_at(ui, r.left() + CHEVRON + space::S, r.center().y, words, ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
    resp.clicked()
}

impl App {
    /// Open the page that sets the default `key`, at its line, with the keyboard on it. A default that is set where the
    /// thing itself is edited opens Standard at its row.
    pub fn open_setting(&mut self, key: &str) {
        let Some(line) = lines::place(key) else { return self.open_standard(Some(key)) };
        self.open_line(line, ecad_drawing_style::REGISTRY.find(key).map(|e| e.key));
    }

    /// Open the table of page types, on Sheets.
    pub fn open_page_types(&mut self) {
        if let Some(line) = lines::page_types() {
            self.open_line(line, None);
        }
    }

    /// Open the page of `line`, scrolled to it.
    pub fn open_line(&mut self, line: &'static Line, key: Option<&'static str>) {
        self.open_settings(line.section);
        self.settings.page.go = Some(Go { line, key });
    }
}
