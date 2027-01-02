//! What hovering a wire shows: its lens lines.

use ecad_model::connectivity::wiring;
use ecad_model::{Document, End, PageId, RouteEnd, RouteId, WireId};

use crate::hover::HoverLine;
use crate::terminal_strips::terminal_blocks::shown_label;

/// A wire's lens: wire `w` (the one a clicked line stands for, when it has one) and the open ends
/// of route `route` (the line clicked, or the wire's line on `page`).
pub fn wire_lines(doc: &Document, w: Option<WireId>, route: Option<RouteId>, page: PageId) -> Vec<HoverLine> {
    let conductor = w.and_then(|w| doc.wires().get(&w));
    let mut lines: Vec<HoverLine> = match w {
        Some(w) => vec![format!("Wire {}", wiring::wire_number(doc, w).unwrap_or_else(|| "(no number)".into())).into()],
        None => vec!["Wire line (no connection points yet)".into()],
    };
    if let Some((w, k)) = w.and_then(|w| doc.cables_of(w).first().map(|k| (w, *k))) {
        let name = crate::cables::cable_title(doc, k);
        match crate::cables::hover::core_of(doc, k, w) {
            Some(c) => lines.push(format!("In cable {name}, core {c}").into()),
            None => lines.push(format!("In cable {name}").into()),
        }
    }
    if let Some(c) = conductor {
        for end in End::BOTH {
            let t = c.end(end);
            lines.push(match doc.connection_points().get(&t) {
                // A continuation is named by what it is.
                Some(x) if x.owner.aid().is_some() => {
                    let words = super::words::point_words(doc, t);
                    match words.strip_prefix('\u{2192}') {
                        Some(name) => format!("End {end:?}: reference {name}").into(),
                        None => format!("End {end:?}: {words}").into(),
                    }
                }
                Some(x) => {
                    let tag = x.device().and_then(|c| doc.devices().get(&c)).and_then(|c| c.tag_shown());
                    let of = tag.unwrap_or_else(|| "(no tag)".into());
                    match shown_label(doc, t) {
                        Some(name) => format!("End {end:?}: connection point {name} of {of}").into(),
                        None => format!("End {end:?}: a connection point of {of}").into(),
                    }
                }
                None => HoverLine::quiet(format!("End {end:?}: not connected")),
            });
        }
    }
    // An open end of the line lying on another line says so, and how to join them.
    if let Some(r) = route
        && let Some(line) = doc.routes().get(&r)
    {
        for ((at, landed), end) in line.end_points().into_iter().flatten().zip(line.ends).zip(End::BOTH) {
            match landed {
                // A T is joined, not open: it names the line it lands on.
                RouteEnd::On { route: on, .. } => {
                    let joined = match super::routes::wire_of_route(doc, on) {
                        Some(w) => format!("wire {}", super::words::wire_words(doc, w)),
                        None => "a line with no wire yet".into(),
                    };
                    lines.push(format!("End {end:?} joins {joined} (a T).").into());
                }
                RouteEnd::Free => {
                    if let Some(on) = super::placing::route_at(doc, page, at, super::on_wire(doc), Some(r)) {
                        let number =
                            super::routes::wire_of_route(doc, on.route).and_then(|w| wiring::wire_number(doc, w)).unwrap_or_else(|| "?".into());
                        lines.push(format!("Open end: looks connected to {number}; Join Wires joins them.").into());
                    }
                }
                RouteEnd::Point(_) => {}
            }
        }
    }
    let Some(w) = w else { return lines };
    // A wire continued on other pages says where.
    let others: Vec<String> = crate::wires::routes::route_pages(doc, w)
        .into_iter()
        .filter(|p| *p != page)
        .map(|p| crate::references::cables::page_number_words(doc, p))
        .collect();
    if !others.is_empty() {
        lines.push(format!("Also drawn on {}", others.join(", ")).into());
    }
    // The wire's number, potential, label and net (the Properties panel shows the same facts).
    lines.extend(hover_lines(doc, w));
    lines
}

/// The lines added to a wire's hover lens: number (fixed or not), potential, label
/// values (stored, or the potential's default), and the net.
pub fn hover_lines(doc: &Document, w: WireId) -> Vec<crate::hover::HoverLine> {
    let mut lines = Vec::new();
    let conn = doc.connectivity();
    let Some(net) = conn.net_of_conductor(w).and_then(|id| conn.net(id)) else { return Vec::new() };
    if !doc.wires().contains_key(&w) {
        return Vec::new();
    }
    let rules = wiring::Numbering::of(doc);
    let fixed = if wiring::wire_number_fixed(doc, w) { " (fixed)" } else { "" };
    match wiring::wire_number(doc, w) {
        Some(number) => lines.push(format!("Wire number {number}{fixed}")),
        None if rules.auto && (rules.cores || !wiring::is_core(doc, w)) => lines.push("Wire number ? (no number yet)".into()),
        // Automatic numbers off: unnumbered until a numbering run or a typed number, not waiting for one. A core that is not to be
        // numbered waits for none either.
        None => lines.push("Unnumbered".into()),
    }
    let pot = ecad_model::connectivity::earthing::potential_of_wire(doc, w).unwrap_or_else(|| wiring::net_potential(doc, net));
    if let Some(p) = &pot.name {
        let from = if pot.from_continuation { " (reference)" } else { "" };
        lines.push(format!("Potential {p}{from}"));
    }
    // The wire's own values, else its potential's.
    let draw = crate::styles::wire::wire_draw(doc, w);
    let mut values = Vec::new();
    if let Some((size, from)) = draw.cross_section {
        values.push(format!("{} {}", ecad_model::objects::fields::FieldId::WireSize.label(), from.said(doc, size.to_string()).english()));
    }
    if let Some((colours, from)) = &draw.colour {
        let shown = doc.colour_writer().write(colours);
        values.push(format!("Colour {}", from.said(doc, shown).english()));
    }
    if !values.is_empty() {
        lines.push(values.join(" \u{b7} "));
    }
    lines.push(super::words::net_line(doc, net));
    lines.into_iter().map(crate::hover::HoverLine::from).collect()
}
