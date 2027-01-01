//! The texts of a drawn page but its wire labels, each with the box it covers: what the wire labels keep clear of.
//!
//! # Semantics
//! - A text of several lines is one box for each line.
//! - Cables are read in traditional view: fan view is each person's own choice, not the drawing's.
//! - Left out: the frame with its title block, the letters inside a symbol, and what a report or a panel layout page lists.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::look::{Look, TextKind, TextStyle};
use ecad_model::{CableId, Document, ItemId, ItemKind, PageId, Primitive, Pt, RepresentationId, WireId};

use super::label_grid::Bbox;
use super::routes::LineWires;
use crate::cables::layout::{self, CableDrawing};
use crate::devices::commands::point_heading;
use crate::devices::texts::{PageText, TextOf};
use crate::references::devices::table::{self, Part};

/// How near two points of a cable's drawing are one, for where its texts stand.
pub(crate) const CABLE_TOLERANCE: f64 = 1e-6;
/// From one line of a drafted text to the next, in heights, as the canvas draws it.
const LINE_STEP: f64 = 5.0 / 3.0;

/// One text of a page, and the box it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub bx: Bbox,
    pub of: Of,
}

/// What a text belongs to.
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

/// What a caller that draws a page has worked out of it already, which its wire labels keep clear of; what is `None` is worked out
/// again.
#[derive(Debug, Default, Clone, Copy)]
pub struct Drawn<'a> {
    /// The symbols' tags and point labels ([`crate::devices::texts::all_texts_measured`]).
    pub texts: Option<&'a [PageText]>,
    /// The references and contact tables ([`crate::references::devices::table::parts_on_page_measured`]).
    pub references: Option<&'a [Part]>,
    /// The headings over points ([`crate::devices::commands::point_heading::headings_on_page`]).
    pub headings: Option<&'a [Part]>,
    /// The cables as the page shows them ([`crate::cables::layout::cables_drawn`]).
    pub cables: Option<&'a BTreeMap<CableId, CableDrawing>>,
}

/// The texts written on `page` itself: its location boxes' labels and what a person drafted.
fn written_on(doc: &Document, page: PageId, m: &dyn Look) -> Vec<TextBox> {
    let style = m.text_style(doc, TextKind::LocationLabel);
    let labels = crate::locations::labels_on_page(doc, page).into_iter().map(|l| {
        let w = m.width(doc, TextKind::LocationLabel, style, &l.text);
        let bx = crate::devices::text_place::turned_box(w, style.height, l.at, l.halign, l.valign, l.rotation);
        TextBox { bx, of: Of::BoxLabel(l.rep), text: l.text }
    });
    labels.chain(drafted(doc, page, m)).collect()
}

/// The lines of the texts drafted on `page`, in the project's font.
fn drafted(doc: &Document, page: PageId, m: &dyn Look) -> Vec<TextBox> {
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
            out.push(TextBox { text: line, bx, of: Of::Drafted(id, i) });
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
pub(crate) fn but_wire_labels(doc: &Document, lines: &LineWires<'_>, page: PageId, drawn: Drawn<'_>, m: &dyn Look) -> Vec<TextBox> {
    let mut out = written_on(doc, page, m);
    // Where a contact, a coil and an arrow go on, contact tables, and headings over points; tags, point labels and names.
    let references = drawn.references.map_or_else(|| table::parts_on_page_measured(doc, page, m).into(), Cow::Borrowed);
    let texts = drawn.texts.map_or_else(|| crate::devices::texts::texts_beside(doc, page, None, &references, m).into(), Cow::Borrowed);
    out.extend(texts.iter().filter(|t| t.shown).map(|t| TextBox {
        text: t.text.value.clone(),
        bx: crate::devices::text_place::drawn_box(doc, &t.text, m),
        of: Of::Symbol(t.text.rep, t.text.of),
    }));
    let headings = drawn.headings.map_or_else(|| point_heading::headings_on_page(doc, page, &texts, m).into(), Cow::Borrowed);
    out.extend(references.iter().chain(headings.iter()).filter_map(|part| part_text(doc, part, m)));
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
            out.push(TextBox { text: value.clone(), bx: turned(*at, *rotation, (0.0, 0.0), measure(value) * h, h), of: Of::Cable(*k, i) });
        }
    }
    out
}

/// `part` when it is a text.
pub(crate) fn part_text(doc: &Document, part: &Part, m: &dyn Look) -> Option<TextBox> {
    let table::Shape::Text { value, .. } = &part.shape else { return None };
    Some(TextBox { text: value.clone(), bx: part_box(doc, part, m)?, of: Of::Part(part.rep, part.index) })
}

/// The box round `part` when it is a text.
pub(crate) fn part_box(doc: &Document, part: &Part, m: &dyn Look) -> Option<Bbox> {
    let table::Shape::Text { kind, at, value, height, halign, valign, rotation } = &part.shape else { return None };
    let w = m.width(doc, *kind, TextStyle { height: *height, ..m.text_style(doc, *kind) }, value);
    let x = match halign {
        table::HAlign::Left => 0.0,
        table::HAlign::Center => -w / 2.0,
        table::HAlign::Right => -w,
    };
    let y = match valign {
        table::VAlign::Baseline | table::VAlign::Bottom => 0.0,
        table::VAlign::Middle => -height / 2.0,
        table::VAlign::Top => -height,
    };
    Some(turned(*at, *rotation, (x, y), w, *height))
}

/// The box round a text `w` long and `h` high whose lower left corner is `from` its point `at`, turned `rotation` about it.
pub(crate) fn turned(at: Pt, rotation: f64, from: (f64, f64), w: f64, h: f64) -> Bbox {
    let (s, c) = rotation.sin_cos();
    let corner = |x: f64, y: f64| Pt::new(at.x + x * c - y * s, at.y + x * s + y * c);
    let (x, y) = from;
    crate::panel::labels::around(&[corner(x, y), corner(x + w, y), corner(x, y + h), corner(x + w, y + h)])
}
