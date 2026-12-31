//! The questions of an update from 3D, in one dialog: what differs with both values, each with its preset chosen, and, folded, what is
//! taken without a question, what ECAD keeps and what is left out. **Update** takes the answers; **Cancel** changes nothing.
//!
//! Excludes the looks at the drawing and the recording ([`super::update_from_3d`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_electrical::panel::drawing_file::DrawingFile;
use ecad_electrical::panel::from_3d::{Answer, Group, Line, Plan, Question, QuestionId, reason};
use ecad_engine::from_3d::commands::UpdateAnswer;
use ecad_engine::underlay::exchange_folder::DrawingsNow;
use ecad_model::EnclosureId;
use ecad_model::objects::panel::in_3d::LeftOut;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Segmented};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, RichText};

/// The dialog's stable id, and those of its buttons; an answer's is [`ANSWER`]`.<its place in the list>.<its words>`.
pub const DIALOG: &str = "ecad.update_3d";
pub const UPDATE: &str = "ecad.update_3d.update";
pub const CANCEL: &str = "ecad.update_3d.cancel";
pub const ANSWER: &str = "ecad.update_3d.answer";

const WIDTH: f32 = 760.0;
/// The room the two answers take beside a question.
const ANSWERS_W: f32 = 210.0;
const ANSWERS_H: f32 = 28.0;
/// The room the page leaves above and below the list, for the dialog's title, notes and buttons.
const AROUND_LIST: f32 = 300.0;
const LIST_H: f32 = 460.0;

/// What the person did in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Out {
    Update,
    Cancel,
}

/// Whether a new look asks what was asked before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    TheSame,
    Otherwise,
}

/// The questions of one drawing, and the answers so far.
#[derive(Debug)]
pub(crate) struct Questions {
    /// The enclosure's code.
    pub(crate) code: String,
    /// The project's change count they were asked at.
    pub(crate) at: u64,
    /// The drawing files in the folder when a newer drawing was last looked for.
    pub(crate) files: DrawingsNow,
    pub(crate) error: Option<String>,
    /// Why the list was made again.
    note: Option<&'static str>,
    file: Arc<DrawingFile>,
    plan: Plan,
    answers: BTreeMap<QuestionId, Answer>,
}

impl Questions {
    pub(crate) fn new(code: String, at: u64, file: Arc<DrawingFile>, plan: Plan) -> Self {
        let answers = plan.questions.iter().map(|q| (q.id, q.preset)).collect();
        Self { code, at, files: DrawingsNow::default(), error: None, note: None, file, plan, answers }
    }

    pub(crate) fn enclosure(&self) -> EnclosureId {
        self.plan.enclosure
    }

    /// The fingerprint of the drawing they are of.
    pub(crate) fn drawing(&self) -> &str {
        &self.file.fingerprint.0
    }

    pub(crate) fn answers(&self) -> Vec<UpdateAnswer> {
        self.answers.iter().map(|(question, answer)| UpdateAnswer { question: *question, answer: *answer }).collect()
    }

    /// Take what a new look found. An answer given stays where the same is asked.
    pub(crate) fn renew(&mut self, at: u64, file: Arc<DrawingFile>, plan: Plan) -> Asked {
        self.error = None;
        let newer = plan.drawing != self.plan.drawing;
        let asked = if newer || plan.questions != self.plan.questions { Asked::Otherwise } else { Asked::TheSame };
        if asked == Asked::Otherwise {
            self.note = Some(if newer { tr!("panels.update_3d.sent_again") } else { tr!("panels.update_3d.project_changed") });
            let kept = |q: &Question| self.plan.questions.iter().any(|was| was == q).then(|| self.answers.get(&q.id).copied()).flatten();
            self.answers = plan.questions.iter().map(|q| (q.id, kept(q).unwrap_or(q.preset))).collect();
        }
        (self.at, self.file, self.plan) = (at, file, plan);
        asked
    }

    /// Draw it. While a look runs (`looking`), **Update** waits for it.
    pub(crate) fn show(&mut self, ctx: &egui::Context, looking: bool, writable: bool) -> Option<Out> {
        let title = tr!("panels.update_3d.title", code = self.code.clone());
        let blocked = if !writable {
            Some(crate::text::label(crate::commands::actions::READ_ONLY))
        } else {
            looking.then_some(tr!("panels.update_3d.state_looking"))
        };
        let list_h = (ctx.content_rect().height() - AROUND_LIST).clamp(120.0, LIST_H);
        let width = WIDTH.min(ctx.content_rect().width() - 2.0 * space::XXL);
        let shown = Dialog::new(egui::Id::unique(DIALOG), &title, DIALOG).width(width).show(
            ctx,
            |ui| self.body(ui, list_h),
            |ui| {
                // Laid right to left: the primary first.
                let update = action(ui, tr!("history.merge_dialog.update"), Kind::Primary, UPDATE, blocked).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (update, cancel)
            },
        );
        match shown.footer {
            (true, _) => Some(Out::Update),
            (_, true) => Some(Out::Cancel),
            _ => shown.closed.then_some(Out::Cancel),
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, list_h: f32) {
        let s = ecad_widgets::SHELL;
        ui.spacing_mut().item_spacing.y = space::S;
        let intro = if self.plan.questions.is_empty() { tr!("panels.update_3d.nothing_to_ask") } else { tr!("panels.update_3d.intro") };
        text(ui, intro, ui_type::BODY, s.text_2);
        if let Some(note) = self.note {
            ecad_widgets::live::announce_new(ui.ctx(), DIALOG, note);
            text(ui, note, ui_type::BODY_EMPHASIS, s.warning);
        }
        if let Some(e) = &self.error {
            ecad_widgets::live::announce_new(ui.ctx(), DIALOG, e);
            text(ui, e, ui_type::BODY, s.error);
        }
        ui.add_space(space::S);
        egui::ScrollArea::vertical().id_salt("ecad.update_3d.list").max_height(list_h).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for group in [Group::ToAccept, Group::BothSides, Group::Elsewhere, Group::GoneFrom3d] {
                self.group(ui, group);
            }
            let left_out = self.plan.left_out.iter().map(left_out_words).collect();
            told(ui, "taken", tr!("panels.update_3d.taken", n = self.plan.changes.len() as u64), said(&self.plan.changes));
            told(ui, "pictures", tr!("panels.update_3d.pictures", n = self.plan.pictures.len() as u64), said(&self.plan.pictures));
            told(ui, "stays", tr!("panels.update_3d.stays", n = self.plan.stays.len() as u64), said(&self.plan.stays));
            told(ui, "left_out", tr!("panels.update_3d.left_out", n = self.plan.left_out.len() as u64), left_out);
            told(ui, "notes", tr!("checks.count.notes", n = self.plan.notes.len() as u64), said(&self.plan.notes));
        });
    }

    fn group(&mut self, ui: &mut egui::Ui, group: Group) {
        let s = ecad_widgets::SHELL;
        let asked: Vec<(usize, &Question)> = self.plan.questions.iter().enumerate().filter(|(_, q)| q.group == group).collect();
        if asked.is_empty() {
            return;
        }
        let (title, means) = match group {
            Group::ToAccept => (tr!("panels.update_3d.to_accept"), tr!("panels.update_3d.to_accept_means")),
            Group::BothSides => (tr!("panels.update_3d.both_sides"), tr!("panels.update_3d.both_sides_means")),
            Group::Elsewhere => (tr!("panels.update_3d.elsewhere"), tr!("panels.update_3d.elsewhere_means")),
            Group::GoneFrom3d => (tr!("panels.update_3d.gone"), tr!("panels.update_3d.gone_means")),
        };
        let words = match group {
            Group::GoneFrom3d => [tr!("library.details.keep"), tr!("panels.update_3d.take_off")],
            Group::ToAccept | Group::BothSides | Group::Elsewhere => [tr!("panels.update_3d.as_ecad"), tr!("panels.update_3d.as_3d")],
        };
        text(ui, title, ui_type::BODY_EMPHASIS, s.text);
        text(ui, means, ui_type::SMALL, s.text_2);
        if asked.len() > 1 {
            ui.horizontal(|ui| {
                text(ui, tr!("panels.update_3d.all"), ui_type::SMALL, s.text_2);
                for (word, answer) in words.iter().zip([Answer::Ecad, Answer::In3d]) {
                    if ui.add(prim::Button::new(word).kind(Kind::Quiet).small()).clicked() {
                        self.answers.extend(asked.iter().map(|(_, q)| (q.id, answer)));
                    }
                }
            });
        }
        for (n, q) in asked {
            let room = (ui.available_width() - ANSWERS_W - space::L).max(0.0);
            ui.horizontal(|ui| {
                // Level with the answers; a longer question wraps.
                ui.allocate_ui_with_layout(egui::vec2(room, ANSWERS_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_width(room);
                    text(ui, &crate::text::said(&q.said), ui_type::BODY, s.text);
                });
                let answer = self.answers.entry(q.id).or_insert(q.preset);
                let mut at = usize::from(*answer == Answer::In3d);
                ui.allocate_ui(egui::vec2(ANSWERS_W, ANSWERS_H), |ui| {
                    Segmented::new(&mut at, &words).name(&format!("{ANSWER}.{n}")).fill_width().show(ui);
                });
                *answer = if at == 1 { Answer::In3d } else { Answer::Ecad };
            });
        }
        ui.add_space(space::M);
    }
}

/// `Earth bar (no device assigned)`.
pub(crate) fn left_out_words(l: &LeftOut) -> String {
    let said = ecad_electrical::checks::Sentence::new("{name} ({why})").with("name", l.name.as_str()).with("why", reason(l.why));
    crate::text::said(&said)
}

fn said(lines: &[Line]) -> Vec<String> {
    lines.iter().map(|l| crate::text::said(&l.said)).collect()
}

/// Lines nothing is asked about, folded under how many there are.
fn told(ui: &mut egui::Ui, id: &str, title: String, lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    let s = ecad_widgets::SHELL;
    egui::CollapsingHeader::new(RichText::new(title).font(crate::shell::bar::font(ui, ui_type::BODY))).id_salt(("ecad.update_3d", id)).show(
        ui,
        |ui| {
            for line in lines {
                text(ui, &line, ui_type::SMALL, s.text_2);
            }
        },
    );
}

fn text(ui: &mut egui::Ui, words: &str, style: ui_type::TypeStyle, ink: ecad_model::palette::Color) {
    ui.add(egui::Label::new(RichText::new(words).font(crate::shell::bar::font(ui, style)).color(ecad_widgets::color(ink))).wrap());
}
