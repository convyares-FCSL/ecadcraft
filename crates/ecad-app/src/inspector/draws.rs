//! Properties, the Symbol level: what the selected symbol draws here, where its symbol draws itself.
//!
//! # Semantics
//! - How many, and which contacts, are this placed symbol's. The positions a contact is closed in are its device's.
//! - Each press is `symboldraws` with what is to be there, one step to undo. What it refuses is said on the command line.

use ecad_electrical::symbols::draws::Shown;
use ecad_model::RepresentationId;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button};
use ecad_widgets::tokens::ui_type;
use eframe::egui;
use serde_json::{Value, json};

use super::{InspectorAction, widgets as w};

pub(super) const AUTHOR: &str = "ecad.inspector.draws";

/// Its rows for copy `rep`.
pub(super) fn rows(ui: &mut egui::Ui, shown: &Shown, rep: RepresentationId, is_writable: bool, out: &mut Vec<InspectorAction>) {
    let no = (!is_writable).then(|| tr!("library.smart.no_other_number"));
    let press = |ui: &mut egui::Ui, words: &str, is_on: bool, why_not: Option<&str>, id: &str| {
        let mut button = Button::new(words).small().selected(is_on);
        if let Some(why) = why_not.or(no) {
            button = button.disabled(why);
        }
        let r = ui.add(button);
        prim::author_id(&r, &format!("{AUTHOR}.{id}"));
        r.clicked()
    };
    let mut ask = |what: Value| {
        let mut line = json!({"copy": rep.hex()});
        if let (Some(line), Value::Object(what)) = (line.as_object_mut(), what) {
            line.extend(what);
        }
        out.push(InspectorAction::RunLine(Ok(format!("symboldraws {line}"))));
    };
    if let Some(count) = shown.count {
        let fewer = shown.allowed.iter().rev().find(|n| **n < count);
        let more = shown.allowed.iter().find(|n| **n > count);
        let end = tr!("library.smart.no_other_number");
        w::row(ui, tr!("library.smart.how_many"), |ui| {
            if press(ui, "\u{2212}", false, fewer.is_none().then_some(end), "fewer") {
                ask(json!({"count": fewer}));
            }
            ui.label(w::rich(ui, count.to_string(), ui_type::BODY, w::text()));
            if press(ui, "+", false, more.is_none().then_some(end), "more") {
                ask(json!({"count": more}));
            }
        });
    }
    if shown.ready > 1 {
        w::row(ui, tr!("inspector.draws.contacts"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for n in 1..=shown.ready {
                    let is_on = shown.contacts.contains(&n);
                    let last = (is_on && shown.contacts.len() == 1).then(|| tr!("inspector.draws.one_stays"));
                    if press(ui, &n.to_string(), is_on, last, &format!("contact.{n}")) {
                        let others = shown.contacts.iter().copied().filter(|x| *x != n);
                        let all: std::collections::BTreeSet<usize> = others.chain((!is_on).then_some(n)).collect();
                        ask(json!({"contacts": all}));
                    }
                }
            });
        });
    }
    if shown.positions.is_empty() {
        return;
    }
    for (i, closed) in shown.closed_in.iter().enumerate().filter(|(i, _)| shown.contacts.contains(&(i + 1))) {
        w::row(ui, &tr!("inspector.draws.contact_closed_in", n = (i + 1).to_string()), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (p, name) in (0u32..).zip(&shown.positions) {
                    let is_on = closed.contains(&p);
                    if press(ui, name, is_on, None, &format!("contact.{}.in.{p}", i + 1)) {
                        let at: std::collections::BTreeSet<u32> = closed.iter().copied().filter(|x| *x != p).chain((!is_on).then_some(p)).collect();
                        ask(json!({"closed_in": {(i + 1).to_string(): at}}));
                    }
                }
            });
        });
    }
}
