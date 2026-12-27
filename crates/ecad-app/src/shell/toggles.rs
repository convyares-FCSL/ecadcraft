//! The Snap, Grid, Ortho and Points toggles (the tool strip's foot, View ▸ Display and the bottom bar) and the
//! popouts of the first three. Hovering a toggle opens its popout beside it; a click on the toggle still flips
//! the mode. Snap and Ortho run the page view's own drafting commands (`snap`, `ortho`, `polar`, `dsettings`), as do
//! the grid's spacing and major lines; the grid itself (shown, dots or lines) and the connection points' rings are
//! ECAD's view, kept with the shell ([`View`]). An option with no setting behind it is shown greyed in place.
//!
//! - Snap: spacing; snapping to connection points (greyed: ECAD always snaps to them).
//! - Grid: shown or hidden, spacing, dots or lines, major lines.
//! - Ortho: 90° only (ortho), 45° steps (polar tracking at 45°), or free.
//! - Points: the green rings on the connection points shown or hidden.
//! - Wire order (the ribbon only): each device's place in the order its net is wired in, shown or hidden.
//! - Show hidden text (the ribbon only): the tags and labels hidden on the pages, drawn dimmed, or not at all.
//! - Dot / Angle (the ribbon only): how the project draws its T's; on: as angles.

use ecad_canvas::Settings;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};
use serde_json::{Value, json};

use crate::shell::bar;

/// Accessible labels of the popouts.
pub(crate) const SNAP: &str = "Snap settings";
pub const GRID: &str = "Grid settings";
pub const ORTHO: &str = "Ortho settings";

/// Spacings offered (mm), and major-line counts.
pub(crate) const SNAP_STEPS: [f64; 4] = [0.5, 1.0, 2.5, 5.0];
pub(crate) const GRID_STEPS: [f64; 4] = [2.5, 5.0, 10.0, 20.0];
pub(crate) const MAJOR_STEPS: [u32; 3] = [4, 5, 10];

/// Why the greyed option is greyed.
pub(crate) const ALWAYS_POINTS: &str = "Always on: ECAD's tools snap to connection points.";

/// ECAD's own view switches: the grid, its style and the connection points' rings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub grid: bool,
    pub grid_lines: bool,
    pub points: bool,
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

/// Whether toggle `command` (`snap`, `grid`, `ortho`, `points`, `wireorder`, `hiddentext`, `teeform`) is on.
pub fn is_on(s: &Settings, v: View, command: &str) -> bool {
    match command {
        "snap" => s.snapmode,
        "grid" => v.grid,
        "points" => v.points,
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

/// What a click on toggle `command` changes: Snap, Grid, Points, Wire order and Dot / Angle flip; Ortho goes to 90° from
/// free, and back to free from either constrained way.
pub fn click(s: &Settings, v: View, command: &str) -> Vec<Change> {
    match command {
        "snap" => vec![Change::Cad("snap", json!({}))],
        "grid" => vec![Change::Grid(!v.grid)],
        "points" => vec![Change::Points(!v.points)],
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
            points: st.points,
            wire_order: self.seen.wire_order,
            hidden_text: self.seen.hidden_text,
            tee_angle: self.seen.tee_angle,
        }
    }

    /// Make the `changes` of a toggle or popout.
    pub fn apply_toggles(&mut self, changes: Vec<Change>) {
        for c in changes {
            match c {
                Change::Cad(cmd, params) => {
                    let _ = self.cad.run(cmd, params);
                }
                Change::Grid(on) => self.shell.state.grid = on,
                Change::GridLines(on) => self.shell.state.grid_lines = on,
                Change::Points(on) => self.shell.state.points = on,
            }
        }
    }
}

const ROW: f32 = 30.0;
const LABEL_W: f32 = 88.0;
const WIDTH: f32 = 300.0;

/// Draw toggle `command`'s popout beside `button`. Returns the commands its controls ran this
/// frame, and whether the pointer is over it or its button.
pub fn popout(ui: &mut egui::Ui, command: &str, s: &Settings, v: View, button: Rect) -> (Vec<Change>, bool) {
    let (title, rows) = match command {
        "snap" => (crate::text::label(SNAP), 3),
        "grid" => (crate::text::label(GRID), 5),
        _ => (crate::text::label(ORTHO), 1),
    };
    let height = (rows as f32) * ROW + space::M * 2.0;
    let (out, rect) = crate::shell::tool_strip::popover(ui, title, button, vec2(WIDTH, height), |ui, rect| {
        let mut out = Vec::new();
        let inner = rect.shrink2(vec2(space::L, space::M));
        let mut y = inner.top();
        let mut row = |ui: &mut egui::Ui, label: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), ROW));
            y += ROW;
            ui.painter().text(
                pos2(r.left(), r.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(ecad_widgets::SHELL.text_2),
            );
            let field = Rect::from_min_max(pos2(r.left() + LABEL_W, r.top() + 2.0), pos2(r.right(), r.bottom() - 2.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                add(ui);
            });
        };
        let head = |ui: &mut egui::Ui, text: &str, on: bool, out: &mut Vec<Change>, flip: Change| {
            if ecad_widgets::prim::Chip::new(if on { tr!("inspector.layout_tab.on") } else { tr!("agent.off") })
                .selected(on)
                .show(ui)
                .response
                .clicked()
            {
                out.push(flip);
            }
            ecad_widgets::prim::read_value(ui, text);
        };
        match command {
            "snap" => {
                row(ui, tr!("library.builder.snap"), &mut |ui| {
                    head(ui, tr!("shell.toggles.to_the_spacing_below"), s.snapmode, &mut out, Change::Cad("snap", json!({"on": !s.snapmode})))
                });
                row(ui, tr!("shell.toggles.spacing"), &mut |ui| {
                    for step in SNAP_STEPS {
                        let on = (s.snapunit.x - step).abs() < 1e-9;
                        if ecad_widgets::prim::Chip::new(&mm(step)).selected(on).show(ui).response.clicked() {
                            out.push(Change::Cad("dsettings", json!({"snapunit": [step, step]})));
                        }
                    }
                });
                row(ui, tr!("shell.toggles.points"), &mut |ui| {
                    ui.add(
                        ecad_widgets::prim::Button::new(tr!("library.details.connection_points")).small().disabled(crate::text::label(ALWAYS_POINTS)),
                    );
                });
            }
            "grid" => {
                row(ui, tr!("library.builder.grid"), &mut |ui| {
                    head(ui, tr!("shell.toggles.shown_apart_from_snap"), v.grid, &mut out, Change::Grid(!v.grid))
                });
                let unit = if s.gridunit.x > 0.0 { s.gridunit.x } else { s.snapunit.x };
                row(ui, tr!("shell.toggles.spacing"), &mut |ui| {
                    for g in GRID_STEPS {
                        let on = (unit - g).abs() < 1e-9;
                        if ecad_widgets::prim::Chip::new(&mm(g)).selected(on).show(ui).response.clicked() {
                            out.push(Change::Cad("dsettings", json!({"gridunit": [g, g]})));
                        }
                    }
                });
                row(ui, tr!("settings.sheets.style"), &mut |ui| {
                    for (lines, text) in [(false, tr!("shell.toggles.dots")), (true, tr!("shell.toggles.lines"))] {
                        if ecad_widgets::prim::Chip::new(text).selected(v.grid_lines == lines).show(ui).response.clicked() && v.grid_lines != lines {
                            out.push(Change::GridLines(lines));
                        }
                    }
                });
                row(ui, tr!("shell.toggles.major_lines"), &mut |ui| {
                    for m in MAJOR_STEPS {
                        if ecad_widgets::prim::Chip::new(&tr!("shell.toggles.every_m", m = m.to_string()))
                            .selected(s.gridmajor == m)
                            .show(ui)
                            .response
                            .clicked()
                        {
                            out.push(Change::Cad("dsettings", json!({"gridmajor": m})));
                        }
                    }
                });
            }
            _ => {
                let now = ortho(s);
                row(ui, tr!("shell.toggles.angles"), &mut |ui| {
                    for (o, text) in [
                        (Ortho::Right, tr!("shell.toggles.n90_only")),
                        (Ortho::Steps45, tr!("shell.toggles.n45_steps")),
                        (Ortho::Free, tr!("shell.toggles.free")),
                    ] {
                        if ecad_widgets::prim::Chip::new(text).selected(now == o).show(ui).response.clicked() && now != o {
                            out.extend(set_ortho(o));
                        }
                    }
                });
            }
        }
        out
    });
    let over = ui.ctx().pointer_hover_pos().is_some_and(|p| {
        rect.expand(space::S).contains(p)
            || button.expand(space::S).contains(p)
            || Rect::from_min_max(pos2(button.right(), button.top()), pos2(rect.left() + 1.0, button.bottom())).contains(p)
    });
    (out, over)
}

/// A spacing in mm, without trailing zeros.
fn mm(v: f64) -> String {
    let t = format!("{v}");
    tr!("shell.toggles.t_mm", t = t.to_string())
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
        let v = View { grid: true, grid_lines: false, points: true, wire_order: false, hidden_text: false, tee_angle: false };
        assert!(is_on(&s, v, "ortho"));
        let cmds: Vec<&str> = click(&s, v, "ortho").iter().filter_map(|c| if let Change::Cad(c, _) = c { Some(*c) } else { None }).collect();
        assert_eq!(cmds, ["ortho", "polar"], "a click from 45° frees the angle");
    }

    #[test]
    fn spacings_read_as_millimetres() {
        assert_eq!(mm(2.5), "2.5 mm");
        assert_eq!(mm(5.0), "5 mm");
    }
}
