//! References, as the inspector's "Where it is drawn" shows them: every symbol that draws a
//! device, and each contact its part offers that is not drawn yet, with the page and zone each
//! sits at. The rows come from `ecad_electrical::references`; this module only words them.

use crate::devices::place::CannotPlace;
use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_model::{ConnectionPointId, DeviceId, Document, ObjectRef, RepresentationId, Subject};

/// One row of "Where it is drawn": a symbol of the device, or a contact its part offers that is
/// not drawn yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnRow {
    /// `A1–A2`, `13–14`.
    pub pins: String,
    /// `this symbol`, `NO`, `NC, not used yet`.
    pub what: String,
    /// `2/D4`; empty when it is not drawn.
    pub at: String,
    /// The symbol that draws it (a go-to).
    pub rep: Option<RepresentationId>,
    /// It is the selected symbol.
    pub this: bool,
    /// A contact that is not drawn: what a click places, or why it cannot be placed.
    pub place: Option<Result<PlaceContact, CannotPlace>>,
}

/// A contact of the device's list that a click on its row places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceContact {
    pub device: DeviceId,
    /// Its numbers, as the list writes them: `21/22`.
    pub contact: String,
    /// The symbol that draws it; none while the person has to say what the timer does, which a click asks.
    pub symbol: Option<ecad_electrical::symbols::StarterKey>,
    /// `Place -K01: NC contact 21/22`.
    pub words: String,
}

/// Pins joined as they are written on the drawing: `A1–A2`, `1–2, 3–4`.
pub(crate) fn pins(labels: &[String]) -> String {
    labels.join("\u{2013}")
}

fn label(doc: &Document, t: ConnectionPointId) -> String {
    doc.connection_points().get(&t).and_then(|x| x.label.as_ref().map(ToString::to_string)).unwrap_or_else(|| "?".into())
}

/// The labels a symbol shows: its connection points, in its definition's order.
pub(crate) fn rep_labels(doc: &Document, c: DeviceId, r: &ecad_model::Representation) -> Vec<String> {
    let points = ecad_electrical::references::devices::classify::connection_point_points(doc, c, r);
    if points.is_empty() {
        return r.connection_points.keys().take(8).map(|t| label(doc, *t)).collect();
    }
    points.into_iter().take(8).map(|(t, _)| label(doc, t)).collect()
}

/// What a click on each contact of `c`'s list that is not drawn places, with symbol `rep` selected on the page shown; none
/// selected, there is no page to place it on.
fn undrawn(doc: &Document, c: DeviceId, rep: Option<RepresentationId>) -> Vec<Result<PlaceContact, CannotPlace>> {
    let page = rep.and_then(|r| doc.representations().get(&r)).is_some_and(|r| crate::devices::place::takes_symbols(doc, r.page));
    let tag = ecad_electrical::devices::tags::tag_words(doc, c);
    ecad_electrical::devices::next_symbol::undrawn(doc, c)
        .into_iter()
        .map(|u| {
            let contact = u.labels.join("/");
            if page && matches!(u.symbol, Err(ecad_electrical::devices::next_symbol::NoSymbol::NoFunction(_))) {
                let words = tr!("devices.place.choose_what_the_timer_does", tag = tag.clone(), contact = contact.clone());
                return Ok(PlaceContact { device: c, contact, symbol: None, words });
            }
            let n = u.symbol.map_err(CannotPlace::Contact)?;
            let ecad_electrical::devices::next_symbol::What::Starter(symbol) = n.what else {
                return Err(CannotPlace::Contact(ecad_electrical::devices::next_symbol::NoSymbol::Kind));
            };
            if !page {
                return Err(CannotPlace::Page);
            }
            let words = tr!("devices.place.place_what", tag = tag.clone(), what = crate::devices::place::words(&n));
            Ok(PlaceContact { device: c, contact, symbol: Some(symbol), words })
        })
        .collect()
}

/// The rows of "Where it is drawn" for device `c` with symbol `rep` of it selected, if one is, and how many are drawn;
/// what they read is added to `deps`.
pub(crate) fn rows(
    doc: &Document, c: DeviceId, rep: Option<RepresentationId>, dev: &ecad_electrical::references::devices::classify::Device,
    places: &mut ecad_electrical::references::devices::places::Places<'_>, deps: &mut BTreeSet<ObjectRef>,
) -> (Vec<DrawnRow>, usize) {
    let mut out: Vec<DrawnRow> = Vec::new();
    let place_of = |places: &mut ecad_electrical::references::devices::places::Places<'_>, r: &ecad_model::Representation| {
        places.text(r.page, ecad_electrical::references::devices::classify::anchor(doc, r))
    };
    // Where it is drawn: the coil (or the symbol) first, then each contact the part offers.
    let reps: Vec<(RepresentationId, &ecad_model::Representation)> =
        doc.representations_of(Subject::Device(c)).take(crate::inspector::details::MAX_ROWS).collect();
    for (_, r) in &reps {
        deps.insert(ObjectRef::Page(r.page));
    }
    let head_first = dev.head.into_iter().chain(reps.iter().map(|(id, _)| *id).filter(|id| Some(*id) != dev.head && !dev.children.contains(id)));
    for id in head_first {
        let Some(r) = doc.representations().get(&id) else { continue };
        let what = if Some(id) == rep {
            tr!("references.drawn.this_symbol").to_string()
        } else if matches!(r.form, ecad_model::Form::Footprint(_)) {
            tr!("references.drawn.footprint").to_string()
        } else {
            ecad_electrical::devices::tags::rep_definition(doc, r)
                .map_or_else(|| tr!("references.drawn.drawn_form").to_string(), |(d, _)| crate::text::label(&d.name).to_lowercase())
        };
        let labels = rep_labels(doc, c, r);
        let coil = dev.head == Some(id) && ecad_electrical::references::devices::classify::has_coil(doc, c);
        let first = if coil { tr!("references.drawn.coil_labels", labels = pins(&labels).to_string()) } else { pins(&labels) };
        // A panel layout page has no grid: a footprint's place is its page.
        let at = match r.form {
            ecad_model::Form::Footprint(_) => ecad_electrical::references::cables::page_number(doc, r.page),
            _ => place_of(places, r),
        };
        out.push(DrawnRow { pins: first, what, at, rep: Some(id), this: Some(id) == rep, place: None });
    }
    let offer = ecad_electrical::references::devices::parse::offer_of(doc, c);
    // A switch worked by hand has no coil: its contact blocks are the device, the first in book order leading.
    if dev.head.is_some() || offer.is_some() || dev.lead.is_some() {
        let mut undrawn = undrawn(doc, c, rep).into_iter();
        for row in ecad_electrical::references::devices::table::rows(places, dev, offer.as_ref().map(|(_, o)| o.as_slice()))
            .into_iter()
            .take(crate::inspector::details::MAX_ROWS)
        {
            let shown = crate::text::label(row.kind.upper());
            let delayed = tr!("references.drawn.delayed_kind", kind = shown.to_string());
            let kind = if row.delayed {
                delayed
            } else if row.power {
                tr!("references.drawn.main_kind", kind = shown.to_string())
            } else {
                shown.to_string()
            };
            let (what, place) = match row.state {
                ecad_electrical::references::devices::table::State::Drawn => (kind, row.place.clone()),
                ecad_electrical::references::devices::table::State::Spare => {
                    (tr!("references.drawn.kind_not_used_yet", kind = kind.to_string()), String::new())
                }
                ecad_electrical::references::devices::table::State::Over => {
                    (tr!("references.drawn.kind_beyond_the_part", kind = kind.to_string()), row.place.clone())
                }
            };
            let leads = dev.children.len() > 1 && row.rep.is_some() && row.rep == dev.lead;
            let what = if leads { tr!("references.drawn.kind_first_block", kind = what) } else { what };
            // The undrawn contacts come in the table's order.
            let next = if row.rep.is_none() { undrawn.next() } else { None };
            out.push(DrawnRow { pins: pins(&row.labels), what, at: place, rep: row.rep, this: row.rep.is_some() && row.rep == rep, place: next });
        }
    }
    out.truncate(crate::inspector::details::MAX_ROWS);
    let count = out.iter().filter(|r| !r.at.is_empty()).count();
    (out, count)
}
