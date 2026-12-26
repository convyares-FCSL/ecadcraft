//! The cable manager's actions in the app: the Checks fixes of
//! `cable-not-drawn`, `cable-end-off-plan`, `no-gland` and `cable-bad-value`.
//!
//! The app is thin: every write is a command (`cableedit`, `cableremove`); this module only picks
//! the command and its parameters, and moves the view.

use ecad_electrical::cables::commands::cables::{Cableedit, CableeditParams, CablenewParams, Cableremove, CableremoveParams, EndParams};
use ecad_electrical::cables::{self, Side};
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::locations::designations::Aspect;
use ecad_text_macros::tr;
use {ecad_electrical::checks::Check, ecad_electrical::checks::Fix, ecad_electrical::checks::Kind, ecad_electrical::checks::Object};

/// **Assign in the drawing…** (the `cable-not-drawn` fix's first button).
pub(crate) const ASSIGN_IN_DRAWING: &str = "Assign in the drawing\u{2026}";
/// **Use the drawing** (the `cable-end-off-plan` fix's first button).
pub(crate) const USE_THE_DRAWING: &str = "Use the drawing";
/// **Go to** that end.
pub(crate) const GO_TO_END: &str = "Go to";
/// **Set gland** (the `no-gland` fix).
pub(crate) const SET_GLAND: &str = "Set gland";

/// The two buttons of a cable fix, when it has two.
pub(crate) fn pair(f: Fix) -> Option<[&'static str; 2]> {
    match f {
        Fix::AssignCable(_) => Some([crate::text::label(ASSIGN_IN_DRAWING), crate::text::label(crate::checks::panel::REMOVE)]),
        Fix::UseDrawing(..) => Some([crate::text::label(USE_THE_DRAWING), crate::text::label(GO_TO_END)]),
        _ => None,
    }
}

/// The button name of a cable fix with one button.
pub(crate) fn single(f: Fix) -> &'static str {
    match f {
        Fix::ShowCableField(_, cables::CableField::Gland(_)) => crate::text::label(SET_GLAND),
        _ => tr!("checks.panel.show_2"),
    }
}

impl crate::shell::app::App {
    /// Button `k` of a cable fix.
    pub(crate) fn cable_fix(&mut self, f: Fix, k: usize) {
        match (f, k) {
            (Fix::AssignCable(cable), 0) => self.assign_in_drawing(cable),
            (Fix::AssignCable(cable), _) => {
                let _ = self.call::<Cableremove>(CableremoveParams { cable: cable.hex() });
            }
            (Fix::UseDrawing(cable, side), 0) => {
                let Some(p) = self.project.clone() else { return };
                // That end's plan becomes its drawn location and function (one `cableedit`).
                let drawn = p.read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    cables::off_plan(doc, cable).into_iter().find(|o| o.side == side).map(|o| o.drawn)
                });
                let Ok(Some(end)) = drawn else { return };
                let text = |v: Option<&String>| v.map(|v| Some(TextOrNumber::Text(v.clone())));
                let plan =
                    EndParams { location: text(end.locations.iter().next()), function: text(end.functions.iter().next()), ..EndParams::default() };
                let mut set = CablenewParams::default();
                *set.end_mut(side) = Some(plan);
                let _ = self.call::<Cableedit>(CableeditParams { cable: cable.hex(), set: Some(set), swap_ends: false });
            }
            (Fix::UseDrawing(cable, _), _) => {
                let Some(p) = self.project.clone() else { return };
                let at = p.read(&mut self.cad.session, |p, _| {
                    ecad_model::naming::numbering::rep_anchor(p.ledger.document(), ecad_model::Subject::Cable(cable))
                });
                let (page, at) = at.ok().flatten().map_or((None, None), |(p, a)| (Some(p), Some(a)));
                let check = Check {
                    kind: Kind::CableEndOffPlan,
                    page,
                    at,
                    object: Object::Cable(cable),
                    said: ecad_electrical::checks::Sentence::none(),
                    fix: None,
                };
                self.panel_action(crate::pages::project_panel::Action::GotoCheck(Box::new(check)));
            }
            (Fix::ShowCableField(cable, _), _) => self.show_rating(ecad_electrical::circuits::RatedSubject::Cable(cable)),
            _ => {}
        }
    }

    /// **Assign** for `cable`: Draw, on the first schematic page whose location matches its planned cabinet
    /// end (never a panel layout or a report page, which carry a location too), else Draw's own page, with the
    /// slash tool started and the cable picked.
    pub fn assign_in_drawing(&mut self, cable: ecad_model::CableId) {
        let Some(p) = self.project.clone() else { return };
        let page = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let plan = cables::planned(doc, cable, Side::From, Aspect::Location)?;
            doc.page_order().iter().copied().find(|pg| {
                let Some(x) = doc.pages().get(pg).filter(|x| matches!(x.kind, ecad_model::PageKind::Schematic)) else { return false };
                if ecad_electrical::styles::page::type_of(doc, *pg) == ecad_model::StyleRef::Builtin(ecad_electrical::styles::page::REPORT.into()) {
                    return false;
                }
                let key = ecad_electrical::locations::designations::page_key(x, Aspect::Location);
                ecad_electrical::locations::designations::shown(doc, Aspect::Location, key.as_deref()).is_some_and(|c| c.eq_ignore_ascii_case(&plan))
            })
        });
        match page {
            Ok(Some(page)) => {
                let _ = self.show_page(page);
                self.set_workspace(crate::shell::Workspace::Draw);
            }
            _ => self.go_to_a_drawing_page(),
        }
        // The slash tool with the cable already picked: the same `Cable` keyword the command
        // line takes; the tool says `Slash the wires of -W03 (4 cores).`
        let tag = p.read(&mut self.cad.session, |p, _| ecad_electrical::cables::cable_title(p.ledger.document(), cable));
        let Ok(tag) = tag else { return };
        self.command.focus_drawing = true;
        if let Err(e) = self.cad.session.start("cableslash") {
            self.cad.session.echo(e.to_string());
            return;
        }
        let _ = self.cad.session.input(ecad_canvas::Input::Keyword(tr!("cables.list.cable").into()));
        match self.cad.session.input(ecad_canvas::Input::Text(tag)) {
            Ok(_) => {
                self.shell.slash_picker = crate::inspector::slash_picker::Picker { want: Some(cable), ..Default::default() };
                // The picker is in Device, which may be closed on the pages.
                self.open_card(crate::shell::cards::Card::Device);
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
    }
}
