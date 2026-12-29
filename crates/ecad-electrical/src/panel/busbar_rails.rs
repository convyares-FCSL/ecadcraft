//! Checks rows for a comb busbar whose runs reach devices on a rail it does not lie on.
//!
//! # Semantics
//! - A laid busbar lies along one rail, and the BOM counts its piece there ([`crate::panel::busbar_span`]). A device its runs join on
//!   another rail, of the same enclosure or of another, needs a piece nobody counts: one row for each such rail.
//! - A device with no place on a rail says nothing, and a busbar that is not drawn has the row that says why
//!   ([`Kind::BusbarOffRail`]) instead.
//! - The rows are kept by the busbar's enclosure ([`crate::checks::Key::BusbarRails`]). They are read again when something on that
//!   enclosure changes, when a device a busbar joins changes in another ([`joining`]), and, while there is a row, whenever any
//!   enclosure changes, as it may name a rail there.

use std::collections::BTreeSet;

use ecad_model::{DeviceId, Document, EnclosureId, PanelItemId, PanelItemKind};

use crate::checks::{About, Check, Fill, Kind, Object, Sentence};
use crate::devices::tags::tag_words;
use crate::panel::checks::{code, run_names};
use crate::panel::layout::layout;
use crate::panel::{busbar_span, footprint_of, page_of};

/// The rows of the busbars laid in enclosure `e`.
pub(crate) fn rows(doc: &Document, e: EnclosureId) -> Vec<Check> {
    let Some(enc) = doc.enclosures().get(&e) else { return Vec::new() };
    let mut out = Vec::new();
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e) {
        let PanelItemKind::Busbar { device, rail, .. } = &it.kind else { continue };
        let others = other_rails(doc, *device, *rail);
        if others.is_empty() {
            continue;
        }
        let Some(span) = busbar_span(doc, it) else { continue };
        let page = page_of(doc, e);
        let at = page.and_then(|p| layout(doc, p, enc)?.to_page(it.face, span.bar.centre()));
        for other in others {
            let (Some(on), Some(off)) = (rail_words(doc, *rail), rail_words(doc, other)) else { continue };
            out.push(Check {
                kind: Kind::BusbarTwoRails,
                page,
                at,
                object: Object::PanelItem(*id),
                said: Sentence::new("{bar} is counted for {rail} only, but also joins devices on {other}: give the piece there its own tag")
                    .with("bar", Fill::name(About::Device(*device), tag_words(doc, *device)))
                    .with("rail", Fill::name(About::PanelItem(*rail), on))
                    .with("other", Fill::name(About::PanelItem(other), off)),
                fix: None,
            });
        }
    }
    out
}

/// The rails other than `rail` with a device on them that a run of busbar `bar` ends at.
fn other_rails(doc: &Document, bar: DeviceId, rail: PanelItemId) -> BTreeSet<PanelItemId> {
    let ends = doc.runs_of(bar).filter_map(|w| doc.wires().get(&w)).flat_map(|w| w.ends);
    let joined: BTreeSet<DeviceId> = ends.filter_map(|p| doc.connection_points().get(&p)?.device()).collect();
    let on = |d: DeviceId| std::iter::once(d).chain(doc.belongs_to(d)).find_map(|d| footprint_of(doc, d))?.place.rail;
    joined.into_iter().filter_map(on).filter(|r| *r != rail).collect()
}

/// `rail 2 on +CP1`.
fn rail_words(doc: &Document, rail: PanelItemId) -> Option<Sentence> {
    let e = doc.panel_items().get(&rail)?.enclosure;
    let name = run_names(doc, e).into_iter().find(|(id, _)| *id == rail)?.1;
    Some(Sentence::new("{run} on {code}").with("run", name.lower()).with("code", Fill::own(code(doc, doc.enclosures().get(&e)?))))
}

/// The enclosures of the laid busbars with a run at device `d` or at one of its sub-parts, which stand where it does.
pub(crate) fn joining(doc: &Document, d: DeviceId) -> BTreeSet<EnclosureId> {
    let points = std::iter::once(d).chain(doc.all_sub_parts_of(d)).flat_map(|d| doc.connection_points_of(d)).map(|(p, _)| p);
    let bars: BTreeSet<DeviceId> = points.flat_map(|p| doc.ends_at(p)).filter_map(|(w, _)| doc.wires().get(&w)?.busbar).collect();
    bars.into_iter().filter_map(|b| Some(crate::panel::busbar_place(doc, b)?.1.enclosure)).collect()
}
