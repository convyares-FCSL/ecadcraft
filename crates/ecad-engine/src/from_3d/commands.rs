//! `panelfrom3dinfo` and `panelfrom3d`.

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::panel::checks::code;
use ecad_electrical::panel::drawing_file::DrawingFile;
use ecad_electrical::panel::exchange::enclosure_of;
use ecad_electrical::panel::from_3d::{Answer, Answers, Group, Line, Plan, Question, QuestionId, Thing, plan, reason, step};
use ecad_model::objects::panel::in_3d::{LeftOut, PART_VIEW_MEDIA};
use ecad_model::objects::underlay::{Asset, AssetHash};
use ecad_model::{EnclosureId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::look;
use crate::commands::in_any_page;
use crate::commands::input::Command;
use crate::images::commands::mend;
use crate::project::Project;

/// A thing on the panel and what is said of it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UpdateLine {
    pub of: Thing,
    pub said: String,
}

/// One question of an update from 3D.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UpdateQuestion {
    /// Its name: what an answer gives back.
    pub question: QuestionId,
    /// All it covers: the same change on the same part number is one question.
    pub covers: Vec<Thing>,
    pub group: Group,
    /// What differs, ECAD's value first.
    pub said: String,
    /// What the window has chosen unless the person chooses otherwise.
    pub preset: Answer,
}

/// Something in the 3D design that is not on the panel, or is drawn plainer than asked.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UpdateLeftOut {
    /// Its name in 3D, or its device's tag.
    pub name: String,
    pub why: String,
}

fn lines(of: &[Line]) -> Vec<UpdateLine> {
    of.iter().map(|l| UpdateLine { of: l.of, said: l.said.english() }).collect()
}

fn questions(of: &[Question]) -> Vec<UpdateQuestion> {
    let one = |q: &Question| UpdateQuestion { question: q.id, covers: q.of.clone(), group: q.group, said: q.said.english(), preset: q.preset };
    of.iter().map(one).collect()
}

fn left_out(of: &[LeftOut]) -> Vec<UpdateLeftOut> {
    of.iter().map(|l| UpdateLeftOut { name: l.name.to_string(), why: reason(l.why).as_text().unwrap_or_default().to_string() }).collect()
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

// ---------------------------------------------------------------------------------------------
// panelfrom3dinfo

/// Says what `panelfrom3d` would do to a panel (`{location | enclosure}`). Records nothing.
///
/// It reads the drawing the 3D program last sent for the panel, from this machine's folder for the 3D link.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct Panelfrom3dinfoParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
}

/// What an update from 3D would do.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Panelfrom3dinfoReply {
    pub enclosure: EnclosureId,
    /// The drawing's fingerprint: `panelfrom3d` takes answers for this one only.
    pub drawing: String,
    /// The program that made it.
    pub made_by: Option<String>,
    /// The panel took this drawing already.
    pub taken_already: bool,
    /// The enclosure has no panel layout page yet: the update adds it.
    pub adds_page: bool,
    /// What becomes as in 3D without a question.
    pub changes: Vec<UpdateLine>,
    /// What is drawn otherwise and is in no change; the update takes it, whatever is answered.
    pub pictures: Vec<UpdateLine>,
    pub questions: Vec<UpdateQuestion>,
    /// The places changed in ECAD only: they stay.
    pub stays: Vec<UpdateLine>,
    /// What 3D says that ECAD does not take.
    pub notes: Vec<UpdateLine>,
    /// What is in 3D and would not be on the panel, or would be drawn plainer.
    pub left_out: Vec<UpdateLeftOut>,
    pub message: String,
}
impl Reply for Panelfrom3dinfoReply {}

/// `panelfrom3dinfo`: what an update from 3D would do.
pub enum Panelfrom3dinfo {}
impl Request for Panelfrom3dinfo {
    const ID: &'static str = "panelfrom3dinfo";
    type Params = Panelfrom3dinfoParams;
    type Reply = Panelfrom3dinfoReply;
}

/// The enclosure's code, and `plan` in one sentence.
fn summary(p: &Project, plan: &Plan) -> (String, String) {
    let doc = p.ledger.document();
    let at = doc.enclosures().get(&plan.enclosure).map_or_else(String::new, |e| code(doc, e));
    let mut said = if plan.is_nothing_new() {
        format!("{at}: nothing new from 3D")
    } else {
        let pictures = count(plan.pictures.len(), "new picture", "new pictures");
        let pictures = if plan.pictures.is_empty() { String::new() } else { format!(", {pictures}") };
        format!("{at}: {}{pictures}, {}", count(plan.changes.len(), "change", "changes"), count(plan.questions.len(), "question", "questions"))
    };
    if !plan.left_out.is_empty() {
        said.push_str(&format!(", {} left out", plan.left_out.len()));
    }
    (at, said)
}

impl Command for Panelfrom3dinfo {
    fn run(params: Panelfrom3dinfoParams, s: &mut Session) -> Result<Panelfrom3dinfoReply, CmdError> {
        let r = in_any_page(s, |p, _| {
            let e = enclosure_of(p.ledger.document(), params.location.as_deref(), params.enclosure)?;
            let (file, plan) = look(p, e)?;
            Ok(Panelfrom3dinfoReply {
                enclosure: e,
                drawing: plan.drawing.0.hex(),
                made_by: file.made_by.as_ref().map(ToString::to_string),
                taken_already: plan.again,
                adds_page: plan.adds_page,
                changes: lines(&plan.changes),
                pictures: lines(&plan.pictures),
                questions: questions(&plan.questions),
                stays: lines(&plan.stays),
                notes: lines(&plan.notes),
                left_out: left_out(&plan.left_out),
                message: format!("{}.", summary(p, &plan).1),
            })
        })?;
        s.echo(r.message.clone());
        Ok(r)
    }
}

// ---------------------------------------------------------------------------------------------
// panelfrom3d

/// The answer to one question of an update from 3D.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UpdateAnswer {
    /// The question, as the reply that asked it names it.
    pub question: QuestionId,
    pub answer: Answer,
}

/// Updates a panel from its 3D design (`{location | enclosure, drawing?, answers?}`). One transaction.
///
/// It takes the drawing the 3D program last sent for the panel, from this machine's folder for the 3D link. When something needs an
/// answer (a changed size or part, a place both sides changed or no update has settled, a device gone from 3D) it records nothing and returns the
/// `questions` with the `drawing` they are of. The person decides; the second call gives that `drawing` and an answer to every question.
/// `panelfrom3dinfo` says the same without any chance of recording.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct Panelfrom3dParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
    /// The drawing the answers are for: the fingerprint the reply with the questions gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<String>,
    /// The answers, one for each question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<UpdateAnswer>,
}

/// What `panelfrom3d` did, or asks.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Panelfrom3dReply {
    pub enclosure: EnclosureId,
    /// The drawing's fingerprint: give it with the answers.
    pub drawing: String,
    /// Whether a step was recorded.
    pub changed: bool,
    /// What needs an answer first; nothing was recorded when there is any.
    pub questions: Vec<UpdateQuestion>,
    /// The panel layout page.
    pub page: Option<PageId>,
    /// What is in 3D and not on the panel, or drawn plainer than asked.
    pub left_out: Vec<UpdateLeftOut>,
    pub message: String,
}
impl Reply for Panelfrom3dReply {}

/// `panelfrom3d`: a panel as its 3D design has it.
pub enum Panelfrom3d {}
impl Request for Panelfrom3d {
    const ID: &'static str = "panelfrom3d";
    type Params = Panelfrom3dParams;
    type Reply = Panelfrom3dReply;
}

/// The answers given, for the questions of `plan`.
fn answers(plan: &Plan, params: &Panelfrom3dParams) -> Result<Answers, CmdError> {
    match params.drawing.as_deref().map(str::trim) {
        Some(d) if !d.eq_ignore_ascii_case(&plan.drawing.0.hex()) => {
            return Err(CmdError::refused(
                "The panel was sent again from 3D since these questions were asked. Look at the update again and answer that one.",
            ));
        }
        None if !params.answers.is_empty() => {
            return Err(CmdError::input("Give `drawing` with the answers: the fingerprint the questions came with."));
        }
        _ => {}
    }
    let mut out = Answers::new();
    for a in &params.answers {
        if out.insert(a.question, a.answer).is_some_and(|was| was != a.answer) {
            return Err(CmdError::input("One question has two answers."));
        }
    }
    let open: Vec<String> = plan.questions.iter().filter(|q| !out.contains_key(&q.id)).map(|q| q.said.english()).collect();
    if params.drawing.is_some() && !open.is_empty() {
        let first: Vec<&str> = open.iter().take(5).map(String::as_str).collect();
        let more = if open.len() > first.len() { format!("; and {} more", open.len() - first.len()) } else { String::new() };
        return Err(CmdError::refused(format!("Not answered yet: {}{more}. Nothing was changed.", first.join("; "))));
    }
    Ok(out)
}

/// Keep the part views of a step in the project: their bytes go into the file with it. Those the file has lost, which
/// [`mend`] puts back.
fn keep(p: &mut Project, views: std::collections::BTreeMap<AssetHash, String>) -> Vec<(AssetHash, Asset)> {
    let mut again = Vec::new();
    for (hash, text) in views {
        let Err(lost) = p.read_picture(&hash) else { continue };
        let asset = Asset { media: PART_VIEW_MEDIA.to_string(), bytes: text.into_bytes().into() };
        if lost == ecad_electrical::checks::images::Lost::Damaged {
            p.say_lost(&hash, lost);
        }
        if p.derived.inputs().lost_images.contains_key(&hash) {
            again.push((hash, asset.clone()));
        }
        p.ledger.keep_asset(hash, asset);
    }
    again
}

impl Command for Panelfrom3d {
    fn run(params: Panelfrom3dParams, s: &mut Session) -> Result<Panelfrom3dReply, CmdError> {
        in_any_page(s, |p, pg| {
            let e = enclosure_of(p.ledger.document(), params.location.as_deref(), params.enclosure)?;
            let named =
                |f: &DrawingFile| f.enclosure.id == e && params.drawing.as_deref().is_some_and(|d| d.trim().eq_ignore_ascii_case(&f.fingerprint.0));
            let (file, plan) = match p.storage.from_3d.drawing.take().filter(|f| named(f)) {
                Some(file) => {
                    let plan = plan(p.ledger.document(), p.id, e, &file)?;
                    (file, plan)
                }
                None => look(p, e)?,
            };
            let answers = answers(&plan, &params)?;
            let (at, summary) = summary(p, &plan);
            let page = |p: &Project| ecad_electrical::panel::page_of(p.ledger.document(), e);
            let reply = |changed: bool, questions: Vec<UpdateQuestion>, page: Option<PageId>, message: String| Panelfrom3dReply {
                enclosure: e,
                drawing: plan.drawing.0.hex(),
                changed,
                questions,
                page,
                left_out: left_out(&plan.left_out),
                message,
            };
            if params.drawing.is_none() && !plan.questions.is_empty() {
                let message = format!("{summary}. Nothing was changed: answer the questions first.");
                pg.echo(message.clone());
                return Ok(reply(false, questions(&plan.questions), page(p), message));
            }
            // The ids taken are given back when the step is refused.
            let mut ids = p.ids.clone();
            let done = step(p.ledger.document(), &mut ids, p.id, e, &file, &answers, Some(p.reports_with_pages()))?;
            let changed = !done.ops.is_empty();
            let lost = keep(p, done.views);
            if changed {
                p.apply_edit(pg, Panelfrom3d::ID, &done.label, done.ops)?;
                p.ids = ids;
            }
            mend(p, pg, &lost);
            if changed {
                p.write_bytes_now(pg);
            }
            let page = page(p);
            if let Some(page) = page {
                p.pages.entry(page).or_default();
            }
            let message = format!("{at}: {}.", done.said.english());
            p.storage.from_3d.said = Some(done.said);
            pg.echo(message.clone());
            Ok(reply(changed, Vec::new(), page, message))
        })
    }
}
