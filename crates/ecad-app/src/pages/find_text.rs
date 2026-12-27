//! Find and replace: words looked for in the notes and texts drawn on the pages.
//!
//! The list has a row for each text found: its page and field, the line with the words and the line as it would read. A click
//! on a row goes there, and the window stays beside the drawing. Rows can be left out by their tick. Replace changes the
//! ticked ones in one step (`replacetext`), so one undo takes it back. Tags and wire numbers are not looked in.
//!
//! **Update map:** `findtext` runs when what is asked changes and when the project has changed; nothing is read otherwise.

use std::collections::BTreeSet;

use ecad_electrical::pages::commands::texts::{Findtext, FindtextParams, FoundText, Replacetext, ReplacetextParams};
use ecad_model::ItemId;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Checkbox, Kind, Tone};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui;

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// Stable ids (author ids) of the window's parts. A row is `ecad.findtext.row.<n>`, its tick `ecad.findtext.tick.<n>`.
pub const WINDOW: &str = "ecad.findtext";
pub const FIND: &str = "ecad.findtext.find";
pub const WITH: &str = "ecad.findtext.with";
pub const MATCH_CASE: &str = "ecad.findtext.case";
pub const WHOLE_WORDS: &str = "ecad.findtext.whole";
pub const REPLACE: &str = "ecad.findtext.replace";
pub const ROW: &str = "ecad.findtext.row";
pub const TICK: &str = "ecad.findtext.tick";

/// Where the window opens, below the top of the program's window.
const TOP: f32 = 152.0;
const ROW_H: f32 = 40.0;
const LIST_H: f32 = 320.0;
/// The room for a row's tick, and for its page and field.
const TICK_W: f32 = 24.0;
const PLACE_W: f32 = 72.0;

/// The window's state.
#[derive(Debug, Default)]
pub struct FindText {
    find: String,
    with: String,
    match_case: bool,
    whole_word: bool,
    found: Vec<FoundText>,
    total: usize,
    /// Texts whose tick is off.
    left_out: BTreeSet<ItemId>,
    /// What the list was read for: the question, and the project's last change.
    read: Option<(FindtextParams, u64)>,
    said: Option<(String, Tone)>,
    /// The first field has had the keyboard.
    focused: bool,
}

/// What was asked for in the window.
enum Act {
    GoTo(usize),
    Replace,
}

impl FindText {
    fn question(&self) -> FindtextParams {
        FindtextParams {
            find: self.find.clone(),
            replace: Some(self.with.clone()),
            match_case: self.match_case,
            whole_word: self.whole_word,
            page: None,
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, writable: bool) -> Option<Act> {
        let mut act = None;
        ui.spacing_mut().item_spacing.y = space::XS;
        let field = |ui: &mut egui::Ui, text: &mut String, label: &str, id: &str| {
            w::row(ui, label, |ui| TextEntry::new(text, label).author_id(id).width(ui.available_width()).show(ui))
        };
        let find = field(ui, &mut self.find, tr!("reports.panel.find"), FIND);
        if !std::mem::replace(&mut self.focused, true) {
            find.request_focus();
        }
        field(ui, &mut self.with, tr!("settings.style_catalogues.replace_with"), WITH);
        ui.horizontal(|ui| {
            let case = Checkbox::new(&mut self.match_case, tr!("pages.find_text.match_case")).show(ui);
            prim::author_id(&case, MATCH_CASE);
            ui.add_space(space::L);
            let whole = Checkbox::new(&mut self.whole_word, tr!("pages.find_text.whole_words")).show(ui);
            prim::author_id(&whole, WHOLE_WORDS);
        });
        ui.separator();
        ui.allocate_ui(egui::vec2(ui.available_width(), LIST_H), |ui| {
            ui.set_min_height(LIST_H);
            if self.found.is_empty() {
                let words = if self.find.is_empty() { tr!("pages.find_text.looks_in") } else { tr!("pages.find_text.nothing_found") };
                ui.add(egui::Label::new(w::rich(ui, words, ui_type::SMALL, w::text_3())).wrap());
                return;
            }
            ecad_widgets::paging::rows(ui, egui::Id::unique("ecad.findtext.rows"), self.found.len(), ROW_H, None, |ui, range| {
                for i in range {
                    if self.row(ui, i, writable) {
                        act = Some(Act::GoTo(i));
                    }
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.set_height(size::CONTROL);
            if !self.found.is_empty() {
                let found = tr!("pages.find_text.found_n_in_texts", n = self.total.to_string(), texts = self.found.len().to_string());
                ui.label(w::rich(ui, found, ui_type::SMALL, w::text_2()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n: usize = self.ticked().map(|t| t.count).sum();
                let label = match self.with.is_empty() {
                    true => tr!("pages.find_text.remove_n", n = n.to_string()),
                    false => tr!("pages.find_text.replace_n", n = n.to_string()),
                };
                let blocked = match (writable, n) {
                    (false, _) => Some(crate::text::label(crate::commands::actions::READ_ONLY)),
                    (_, 0) => Some(tr!("pages.find_text.nothing_found")),
                    _ => None,
                };
                if ecad_widgets::dialog::action(ui, &label, Kind::Primary, REPLACE, blocked).clicked() {
                    act = Some(Act::Replace);
                }
            });
        });
        if let Some((words, tone)) = &self.said {
            prim::note(ui, words, *tone);
        }
        act
    }

    fn ticked(&self) -> impl Iterator<Item = &FoundText> {
        self.found.iter().filter(|t| !self.left_out.contains(&t.text))
    }

    /// Row `i`; whether it was clicked.
    fn row(&mut self, ui: &mut egui::Ui, i: usize, writable: bool) -> bool {
        let Some(t) = self.found.get(i) else { return false };
        let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(rect, 0.0, w::raised());
        }
        let place = match &t.field {
            Some(f) => format!("{} / {f}", t.number),
            None => t.number.clone(),
        };
        let (before, after) = changed_line(&t.says, t.after.as_deref().unwrap_or_default());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{place} {before}")));
        prim::author_id(&r, &format!("{ROW}.{i}"));
        let at = |left: f32, width: f32| egui::Rect::from_min_size(egui::pos2(rect.left() + left, rect.top()), egui::vec2(width, rect.height()));
        let inside = |ui: &mut egui::Ui, at: egui::Rect| {
            ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)))
        };
        if writable {
            let mut on = !self.left_out.contains(&t.text);
            let tick = Checkbox::new(&mut on, "").show(&mut inside(ui, at(0.0, TICK_W)));
            prim::author_id(&tick, &format!("{TICK}.{i}"));
            match on {
                true => self.left_out.remove(&t.text),
                false => self.left_out.insert(t.text),
            };
        }
        let line = |ui: &mut egui::Ui, words: &str, colour| {
            ui.add(egui::Label::new(w::rich(ui, words, ui_type::BODY, colour)).truncate().selectable(false).sense(egui::Sense::empty()))
        };
        line(&mut inside(ui, at(TICK_W, PLACE_W)), &place, w::text_2());
        let words = at(TICK_W + PLACE_W, rect.width() - TICK_W - PLACE_W);
        let mut ui = ui
            .new_child(egui::UiBuilder::new().max_rect(words.shrink2(egui::vec2(0.0, space::XXS))).layout(egui::Layout::top_down(egui::Align::Min)));
        ui.spacing_mut().item_spacing.y = 0.0;
        line(&mut ui, before, w::text());
        if !self.with.is_empty() {
            line(&mut ui, &format!("\u{2192} {after}"), w::accent_text());
        }
        r.clicked()
    }
}

/// The first line of `before` that reads otherwise in `after`, and how it reads there.
fn changed_line<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    let first = |s: &'a str| s.lines().next().unwrap_or_default();
    before.lines().zip(after.lines().chain(std::iter::repeat(""))).find(|(b, a)| b != a).unwrap_or((first(before), first(after)))
}

impl App {
    /// Open Find and replace, or bring its first field the keyboard again.
    pub fn open_find_text(&mut self) {
        let d = self.dialogs.find_text.get_or_insert_default();
        (d.focused, d.said) = (false, None);
    }

    /// Reads the list again when the question or the project has changed.
    fn read_found_text(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let Ok(head) = p.read(&mut self.cad.session, |p, _| p.ledger.head()) else { return };
        let Some(d) = &self.dialogs.find_text else { return };
        let now = (d.question(), head);
        if d.read.as_ref() == Some(&now) {
            return;
        }
        let asked_anew = d.read.as_ref().is_none_or(|(q, _)| q.find != now.0.find);
        let found = if now.0.find.is_empty() { Ok(Default::default()) } else { self.call::<Findtext>(now.0.clone()) };
        let Some(d) = &mut self.dialogs.find_text else { return };
        if asked_anew {
            d.left_out.clear();
            d.said = None;
        }
        match found {
            Ok(r) => (d.found, d.total) = (r.texts, r.total),
            Err(e) => {
                (d.found, d.total) = (Vec::new(), 0);
                d.said = Some((e.to_string(), Tone::Error));
            }
        }
        d.read = Some(now);
    }

    /// The window, while it is open.
    pub(crate) fn find_text_window(&mut self, ctx: &egui::Context) {
        if !self.project_open() {
            self.dialogs.find_text = None;
        }
        if self.dialogs.find_text.is_none() {
            return;
        }
        self.read_found_text();
        let writable = self.writable();
        let Some(d) = &mut self.dialogs.find_text else { return };
        let mut open = true;
        // Under the ribbon, beside the cards on the right.
        let right_top = ctx.content_rect().right_top() + egui::vec2(-size::DIALOG_S - crate::shell::layout::RIGHT_W_WIDE - space::XL, TOP);
        let shown = egui::Window::new(tr!("commands.actions.find_and_replace"))
            .id(egui::Id::unique(WINDOW))
            .collapsible(false)
            .resizable(false)
            .default_pos(right_top)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(size::DIALOG_S);
                d.body(ui, writable)
            });
        let typed_in = shown
            .as_ref()
            .is_some_and(|s| ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| r.layer_id == s.response.layer_id));
        if !open || (typed_in && ecad_widgets::keys::take_escape(ctx)) {
            self.dialogs.find_text = None;
            return;
        }
        match shown.and_then(|s| s.inner).flatten() {
            Some(Act::GoTo(i)) => {
                if let Some(t) = d.found.get(i) {
                    let (page, at) = (t.page, t.at.0);
                    self.goto_place(page, at);
                }
            }
            Some(Act::Replace) => {
                let q = d.question();
                let p = ReplacetextParams {
                    find: q.find,
                    replace: d.with.clone(),
                    match_case: q.match_case,
                    whole_word: q.whole_word,
                    page: None,
                    texts: Some(d.ticked().map(|t| t.text).collect()),
                };
                let said = match self.call::<Replacetext>(p) {
                    Ok(r) => (r.message, Tone::Ok),
                    Err(e) => (e.to_string(), Tone::Error),
                };
                if let Some(d) = &mut self.dialogs.find_text {
                    d.said = Some(said);
                }
            }
            None => {}
        }
    }
}
