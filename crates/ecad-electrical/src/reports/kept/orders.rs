//! What people decided about the Order qty of the BOM's rows ([`ecad_model::objects::bom`]): each put on its row as the BOM
//! is read, and the Checks rows of the orders typed for another Qty.

use super::*;
use crate::checks::counted::Counted;
use crate::checks::{About, Fill, Sentence};

impl ReportModels {
    /// Copy the orders, the groups and places of the parts list, and the ids their groups are stored as, from `doc`.
    pub(super) fn set_orders(&mut self, doc: &Document) {
        self.orders = doc.bom_orders().clone();
        self.groups = doc.bom_groups().clone();
        self.places = doc.bom_places().clone();
        self.location_ids = doc.project().locations.iter().filter_map(|l| Some((doc.project().location_designation(l.id)?, l.id))).collect();
        self.function_ids = doc.project().functions.iter().filter_map(|f| Some((doc.project().function_designation(f.id)?, f.id))).collect();
    }

    /// The group of the BOM by location at `tag` (`None`: no location).
    pub(super) fn at_location(&self, tag: Option<&str>) -> Option<BomGroup> {
        match tag {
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
        self.parts_by(doc, grouping(&id.group)).into_iter().map(|(_, r)| r).find(|r| r.id.as_ref() == Some(id))
    }

    /// The rows `ids` names, each grouping read once; `None` when the BOM lacks one of them.
    pub(crate) fn bom_rows_named(&self, doc: &Document, ids: &BTreeSet<BomRowId>) -> Option<Vec<BomRow>> {
        let mut left = ids.clone();
        let mut out = Vec::new();
        while let Some(by) = left.first().map(|id| grouping(&id.group)) {
            let of_group: BTreeSet<BomRowId> = left.iter().filter(|id| grouping(&id.group) == by).cloned().collect();
            let found = self.parts_by(doc, by).into_iter().map(|(_, r)| r).filter(|r| r.id.as_ref().is_some_and(|id| of_group.contains(id)));
            let n = out.len();
            out.extend(found);
            if out.len() - n < of_group.len() {
                return None;
            }
            left.retain(|id| !of_group.contains(id));
        }
        Some(out)
    }

    /// Where the BOM lists the row `id` was ordered on now that it is rolled up to a level above its location: the
    /// location it was ordered for, and that row.
    fn rolled_away(&self, id: &BomRowId) -> Option<(&str, BomRowId)> {
        let BomGroup::Location(Some(own)) = id.group else { return None };
        let (tag, _) = self.location_ids.iter().find(|(_, l)| **l == own)?;
        let at = self.listed_at(Some(tag)).filter(|at| *at != tag)?;
        Some((tag, BomRowId { group: self.at_location(Some(at))?, ..id.clone() }))
    }

    /// A row per typed order whose BOM row has another Qty now, or is gone. Each is read in the grouping it was typed in.
    /// A pack size picked is worked out again with the Qty, so it says nothing, unless its row is rolled up into another
    /// with no order of its own: there neither kind of order counts until the BOM lists every location again.
    /// A wire's or a cable's row left out by the BOM's setup is no change of the design, so it says nothing.
    pub(super) fn order_rows(&self, doc: &Document) -> Vec<Check> {
        let mut out = Vec::new();
        for group in [Split::None, Split::Location, Split::Function, Split::DeviceType, Split::Supplier] {
            let of_group = self.orders.iter().filter(|(id, _)| grouping(&id.group) == group);
            let mut kept =
                of_group.map(|(id, o)| (id, o, self.rolled_away(id))).filter(|(_, o, away)| away.is_some() || o.typed().is_some()).peekable();
            if kept.peek().is_none() {
                continue;
            }
            let rows = self.parts_by(doc, group);
            for (id, order, away) in kept {
                let find = |id: &BomRowId| rows.iter().map(|(_, r)| r).find(|r| r.id.as_ref() == Some(id));
                if let Some((own, Some(now))) = away.map(|(own, now)| (own, find(&now))) {
                    if now.order.is_none() {
                        let at = now.location.clone().unwrap_or_default();
                        out.push(order_check(
                            Sentence::new("{part}: Order qty {order} is for {own}, which the BOM lists with {at} now; it does not count there")
                                .with("part", Fill::own(now.name()))
                                .with("order", Fill::own(order.text(now.metres)))
                                .with("own", Fill::names(at_tag(id), own.to_string()))
                                .with("at", at),
                        ));
                    }
                    continue;
                }
                let Some(order) = order.typed() else { continue };
                let row = find(id);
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
                let of = row.into_iter().flat_map(|r| r.entries.iter().filter_map(|(o, _)| crate::checks::bought::object_of(*o).about()));
                let of: Counted = of.chain(row.into_iter().flat_map(|r| r.cables.iter().map(|k| About::Cable(*k)))).collect();
                out.push(order_check(said.with("part", Fill::own(part)).with("order", Fill::own(typed)).counting(of)));
            }
        }
        out
    }
}

fn order_check(said: Sentence) -> Check {
    Check { kind: Kind::OrderQtyChanged, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) }
}

/// The location row `id` is listed under, as what a check's words name.
fn at_tag(id: &BomRowId) -> Option<About> {
    match id.group {
        BomGroup::Location(at) => at.map(About::Location),
        _ => None,
    }
}

/// How the BOM is grouped that lists a row under `g`.
fn grouping(g: &BomGroup) -> Split {
    match g {
        BomGroup::Project => Split::None,
        BomGroup::Location(_) => Split::Location,
        BomGroup::Function(_) => Split::Function,
        BomGroup::DeviceType(_) => Split::DeviceType,
        BomGroup::Supplier(_) => Split::Supplier,
    }
}
