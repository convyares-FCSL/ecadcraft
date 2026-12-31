//! A cable with its cable type: the type it names, the cores its offer or its type gives it, their sizes, colours and purposes,
//! and the rules that keep its stored cores with them. What a cable type is stands in [`crate::styles::cable`].

use crate::CmdError;
use crate::cables::cores::{CoreCount, count_cores};
use crate::styles::cable::{
    CABLE_TYPE, CATALOGUE, DRAIN_PREFIX, MAX_GROUP, MAX_LABEL_CHARS, UNUSED_PREFIX, offer_has_earth, type_colours, type_offer,
};
use crate::styles::wire;
use ecad_model::objects::styles::cable::CoreOffer;
use ecad_model::objects::wire::WireSize;
use ecad_model::registry::Value;
use ecad_model::{CableId, Document, StyleRef};

/// The cable type cable `k` names, when it names one that exists.
pub fn of(doc: &Document, k: CableId) -> Option<StyleRef> {
    doc.cables().get(&k)?.cable_type.clone().filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, id))
}

/// Cable `k`'s core offer and where it comes from: its own offer,
/// else its cable type's `cores`; `None` when unknown.
pub fn offer(doc: &Document, k: CableId) -> Option<(Vec<String>, crate::cables::cores::OfferSource, String)> {
    offer_of(doc, doc.cables().get(&k)?)
}

/// [`offer`] for cable `cab` (one about to be written): the offered labels, where they come
/// from, and the offer as typed.
pub fn offer_of(doc: &Document, cab: &ecad_model::Cable) -> Option<(Vec<String>, crate::cables::cores::OfferSource, String)> {
    offer_value(doc, cab).map(|(o, src)| (o.labels(), src, o.to_string()))
}

/// The typed core offer of cable `cab` and where it comes from ([`offer`]'s order).
pub fn offer_value(doc: &Document, cab: &ecad_model::Cable) -> Option<(CoreOffer, crate::cables::cores::OfferSource)> {
    if let Some(o) = &cab.offer {
        return Some((o.clone(), crate::cables::cores::OfferSource::Cores));
    }
    let ty = cab.cable_type.as_ref().filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, id));
    Some((type_offer(doc, ty?)?, crate::cables::cores::OfferSource::Type))
}

/// The cross-section of core `core` of cable `cab`, the one answer every calculation, check, list and label reads: its own
/// ([`own_size`]), else the one its cable gives it ([`size_given_to`]).
pub fn core_size(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<WireSize> {
    own_size(doc, core).or_else(|| size_given_to(doc, cab, core))
}

/// The size cable `cab` gives `core` when it has none of its own: that of its part where the cable's cores are said by size, by its
/// label (a core of another name has none), else the one for every core ([`given_size`]).
fn size_given_to(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<WireSize> {
    match offer_value(doc, cab) {
        Some((offer @ CoreOffer::BySize(_), _)) => {
            let label = core.label_str()?.trim();
            offer.cores().into_iter().find(|o| o.label.eq_ignore_ascii_case(label))?.size
        }
        _ => given_size(doc, cab),
    }
}

/// Whether the cores of cable `cab` may have more than one size: one has a size of its own, or they are said by size.
pub(crate) fn sizes_differ(doc: &Document, cab: &ecad_model::Cable) -> bool {
    has_own_sizes(doc, cab) || matches!(offer_value(doc, cab), Some((CoreOffer::BySize(_), _)))
}

/// [`core_size`] in mm²; `None` too for a gauge, which has none.
pub(crate) fn core_area(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<f64> {
    core_size(doc, cab, core).and_then(wire::area)
}

/// The size `core` has of its own: its wire's (what the wire list shows and a technician builds from), else the core's.
fn own_size(doc: &Document, core: &ecad_model::Core) -> Option<WireSize> {
    core.wire().and_then(|w| doc.wires().get(&w)).and_then(|w| w.size).or(core.size)
}

/// The cross-section cable `cab` gives every core with none of its own: that of its offer (its own cores, else its cable type's),
/// else its cable type's `size`. None where its cores are said by size.
pub(crate) fn given_size(doc: &Document, cab: &ecad_model::Cable) -> Option<WireSize> {
    let offer = offer_value(doc, cab).map(|(o, _)| o);
    if matches!(offer, Some(CoreOffer::BySize(_))) {
        return None;
    }
    offer.and_then(|o| o.size()).or_else(|| {
        cab.cable_type.as_ref().and_then(|id| ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, "size", None)).and_then(|r| match r.value {
            Value::Size(s) => Some(s),
            _ => None,
        })
    })
}

/// The size of its own the core has that wire `w` is; `None` when it takes its cable's, or `w` is no core.
pub(crate) fn own_core_size(doc: &Document, w: ecad_model::WireId) -> Option<WireSize> {
    doc.cables_of(w).into_iter().find_map(|k| own_size(doc, doc.cables().get(&k)?.cores.iter().find(|m| m.wire() == Some(w))?))
}

/// The size of each core of cable `cab` that has a label and a size known, by the label in capitals.
pub(crate) fn core_sizes(doc: &Document, cab: &ecad_model::Cable) -> std::collections::BTreeMap<String, String> {
    let of = |m: &ecad_model::Core| Some((m.label_str()?.trim().to_ascii_uppercase(), core_size(doc, cab, m)?.to_string()));
    cab.cores.iter().filter_map(of).collect()
}

/// The cross-section of the core that wire `w` is ([`core_size`]); `None` when it is no core.
pub(crate) fn size_of_core_on(doc: &Document, w: ecad_model::WireId) -> Option<WireSize> {
    let k = *doc.cables_of(w).first()?;
    let cab = doc.cables().get(&k)?;
    core_size(doc, cab, cab.cores.iter().find(|m| m.wire() == Some(w))?)
}

/// Whether a core of cable `cab` has a size of its own, on the core or on its wire.
pub(crate) fn has_own_sizes(doc: &Document, cab: &ecad_model::Cable) -> bool {
    cab.cores.iter().any(|m| has_own_size(doc, m))
}

/// Whether `core` has a size of its own, on it or on its wire.
pub fn has_own_size(doc: &Document, core: &ecad_model::Core) -> bool {
    own_size(doc, core).is_some()
}

/// `name`, what a cable is called, with its cores by size after it ([`crate::cables::by_size::words`]) where the name does not say them.
pub(crate) fn with_sizes(doc: &Document, cab: &ecad_model::Cable, name: Option<String>) -> Option<String> {
    let Some(sizes) = crate::cables::by_size::words(doc, cab) else { return name };
    Some(match name {
        Some(name) if name.contains(&sizes) => name,
        Some(name) => format!("{name} ({sizes})"),
        None => sizes,
    })
}

/// Store the cores `after`'s offer names (a write rule): every offered core no
/// core of the cable holds by label goes to a placed core with no label (in core order), else
/// becomes an unplaced in-use core, and an unplaced core the old offer
/// (`before`'s) named and the new one does not goes. Placed cores never move. Run by
/// the commands that set `cores`, `type` or `cable_type`; reading never does it. Labels compare
/// without case.
pub(crate) fn sync_offered_cores(doc: &Document, before: &ecad_model::Cable, after: &mut ecad_model::Cable) {
    let labels = |cab: &ecad_model::Cable| -> Vec<String> { offer_of(doc, cab).map(|(o, _, _)| o).unwrap_or_default() };
    let (old, new) = (labels(before), labels(after));
    let named = |list: &[String], l: &str| list.iter().any(|x| x.eq_ignore_ascii_case(l.trim()));
    after.cores.retain(|m| m.position != ecad_model::CorePosition::Unplaced || m.label_str().is_none_or(|l| !named(&old, l) || named(&new, l)));
    let held = |cores: &[ecad_model::Core], l: &str| cores.iter().any(|m| m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l)));
    // A placed core with no label takes the next offered label no core holds, in core order.
    for i in 0..after.cores.len() {
        let unlabelled = after.cores.get(i).is_some_and(|m| m.position != ecad_model::CorePosition::Unplaced && m.label.is_none());
        if !unlabelled {
            continue;
        }
        let Some(label) = new.iter().find(|l| !held(&after.cores, l)).and_then(|l| ecad_model::CoreLabel::new(l).ok()) else { break };
        if let Some(m) = after.cores.get_mut(i) {
            m.label = Some(label);
        }
    }
    for l in &new {
        if after.cores.len() >= crate::cables::slash::MAX_CABLE_MEMBERS {
            break;
        }
        let has = after.cores.iter().any(|m| m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l)));
        if !has && let Ok(label) = ecad_model::CoreLabel::new(l) {
            after.add_core(ecad_model::Core::unplaced(Some(label)));
        }
    }
    // Each offered core's group, and the earth core's green-yellow when it has no colours of its own.
    // A core keeps the group a person put it in, or its place in none, while the offer says the same of it as before.
    let held_before = |m: &ecad_model::Core| before.cores.iter().any(|b| b.id == m.id && b.label == m.label);
    let offered = offer_value(doc, after).map(|(o, _)| o.cores()).unwrap_or_default();
    let was = offer_value(doc, before).map(|(o, _)| o.cores()).unwrap_or_default();
    for m in &mut after.cores {
        let Some(o) = m.label_str().and_then(|l| offered.iter().find(|o| o.label.eq_ignore_ascii_case(l.trim()))) else { continue };
        let same = was.iter().find(|w| w.label.eq_ignore_ascii_case(&o.label)).is_some_and(|w| w.group == o.group);
        if !same || (m.group.is_none() && !held_before(m)) {
            m.group = o.group;
        }
        if o.earth && m.colours.is_none() {
            m.colours = ecad_model::objects::wire::Colours::parse(ecad_model::objects::styles::cable::EARTH_LABEL);
        }
    }
}

/// Gives the cores `after` has kept from `before` the size and the pair the cable's own cores gave them, where its cores are now a
/// list of names (a write rule, run after [`sync_offered_cores`]): a list says neither, as when one core of `4G1.5` or `4x2x0.25`
/// is taken away. Another cable type set with it gives the cores what it says.
pub(crate) fn keep_under_a_list(doc: &Document, before: &ecad_model::Cable, after: &mut ecad_model::Cable) {
    if !matches!(after.offer, Some(CoreOffer::Listed(_))) || after.offer == before.offer || after.cable_type != before.cable_type {
        return;
    }
    let given: Vec<Option<WireSize>> = after.cores.iter().map(|m| size_given_to(doc, after, m)).collect();
    for (m, is) in after.cores.iter_mut().zip(given) {
        let Some(b) = before.cores.iter().find(|b| b.id == m.id && b.label == m.label) else { continue };
        let was = size_given_to(doc, before, b);
        m.group = b.group;
        if m.size.is_none() && was != is {
            m.size = was;
        }
    }
}

/// Place a core of `cable` at `position`, reached along line `line` where one is named (a write rule): the first unplaced in-use
/// core labelled `label` moves there; with none (or no label), a new in-use core labelled `label`
/// is added at the end. The core's id.
pub(crate) fn place_core(
    cable: &mut ecad_model::Cable, label: Option<ecad_model::CoreLabel>, position: ecad_model::CorePosition, line: Option<ecad_model::RouteId>,
) -> ecad_model::CoreId {
    let free = |m: &ecad_model::Core| m.position == ecad_model::CorePosition::Unplaced && !m.is_spare();
    let at = label
        .as_ref()
        .and_then(|l| cable.cores.iter().position(|m| free(m) && m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l.as_str().trim()))));
    match at.and_then(|i| cable.cores.get_mut(i)) {
        Some(m) => {
            *m = m.clone().placed(position, line);
            m.id
        }
        None => cable.add_core(ecad_model::Core::at(position, label).placed(position, line)),
    }
}

/// The core colours of cable `k`, in core order, from its cable type: the type's own list, else
/// its scheme's colours for the cable's core offer; empty when neither gives any.
pub fn core_colours(doc: &Document, k: CableId) -> Vec<String> {
    let Some(id) = of(doc, k) else { return Vec::new() };
    type_colours(doc, &id, &|| offer(doc, k).map(|(labels, _, text)| (labels.len(), offer_has_earth(&text))))
}

/// The op giving core `label` of cable `k` colour `value` (`None`: as its label or its cable type says). `None` when it has
/// it already.
///
/// # Errors
/// No such core; a value that is no colour.
pub(crate) fn colour_op(doc: &Document, k: CableId, label: &str, value: Option<&str>) -> Result<Option<ecad_model::Op>, CmdError> {
    let colours = value.map(str::trim).filter(|v| !v.is_empty()).map(crate::wires::by_hand::colours).transpose()?;
    core_op(doc, k, label, |m| m.colours = colours)
}

/// The op putting core `label` of cable `k` in group `value` (`None`: in none). `None` when it is there already.
///
/// # Errors
/// No such core; a value that is not a whole number from 1.
pub(crate) fn group_op(doc: &Document, k: CableId, label: &str, value: Option<&str>) -> Result<Option<ecad_model::Op>, CmdError> {
    let group = match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => Some(v.parse::<u16>().ok().filter(|g| (1..=MAX_GROUP).contains(g)).ok_or_else(|| {
            CmdError::refused(format!("{:?} is not a pair or group: give its number, 1 to {MAX_GROUP}, or nothing for none.", crate::cables::clip(v)))
        })?),
    };
    core_op(doc, k, label, |m| m.group = group)
}

/// The op making `edit` to core `label` of cable `k` ([`core_at`]). `None` when it changes nothing.
///
/// # Errors
/// No such core.
fn core_op(doc: &Document, k: CableId, label: &str, edit: impl FnOnce(&mut ecad_model::Core)) -> Result<Option<ecad_model::Op>, CmdError> {
    let cab = doc.cables().get(&k).ok_or_else(|| CmdError::not_found("cable", "No cable with that ID."))?;
    let at = core_at(doc, k, cab, label)?;
    let mut after = cab.clone();
    if let Some(m) = after.cores.get_mut(at) {
        edit(m);
    }
    Ok(ecad_model::Op::modify_cable(k, cab, after))
}

/// Where core `label` stands in `cab`, which is cable `k`. A core with no label is named by its place, as [`core_labels`]
/// lists it.
///
/// # Errors
/// No such core.
pub(crate) fn core_at(doc: &Document, k: CableId, cab: &ecad_model::Cable, label: &str) -> Result<usize, CmdError> {
    let label = label.trim();
    let named = |m: &ecad_model::Core| m.label_str().is_some_and(|l| l.trim().eq_ignore_ascii_case(label));
    let by_place = || label.parse::<usize>().ok()?.checked_sub(1).filter(|i| cab.cores.get(*i).is_some_and(|m| m.label.is_none()));
    cab.cores
        .iter()
        .position(named)
        .or_else(by_place)
        .ok_or_else(|| CmdError::refused(format!("{} has no core {}.", crate::cables::cable_title(doc, k), crate::cables::clip(label))))
}

/// Whether core `label` of cable `k` is ticked **Spare**: a stored core of that label is
/// [`ecad_model::Purpose::Spare`].
pub fn is_unused(doc: &Document, k: CableId, label: &str) -> bool {
    doc.cables().get(&k).is_some_and(|c| c.cores.iter().any(|m| m.is_spare() && m.label_str() == Some(label)))
}

/// The cores of cable `k`, by label: its offer (`4G1.5`: 1, 2, 3, GNYE), then each stored core's
/// label not in it (its place `1`, `2`… when it has none). Read as stored.
pub fn core_labels(doc: &Document, k: CableId) -> Vec<String> {
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    let mut out: Vec<String> = offer(doc, k).map(|(o, _, _)| o).unwrap_or_default();
    for (i, m) in cab.cores.iter().enumerate().take(crate::cables::slash::MAX_CABLE_MEMBERS) {
        let l = m.label_str().map(str::trim).filter(|l| !l.is_empty()).map_or_else(|| (i + 1).to_string(), str::to_string);
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&l)) {
            out.push(l);
        }
    }
    out
}

/// The ops of `setprop unused.<core>` or `drain.<core>` on cable `k`: the core is one
/// of the cable's ([`core_labels`]), named by 1 to [`MAX_LABEL_CHARS`] characters with no control
/// characters; the value is `yes` (ticked) or `no` / null (not ticked). Ticking sets the purpose
/// of the stored core of that label to Spare (or Drain), storing the core unplaced when no line
/// carries it yet; unticking sets it back to InUse, and an unplaced core stored only for that goes.
/// Empty when nothing changes; unticking a core that has the other purpose changes nothing. A drain may name a core
/// the cable does not have yet: it is stored, unplaced, after the others, so the next wire slashed takes it.
///
/// # Errors
/// In plain words, bounded: the core is not the cable's, or the value is not yes or no.
pub(crate) fn purpose_ops(doc: &Document, k: CableId, key: &str, value: Option<&str>) -> Result<Vec<ecad_model::Op>, CmdError> {
    use ecad_model::{Core, CoreLabel, CorePosition, Op, Purpose};
    let (label, ticked, word, prefix) = match key.strip_prefix(DRAIN_PREFIX) {
        Some(l) => (l, Purpose::Drain, "Drain", DRAIN_PREFIX),
        None => (key.strip_prefix(UNUSED_PREFIX).unwrap_or_default(), Purpose::Spare, "Spare", UNUSED_PREFIX),
    };
    let tick = match value.map(str::trim) {
        None | Some("") => false,
        Some(v) => ecad_model::naming::words::flag(v).ok_or_else(|| CmdError::refused(format!("{word} is yes or no (or null to clear it).")))?,
    };
    let Ok(text) = CoreLabel::new(label).map_err(|_| ()).and_then(|t| if t.as_str() == label { Ok(t) } else { Err(()) }) else {
        return Err(CmdError::refused(format!(
            "{word} names a core of the cable: {prefix}<core>, the core 1 to {MAX_LABEL_CHARS} characters with no control characters."
        )));
    };
    let cab = doc.cables().get(&k).ok_or_else(|| CmdError::not_found("cable", "No cable with that ID."))?;
    // A core with no label is named by its place (`core_labels`): ticking it labels it so.
    let by_place = label.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|i| cab.cores.get(*i).is_some_and(|m| m.label.is_none()));
    let stored = cab.cores.iter().position(|m| m.label.as_ref() == Some(&text)).or(by_place.filter(|_| tick));
    // A drain is beyond the offer (a screened pair cable's drain is not one of its pairs): it may name a new core.
    if stored.is_none() && tick && ticked != Purpose::Drain {
        let cores = core_labels(doc, k);
        if !cores.iter().any(|c| c == label) {
            let shown: Vec<&str> = cores.iter().take(12).map(String::as_str).collect();
            let more = if cores.len() > shown.len() { ", …" } else { "" };
            let list = if cores.is_empty() { "none".to_string() } else { format!("{}{more}", shown.join(", ")) };
            return Err(CmdError::refused(format!("This cable has no core {label}; its cores are {list}.")));
        }
    }
    let purpose = if tick { ticked } else { Purpose::InUse };
    let offered = offer(doc, k).is_some_and(|(o, _, _)| o.iter().any(|x| x.eq_ignore_ascii_case(label)));
    let mut after = cab.clone();
    match stored {
        Some(i) if after.cores.get(i).is_some_and(|m| m.purpose == purpose) => return Ok(Vec::new()),
        // Unticking one purpose leaves the other as it is.
        Some(i) if !tick && after.cores.get(i).is_some_and(|m| m.purpose != ticked) => return Ok(Vec::new()),
        // An unplaced core stored only for its tick goes; an offered one stays, in use again.
        Some(i) if !tick && !offered && after.cores.get(i).is_some_and(|m| m.position == CorePosition::Unplaced) => {
            after.cores.remove(i);
        }
        Some(i) => {
            if let Some(m) = after.cores.get_mut(i) {
                m.purpose = purpose;
                m.label.get_or_insert(text);
            }
        }
        None if tick => {
            after.add_core(Core { purpose, ..Core::unplaced(Some(text)) });
        }
        None => return Ok(Vec::new()),
    }
    Ok(Op::modify_cable(k, cab, after).into_iter().collect())
}

/// A stored core on no line (neither a wire nor a loose line) and in use (not
/// marked spare). (A wire always runs between two connection points, so a core with a wire is
/// never open at an end.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCore {
    pub label: String,
}

impl OpenCore {
    /// The check's sentence: `Core 3 is open at an end: connect it, or mark it spare.`
    pub fn sentence(&self) -> crate::checks::Sentence {
        crate::checks::Sentence::new("Core {label} is open at an end: connect it, or mark it spare.").with("label", self.label.clone())
    }

    /// [`OpenCore::sentence`] in English.
    pub fn message(&self) -> String {
        self.sentence().english()
    }
}

/// The open cores of cable `k`: its stored in-use cores on no line, in core order.
/// Read as stored; bounded by the cable's member bound.
pub fn open_cores(doc: &Document, k: CableId) -> Vec<OpenCore> {
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    cab.cores
        .iter()
        .take(crate::cables::slash::MAX_CABLE_MEMBERS)
        .filter(|m| m.position == ecad_model::CorePosition::Unplaced && !m.is_spare())
        .filter_map(|m| m.label_str().map(|l| OpenCore { label: l.to_string() }))
        .collect()
}

/// The size cable `k` gives a core with none of its own ([`given_size`]).
pub fn size(doc: &Document, k: CableId) -> Option<String> {
    given_size(doc, doc.cables().get(&k)?).map(|s| s.to_string())
}

/// The cables that name cable type `id`, through the style-choice index.
/// A catalogue edit of the type's cores syncs none of their stored cores yet:
/// they follow when the cable's own `cores`, `type` or `cable_type` is next set.
pub fn users(doc: &Document, id: &StyleRef) -> Vec<CableId> {
    doc.style_users(CABLE_TYPE, &id.text())
        .filter_map(|o| match o {
            ecad_model::ObjectRef::Cable(k) => Some(k),
            _ => None,
        })
        .collect()
}

/// A cable's core count on `doc`.
pub fn cable_cores(doc: &Document, k: CableId) -> Option<CoreCount> {
    let cab = doc.cables().get(&k)?;
    Some(as_shown(doc, cab, count_cores(crate::styles::cable::offer(doc, k), &cab.cores)))
}

/// `count` with its offer in the words the cable's box **Cores** has.
pub(crate) fn as_shown(doc: &Document, cab: &ecad_model::Cable, count: CoreCount) -> CoreCount {
    CoreCount { offer_text: crate::cables::by_size::shown(doc, cab).map(|(text, _)| text), ..count }
}

/// The label `cablecore` gives a member whose label another member has (the `core-twice` fix):
/// the first free core, else (no offer, or none free) the next number after the highest
/// numeric label.
pub fn next_free_label(doc: &Document, k: CableId) -> Option<String> {
    let cab = doc.cables().get(&k)?;
    let count = count_cores(crate::styles::cable::offer(doc, k), &cab.cores);
    if let Some(c) = count.next_free() {
        return Some(c);
    }
    let high = cab.cores.iter().filter_map(|m| m.label_str()?.trim().parse::<u64>().ok()).filter(|n| *n < 1_000_000).max().unwrap_or(0);
    Some((high + 1).to_string())
}
