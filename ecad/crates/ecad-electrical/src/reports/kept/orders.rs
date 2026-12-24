//! What people decided about the Order qty of the BOM's rows ([`ecad_model::objects::bom`]): each put on its row as the BOM
//! is read, and the Checks rows of the orders typed for another Qty.

use super::*;
use crate::checks::{Fill, Sentence};
use crate::defaults::bom::PageGroup;

impl ReportModels {
    /// Copy the orders, and the ids their groups are stored as, from `doc`.
    pub(super) fn set_orders(&mut self, doc: &Document) {
        self.orders = doc.bom_orders().clone();
        self.location_ids = doc.project().locations.iter().filter_map(|l| Some((doc.project().location_designation(l.id)?, l.id))).collect();
        self.function_ids = doc.project().functions.iter().filter_map(|f| Some((doc.project().function_designation(f.id)?, f.id))).collect();
    }

    /// The group of the BOM by location at `code` (`None`: no location).
    pub(super) fn at_location(&self, code: Option<&str>) -> Option<BomGroup> {
        match code {
            None => Some(BomGroup::Location(None)),
            Some(c) => self.location_ids.get(c).map(|id| BomGroup::Location(Some(*id))),
        }
    }

    /// `rows`, each known and with its order, by the group `at` says it is listed under.
    pub(super) fn with_orders(&self, rows: Vec<BomRow>, at: impl Fn(&BomRow) -> Option<BomGroup>) -> Vec<BomRow> {
        rows.into_iter()
            .map(|r| {
                let group = at(&r);
                self.with_order(r, group)
            })
            .collect()
    }

    /// `row` known as listed under `group`, with its order. The wires and cables are the whole project's.
    pub(super) fn with_order(&self, mut row: BomRow, group: Option<BomGroup>) -> BomRow {
        let group = if row.section == Section::WiresAndCables { Some(BomGroup::Project) } else { group };
        row.id = group.and_then(|g| row.row_id(g));
        row.order = row.id.as_ref().and_then(|id| self.orders.get(id)).cloned();
        row
    }

    /// The row of the BOM that `id` names, as the BOM grouped its way has it now.
    pub fn bom_row(&self, doc: &Document, id: &BomRowId) -> Option<BomRow> {
        self.bom_page(doc, grouping(&id.group)).into_iter().map(|(_, r)| r).find(|r| r.id.as_ref() == Some(id))
    }

    /// Work out the `order-qty-changed` rows again: nothing while no order is kept.
    pub(super) fn refresh_order_checks(&mut self, doc: &Document) {
        let rows = if self.orders.is_empty() { Vec::new() } else { self.order_rows(doc) };
        if rows != self.order_checks {
            self.order_checks = rows;
            self.checks_changed += 1;
        }
    }

    /// A row per typed order whose BOM row has another Qty now, or is gone. Each is read in the grouping it was typed in.
    /// A pack size picked is worked out again with the Qty, so it says nothing.
    /// A wire's or a cable's row left out by the BOM's setup is no change of the design, so it says nothing.
    fn order_rows(&self, doc: &Document) -> Vec<Check> {
        let mut out = Vec::new();
        for group in [PageGroup::None, PageGroup::Location, PageGroup::Function, PageGroup::Type] {
            let mut typed = self.orders.iter().filter(|(id, _)| grouping(&id.group) == group).filter_map(|(id, o)| Some((id, o.typed()?))).peekable();
            if typed.peek().is_none() {
                continue;
            }
            let rows = self.bom_page(doc, group);
            for (id, order) in typed {
                let row = rows.iter().map(|(_, r)| r).find(|r| r.id.as_ref() == Some(id));
                let (metres, part) = row.map_or_else(|| (id.part.metres(), id.part.words()), |r| (r.metres, r.name()));
                let typed = order.amount.text(metres);
                let said =
                    match row {
                        Some(r) if r.order_changed().is_some() => match (order.typed_for, r.no_qty()) {
                            (Some(q), false) => Sentence::new("{part}: Order qty {order} was typed for Qty {before}; Qty is {now} now")
                                .with("before", q.to_string())
                                .with("now", r.qty.to_string()),
                            (Some(q), true) => Sentence::new("{part}: Order qty {order} was typed for Qty {before}; no Qty is known now")
                                .with("before", q.to_string()),
                            (None, _) => Sentence::new("{part}: Order qty {order} was typed with no Qty known; Qty is {now} now")
                                .with("now", r.qty.to_string()),
                        },
                        Some(_) => continue,
                        None if id.section == Section::WiresAndCables => continue,
                        None => Sentence::new("{part}: Order qty {order} is typed for a row the BOM does not have now"),
                    };
                out.push(Check {
                    kind: Kind::OrderQtyChanged,
                    page: None,
                    at: None,
                    object: Object::None,
                    said: said.with("part", Fill::own(part)).with("order", Fill::own(typed)),
                    fix: Some(Fix::ShowReports),
                });
            }
        }
        out
    }
}

/// How the BOM is grouped that lists a row under `g`.
fn grouping(g: &BomGroup) -> PageGroup {
    match g {
        BomGroup::Project => PageGroup::None,
        BomGroup::Location(_) => PageGroup::Location,
        BomGroup::Function(_) => PageGroup::Function,
        BomGroup::DeviceType(_) => PageGroup::Type,
    }
}
