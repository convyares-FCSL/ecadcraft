//! Number wires, Fix and Free, and Take numbers off: what the ribbon, a wire's wheel and Ctrl+Space do with the wires picked,
//! on the page shown or in the Wires table. The bottom bar says what was done. Renumber all is the Renumber dialog's
//! ([`crate::devices::renumber_dialog`]).

use std::collections::BTreeSet;

use ecad_electrical::wires::commands::nets::{Fixwirenumbers, FixwirenumbersParams, Renumberwires, RenumberwiresParams};
use ecad_electrical::wires::commands::wires::{self as rules, Numbers};
use ecad_engine::pointer::kind::Target;
use ecad_model::{PageId, WireId};
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Segmented};
use eframe::egui;

use crate::AppError;
use crate::commands::actions::WireRun;
use crate::shell::app::App;
use crate::shell::{ListsView, Workspace};

/// The Take numbers off dialog's window id.
const TAKE_OFF: &str = "ecad.take_numbers_off";

/// Whose numbers come off.
#[derive(Debug, Clone, PartialEq)]
enum Whose {
    Picked(BTreeSet<WireId>),
    Page(PageId),
    Project,
}

/// The Take numbers off dialog: whose numbers, and how many each choice has.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeOff {
    choices: Vec<(Whose, Numbers)>,
    chosen: usize,
}

/// What its footer asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    /// Take the numbers off, the fixed ones too when true.
    Take(bool),
    Cancel,
}

impl TakeOff {
    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let title = tr!("commands.actions.take_numbers_off");
        let n = self.choices.get(self.chosen).map(|c| c.1).unwrap_or_default();
        let shown = Dialog::new(egui::Id::unique(TAKE_OFF), title, TAKE_OFF).small().show(
            ctx,
            |ui| {
                let names: Vec<String> = self
                    .choices
                    .iter()
                    .map(|(w, _)| match w {
                        Whose::Picked(_) => tr!("wires.numbers.picked_wires").to_string(),
                        Whose::Page(_) => tr!("wires.numbers.this_page").to_string(),
                        Whose::Project => tr!("reports.labels.whole_project").to_string(),
                    })
                    .collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                Segmented::new(&mut self.chosen, &names).name("ecad.take_numbers_off.whose").show(ui);
                prim::body(ui, &tr!("wires.numbers.n_automatic", n = n.automatic), false);
                prim::body(ui, &tr!("wires.numbers.n_fixed", n = n.fixed), false);
            },
            |ui| {
                // Laid right to left: the primary first.
                let none = (n.automatic == 0).then_some(tr!("wires.numbers.no_automatic_number"));
                let take = action(ui, &tr!("wires.numbers.take_n_off", n = n.automatic), Kind::Primary, "ecad.take_numbers_off.automatic", none);
                let all = (n.fixed > 0).then(|| {
                    let words = tr!("wires.numbers.fixed_ones_too", n = n.automatic + n.fixed);
                    action(ui, &words, Kind::Secondary, "ecad.take_numbers_off.fixed_too", None).clicked()
                });
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.take_numbers_off.cancel", None);
                if take.clicked() {
                    Some(Out::Take(false))
                } else if all == Some(true) {
                    Some(Out::Take(true))
                } else {
                    cancel.clicked().then_some(Out::Cancel)
                }
            },
        );
        shown.footer.or(shown.closed.then_some(Out::Cancel))
    }
}

impl App {
    /// The wires picked: the Wires table's rows in Wiring, else the lines and numbers selected on the page shown.
    pub fn picked_wires(&mut self) -> BTreeSet<WireId> {
        if self.shell.state.workspace == Workspace::Wiring {
            let wires = self.dialogs.reports.as_ref().filter(|_| self.shell.lists == ListsView::Wires);
            return wires.map(|r| r.wires.picked().into_iter().collect()).unwrap_or_default();
        }
        let (Some(p), Ok(state)) = (self.project.clone(), self.cad.session.state()) else { return BTreeSet::new() };
        let (uid, handles) = (state.uid, state.selection.clone());
        p.read(&mut self.cad.session, |p, _| {
            p.page_of(uid).map(|page| ecad_engine::properties::props::selected_wires(p, page, &handles)).unwrap_or_default()
        })
        .unwrap_or_default()
    }

    /// Number the wires that have no number: those picked, else the project's; or the page's.
    ///
    /// # Errors
    /// No page is shown, or the command's refusal.
    pub(crate) fn number_wires(&mut self, run: WireRun) -> Result<(), AppError> {
        let (wires, page) = match run {
            WireRun::Unnumbered => (Some(self.picked_wires()).filter(|w| !w.is_empty()), None),
            WireRun::Page => (None, Some(self.panel.active.ok_or_else(|| AppError::refused(tr!("wires.numbers.open_a_page_first")))?)),
        };
        let picked = wires.is_some();
        let params = RenumberwiresParams { wires: wires.map(|w| w.into_iter().collect()), page, ..RenumberwiresParams::default() };
        let done = self.call::<Renumberwires>(params).map_err(AppError::from)?;
        let mut said = match (done.wires, picked, page) {
            (0, true, _) => tr!("wires.numbers.picked_have_theirs").to_string(),
            (0, _, Some(_)) => tr!("wires.numbers.page_has_its").to_string(),
            (0, ..) => tr!("wires.numbers.project_has_its").to_string(),
            (n, ..) => tr!("wires.numbers.numbered_n_wires", n = n),
        };
        if done.wires > 0 && done.fixed_kept > 0 {
            said = format!("{said} {}", tr!("wires.numbers.n_fixed_kept", n = done.fixed_kept));
        }
        self.ribbon.said = Some(said);
        Ok(())
    }

    /// Fix the numbers of the wire the wheel opened on, or of those picked, so that renumbering leaves them alone; or free them.
    ///
    /// # Errors
    /// No wire is picked, or the command's refusal.
    pub(crate) fn fix_wires(&mut self, fixed: bool, target: Option<&Target>) -> Result<(), AppError> {
        let wires: BTreeSet<WireId> = match target.filter(|t| t.pointed).and_then(|t| t.conductor) {
            Some(w) => [w].into(),
            None => self.picked_wires(),
        };
        if wires.is_empty() {
            return Err(AppError::refused(tr!("wires.numbers.pick_wires_first")));
        }
        let done = self.call::<Fixwirenumbers>(FixwirenumbersParams { wires: wires.into_iter().collect(), fixed }).map_err(AppError::from)?;
        self.ribbon.said = Some(match (done.numbers, fixed) {
            (0, true) => tr!("wires.numbers.nothing_to_fix").to_string(),
            (0, false) => tr!("wires.numbers.nothing_to_free").to_string(),
            (n, true) => tr!("wires.numbers.fixed_n", n = n),
            (n, false) => tr!("wires.numbers.freed_n", n = n),
        });
        Ok(())
    }

    /// Open Take numbers off, on the wires picked if any are.
    ///
    /// # Errors
    /// No project is open, or it numbers wires as they are drawn.
    pub(crate) fn ask_take_off(&mut self) -> Result<(), AppError> {
        let picked = self.picked_wires();
        // The Wires table lists the project's wires, not a page's.
        let page = self.panel.active.filter(|_| self.shell.state.workspace != Workspace::Wiring);
        let p = self.project.clone().ok_or_else(|| AppError::refused(tr!("shell.ribbon.open_a_project")))?;
        let (at_once, choices) = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let whose = [(!picked.is_empty()).then_some(Whose::Picked(picked)), page.map(Whose::Page), Some(Whose::Project)];
            let count = |w: &Whose| match w {
                Whose::Picked(wires) => rules::numbers(doc, Some(wires)),
                Whose::Page(page) => rules::numbers(doc, Some(&rules::wires_on(doc, *page))),
                Whose::Project => rules::numbers(doc, None),
            };
            (rules::numbers_at_once(doc), whose.into_iter().flatten().map(|w| (w.clone(), count(&w))).collect())
        })?;
        if at_once {
            return Err(AppError::refused(tr!("wires.numbers.numbered_at_once")));
        }
        self.dialogs.take_off = Some(TakeOff { choices, chosen: 0 });
        Ok(())
    }

    /// The Take numbers off dialog, per frame.
    pub(crate) fn take_off_window(&mut self, ctx: &egui::Context) {
        let Some(out) = self.dialogs.take_off.as_mut().and_then(|d| d.show(ctx)) else { return };
        let Some(d) = self.dialogs.take_off.take() else { return };
        let (Out::Take(fixed), Some((whose, _))) = (out, d.choices.into_iter().nth(d.chosen)) else { return };
        let (wires, page) = match whose {
            Whose::Picked(w) => (Some(w.into_iter().collect()), None),
            Whose::Page(p) => (None, Some(p)),
            Whose::Project => (None, None),
        };
        let params = RenumberwiresParams { wires, page, take_off: Some(true), clear_fixed: fixed.then_some(true), ..RenumberwiresParams::default() };
        self.ribbon.said = Some(match self.call::<Renumberwires>(params) {
            Ok(done) => {
                let said = tr!("wires.numbers.taken_off_n_wires", n = done.wires);
                match done.fixed_kept {
                    0 => said,
                    n => format!("{said} {}", tr!("wires.numbers.n_fixed_kept", n = n)),
                }
            }
            Err(e) => e.to_string(),
        });
    }
}
