// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What is typed while a command asks for something. The keyboard stays with the drawing, so typing anywhere goes here;
//! it shows beside the cursor (`value_boxes`, `grip_values`).

use egui::{Event, Key, Pos2, Rect, pos2, vec2};

use super::value_entry::{self, Frame, OptionsMenu};
use super::{CadApp, framework, grip_values};
use crate::own::geom::Vec2;
use crate::own::session::Input;

/// What is typed, and the options list at the cursor.
#[derive(Default)]
pub struct Typing {
    pub buffer: String,
    /// Text an input method is still putting together: shown after the rest, not part of it yet.
    pub(super) unfinished: String,
    pub(super) options: Option<OptionsMenu>,
    /// Where the options' rows were drawn last, for clicks on them.
    pub(super) option_rows: Vec<(Rect, String)>,
    /// Where the note beside the cursor stays while the options are listed.
    pub(super) options_at: Option<Pos2>,
    /// The text whose second value Tab locked; it is locked for as long as the text stays the same.
    second_locked: Option<String>,
    /// The text at which Tab went back to the first box; typing goes there for as long as the text stays the same.
    in_first: Option<String>,
    /// Counts the times text was asked for, as egui wants from whoever takes an input method's text.
    asked: u64,
    asking: bool,
}

impl Typing {
    /// Nothing is typed, and no list of options is open.
    pub fn at_rest(&self) -> bool {
        self.buffer.is_empty() && self.unfinished.is_empty() && self.options.is_none()
    }

    /// Tab locked the second value.
    pub(super) fn second_locked(&self) -> bool {
        self.second_locked.as_deref() == Some(self.buffer.as_str())
    }

    /// Tab went back to the first box.
    pub(super) fn in_first(&self) -> bool {
        self.in_first.as_deref() == Some(self.buffer.as_str())
    }

    /// Typing the same text again must not go into the first box by itself.
    fn forget_first(&mut self, boxes: bool) {
        if !boxes || !self.in_first() {
            self.in_first = None;
        }
    }

    /// Adds `text` at the end, or in the first box after Tab went back to it. `frame`: the boxes shown.
    fn add(&mut self, text: &str, frame: Option<Frame>) {
        if self.in_first()
            && let Some(f) = frame
            && let Some(edit) = value_entry::type_in_first(&self.buffer, text, &f)
        {
            let keep_lock = self.second_locked() && !edit.done;
            self.buffer = edit.text;
            self.in_first = (!edit.done).then(|| self.buffer.clone());
            self.second_locked = keep_lock.then(|| self.buffer.clone());
            return;
        }
        self.buffer.push_str(text);
    }

    fn backspace(&mut self) {
        if self.in_first()
            && let Some(text) = value_entry::backspace_in_first(&self.buffer)
        {
            let keep_lock = self.second_locked();
            self.buffer = text;
            self.in_first = Some(self.buffer.clone());
            self.second_locked = keep_lock.then(|| self.buffer.clone());
            return;
        }
        self.buffer.pop();
    }

    /// What was typed is used up or given up.
    pub(super) fn clear(&mut self) {
        self.buffer.clear();
        self.unfinished.clear();
        self.in_first = None;
        self.second_locked = None;
    }

    /// The option listed at `at`.
    pub(super) fn option_at(&self, at: Pos2) -> Option<String> {
        self.options.as_ref()?;
        self.option_rows.iter().find(|(r, _)| r.contains(at)).map(|(_, k)| k.clone())
    }
}

/// The value boxes for the present prompt; `None` when it asks for no point.
pub(super) fn frame(app: &CadApp) -> Option<Frame> {
    if app.session.pending_window.is_some() {
        return None;
    }
    let p = app.session.current_prompt().filter(|p| p.accept.point && !p.picks_objects())?;
    Some(Frame { base: p.base, cartesian: p.corner, from: app.session.typed_from() })
}

/// `at` with the typed values that hold the cursor; `None` when none does.
pub(super) fn held(app: &CadApp, at: Vec2) -> Option<Vec2> {
    let f = frame(app)?;
    let entry = value_entry::parse(&app.cmd.buffer, &f)?;
    let second = app.cmd.second_locked();
    value_entry::holds_cursor(&entry, second).then(|| value_entry::constrain(&entry, &f, at, second))
}

/// Whether Tab does something here; otherwise it goes on to the next control.
pub(super) fn tab_has_work(app: &CadApp) -> bool {
    app.session.prompting() || app.canvas.snap.is_some()
}

/// Tab: the next grip value, the next snap under the cursor, the comma or `<` after a value, or the other box.
fn tab(app: &mut CadApp) {
    if grip_values::tab(app) {
        return;
    }
    if app.cmd.buffer.is_empty() && app.canvas.snap.is_some() {
        app.canvas.snap_tab = true;
        return;
    }
    let Some(f) = frame(app) else { return };
    let cmd = &mut app.cmd;
    if let Some(separator) = value_entry::tab_separator(&cmd.buffer, &f) {
        cmd.buffer.push(separator);
    } else if value_entry::is_split(&cmd.buffer, &f) {
        if cmd.in_first() {
            cmd.in_first = None;
        } else {
            if value_entry::can_lock_second(&cmd.buffer, &f) {
                cmd.second_locked = Some(cmd.buffer.clone());
            }
            cmd.in_first = Some(cmd.buffer.clone());
        }
    }
}

/// Lists the prompt's options, or goes up or down in them.
fn step_options(app: &mut CadApp, step: isize) {
    if let Some(m) = app.cmd.options.as_mut() {
        m.step(step);
    } else if step > 0 && app.session.settings.dynprompt && app.canvas.hot_grips.is_empty() {
        let options = app.session.current_prompt().map(|p| p.keywords).unwrap_or_default();
        app.cmd.options = OptionsMenu::open(&options);
    }
}

/// Answers the prompt with one of its options.
pub(super) fn pick_option(app: &mut CadApp, option: String) {
    app.cmd.options = None;
    app.cmd.clear();
    app.give(Input::Keyword(option));
}

/// Lets an input method (for Chinese or Japanese, say) write here. Nothing has the keyboard while a prompt asks for
/// text, so egui turns it on only when told to.
fn ask_for_text(app: &mut CadApp, ctx: &egui::Context) {
    if !app.cmd.asking {
        app.cmd.asking = true;
        app.cmd.asked = app.cmd.asked.wrapping_add(1);
    }
    let area = app.canvas.rect.unwrap_or_else(|| ctx.content_rect());
    let at = ctx.pointer_hover_pos().filter(|p| area.contains(*p)).unwrap_or_else(|| pos2(area.left() + 30.0, area.bottom() - 34.0));
    let caret = Rect::from_min_size(at, vec2(1.0, 18.0));
    let (id, asked) = (egui::Id::unique("ecad-page-text"), app.cmd.asked);
    ctx.output_mut(|o| o.ime = Some(egui::output::IMEOutput::new(id, asked, egui::IMEPurpose::Normal, area, caret)));
}

/// Takes this frame's keys, unless another control has the keyboard. Called while a command asks for something.
pub(super) fn keyboard(app: &mut CadApp, ctx: &egui::Context) {
    if framework::widget_has_keyboard(ctx) || app.canvas.words.is_some() {
        app.cmd.unfinished.clear();
        app.cmd.asking = false;
        return;
    }
    let mut events = ctx.input(|i| i.events.clone());
    // With nothing focused Escape is the window's "cancel", which the shared interface library keeps out of the events.
    if framework::window_cancel_pending(ctx) {
        events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    }
    if app.hidden {
        events.retain(|e| matches!(e, Event::Key { key: Key::Escape, .. }));
    }
    if app.session.space_is_text() {
        ask_for_text(app, ctx);
    } else {
        app.cmd.unfinished.clear();
        app.cmd.asking = false;
    }
    let options = app.session.current_prompt().map(|p| p.keywords).unwrap_or_default();
    let listed = app.session.settings.dynprompt && app.canvas.hot_grips.is_empty();
    if app.cmd.options.as_ref().is_some_and(|m| !listed || !m.fits(&options)) {
        app.cmd.options = None;
    }
    for event in events {
        // What ends the command leaves the rest of the keys to the window.
        if !app.session.prompting() {
            break;
        }
        app.cmd.forget_first(frame(app).is_some());
        if !options_take(app, &event) {
            take(app, event);
        }
    }
    app.cmd.forget_first(frame(app).is_some());
}

/// The listed options take the arrows, Enter, Space and Escape; anything else typed closes them.
fn options_take(app: &mut CadApp, event: &Event) -> bool {
    let Some(menu) = &app.cmd.options else { return false };
    let picks = match event {
        Event::Text(t) => t == " ",
        Event::Key { key: Key::Enter, pressed: true, .. } => true,
        _ => false,
    };
    if picks {
        if let Some(option) = menu.current().map(str::to_owned) {
            pick_option(app, option);
        }
        return true;
    }
    match event {
        Event::Key { key: Key::Escape, pressed: true, .. } => {
            app.cmd.options = None;
            true
        }
        Event::Key { key: key @ (Key::ArrowUp | Key::ArrowDown), pressed: true, .. } => {
            step_options(app, if *key == Key::ArrowUp { -1 } else { 1 });
            true
        }
        // Space comes as a key too; its text picks.
        Event::Key { key: Key::Space, .. } => true,
        Event::Text(_) | Event::Key { pressed: true, .. } => {
            app.cmd.options = None;
            false
        }
        _ => false,
    }
}

fn take(app: &mut CadApp, event: Event) {
    match event {
        Event::Text(t) if t == " " && !app.session.space_is_text() => submit(app),
        Event::Text(t) => {
            app.cmd.unfinished.clear();
            let f = frame(app);
            app.cmd.add(&t, f);
        }
        Event::Ime(egui::ImeEvent::Preedit { text, .. }) => app.cmd.unfinished = text,
        Event::Ime(egui::ImeEvent::Commit(text)) => {
            app.cmd.unfinished.clear();
            // Enter comes as a key as well.
            if text != "\n" && text != "\r" {
                let f = frame(app);
                app.cmd.add(&text, f);
            }
        }
        Event::Key { key, pressed: true, modifiers, .. } => match key {
            Key::Enter => submit(app),
            Key::Escape => app.escape(),
            Key::Backspace => app.cmd.backspace(),
            Key::ArrowDown if !modifiers.any() => step_options(app, 1),
            Key::Tab => tab(app),
            _ => {}
        },
        _ => {}
    }
}

/// Enter: gives the command what was typed, or Enter itself when nothing was.
pub(super) fn submit(app: &mut CadApp) {
    app.cmd.unfinished.clear();
    if grip_values::submit(app) {
        return;
    }
    if let Some(f) = frame(app) {
        let cursor = app.canvas.cursor.unwrap_or(app.session.cursor);
        let entry = value_entry::parse(&app.cmd.buffer, &f);
        if let Some(text) = entry.and_then(|e| value_entry::complete(&e, &f, cursor, app.session.last_point)) {
            app.cmd.buffer = text;
        }
    }
    let text = std::mem::take(&mut app.cmd.buffer);
    app.cmd.clear();
    if text.is_empty() {
        app.give(Input::Enter);
    } else {
        app.cmdline(&text);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Page, line_end};
    use super::*;

    /// A page with LINE at its second point, 100 to the right of the first one at the origin.
    fn second_point() -> Page {
        let mut page = Page::new();
        page.app.cmdline("line 0,0");
        page.point_at(Vec2::new(100.0, 0.0));
        page
    }

    #[test]
    fn tab_goes_back_to_the_first_box_and_keeps_the_second_value() {
        let mut page = second_point();
        page.keys(&["4", "0", "Tab", "9", "0"]);
        assert_eq!(page.app.cmd.buffer, "40<90");
        page.keys(&["Tab"]);
        assert!(page.app.cmd.in_first() && page.app.cmd.second_locked());
        page.keys(&["Backspace", "Backspace"]);
        assert_eq!(page.app.cmd.buffer, "<90");
        // The locked angle holds the cursor with the first box empty.
        page.point_at(Vec2::new(30.0, 40.0));
        assert!(page.app.canvas.cursor.is_some_and(|c| c.dist(Vec2::new(0.0, 50.0)) < 1e-6), "{:?}", page.app.canvas.cursor);
        page.keys(&["6", "0", "Enter"]);
        assert!(line_end(&page.app).dist(Vec2::new(0.0, 60.0)) < 1e-9);
    }

    #[test]
    fn a_lock_is_forgotten_with_what_was_typed() {
        let mut page = second_point();
        page.keys(&["4", "0", "Tab", "9", "0", "Tab"]);
        page.click(Vec2::new(0.0, 70.0));
        assert!(line_end(&page.app).dist(Vec2::new(0.0, 40.0)) < 1e-9, "the click takes the locked values");
        assert_eq!(page.app.cmd.buffer, "");
        page.keys(&["4", "0", "<", "9", "0"]);
        assert!(!page.app.cmd.second_locked() && !page.app.cmd.in_first(), "typed again, Tab has locked nothing");
    }

    #[test]
    fn arrow_down_lists_the_options_and_enter_or_a_click_picks_one() {
        let mut page = Page::new();
        page.app.cmdline("circle");
        page.point_at(Vec2::ZERO);
        let options = page.app.session.current_prompt().map(|p| p.keywords).unwrap_or_default();
        assert!(options.len() >= 2, "{options:?}");
        page.keys(&["ArrowDown", "ArrowDown", "Escape"]);
        assert!(page.app.cmd.options.is_none() && page.app.session.prompting(), "Escape closes only the list");
        page.keys(&["ArrowDown", "ArrowDown", "Enter"]);
        let after = page.app.session.current_prompt().map(|p| p.message);
        assert!(after.is_some() && page.app.cmd.options.is_none());
        page.keys(&["Escape"]);
        page.app.cmdline("circle");
        page.point_at(Vec2::ZERO);
        page.keys(&["ArrowDown"]);
        let (row, option) = page.app.cmd.option_rows.get(1).cloned().expect("the list is drawn");
        assert_eq!(Some(&option), options.get(1));
        page.click_at(row.center());
        assert_eq!(page.app.session.current_prompt().map(|p| p.message), after);
        assert!(page.app.session.doc().unwrap().model.iter().next().is_none(), "the click placed no point");
    }

    #[test]
    fn an_input_method_writes_only_what_it_finished() {
        let mut page = Page::new();
        page.app.cmdline("text justify");
        assert!(page.app.session.space_is_text(), "{:?}", page.app.session.current_prompt());
        page.events(vec![Event::Ime(egui::ImeEvent::Preedit { text: "zhong".into(), active_range_chars: None })]);
        assert_eq!((page.app.cmd.unfinished.as_str(), page.app.cmd.buffer.as_str()), ("zhong", ""));
        page.events(vec![Event::Ime(egui::ImeEvent::Commit("中 文".into()))]);
        assert_eq!((page.app.cmd.unfinished.as_str(), page.app.cmd.buffer.as_str()), ("", "中 文"));
    }
}
