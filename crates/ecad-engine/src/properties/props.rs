//! The selection half of the ECAD section of the canvas's Properties palette: which devices, wires, cables and
//! references the drawing's selected handles stand for, and the view built from them by
//! [`ecad_electrical::properties`], which holds the sections, their update map and the edit lines.

use std::collections::BTreeSet;

use ecad_canvas::doc::Handle;
use ecad_electrical::properties::{
    PropsView, Section, box_section, cable_section, device_section, jumper_bar_section, outline_section, page_section, reference_section,
    wire_section,
};
use ecad_model::{CableId, DeviceId, ObjectRef, PageId, Subject, WireId};

use crate::project::{Mapped, Project};

/// What the selection is, by kind.
#[derive(Debug, Default)]
struct Picked {
    devices: BTreeSet<DeviceId>,
    symbol: Option<ecad_model::RepresentationId>,
    /// Continuation arrows, and the first one's symbol.
    aids: BTreeSet<ecad_model::AidId>,
    aid_symbol: Option<ecad_model::RepresentationId>,
    /// Location boxes.
    boxes: BTreeSet<ecad_model::AidId>,
    /// Devices' outlines.
    outlines: BTreeSet<ecad_model::AidId>,
    /// Lines and busbars of a single-line page.
    single_lines: BTreeSet<ecad_model::AidId>,
    wires: BTreeSet<WireId>,
    /// Drawn lines with a free end, which carry no wire yet.
    lines: BTreeSet<ecad_model::RouteId>,
    cables: BTreeSet<CableId>,
    references: BTreeSet<ecad_model::RepresentationId>,
    /// Jumper bar lines picked: (strip, jumper bar).
    jumper_bars: BTreeSet<(DeviceId, u32)>,
    plain: usize,
}

/// Most selected objects looked at (a bound on the work per build).
pub const MAX_LOOKED_AT: usize = 10_000;

fn pick(p: &Project, page: PageId, selection: &[Handle]) -> Picked {
    let doc = p.ledger.document();
    let mut out = Picked::default();
    let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return out };
    for h in selection.iter().take(MAX_LOOKED_AT) {
        let rep = match map.get(*h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(id, _)| id),
            Some(Mapped::Marker(r, _) | Mapped::Tag(r) | Mapped::RefText(r) | Mapped::DeviceReference(r)) => Some(r),
            // A T's dot stands for the line that ends there.
            Some(Mapped::Tee(r) | Mapped::EndName(r) | Mapped::WireOrder(r)) => {
                ecad_electrical::wires::routes::route_item(doc, r).map(|(rid, _, _)| rid)
            }
            // A symbol link's line shows nothing of its own.
            Some(Mapped::SymbolLink(..)) => None,
            // A jumper bar shows its strip (Properties ▸ Jumper bar).
            Some(Mapped::JumperBar(c, n)) => {
                out.jumper_bars.insert((c, n));
                None
            }
            Some(Mapped::Fan(k)) => {
                match map.reference_of(*h) {
                    Some(r) => {
                        out.references.insert(r);
                    }
                    None => {
                        out.cables.insert(k);
                    }
                }
                continue;
            }
            Some(Mapped::Frame(_)) => continue,
            // A footprint, a laid busbar or its label stands for its device; a face or any other panel item has no properties here.
            Some(Mapped::Panel(of)) => {
                if let Some(d) = of.device(doc) {
                    out.devices.insert(d);
                }
                if let Some(r) = of.footprint() {
                    out.symbol.get_or_insert(r);
                }
                continue;
            }
            // A conductor label stands for its wire.
            Some(Mapped::Label(w)) => {
                out.wires.insert(w);
                continue;
            }
            Some(Mapped::Image(_)) | None => None,
        };
        let Some((rid, r)) = rep.and_then(|id| doc.representations().get(&id).map(|r| (id, r))) else {
            out.plain += 1;
            continue;
        };
        match r.subject {
            _ if ecad_electrical::references::cables::is_reference(r) => {
                out.references.insert(rid);
            }
            Subject::Device(c) => {
                out.devices.insert(c);
                out.symbol.get_or_insert(rid);
            }
            Subject::Wire(w) => {
                out.wires.insert(w);
            }
            Subject::Cable(k) => {
                out.cables.insert(k);
            }
            // An aid is not a device, wire or cable; a continuation has its own
            // section.
            Subject::Aid(a) if ecad_electrical::continuations::continuation(doc, a).is_some() => {
                out.aids.insert(a);
                out.aid_symbol.get_or_insert(rid);
            }
            Subject::Aid(a) if ecad_electrical::locations::box_values(doc, a).is_some() => {
                out.boxes.insert(a);
            }
            Subject::Aid(a) if ecad_electrical::locations::outlines::outline_values(doc, a).is_some() => {
                out.outlines.insert(a);
            }
            // A single-line symbol shows its device; a line and a busbar have values of their own.
            Subject::Aid(a) if let Some(s) = ecad_electrical::single_line::of_aid(doc, a) => match s.device() {
                Some(d) => out.devices.extend(doc.devices().contains_key(&d).then_some(d)),
                None => {
                    out.single_lines.insert(a);
                }
            },
            // An overview shows its node.
            Subject::Aid(a) => out.devices.extend(ecad_electrical::plc::drawn_overview::node_shown(doc, a).filter(|n| doc.devices().contains_key(n))),
            // A drawn line stands for the wire it carries; a line with a free end is a line.
            Subject::Route(x) => match ecad_electrical::wires::routes::wire_of_route(doc, x) {
                Some(w) => {
                    out.wires.insert(w);
                }
                None => {
                    out.lines.insert(x);
                }
            },
        }
    }
    out
}

/// The devices, cables and wires `selection` on `page` stands for, as hex IDs (the
/// Renumber dialog's Sel scope).
pub fn selected_objects(p: &Project, page: PageId, selection: &[Handle]) -> Vec<String> {
    let k = pick(p, page, selection);
    k.devices.iter().map(|c| c.hex()).chain(k.cables.iter().map(|c| c.hex())).chain(k.wires.iter().map(|w| w.hex())).collect()
}

/// The wires `selection` on `page` stands for: their lines and their numbers.
pub fn selected_wires(p: &Project, page: PageId, selection: &[Handle]) -> std::collections::BTreeSet<ecad_model::WireId> {
    pick(p, page, selection).wires.into_iter().collect()
}

/// The section of device `c` as picked in a list, with no symbol of it selected; empty when there is no such device.
pub fn device_view(p: &Project, c: DeviceId) -> PropsView {
    if !p.ledger.document().devices().contains_key(&c) {
        return PropsView::default();
    }
    devices_view(p, &BTreeSet::from([c]), None)
}

/// The section of `devices`, with `symbol` of one of them selected.
fn devices_view(p: &Project, devices: &BTreeSet<DeviceId>, symbol: Option<ecad_model::RepresentationId>) -> PropsView {
    let doc = p.ledger.document();
    let mut v = PropsView::default();
    v.deps.extend(devices.iter().map(|c| ObjectRef::Device(*c)));
    // The Coil and Contacts rows name places on the device's pages, and an unset value's proposal comes from the page
    // of its symbol (its boxes and values).
    for c in devices {
        v.deps.extend(doc.representations_of(Subject::Device(*c)).map(|(_, r)| ObjectRef::Page(r.page)));
    }
    // Tags come from the project's list.
    v.deps.insert(ObjectRef::Project);
    // A slot's Node row shows its node's tag.
    v.deps.extend(devices.iter().filter_map(|c| ecad_electrical::plc::props_deps(doc, *c)));
    v.sections.push(device_section(doc, &ecad_drawing_style::REGISTRY, Some(p.derived().plc(doc)), devices, symbol));
    v
}

/// The ECAD section for `selection` on the active page `page` of `p`.
pub fn view(p: &Project, page: Option<PageId>, selection: &[Handle]) -> PropsView {
    let doc = p.ledger.document();
    let mut v = PropsView::default();
    let Some(page) = page.filter(|pg| doc.pages().contains_key(pg)) else { return v };
    if selection.is_empty() {
        // Project-level things are popouts of the Project panel:
        // with nothing selected, Properties shows the page. Its Function and Location show the
        // project's defaults when the page has none, so the project is a dependency too.
        v.sections.push(page_section(doc, &ecad_drawing_style::REGISTRY, page));
        v.deps.insert(ObjectRef::Page(page));
        v.deps.insert(ObjectRef::Project);
        return v;
    }
    let k = pick(p, page, selection);
    // A jumper bar's line alone selects its jumper bar.
    if k.devices.is_empty()
        && k.aids.is_empty()
        && k.boxes.is_empty()
        && k.outlines.is_empty()
        && k.single_lines.is_empty()
        && k.wires.is_empty()
        && k.cables.is_empty()
        && k.references.is_empty()
        && let Some((c, n)) = k.jumper_bars.first().copied()
    {
        v.deps.insert(ObjectRef::Device(c));
        v.sections.push(jumper_bar_section(doc, c, n, ecad_electrical::terminal_strips::jumper_bars::bars(doc, c, n)));
        return v;
    }
    let kinds = [
        !k.devices.is_empty(),
        !k.aids.is_empty(),
        !k.boxes.is_empty(),
        !k.outlines.is_empty(),
        !k.single_lines.is_empty(),
        !k.wires.is_empty(),
        !k.lines.is_empty(),
        !k.cables.is_empty(),
        !k.references.is_empty(),
    ];
    let n_kinds = kinds.iter().filter(|x| **x).count();
    if n_kinds == 0 {
        return v;
    }
    if n_kinds > 1 {
        let mut words = Vec::new();
        for (n, one, many) in [
            (k.devices.len(), "device", "devices"),
            (k.aids.len(), "reference arrow", "reference arrows"),
            (k.boxes.len(), "location box", "location boxes"),
            (k.outlines.len(), "device outline", "device outlines"),
            (k.single_lines.len(), "single-line feed or busbar", "single-line feeds and busbars"),
            (k.wires.len(), "wire", "wires"),
            (k.lines.len(), "line", "lines"),
            (k.cables.len(), "cable", "cables"),
            (k.references.len(), "reference", "references"),
        ] {
            if n > 0 {
                words.push(format!("{n} {}", if n == 1 { one } else { many }));
            }
        }
        let total = k.devices.len()
            + k.aids.len()
            + k.boxes.len()
            + k.outlines.len()
            + k.single_lines.len()
            + k.wires.len()
            + k.lines.len()
            + k.cables.len()
            + k.references.len();
        v.sections.push(Section {
            title: format!("ECAD · {total} OBJECTS"),
            kind: ecad_electrical::properties::SectionKind::Objects,
            target: None,
            rows: Vec::new(),
            note: Some(format!("{}. Select one kind to edit.", words.join(", "))),
            buttons: Vec::new(),
        });
        return v;
    }
    if !k.devices.is_empty() {
        v = devices_view(p, &k.devices, k.symbol);
        v.deps.insert(ObjectRef::Page(page));
    } else if !k.boxes.is_empty() {
        // An aid has no `ObjectRef`, so an aid op rebuilds the view
        // (`ecad_electrical::properties::view`). Devices inside and tags: its page and the list.
        v.deps.insert(ObjectRef::Project);
        for b in &k.boxes {
            v.deps.extend(doc.representations_of(Subject::Aid(*b)).map(|(_, r)| ObjectRef::Page(r.page)));
        }
        match k.boxes.iter().copied().collect::<Vec<_>>().as_slice() {
            [b] => {
                // Its computed inside temperature reads every device's heat and load: any device or
                // wire (enclosures and settings rebuild it through the project).
                if ecad_electrical::properties::box_shows_heat(doc, *b) {
                    v.deps.extend(doc.devices().keys().map(|c| ObjectRef::Device(*c)));
                    v.deps.extend(doc.wires().keys().map(|w| ObjectRef::Wire(*w)));
                }
                let tree = p.derived().kept_power().map(|x| x.tree());
                v.sections.push(box_section(doc, &ecad_drawing_style::REGISTRY, *b, tree));
            }
            many => v.sections.push(Section {
                title: format!("ECAD · {} LOCATION BOXES", many.len()),
                kind: ecad_electrical::properties::SectionKind::Objects,
                target: None,
                rows: Vec::new(),
                note: Some("Select one location box to edit.".into()),
                buttons: Vec::new(),
            }),
        }
    } else if !k.outlines.is_empty() {
        // Its device's tag is shown.
        let devices = k.outlines.iter().filter_map(|a| ecad_electrical::locations::outlines::outline_values(doc, *a)).map(|o| o.device);
        v.deps.extend(devices.map(ObjectRef::Device));
        if let [a] = k.outlines.iter().copied().collect::<Vec<_>>().as_slice() {
            v.sections.push(outline_section(doc, *a));
        } else {
            v.sections.push(Section {
                title: format!("ECAD · {} DEVICE OUTLINES", k.outlines.len()),
                kind: ecad_electrical::properties::SectionKind::Objects,
                target: None,
                rows: Vec::new(),
                note: Some("Select one outline to edit.".into()),
                buttons: Vec::new(),
            });
        }
    } else if !k.single_lines.is_empty() {
        // A cable's tag is shown, and its type's conductors.
        let cables = k.single_lines.iter().filter_map(|a| ecad_electrical::single_line::of_aid(doc, *a)?.as_line()?.cable);
        v.deps.extend(cables.map(ObjectRef::Cable));
        if let [a] = k.single_lines.iter().copied().collect::<Vec<_>>().as_slice() {
            v.sections.extend(ecad_electrical::properties::single_line_section(doc, *a));
        } else {
            v.sections.push(Section {
                title: format!("ECAD · {} SINGLE-LINE OBJECTS", k.single_lines.len()),
                kind: ecad_electrical::properties::SectionKind::Objects,
                target: None,
                rows: Vec::new(),
                note: Some("Select one line or busbar to edit.".into()),
                buttons: Vec::new(),
            });
        }
    } else if !k.aids.is_empty() {
        // An aid has no `ObjectRef`, so an aid op rebuilds the view
        // (`ecad_electrical::properties::view`): the Other ends row names its partners'
        // places, on their pages.
        for a in &k.aids {
            let partners = ecad_electrical::continuations::name_of(doc, *a).map(|n| doc.continuations_named(&n)).unwrap_or_default();
            for o in partners.into_iter().chain(doc.linked_arrow(*a)).chain([*a]) {
                v.deps.extend(doc.representations_of(Subject::Aid(o)).map(|(_, r)| ObjectRef::Page(r.page)));
            }
        }
        v.sections.push(ecad_electrical::properties::continuation_section(doc, &k.aids, k.aid_symbol));
    } else if let [w] = k.wires.iter().copied().collect::<Vec<_>>().as_slice() {
        v.deps.insert(ObjectRef::Wire(*w));
        v.deps.extend(doc.cables_of(*w).into_iter().map(ObjectRef::Cable));
        // From and To name each end's device and connection point: a renamed device, or a
        // connection point added or removed, changes them.
        let ends = doc.wires().get(w).map(|c| c.ends.to_vec()).unwrap_or_default();
        v.deps.extend(ends.iter().filter_map(|t| doc.connection_points().get(t)).filter_map(|t| t.device()).map(ObjectRef::Device));
        // The number, potential and Net block read the whole net: its conductors and
        // the devices (junctions and continuations included) at its connection points.
        let conn = doc.connectivity();
        if let Some(net) = conn.net_of_conductor(*w).and_then(|id| conn.net(id)) {
            v.deps.extend(net.wires.iter().map(|c| ObjectRef::Wire(*c)));
            v.deps.extend(
                net.connection_points.iter().filter_map(|t| doc.connection_points().get(t)).filter_map(|t| t.device()).map(ObjectRef::Device),
            );
        }
        v.sections.push(wire_section(doc, *w));
    } else if let [r] = k.lines.iter().copied().collect::<Vec<_>>().as_slice() {
        // Its potential is kept on the route, which has no object of its own: its page stands for it.
        v.deps.extend(doc.routes().get(r).map(|x| ObjectRef::Page(x.page)));
        v.sections.push(ecad_electrical::properties::line_section(doc, *r));
    } else if let [c] = k.cables.iter().copied().collect::<Vec<_>>().as_slice() {
        v.deps.insert(ObjectRef::Cable(*c));
        v.sections.push(cable_section(doc, *c));
    } else if let [r] = k.references.iter().copied().collect::<Vec<_>>().as_slice() {
        if let Some(Subject::Cable(c)) = doc.representations().get(r).map(|x| x.subject) {
            v.deps.insert(ObjectRef::Cable(c));
            // "Other ends" name each partner's page number and its sheet's zones.
            let references = ecad_model::connectivity::derive::cable_references_of(doc, &BTreeSet::from([c]));
            v.deps.extend(references.iter().map(|x| ObjectRef::Page(x.page)));
        }
        v.deps.insert(ObjectRef::Page(page));
        v.sections.push(reference_section(doc, *r));
    } else {
        let n = k.wires.len() + k.lines.len() + k.cables.len() + k.references.len();
        v.sections.push(Section {
            title: format!("ECAD · {n} OBJECTS"),
            kind: ecad_electrical::properties::SectionKind::Objects,
            target: None,
            rows: Vec::new(),
            note: Some("Select one wire, line, cable or reference to see its properties.".into()),
            buttons: Vec::new(),
        });
    }
    v
}
