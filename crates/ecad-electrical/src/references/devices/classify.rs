//! Which objects a representation belongs to and what it is in them: groups, classes, devices and their drawn poles.

use ecad_model::objects::devices::PoleKind;

use crate::symbols::StarterKey;
use ecad_model::{CableId, DeviceId, Document, Form, PageId, Pt, Representation, RepresentationId, Subject};

// ---------------------------------------------------------------- classes

/// The objects whose representations may point at each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Cable(CableId),
    Device(DeviceId),
    /// The continuation arrows of one name, keyed by the lowest component ID
    /// among them. Its edges are implicit: every member shows every other.
    Continuation(ecad_model::AidId),
}

/// What a member of a group is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// A cable reference end.
    End,
    /// A device's head: its exclusive symbol.
    Head,
    /// A symbol with contact poles, or a part of an electronic circuit protector drawn apart (a channel, its reset input).
    Child,
    /// A connector half's whole-half symbol. A
    /// pin-only half has none.
    Half(crate::symbols::Side),
    /// Any other connector symbol, by the side it draws.
    Pin(crate::symbols::Side),
    /// A continuation arrow's symbol.
    Arrow,
    /// Anything else (no edges).
    Other,
}

/// The class of a component representation by its symbol alone (a second head is made `Other`
/// by [`device`]): a head by its type ([`crate::symbols::reps::rep_type`]), a child when its symbol carries
/// poles.
pub(crate) fn raw_class(doc: &Document, r: &Representation) -> Class {
    if crate::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Head {
        return Class::Head;
    }
    match crate::devices::tags::rep_starter(doc, r) {
        Some(s) if !s.poles.is_empty() || matches!(s.key, StarterKey::Ecpchannel | StarterKey::Ecpreset) => Class::Child,
        _ => Class::Other,
    }
}

// ---------------------------------------------------------------- a device's structure

/// One drawn pole.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnPole {
    pub rep: RepresentationId,
    /// Two labels, or three for a change-over (common, NC side, NO side).
    pub labels: Vec<String>,
    /// The points themselves, which two contact blocks may mark alike.
    pub points: Vec<ecad_model::ConnectionPointId>,
    pub kind: PoleKind,
    pub power: bool,
    /// A channel of an electronic circuit protector, from its feed to its output: no contact, so no part offers it.
    pub channel: bool,
    pub page: PageId,
    /// Its symbol's anchor, when it can be located.
    pub at: Option<Pt>,
    /// Its device's description, printed beside its rows where the table shows descriptions.
    pub description: Option<String>,
}

/// A device as the reference rule sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub component: DeviceId,
    /// Its head ([`crate::symbols::reps::head`]: the first head symbol in book order, then top-left; never
    /// by ID or placement order).
    pub head: Option<RepresentationId>,
    /// A switch worked by hand: its lead block ([`crate::symbols::reps::lead`]), whose place its blocks on other
    /// pages show. `None` when it has a head.
    pub lead: Option<RepresentationId>,
    /// Its children, in ID order.
    pub children: Vec<RepresentationId>,
    /// Its drawn poles, children in ID order, each child's poles in its connection point order.
    pub poles: Vec<DrawnPole>,
}

impl Device {
    /// Whose place child `rep`'s text shows: the head; else, for a block of a switch worked by hand on a page
    /// other than its lead's, the lead (blocks drawn beside the lead need none).
    pub fn shown_by(&self, doc: &Document, rep: RepresentationId) -> Option<RepresentationId> {
        if !self.children.contains(&rep) {
            return None;
        }
        if self.head.is_some() {
            return self.head;
        }
        let lead = self.lead.filter(|l| *l != rep)?;
        let page = |r: RepresentationId| doc.representations().get(&r).map(|x| x.page);
        (page(lead)? != page(rep)?).then_some(lead)
    }
}

/// Whether device `c`'s main symbol is a coil: a relay, contactor or timer worked by one.
pub fn has_coil(doc: &Document, c: DeviceId) -> bool {
    use ecad_model::objects::devices::Operator;
    matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(ecad_model::DeviceType::Switching(s)) if matches!(s.operator, Operator::Coil(_)))
}

/// Whether device `c` can have a contact table beside its main symbol: a switching device, or any other with contacts
/// drawn or offered (a breaker's auxiliary contact, a power supply's DC OK).
pub fn takes_contact_table(doc: &Document, dev: &Device) -> bool {
    dev.head.is_some()
        && (!dev.children.is_empty()
            || matches!(doc.devices().get(&dev.component).map(|d| &d.device_type), Some(ecad_model::DeviceType::Switching(_)))
            || super::parse::offer_of(doc, dev.component).is_some())
}

/// The anchor of a representation: a symbol's insertion point, else the
/// middle of its connection points.
pub fn anchor(doc: &Document, r: &Representation) -> Option<Pt> {
    if r.form == Form::Symbol {
        let (_, pl) = crate::devices::tags::rep_definition(doc, r)?;
        return (pl.is_valid() && pl.origin.is_finite()).then_some(pl.origin);
    }
    let pts: Vec<Pt> = r.connection_points.values().copied().filter(|p| p.is_finite()).collect();
    if pts.is_empty() {
        return None;
    }
    let (lo, hi) = bounds(&pts)?;
    Some(Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0))
}

pub(super) fn bounds(pts: &[Pt]) -> Option<(Pt, Pt)> {
    let first = *pts.first()?;
    let (mut lo, mut hi) = (first, first);
    for p in pts {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// The page positions of a representation's connection points, in its definition's connection point
/// order.
pub fn connection_point_points(doc: &Document, c: DeviceId, r: &Representation) -> Vec<(ecad_model::ConnectionPointId, Pt)> {
    let shown = crate::devices::merge::shown_connection_points(doc, c, r);
    match (&r.form, crate::devices::tags::rep_definition(doc, r)) {
        (Form::Symbol, Some((_, pl))) if pl.is_valid() => shown.into_iter().map(|(t, p)| (t, pl.apply(p))).filter(|(_, p)| p.is_finite()).collect(),
        (Form::Symbol, _) => Vec::new(),
        (Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. }, _) => shown,
        (Form::Footprint(_), _) => Vec::new(),
    }
}

/// Device `c`'s head: the first on a page with checks and references on.
pub(crate) fn head_of(doc: &Document, c: DeviceId) -> Option<RepresentationId> {
    crate::symbols::reps::heads(doc, c)
        .into_iter()
        .find(|h| doc.representations().get(h).is_some_and(|r| ecad_model::document::sheet::page_checks(doc, r.page)))
}

/// Device `c` as the reference rule sees it: O(its representations).
pub fn device(doc: &Document, c: DeviceId) -> Device {
    let head = head_of(doc, c);
    let mut children = Vec::new();
    let mut poles = Vec::new();
    let description = doc.devices().get(&c).and_then(|d| d.description.as_ref()).map(ToString::to_string);
    for (rid, r) in doc.representations_of(Subject::Device(c)) {
        // A symbol on a Plain page has no references.
        if !ecad_model::document::sheet::page_checks(doc, r.page) {
            continue;
        }
        if raw_class(doc, r) != Class::Child {
            continue;
        }
        children.push(rid);
        let Some(s) = crate::devices::tags::rep_starter(doc, r) else { continue };
        let pts = crate::devices::merge::shown_connection_points(doc, c, r);
        let at = anchor(doc, r);
        if s.key == StarterKey::Ecpchannel {
            let fed = doc.connection_points_of(c).find(|(_, p)| p.polarity == Some(ecad_model::Polarity::Plus));
            let ends = [fed.map(|(t, _)| t), pts.first().map(|(t, _)| *t)];
            let labels = ends.map(|t| t.map_or_else(|| "?".to_string(), |t| crate::devices::merge::label_of(doc, t))).to_vec();
            poles.push(DrawnPole {
                rep: rid,
                labels,
                points: ends.into_iter().flatten().collect(),
                kind: PoleKind::No,
                power: true,
                channel: true,
                page: r.page,
                at,
                description: description.clone(),
            });
            continue;
        }
        // Each pole takes its points in order: two, or three for a change-over (common, NC side, NO side).
        let mut next = 0;
        for (kind, power) in s.poles {
            let n = if *kind == PoleKind::Co { 3 } else { 2 };
            let labels =
                (next..next + n).map(|j| pts.get(j).map_or_else(|| "?".to_string(), |(t, _)| crate::devices::merge::label_of(doc, *t))).collect();
            let points = pts.iter().skip(next).take(n).map(|(t, _)| *t).collect();
            next += n;
            poles.push(DrawnPole {
                rep: rid,
                labels,
                points,
                kind: *kind,
                power: *power,
                channel: false,
                page: r.page,
                at,
                description: description.clone(),
            });
        }
    }
    let lead = crate::symbols::reps::lead(doc, c);
    Device { component: c, head, lead, children, poles }
}

/// A drawn contact by its connection points: two, or three for a change-over (common, NC side, NO side).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Contact {
    pub(crate) points: Vec<ecad_model::ConnectionPointId>,
    /// None for a contact of a symbol that does not say which it is.
    pub(crate) kind: Option<PoleKind>,
}

/// The contacts and poles drawn of device `c`, told by its symbols and not by the labels of its points, which two contact
/// blocks may share. The channels of an electronic circuit protector are none.
pub(crate) fn contacts(doc: &Document, c: DeviceId) -> Vec<Contact> {
    let on_a_list = |r: &Representation| ecad_model::document::sheet::page_checks(doc, r.page);
    doc.representations_of(Subject::Device(c)).filter(|(_, r)| on_a_list(r)).flat_map(|(_, r)| contacts_of_symbol(doc, c, r)).collect()
}

/// The contact or pole that a built-in symbol draws with connection point `t`, on whatever page.
pub(crate) fn contact_at(doc: &Document, t: ecad_model::ConnectionPointId) -> Option<Contact> {
    let c = doc.connection_points().get(&t)?.device()?;
    let in_symbol = |r: &Representation| contacts_of_symbol(doc, c, r).into_iter().find(|x| x.kind.is_some() && x.points.contains(&t));
    let mut listed = doc.representations_showing(t).peekable();
    if listed.peek().is_some() {
        return listed.find_map(|(_, r)| in_symbol(r));
    }
    doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.connection_points.is_empty()).find_map(|(_, r)| in_symbol(r))
}

/// The contacts and poles that symbol `r` of device `c` draws.
fn contacts_of_symbol(doc: &Document, c: DeviceId, r: &Representation) -> Vec<Contact> {
    if r.form != Form::Symbol {
        return Vec::new();
    }
    let starter = crate::devices::tags::rep_starter(doc, r);
    let plain = starter.is_none() && crate::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Contact;
    let kinds: Vec<Option<PoleKind>> = match starter {
        Some(s) if s.key != StarterKey::Ecpchannel => s.poles.iter().map(|(kind, _)| Some(*kind)).collect(),
        None if plain => vec![None],
        _ => Vec::new(),
    };
    if kinds.is_empty() {
        return Vec::new();
    }
    let points: Vec<_> = crate::devices::merge::shown_connection_points(doc, c, r).into_iter().map(|(t, _)| t).collect();
    if plain && points.len() != 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut next = points.into_iter();
    for kind in kinds {
        let n = if kind == Some(PoleKind::Co) { 3 } else { 2 };
        let points: Vec<_> = next.by_ref().take(n).collect();
        if points.len() == n {
            out.push(Contact { points, kind });
        }
    }
    out
}

/// Whether `r` is a cable reference end.
pub fn is_reference(r: &Representation) -> bool {
    r.role == ecad_model::Role::Reference && matches!(r.subject, Subject::Cable(_))
}

/// Whether the cross-reference drawn at `rep` is a head's contact table, whose parts are one selectable group.
pub fn shows_contact_table(doc: &Document, rep: RepresentationId) -> bool {
    class_in(doc, rep).is_some_and(|(_, c)| c == Class::Head)
}

/// The class of member `rid` of its group, as the index keeps it.
pub fn class_in(doc: &Document, rid: RepresentationId) -> Option<(Group, Class)> {
    let r = doc.representations().get(&rid)?;
    // A continuation arrow's symbol.
    if let Some(g) = crate::continuations::group_of_rep(doc, r) {
        return Some((g, Class::Arrow));
    }
    // A connector's members.
    if let Subject::Device(c) = r.subject
        && crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating)
    {
        return crate::connectors::ref_classes(doc, c).into_iter().find(|(x, _)| *x == rid).map(|(_, k)| (Group::Device(c), k));
    }
    // A symbol on a Plain page is in no device's group.
    if matches!(r.subject, Subject::Device(_)) && !ecad_model::document::sheet::page_checks(doc, r.page) {
        return None;
    }
    match r.subject {
        Subject::Cable(k) if is_reference(r) => Some((Group::Cable(k), Class::End)),
        Subject::Device(c) => match raw_class(doc, r) {
            Class::Head => Some((Group::Device(c), if crate::symbols::reps::head(doc, c) == Some(rid) { Class::Head } else { Class::Other })),
            Class::Child => Some((Group::Device(c), Class::Child)),
            _ => None,
        },
        _ => None,
    }
}
