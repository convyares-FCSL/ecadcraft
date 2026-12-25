//! The conflict list: after a placement, a move or a box
//! proposed a function or location that a device already has another value for, the devices are
//! listed under the intent line, one row per device and aspect, with **Move all**, **Leave all**
//! and, per row, **Move** (Choose) and, for a connector half just placed, **Half**. The listed
//! devices' symbols on the shown page are ringed in the attach colour; the row under the pointer
//! rings its device in the warning colour. Nothing is written until a button is clicked; the default is
//! Leave, Esc is Leave, and any other edit leaves them. It is non-modal, like every prompt.
//!
//! Update map: each frame a page is shown it copies the project's waiting conflicts
//! (`Project::conflicts`, a short list kept by the proposing commands and cleared by any other
//! edit); it reads nothing else of the project.

use ecad_electrical::commands::input::Bounded;
use ecad_electrical::locations::commands::locations::{AnswerWord, Conflicts, ConflictsParams};
use ecad_electrical::locations::designations::Aspect;
use ecad_model::DeviceId;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Rect};

use crate::shell::app::App;

/// The list's stable id (its author id); its accessible name is its heading.
pub(crate) const LIST: &str = "ecad.prompt.location_conflicts";
/// The buttons.
pub(crate) const MOVE_ALL: &str = "Move all";
pub(crate) const LEAVE_ALL: &str = "Leave all";
/// A connector half's own location.
pub(crate) const HALF: &str = "Half";
/// Most rows shown; the rest are counted.
pub(crate) const MAX_ROWS: usize = 8;

/// One row: device id, tag, aspect, from, to, and whether Half answers it.
type Row = (ecad_model::DeviceId, String, ecad_electrical::locations::designations::Aspect, String, String, bool);

/// The rings' radius on the page, in millimetres.
const RING_MM: f32 = 4.0;

impl App {
    /// Draw the conflict list under the intent line while the project has conflicts waiting.
    pub(crate) fn conflicts_frame(&mut self, ui: &mut egui::Ui) {
        let Some(page) = self.shell.page_rect else { return };
        // The rows, and the listed devices' symbols on the shown page (their anchors) for the
        // rings.
        let (rows, anchors): (Vec<Row>, Vec<(ecad_model::DeviceId, ecad_model::Pt)>) = self
            .project
            .clone()
            .and_then(|p| {
                p.read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    let rows: Vec<Row> = p
                        .conflicts
                        .iter()
                        .map(|c| {
                            (
                                c.component,
                                ecad_electrical::devices::tags::tag_words(doc, c.component),
                                c.aspect,
                                c.from.clone(),
                                c.to.clone(),
                                c.half.is_some(),
                            )
                        })
                        .collect();
                    let shown = p.active_page();
                    let anchors = rows
                        .iter()
                        .flat_map(|r| doc.representations_of(ecad_model::Subject::Device(r.0)).map(move |(_, x)| (r.0, x)))
                        .filter(|(_, x)| Some(x.page) == shown)
                        .filter_map(|(c, x)| ecad_electrical::locations::anchor(doc, x).map(|a| (c, a)))
                        .collect();
                    (rows, anchors)
                })
                .ok()
            })
            .unwrap_or_default();
        if rows.is_empty() {
            return;
        }
        let mut ask: Option<String> = None;
        let mut chosen: Option<ecad_model::DeviceId> = None;
        if crate::shell::keys::escape_pressed(ui.ctx()) && self.cad.session.running.is_none() {
            ask = answer(AnswerWord::Leave, None, None);
        }
        let s = ecad_widgets::SHELL;
        let devices: std::collections::BTreeSet<_> = rows.iter().map(|r| r.0).collect();
        let n = devices.len();
        let head = if n == 1 {
            tr!("shell.conflicts.n1_device_has_another_location_or").to_string()
        } else {
            tr!("shell.conflicts.n_devices_have_another_location_or", n = n.to_string())
        };
        let rect = Rect::from_min_size(page.min, egui::vec2(page.width(), 0.0));
        egui::Area::new(egui::Id::unique(LIST))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(rect.left() + space::XXL, rect.top() + space::L + 48.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(ecad_widgets::color(s.panel))
                    .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
                    .corner_radius(ecad_widgets::style::corner(ecad_widgets::tokens::radius::POPOVER))
                    .shadow(ecad_widgets::style::shadow())
                    .inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8))
                    .show(ui, |ui| {
                        let list = ui
                            .scope(|ui| {
                                prim::pill(ui, tr!("cables.editor.location"), Tone::Neutral);
                                prim::read_value(ui, &head);
                                for (c, tag, aspect, from, to, half) in rows.iter().take(MAX_ROWS) {
                                    let row = ui.horizontal(|ui| {
                                        // Read values: the tag, its stored value (flagged) and the proposal.
                                        let _ = prim::read_value(ui, tag);
                                        let _ = prim::pill(ui, from, Tone::Warning);
                                        let _ = prim::read_value(ui, &format!("\u{2192} {to}"));
                                        let r = ui.add(prim::Button::new(tr!("commands.actions.move")).small()).on_hover_text(tr!(
                                            "shell.conflicts.set_tag_s_aspect_to_to",
                                            tag = tag.to_string(),
                                            aspect = aspect.word().to_string(),
                                            to = to.to_string()
                                        ));
                                        if r.clicked() {
                                            ask = answer(AnswerWord::Move, Some(*c), Some(*aspect));
                                        }
                                        // A connector half just placed: give that half its own location.
                                        if *half {
                                            let r = ui.add(prim::Button::new(crate::text::label(HALF)).small()).on_hover_text(tr!(
                                                "shell.conflicts.set_only_this_half_of_tag",
                                                tag = tag.to_string(),
                                                to = to.to_string()
                                            ));
                                            if r.clicked() {
                                                ask = answer(AnswerWord::Half, Some(*c), None);
                                            }
                                        }
                                    });
                                    // Choose: the row under the pointer rings its device in the
                                    // warning colour (it will be left unless moved).
                                    if row.response.hovered() || row.response.contains_pointer() {
                                        chosen = Some(*c);
                                    }
                                }
                                if rows.len() > MAX_ROWS {
                                    prim::read_value(
                                        ui,
                                        &tr!("shell.conflicts.rows_more_move_to_set_them", rows = (rows.len() - MAX_ROWS).to_string()),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    if ui.add(prim::Button::new(crate::text::label(MOVE_ALL)).small()).clicked() {
                                        ask = answer(AnswerWord::Move, None, None);
                                    }
                                    if ui.add(prim::Button::new(crate::text::label(LEAVE_ALL)).kind(prim::Kind::Quiet).small()).clicked() {
                                        ask = answer(AnswerWord::Leave, None, None);
                                    }
                                    prim::keycap(ui, tr!("commands.actions.esc"));
                                    prim::read_value(ui, tr!("shell.conflicts.leave_default"));
                                });
                            })
                            .response;
                        list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &head));
                        prim::author_id(&list, LIST);
                    });
            });
        // The rings: every listed device's symbols on the shown page in the attach colour
        // (`ecad.attach-preview`); the device of the row under the pointer in the warning colour.
        if let Some(xf) = self.cad.canvas.xf.as_ref() {
            let painter = ui.painter_at(page);
            let r = (RING_MM * xf.scale as f32).max(6.0);
            for (c, a) in &anchors {
                let colour =
                    if Some(*c) == chosen { ecad_model::palette::sheet::PAPER.warning } else { ecad_model::palette::sheet::PAPER.wire_end_attached };
                let at = xf.to_screen(ecad_canvas::geom::Vec2::new(a.x, a.y));
                painter.circle_stroke(at, r, egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(colour)));
            }
        }
        if let Some(cmd) = ask {
            let _ = self.run_line(&cmd);
        }
    }
}

/// A `conflicts` answer as a command line: for `device` only, and `aspect` only, when given.
fn answer(word: AnswerWord, device: Option<DeviceId>, aspect: Option<Aspect>) -> Option<String> {
    let p = ConflictsParams { answer: Some(word), devices: device.map(|c| Bounded(vec![c])), aspect };
    ecad_engine::commands::line::<Conflicts>(&p).ok()
}
