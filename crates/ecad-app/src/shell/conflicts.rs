//! What the tool card asks after a placement, a move or a box proposed a function or location that a device already has
//! another value for: the devices, one row per device and aspect, with **Move all**, **Leave all** and, per row, **Move**
//! and, for a connector half just placed, **Half**. It has the card to itself, or stands under the lines of the tool that
//! runs on. The devices' symbols on the shown page are ringed in the attach colour, those of the row under the pointer in
//! the warning colour. Nothing is written until a button is clicked: Escape and the card's cross are Leave, and any other
//! edit leaves them.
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
use ecad_widgets::tokens::Icon;
use eframe::egui;

use crate::shell::app::App;
use crate::shell::tool_card::{ToolCard, WIDE};

/// The list's stable id (its author id); its accessible name is its heading.
pub const LIST: &str = "ecad.prompt.location_conflicts";
/// The buttons.
pub(crate) const MOVE_ALL: &str = "Move all";
pub(crate) const LEAVE_ALL: &str = "Leave all";
/// A connector half's own location.
pub(crate) const HALF: &str = "Half";
/// Most rows shown; the rest are counted.
pub(crate) const MAX_ROWS: usize = 8;

/// One row: device id, tag, aspect, from, to, and whether Half answers it.
type Row = (DeviceId, String, Aspect, String, String, bool);

/// The rings' radius on the page, in millimetres.
const RING_MM: f32 = 4.0;

/// The conflicts waiting for an answer.
pub(crate) struct Waiting {
    rows: Vec<Row>,
    /// The listed devices' symbols on the shown page, for the rings.
    anchors: Vec<(DeviceId, ecad_model::Pt)>,
}

impl Waiting {
    /// What the rows ask about; `None`: some a location, some a function.
    fn aspect(&self) -> Option<Aspect> {
        let first = self.rows.first()?.2;
        self.rows.iter().all(|r| r.2 == first).then_some(first)
    }

    /// The card's title.
    fn title(&self) -> &'static str {
        match self.aspect() {
            Some(Aspect::Location) => tr!("shell.conflicts.another_location"),
            Some(Aspect::Function) => tr!("shell.conflicts.another_function"),
            None => tr!("shell.conflicts.another_location_or_function"),
        }
    }

    /// How many devices have another one.
    fn head(&self) -> String {
        let n = self.rows.iter().map(|r| r.0).collect::<std::collections::BTreeSet<_>>().len();
        match (self.aspect(), n) {
            (Some(Aspect::Location), 1) => tr!("shell.conflicts.one_device_has_another_location").to_string(),
            (Some(Aspect::Function), 1) => tr!("shell.conflicts.one_device_has_another_function").to_string(),
            (None, 1) => tr!("shell.conflicts.n1_device_has_another_location_or").to_string(),
            (Some(Aspect::Location), n) => tr!("shell.conflicts.n_devices_have_another_location", n = n.to_string()),
            (Some(Aspect::Function), n) => tr!("shell.conflicts.n_devices_have_another_function", n = n.to_string()),
            (None, n) => tr!("shell.conflicts.n_devices_have_another_location_or", n = n.to_string()),
        }
    }
}

impl App {
    /// The conflicts waiting in the project, if any.
    pub(crate) fn waiting_conflicts(&mut self) -> Option<Waiting> {
        let project = self.project.clone()?;
        let read = project.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let rows: Vec<Row> = p
                .conflicts
                .iter()
                .map(|c| {
                    let tag = ecad_electrical::devices::tags::tag_words(doc, c.component);
                    (c.component, tag, c.aspect, c.from.clone(), c.to.clone(), c.half.is_some())
                })
                .collect();
            let shown = p.active_page();
            let anchors = rows
                .iter()
                .flat_map(|r| doc.representations_of(ecad_model::Subject::Device(r.0)).map(move |(_, x)| (r.0, x)))
                .filter(|(_, x)| Some(x.page) == shown)
                .filter_map(|(c, x)| ecad_electrical::locations::anchor(doc, x).map(|a| (c, a)))
                .collect();
            Waiting { rows, anchors }
        });
        read.ok().filter(|w| !w.rows.is_empty())
    }

    /// The card that asks about `waiting` while no tool has one. Its cross and Escape are Leave.
    pub(crate) fn conflict_card(&mut self, ui: &mut egui::Ui, waiting: &Waiting) {
        let title = waiting.title();
        let card = ToolCard { tool: LIST, icon: Icon::LocationBox, title, name: title, width: WIDE, confirm: false };
        let pressed = self.tool_card(ui, &card, |t, ui| t.conflict_lines(ui, waiting));
        let escape = self.cad.session.running.is_none() && crate::shell::keys::escape_pressed(ui.ctx());
        if pressed.is_some() || escape {
            self.answer_conflicts(answer(AnswerWord::Leave, None, None));
        }
    }

    fn answer_conflicts(&mut self, line: Option<String>) {
        if let Some(line) = line {
            let _ = self.run_line(&line);
        }
    }

    /// The question, a row per device and aspect, and the answers for all; the rings round the devices' symbols.
    pub(crate) fn conflict_lines(&mut self, ui: &mut egui::Ui, waiting: &Waiting) {
        let mut ask: Option<String> = None;
        let mut chosen: Option<DeviceId> = None;
        let head = waiting.head();
        let list = ui
            .scope(|ui| {
                prim::body(ui, &head, false);
                for (c, tag, aspect, from, to, half) in waiting.rows.iter().take(MAX_ROWS) {
                    let row = ui.horizontal_wrapped(|ui| {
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
                    if row.response.contains_pointer() {
                        chosen = Some(*c);
                    }
                }
                if waiting.rows.len() > MAX_ROWS {
                    let more = (waiting.rows.len() - MAX_ROWS).to_string();
                    prim::read_value(ui, &tr!("shell.conflicts.rows_more_move_to_set_them", rows = more));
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
        // The rings: every listed device's symbols on the shown page in the attach colour
        // (`ecad.attach-preview`); the device of the row under the pointer in the warning colour.
        if let (Some(xf), Some(page)) = (self.cad.canvas.xf.as_ref(), self.shell.page_rect) {
            let painter = ui.ctx().layer_painter(egui::LayerId::background()).with_clip_rect(page);
            let r = (RING_MM * xf.scale as f32).max(6.0);
            for (c, a) in &waiting.anchors {
                let colour =
                    if Some(*c) == chosen { ecad_model::palette::sheet::PAPER.warning } else { ecad_model::palette::sheet::PAPER.wire_end_attached };
                let at = xf.to_screen(ecad_canvas::geom::Vec2::new(a.x, a.y));
                painter.circle_stroke(at, r, egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(colour)));
            }
        }
        self.answer_conflicts(ask);
    }
}

/// A `conflicts` answer as a command line: for `device` only, and `aspect` only, when given.
fn answer(word: AnswerWord, device: Option<DeviceId>, aspect: Option<Aspect>) -> Option<String> {
    let p = ConflictsParams { answer: Some(word), devices: device.map(|c| Bounded(vec![c])), aspect };
    ecad_engine::commands::line::<Conflicts>(&p).ok()
}
