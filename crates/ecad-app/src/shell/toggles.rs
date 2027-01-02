//! The Snap, Grid, Ortho, Points and Join in line toggles (the tool strip's foot, View ▸ Display and the bottom bar) and the
//! popouts of the first three. Hovering a toggle opens its popout beside it; a click on the toggle still flips
//! the mode. Snap and Ortho run the page view's own drafting commands (`snap`, `ortho`, `polar`, `dsettings`), as do
//! the grid's spacing and major lines; the grid itself (shown, dots or lines) and the connection points' rings are
//! ECAD's view, kept with the shell ([`View`]). An option with no setting behind it is shown greyed in place.
//!
//! - Snap: off, to the grid, or at a spacing of its own; that spacing. Snapped to the grid there is one spacing, set from
//!   either popout: the page keeps no grid spacing then (0), and its grid follows the snap's.
//! - Grid: shown or hidden, spacing, dots or lines, major lines.
//! - Ortho: 90° only (ortho), 45° steps (polar tracking at 45°), or free.
//! - Points: the green rings on the connection points shown or hidden.
//! - Join in line (the bottom bar only): whether a symbol placed is wired to the free points it faces.
//! - Wire order (the ribbon only): each device's place in the order its net is wired in, shown or hidden.
//! - Show hidden text (the ribbon only): the tags and labels hidden on the pages, drawn dimmed, or not at all.
//! - Dot / Angle (the ribbon only): how the project draws its T's; on: as angles.

use ecad_canvas::Settings;
use ecad_model::LengthUnit;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};
use serde_json::{Value, json};

use crate::shell::bar;
use crate::shell::spacing::{Offered, Spacing};

/// Accessible labels of the popouts.
pub(crate) const SNAP: &str = "Snap settings";
pub const GRID: &str = "Grid settings";
pub const ORTHO: &str = "Ortho settings";

/// What the spacings of the grid and of Snap offer, and the major-line counts.
const GRID_SPACINGS: Offered = Offered { step: 2.5, most: 25.0, picks: &[2.5, 5.0, 10.0, 20.0] };
const SNAP_SPACINGS: Offered = Offered { step: 0.5, most: 10.0, picks: &[0.5, 1.0, 2.5, 5.0] };
pub(crate) const MAJOR_STEPS: [u32; 3] = [4, 5, 10];

/// The grid's spacing: its own, or the snap's where it has none.
pub(crate) fn grid_spacing(s: &Settings) -> f64 {
    if s.gridunit.x > 0.0 { s.gridunit.x } else { s.snapunit.x }
}

/// ECAD's own view switches: the grid, its style and the connection points' rings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub grid: bool,
    pub grid_lines: bool,
    pub points: bool,
    /// A symbol placed is wired to the free points it faces.
    pub join_in_line: bool,
    /// Wire order: the project's page view has it ([`ecad_engine::project::Extras`]).
    pub wire_order: bool,
    pub hidden_text: bool,
    /// The project draws its T's as angles, not dots.
    pub tee_angle: bool,
}

/// What a toggle or a popout control changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A drafting command and its parameters.
    Cad(&'static str, Value),
    /// The grid shown or hidden.
    Grid(bool),
    /// The grid drawn as lines (else dots).
    GridLines(bool),
    /// The connection points' rings shown or hidden.
    Points(bool),
    /// A symbol placed joined in line, or not.
    JoinInLine(bool),
}

/// Ortho's three ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ortho {
    Right,
    Steps45,
    Free,
}

/// Ortho as the settings have it.
pub fn ortho(s: &Settings) -> Ortho {
    if s.orthomode {
        Ortho::Right
    } else if s.polarmode && (s.polarang.to_degrees() - 45.0).abs() < 1e-6 {
        Ortho::Steps45
    } else {
        Ortho::Free
    }
}

/// Whether toggle `command` (`snap`, `grid`, `ortho`, `points`, `joininline`, `wireorder`, `hiddentext`, `teeform`) is on.
pub fn is_on(s: &Settings, v: View, command: &str) -> bool {
    match command {
        "snap" => s.snapmode,
        "grid" => v.grid,
        "points" => v.points,
        "joininline" => v.join_in_line,
        "wireorder" => v.wire_order,
        "hiddentext" => v.hidden_text,
        "teeform" => v.tee_angle,
        _ => ortho(s) != Ortho::Free,
    }
}

/// The commands for Ortho set to `o`.
pub(crate) fn set_ortho(o: Ortho) -> Vec<Change> {
    let cmds = match o {
        Ortho::Right => vec![("polar", json!({"on": false})), ("ortho", json!({"on": true}))],
        Ortho::Steps45 => vec![("ortho", json!({"on": false})), ("dsettings", json!({"polarang": 45.0})), ("polar", json!({"on": true}))],
        Ortho::Free => vec![("ortho", json!({"on": false})), ("polar", json!({"on": false}))],
    };
    cmds.into_iter().map(|(c, p)| Change::Cad(c, p)).collect()
}

/// What a click on toggle `command` changes: Snap, Grid, Points, Join in line, Wire order and Dot / Angle flip; Ortho goes to 90° from
/// free, and back to free from either constrained way.
pub fn click(s: &Settings, v: View, command: &str) -> Vec<Change> {
    match command {
        "snap" => vec![Change::Cad("snap", json!({}))],
        "grid" => vec![Change::Grid(!v.grid)],
        "points" => vec![Change::Points(!v.points)],
        "joininline" => vec![Change::JoinInLine(!v.join_in_line)],
        "wireorder" => vec![Change::Cad("showwireorder", json!({"on": !v.wire_order}))],
        "hiddentext" => vec![Change::Cad("hiddentext", json!({"on": !v.hidden_text}))],
        "teeform" => vec![Change::Cad("setdefault", json!({"key": "wiring.tee_form", "value": if v.tee_angle { "dot" } else { "angle" }}))],
        _ if ortho(s) == Ortho::Free => set_ortho(Ortho::Right),
        _ => set_ortho(Ortho::Free),
    }
}

/// Whether toggle `command` has a popout.
pub fn has_popout(command: &str) -> bool {
    matches!(command, "snap" | "grid" | "ortho")
}

impl crate::shell::app::App {
    /// ECAD's own view switches as the shell keeps them.
    pub fn toggle_view(&self) -> View {
        let st = &self.shell.state;
        View {
            grid: st.grid,
            grid_lines: st.grid_lines,
            points: st.points_shown,
            join_in_line: st.join_in_line,
            wire_order: self.seen.wire_order,
            hidden_text: self.seen.hidden_text,
            tee_angle: self.seen.tee_angle,
        }
    }

    /// The project's length unit, which the spacings are typed and read in.
    pub(crate) fn length_unit(&mut self) -> LengthUnit {
        let project = self.project.clone();
        let unit = project.and_then(|p| p.read(&mut self.cad.session, |p, _| p.ledger.document().settings().length_unit).ok());
        unit.unwrap_or_default()
    }

    /// Whether toggle `command` is on for the drawing shown. One that it does not take is never on.
    pub(crate) fn toggle_on(&self, command: &str) -> bool {
        let canvas = self.canvas_shown().filter(|_| self.drawing_takes(command).is_ok());
        canvas.is_some_and(|c| is_on(&c.session.drafting_settings(), self.toggle_view(), command))
    }

    /// A click on toggle `command`, for the drawing shown.
    pub(crate) fn click_toggle(&mut self, command: &str) {
        let Some(canvas) = self.canvas_shown().filter(|_| self.drawing_takes(command).is_ok()) else { return };
        let changes = click(&canvas.session.drafting_settings(), self.toggle_view(), command);
        self.apply_toggles(changes);
    }

    /// Make the `changes` of a toggle or popout, to the drawing shown.
    pub fn apply_toggles(&mut self, changes: Vec<Change>) {
        for c in changes {
            match c {
                Change::Cad(cmd, params) => {
                    let _ = self.canvas_shown_mut().map(|c| c.run(cmd, params));
                }
                Change::Grid(on) => self.shell.state.grid = on,
                Change::GridLines(on) => self.shell.state.grid_lines = on,
                Change::Points(on) => self.shell.state.points_shown = on,
                Change::JoinInLine(on) => self.shell.state.join_in_line = on,
            }
        }
    }
}

const ROW: f32 = 30.0;
/// Between a row's name and its choices, and between two choices.
const GAP: f32 = space::L;
const CHOICE_GAP: f32 = space::XS;

/// One choice of a popout's row.
struct Choice {
    text: String,
    on: bool,
    changes: Vec<Change>,
}

impl Choice {
    fn new(text: impl Into<String>, on: bool, changes: Vec<Change>) -> Self {
        Choice { text: text.into(), on, changes }
    }

    fn chip(&self) -> ecad_widgets::prim::Chip<'_> {
        ecad_widgets::prim::Chip::new(&self.text).selected(self.on)
    }
}

/// A popout's row: its name, its choices or a spacing, and words after them.
struct Line {
    name: &'static str,
    choices: Vec<Choice>,
    /// A spacing, and the setting of the page a new one goes to.
    spacing: Option<(Spacing, &'static str)>,
    after: Option<&'static str>,
}

impl Line {
    /// The one taken already changes nothing.
    fn of(name: &'static str, mut choices: Vec<Choice>) -> Self {
        choices.iter_mut().filter(|c| c.on).for_each(|c| c.changes.clear());
        Line { name, choices, spacing: None, after: None }
    }

    /// The row that turns the toggle on and off, with what it is about.
    fn switch(name: &'static str, on: bool, flip: Change, after: &'static str) -> Self {
        let text = if on { tr!("inspector.layout_tab.on") } else { tr!("agent.off") };
        Line { name, choices: vec![Choice::new(text, on, vec![flip])], spacing: None, after: Some(after) }
    }

    /// The width of what stands after the name.
    fn width(&self, ui: &egui::Ui) -> f32 {
        let chips = self.choices.iter().map(|c| c.chip().width(ui));
        let spacing = self.spacing.as_ref().map(|(s, _)| s.width(ui, CHOICE_GAP));
        let all: Vec<f32> = chips.chain(spacing).chain(self.after.map(|t| bar::text_width(ui, t, ui_type::BODY).ceil())).collect();
        all.iter().sum::<f32>() + CHOICE_GAP * all.len().saturating_sub(1) as f32
    }
}

/// The rows of toggle `command`'s popout.
fn lines(command: &str, s: &Settings, v: View, unit: LengthUnit) -> Vec<Line> {
    // Snapped to the grid, the page has one spacing.
    let one = s.gridunit.x <= 0.0;
    let spacing = |id, now, offered, to| Line {
        name: tr!("shell.toggles.spacing"),
        choices: Vec::new(),
        spacing: Some((Spacing { id, now, unit, offered }, to)),
        after: None,
    };
    match command {
        "snap" => {
            let grid = grid_spacing(s);
            let snap = |on: bool| Change::Cad("snap", json!({ "on": on }));
            let units = |snap: f64, grid: f64| Change::Cad("dsettings", json!({"snapunit": [snap, snap], "gridunit": [grid, grid]}));
            let ways = vec![
                Choice::new(tr!("agent.off"), !s.snapmode, vec![snap(false)]),
                Choice::new(tr!("shell.toggles.snap_to_grid"), s.snapmode && one, vec![snap(true), units(grid, 0.0)]),
                Choice::new(tr!("shell.toggles.own_spacing"), s.snapmode && !one, vec![snap(true), units(s.snapunit.x, grid)]),
            ];
            let offered = if one { GRID_SPACINGS } else { SNAP_SPACINGS };
            vec![Line::of(tr!("library.builder.snap"), ways), spacing("ecad.toggles.snap_spacing", s.snapunit.x, offered, "snapunit")]
        }
        "grid" => {
            let style = |(on, text)| Choice::new(text, v.grid_lines == on, vec![Change::GridLines(on)]);
            let major = |m: u32| {
                let text = tr!("shell.toggles.every_m", m = m.to_string());
                Choice::new(text, s.gridmajor == m, vec![Change::Cad("dsettings", json!({"gridmajor": m}))])
            };
            vec![
                Line::switch(tr!("library.builder.grid"), v.grid, Change::Grid(!v.grid), tr!("shell.toggles.shown_on_the_page")),
                spacing("ecad.toggles.grid_spacing", grid_spacing(s), GRID_SPACINGS, if one { "snapunit" } else { "gridunit" }),
                Line::of(tr!("settings.sheets.style"), [(false, tr!("shell.toggles.dots")), (true, tr!("shell.toggles.lines"))].map(style).into()),
                Line::of(tr!("shell.toggles.major_lines"), MAJOR_STEPS.map(major).into()),
            ]
        }
        _ => {
            let way = |(o, text)| Choice::new(text, ortho(s) == o, set_ortho(o));
            let ways = [
                (Ortho::Right, tr!("shell.toggles.n90_only")),
                (Ortho::Steps45, tr!("shell.toggles.n45_steps")),
                (Ortho::Free, tr!("shell.toggles.free")),
            ];
            vec![Line::of(tr!("shell.toggles.angles"), ways.map(way).into())]
        }
    }
}

/// Draw toggle `command`'s popout beside `button`, as wide as what is in it. Returns the commands its controls ran this
/// frame, and whether it stays: the pointer is over it or its button, or a spacing in it is being typed or slid.
pub fn popout(ui: &mut egui::Ui, command: &str, s: &Settings, v: View, unit: LengthUnit, button: Rect) -> (Vec<Change>, bool) {
    let title = match command {
        "snap" => crate::text::label(SNAP),
        "grid" => crate::text::label(GRID),
        _ => crate::text::label(ORTHO),
    };
    let lines = lines(command, s, v, unit);
    let names = lines.iter().map(|l| bar::text_width(ui, l.name, ui_type::SMALL)).fold(0.0, f32::max).ceil() + GAP;
    let choices = lines.iter().map(|l| l.width(ui)).fold(0.0, f32::max).ceil();
    let wanted = vec2(names + choices + 2.0 * space::L, lines.len() as f32 * ROW + 2.0 * space::M);
    let ((out, held), rect) = crate::shell::tool_strip::popover(ui, title, button, wanted, |ui, rect| {
        let (mut out, mut held) = (Vec::new(), false);
        let inner = rect.shrink2(vec2(space::L, space::M));
        for (i, l) in lines.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.left(), inner.top() + i as f32 * ROW), vec2(inner.width(), ROW));
            ui.painter().text(
                pos2(r.left(), r.center().y),
                egui::Align2::LEFT_CENTER,
                l.name,
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(ecad_widgets::SHELL.text_2),
            );
            let field = Rect::from_min_max(pos2(r.left() + names, r.top() + 2.0), pos2(r.right(), r.bottom() - 2.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = CHOICE_GAP;
                for c in l.choices {
                    if c.chip().show(ui).response.clicked() {
                        out.extend(c.changes);
                    }
                }
                if let Some((spacing, to)) = l.spacing {
                    let answer = spacing.show(ui);
                    held |= answer.held;
                    out.extend(answer.to.map(|v| Change::Cad("dsettings", json!({ to: [v, v] }))));
                }
                if let Some(words) = l.after {
                    ecad_widgets::prim::read_value(ui, words);
                }
            });
        }
        (out, held)
    });
    let over = ui.ctx().pointer_hover_pos().is_some_and(|p| {
        rect.expand(space::S).contains(p)
            || button.expand(space::S).contains(p)
            || Rect::from_min_max(pos2(button.right(), button.top()), pos2(rect.left() + 1.0, button.bottom())).contains(p)
    });
    (out, over || held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ortho_reads_and_sets_its_three_ways() {
        let mut s = Settings::default();
        assert_eq!(ortho(&s), Ortho::Free);
        s.orthomode = true;
        assert_eq!(ortho(&s), Ortho::Right);
        s.orthomode = false;
        s.polarmode = true;
        s.polarang = 45f64.to_radians();
        assert_eq!(ortho(&s), Ortho::Steps45);
        let v = View { grid: true, grid_lines: false, points: true, join_in_line: true, wire_order: false, hidden_text: false, tee_angle: false };
        assert!(is_on(&s, v, "ortho"));
        let cmds: Vec<&str> = click(&s, v, "ortho").iter().filter_map(|c| if let Change::Cad(c, _) = c { Some(*c) } else { None }).collect();
        assert_eq!(cmds, ["ortho", "polar"], "a click from 45° frees the angle");
    }
}
