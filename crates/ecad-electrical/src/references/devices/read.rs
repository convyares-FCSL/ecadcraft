//! Reading the derived references: the list, the JSON forms, go-to targets and the lines the panels show.

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use crate::devices::traits::DeviceKind;
use ecad_model::look::Look;
use ecad_model::objects::devices::TableRows;
use ecad_model::{CableId, Device as StoredDevice, DeviceId, DeviceType, Document, PageId, Pt, RepresentationId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::classify::{Class, Device, Group, anchor, device};
use super::index::RefIndex;
use super::parse::{offer_of, placement_of, rows_listed};
use super::places::Places;
use super::table::{State, counts, enters_title_block, rows, table_box, table_measured, unit};

/// Refusal of an edit of the text under a contact.
pub const TEXT_DERIVED: &str =
    "The reference text says where the coil is and goes with its contact: drag it, or hide it with Place Text (textplace).";
/// Refusal of an edit of a contact table.
pub const TABLE_DERIVED: &str = "The contact table is derived; move it with Move Mirror Table, or set it in Properties.";

// ---------------------------------------------------------------- reading

/// One reference as `references` lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub source: RepresentationId,
    pub source_page: PageId,
    pub target: RepresentationId,
    pub target_page: PageId,
    pub kind: RefKind,
    /// The contact pole it is about (`13/14`), for device references: one per pole.
    pub labels: Option<String>,
    pub text: String,
}

/// What a reference is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    /// A cable reference end shows its other end.
    Cable,
    /// A contact shows its coil.
    Contact,
    /// A contact table row shows a contact.
    Mirror,
    /// A connector half shows its mate half.
    Half,
    /// A connector pin shows its mate pin.
    Pin,
    /// A continuation arrow shows another arrow of its name.
    Continuation,
}

/// The references of the groups `groups`, in group order, then source, then target.
pub fn references(doc: &Document, idx: &RefIndex, groups: &BTreeSet<Group>) -> Vec<Reference> {
    let mut out = Vec::new();
    let mut places = Places::new(doc);
    for g in groups {
        let mut cable_texts: BTreeMap<RepresentationId, String> = BTreeMap::new();
        if let Group::Cable(k) = g {
            for r in ecad_model::connectivity::derive::cable_references_of(doc, &BTreeSet::from([*k])) {
                cable_texts.insert(r.reference, r.text);
            }
        }
        let dev = match g {
            Group::Device(c) => Some(device(doc, *c)),
            Group::Cable(_) | Group::Continuation(_) => None,
        };
        for s in idx.members(*g) {
            for t in idx.targets(s) {
                let (Some(sr), Some(tr)) = (doc.representations().get(&s), doc.representations().get(&t)) else { continue };
                let r = |kind, labels, text| Reference { source: s, source_page: sr.page, target: t, target_page: tr.page, kind, labels, text };
                // A device reference is listed once per pole: a table row per pole, and a
                // contact's text for each of its poles.
                let poles = |rep: RepresentationId| -> Vec<String> {
                    dev.iter().flat_map(|d| d.poles.iter()).filter(|p| p.rep == rep).map(|p| p.labels.join("/")).collect()
                };
                match (g, idx.member(s).map(|(_, c)| c)) {
                    (Group::Cable(_), _) => out.push(r(RefKind::Cable, None, cable_texts.get(&s).cloned().unwrap_or_default())),
                    // An arrow shows each other end's place.
                    (Group::Continuation(_), _) => out.push(r(RefKind::Continuation, None, places.text(tr.page, anchor(doc, tr)))),
                    // A connector half shows its mate half's place, a pin its
                    // mate pin's (labelled with the pin name).
                    (Group::Device(_), Some(Class::Half(_))) => out.push(r(RefKind::Half, None, places.text(tr.page, anchor(doc, tr)))),
                    (Group::Device(_), Some(Class::Pin(_))) => {
                        let name = sr
                            .connection_points
                            .keys()
                            .find_map(|t| doc.connection_points().get(t).and_then(|x| x.label.as_ref().map(ToString::to_string)));
                        out.push(r(RefKind::Pin, name, places.text(tr.page, anchor(doc, tr))));
                    }
                    (Group::Device(_), Some(Class::Head)) => {
                        let place = places.text(tr.page, anchor(doc, tr));
                        out.extend(poles(t).into_iter().map(|l| r(RefKind::Mirror, Some(l), place.clone())));
                    }
                    (Group::Device(_), _) => {
                        let place = places.text(tr.page, anchor(doc, tr));
                        out.extend(poles(s).into_iter().map(|l| r(RefKind::Contact, Some(l), place.clone())));
                    }
                }
            }
        }
    }
    out
}

/// `references`' answer: a page of references.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReferencesReply {
    /// The references of this page.
    pub references: Vec<ReferenceRow>,
    /// The `after` of the next page, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl crate::commands::run::Reply for ReferencesReply {}

/// One reference as `references` lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReferenceRow {
    /// The reference shown.
    pub source: RepresentationId,
    /// Its page's number.
    pub source_page: String,
    /// What it shows.
    pub target: RepresentationId,
    /// That one's page number.
    pub target_page: String,
    /// What the reference is.
    pub kind: RefKind,
    /// The contact pole it is about (`13/14`), or a pin's name.
    pub labels: Option<String>,
    /// The text shown.
    pub text: String,
}

/// `references {device?, cable?, page?, limit?, after?}`'s result.
///
/// Continuation rows come after the others, one per (arrow, other end), made only for
/// the window asked for: with `device`, that arrow's; with `page`, those of the arrows on the
/// page (a row whose source is elsewhere is listed from its source). O(arrows listed + rows
/// returned), never O(m²) for a name of m arrows.
///
/// # Errors
/// Unknown component, continuation, cable or page.
#[allow(clippy::too_many_arguments)]
pub fn device_references(
    doc: &Document, idx: &RefIndex, component: Option<DeviceId>, aid: Option<ecad_model::AidId>, cable: Option<CableId>, page: Option<PageId>,
    limit: usize, after: usize,
) -> Result<ReferencesReply, CmdError> {
    let groups: BTreeSet<Group> = match (component, cable) {
        // An arrow lists its other ends.
        (None, None) if let Some(a) = aid => {
            crate::continuations::continuation(doc, a).ok_or(CmdError::refused(crate::continuations::NO_SUCH_ARROW))?;
            crate::continuations::joined(doc, a).and_then(|by| crate::continuations::group_key(doc, &by)).into_iter().collect()
        }
        (Some(c), _) => {
            if !doc.devices().contains_key(&c) {
                return Err(CmdError::NotFound(ecad_model::Noun::Device));
            }
            BTreeSet::from([Group::Device(c)])
        }
        (None, Some(k)) => {
            if !doc.cables().contains_key(&k) {
                return Err(CmdError::NotFound(ecad_model::Noun::Cable));
            }
            BTreeSet::from([Group::Cable(k)])
        }
        (None, None) => match page {
            Some(p) => {
                if !doc.pages().contains_key(&p) {
                    return Err(CmdError::NotFound(ecad_model::Noun::Page));
                }
                doc.representations_on(p).filter_map(|(r, _)| idx.member(r).map(|(g, _)| g)).collect()
            }
            None => idx.groups().collect(),
        },
    };
    // Continuation rows are made per source and only for the
    // window asked for, never all m(m−1) of a name; the other groups' rows as before.
    let (cont, other): (BTreeSet<Group>, BTreeSet<Group>) = groups.into_iter().partition(|g| matches!(g, Group::Continuation(_)));
    let all: Vec<Reference> =
        references(doc, idx, &other).into_iter().filter(|r| page.is_none_or(|p| r.source_page == p || r.target_page == p)).collect();
    // The arrows whose rows are listed: the given arrow's, the arrows on `page`, or every arrow.
    let sources: Vec<(RepresentationId, usize)> = match (component, page) {
        (Some(c), _) => doc.representations_of(Subject::Device(c)).map(|(r, _)| r).collect::<Vec<_>>(),
        (None, _) if let Some(a) = aid => doc.representations_of(Subject::Aid(a)).map(|(r, _)| r).collect::<Vec<_>>(),
        (None, Some(p)) => doc.representations_on(p).map(|(r, _)| r).collect(),
        (None, None) => cont.iter().flat_map(|g| idx.members(*g)).collect(),
    }
    .into_iter()
    .filter_map(|r| match idx.member(r) {
        Some((g @ Group::Continuation(_), _)) if cont.contains(&g) => Some((r, idx.group_len(g).saturating_sub(1))),
        _ => None,
    })
    .collect();
    let total = sources.iter().fold(all.len(), |n, (_, k)| n.saturating_add(*k));
    let row = |r: &Reference| ReferenceRow {
        source: r.source,
        source_page: crate::references::cables::page_number(doc, r.source_page),
        target: r.target,
        target_page: crate::references::cables::page_number(doc, r.target_page),
        kind: r.kind,
        labels: r.labels.clone(),
        text: r.text.clone(),
    };
    let end = after.saturating_add(limit);
    let mut list: Vec<ReferenceRow> = all.iter().skip(after).take(limit).map(row).collect();
    // Walk the sources, making rows only for those that overlap [after, end).
    let mut at = all.len();
    let mut places = Places::new(doc);
    let mut ends: BTreeMap<crate::continuations::Joined, Vec<crate::continuations::End>> = BTreeMap::new();
    for (s, k) in &sources {
        if at >= end {
            break;
        }
        let next = at.saturating_add(*k);
        if next > after
            && let Some(sr) = doc.representations().get(s)
            && let Subject::Aid(c) = sr.subject
            && let Some(by) = crate::continuations::joined(doc, c)
        {
            let sorted = ends.entry(by).or_insert_with_key(|by| crate::continuations::ends_joined(doc, &mut places, by));
            let skip = after.saturating_sub(at);
            let take = end.saturating_sub(at.max(after));
            for e in sorted.iter().filter(|e| e.rep != *s).skip(skip).take(take) {
                list.push(row(&Reference {
                    source: *s,
                    source_page: sr.page,
                    target: e.rep,
                    target_page: e.page,
                    kind: RefKind::Continuation,
                    labels: None,
                    text: e.text.clone(),
                }));
            }
        }
        at = next;
    }
    Ok(ReferencesReply { references: list, next: (end < total).then_some(end) })
}

/// `contacts`' answer: a device's contact table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContactsReply {
    /// The device.
    pub device: DeviceId,
    /// Its tag, as shown.
    pub tag: Option<String>,
    /// Its tag's state, when it has one.
    pub tag_state: Option<String>,
    /// The poles it offers, as written (`2NO 1NC`).
    pub offer: Option<String>,
    /// Its head symbol (a coil), when drawn.
    pub head: Option<ContactHead>,
    /// The table's placement word (`auto`, `below`, `at 12,-30`).
    pub placement: String,
    /// Whether the placement is the device's own or the project's.
    pub placement_from: PlacementFrom,
    /// Which contacts the table prints: `used` or `all`.
    pub contact_rows: String,
    /// Whether that choice is the device's own or the project's.
    pub contact_rows_from: PlacementFrom,
    /// Every contact of the device, spare ones too whatever the table prints.
    pub rows: Vec<ContactRow>,
    /// Rows drawn beyond the offer.
    pub over: usize,
    /// The table as drawn, when it is.
    pub table: Option<DrawnTable>,
}
impl crate::commands::run::Reply for ContactsReply {}

/// A device's head symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContactHead {
    /// The symbol.
    pub representation: RepresentationId,
    /// Its page's number.
    pub page: String,
    /// Its place, in words.
    pub place: String,
}

/// Where a contact table's placement, or its choice of contacts, comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PlacementFrom {
    /// The device's own.
    Device,
    /// The project's default.
    Project,
}

/// A row of a contact table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContactRow {
    /// Its pole's labels (`13/14`).
    pub labels: String,
    /// The pole's kind (`NO`, `NC`).
    pub kind: String,
    /// `power` or `aux`.
    pub group: PoleGroup,
    /// It moves after the time of its timer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delayed: bool,
    /// Drawn, spare or over.
    pub state: State,
    /// The contact that draws it.
    pub representation: Option<RepresentationId>,
    /// Its place (none for a spare row).
    pub place: Option<String>,
    /// Its device's description, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A pole's group in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PoleGroup {
    /// A power pole.
    Power,
    /// An auxiliary pole.
    Aux,
}

/// A contact table as drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DrawnTable {
    /// The top centre of its bar, in the project's length unit.
    pub top: [f64; 2],
    /// Its box's bottom, in the project's length unit.
    pub bottom: f64,
    /// Its placement word.
    pub placement: String,
}

/// `contacts {device}`'s result.
///
/// # Errors
/// Unknown component.
pub fn contacts_measured(doc: &Document, c: DeviceId, m: &dyn Look) -> Result<ContactsReply, CmdError> {
    if !doc.devices().contains_key(&c) {
        return Err(CmdError::NotFound(ecad_model::Noun::Device));
    }
    let dev = device(doc, c);
    let offer = offer_of(doc, c);
    let stored = offer.as_ref().map(|(t, _)| t.clone());
    let mut places = Places::new(doc);
    let rows = rows(&mut places, &dev, offer.as_ref().map(|(_, o)| o.as_slice()));
    let over = rows.iter().filter(|r| r.state == State::Over).count();
    let (placement, own) = placement_of(doc, c);
    let from = |own: bool| if own { PlacementFrom::Device } else { PlacementFrom::Project };
    let (listed, own_rows) = rows_listed(doc, c);
    let head = dev.head.and_then(|h| doc.representations().get(&h).map(|r| (h, r)));
    let head = head.map(|(h, r)| ContactHead {
        representation: h,
        page: crate::references::cables::page_number(doc, r.page),
        place: places.text(r.page, anchor(doc, r)),
    });
    let rows = rows
        .iter()
        .map(|r| ContactRow {
            labels: r.label_pair(),
            kind: r.kind.upper().to_string(),
            group: if r.power { PoleGroup::Power } else { PoleGroup::Aux },
            delayed: r.delayed,
            state: r.state,
            representation: r.rep,
            place: (r.state != State::Spare).then(|| r.place.clone()),
            description: r.description.clone(),
        })
        .collect();
    Ok(ContactsReply {
        device: c,
        tag: crate::devices::tags::tag_shown_of(doc, c),
        tag_state: doc.devices().get(&c).and_then(|d| d.tag.state()).map(|s| ecad_model::naming::words::Word::word(s).to_string()),
        offer: stored,
        head,
        placement: placement.word(),
        placement_from: from(own),
        contact_rows: ecad_model::Word::word(listed).to_string(),
        contact_rows_from: from(own_rows),
        rows,
        over,
        table: drawn(doc, &mut places, &dev, m),
    })
}

/// The `contacts` reply's `table`, when the table is drawn.
fn drawn(doc: &Document, places: &mut Places<'_>, dev: &Device, m: &dyn Look) -> Option<DrawnTable> {
    let t = table_measured(doc, places, dev, m)?;
    let k = unit(doc);
    Some(DrawnTable { top: [t.top.x / k, t.top.y / k], bottom: t.bottom / k, placement: t.placement.word() })
}

/// The target `refgoto` goes to from `source`: a cable end's partner, a
/// contact's head, or a head's given target (`target`, else its first child). `None` when it shows
/// nothing.
pub(crate) fn goto_target(doc: &Document, idx: &RefIndex, source: RepresentationId, target: Option<RepresentationId>) -> Option<RepresentationId> {
    match idx.member(source) {
        Some((Group::Cable(_), _)) => {
            let references = ecad_model::connectivity::derive::cable_references_of(
                doc,
                &BTreeSet::from([match doc.representations().get(&source)?.subject {
                    Subject::Cable(k) => k,
                    _ => return None,
                }]),
            );
            references.into_iter().find(|r| r.reference == source).and_then(|r| r.partner())
        }
        Some(_) => match target {
            Some(t) => idx.targets(source).find(|x| *x == t),
            None => idx.targets(source).next(),
        },
        None => None,
    }
}

/// The device's symbols symbol `rep` goes to besides the contacts and coils the index joins: from a block of a switch
/// worked by hand its first block, on whatever page; from a main symbol, the main one or an additional one, the device's
/// others, the main one first.
pub(crate) fn also_drawn(doc: &Document, c: DeviceId, rep: RepresentationId) -> Vec<RepresentationId> {
    use crate::symbols::reps;
    let dev = device(doc, c);
    if let Some(lead) = dev.lead.filter(|l| *l != rep && dev.children.contains(&rep)) {
        return vec![lead];
    }
    let mains: Vec<RepresentationId> = reps::main_symbol(doc, c).into_iter().chain(reps::additional(doc, c)).collect();
    if mains.contains(&rep) { mains.into_iter().filter(|r| *r != rep).collect() } else { Vec::new() }
}

/// The hover line of a symbol whose device has other main symbols: `Also drawn on: 110/B3, 112/C1`.
pub(crate) fn main_symbol_lines(doc: &Document, c: DeviceId, rep: RepresentationId) -> Vec<crate::hover::HoverLine> {
    if device(doc, c).children.contains(&rep) {
        return Vec::new();
    }
    let places = also_places(doc, &also_drawn(doc, c, rep));
    if places.is_empty() { Vec::new() } else { vec![format!("Also drawn on: {}", places.join(", ")).into()] }
}

/// Where each of `reps` is, as a reference reads.
pub(crate) fn also_places(doc: &Document, reps: &[RepresentationId]) -> Vec<String> {
    let mut places = Places::new(doc);
    reps.iter().filter_map(|r| doc.representations().get(r)).map(|r| places.text(r.page, anchor(doc, r))).collect()
}

/// Hover lines for contact `rep`: `Coil: 100-B-3  (page 100 "Supply")`; for a block of a switch worked by hand, its first
/// block's place.
pub(crate) fn contact_lines(doc: &Document, c: DeviceId, rep: RepresentationId) -> Vec<crate::hover::HoverLine> {
    let dev = device(doc, c);
    if !dev.children.contains(&rep) {
        return Vec::new();
    }
    // A switch worked by hand has no coil: its first block is where it is read from.
    if dev.lead == Some(rep) {
        return Vec::new();
    }
    match dev.head.or(dev.lead).and_then(|h| doc.representations().get(&h)) {
        Some(r) => {
            let mut places = Places::new(doc);
            let noun = match dev.head {
                Some(_) => doc.devices().get(&c).map_or("Head", |d| head_noun(&d.device_type)),
                None => "First block",
            };
            vec![format!("{noun}: {}  ({})", places.text(r.page, anchor(doc, r)), crate::references::cables::page_words(doc, r.page)).into()]
        }
        None => vec!["Coil: not drawn".into()],
    }
}

/// What a contact's hover calls its device's head: by the device's stored type.
fn head_noun(t: &ecad_model::DeviceType) -> &'static str {
    use ecad_model::DeviceType as T;
    use ecad_model::objects::devices::{OperatorKind, ProtectionKind};
    match t {
        T::Switching(s) => match s.operator_kind() {
            OperatorKind::Coil => "Coil",
            OperatorKind::SolidState | OperatorKind::Manual => "Head",
        },
        T::Protection(p) => match p.kind() {
            ProtectionKind::Mcb => "MCB",
            ProtectionKind::Fuse
            | ProtectionKind::FuseTerminalBlock
            | ProtectionKind::Rcd
            | ProtectionKind::Rcbo
            | ProtectionKind::FuseBank
            | ProtectionKind::ElectronicProtector
            | ProtectionKind::MotorBreaker
            | ProtectionKind::Overload => "Head",
        },
        T::PowerSupply(_)
        | T::Sensor(_)
        | T::Motor(_)
        | T::Load(_)
        | T::Indicator(_)
        | T::TerminalStrip(_)
        | T::Connector(_)
        | T::PlcNode(_)
        | T::PlcSlot(_)
        | T::Busbar(_)
        | T::General => "Head",
    }
}

/// Hover lines for head `rep` of device `c`: `Contacts: 5 drawn, 1 spare (3P+1NO+1NC)` and up to
/// six rows.
pub fn head_lines(doc: &Document, c: DeviceId, rep: RepresentationId) -> Vec<crate::hover::HoverLine> {
    let dev = device(doc, c);
    if dev.head != Some(rep) {
        return Vec::new();
    }
    let offer = offer_of(doc, c);
    let mut places = Places::new(doc);
    let rows = rows(&mut places, &dev, offer.as_ref().map(|(_, o)| o.as_slice()));
    let n = |s: State| rows.iter().filter(|r| r.state == s).count();
    let mut head = format!("Contacts: {} drawn", n(State::Drawn) + n(State::Over));
    if n(State::Spare) > 0 {
        head.push_str(&format!(", {} spare", n(State::Spare)));
    }
    if n(State::Over) > 0 {
        head.push_str(&format!(", {} beyond the part", n(State::Over)));
    }
    if let Some((t, _)) = &offer {
        head.push_str(&format!(" ({t})"));
    }
    let mut lines = vec![head];
    for r in rows.iter().take(6) {
        lines.push(format!("  {} {} {} {}", r.label_pair(), r.kind_words(), r.group_word(), r.place));
    }
    if rows.len() > 6 {
        lines.push(format!("  +{} more", rows.len() - 6));
    }
    lines.into_iter().map(crate::hover::HoverLine::from).collect()
}

/// Hover lines for row `i` of head `head`'s table.
pub fn row_lines(doc: &Document, c: DeviceId, i: usize, m: &dyn Look) -> Option<Vec<crate::hover::HoverLine>> {
    let dev = device(doc, c);
    let mut places = Places::new(doc);
    let t = table_measured(doc, &mut places, &dev, m)?;
    let r = t.rows.get(i)?;
    let tag = crate::devices::tags::tag_words(doc, c);
    let what = if r.power { "power" } else { "auxiliary" };
    Some(
        vec![
            match (r.state, r.page) {
                (State::Spare, _) | (_, None) => format!("{tag} {} {}, {what}, offered, not drawn", r.label_pair(), r.kind_words()),
                (s, Some(p)) => {
                    let over = if s == State::Over { " (beyond the part's offer)" } else { "" };
                    format!(
                        "{tag} {} {}, {what}, {} {}{over}",
                        r.label_pair(),
                        r.kind_words(),
                        crate::references::cables::page_words(doc, p),
                        r.place
                    )
                }
            }
            .into(),
        ]
        .into_iter()
        .chain(r.description.as_ref().map(|d| d.clone().into()))
        .collect(),
    )
}

/// The Checks rows of device `c`: one `too-many-contacts` warning per kind drawn
/// beyond the offer, ringed at the first over pole.
pub(crate) fn count_checks(doc: &Document, c: DeviceId) -> Vec<(Sentence, Option<PageId>, Option<Pt>)> {
    let Some((text, offer)) = offer_of(doc, c) else { return Vec::new() };
    let dev = device(doc, c);
    // A device with no head shows no references and gets no check.
    if dev.head.is_none() || dev.poles.is_empty() {
        return Vec::new();
    }
    let mut places = Places::new(doc);
    let rows = rows(&mut places, &dev, Some(&offer));
    let tag = crate::devices::tags::tag_words(doc, c);
    counts(&dev, &offer)
        .into_iter()
        .filter(|(_, (drawn, offered))| drawn > offered)
        .map(|(sort, (drawn, offered))| {
            let is_one = |r: &&super::table::Row| (r.power, r.kind, r.delayed) == (sort.power, sort.kind, sort.delayed);
            let first = rows.iter().filter(|r| r.state == State::Over).find(is_one);
            (
                Sentence::new("{tag}: {drawn} {class} {kind} drawn, part offers {offered} ({text})")
                    .with("tag", Fill::own(tag.clone()))
                    .with("drawn", drawn)
                    .with("class", Fill::Word(sort.class()))
                    .with("kind", Fill::Word(sort.kind.upper()))
                    .with("offered", offered)
                    .with("text", text.clone()),
                first.and_then(|r| r.page),
                first.and_then(|r| r.at),
            )
        })
        .collect()
}

/// Whether a project key sizes every contact table's text, so every table is placed again (the
/// reference update map's wide case): the table text's style choice (its height
/// and weight are the style's) and the font.
pub fn table_text_key(key: &str) -> bool {
    key == ecad_model::look::TextKind::Table.style_key() || key == ecad_model::look::FONT_KEY
}

/// Whether a project key says which contacts every table lists, how far under its head it stands or how high its rows are: the wide case too.
pub(crate) fn every_table_key(key: &str) -> bool {
    use crate::defaults::print::{CONTACT_TABLE_GAP, CONTACT_TABLE_GROUP_GAP, CONTACT_TABLE_ROW_HEIGHT, CONTACT_TABLE_ROWS};
    [&CONTACT_TABLE_ROWS, &CONTACT_TABLE_GAP, &CONTACT_TABLE_ROW_HEIGHT, &CONTACT_TABLE_GROUP_GAP].iter().any(|e| e.key == key)
}

/// Whether a `ModifyDevice` from `before` to `after` changes what the device offers, where its
/// table goes, which contacts it lists or what its timer does.
pub(super) fn contacts_changed(before: &StoredDevice, after: &StoredDevice) -> bool {
    let of = |d: &StoredDevice| (super::parse::offered(d).map(Cow::into_owned), d.device_type.as_contacts().and_then(|x| x.contact_table()));
    let own_rows = |d: &StoredDevice| -> Option<TableRows> {
        match &d.device_type {
            DeviceType::Switching(s) => s.contact_table_rows,
            _ => None,
        }
    };
    of(before) != of(after) || own_rows(before) != own_rows(after) || crate::devices::timers::said_differs(before, after)
}

/// The devices that may have a contact table: those a change of every table, or of the sheet, can move onto or off the
/// title block. O(components), on such a change of the project only.
pub(crate) fn with_tables(doc: &Document) -> impl Iterator<Item = DeviceId> + '_ {
    doc.devices().keys().copied().filter(|c| crate::symbols::reps::head(doc, *c).is_some())
}

/// The Checks row of a contact table over the title block: its words, page and the table's top; `None` for no table.
pub(crate) fn title_check(doc: &Document, c: DeviceId, m: &dyn Look) -> Option<(Sentence, PageId, Pt)> {
    let dev = device(doc, c);
    let mut places = Places::new(doc);
    let t = table_measured(doc, &mut places, &dev, m)?;
    if !enters_title_block(doc, t.page, table_box(doc, t.head, t.top, &t.rows, m)) {
        return None;
    }
    let which = Sentence::new("The contact table of {tag} overlaps the title block on page {page}.")
        .with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)))
        .with("page", Fill::own(crate::references::cables::page_number(doc, t.page)));
    Some((which, t.page, t.top))
}
