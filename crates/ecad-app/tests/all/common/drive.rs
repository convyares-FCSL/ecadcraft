//! What a person does in the window, and what a test then asks of it: run a command, type a line, press a control,
//! point at a place on the page, and read the project.
//!
//! The number of frames after a step is part of the helper: a control that opens something needs more of them than a
//! command does.

use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_model::Document;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use serde_json::{Value, json};

use super::{ById, H, Opts, get_by_key, harness, pointer_to};

// ------------------------------------------------------------------ commands

/// Run command `id` and draw two frames. A refusal fails the test, with the command and what it was given.
#[track_caller]
pub(crate) fn run(h: &mut H, id: &str, params: Value) -> Value {
    let done = run_undrawn(h, id, params);
    h.run_steps(2);
    done
}

/// [`run`], with a third frame: what the command changed is laid out in the panels too.
#[track_caller]
pub(crate) fn run_laid_out(h: &mut H, id: &str, params: Value) -> Value {
    let done = run_undrawn(h, id, params);
    h.run_steps(3);
    done
}

/// [`run`] with no frame after it.
#[track_caller]
pub(crate) fn run_undrawn(h: &mut H, id: &str, params: Value) -> Value {
    h.state_mut().cad.run(id, params.clone()).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

/// [`run`] for a command that may be refused: its words.
pub(crate) fn try_run(h: &mut H, id: &str, params: Value) -> Result<Value, String> {
    let done = h.state_mut().cad.run(id, params).map_err(|e| e.to_string());
    h.run_steps(2);
    done
}

/// Run the canvas's own command `id`, which the app passes on, and draw two frames.
#[track_caller]
pub(crate) fn execute(h: &mut H, id: &str, params: Value) -> Value {
    let done = h.state_mut().cad.session.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"));
    h.run_steps(2);
    done
}

/// Group the parts list by `field`; `none` takes the groups away.
#[track_caller]
pub(crate) fn parts_list_by(h: &mut H, field: &str) {
    let by =
        if field == "none" { json!({"report": "Parts list", "no_group": true}) } else { json!({"report": "Parts list", "group": {"field": field}}) };
    run(h, "report", by);
}

/// Type `line` on the command line and draw two frames.
#[track_caller]
pub(crate) fn ok(h: &mut H, line: &str) {
    submit(h.state_mut(), line);
    h.run_steps(2);
}

/// Type `line` on the command line of an app with no window.
#[track_caller]
pub(crate) fn submit(t: &mut App, line: &str) {
    let e = t.submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
}

/// The running command's id, in lower case.
pub(crate) fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase())
}

/// What the running command asks for.
pub(crate) fn prompt(h: &H) -> String {
    h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default()
}

// ------------------------------------------------------------------ the project

/// The project as it is now.
pub(crate) fn doc(h: &mut H) -> Document {
    doc_of(h.state_mut())
}

/// [`doc`] of an app with no window.
pub(crate) fn doc_of(t: &mut App) -> Document {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

/// The number of the last step in the history.
pub(crate) fn head(h: &mut H) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
}

/// The label of the last step in the history.
pub(crate) fn last_label(h: &mut H) -> String {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default()).unwrap()
}

/// The id a command's reply holds under `key`.
#[track_caller]
pub(crate) fn hex_id<T: From<u128>>(reply: &Value, key: &str) -> T {
    let s = reply[key].as_str().unwrap_or_else(|| panic!("{key} in {reply}"));
    let hex = s.rsplit('-').next().unwrap_or(s);
    T::from(u128::from_str_radix(hex, 16).unwrap())
}

// ------------------------------------------------------------------ controls and keys

/// Click the control named by `key` ([`get_by_key`]) and draw three frames.
#[track_caller]
pub(crate) fn click_key(h: &mut H, key: &str) {
    get_by_key(h, key).click();
    h.run_steps(3);
}

/// Click the control with stable id `id` and draw four frames: enough for a menu, a card or a question to open.
#[track_caller]
pub(crate) fn press_id(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// [`press_id`] with eight frames, for a control that fills a list or a whole screen.
#[track_caller]
pub(crate) fn press_id_filled(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(8);
}

/// Press key `k` with nothing held.
pub(crate) fn key(h: &mut H, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

/// Press key `k` with `held`.
pub(crate) fn keys(h: &mut H, held: Modifiers, k: Key) {
    h.key_press_modifiers(held, k);
    h.run_steps(3);
}

/// Type `text`, if there is any, then Enter.
pub(crate) fn type_enter(h: &mut H, text: &str) {
    if !text.is_empty() {
        h.event(Event::Text(text.into()));
        h.run_steps(1);
    }
    key(h, Key::Enter);
}

/// The stable id of the control that has the keyboard.
pub(crate) fn focused(h: &H) -> Option<String> {
    use egui_kittest::kittest::{By, NodeT, Queryable};
    h.query_all(By::new().predicate(|n| n.is_focused())).find_map(|n| n.accesskit_node().author_id().map(str::to_string))
}

/// Take the keyboard from whatever has it.
pub(crate) fn nothing_focused(h: &mut H) {
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

// ------------------------------------------------------------------ the page

/// Where the page's point (`x`, `y`) is in the window.
pub(crate) fn screen(h: &H, x: f64, y: f64) -> Pos2 {
    h.state().cad.canvas.xf.expect("the canvas is laid out").to_screen(Vec2::new(x, y))
}

/// `button` goes down or up at `at`.
pub(crate) fn pointer_button(h: &mut H, at: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// Click the page's point (`x`, `y`) and wait until a card that a click opens has settled.
pub(crate) fn click_page(h: &mut H, x: f64, y: f64) {
    let at = screen(h, x, y);
    pointer_to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(30);
}

/// Show the page from (`x0`, `y0`) to (`x1`, `y1`) in a window of 1280 × 800, clear of the panels at its side.
pub(crate) fn view(h: &mut H, x0: f64, y0: f64, x1: f64, y1: f64) {
    let height = (y1 - y0).max((x1 - x0) * 800.0 / 520.0);
    let per_px = height / 800.0;
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let centre = Vec2::new((x0 + x1) / 2.0 - 70.0 * per_px, (y0 + y1) / 2.0);
        let _ = st.set_view(ecad_canvas::View { center: centre, height });
    }
    h.run_steps(3);
}

// ------------------------------------------------------------------ opening

/// The project file at `path`, open in a window with its panels shown.
pub(crate) fn opened(path: &str) -> H {
    let mut h = harness(Opts::new().panels());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    h
}

/// One frame of an app with no window.
pub(crate) fn frame(t: &mut App, ctx: &eframe::egui::Context) {
    let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
        t.logic(ui.ctx());
        t.ui(ui);
    });
    out.textures_delta.clear();
}

/// Settings opened at the line that sets the default `key`, unfolded and in view.
pub(crate) fn open_setting(h: &mut H, key: &str) {
    h.state_mut().open_setting(key);
    h.run_steps(4);
}

/// Settings opened at the line that shows `own`, on its tab, unfolded and in view.
pub(crate) fn open_own(h: &mut H, own: ecad_app::settings::lines::Own) {
    h.state_mut().open_line(ecad_app::settings::lines::LINES.iter().find(|l| l.own == Some(own)).unwrap(), None);
    h.run_steps(5);
}

/// Type `text` over the value of the default `key` and leave the field, which writes it.
pub(crate) fn set_by_hand(h: &mut H, key: &str, text: &str) {
    open_setting(h, key);
    let id = format!("{}.{key}", ecad_app::settings::page::VALUE);
    h.get_by_id(&id).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get_by_id(&id).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
}
