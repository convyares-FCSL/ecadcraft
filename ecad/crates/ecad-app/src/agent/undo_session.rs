//! Undo session: the person takes back an agent session's steps with
//! one click.
//!
//! # Semantics
//! - Recorded as the **person's** action: ordinary undo transactions by `user`, one per step
//!   (the step mapping of `u`, `undomerge`, `undoissue`, a `redo` for an undo). No new op.
//! - Only the branch shown: the session's steps still on its undo stack, newest first.
//! - When every step from the top down to the session's oldest is the session's, they are taken
//!   back at once. When the person (or anyone else) recorded steps among or after them, a dialog
//!   ([`Confirm`]) names them and offers **Undo all**, **Undo the agent's steps after my last one**
//!   (when there are any) and **Cancel**.
//! - A step that fails stops the run and says where.
//!
//! - **Undo to here** (`agentsession {"do":"undo","from":57}`): the same plan, cut at change 57
//!   (it and every step above it on the branch shown), with the same dialog when the person's
//!   steps lie among them. ECAD's undo is a stack, so later changes go back too.
//!
//! Excluded: steps on other branches (said, not touched), and taking back one change while keeping
//! later ones (it would need a new op).

use crate::AppError;
use cadcraft_ui_egui::i18n;
use ecad_engine::ProjectHandle;
use ecad_engine::agent::gate::{self, OwnedSteps};
use eframe::egui;
use serde_json::json;

use crate::shell::app::App;

/// The confirmation's element names.
pub const CONFIRM: &str = "agent.undo.confirm";
pub const ALL: &str = "agent.undo.all";
pub const AFTER: &str = "agent.undo.after";
pub const CANCEL: &str = "agent.undo.cancel";
/// The confirmation's title.
pub const TITLE: &str = "Undo agent session";
/// Said when the session's steps are no longer known here (another project is open, or the
/// session was forgotten): History still has every step.
pub const GONE: &str = "This agent session's steps are not in the project open now; undo them in History.";
/// Most of the person's steps named in the confirmation.
const MAX_NAMED: usize = 8;

/// One step to take back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub seq: u64,
    pub label: String,
    /// The command that takes it back.
    pub command: &'static str,
    /// The agent session recorded it.
    pub agent: bool,
}

/// What Undo session would do on the branch shown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// From the top of the undo stack down to the session's oldest step still on it, newest first.
    pub steps: Vec<Step>,
    /// The session's steps on top of the person's newest one (the "after my last one" choice).
    pub after: usize,
    /// The session's steps not on this branch's undo stack and not undone (another branch).
    pub elsewhere: usize,
}

impl Plan {
    /// The person's (or anyone else's) steps among the session's.
    pub fn others(&self) -> Vec<&Step> {
        self.steps.iter().filter(|s| !s.agent).collect()
    }
}

/// The open confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub plan: Plan,
}

impl Confirm {
    /// The dialog's text.
    pub fn text(&self) -> String {
        let others = self.plan.others();
        let mut named: Vec<String> = others.iter().take(MAX_NAMED).map(|s| format!("#{} {}", s.seq, s.label)).collect();
        if others.len() > MAX_NAMED {
            named.push(i18n::format("and {others} more", &[("others", (others.len() - MAX_NAMED).to_string())]));
        }
        let mine = if others.len() == 1 {
            i18n::t("1 of your own steps comes").to_string()
        } else {
            i18n::format("{count} of your own steps come", &[("count", others.len().to_string())])
        };
        i18n::format(
            "{mine} after the agent's: {named}. Undoing the agent's session also undoes them.",
            &[("mine", mine.to_string()), ("named", named.join(", ").to_string())],
        )
    }
}

/// The plan for `owned` on the branch shown.
pub fn plan(s: &mut ecad_engine::cad::Session, p: &ProjectHandle, owned: &OwnedSteps) -> Result<Plan, AppError> {
    p.read(s, |p, _| {
        let stack = p.ledger.undo_stack();
        let log = p.ledger.log();
        let deepest = stack.iter().position(|(_, id)| owned.contains(id));
        let Some(deepest) = deepest else {
            let on_log: usize = log.iter().filter(|t| owned.contains(&t.id)).count();
            return Plan { steps: Vec::new(), after: 0, elsewhere: owned.len().saturating_sub(on_log) };
        };
        let tx = |seq: u64| log.binary_search_by_key(&seq, |t| t.seq).ok().and_then(|i| log.get(i));
        let steps: Vec<Step> = stack
            .get(deepest..)
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|(seq, id)| {
                let t = tx(*seq);
                Step {
                    seq: *seq,
                    label: t.map(|t| t.label.to_string()).unwrap_or_default(),
                    command: t.map_or("u", gate::undo_step_for),
                    agent: owned.contains(id),
                }
            })
            .collect();
        let after = steps.iter().take_while(|s| s.agent).count();
        let on_log: usize = log.iter().filter(|t| owned.contains(&t.id)).count();
        Plan { steps, after, elsewhere: owned.len().saturating_sub(on_log) }
    })
    .map_err(AppError::from)
}

/// `plan` cut at change `from` (it and every step above it); unchanged for `None`.
pub(crate) fn cut(mut plan: Plan, from: Option<u64>) -> Plan {
    if let Some(from) = from {
        plan.steps.retain(|s| s.seq >= from);
        plan.after = plan.steps.iter().take_while(|s| s.agent).count();
        plan.elsewhere = 0;
    }
    plan
}

impl App {
    /// **Undo session** (`from`: `None`), or **Undo to here** back to and including change `from`.
    pub(crate) fn agent_undo_session(&mut self, from: Option<u64>) {
        let Some(session) = self.agent.view.as_ref().map(|v| v.session.clone()) else { return };
        let Some(p) = self.project.clone() else { return };
        if self.cad.session.running.is_some() {
            return;
        }
        let Some(owned) = self.agent.owned_here(&session, self.seen.project_serial) else {
            let why = i18n::t(GONE).to_string();
            self.agent.say = Some(why.clone());
            self.cad.session.echo(why);
            return;
        };
        let plan = match plan(&mut self.cad.session, &p, &owned) {
            Ok(pl) => cut(pl, from),
            Err(e) => {
                self.cad.session.echo(i18n::format("Undo session: the project could not be read ({e}).", &[("e", e.to_string())]));
                return;
            }
        };
        if plan.elsewhere > 0 {
            self.cad.session.echo(i18n::format(
                "{elsewhere} agent steps are on another branch; switch to it to undo them.",
                &[("elsewhere", plan.elsewhere.to_string())],
            ));
        }
        if plan.steps.is_empty() {
            return;
        }
        if plan.others().is_empty() {
            let n = plan.steps.len();
            self.agent_undo_steps(&plan, n);
        } else {
            self.agent.undo_confirm = Some(Confirm { plan });
        }
    }

    /// Take back the first `n` steps of `plan` (newest first), as the person.
    pub(crate) fn agent_undo_steps(&mut self, plan: &Plan, n: usize) {
        let Some(p) = self.project.clone() else { return };
        // The person clicked it: the author is the person (checked, as at every frame).
        let _ = gate::restore_user(&mut self.cad.session, &p);
        let steps: Vec<&Step> = plan.steps.iter().take(n).collect();
        for (done, st) in steps.iter().enumerate() {
            if let Err(e) = self.cad.session.execute(st.command, &json!({})) {
                let after = steps.get(done).map_or(0, |s| s.seq.saturating_sub(1));
                self.cad.session.echo(i18n::format(
                    "Stopped after {done} of {count}: {e}. The project is as after #{after}.",
                    &[("done", done.to_string()), ("count", steps.len().to_string()), ("e", e.to_string()), ("after", after.to_string())],
                ));
                self.agent_after_undo();
                return;
            }
        }
        let agent_steps = steps.iter().filter(|s| s.agent).count();
        let (lo, hi) = (steps.last().map_or(0, |s| s.seq), steps.first().map_or(0, |s| s.seq));
        let range = if lo == hi { format!("#{lo}") } else { format!("#{lo}–#{hi}") };
        let what = if agent_steps == steps.len() {
            i18n::format("Undid {agent_steps} agent steps ({range}).", &[("agent_steps", agent_steps.to_string()), ("range", range.to_string())])
        } else {
            i18n::format(
                "Undid {count} steps ({range}): {agent_steps} by the agent, {agent_steps2} of your own.",
                &[
                    ("count", steps.len().to_string()),
                    ("range", range.to_string()),
                    ("agent_steps", agent_steps.to_string()),
                    ("agent_steps2", (steps.len() - agent_steps).to_string()),
                ],
            )
        };
        self.agent.say = Some(what.clone());
        self.cad.session.echo(what);
        self.agent_after_undo();
    }

    fn agent_after_undo(&mut self) {
        self.agent_rows();
    }

    /// The Undo agent session dialog, while open.
    pub(crate) fn agent_undo_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.agent.undo_confirm.clone() else { return };
        let mut choice: Option<Option<usize>> = None;
        egui::Modal::new(egui::Id::unique(CONFIRM)).show(ctx, |ui| {
            ui.set_width(480.0);
            let t = ui.label(egui::RichText::new(TITLE).strong());
            t.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, CONFIRM));
            ui.label(c.text());
            ui.horizontal(|ui| {
                let all = ui.button(i18n::format("Undo all {count}", &[("count", c.plan.steps.len().to_string())]));
                all.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ALL));
                if all.clicked() {
                    choice = Some(Some(c.plan.steps.len()));
                }
                if c.plan.after > 0 {
                    let after = ui.button(i18n::format("Undo the agent's steps after my last one ({after})", &[("after", c.plan.after.to_string())]));
                    after.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, AFTER));
                    if after.clicked() {
                        choice = Some(Some(c.plan.after));
                    }
                }
                let cancel = ui.button(i18n::t("Cancel"));
                cancel.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CANCEL));
                if cancel.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    choice = Some(None);
                }
            });
        });
        if let Some(n) = choice {
            self.agent.undo_confirm = None;
            if let Some(n) = n {
                self.agent_undo_steps(&c.plan, n);
            }
        }
    }

    /// Answer the open confirmation as its buttons do: `Some(n)` undoes the first `n` steps,
    /// `None` cancels (tests and the UI shell).
    pub fn agent_undo_answer(&mut self, n: Option<usize>) {
        let Some(c) = self.agent.undo_confirm.take() else { return };
        if let Some(n) = n {
            self.agent_undo_steps(&c.plan, n.min(c.plan.steps.len()));
        }
    }
}
