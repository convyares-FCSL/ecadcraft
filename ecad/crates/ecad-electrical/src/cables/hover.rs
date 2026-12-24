//! What hovering a cable shows: its lens lines, the pages it is drawn on and its references.

use std::collections::BTreeSet;

use ecad_model::{CableId, Document, PageId, RepresentationId, Subject, WireId};

use crate::hover::HoverLine;
use crate::references::cables as refs;

/// A cable: its tag, ID, designation, type and reference ends on `page`, and its members in
/// stored order with their cores. Over one `slash` of it, only the cores that slash shows.
pub fn cable_lines(doc: &Document, page: PageId, k: CableId, slash: Option<RepresentationId>) -> Vec<HoverLine> {
    let cable = doc.cables().get(&k);
    let mut lines = vec![
        HoverLine::from(format!("Cable {}", cable.and_then(|x| x.tag_shown()).unwrap_or_else(|| "(no tag)".into()))),
        HoverLine::quiet(format!("id {}", k.hex())),
    ];
    for (key, label) in [("designation", "Designation"), ("type", ecad_model::objects::fields::FieldId::CableType.label())] {
        if let Some(v) = cable.and_then(|x| x.get(key)) {
            lines.push(format!("{label}: {}", super::words::shorten(v, 64)).into());
        }
    }
    let references: Vec<String> = doc
        .representations()
        .iter()
        .filter(|(_, r)| r.page == page && r.subject == Subject::Cable(k) && r.role == ecad_model::Role::Reference)
        .map(|(id, _)| format!("\"{}\"", super::layout::reference_text(doc, *id)))
        .collect();
    if !references.is_empty() {
        lines.push(format!("References here: {}", references.join(", ")).into());
    }
    // The core count.
    if let Some(line) = crate::terminal_strips::hover::cable_hover(doc, k) {
        lines.insert(1, line.into());
    }
    let all = cable.map(|x| x.cores.as_slice()).unwrap_or_default();
    let shows = slash.and_then(|r| doc.representations().get(&r)).and_then(|r| r.form.slash());
    let members: Vec<&ecad_model::Core> = all.iter().filter(|m| shows.is_none_or(|s| s.contains(&m.id))).collect();
    if all.is_empty() {
        lines.push("Wires: none".into());
    } else {
        // The stored member order, nothing more.
        let count = members.len();
        lines.push(if count < all.len() { format!("Shows {count} of its {} cores", all.len()).into() } else { format!("Wires: {count}").into() });
        lines.extend(members.iter().map(|m| match super::member_core(m) {
            Some(c) => format!("  {}  core {c}", super::slash::position_name(doc, m.position)).into(),
            None => format!("  {}", super::slash::position_name(doc, m.position)).into(),
        }));
    }
    lines
}

/// A cable's hover with the pages it is drawn on and its references, after the view line, when
/// it has a reference.
pub fn with_drawings(doc: &Document, k: CableId, mut lines: Vec<HoverLine>) -> Vec<HoverLine> {
    let references: Vec<_> = refs::all(doc).into_iter().filter(|r| r.cable == k).collect();
    if references.is_empty() {
        return lines;
    }
    let members = doc.cables().get(&k).map(|c| c.cores.as_slice()).unwrap_or_default();
    let member_pages: BTreeSet<PageId> = members.iter().flat_map(|m| super::member_pages(doc, m)).collect();
    let pages: Vec<PageId> = doc
        .page_order()
        .iter()
        .copied()
        .filter(|p| doc.representations_of(Subject::Cable(k)).any(|(_, r)| r.page == *p) || member_pages.contains(p))
        .collect();
    let at = lines.len().min(2);
    let words: Vec<String> = pages.iter().map(|p| refs::page_number_words(doc, *p)).collect();
    let shown = match references.as_slice() {
        [one] => format!("References: {} (orphan)", one.text),
        many => format!("References: {}", many.iter().map(|r| r.locator()).collect::<Vec<_>>().join(" <-> ")),
    };
    lines.insert(at, shown.into());
    lines.insert(at, format!("Drawn on: {}", words.join(", ")).into());
    lines
}

/// A cable's hover with its view line (`View: fan`…) after the `id …` line.
pub fn with_view(mut lines: Vec<HoverLine>, view: &str) -> Vec<HoverLine> {
    lines.insert(lines.len().min(2), view.into());
    lines
}

/// The core label of member `w` of cable `k`, when it has one that is not blank, as drawn.
pub fn core_of(doc: &Document, k: CableId, w: WireId) -> Option<String> {
    super::member_core(doc.cables().get(&k)?.cores.iter().find(|m| m.wire() == Some(w))?)
}
