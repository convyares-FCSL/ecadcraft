//! The texts of a drawn page with the box each covers as it prints: the one place that knows them all.
//!
//! # Semantics
//! - On screen, in print and in the PDF a page has the same texts at the same places, so one list serves all three.
//! - A text of several lines is one box for each line.
//! - Cables are read in traditional view: fan view is each person's own choice, not the drawing's.
//! - Left out: the frame with its title block, the letters inside a symbol, and what a report or a panel layout page lists.
//!
//! This module draws nothing and stores nothing.

use std::borrow::Cow;
use std::collections::BTreeSet;

use ecad_model::look::{Look, TextKind, TextStyle};
use ecad_model::{CableId, Document, ItemId, ItemKind, PageId, Primitive, RepresentationId, WireId};

use crate::cables::layout;
use crate::devices::commands::point_heading;
use crate::devices::texts::TextOf;
use crate::references::devices::table::{self, Part};
use crate::wires::label_grid::Bbox;
use crate::wires::label_places::{Drawn, part_box, turned};
use crate::wires::routes::LineWires;

/// How near two points of a cable's drawing are one, for where its texts stand.
const CABLE_TOLERANCE: f64 = 1e-6;
/// From one line of a drafted text to the next, in heights, as the canvas draws it.
const LINE_STEP: f64 = 5.0 / 3.0;

/// What a printed text belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// The label of a location box or of a device's outline.
    BoxLabel(RepresentationId),
    /// A line of a text a person drafted.
    Drafted(ItemId, usize),
    /// A symbol's tag, a point's label, an arrow's name.
    Symbol(RepresentationId, TextOf),
    /// Where a contact, a coil or an arrow goes on, a line of a contact table, a heading over points, a PLC slot's words: the
    /// part's number among its symbol's.
    Part(RepresentationId, u32),
    /// A cable's tag, a core's label, a reference end: the part's number among the cable's.
    Cable(CableId, usize),
    /// A wire's label, on the line of this representation: its number among the line's.
    Wire(RepresentationId, WireId, Option<usize>),
}

/// One text as it prints.
#[derive(Debug, Clone, PartialEq)]
pub struct Printed {
    pub text: String,
    pub bx: Bbox,
    pub of: Of,
}

/// The texts written on `page` itself: its location boxes' labels and what a person drafted.
pub(crate) fn written_on(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Printed> {
    let style = m.text_style(doc, TextKind::LocationLabel);
    let labels = crate::locations::labels_on_page(doc, page).into_iter().map(|l| {
        let w = m.width(doc, TextKind::LocationLabel, style, &l.text);
        let bx = crate::devices::text_place::turned_box(w, style.height, l.at, l.halign, l.valign, l.rotation);
        Printed { bx, of: Of::BoxLabel(l.rep), text: l.text }
    });
    labels.chain(drafted(doc, page, m)).collect()
}

/// The lines of the texts drafted on `page`, in the project's font.
fn drafted(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Printed> {
    use ecad_model::{TextHAlign, TextVAlign};
    let base = m.text_style(doc, TextKind::Description);
    let mut out = Vec::new();
    for (id, item) in doc.items_on(page) {
        let ItemKind::Primitive(Primitive::Text { at, height, rotation, value, halign, valign, width }) = &item.kind else { continue };
        let style = TextStyle { height: *height, weight: ecad_model::objects::styles::text::Weight::Regular, ..base };
        let measure = |s: &str| m.family_width(doc, None, style, s);
        let lines: Vec<String> = value.split('\n').flat_map(|l| broken(l.trim_end_matches('\r'), *width, &measure)).collect();
        let after = lines.len().saturating_sub(1) as f64;
        let up = match valign {
            TextVAlign::Middle => after / 2.0,
            TextVAlign::Bottom => after,
            TextVAlign::Baseline | TextVAlign::Top => 0.0,
        };
        for (i, line) in lines.into_iter().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let w = measure(&line);
            let x = match halign {
                TextHAlign::Left => 0.0,
                TextHAlign::Center => -w / 2.0,
                TextHAlign::Right => -w,
            };
            let y = match valign {
                TextVAlign::Top => -height,
                TextVAlign::Middle => -height / 2.0,
                TextVAlign::Bottom | TextVAlign::Baseline => 0.0,
            };
            let bx = turned(*at, rotation.0, (x, y + (up - i as f64) * LINE_STEP * height), w, *height);
            out.push(Printed { text: line, bx, of: Of::Drafted(id, i) });
        }
    }
    out
}

/// `line` broken between words where the next word would go past `width`, as the canvas breaks a paragraph.
fn broken(line: &str, width: Option<f64>, measure: &dyn Fn(&str) -> f64) -> Vec<String> {
    let Some(width) = width else { return vec![line.to_string()] };
    let mut out: Vec<String> = Vec::new();
    for word in line.split(' ') {
        match out.last_mut() {
            Some(last) if last.trim().is_empty() || measure(last) + measure(" ") + measure(word) <= width => {
                last.push(' ');
                last.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

/// The texts of `page` but its wire labels, which keep clear of these; `drawn` is what the caller has worked out of the page
/// already.
pub(crate) fn but_wire_labels(doc: &Document, lines: &LineWires<'_>, page: PageId, drawn: Drawn<'_>, m: &dyn Look) -> Vec<Printed> {
    let mut out = written_on(doc, page, m);
    // Where a contact, a coil and an arrow go on, contact tables, and headings over points; tags, point labels and names.
    let references = drawn.references.map_or_else(|| table::parts_on_page_measured(doc, page, m).into(), Cow::Borrowed);
    let texts = drawn.texts.map_or_else(|| crate::devices::texts::texts_beside(doc, page, None, &references, m).into(), Cow::Borrowed);
    out.extend(texts.iter().filter(|t| t.shown).map(|t| Printed {
        text: t.text.value.clone(),
        bx: crate::devices::text_place::drawn_box(doc, &t.text, m),
        of: Of::Symbol(t.text.rep, t.text.of),
    }));
    let headings = drawn.headings.map_or_else(|| point_heading::headings_on_page(doc, page, &texts, m).into(), Cow::Borrowed);
    out.extend(references.iter().chain(headings.iter()).filter_map(|part| printed_part(doc, part, m)));
    // A cable's tag, its cores' labels and its references.
    let measure = |text: &str| m.stroke_width(text, 1.0);
    let cables = drawn
        .cables
        .map_or_else(|| Cow::Owned(layout::cables_drawn(doc, lines, page, &BTreeSet::new(), CABLE_TOLERANCE, &measure, m).0), Cow::Borrowed);
    for (k, c) in cables.iter() {
        for (i, part) in c.parts.iter().enumerate() {
            let layout::Shape::Text { at, rotation, value } = &part.shape else { continue };
            let kind = match part.role {
                layout::Role::ReferenceText => TextKind::Reference,
                layout::Role::ReferenceDescription => TextKind::ContinuationCaption,
                _ => TextKind::CableText,
            };
            let h = m.text_style(doc, kind).height;
            out.push(Printed { text: value.clone(), bx: turned(*at, *rotation, (0.0, 0.0), measure(value) * h, h), of: Of::Cable(*k, i) });
        }
    }
    out
}

fn printed_part(doc: &Document, part: &Part, m: &dyn Look) -> Option<Printed> {
    let table::Shape::Text { value, .. } = &part.shape else { return None };
    Some(Printed { text: value.clone(), bx: part_box(doc, part, m)?, of: Of::Part(part.rep, part.index) })
}

/// Every text of `page` with its box, its wire labels last.
pub fn on_page(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Printed> {
    let lines = LineWires::new(doc);
    let references = table::parts_on_page_measured(doc, page, m);
    let texts = crate::devices::texts::texts_beside(doc, page, None, &references, m);
    let headings = point_heading::headings_on_page(doc, page, &texts, m);
    let measure = |text: &str| m.stroke_width(text, 1.0);
    let cables = layout::cables_drawn(doc, &lines, page, &BTreeSet::new(), CABLE_TOLERANCE, &measure, m).0;
    let drawn = Drawn { texts: Some(&texts), references: Some(&references), headings: Some(&headings), cables: Some(&cables) };
    let mut out = but_wire_labels(doc, &lines, page, drawn, m);
    out.extend(crate::plc::draw::parts_on_page_measured(doc, page, m).iter().filter_map(|part| printed_part(doc, part, m)));
    let draws = crate::styles::wire::WireDraws::new(doc);
    let labels = crate::wires::labels::labels_clear_of(doc, &lines, page, &BTreeSet::new(), drawn, m, &draws);
    out.extend(labels.into_iter().map(|l| Printed {
        bx: crate::wires::labels::label_box(&l),
        of: Of::Wire(l.rep, l.conductor, l.which.number()),
        text: l.text,
    }));
    out.retain(|t| t.bx.0.is_finite() && t.bx.1.is_finite());
    out
}
