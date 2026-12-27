// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The drawing area of one frame: moving and zooming the page, clicks, the cursor, and then the picture (`paint`).

use egui::{Pos2, Rect, Sense};

use super::press::{Opened, Press, Step, steps};
use super::theme::Colours;
use super::{CadApp, animation, cursor, framework, grips, paint, typing, value_entry, words_box};
use crate::own::geom::Vec2;
use crate::own::pick::pick;
use crate::own::session::{Input, Prompt, View};

pub use super::state::CanvasState;
pub use super::xf::Xf;

/// What the pointer does in this frame.
struct Pointer {
    at: Option<Pos2>,
    /// It is on the page, with nothing over it.
    inside: bool,
    mods: egui::Modifiers,
    clicked: bool,
    right_clicked: bool,
    double_clicked: bool,
    middle_down: bool,
}

/// Draws the page in the space left in `ui` and takes the keys and clicks meant for it.
pub(super) fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.interact(rect, framework::drawing_id(), Sense::click_and_drag());
    // Real presses only: with the page focused, egui makes clicks of Enter and Space.
    if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
        response.request_focus();
    }
    app.canvas.rect = Some(rect);
    app.session.viewport_px = (f64::from(rect.width()).max(1.0), f64::from(rect.height()).max(1.0));
    if std::mem::take(&mut app.canvas.zoom_pending) {
        let shown = app.session.zoom_extents();
        app.told(shown);
    }
    let Some(xf) = place(app, rect) else { return };
    let pointer = ui.input(|i| Pointer {
        at: i.pointer.hover_pos(),
        inside: false,
        mods: i.modifiers,
        clicked: i.pointer.primary_clicked(),
        right_clicked: i.pointer.secondary_clicked(),
        double_clicked: i.pointer.button_double_clicked(egui::PointerButton::Primary),
        middle_down: i.pointer.middle_down(),
    });
    let inside = response.hovered() && pointer.at.is_some_and(|p| rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id()));
    let pointer = Pointer { inside, ..pointer };
    navigate(app, ui, &xf, &pointer);
    let Some(xf) = place(app, rect) else { return };

    let idle = !app.session.prompting();
    let left = std::mem::take(&mut app.leave_double_click);
    if pointer.inside && pointer.double_clicked && idle && !left && edit_text(app, &xf, pointer.at) {
        return;
    }
    let used = presses(app, ui, &xf, &pointer);
    let raw = pointer.at.filter(|_| pointer.inside).map(|p| xf.to_world(p));
    cursor::track(app, &xf, ui.ctx(), raw);
    clicks(app, &xf, &pointer, used);
    if pointer.inside && pointer.right_clicked {
        if words_box::finish(app) {
            // A click away from the words, whichever button.
        } else if app.session.prompting() {
            typing::submit(app);
        } else {
            app.secondary_click = pointer.at;
        }
    }
    hover(app, &pointer, raw);
    paint::page(app, ui, &xf, &paint::At { pointer: pointer.at, inside: pointer.inside, raw });
}

/// How the page lies in `rect` at its present view.
fn place(app: &mut CadApp, rect: Rect) -> Option<Xf> {
    let view = app.session.state().ok()?.view();
    let xf = Xf { rect, center: view.center, scale: f64::from(rect.height()) / view.height.max(1e-12) };
    app.canvas.xf = Some(xf);
    Some(xf)
}

/// The wheel zooms at the pointer, a trackpad moves the page and pinches, and the middle button drags the page; pressed
/// twice it shows all of it.
fn navigate(app: &mut CadApp, ui: &egui::Ui, xf: &Xf, pointer: &Pointer) {
    if (pointer.mods.shift, pointer.mods.ctrl) != (app.session.shift_down, app.session.ctrl_down) {
        ui.ctx().request_repaint();
    }
    app.session.shift_down = pointer.mods.shift;
    app.session.ctrl_down = pointer.mods.ctrl;
    let opts = ui.ctx().options(|o| o.input_options);
    let animate = app.shows_animations();
    let (wheel, scroll, pinch, focused, middle_pressed, middle_twice) = ui.input(|i| {
        for event in &i.raw.events {
            if let egui::Event::MouseWheel { unit, .. } = event {
                app.canvas.scroll_pans = cfg!(target_os = "macos") && *unit == egui::MouseWheelUnit::Point;
            }
        }
        (
            animation::wheel_zoom(&i.raw.events, &opts, xf.rect.height()),
            i.smooth_scroll_delta,
            animation::zoom_delta(i, &opts, animate),
            i.focused,
            i.pointer.button_pressed(egui::PointerButton::Middle),
            i.pointer.button_double_clicked(egui::PointerButton::Middle),
        )
    });
    if let Some(at) = pointer.at.filter(|_| pointer.inside) {
        if app.canvas.scroll_pans {
            pan(app, xf, scroll);
        } else if wheel != 0.0 {
            let zoomed = app.session.zoom_about(wheel_factor(f64::from(wheel)), xf.to_world(at));
            app.told(zoomed);
        }
        if (pinch - 1.0).abs() > 1e-4 {
            let zoomed = app.session.zoom_about(f64::from(pinch), xf.to_world(at));
            app.told(zoomed);
        }
    }
    let drags = pointer.middle_down && focused && (app.canvas.pan_last.is_some() || (middle_pressed && pointer.inside));
    let last = std::mem::replace(&mut app.canvas.pan_last, pointer.at.filter(|_| drags));
    if let (Some(last), Some(at)) = (last, app.canvas.pan_last) {
        pan(app, xf, at - last);
    }
    if middle_twice && pointer.inside {
        let shown = app.session.zoom_extents();
        app.told(shown);
    }
}

/// How much nearer the page comes for `points` of the wheel.
fn wheel_factor(points: f64) -> f64 {
    let factor = (points / 300.0).clamp(-40.0, 40.0).exp();
    if factor.is_finite() { factor } else { 1.0 }
}

fn pan(app: &mut CadApp, xf: &Xf, by: egui::Vec2) {
    if by == egui::Vec2::ZERO {
        return;
    }
    if let Ok(st) = app.session.state_mut() {
        let view = st.view();
        st.set_view_quiet(View { center: view.center - xf.screen_delta_to_world(by), height: view.height });
    }
}

/// How near an object must be for the pointer to be on it, on the page.
fn reach(app: &CadApp, xf: &Xf) -> f64 {
    app.session.settings.pickbox.max(1.0) * 1.5 / xf.scale
}

/// A double-click on a text edits it. `false`: there is none.
fn edit_text(app: &mut CadApp, xf: &Xf, at: Option<Pos2>) -> bool {
    let Some(p) = at.map(|at| xf.to_world(at)) else { return false };
    let reach = reach(app, xf);
    let Ok(st) = app.session.state() else { return false };
    let on_text = pick(&st.doc, p, reach).and_then(|h| st.doc.entity(h)).is_some_and(|e| e.kind.text().is_some());
    if !on_text {
        return false;
    }
    app.session.pending_window = None;
    app.canvas.press = None;
    app.start("textedit");
    app.give(Input::Point(p));
    true
}

/// A click counts when the button goes down, where it went down, however fast the mouse moves: it places the point, picks
/// the object or sets the corner of a selection window. Holding the button decides only whether it becomes a drag
/// (`press`), which closes the window the press opened. A grip is clicked when the button comes up near it. Returns
/// whether a press came up in this frame; its click must not count again.
fn presses(app: &mut CadApp, ui: &egui::Ui, xf: &Xf, pointer: &Pointer) -> bool {
    let (steps, now, down) = ui.input(|i| (steps(&i.events), i.time, i.pointer.primary_down()));
    let mut used = false;
    for step in steps {
        match step {
            Step::Down(at, mods) => {
                app.canvas.press = None;
                if !pointer.inside || !xf.rect.contains(at) || pointer.middle_down {
                    continue;
                }
                // The options list takes a press on it when the button comes up; elsewhere it closes.
                if app.cmd.options.is_some() {
                    if app.cmd.option_at(at).is_some() {
                        continue;
                    }
                    app.cmd.options = None;
                }
                app.canvas.press = Some(if app.session.prompting() || grips::at(app, xf, at).is_none() {
                    Press::new(at, press_at(app, xf, ui.ctx(), at, mods))
                } else {
                    Press::on_grip(at, mods)
                });
            }
            Step::Move(at) => {
                if let Some(p) = &mut app.canvas.press {
                    p.moved(at, now);
                }
            }
            Step::Up(at) => {
                let Some(mut press) = app.canvas.press.take() else { continue };
                used = true;
                if press.is_on_grip() {
                    let click = press.grip_click(at).filter(|_| !(pointer.double_clicked && !app.session.prompting()));
                    if let Some((at, mods)) = click
                        && let Some(grip) = grips::at(app, xf, at)
                    {
                        grips::click(app, grip, mods.shift);
                    }
                    continue;
                }
                let dragged = press.released_as_drag(at, now);
                if dragged && press.gave_corner && asks_other_corner(app) {
                    cursor::track(app, xf, ui.ctx(), Some(xf.to_world(at)));
                    act(app, xf.to_world(at), pointer.mods);
                    continue;
                }
                let closes = app.session.settings.pickdrag && dragged && press.opened_window;
                if closes && app.session.pending_window.is_some() {
                    let end = xf.to_world(at);
                    if app.session.prompting() {
                        app.give(Input::Point(end));
                    } else {
                        idle_click(app, end, pointer.mods.shift);
                    }
                }
            }
        }
    }
    if !down {
        // The button came up where that is not seen, outside the window say.
        app.canvas.press = None;
    }
    used
}

/// Whether the running command asks for the corner opposite the one it has.
fn asks_other_corner(app: &CadApp) -> bool {
    app.session.current_prompt().is_some_and(|p| p.corner)
}

/// Acts on a press at `at`. Returns what it began.
fn press_at(app: &mut CadApp, xf: &Xf, ctx: &egui::Context, at: Pos2, mods: egui::Modifiers) -> Opened {
    let (had_window, had_corner) = (app.session.pending_window.is_some(), asks_other_corner(app));
    let raw = xf.to_world(at);
    cursor::track(app, xf, ctx, Some(raw));
    act(app, raw, mods);
    if !had_window && app.session.pending_window.is_some() {
        Opened::Window
    } else if !had_corner && asks_other_corner(app) {
        Opened::Rectangle
    } else {
        Opened::Nothing
    }
}

/// A click with the cursor in place: it answers the prompt, or with no command running picks at `raw`.
fn act(app: &mut CadApp, raw: Vec2, mods: egui::Modifiers) {
    if words_box::finish(app) {
        return;
    }
    if !app.session.prompting() {
        return idle_click(app, raw, mods.shift);
    }
    let Some(p) = app.canvas.cursor else { return };
    // Ctrl at a dragged grip makes a copy.
    if mods.ctrl && app.session.current_prompt().is_some_and(|p| p.grip.is_some()) {
        app.give(Input::Keyword("Copy".into()));
    }
    // A value typed in the boxes is used up by the click.
    if typing::frame(app).is_some_and(|f| value_entry::parse(&app.cmd.buffer, &f).is_some()) {
        app.cmd.clear();
    }
    app.give(app.canvas.snap.and_then(|hit| hit.deferred).map_or(Input::Point(p), Input::Deferred));
}

fn idle_click(app: &mut CadApp, p: Vec2, shift: bool) {
    let clicked = app.session.idle_click(p, shift);
    app.told(clicked);
}

/// The clicks that are no presses: on the options list, and those a screen reader or the keyboard makes.
fn clicks(app: &mut CadApp, xf: &Xf, pointer: &Pointer, used: bool) {
    let mut clicked = pointer.clicked;
    if clicked && app.cmd.options.is_some() {
        match pointer.at.and_then(|at| app.cmd.option_at(at)) {
            Some(option) => {
                typing::pick_option(app, option);
                clicked = false;
            }
            None => app.cmd.options = None,
        }
    }
    // A double-click with no command running leaves no selection window; a command counts every click.
    if pointer.double_clicked && !app.session.prompting() {
        app.session.pending_window = None;
        app.canvas.press = None;
        return;
    }
    let Some(at) = pointer.at.filter(|_| clicked && !used && pointer.inside && !pointer.middle_down) else { return };
    match grips::at(app, xf, at).filter(|_| !app.session.prompting()) {
        Some(grip) => grips::click(app, grip, pointer.mods.shift),
        None => act(app, xf.to_world(at), pointer.mods),
    }
}

/// The object under the pointer, where a click would pick it.
fn hover(app: &mut CadApp, pointer: &Pointer, raw: Option<Vec2>) {
    let picks = app.session.current_prompt().as_ref().is_none_or(Prompt::picks_objects);
    let raw = raw.filter(|_| picks && app.session.pending_window.is_none());
    let (Some(p), Some(xf)) = (raw, app.canvas.xf) else {
        app.canvas.hover = None;
        app.canvas.hover_at = None;
        return;
    };
    if pointer.at != app.canvas.hover_at {
        let reach = reach(app, &xf);
        app.canvas.hover = if app.session.click_picks() {
            app.session.shape_at(p, reach).ok().flatten()
        } else {
            app.session.doc().ok().and_then(|d| pick(d, p, reach))
        };
        app.canvas.hover_at = pointer.at;
    }
}

/// A drawing that opens or becomes the active one asks for the keyboard, because typing is meant for it. So does the
/// page while nothing has the keyboard and Tab has something to do there. A menu or a dialog that is open keeps it, and
/// so do text fields and other windows. After [`show`], so a key that opened the drawing is not read again.
pub(super) fn focus_opened(app: &mut CadApp, ctx: &egui::Context) {
    let doc = app.session.state().ok().map(|st| st.uid);
    if app.canvas.shown != doc {
        app.canvas.shown = doc;
        app.canvas.wants_focus = true;
    }
    let focused = ctx.memory(egui::Memory::focused);
    let tab_work = focused.is_none() && typing::tab_has_work(app);
    if !(app.canvas.wants_focus || tab_work) || framework::overlay_open(ctx) {
        return;
    }
    app.canvas.wants_focus = false;
    let layer = |id| ctx.read_response(id).map(|widget| widget.layer_id);
    if !ctx.text_edit_focused() && focused.is_none_or(|id| layer(id) == layer(framework::drawing_id())) {
        ctx.memory_mut(|memory| memory.request_focus(framework::drawing_id()));
    }
}

/// The colour behind the page.
pub(super) fn background() -> egui::Color32 {
    Colours::get().sheet
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::super::testing::Page;
    use super::*;

    #[test]
    fn the_wheel_zooms_at_the_pointer_and_the_middle_button_drags_the_page() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 10,0 ");
        page.point_at(Vec2::new(30.0, 40.0));
        let (at, height) = (page.pointer, page.app.session.state().unwrap().view().height);
        let turn = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 2.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        page.events(vec![turn]);
        assert!(page.app.session.state().unwrap().view().height < height);
        assert!(page.xf().to_world(at).dist(Vec2::new(30.0, 40.0)) < 1e-6, "what was under the pointer stays there");
        page.button(egui::PointerButton::Middle, true);
        page.move_to(at + vec2(50.0, 20.0));
        page.button(egui::PointerButton::Middle, false);
        assert!(page.xf().to_world(at + vec2(50.0, 20.0)).dist(Vec2::new(30.0, 40.0)) < 1e-6);
    }

    #[test]
    fn a_click_picks_and_a_drag_over_empty_space_selects_with_a_window() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 100,0 ");
        page.app.cmdline("line 0,50 100,50 ");
        page.click(Vec2::new(30.0, 0.0));
        assert_eq!(page.app.session.selection().len(), 1);
        page.app.session.set_selection(Vec::new());
        page.point_at(Vec2::new(-20.0, -20.0));
        page.button(egui::PointerButton::Primary, true);
        page.wait(0.5);
        page.point_at(Vec2::new(120.0, 70.0));
        page.wait(0.5);
        page.point_at(Vec2::new(121.0, 71.0));
        page.button(egui::PointerButton::Primary, false);
        assert_eq!(page.app.session.selection().len(), 2);
        assert!(page.app.session.pending_window.is_none());
    }

    #[test]
    fn a_rectangle_is_drawn_by_a_drag_or_by_two_clicks() {
        let mut page = Page::new();
        page.app.session.start("rectang").unwrap();
        page.point_at(Vec2::new(10.0, 10.0));
        page.button(egui::PointerButton::Primary, true);
        page.wait(0.5);
        page.point_at(Vec2::new(90.0, 60.0));
        page.wait(0.5);
        page.button(egui::PointerButton::Primary, false);
        assert!(!page.app.session.prompting(), "the drag gave both corners");
        assert_eq!(page.app.session.doc().unwrap().model.len(), 1);
        page.app.session.start("rectang").unwrap();
        page.click(Vec2::new(20.0, 20.0));
        assert!(page.app.session.prompting(), "a click gave the first corner alone");
        page.click(Vec2::new(70.0, 50.0));
        assert_eq!(page.app.session.doc().unwrap().model.len(), 2);
    }

    #[test]
    fn a_right_click_is_enter_in_a_command_and_the_applications_when_none_runs() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 10,0");
        page.click_button(egui::PointerButton::Secondary, Vec2::new(40.0, 40.0));
        assert!(!page.app.session.prompting() && page.app.take_secondary_click().is_none());
        page.click_button(egui::PointerButton::Secondary, Vec2::new(40.0, 40.0));
        assert_eq!(page.app.take_secondary_click(), Some(page.pointer));
        assert!(!page.app.session.prompting());
    }

    #[test]
    fn a_grip_is_dragged_from_click_to_click() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 100,0 ");
        page.click(Vec2::new(30.0, 0.0));
        page.click(Vec2::new(100.0, 0.0));
        assert!(page.app.session.prompting(), "the end's grip is held");
        page.click(Vec2::new(100.0, 60.0));
        assert!(super::super::testing::line_end(&page.app).dist(Vec2::new(100.0, 60.0)) < 1e-6);
    }
}
