//! A wire's number, potential, type, colour, size and length set in Wiring ▸ Wires, on the rows picked or in the panel beside
//! them. Each is one command for all the wires, so one undo.
//!
//! Another potential for a wire is its whole net's, and is asked about first when wires follow that were not picked
//! ([`crate::shell::sure`]). A number is for all the wires that show one together by the project's rule.
//!
//! **Update map:** [`Picked`] is read again when the project changes or other rows are picked.

use std::collections::BTreeSet;

use ecad_electrical::ErrorKind;
use ecad_electrical::commands::input::Bounded;
use ecad_electrical::properties::commands::{Setprop, SetpropParams};
use ecad_electrical::wires::commands::nets::{
    Fixwirenumbers, FixwirenumbersParams, Potential, PotentialParams, Wirenumber, WirenumberParams, Wiretype, WiretypeParams,
};
use ecad_electrical::wires::commands::wires::number_shared_by;
use ecad_engine::commands::line;
use ecad_engine::libraries::parts::Partpick;
use ecad_model::{CableId, Document, WireId};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::pick::{PickList, PickSelect, Picked as Pick};
use ecad_widgets::table::ColumnId;
use eframe::egui;

use super::list::{COLOUR, POTENTIAL, SIZE, WIRE, WIRE_TYPE, WiresView};
use crate::error::AppError;
use crate::inspector::widgets as w;
use crate::library::types::TypeRef;
use crate::reports::report::DASH;
use crate::shell::app::App;
use crate::workspace::detail::{DETAIL_FIELD, FIELD_LINE, FieldOwner, FieldStore};

/// One value for one or more wires, not yet written.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    /// The row it was set on.
    pub row: usize,
    pub col: ColumnId,
    pub wires: Vec<WireId>,
    /// Empty for none of its own: a type, colour or size is its potential's again, a number the project's to give.
    pub value: String,
}

/// The stable id of a value's box in the panel; its list's rows have it with a dot and their value.
pub fn author(col: ColumnId) -> String {
    let key = match col {
        WIRE => "number",
        POTENTIAL => "potential",
        WIRE_TYPE => "wire_type",
        COLOUR => "colour",
        SIZE => "size",
        _ => "length",
    };
    format!("{DETAIL_FIELD}.wire.{key}")
}

impl App {
    /// Write `set`; a refusal in words. It writes nothing yet where it is asked about first.
    pub(crate) fn set_wires(&mut self, set: Typed) -> Option<String> {
        let Typed { col, wires, value, .. } = set;
        let value = Some(value.trim().to_string()).filter(|v| !v.is_empty());
        let several = || Bounded(wires.clone());
        let line = match col {
            WIRE => match value {
                Some(number) => return self.set_number(&wires, number),
                None => line::<Fixwirenumbers>(&FixwirenumbersParams { wires, fixed: false }),
            },
            POTENTIAL => line::<Potential>(&PotentialParams { wires: Some(several()), value: Some(value), ..PotentialParams::default() }),
            WIRE_TYPE if let Some(of) = value.as_deref().and_then(TypeRef::parse) => line::<Partpick>(&of.take(Vec::new(), wires)),
            WIRE_TYPE => line::<Wiretype>(&WiretypeParams { wires: Some(Bounded(wires)), value: Some(value), ..WiretypeParams::default() }),
            COLOUR => line::<Setprop>(&SetpropParams::wires(wires, "colours", value)),
            SIZE => line::<Setprop>(&SetpropParams::wires(wires, "size", value)),
            _ if let Some(n) = crate::reports::report::user_field(col) => {
                line::<Setprop>(&SetpropParams::wires(wires, ecad_electrical::user_fields::key(n), value))
            }
            _ => line::<Setprop>(&SetpropParams::wires(wires, "length", value)),
        };
        match line.map_err(AppError::from) {
            Ok(line) => self.run_line(&line),
            Err(e) => Some(e.to_string()),
        }
    }

    /// One number for `wires`, which has to be one they show together; one that others have is refused, so none is there twice.
    fn set_number(&mut self, wires: &[WireId], number: String) -> Option<String> {
        if wires.len() > 1 && self.read_doc(|doc| number_shared_by(doc, wires)).flatten().is_none() {
            return Some(tr!("wires.set.a_number_each").to_string());
        }
        let p = WirenumberParams { wire: wires.first().copied(), value: Some(Some(number.clone())), ..WirenumberParams::default() };
        let e = self.call::<Wirenumber>(p).err()?;
        Some(match e.kind() {
            ErrorKind::InUse { by } => tr!("wires.set.number_in_use", number = number, by = by),
            _ => e.to_string(),
        })
    }
}

/// What is said of the rows picked before anything is set on them.
#[derive(Debug, Default)]
pub(crate) struct Picked {
    /// The project, its change count, the rows and the one the panel shows.
    seen: Option<((u64, u64), BTreeSet<usize>, Option<usize>)>,
    /// How many rows are picked, and how many of them are cores of cables.
    pub(crate) rows: usize,
    pub(crate) cores: usize,
    /// How many wires show the number of those picked, when they show one together.
    pub(crate) share: Option<usize>,
    /// Of the wire the panel shows: whether its number is set by hand, and how many wires show it.
    pub(crate) fixed: bool,
    pub(crate) on: usize,
}

impl WiresView {
    /// Bring [`WiresView::said`] up to date.
    pub(crate) fn sync_picked(&mut self, at: (u64, u64), doc: &Document) {
        let shown = self.selected();
        let keys = self.table.selection.keys();
        if self.said.seen.as_ref().is_some_and(|(a, k, s)| (*a, *s) == (at, shown) && k == keys) {
            return;
        }
        let wires = self.picked();
        let one = shown.and_then(|k| self.source.ids.get(k).copied());
        self.said = Picked {
            rows: wires.len(),
            cores: keys.iter().filter(|k| self.source.core(**k).is_some()).count(),
            share: number_shared_by(doc, &wires),
            fixed: one.and_then(|w| doc.wires().get(&w)).is_some_and(|w| w.number_fixed()),
            on: one.and_then(|w| number_shared_by(doc, &[w])).unwrap_or_default(),
            seen: Some((at, keys.clone(), shown)),
        };
    }

    /// What the line over the list says of the rows picked: the wires a number set on them is also for, and the cores among
    /// them, which keep what their cable gives them.
    pub(crate) fn said_of_picked(&self) -> Vec<String> {
        let s = &self.said;
        let number = || self.selected().map(|k| self.source.number(k)).filter(|n| !n.trim().is_empty());
        let shared = s.share.filter(|n| *n > s.rows).and_then(|n| Some(tr!("wires.set.number_on", n = n as u64, number = number()?)));
        let cores = (s.cores > 0 && s.rows > 1).then(|| tr!("wires.set.cores_picked", n = s.cores as u64));
        shared.into_iter().chain(cores).collect()
    }

    /// `value` set in `col` of row `k`: for every row picked that takes it when `k` is one of them, else for its wire alone.
    pub(super) fn typed(&self, k: usize, col: ColumnId, value: String) -> Typed {
        let keys = self.table.selection.keys();
        let rows: Vec<usize> = if keys.contains(&k) { keys.iter().copied().collect() } else { vec![k] };
        let wires = rows.into_iter().filter(|k| self.source.takes(*k, col)).filter_map(|k| self.source.ids.get(k).copied()).collect();
        Typed { row: k, col, wires, value }
    }
}

/// A value the panel sets.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    col: ColumnId,
    label: &'static str,
    /// What it offers; none for a number, which is typed.
    list: Option<PickList>,
    now: String,
    shown: String,
    hint: String,
    swatch: Option<ecad_model::palette::wire::WireColors>,
}

/// Some values of the wire picked, set in the panel as in its row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    row: usize,
    wire: WireId,
    parts: Vec<Part>,
    /// The cable it is a core of, which gives it its type, colour and size, in words.
    core: Option<(CableId, String)>,
}

/// What the panel asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ask {
    Set(Typed),
    /// The cable whose core the wire is.
    Cable(CableId),
}

impl Panel {
    /// The values `cols` of row `k`'s wire that are set here.
    pub(super) fn of(v: &WiresView, k: usize, cols: &[ColumnId]) -> Option<Panel> {
        let s = &v.source;
        let part = |col: ColumnId| {
            let (label, shown, hint) = match col {
                WIRE => (tr!("wires.detail.number"), s.number(k), v.number_hint(k)),
                POTENTIAL => (tr!("wires.detail.potential"), s.potential(k), tr!("wires.set.of_its_net").to_string()),
                WIRE_TYPE => (tr!("settings.potentials.wire_type"), s.shown(k, col), String::new()),
                COLOUR => (tr!("cables.list.colour"), s.shown(k, col), String::new()),
                _ => (tr!("checks.which.field_size"), s.shown(k, col), String::new()),
            };
            let swatch = if col == COLOUR { super::colour::swatch(&s.colour(k)) } else { None };
            let list = (col != WIRE).then(|| ecad_widgets::table::TableSource::picks(s, k, col));
            Part { col, label, list, now: s.now(k, col), shown, hint, swatch }
        };
        let parts: Vec<Part> = cols.iter().copied().filter(|c| s.takes(k, *c)).map(part).collect();
        let core = cols.contains(&WIRE_TYPE).then(|| s.core(k)).flatten().map(|c| (c.cable, c.named()));
        (!parts.is_empty() || core.is_some()).then_some(Panel { row: k, wire: s.ids.get(k).copied()?, parts, core })
    }

    /// Its rows. Returns what was set or asked for.
    pub(crate) fn show(&self, ui: &mut egui::Ui, store: &mut FieldStore, writable: bool) -> Option<Ask> {
        let mut set: Option<(ColumnId, String)> = None;
        for p in &self.parts {
            let id = author(p.col);
            let Some(list) = &p.list else {
                let typed = store.text(FieldOwner::Wire(self.wire), FIELD_LINE, "number", &p.shown);
                let r = w::row(ui, p.label, |ui| {
                    let entry = TextEntry::new(&mut typed.1, p.label).hint(&p.hint).author_id(&id);
                    ui.add_enabled_ui(writable, |ui| entry.show(ui)).inner
                });
                let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if done && typed.1.trim() != typed.0.trim() {
                    set = Some((p.col, typed.1.clone()));
                }
                continue;
            };
            let shown = if p.shown.is_empty() { DASH } else { &p.shown };
            let picked = w::row(ui, p.label, |ui| {
                let pick = PickSelect::new(list, &p.now, shown, p.label).hint(&p.hint).swatch(p.swatch);
                ui.add_enabled_ui(writable, |ui| pick.author_id(&id).show(ui)).inner.picked
            });
            if let Some(Pick::Item(v) | Pick::Own(v)) = picked
                && v != p.now
            {
                set = Some((p.col, v));
            }
        }
        if let Some((cable, words)) = &self.core
            && w::row(ui, tr!("settings.potentials.wire_type"), |ui| ecad_widgets::control::link(ui, words)).clicked()
        {
            return Some(Ask::Cable(*cable));
        }
        set.map(|(col, value)| Ask::Set(Typed { row: self.row, col, wires: vec![self.wire], value }))
    }
}
