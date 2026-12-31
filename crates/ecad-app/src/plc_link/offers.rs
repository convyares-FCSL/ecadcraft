//! The list that the variable of a channel is picked from, the same in the PLC workspace and on Simulation ▸ Manage ▸ PLC, and the one click that opens
//! it.

use ecad_engine::simulation::plc::channels::{Offer, PlcChannel, PlcNames};
use ecad_engine::simulation::things::Kept as Id;
use ecad_text_macros::tr;
use ecad_widgets::pick::{Own, PickItem, PickList};
use ecad_widgets::table::{ColumnId, Table, TableEvent};
use eframe::egui;

/// What the button says that opens the list, beside the field.
pub(crate) const ARROW: &str = "\u{25be}";

/// What the list of `channel` offers. `called`: what another channel is.
pub(super) fn offered(channel: &PlcChannel, all: &[PlcChannel], names: Option<&PlcNames>, called: impl Fn(&Id) -> Option<String>) -> PickList {
    let item = |(offer, name): (Offer, String)| {
        let (group, holder) = match offer {
            Offer::Fitting => (tr!("simulation.plc.offer.fitting"), None),
            Offer::Other => (tr!("simulation.plc.offer.other"), None),
            Offer::Taken(holder) => (tr!("simulation.plc.offer.taken"), Some(called(&holder).unwrap_or_default())),
        };
        PickItem {
            group: group.to_string(),
            text: holder.as_ref().map_or_else(|| name.clone(), |holder| format!("{name}   {holder}")),
            value: name,
            swatch: None,
            off: holder.map(|holder| tr!("simulation.plc.offer.has_it", name = holder)),
        }
    };
    let mut items: Vec<PickItem> = names.map(|names| names.offers(channel, all).into_iter().map(item).collect()).unwrap_or_default();
    if items.is_empty() {
        return typed_only(channel.variable.clone().unwrap_or_default());
    }
    if channel.variable.is_some() {
        let group = tr!("simulation.plc.offer.none").to_string();
        items.push(PickItem { group, text: tr!("simulation.plc.no_variable").to_string(), ..PickItem::default() });
    }
    PickList { items, own: own(), find: tr!("simulation.plc.pick_or_type").to_string(), ..PickList::default() }
}

/// With nothing to pick from the field takes the name itself. `now`: the one there is.
pub(super) fn typed_only(now: String) -> PickList {
    PickList { own: own(), find: tr!("simulation.plc.pick_or_type").to_string(), typed: Some(now), ..PickList::default() }
}

fn own() -> Option<Own> {
    Some(Own { label: tr!("simulation.plc.another_name").to_string(), ask: tr!("simulation.plc.pick_or_type").to_string() })
}

/// Keeps what the open list of the column `field` offers in `open`, made once when it opens. `make`: what a row offers, and the variable it has; what
/// the field says of a row that has none is not taken for a name.
pub(crate) fn follow_open<K: Copy + Eq + Ord>(
    table: &mut Table<K>, field: ColumnId, open: &mut Option<(K, PickList)>, make: impl FnOnce(K) -> Option<(PickList, Option<String>)>,
) {
    let Some(edit) = table.edit.as_mut().filter(|edit| edit.col == field) else {
        *open = None;
        return;
    };
    if open.as_ref().is_some_and(|(of, _)| *of == edit.key) {
        return;
    }
    let Some((list, now)) = make(edit.key) else {
        *open = None;
        return;
    };
    if now.is_none() {
        edit.original.clear();
        if !edit.typed {
            edit.text.clear();
        }
    }
    *open = Some((edit.key, list));
}

/// How a table stood before it was drawn, for one click to open a list in it.
pub(crate) struct OneClick<K> {
    was_open: Option<K>,
    is_click: bool,
    is_second: bool,
}

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> OneClick<K> {
    pub(crate) fn before(ui: &egui::Ui, table: &Table<K>) -> OneClick<K> {
        let (is_click, is_second) = ui.input(|i| (i.pointer.primary_clicked(), i.pointer.button_double_clicked(egui::PointerButton::Primary)));
        OneClick { was_open: table.edit.as_ref().map(|edit| edit.key), is_click, is_second }
    }

    /// The row whose list is to be opened after `events`: one whose field in `field`, or the arrow beside it in `arrow`, was clicked. The second of two
    /// quick clicks does not close what the first opened, nor open the row, which is taken out of `events`.
    pub(crate) fn opens(&self, table: &Table<K>, events: &mut Vec<TableEvent<K>>, field: ColumnId, arrow: ColumnId) -> Option<K> {
        let is_picked = events.iter().any(|event| matches!(event, TableEvent::Commit { .. }));
        let stays = self.was_open.filter(|_| self.is_second && !is_picked && table.edit.is_none());
        let clicked = events.iter().find_map(|event| match event {
            TableEvent::Button { key, col, .. } if *col == arrow => Some(*key),
            TableEvent::Selected(keys) if self.is_click && table.cursor_col == Some(field) && table.edit.is_none() => match keys.as_slice() {
                [key] => Some(*key),
                _ => None,
            },
            TableEvent::Selected(_)
            | TableEvent::Button { .. }
            | TableEvent::GoTo { .. }
            | TableEvent::Commit { .. }
            | TableEvent::Open(_)
            | TableEvent::Export(_) => None,
        });
        let opens = clicked.or(stays);
        if opens.is_some() {
            events.retain(|event| !matches!(event, TableEvent::Open(_)));
        }
        opens
    }
}
