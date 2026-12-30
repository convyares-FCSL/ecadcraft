//! ECAD's selection rule on the page, applied after the page view has read the frame's clicks:
//!
//! - A plain click replaces the selection and Shift+click adds or takes out, whatever the `pickadd` setting says.
//! - A click inside a symbol's body picks the symbol, not only a click on its lines.
//! - A click on empty paper clears the selection (Shift+click there keeps it). Only a press and
//!   drag draws a selection window; a click never leaves one following the pointer.
//! - A plain click on a selected symbol's grip picks the symbol; it does not start stretching it.
//!   A drag from it moves the symbol.
//! - A click inside a symbol's body picks the symbol and not an image that lies under it, nor the text of another symbol that
//!   prints over it. A click on that text beside the body takes the text.
//! - On a panel layout page a device, a rail, a trunking run or a cut-out is one thing: a click anywhere inside its outline
//!   takes all of it, the one on top where several are. So does a click on its tag or name, where that lies on it; with the
//!   thing selected, a click there takes the text, to be dragged or deleted.
//! - A selected image dragged by its middle moves, and by a corner is made larger or smaller, seen as it is dragged.
//! - A selected tag or label dragged by its grip moves there (and lands on its symbol's nearest anchor when dropped
//!   near one); the symbol is selected after it, so its device stays
//!   in reach. The page view itself moves a grip by click and click only.
//! - A wire's number dragged slides along its wire, seen as it is dragged.
//! - A symbol of a schematic page pressed and dragged goes with the pointer as Grab takes it, its wires following, and with it all
//!   that is selected when it is part of that. Let go off the page, it stays where it was.
//! - A device, a rail, a trunking run, a cut-out or a fitted plate of a panel layout page pressed and dragged goes with the pointer
//!   as Move takes it, and with it what else is selected when it is one of those. Let go off the page, it stays where it was.
//!
//! The page view opens a window on a press over nothing and closes it on a slow drag's release. Here an
//! idle window still open after the button came up is closed where the pointer is when it was
//! dragged, and otherwise taken back and read as the click above. A window a command asks for
//! ("Select objects") is the page view's own and left as it is.

use ecad_canvas::doc::Handle;
use ecad_canvas::geom::Vec2;
use eframe::egui;

use crate::commands::actions::{self, Action};
use crate::shell::app::App;

/// How far (screen points) the pointer must move between press and release for a click to be a
/// drag that draws a window.
const DRAG_POINTS: f32 = 6.0;

/// A press on a wire's number, held.
#[derive(Debug, Clone)]
pub(crate) struct NumberDrag {
    number: Handle,
    from: egui::Pos2,
    /// The number follows the pointer.
    moving: bool,
}

/// A press on what goes with the pointer, held: a symbol, or what stands on a panel layout.
#[derive(Debug, Clone)]
pub(crate) struct Carry {
    /// The tool that takes them along.
    tool: &'static Action,
    /// The drawing they are on.
    uid: u64,
    /// The parts of what was pressed, then of what else was selected with it.
    things: Vec<Handle>,
    from: egui::Pos2,
    /// Where the tool started from, once the things follow the pointer.
    base: Option<Vec2>,
}

/// A press on the page.
#[derive(Debug, Clone)]
pub(crate) struct PagePress {
    at: Vec2,
    shift: bool,
    /// What was selected before it.
    selected: Vec<Handle>,
}

impl App {
    /// Apply ECAD's selection rule to this frame's clicks on the page (after the page view's logic).
    pub(crate) fn ecad_clicks(&mut self, ctx: &egui::Context) {
        // A click there works the circuit ([`crate::simulation::mouse`]).
        if self.simulation_shown() {
            return;
        }
        self.cad.session.settings.pickadd = false;
        // Shift as the button came up (the release carries the keys held), else as held now.
        let (down, pointer, shift) = ctx.input(|i| {
            let released = i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, modifiers, .. } => Some(modifiers.shift),
                _ => None,
            });
            (i.pointer.primary_down(), i.pointer.latest_pos(), released.unwrap_or(i.modifiers.shift))
        });
        let press = ctx.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
        if let Some(p) = self.shell.page_press.take() {
            self.symbol_first(&p);
            self.panel_thing_first(p);
        }
        if let Some(at) = press.and_then(|at| self.pressed_on_page(ctx, at)) {
            self.shell.page_press = Some(PagePress { at, shift, selected: self.cad.session.selection() });
        }
        self.grip_drag(ctx, shift);
        self.number_drag(ctx);
        self.carry(ctx, shift);
        if down {
            return;
        }
        self.grip_click_picks(shift);
        let Some(w) = self.cad.session.pending_window.filter(|w| !w.during_command) else { return };
        if self.cad.session.running.is_some() {
            return;
        }
        let Some(xf) = self.cad.canvas.xf else { return };
        let corner = xf.to_screen(w.corner);
        if let Some(at) = pointer.filter(|at| at.distance(corner) >= DRAG_POINTS) {
            // A drag the press handling read as a click: close the window where it ended.
            if let Err(e) = self.cad.session.idle_click(xf.to_world(at), shift) {
                self.cad.session.echo(e.to_string());
            }
            return;
        }
        self.cad.session.pending_window = None;
        match self.symbol_under(w.corner) {
            Some(h) => self.pick(h, shift),
            None if self.take_panel_thing(w.corner, shift) => {}
            None if !shift => self.cad.session.set_selection(Vec::new()),
            None => {}
        }
    }

    /// The page point under a press at `at`, when it is on the page and nothing is running there.
    fn pressed_on_page(&self, ctx: &egui::Context, at: egui::Pos2) -> Option<Vec2> {
        let xf = self.cad.canvas.xf.filter(|xf| xf.rect.contains(at))?;
        let covered = ctx.layer_id_at(at).is_some_and(|l| l.order != egui::Order::Background);
        let busy = covered || self.shell.grip_drag.is_some() || self.cad.session.running.is_some() || self.cad.session.pending_window.is_some();
        (!busy).then(|| xf.to_world(at))
    }

    /// What the page view took on a panel layout page is replaced by the device or item on top there. Its label is taken once
    /// that is selected.
    fn panel_thing_first(&mut self, press: PagePress) {
        let PagePress { at, shift, selected: before } = press;
        let Some(taken) = self.cad.session.selection().into_iter().find(|h| !before.contains(h)) else { return };
        let Some(thing) = self.panel_thing_at(at, Some(taken)) else { return };
        if thing.iter().any(|h| before.contains(h)) {
            return;
        }
        let mut selection = if shift { before } else { Vec::new() };
        selection.extend(thing);
        self.cad.session.set_selection(selection);
    }

    /// Takes the device or item of a panel layout page round `at`, or with `shift` puts it in or out. `false`: there is none.
    fn take_panel_thing(&mut self, at: Vec2, shift: bool) -> bool {
        let Some(thing) = self.panel_thing_at(at, None) else { return false };
        let mut selection = if shift { self.cad.session.selection() } else { Vec::new() };
        let had = selection.len();
        selection.retain(|h| !thing.contains(h));
        if selection.len() == had {
            selection.extend(thing);
        }
        self.cad.session.set_selection(selection);
        true
    }

    fn panel_thing_at(&mut self, at: Vec2, taken: Option<Handle>) -> Option<Vec<Handle>> {
        let (uid, drawing) = self.cad.session.state().ok().map(|st| (st.uid, st.doc.clone()))?;
        let project = self.project.clone()?;
        project.read(&mut self.cad.session, |p, _| ecad_engine::pointer::pick::panel_thing_at(p, uid, &drawing, at, taken)).ok().flatten()
    }

    /// Where the page view took an image or another symbol's text, the symbol whose body is there is taken instead.
    fn symbol_first(&mut self, press: &PagePress) {
        let Some(taken) = self.cad.session.selection().into_iter().find(|h| !press.selected.contains(h)) else { return };
        let Some(symbol) = self.symbol_under(press.at) else { return };
        if !self.is_image(taken) && !self.text_of_another(taken, symbol) {
            return;
        }
        // With Shift the press put it with the others: put that back.
        self.cad.session.set_selection(press.selected.clone());
        self.pick(symbol, press.shift);
    }

    /// Whether `text` belongs to a symbol other than `symbol` that is not drawn inside it: the texts of what stands in a box
    /// are not the box's.
    fn text_of_another(&mut self, text: Handle, symbol: Handle) -> bool {
        let (Some(rep), Some(project)) = (self.symbol_of_tag(text), self.project.clone()) else { return false };
        let of = project.read(&mut self.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, rep).map(|(_, _, own)| own));
        let (Some(own), Ok(d)) = (of.ok().flatten(), self.cad.session.doc()) else { return false };
        let bounds = |h: Handle| d.entity(h).map(|e| ecad_canvas::doc::entity_bounds(d, e, 0));
        let Some(body) = bounds(symbol) else { return false };
        !own.contains(&symbol) && !own.iter().filter_map(|h| bounds(*h)).any(|b| body.contains(b.min) && body.contains(b.max))
    }

    fn is_image(&self, h: Handle) -> bool {
        self.cad.session.doc().ok().and_then(|d| d.entity(h)).is_some_and(|e| matches!(e.kind, ecad_canvas::doc::EntityKind::Picture(_)))
    }

    /// A tag or label dragged by its grip: held when the button goes down on the grip of a selected text on the tags
    /// layer or a panel label (no command running), moved to where the button comes up once that is a drag away. An
    /// image's grips the same, the image seen as it will be while the button is down.
    fn grip_drag(&mut self, ctx: &egui::Context, shift: bool) {
        let (pressed, released, at) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos()));
        let Some(xf) = self.cad.canvas.xf else { return };
        if pressed && self.cad.session.running.is_none() {
            self.shell.grip_drag =
                at.and_then(|at| self.image_grip_at(&xf, at).or_else(|| self.text_grip_at(&xf, at))).map(|(h, i)| (h, i, at.unwrap_or_default()));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.shell.grip_drag = None;
        }
        if !released {
            if let Some((h, i, from)) = self.shell.grip_drag
                && self.cad.session.running.is_none()
                && at.is_some_and(|to| to.distance(from) >= DRAG_POINTS)
                && self.is_image(h)
                && let Err(e) = self.cad.session.start_grip_edit(&[(h, i)])
            {
                self.shell.grip_drag = None;
                self.cad.session.echo(e.to_string());
            }
            return;
        }
        let Some((h, i, from)) = self.shell.grip_drag.take() else { return };
        let Some(to) = at.filter(|to| to.distance(from) >= DRAG_POINTS) else { return };
        // A click on the grip the page view read as its own (it waits for the second click): that edit gives way.
        if self.cad.session.running.as_ref().is_some_and(|r| r.id == "grip") {
            self.cad.session.cancel();
        }
        self.cad.canvas.hot_grips.clear();
        let rep = self.symbol_of_tag(h);
        let mode = ecad_canvas::grips::GripMode::Stretch;
        // An image goes where it was seen, on the grid when that is on.
        let to = self.cad.canvas.cursor.filter(|_| self.is_image(h)).unwrap_or_else(|| xf.to_world(to));
        self.cad.session.shift_down = shift;
        if let Err(e) = self.cad.session.grip_edit(h, i, to, mode) {
            self.cad.session.echo(e.to_string());
        }
        self.after_logic();
        // The tag's symbol is selected after the move, so its device (and the tag's Show) stay in reach.
        if let Some(rep) = rep {
            self.select_symbol(rep);
        }
    }

    /// A wire's number dragged: once the pointer is a drag away from the press on it, the number follows along its wire
    /// as Move does, and stays where the button comes up. Esc leaves it.
    fn number_drag(&mut self, ctx: &egui::Context) {
        let (pressed, released, at) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos()));
        let Some(xf) = self.cad.canvas.xf else { return };
        if pressed {
            // A grip under the pointer is what is dragged, also where a wire's number stands beside it.
            let idle = self.cad.session.running.is_none() && self.shell.grip_drag.is_none();
            self.shell.number_drag = at.filter(|at| idle && self.on_page(ctx, *at)).and_then(|at| {
                let h = self.cad.session.pick_candidates(xf.to_world(at)).first().copied().filter(|h| self.is_wire_number(&[*h]))?;
                Some(NumberDrag { number: h, from: at, moving: false })
            });
        }
        let Some(drag) = self.shell.number_drag.clone() else { return };
        if drag.moving && self.cad.session.running.is_none() {
            self.shell.number_drag = None;
            return;
        }
        if !drag.moving && !released && at.is_some_and(|to| to.distance(drag.from) >= DRAG_POINTS) {
            // What the press started gives way.
            if self.cad.session.running.is_some() {
                self.cad.session.cancel();
            }
            self.cad.canvas.hot_grips.clear();
            self.cad.session.pending_window = None;
            self.cad.session.set_selection(vec![drag.number]);
            let started = self.start_command("textplace").is_ok();
            self.shell.number_drag = started.then_some(NumberDrag { moving: true, ..drag });
            return;
        }
        if released {
            self.shell.number_drag = None;
            if drag.moving {
                let to = self.cad.canvas.cursor.or_else(|| at.map(|at| xf.to_world(at)));
                if let Some(Err(e)) = to.map(|to| self.cad.session.input(ecad_canvas::Input::Point(to))) {
                    self.cad.session.cancel();
                    self.cad.session.echo(e.to_string());
                }
                self.after_logic();
            }
        }
    }

    /// A symbol, or what stands on a panel layout, dragged: once the pointer is a drag away from the press on it, it follows as
    /// Grab or Move takes it, and stays where the button comes up. Esc, the right button, or letting go off the page leaves it
    /// where it was.
    fn carry(&mut self, ctx: &egui::Context, shift: bool) {
        let (pressed, released, at, now) =
            ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos(), i.time));
        let Some(xf) = self.cad.canvas.xf else { return };
        if pressed {
            // The press carries the keys held: with Shift or Ctrl it adds to the selection.
            let keys = ctx.input(|i| {
                let press = i.events.iter().find_map(|e| match e {
                    egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, modifiers, .. } => Some(*modifiers),
                    _ => None,
                });
                press.unwrap_or(i.modifiers) | i.modifiers
            });
            let held = self.shell.grip_drag.is_some() || self.shell.number_drag.is_some();
            let idle = self.cad.session.running.is_none() && !held && !keys.shift && !keys.command;
            self.shell.carry = at.filter(|at| idle && self.on_page(ctx, *at)).and_then(|from| {
                let at = xf.to_world(from);
                let on_panel = self.panel_things_dragged(at).map(|things| ("panel.move", things));
                let (tool, things) = on_panel.or_else(|| self.symbols_dragged(at).map(|things| ("edit.grab", things)))?;
                let uid = self.cad.session.state().ok()?.uid;
                Some(Carry { tool: actions::find(tool)?, uid, things, from, base: None })
            });
        }
        let Some(carry) = self.shell.carry.clone() else { return };
        let given_up = ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
        let Some(base) = carry.base else {
            if released || given_up || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.shell.carry = None;
            } else if at.is_some_and(|to| to.distance(carry.from) >= DRAG_POINTS) {
                let base = self.start_carry(&carry, xf.to_world(carry.from), now);
                self.shell.carry = base.map(|base| Carry { base: Some(base), ..carry });
            }
            return;
        };
        let runs = self.cad.session.running.as_ref().is_some_and(|r| r.id == carry.tool.command);
        if runs && !released && !given_up {
            return;
        }
        self.shell.carry = None;
        if runs {
            let still = ctx.input(|i| i.pointer.delta() == egui::Vec2::ZERO);
            let to = at.filter(|at| !given_up && self.on_page(ctx, *at)).map(|at| {
                let shown = self.cad.canvas.cursor.filter(|_| still);
                shown.unwrap_or_else(|| self.cad.session.move_cursor(xf.to_world(at), now, shift).point)
            });
            match to.filter(|to| !to.near(base, 1e-9)) {
                Some(to) => self.put_down(carry.tool, to),
                None => self.cad.session.cancel(),
            }
            self.after_logic();
        }
        // What was carried stays selected, also when the tool let go of it.
        if self.cad.session.running.is_none() && self.cad.session.state().is_ok_and(|st| st.uid == carry.uid) {
            let there = |h: &Handle| self.cad.session.doc().is_ok_and(|d| d.entity(*h).is_some());
            let things: Vec<Handle> = carry.things.iter().copied().filter(there).collect();
            let on = self
                .cad
                .session
                .doc()
                .map(|d| things.iter().filter_map(|h| d.entity(*h)).map(|e| ecad_canvas::doc::entity_bounds(d, e, 0)).collect());
            self.hover.put_down = on.ok().map(|on| crate::shell::app::PutDown { on, still: now });
            self.cad.session.set_selection(things);
        }
    }

    /// Ends the running `tool` at `to`. Where it refuses, what it carried is back in its place and the reason is shown.
    fn put_down(&mut self, tool: &'static Action, to: Vec2) {
        let (change, said) = (self.change_count(), self.cad.session.log.len());
        if let Err(e) = self.cad.session.input(ecad_canvas::Input::Point(to)) {
            self.cad.session.echo(e.to_string());
        }
        // The tool would ask for another point, and the button is up.
        let asks = self.cad.session.running.is_some();
        let new = self.cad.session.log.get(said..).and_then(<[String]>::last);
        let why = new.or_else(|| self.cad.session.log.last().filter(|_| asks)).cloned();
        if asks {
            self.cad.session.cancel();
        }
        if asks || (why.is_some() && self.change_count() == change) {
            self.shell.tools.intent.refusal = Some(crate::shell::wheel::Refusal {
                what: crate::text::label(tool.label).to_string(),
                why: why.unwrap_or_default(),
                page: self.panel.active,
                at: Some([to.x, to.y]),
                refused: true,
            });
        }
    }

    /// Starts the tool of `carry` with its things, from `at` on the page. The point it starts from.
    fn start_carry(&mut self, carry: &Carry, at: Vec2, now: f64) -> Option<Vec2> {
        // What the press started gives way.
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        self.cad.canvas.hot_grips.clear();
        self.cad.session.pending_window = None;
        self.cad.session.set_selection(carry.things.clone());
        if !self.writable() {
            self.start_tool(carry.tool);
            return None;
        }
        self.shell.tools.intent.refusal = None;
        self.start_command(carry.tool.command).ok()?;
        let held = ecad_canvas::Input::Keyword(ecad_canvas::session::HELD.into());
        // Move on a panel layout asks for the things; Grab has what is selected.
        let taken = self.cad.session.input(held).and_then(|()| self.cad.session.input(ecad_canvas::Input::Pick(carry.things.clone())));
        // With snap on the grid holds the symbols, not the place they are held at: they land as near the pointer as it lets them.
        let by_grid = carry.tool.command == "grab" && self.cad.session.settings.snapmode;
        let base = if by_grid { at } else { self.cad.session.move_cursor(at, now, false).point };
        let started = taken.and_then(|()| self.cad.session.input(ecad_canvas::Input::Point(base)));
        if let Err(e) = started {
            self.cad.session.cancel();
            self.cad.session.echo(e.to_string());
            return None;
        }
        Some(base)
    }

    /// What a drag from `at` moves on a schematic page: the symbol a click there means, and all that is selected when it is
    /// part of that. A press that means a wire or a text moves no symbol.
    fn symbols_dragged(&mut self, at: Vec2) -> Option<Vec<Handle>> {
        if !self.press_takes_symbols() {
            return None;
        }
        let symbol = self.symbol_under(at)?;
        if let Some(taken) = self.cad.session.pick_candidates(at).first().copied()
            && !self.is_symbol(taken)
            && !self.is_image(taken)
            && !self.text_of_another(taken, symbol)
        {
            return None;
        }
        let selected = self.cad.session.selection();
        Some(if selected.contains(&symbol) { selected } else { vec![symbol] })
    }

    /// Whether a press on a symbol of the page shown may carry it along. Where a click works the symbols instead, this says no.
    fn press_takes_symbols(&mut self) -> bool {
        self.project.is_some() && !self.on_panel_page()
    }

    fn is_symbol(&mut self, h: Handle) -> bool {
        let (Some(uid), Some(p)) = (self.cad.session.state().ok().map(|st| st.uid), self.project.clone()) else { return false };
        p.read(&mut self.cad.session, |p, _| ecad_engine::pointer::pick::first_symbol(p, uid, &[h]).is_some()).unwrap_or(false)
    }

    /// What a drag from `at` moves on a panel layout page: the device or item there, and what else is selected when it is. A
    /// selected label is not the device it stands on.
    fn panel_things_dragged(&mut self, at: Vec2) -> Option<Vec<Handle>> {
        let taken = self.cad.session.pick_candidates(at).first().copied();
        let selected = self.cad.session.selection();
        if taken.is_some_and(|h| selected.contains(&h)) && self.labels_are_selected() {
            return None;
        }
        let (uid, drawing) = self.cad.session.state().ok().map(|st| (st.uid, st.doc.clone()))?;
        let project = self.project.clone()?;
        let mut things = project
            .read(&mut self.cad.session, |p, _| ecad_engine::pointer::pick::panel_thing_dragged(p, uid, &drawing, at, taken))
            .ok()
            .flatten()?;
        if selected.iter().any(|h| things.contains(h)) {
            let others: Vec<Handle> = selected.into_iter().filter(|h| !things.contains(h)).collect();
            things.extend(others);
        }
        Some(things)
    }

    /// Whether screen point `at` is on the page, under no card or dialog.
    fn on_page(&self, ctx: &egui::Context, at: egui::Pos2) -> bool {
        let covered = ctx.layer_id_at(at).is_some_and(|l| l.order != egui::Order::Background);
        !covered && self.cad.canvas.xf.is_some_and(|xf| xf.rect.contains(at))
    }

    /// The grip of a selected image under screen point `at`.
    fn image_grip_at(&self, xf: &ecad_canvas::view::canvas::Xf, at: egui::Pos2) -> Option<(Handle, usize)> {
        self.cad.session.selection().into_iter().filter(|h| self.is_image(*h)).find_map(|h| {
            let grips = self.cad.session.grips_of(h).ok()?;
            grips.iter().position(|g| xf.to_screen(*g).distance(at) <= DRAG_POINTS).map(|i| (h, i))
        })
    }

    /// The grip under screen point `at` of a text on the tags layer or a panel label that is selected, or whose symbol is.
    fn text_grip_at(&mut self, xf: &ecad_canvas::view::canvas::Xf, at: egui::Pos2) -> Option<(Handle, usize)> {
        let selection = self.cad.session.selection();
        let on = |layer: &str| layer == ecad_electrical::devices::TAG_LAYER || layer == ecad_electrical::panel::LABEL_LAYER;
        let under: Vec<(Handle, usize)> = {
            let d = self.cad.session.doc().ok()?;
            d.model
                .iter()
                .filter(|e| e.kind.text().is_some() && on(&e.common.layer))
                .filter_map(|e| {
                    let grips = self.cad.session.grips_of(e.handle).ok()?;
                    grips.iter().position(|g| xf.to_screen(*g).distance(at) <= DRAG_POINTS).map(|i| (e.handle, i))
                })
                .collect()
        };
        under.into_iter().find(|(h, _)| {
            selection.contains(h)
                || self.symbol_of_tag(*h).is_some_and(|rep| {
                    let p = self.project.clone();
                    let symbol = p.and_then(|p| {
                        p.read(&mut self.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, rep).map(|(_, _, h)| h))
                            .ok()
                            .flatten()
                    });
                    symbol.is_some_and(|hs| hs.iter().any(|x| selection.contains(x)))
                })
        })
    }

    /// A grip edit a plain click just started on symbols only is taken back: the click picks the
    /// symbol instead.
    fn grip_click_picks(&mut self, shift: bool) {
        if !self.cad.session.running.as_ref().is_some_and(|r| r.id == "grip") {
            return;
        }
        let hot: Vec<Handle> = self.cad.canvas.hot_grips.iter().map(|(h, _)| *h).collect();
        let Some(&first) = hot.first() else { return };
        let Some(uid) = self.cad.session.state().ok().map(|st| st.uid) else { return };
        let Some(p) = self.project.clone() else { return };
        let all_symbols = p
            .read(&mut self.cad.session, |p, _| hot.iter().all(|h| ecad_engine::pointer::pick::first_symbol(p, uid, &[*h]).is_some()))
            .unwrap_or(false);
        if !all_symbols {
            return;
        }
        self.cad.session.cancel();
        self.cad.canvas.hot_grips.clear();
        self.pick(first, shift);
    }

    /// The symbol whose drawn box holds `at` on the page shown, the smallest when several do.
    fn symbol_under(&mut self, at: Vec2) -> Option<Handle> {
        let st = self.cad.session.state().ok()?;
        let (uid, d) = (st.uid, &st.doc);
        let mut under: Vec<(f64, Handle)> = d
            .model
            .iter()
            .filter_map(|e| {
                let b = ecad_canvas::doc::entity_bounds(d, e, 0);
                b.contains(at).then(|| (b.width() * b.height(), e.handle))
            })
            .collect();
        under.retain(|(_, h)| !self.cad.session.left_out.contains(h));
        under.sort_by(|a, b| a.0.total_cmp(&b.0));
        let under: Vec<Handle> = under.into_iter().map(|(_, h)| h).collect();
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| ecad_engine::pointer::pick::first_symbol(p, uid, &under)).ok().flatten()
    }

    /// Pick `h` by the rule: alone, or with Shift added (taken out when it was selected).
    fn pick(&mut self, h: Handle, shift: bool) {
        let mut sel = if shift { self.cad.session.selection() } else { Vec::new() };
        match sel.iter().position(|x| *x == h) {
            Some(i) => {
                sel.remove(i);
            }
            None => sel.push(h),
        }
        self.cad.session.set_selection(sel);
    }
}
