//! What is under the cursor, for the wheel: the object's [`ObjectKind`], its
//! IDs and the name its chip shows. Built from the hover lookups the page already has (the
//! handle map, the terminal capture, the cable reference ends); read only.
//!
//! # Semantics
//! In order: a selection of more than one object that holds the picked one is **mixed**; a cable
//! reference end under the cursor is a **reference**; a wire's end within the aperture is a
//! **wire end**; a terminal strip's terminal within the aperture is a **terminal**; otherwise the
//! picked drawing object decides through the handle map (a device's symbol, a wire, a cable, a
//! tag or label, a cross-reference). Plain geometry is **mixed** (move, copy, turn, delete), free
//! text is **text**, and no object is the **empty page**.

use crate::ProjectError;
use ecad_canvas::Session;
use ecad_canvas::doc::Handle;
use ecad_canvas::geom::Vec2;
use ecad_model::objects::panel_labels::Labelled;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, PageId, RepresentationId, RouteId, Subject, WireId};

use crate::pointer::pick::{capture, pick, pixel, pt, read};
use crate::project::{Mapped, Project};
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_electrical::terminal_strips::terminal_blocks::connection_point_name;

/// The object a wheel was opened on.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub kind: ObjectKind,
    pub page: Option<PageId>,
    /// The point the wheel opened at (drawing units).
    pub at: [f64; 2],
    /// What the wheel's chip names: `-K01`, `wire 24V-05`, `Page 3`.
    pub name: String,
    pub component: Option<DeviceId>,
    pub conductor: Option<WireId>,
    /// The drawn line (route) clicked, and for a wire end which of its ends.
    pub route: Option<RouteId>,
    pub end: Option<End>,
    pub cable: Option<CableId>,
    pub connection_point: Option<ConnectionPointId>,
    pub representation: Option<RepresentationId>,
    /// The object's drawn handles on the page (what a selection-based action selects).
    pub handles: Vec<Handle>,
    /// A text that is free text (not a tag or label the project generates).
    pub free_text: bool,
    /// A device's symbols on other pages; a cable's references.
    pub others: usize,
    /// `at` is where the person pointed (the wheel's right-click), so a form may take it as its
    /// click; otherwise (a key or Ctrl+Space on the selection) the object is given by its handle.
    pub pointed: bool,
    /// A device's representation clicked is a drawing (from Convert
    /// to Device), so its wheel offers Make symbol where a symbol's offers Edit symbol.
    pub drawn: bool,
    /// The device is a PLC slot, so its wheel offers Flip where another device's offers Rotate.
    pub plc_slot: bool,
    /// The number of the jumper bar whose line was clicked; `component` is its strip.
    pub jumper_bar: Option<u32>,
    /// The continuation whose arrow, or an arrow's reference, was clicked.
    pub arrow: Option<ecad_model::AidId>,
    /// The rail, trunking, cut-out, dimension or busbar of a panel clicked.
    pub panel_item: Option<ecad_model::PanelItemId>,
    /// Several objects are selected and every one is a wire's (its line, its number, its dots).
    pub wires: bool,
}

impl Target {
    /// A target of `kind` at `at` with nothing else known.
    pub fn new(kind: ObjectKind, at: [f64; 2], name: impl Into<String>) -> Self {
        Target {
            kind,
            page: None,
            at,
            name: name.into(),
            component: None,
            conductor: None,
            route: None,
            end: None,
            cable: None,
            connection_point: None,
            representation: None,
            handles: Vec::new(),
            free_text: false,
            others: 0,
            pointed: false,
            drawn: false,
            plc_slot: false,
            arrow: None,
            jumper_bar: None,
            panel_item: None,
            wires: false,
        }
    }
}

/// The target under `cursor` on the active page, or why there is none (off an ECAD page, busy).
pub fn under_cursor(s: &Session, cursor: Vec2) -> Result<Target, ProjectError> {
    let px = pixel(s).ok_or(ProjectError::refused("the page is not shown"))?;
    let aperture = px * s.settings.aperture.max(1.0);
    let picked = pick(s, cursor);
    let free_text = picked.is_some_and(|h| s.doc().ok().and_then(|d| d.entity(h).map(|e| e.kind.text().is_some())).unwrap_or(false));
    let selection = s.selection();
    let uid = s.state().map_err(|e| ProjectError::refused(e.to_string()))?.uid;
    let mut t = read(s, |p, _| Ok(classify(p, uid, cursor, aperture, picked, &selection, free_text)))?;
    t.pointed = true;
    Ok(t)
}

/// Most handles a mixed target carries (a large selection keeps the first).
pub const MAX_HANDLES: usize = 10_000;

/// The target at `cursor` on page drawing `uid` (see the module's semantics). `picked` is the
/// drawing object under the pick box, `free_text` whether it is a text entity. Read only.
pub fn classify(p: &Project, uid: u64, cursor: Vec2, aperture: f64, picked: Option<Handle>, selection: &[Handle], free_text: bool) -> Target {
    let at = [cursor.x, cursor.y];
    let Some(page) = p.page_of(uid) else { return Target::new(ObjectKind::EmptyPage, at, "page") };
    let doc = p.ledger.document();
    let page_name = format!("Page {}", ecad_electrical::references::cables::page_number(doc, page));
    let mut t = Target::new(ObjectKind::EmptyPage, at, page_name);
    t.page = Some(page);
    let Some(view) = p.pages.get(&page) else { return t };
    let map = &view.map;
    // The lines of one thing on a panel, all selected by a go to, are that thing.
    let panel_object = |h: &Handle| match map.get(*h) {
        Some(Mapped::Panel(o)) => Some(o),
        _ => None,
    };
    // So are a symbol, a feed or a busbar of a single-line page and its texts, which a click takes together.
    let single_line = |h: &Handle| {
        let rep = match map.get(*h)? {
            Mapped::Item(i) => doc.representation_of_item(i)?.0,
            Mapped::DeviceReference(r) => r,
            _ => return None,
        };
        ecad_electrical::single_line::of_rep(doc, rep).map(|_| rep)
    };
    let is_one = || {
        selection.first().is_some_and(|first| match (panel_object(first), single_line(first)) {
            (Some(o), _) => selection.iter().all(|h| panel_object(h) == Some(o)),
            (None, Some(r)) => selection.iter().all(|h| single_line(h) == Some(r)),
            (None, None) => false,
        })
    };
    if selection.len() > 1 && picked.is_some_and(|h| selection.contains(&h)) && !is_one() {
        t.kind = ObjectKind::Mixed;
        t.name = format!("{} objects", selection.len());
        t.handles = selection.iter().take(MAX_HANDLES).copied().collect();
        t.wires = selection.iter().all(|h| match map.get(*h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).is_some_and(|(_, r)| matches!(r.subject, Subject::Route(_) | Subject::Wire(_))),
            Some(Mapped::Label(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_)) => true,
            _ => false,
        });
        return t;
    }
    let c = pt(cursor);
    let ok_aperture = aperture.is_finite() && aperture > 0.0 && crate::pointer::pick::in_range(cursor);
    // A cable reference end (its point or text) wins over the wire running into it.
    if ok_aperture && let Some(r) = crate::references::draw::cables::reference_at(doc, page, c, aperture) {
        return reference(doc, map, page, t, r);
    }
    // A wire's end within the aperture.
    if ok_aperture {
        let mut best: Option<(f64, RouteId, End)> = None;
        for (r, a, b) in ecad_electrical::wires::routes::route_ends(doc, page) {
            for (end, p_) in [(End::A, a), (End::B, b)] {
                let d = p_.dist(c);
                if d <= aperture && best.is_none_or(|(x, _, _)| d < x) {
                    best = Some((d, r, end));
                }
            }
        }
        if let Some((_, r, end)) = best {
            let w = ecad_electrical::wires::routes::wire_of_route(doc, r);
            t.kind = ObjectKind::WireEnd;
            t.conductor = w;
            t.route = Some(r);
            t.end = Some(end);
            t.name = match w {
                Some(w) => format!("end of {}", ecad_electrical::wires::words::wire_called(doc, w)),
                None => "end of a wire line".into(),
            };
            t.handles = crate::checks::handles_of(p, page, ecad_electrical::checks::Object::Route(r));
            return t;
        }
    }
    // A terminal strip's terminal within the aperture.
    if ok_aperture
        && let Some(cap) = capture(p, page, cursor, aperture)
        && let Some(strip) = ecad_electrical::terminal_strips::strip_of_connection_point(doc, cap.connection_point)
    {
        return connection_point(p, page, t, strip, Some(cap.connection_point));
    }
    let Some(h) = picked else { return t };
    // A slot frame's part stands for the slot, through its symbol; a node overview's for the overview, through its point;
    // a text of a single-line page for what it is beside.
    let h = match map.get(h) {
        Some(Mapped::DeviceReference(r))
            if ecad_electrical::plc::draw::is_frame_rep(doc, r)
                || ecad_electrical::plc::drawn_overview::is_overview(doc, r)
                || ecad_electrical::single_line::of_rep(doc, r).is_some() =>
        {
            doc.representations().get(&r).and_then(|x| x.items.first()).and_then(|i| map.item(*i)).unwrap_or(h)
        }
        // A T's dot, and the name at an open end, stand for the line that ends there.
        Some(Mapped::Tee(r) | Mapped::EndName(r) | Mapped::WireOrder(r)) => {
            ecad_electrical::wires::routes::route_item(doc, r).and_then(|(_, i, _)| map.item(i)).unwrap_or(h)
        }
        _ => h,
    };
    // A panel label stands for what it labels.
    let labelled = match map.get(h) {
        Some(Mapped::Panel(crate::panel::draw::PanelObject::Label(k))) => match k.of {
            Labelled::Footprint(r) => Some(Mapped::Panel(crate::panel::draw::PanelObject::Footprint(r))),
            Labelled::Item(i) => Some(Mapped::Panel(crate::panel::draw::PanelObject::Item(i))),
            Labelled::Enclosure => None,
        },
        m => m,
    };
    match labelled {
        None if matches!(map.get(h), Some(Mapped::Panel(_))) => {}
        None => drafted(&mut t, h, free_text),
        Some(Mapped::Frame(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_)) => {}
        // A footprint is its device, its outline the handles, with the footprint's own wheel; a panel item
        // is named as Checks names it. A face is its enclosure.
        Some(Mapped::Panel(crate::panel::draw::PanelObject::Footprint(rep))) => {
            if let Some(Subject::Device(c)) = doc.representations().get(&rep).map(|r| r.subject) {
                let mut t = device(p, page, t, c, Some(rep));
                t.kind = ObjectKind::Footprint;
                t.handles = map.panel_handles(crate::panel::draw::PanelObject::Footprint(rep));
                return t;
            }
        }
        Some(Mapped::Panel(crate::panel::draw::PanelObject::Item(i))) => {
            if let Some(it) = doc.panel_items().get(&i) {
                // A busbar is its device, with a panel item's wheel.
                if let Some(d) = it.busbar() {
                    t = device(p, page, t, d, None);
                }
                let own = it.busbar().map(|_| t.name.clone());
                t.kind = ObjectKind::PanelItem;
                t.panel_item = Some(i);
                let run = ecad_electrical::panel::checks::run_numbers(doc, it.enclosure).into_iter().find(|(r, _)| *r == i).map(|(_, n)| n);
                t.name = own.or(run).unwrap_or_else(|| {
                    match it.kind {
                        ecad_model::objects::panel::PanelItemKind::CutOut { .. } => "Cut-out",
                        _ => "Dimension",
                    }
                    .to_string()
                });
                t.handles = map.panel_handles(crate::panel::draw::PanelObject::Item(i));
            }
        }
        Some(Mapped::Panel(face @ (crate::panel::draw::PanelObject::Face(e, _) | crate::panel::draw::PanelObject::Depth(e, _)))) => {
            if let Some(enclosure) = doc.enclosures().get(&e) {
                t.kind = ObjectKind::Enclosure;
                t.name = ecad_electrical::panel::checks::code(doc, enclosure);
                t.handles = map.panel_handles(face);
            }
        }
        Some(Mapped::Panel(_)) => {}
        // An image has what any drawing has: turn, delete, copy.
        Some(Mapped::Image(i)) => {
            if let Some(image) = doc.placed_images().get(&i).and_then(|x| doc.images().get(&x.image)) {
                t.kind = ObjectKind::Mixed;
                t.name = format!("image {}", image.name);
                t.handles = vec![h];
            }
        }
        Some(Mapped::RefText(r) | Mapped::DeviceReference(r)) => return reference(doc, map, page, t, r),
        Some(Mapped::Fan(k)) => match map.reference_of(h) {
            Some(r) => return reference(doc, map, page, t, r),
            None => return cable(p, page, t, k),
        },
        Some(Mapped::Tag(r)) => {
            t.kind = ObjectKind::Text;
            t.representation = Some(r);
            t.handles = vec![h];
            if let Some(Subject::Device(c)) = doc.representations().get(&r).map(|x| x.subject) {
                t.component = Some(c);
                let single_line = ecad_electrical::single_line::drawn_symbols(doc, c).iter().filter(|s| s.page != page).count();
                t.others = doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page != page).count() + single_line;
                t.name = format!("tag of {}", ecad_electrical::devices::tags::tag_words(doc, c));
            } else {
                t.name = "tag".into();
            }
        }
        Some(Mapped::Label(w)) => {
            t.kind = ObjectKind::Text;
            t.conductor = Some(w);
            t.name = format!("label of {}", ecad_electrical::wires::words::wire_called(doc, w));
            t.handles = vec![h];
        }
        Some(Mapped::JumperBar(strip, n)) => {
            t.jumper_bar = Some(n);
            return connection_point(p, page, t, strip, None);
        }
        Some(Mapped::SymbolLink(c, group)) => {
            let mut t = device(p, page, t, c, None);
            t.kind = ObjectKind::SymbolLink;
            t.representation = doc.devices().get(&c).and_then(|d| d.symbol_links.get(usize::try_from(group).ok()?)?.symbols.first().copied());
            t.name = format!("link of {}", t.name);
            return t;
        }
        Some(Mapped::Marker(rep, term)) => match ecad_electrical::terminal_strips::strip_of_connection_point(doc, term) {
            Some(strip) => return connection_point(p, page, t, strip, Some(term)),
            None => {
                if let Some(Subject::Device(c)) = doc.representations().get(&rep).map(|r| r.subject) {
                    return device(p, page, t, c, Some(rep));
                }
            }
        },
        Some(Mapped::Item(i)) => match doc.representation_of_item(i) {
            Some((rid, r)) if ecad_electrical::references::cables::is_reference(r) => return reference(doc, map, page, t, rid),
            Some((rid, r)) => match r.subject {
                Subject::Device(c) if ecad_electrical::terminal_strips::strip_of(doc, c).is_some() => {
                    t.representation = Some(rid);
                    return connection_point(p, page, t, c, None);
                }
                Subject::Device(c) => return device(p, page, t, c, Some(rid)),
                Subject::Wire(w) => {
                    t.kind = ObjectKind::Wire;
                    t.conductor = Some(w);
                    t.name = ecad_electrical::wires::words::wire_called(doc, w);
                    t.handles = crate::checks::handles_of(p, page, ecad_electrical::checks::Object::Wire(w));
                }
                Subject::Cable(k) => return cable(p, page, t, k),
                Subject::Route(r) => {
                    let w = ecad_electrical::wires::routes::wire_of_route(doc, r);
                    t.kind = ObjectKind::Wire;
                    t.conductor = w;
                    t.route = Some(r);
                    t.name = w.map_or_else(|| "wire line".into(), |w| ecad_electrical::wires::words::wire_called(doc, w));
                    t.handles = crate::checks::handles_of(p, page, ecad_electrical::checks::Object::Route(r));
                }
                // A revision cloud is moved, copied and deleted as any drawn outline.
                Subject::Aid(a) if doc.aids().get(&a).is_some_and(|x| x.as_cloud().is_some()) => {
                    t.kind = ObjectKind::Mixed;
                    t.name = "revision cloud".into();
                    t.handles = vec![h];
                }
                // A drawing aid (a continuation arrow, a location box) is its own
                // kind; its handles are its own.
                Subject::Aid(a) => {
                    t.kind = ObjectKind::Aid;
                    t.representation = Some(rid);
                    t.arrow = ecad_electrical::continuations::continuation(doc, a).map(|_| a);
                    t.name = match ecad_electrical::locations::boxes_on(doc, page).into_iter().find(|b| b.aid == a) {
                        Some(b) => format!("location box {}", ecad_electrical::locations::label_of(&b).0),
                        None if let Some(o) = ecad_electrical::locations::outlines::outline_values(doc, a) => {
                            format!("outline of {}", ecad_electrical::locations::outlines::device_words(doc, o.device))
                        }
                        None if let Some(node) = ecad_electrical::plc::drawn_overview::node_shown(doc, a) => {
                            format!("overview of {}", ecad_electrical::locations::outlines::device_words(doc, node))
                        }
                        None if let Some(s) = ecad_electrical::single_line::of_aid(doc, a) => ecad_electrical::single_line::called(doc, s),
                        None => format!("reference {}", ecad_electrical::continuations::display_name(doc, a)),
                    };
                    let map = p.pages.get(&page).map(|v| &v.map);
                    t.handles = r.items.iter().filter_map(|i| map.and_then(|m| m.item(*i))).collect();
                }
            },
            // A text or a line a person drew, of no device.
            None => drafted(&mut t, h, free_text),
        },
    }
    t
}

/// `t` as what a person drew that stands for no device: a text of their own, or a drawing.
fn drafted(t: &mut Target, h: Handle, free_text: bool) {
    t.kind = if free_text { ObjectKind::Text } else { ObjectKind::Mixed };
    t.free_text = free_text;
    t.name = if free_text { "text" } else { "drawing" }.into();
    t.handles = vec![h];
}

fn device(p: &Project, page: PageId, mut t: Target, c: DeviceId, rep: Option<RepresentationId>) -> Target {
    let doc = p.ledger.document();
    t.kind = ObjectKind::Device;
    t.component = Some(c);
    t.representation = rep;
    t.name = ecad_electrical::devices::tags::tag_shown_of(doc, c).unwrap_or_else(|| "component".to_string());
    let map = p.pages.get(&page).map(|v| &v.map);
    // The symbol clicked (its outline), so turning or copying acts on that symbol only.
    t.handles = rep
        .and_then(|r| doc.representations().get(&r))
        .map(|r| r.items.iter().filter_map(|i| map.and_then(|m| m.item(*i))).collect())
        .unwrap_or_default();
    t.others = doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page != page).count();
    t.drawn = rep.and_then(|r| doc.representations().get(&r)).is_some_and(|r| r.form == ecad_model::Form::Drawn);
    t.plc_slot = ecad_electrical::plc::slot_kind_of(doc, c).is_some();
    t
}

fn connection_point(p: &Project, page: PageId, mut t: Target, strip: DeviceId, term: Option<ConnectionPointId>) -> Target {
    let doc = p.ledger.document();
    t.kind = ObjectKind::TerminalBlock;
    t.component = Some(strip);
    t.connection_point = term;
    let tag = ecad_electrical::devices::tags::tag_words(doc, strip);
    t.name = match term {
        // A connector pin is named by its half (`-X10.S:3`).
        Some(x) => ecad_electrical::connectors::pin_name(doc, x).unwrap_or_else(|| format!("{tag}:{}", connection_point_name(doc, x))),
        None => tag,
    };
    let map = p.pages.get(&page).map(|v| &v.map);
    // A terminal's own symbol (its marker's representation).
    t.handles = term
        .and_then(|x| {
            doc.representations_of(Subject::Device(strip))
                .filter(|(_, r)| r.page == page)
                .find_map(|(rid, r)| map.and_then(|m| m.marker(rid, x)).map(|h| (h, r)))
        })
        .map(|(h, r)| {
            let mut v: Vec<Handle> = r.items.iter().filter_map(|i| map.and_then(|m| m.item(*i))).collect();
            v.push(h);
            v
        })
        .unwrap_or_default();
    t
}

fn cable(p: &Project, page: PageId, mut t: Target, k: CableId) -> Target {
    let doc = p.ledger.document();
    t.kind = ObjectKind::Cable;
    t.cable = Some(k);
    t.name = ecad_electrical::devices::tags::cable_tag_shown_of(doc, k).unwrap_or_else(|| "cable".to_string());
    t.handles = crate::checks::handles_of(p, page, ecad_electrical::checks::Object::Cable(k));
    t.others = doc.representations_of(Subject::Cable(k)).filter(|(_, r)| ecad_electrical::references::cables::is_reference(r)).count();
    t
}

fn reference(doc: &Document, map: &crate::project::HandleMap, page: PageId, mut t: Target, r: RepresentationId) -> Target {
    t.kind = ObjectKind::Reference;
    t.representation = Some(r);
    if let Some(rep) = doc.representations().get(&r) {
        match rep.subject {
            Subject::Cable(k) => t.cable = Some(k),
            Subject::Device(c) => t.component = Some(c),
            Subject::Aid(a) => t.arrow = ecad_electrical::continuations::continuation(doc, a).map(|_| a),
            Subject::Wire(_) | Subject::Route(_) => {}
        }
        if rep.page == page {
            t.handles = rep.items.iter().filter_map(|i| map.item(*i)).collect();
        }
    }
    t.name =
        ecad_electrical::references::cables::hover_lines(doc, r).and_then(|l| l.into_iter().next()).map_or_else(|| "reference".into(), |l| l.text);
    t
}
