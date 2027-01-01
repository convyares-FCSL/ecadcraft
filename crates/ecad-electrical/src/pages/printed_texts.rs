//! The texts of a drawn page with the box each covers as it prints: the one place that knows them all.
//!
//! # Semantics
//! - On screen, in print and in the PDF a page has the same texts at the same places, so one list serves all three.
//! - A text of several lines is one box for each line.
//! - Cables are read in traditional view: fan view is each person's own choice, not the drawing's.
//! - Left out: the frame with its title block, the letters inside a symbol, and what a report or a panel layout page lists.
//!
//! This module draws nothing and stores nothing.

use std::collections::BTreeSet;

use ecad_model::look::Look;
use ecad_model::{Document, PageId};

use crate::cables::layout;
use crate::devices::commands::point_heading;
use crate::references::devices::table;
use crate::wires::beside_labels::{CABLE_TOLERANCE, Drawn, but_wire_labels, part_text};
use crate::wires::routes::LineWires;

pub use crate::wires::beside_labels::{Of, TextBox};

/// Every text of `page` with its box, its wire labels last.
pub fn on_page(doc: &Document, page: PageId, m: &dyn Look) -> Vec<TextBox> {
    let lines = LineWires::new(doc);
    let references = table::parts_on_page_measured(doc, page, m);
    let texts = crate::devices::texts::texts_beside(doc, page, None, &references, m);
    let headings = point_heading::headings_on_page(doc, page, &texts, m);
    let measure = |text: &str| m.stroke_width(text, 1.0);
    let cables = layout::cables_drawn(doc, &lines, page, &BTreeSet::new(), CABLE_TOLERANCE, &measure, m).0;
    let drawn = Drawn { texts: Some(&texts), references: Some(&references), headings: Some(&headings), cables: Some(&cables) };
    let mut out = but_wire_labels(doc, &lines, page, drawn, m);
    out.extend(crate::plc::draw::parts_on_page_measured(doc, page, m).iter().filter_map(|part| part_text(doc, part, m)));
    let draws = crate::styles::wire::WireDraws::new(doc);
    let labels = crate::wires::labels::labels_clear_of(doc, &lines, page, &BTreeSet::new(), drawn, m, &draws);
    out.extend(labels.into_iter().map(|l| TextBox {
        bx: crate::wires::labels::label_box(&l),
        of: Of::Wire(l.rep, l.conductor, l.which.number()),
        text: l.text,
    }));
    out.retain(|t| t.bx.0.is_finite() && t.bx.1.is_finite());
    out
}
