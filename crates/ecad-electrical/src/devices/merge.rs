//! Merging devices and erasing their symbols.

mod parts;
mod strips;

use super::*;
use ecad_model::objects::parts::Half;

/// A planned merge.
#[derive(Debug)]
pub struct Merged {
    pub ops: Vec<Op>,
    /// What became of the parts of the device merged away, in sentences; empty when it had none.
    pub parts: String,
}

/// The connection points of device `c` that representation `r` shows, each with where it sits: in the definition's local frame
/// for a symbol, on the page for a drawn representation; in definition order for a symbol.
pub fn shown_connection_points(doc: &Document, c: DeviceId, r: &Representation) -> Vec<(ConnectionPointId, Pt)> {
    match &r.form {
        Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => r.connection_points.iter().map(|(t, p)| (*t, *p)).collect(),
        Form::Symbol => {
            let Some((def, _)) = rep_definition(doc, r) else { return Vec::new() };
            if r.connection_points.is_empty() {
                // A terminal no other symbol shows first (a joined terminal's key can equal the
                // definition key), else the first with the key.
                def.connection_points
                    .iter()
                    .filter_map(|td| {
                        let with_key: Vec<ConnectionPointId> =
                            doc.connection_points_of(c).filter(|(_, t)| t.key.as_ref() == Some(&td.key)).map(|(t, _)| t).collect();
                        let t = with_key.iter().find(|t| doc.representations_showing(**t).next().is_none()).or(with_key.first())?;
                        Some((*t, td.at))
                    })
                    .collect()
            } else {
                let mut v: Vec<(ConnectionPointId, Pt)> = r.connection_points.iter().map(|(t, p)| (*t, *p)).collect();
                let order = |p: &Pt| def.connection_points.iter().position(|td| td.at.near(*p, 1e-9)).unwrap_or(usize::MAX);
                v.sort_by_key(|(t, p)| (order(p), *t));
                v
            }
        }
        // A footprint shows no connection points.
        Form::Footprint(_) => Vec::new(),
    }
}

/// Whether two devices can be one: both are terminal strips, or both PLC nodes, or neither is either.
pub(crate) fn of_one_kind(doc: &Document, a: DeviceId, b: DeviceId) -> bool {
    let strip = |c| crate::terminal_strips::strip_of(doc, c).is_some();
    let node = |c| crate::plc::edit::node_of(doc, c).is_some();
    strip(a) == strip(b) && node(a) == node(b)
}

/// Why a PLC node or a terminal strip and a device that is none are not made one, and what to do instead.
fn unlike(doc: &Document, from: DeviceId, into: DeviceId) -> String {
    let node = |c| crate::plc::edit::node_of(doc, c).is_some();
    if node(from) != node(into) {
        let (node, other) = if node(from) { (from, into) } else { (into, from) };
        let (node, other) = (tag_words(doc, node), tag_words(doc, other));
        return format!("{node} is a PLC node, which is only its slots, and {other} is a device: give each its own tag.");
    }
    let (strip, other) = if crate::terminal_strips::strip_of(doc, from).is_some() { (from, into) } else { (into, from) };
    let fuse = crate::terminal_strips::fuse_terminal_block_of(doc, other).is_some();
    let (strip, other) = (tag_words(doc, strip), tag_words(doc, other));
    if fuse {
        return format!("{other} is a fuse terminal of its own: Make strip position (`toposition`) makes it a terminal of {strip}.");
    }
    format!(
        "{strip} is a terminal strip and {other} is not, so they cannot be one device: the connection points of {other} are no terminals. \
         Give each its own tag; to show that they belong together, link them under Linked devices in the Device panel."
    )
}

/// Plan merging device `from` into device `into`: every
/// representation and terminal of `from` moves to `into` (contacts, terminals and PLC channels
/// are renumbered as when joining), wires stay attached, and `from` is deleted. `into` keeps its
/// tag and properties, and has the parts of both ([`parts`]). Two connectors become one that mates: each pin keeps its half
/// and its name, and the halves of `from` keep their part and their place ([`connector_halves`]). Two terminal strips become
/// one with the terminals of both ([`strips`]). A strip and any other device do not merge: a coil's A1 and A2 are no terminals
/// of a strip, which would buy a terminal block for each, and a strip's terminals have no place on a coil.
///
/// # Errors
/// A strip or a node and a device that is none. A label or exclusive symbol `into` already has; a pin both connectors draw on the same half; more accessories than a
/// device holds, or more positions or jumper bars than a strip has.
pub fn plan_merge(doc: &Document, ids: &mut IdAllocator, from: DeviceId, into: DeviceId) -> Result<Merged, CmdError> {
    if from == into {
        return Err(CmdError::refused("A device cannot be merged with itself."));
    }
    let from_c = doc.devices().get(&from).ok_or(CmdError::NotFound(Noun::Device))?.clone();
    let into_c = doc.devices().get(&into).ok_or(CmdError::NotFound(Noun::Device))?;
    if doc.belongs_to(into).contains(&from) {
        return Err(CmdError::refused(format!(
            "{} belongs to {}: merge it into {} instead.",
            tag_words(doc, into),
            tag_words(doc, from),
            tag_words(doc, from)
        )));
    }
    if !of_one_kind(doc, from, into) {
        return Err(CmdError::refused(unlike(doc, from, into)));
    }
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut new_connection_point: BTreeMap<ConnectionPointId, ConnectionPointId> = BTreeMap::new();
    let is_connector = |c: DeviceId| crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating);
    let connectors = is_connector(from) && is_connector(into);
    // Two strips: every point of a terminal goes with the terminal's new label.
    let strips = strips::join(doc, from, into);
    let mut ops_add = Vec::new();
    let mut ops_reps = Vec::new();
    let mut exclusive_taken = crate::symbols::reps::head(doc, into).is_some();
    let who = tag_words(doc, into);
    // `into`'s point names, unlabelled points by their key.
    let into_labels: BTreeSet<String> = doc.connection_points_of(into).map(|(t, _)| label_of(doc, t)).collect();
    // The name and label `old` moves under as `label`: an unlabelled point keeping its own name
    // stays unlabelled, so it prints no label (bug 1); one whose name `into` already has is
    // renamed to the next free `<name>2`, `<name>3`… and still prints nothing. A labelled point
    // whose label is taken is refused.
    let name_for =
        |old: ConnectionPointId, label: String, assigned: &BTreeSet<String>| -> Result<(String, Option<ecad_model::PointLabel>), CmdError> {
            let taken = |n: &str| into_labels.contains(n) || assigned.contains(n);
            let unlabelled = doc.connection_points().get(&old).is_some_and(|x| x.label.is_none()) && label == label_of(doc, old);
            if !taken(&label) {
                let shown = (!unlabelled).then(|| crate::devices::point_label(&label)).transpose()?;
                return Ok((label, shown));
            }
            if unlabelled && let Some(n) = (2..=MAX_RENAMED).map(|n| format!("{label}{n}")).find(|n| !taken(n)) {
                return Ok((n, None));
            }
            Err(CmdError::refused(format!("{who} already has connection point {label}.")))
        };
    // A connector's pin or a strip's terminal as it moves: its name, and its label when it prints one.
    let pin_name = |old: ConnectionPointId, name: String| -> Result<(String, Option<ecad_model::PointLabel>), CmdError> {
        let labelled = doc.connection_points().get(&old).is_some_and(|x| x.label.is_some());
        let shown = labelled.then(|| crate::devices::point_label(&name)).transpose()?;
        Ok((name, shown))
    };
    let add = |old: ConnectionPointId,
               (name, label): (String, Option<ecad_model::PointLabel>),
               ops: &mut Vec<Op>,
               ids: &mut IdAllocator,
               map: &mut BTreeMap<ConnectionPointId, ConnectionPointId>|
     -> ConnectionPointId {
        let nt: ConnectionPointId = ids.fresh();
        // A connector's pin is its half's, and a terminal's point is on its level and clamp.
        let kept = |k: &PointKey| connectors || (strips.is_some() && !matches!(k, PointKey::Def(_)));
        let half = doc.connection_points().get(&old).and_then(|p| p.key.clone()).filter(kept);
        ops.push(Op::AddConnectionPoint {
            id: nt,
            connection_point: ConnectionPoint {
                owner: into.into(),
                label,
                key: Some(half.unwrap_or(PointKey::Def(name))),
                accepts: doc.connection_points().get(&old).map(|p| p.accepts).unwrap_or_default(),
                polarity: doc.connection_points().get(&old).and_then(|p| p.polarity),
                protective_earth: doc.connection_points().get(&old).is_some_and(|p| p.protective_earth),
                not_used: doc.connection_points().get(&old).is_some_and(|p| p.not_used),
                heading: doc.connection_points().get(&old).and_then(|p| p.heading.clone()),
                // Where it is printed on the front of the device it leaves says nothing of this one's.
                seat: None,
                test_pulse: doc.connection_points().get(&old).and_then(|p| p.test_pulse.clone()),
                role: doc.connection_points().get(&old).and_then(|p| p.role),
            },
        });
        map.insert(old, nt);
        nt
    };
    // A connector's pin that `into` has too, on the same half: that pin is it, unless both are drawn.
    if connectors {
        for (t, _) in doc.connection_points_of(from) {
            let name = label_of(doc, t);
            let side = crate::connectors::side_of(doc, t);
            let is_shown = |t: ConnectionPointId| doc.representations_showing(t).next().is_some();
            let same = |x: &ConnectionPointId| side.is_some() && crate::connectors::side_of(doc, *x) == side && label_of(doc, *x) == name;
            let there: Vec<ConnectionPointId> = doc.connection_points_of(into).map(|(x, _)| x).filter(same).collect();
            if let Some(side) = side
                && is_shown(t)
                && there.iter().any(|x| is_shown(*x))
            {
                return Err(CmdError::refused(format!(
                    "{who} and {} both draw pin {name} of the {} half. Two connectors merge when each draws a half, or pins, the other does not.",
                    tag_words(doc, from),
                    if side == crate::symbols::Side::Plug { "plug" } else { "socket" }
                )));
            }
            if let Some(x) = there.first() {
                new_connection_point.insert(t, *x);
            }
        }
    }
    // The name of a point of `from` as it moves, before a device it joins gives it another.
    let moved = |t: ConnectionPointId| {
        let name = label_of(doc, t);
        strips.as_ref().map_or_else(|| name.clone(), |s| s.label(&name))
    };
    let reps: Vec<(RepresentationId, Representation)> = doc.representations_of(Subject::Device(from)).map(|(id, r)| (id, r.clone())).collect();
    let from_words = tag_words(doc, from);
    // Each symbol's own text keys move with it to its new representation.
    let mut renamed: Vec<(RepresentationId, RepresentationId)> = Vec::new();
    for (rid, r) in &reps {
        let shown = shown_connection_points(doc, from, r);
        // A symbol whose device's connection points do not match its definition (an old or
        // hand-edited file) would move without any, which the model refuses (I14) with words
        // nobody can act on: say what is wrong instead.
        if r.form == Form::Symbol && shown.is_empty() && rep_definition(doc, r).is_some_and(|(def, _)| !def.connection_points.is_empty()) {
            let page = doc.pages().get(&r.page).map_or_else(|| r.page.short(), |p| p.title.to_string());
            return Err(CmdError::refused(format!(
                "Cannot merge {from_words}: its symbol on page \"{page}\" is not linked to any of its connection points. Delete that symbol and place it again, then merge."
            )));
        }
        let starter = rep_starter(doc, r);
        let labels: Vec<String> = match starter {
            _ if strips.is_some() => shown.iter().map(|(t, _)| moved(*t)).collect(),
            Some(s) if !connectors && !matches!(s.kind, Kind::Fixed { .. }) => {
                let l = join_labels(doc, into, s, &assigned)?;
                if l.len() != shown.len() {
                    // A symbol showing fewer terminals than its definition: keep its own labels.
                    shown.iter().map(|(t, _)| label_of(doc, *t)).collect()
                } else {
                    l
                }
            }
            _ => {
                if let Some(s) = starter.filter(|s| matches!(s.kind, Kind::Fixed { exclusive: true })) {
                    if exclusive_taken {
                        return Err(CmdError::refused(format!("{who} already has a {}.", noun(s))));
                    }
                    exclusive_taken = true;
                }
                shown.iter().map(|(t, _)| label_of(doc, *t)).collect()
            }
        };
        let mut cps = BTreeMap::new();
        for ((old, at), label) in shown.iter().zip(labels) {
            let nt = match new_connection_point.get(old) {
                Some(nt) if connectors => *nt,
                Some(nt) if strips.is_some() => *nt,
                None if connectors || strips.is_some() => add(*old, pin_name(*old, label)?, &mut ops_add, ids, &mut new_connection_point),
                known => {
                    let known = known.copied();
                    let named = name_for(*old, label, &assigned)?;
                    assigned.insert(named.0.clone());
                    known.unwrap_or_else(|| add(*old, named, &mut ops_add, ids, &mut new_connection_point))
                }
            };
            cps.insert(nt, *at);
        }
        let role = r.role;
        let nr: RepresentationId = ids.fresh();
        renamed.push((*rid, nr));
        ops_reps.push((
            Op::UnlinkRepresentation { id: *rid, rep: r.clone() },
            Op::LinkRepresentation { id: nr, rep: Representation { subject: Subject::Device(into), role, connection_points: cps, ..r.clone() } },
        ));
    }
    // Terminals no representation shows move too, with their labels.
    for (t, _) in doc.connection_points_of(from) {
        if new_connection_point.contains_key(&t) {
            continue;
        }
        let label = moved(t);
        let named = if connectors || strips.is_some() { pin_name(t, label)? } else { name_for(t, label, &assigned)? };
        assigned.insert(named.0.clone());
        add(t, named, &mut ops_add, ids, &mut new_connection_point);
    }
    let mut after = into_c.clone();
    let one_half = |c: DeviceId| {
        let drawn = crate::connectors::drawn_sides(doc, c);
        let half = drawn.first().map(|s| if *s == crate::symbols::Side::Plug { Half::Plug } else { Half::Socket });
        half.filter(|_| drawn.len() == 1)
    };
    if connectors {
        connector_halves(doc, from, into, &mut after);
    }
    let halves = connectors.then(|| [one_half(into), one_half(from)]);
    let mut said = match &strips {
        Some(s) => s.take(doc, &mut after, &from_words, &who)?,
        None => Vec::new(),
    };
    let theirs = strips.as_ref().map_or_else(|| from_c.clone(), |s| s.renamed(&from_c));
    said.extend(parts::take(&mut after, &parts::Sides { theirs: &theirs, from: from_words, who, halves })?);
    said.extend(crate::user_fields::take(doc, ecad_model::objects::user::object_of(&into_c.device_type), &mut after.user, &from_c.user));
    // A network connection both state is one.
    for x in &from_c.network_connections {
        if !after.network_connections.contains(x) && after.network_connections.len() < ecad_model::objects::network::MAX_CONNECTIONS {
            after.network_connections.push(x.clone());
        }
    }
    let mut ops: Vec<Op> = Vec::new();
    if after != *into_c {
        ops.push(Op::ModifyDevice { id: into, before: into_c.clone(), after });
    }
    ops.extend(ops_add);
    let (unlinks, links): (Vec<Op>, Vec<Op>) = ops_reps.into_iter().unzip();
    ops.extend(unlinks);
    ops.extend(links);
    ops.extend(crate::wires::routes::repoint_ops(doc, &new_connection_point.iter().map(|(old, nt)| (*old, *nt)).collect()));
    for (t, term) in doc.connection_points_of(from) {
        ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
    }
    for (old, new) in renamed {
        for (key, value) in crate::devices::text_place::symbol_text_keys(&from_c.properties, old) {
            let moved = crate::devices::text_place::rename_symbol_key(&key, old, new);
            let before = into_c.properties.get(&moved).cloned();
            if before.as_ref() != Some(&value) {
                ops.push(Op::SetProperty { object: ecad_model::ObjectRef::Device(into), key: moved, before, after: Some(value) });
            }
        }
    }
    // A node merged away hands its slots to `into`,
    // which takes its node body (or already is a node); otherwise they leave it, in this transaction.
    crate::plc::node::merge_into(doc, &mut ops, from, into);
    // Its links move to `into`.
    ops.extend(crate::devices::commands::device_links::repoint_ops(doc, from, into));
    // Its sub-parts belong to `into` now (a name `into` already uses is a Checks row).
    for s in doc.sub_parts_of(from) {
        if let Some(d) = doc.devices().get(&s)
            && let Some(p) = &d.part_of
        {
            let part_of = Some(Box::new(ecad_model::objects::sub_part::PartOf { device: into, name: p.name.clone() }));
            ops.push(Op::ModifyDevice { id: s, before: d.clone(), after: ecad_model::Device { part_of, ..d.clone() } });
        }
    }
    // Its outlines go round the device it becomes.
    ops.extend(doc.outlines_of(from).into_iter().filter_map(|a| crate::locations::outlines::device_op(doc, a, into)));
    ops.extend(crate::plc::drawn_overview::repoint_ops(doc, from, into));
    // A busbar's place on a panel becomes that of the busbar it is now, unless that one lies somewhere already.
    if let Some((id, item)) = crate::panel::busbar_place(doc, from) {
        let mut after = item.clone();
        if let ecad_model::PanelItemKind::Busbar { device, .. } = &mut after.kind {
            *device = into;
        }
        ops.push(match crate::panel::is_placed(doc, into) {
            true => Op::DeletePanelItem { id, item: item.clone() },
            false => Op::ModifyPanelItem { id, before: item.clone(), after },
        });
    }
    ops.push(Op::DeleteDevice { id: from, device: from_c });
    Ok(Merged { ops, parts: said.join(" ") })
}

/// Gives connector `after` (`into` as it was) what the halves `from` draws bring: each half's own part and, when it is
/// elsewhere, its place, where `into` has none for that half; and the pins, their names, their descriptions and the ratings `into` leaves blank.
fn connector_halves(doc: &Document, from: DeviceId, into: DeviceId, after: &mut Device) {
    use crate::symbols::Side;
    let Some(theirs) = doc.devices().get(&from) else { return };
    let (Some(their_type), Some(ours)) = (theirs.device_type.as_connector(), after.device_type.as_connector()) else { return };
    let mut own = ours.clone();
    own.pins = own.pins.or(their_type.pins);
    if own.pin_names.is_empty() {
        own.pin_names.clone_from(&their_type.pin_names);
    }
    for (pin, text) in &their_type.pin_descriptions {
        own.pin_descriptions.entry(pin.clone()).or_insert_with(|| text.clone());
    }
    own.rated_current = own.rated_current.or(their_type.rated_current);
    own.rated_voltage = own.rated_voltage.or(their_type.rated_voltage);
    own.ip_rating = own.ip_rating.or(their_type.ip_rating);
    own.cross_section_max = own.cross_section_max.or(their_type.cross_section_max);
    let place = crate::locations::location_id(doc, into);
    let drawn = crate::connectors::drawn_sides(doc, from);
    for (side, part) in [(Side::Socket, ecad_model::PartPlace::Socket), (Side::Plug, ecad_model::PartPlace::Plug)] {
        let plug = side == Side::Plug;
        if own.half(plug).is_blank() {
            *own.half_mut(plug) = their_type.half(plug).clone();
        }
        let theirs_at = theirs.part_locations.get(&part).copied().or_else(|| crate::locations::location_id(doc, from));
        if let Some(at) = theirs_at.filter(|at| drawn.contains(&side) && Some(*at) != place) {
            after.part_locations.entry(part).or_insert(at);
        }
    }
    after.device_type = ecad_model::objects::devices::DeviceType::Connector(own.into());
}

/// Most `<name>2`, `<name>3`… tried for an unlabelled point a merge renames.
const MAX_RENAMED: u32 = 999;

/// A terminal's name: its label, else its definition key; its ID only when it has neither. A
/// point drawn with an empty label (a project symbol's earth point) is named by its key, never by
/// its 32-digit ID (pack re-run, bug 1).
pub fn label_of(doc: &Document, t: ConnectionPointId) -> String {
    let term = doc.connection_points().get(&t);
    term.and_then(|x| x.label.as_ref().map(ToString::to_string))
        .or_else(|| term.and_then(|x| x.key.as_ref()).map(ToString::to_string))
        .unwrap_or_else(|| t.hex())
}

// ---------------------------------------------------------------- erasing

/// What erasing device symbols adds to a drawing edit: `erased` are the
/// representations of starter-symbol devices the edit unlinks, read on the document before it.
/// A device keeps its other symbols and loses the terminals only the erased ones showed (their
/// wire ends are disconnected); a device whose last symbol goes is deleted. Representations of
/// cables and wires leave them as they are. A reference arrow is deleted with its symbol, as a box is with its frame.
pub fn erase_followups(doc: &Document, erased: &[(RepresentationId, Representation)]) -> (Vec<Op>, Vec<String>) {
    let mut by_component: BTreeMap<DeviceId, Vec<&(RepresentationId, Representation)>> = BTreeMap::new();
    for e in erased {
        if let Subject::Device(c) = e.1.subject
            && rep_starter(doc, &e.1).is_some()
        {
            by_component.entry(c).or_default().push(e);
        }
    }
    let gone: BTreeSet<RepresentationId> = erased.iter().map(|(id, _)| *id).collect();
    let (mut ops, mut notes) = (Vec::new(), Vec::new());
    // A location box, a device's outline, a revision cloud and a node's overview go with what draws them.
    let outlined: BTreeSet<ecad_model::AidId> = erased
        .iter()
        .filter_map(|(_, r)| if let Subject::Aid(a) = r.subject { Some(a) } else { None })
        .filter(|a| {
            doc.aids().get(a).is_some_and(|a| {
                matches!(a, ecad_model::Aid::Box(_) | ecad_model::Aid::Outline(_) | ecad_model::Aid::Cloud(_) | ecad_model::Aid::Overview(_))
            })
        })
        .collect();
    for a in outlined {
        if doc.representations_of(Subject::Aid(a)).all(|(id, _)| gone.contains(&id))
            && let Some(aid) = doc.aids().get(&a)
        {
            ops.push(Op::DeleteAid { id: a, aid: aid.clone() });
        }
    }
    // A reference arrow goes with its symbol: left behind it would join its other end with a line nobody sees leave.
    let arrows: BTreeSet<ecad_model::AidId> = erased
        .iter()
        .filter_map(|(_, r)| if let Subject::Aid(a) = r.subject { Some(a) } else { None })
        .filter(|a| doc.aids().get(a).is_some_and(|a| a.kind() == ecad_model::AidKind::Continuation))
        .filter(|a| doc.representations_of(Subject::Aid(*a)).all(|(id, _)| gone.contains(&id)))
        .collect();
    ops.extend(delete_arrows(doc, &arrows));
    // Devices this edit erases themselves: a parent's cascade leaves them to their own turn.
    let erasing: BTreeSet<DeviceId> = by_component.keys().copied().collect();
    for (c, reps) in by_component {
        let Some(component) = doc.devices().get(&c) else { continue };
        let remaining: Vec<&Representation> =
            doc.representations_of(Subject::Device(c)).filter(|(id, _)| !gone.contains(id)).map(|(_, r)| r).collect();
        let who = tag_words(doc, c);
        let drop: Vec<ConnectionPointId> = if remaining.is_empty() {
            doc.connection_points_of(c).map(|(t, _)| t).collect()
        } else {
            let kept: BTreeSet<ConnectionPointId> = remaining.iter().flat_map(|r| shown_connection_points(doc, c, r)).map(|(t, _)| t).collect();
            reps.iter()
                .flat_map(|(_, r)| shown_connection_points(doc, c, r))
                .map(|(t, _)| t)
                .filter(|t| !kept.contains(t))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        };
        // A device going with its last symbol takes its sub-parts: all their routes end free in one pass.
        // One below a sub-part this edit erases itself goes with that one.
        let with_it = |s: &DeviceId| !erasing.contains(s) && doc.belongs_to(*s).into_iter().find(|p| erasing.contains(p)) == Some(c);
        let subs: Vec<DeviceId> = if remaining.is_empty() { doc.all_sub_parts_of(c).into_iter().filter(with_it).collect() } else { Vec::new() };
        let sub_points: Vec<ConnectionPointId> = subs.iter().flat_map(|s| doc.connection_points_of(*s).map(|(t, _)| t)).collect();
        ops.extend(crate::wires::routes::free_points_ops(doc, drop.iter().copied().chain(sub_points)));
        for t in &drop {
            if let Some(term) = doc.connection_points().get(t) {
                ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: term.clone() });
            }
        }
        if remaining.is_empty() {
            // A node's slots leave it in the same transaction.
            let one = BTreeSet::from([c]);
            let (released, n) = crate::plc::node::release_slots(doc, c, &one);
            ops.extend(released);
            ops.extend(crate::devices::commands::device_links::unlink_ops(doc, &one));
            ops.extend(crate::devices::commands::devices::off_the_panel(doc, c));
            ops.push(Op::DeleteDevice { id: c, device: component.clone() });
            if n > 0 {
                notes.push(format!("Deleted {who}; {}", crate::plc::node::released_words(n)));
            }
            if !subs.is_empty() {
                let (sub_ops, _) = crate::devices::commands::devices::delete_devices_ops(doc, &subs, &gone);
                for op in sub_ops {
                    if !ops.contains(&op) {
                        ops.push(op);
                    }
                }
                let names: Vec<String> = subs.iter().map(|s| tag_words(doc, *s)).collect();
                notes.push(format!("Deleted {who} with its last symbol and its sub-parts {}; U brings them back.", names.join(", ")));
            } else {
                notes.push(format!("Deleted {who} with its last symbol; U brings it back."));
            }
            notes.extend(crate::circuits::trace::cleared_words(doc, &one).map(|w| format!("{who}: {w}")));
        } else {
            // A level's own label and a fuse position's rating go with
            // the last terminal of their level or position, never left to come back later.
            notes.extend(crate::terminal_strips::terminal_blocks::dropped_notes(doc, c, &drop));
            // An erased symbol's own text keys go with it.
            for (rid, _) in &reps {
                for (key, value) in crate::devices::text_place::symbol_text_keys(&component.properties, *rid) {
                    ops.push(Op::SetProperty { object: ecad_model::ObjectRef::Device(c), key, before: Some(value), after: None });
                }
            }
            for (_, r) in &reps {
                let name = rep_starter(doc, r).map_or("symbol", |s| s.name);
                let labels: Vec<String> = shown_connection_points(doc, c, r).iter().map(|(t, _)| label_of(doc, *t)).collect();
                notes.push(format!(
                    "Removed {who}'s {name} {} ({}); {who} is still shown on {}.",
                    labels.join("/"),
                    crate::references::cables::page_number_words(doc, r.page),
                    shown_pages_words(doc, &remaining)
                ));
            }
        }
    }
    (ops, notes)
}

/// The ops that delete reference arrows `arrows`: the lines on them end free, and each one's other end waits.
pub(crate) fn delete_arrows(doc: &Document, arrows: &BTreeSet<ecad_model::AidId>) -> Vec<Op> {
    let points: Vec<_> = arrows.iter().flat_map(|a| doc.connection_points_of(*a)).map(|(t, p)| (t, p.clone())).collect();
    let mut ops = crate::wires::routes::free_points_ops(doc, points.iter().map(|(t, _)| *t));
    ops.extend(points.into_iter().map(|(id, connection_point)| Op::RemoveConnectionPoint { id, connection_point }));
    ops.extend(arrows.iter().filter_map(|a| Some(Op::DeleteAid { id: *a, aid: doc.aids().get(a)?.clone() })));
    ops
}

fn shown_pages_words(doc: &Document, reps: &[&Representation]) -> String {
    let pages: BTreeSet<PageId> = reps.iter().map(|r| r.page).collect();
    let n: Vec<String> = doc.page_order().iter().enumerate().filter(|(_, p)| pages.contains(p)).map(|(i, _)| (i + 1).to_string()).collect();
    if n.len() == 1 { format!("page {}", n.join(", ")) } else { format!("pages {}", n.join(", ")) }
}

/// The tag a copy of device `c` gets: the next automatic number of its prefix;
/// `None` when its tag is not of the usual form (the copy then has no tag).
pub fn copy_tag(doc: &Document, high: &mut TagHigh, c: &Device) -> Option<tag::Given> {
    let (prefix, _) = tag::parse(c.tag()?)?;
    high.next_auto_in(doc, &prefix).ok()
}
