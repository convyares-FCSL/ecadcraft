//! Joining labels and placing a symbol.

use super::*;
use ecad_model::RouteId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use crate::devices::points::labels_of;

/// Whether device `c` carries contacts, so a contact offered to join it makes sense: its part offers contacts, it has
/// one already, or its main symbol is switching gear, protection or a sensor. A motor, a load, a lamp, a terminal
/// strip, a connector or a PLC part carries none until one is drawn on it by name.
pub fn takes_contacts(doc: &Document, c: DeviceId) -> bool {
    use ecad_model::objects::devices::DeviceGroup as G;
    if crate::references::devices::table::offers_auxiliary(doc, c) {
        return true;
    }
    let reps: Vec<&ecad_model::Representation> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r).collect();
    if reps.iter().any(|r| crate::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Contact) {
        return true;
    }
    let head = crate::symbols::reps::head(doc, c).and_then(|h| doc.representations().get(&h)).and_then(|r| rep_starter(doc, r));
    // A device with no main symbol is open to anything.
    head.is_none_or(|s| matches!(s.key.device_group(), G::Switching | G::Protection | G::Sensor))
}

/// Whether starter `s` joins device `c` as an additional main symbol: it is a head and `c` has its
/// head already.
pub fn joins_as_additional(doc: &Document, c: DeviceId, s: &Starter) -> bool {
    matches!(s.kind, Kind::Fixed { exclusive: true }) && crate::symbols::reps::head(doc, c).is_some()
}

/// Whether symbol `s` on device `c` draws again what the device has: an additional main symbol ([`joins_as_additional`]) that is not
/// the other coil of a latching relay. It is not offered, and is placed by the device's tag.
pub fn draws_again(doc: &Document, c: DeviceId, s: &Starter) -> bool {
    joins_as_additional(doc, c, s) && super::latching::lacks(doc, c) != Some(s.key)
}

/// Whether symbol `s` is one device `c` can have, so it is offered to join it: a contact or a pole on a device that carries
/// contacts, a device's own symbol on one tagged as the symbol's devices are or whose type has that symbol. Any other device
/// takes it by its tag alone.
pub fn belongs(doc: &Document, c: DeviceId, s: &Starter) -> bool {
    let of_its_letter = || ecad_model::naming::tag::parse(&tag_words(doc, c)).is_some_and(|(px, _)| px == super::prefix_for(doc, s));
    let of_its_type = || super::next_symbol::next(doc, c).symbols().iter().any(|n| n.what == super::next_symbol::What::Starter(s.key));
    match s.kind {
        Kind::Contact { .. } | Kind::ChangeOver => takes_contacts(doc, c),
        Kind::Fixed { exclusive } => of_its_letter() || of_its_type() || (!exclusive && !s.poles.is_empty() && takes_contacts(doc, c)),
        // Their own rules say which device they join.
        Kind::TerminalBlock | Kind::Channel(_) | Kind::SlotTerminal | Kind::Tagless | Kind::ConnectorHalf { .. } | Kind::CableMark => true,
    }
}

/// The main contact points a contactor numbers from 1: four poles. Its auxiliary contacts' numbers start at 11.
const MAIN_POINTS: usize = 8;

/// The labels a symbol `s` gets when it joins `c`, in its definition's terminal order; `extra`
/// are labels already given in the same transaction. An additional main symbol
/// ([`joins_as_additional`]) keeps its own labels, those the device has naming the same points.
///
/// # Errors
/// The joining refusals.
pub fn join_labels(doc: &Document, c: DeviceId, s: &Starter, extra: &BTreeSet<String>) -> Result<Vec<String>, CmdError> {
    if let Some(why) = s.definition().ok().and_then(symbols::panel_side::not_on_a_page) {
        return Err(CmdError::refused(why));
    }
    let mut used = labels_of(doc, c);
    used.extend(extra.iter().cloned());
    let who = tag_words(doc, c);
    // A connector holds connector halves and pins only.
    if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) && !matches!(s.kind, Kind::ConnectorHalf { .. }) {
        return Err(CmdError::refused(format!("{who} is a connector; place a connector half or pin on it, or Enter for a new device.")));
    }
    match s.kind {
        Kind::Contact { .. } | Kind::ChangeOver => {
            use crate::references::devices::table::offer_labels;
            use crate::symbols::delayed::Sort;
            // The part's next free offered contact of this sort.
            if let Some(labels) = Sort::of(s).and_then(|sort| offer_labels(doc, c, sort, &used)) {
                return Ok(labels);
            }
            // The digit rule lives in the catalogue (a device's outputs are not contacts).
            symbols::rules::contact_labels(doc, c, s, &used, extra, &who)
        }
        Kind::TerminalBlock => {
            let highest = used.iter().filter_map(|l| l.parse::<u64>().ok()).filter(|n| *n < 1_000_000).max().unwrap_or(0);
            Ok(vec![(highest + 1).to_string()])
        }
        // A channel joins a slot as its next free channel; its labels are pins.
        Kind::Channel(_) => crate::plc::channels::join_labels(doc, c, s, extra),
        Kind::SlotTerminal => crate::plc::terminals::next(doc, c).map(|n| vec![n]),
        Kind::Tagless => Err(CmdError::refused(format!("A {} is not part of a device; place it on its own.", s.name.to_lowercase()))),
        Kind::CableMark => Err(CmdError::refused(format!(
            "A {} is drawn on a cable's cores, never on a device: use Cable mark (`cablemark`).",
            s.name.to_lowercase()
        ))),
        // A connector half joins by its own rules, through `place`.
        Kind::ConnectorHalf { .. } => Err(CmdError::refused(format!(
            "A {} joins a connector only: place it with Place ▸ Connector, or name a connector.",
            s.name.to_lowercase()
        ))),
        Kind::Fixed { exclusive } => {
            let labels = s.labels();
            // A head joining a device that has its head is an additional main symbol: a label
            // the device has is that same point, shown again.
            if exclusive && crate::symbols::reps::head(doc, c).is_some() {
                return Ok(labels);
            }
            // A pole set (an SSR output) takes the points its device's offer names for its poles.
            if !exclusive
                && !s.poles.is_empty()
                && let Some(offered) = crate::references::devices::table::offer_pole_labels(doc, c, s.poles, &used)
                && offered.len() == labels.len()
            {
                return Ok(offered);
            }
            // A channel drawn apart is its protector's next free one.
            if s.key == K::Ecpchannel {
                if symbols::rules::protector(doc, c).is_none() && doc.representations_of(Subject::Device(c)).next().is_some() {
                    return Err(CmdError::refused(format!("{who} is not an electronic circuit protector; a channel is part of one.")));
                }
                let free = (1..=ecad_model::objects::devices::protection::MAX_OUTPUT).map(|n| n.to_string()).find(|l| !used.contains(l));
                return free.map(|l| vec![l]).ok_or_else(|| CmdError::refused(format!("{who} has no free channel number.")));
            }
            // A device that lists no contacts gives poles drawn one or two at a time its next free numbers: 1/2, then 3/4.
            if matches!(s.key, K::Power1 | K::Power2) {
                let from = |first: usize| (first..first + labels.len()).map(|n| n.to_string()).collect::<Vec<_>>();
                let free = (1..=MAIN_POINTS).step_by(2).map(from).find(|v| !v.iter().any(|l| used.contains(l)));
                if let Some(v) = free.filter(|v| v.last().and_then(|l| l.parse().ok()).is_some_and(|n: usize| n <= MAIN_POINTS)) {
                    return Ok(v);
                }
            }
            if let Some(l) = labels.iter().find(|l| used.contains(*l)) {
                return Err(CmdError::refused(format!("{who} already has connection point {l}.")));
            }
            Ok(labels)
        }
    }
}

// ---------------------------------------------------------------- placing

/// What a placement makes: a new device, or another symbol of an existing one.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A new device, with this tag (read once, [`tag::enter`]) or the next automatic one.
    New(Option<tag::Entry>),
    /// Another symbol of this device.
    Join(DeviceId),
    /// The symbol of this device that draws a contact picked from its list, with these numbers
    /// ([`next_symbol::contact`]).
    Contact(DeviceId, Vec<String>),
}

/// A planned `place` transaction and what it reports.
#[derive(Debug, Clone)]
pub struct Placed {
    pub ops: Vec<Op>,
    /// The transaction label.
    pub label: String,
    pub component: DeviceId,
    pub representation: RepresentationId,
    pub item: ItemId,
    pub definition: DefinitionId,
    pub tag: String,
    pub joined: bool,
    /// Joined as an additional main symbol: the labels of the device's points it shows again.
    pub additional: Option<Vec<String>>,
    /// (definition key, label, terminal), in definition order.
    pub connection_points: Vec<(PointKey, String, ConnectionPointId)>,
}

/// Plan placing starter symbol `s` at `placement` on `page`. A free line end lying on one of its
/// new connection points lands on that point ([`crate::wires::placing::land_free_ends`]).
///
/// # Errors
/// The refusals (joining), an unknown device, no tag number left.
#[allow(clippy::too_many_arguments)]
pub fn plan_place(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, s: &Starter, placement: Placement, target: Target,
) -> Result<Placed, CmdError> {
    plan_place_of(ledger, ids, high, page, style, s, None, placement, target)
}

/// [`plan_place`] where the edit has the symbol's definition in the project already, as `definition`.
///
/// # Errors
/// Those of [`plan_place`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_place_of(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, s: &Starter, definition: Option<DefinitionId>,
    placement: Placement, target: Target,
) -> Result<Placed, CmdError> {
    if let Some(why) = symbols::panel_side::not_on_a_page(s.definition()?) {
        return Err(CmdError::refused(why));
    }
    let doc = ledger.document();
    let mut ops = Vec::new();
    let definition = match definition.or_else(|| symbols::catalogue::embedded(doc, s)) {
        Some(d) => d,
        None => {
            let d: DefinitionId = ids.fresh();
            ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
            d
        }
    };
    let def = s.definition()?;
    // A typed tag a device already holds is that device (a tag is an identity).
    let target = match target {
        Target::New(Some(tag::Entry::Tag(g))) => match holder_of(doc, &g.key(), None) {
            Some(c) => Target::Join(c),
            // Devices and cables share one namespace.
            None if !doc.cables_with(&g.key()).is_empty() => {
                return Err(CmdError::refused(format!("Tag {} is a cable's; choose another tag for a device.", g.shown())));
            }
            None => Target::New(Some(tag::Entry::Tag(g))),
        },
        other => other,
    };
    let (target, picked) = match target {
        // A terminal's points share its one label.
        Target::Contact(c, labels) if s.kind == Kind::TerminalBlock || labels.len() == def.connection_points.len() => (Target::Join(c), Some(labels)),
        Target::Contact(c, labels) => {
            return Err(CmdError::refused(format!("A {} does not draw {}'s contact {}.", s.name, tag_words(doc, c), labels.join("/"))));
        }
        other => (other, None),
    };
    let (item, representation): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let instance = Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition, placement }));
    let mut connection_points = Vec::new();
    match target {
        Target::New(t) => {
            // While a slot has terminals to draw, one of them is what is meant: which slot is for the caller to say.
            if s.kind == Kind::SlotTerminal
                && let Some(c) = crate::plc::terminals::slot_to_draw(doc)
            {
                let (who, left) = (tag_words(doc, c), crate::plc::terminals::not_drawn(doc, c).len());
                return Err(CmdError::refused(format!(
                    "That draws a terminal of a PLC slot: name the slot it is on (`device`). {who} has {left} left to draw."
                )));
            }
            // `-K?` typed: the next provisional number.
            let t = high.given(ledger, t, &prefix_for(doc, s))?;
            let (c, connection_points) = new_device_ops(doc, ids, s, definition, &t, true, &mut ops)?;
            ops.push(Op::AddItem { id: item, item: instance });
            // A terminal with a point on each side of its circle names its own points: the strip's later terminals have
            // the same keys.
            let edged = !def.connection_points.is_empty() && def.connection_points.iter().all(|td| td.key.edge().is_some());
            let shown: BTreeMap<ConnectionPointId, Pt> = if edged {
                def.connection_points.iter().zip(&connection_points).map(|(td, (_, _, t))| (*t, td.at)).collect()
            } else {
                BTreeMap::new()
            };
            ops.push(Op::LinkRepresentation {
                id: representation,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(s.part_role()),
                    items: vec![item],
                    connection_points: shown,
                    locked: false,
                    draws: Default::default(),
                },
            });
            // Free line ends lying on its new points land on them; on a terminal's sides, those at its centre too.
            let at: Vec<(Pt, ConnectionPointId)> = def.connection_points.iter().map(|td| td.at).zip(connection_points.iter().map(|x| x.2)).collect();
            if edged {
                ops.extend(crate::wires::placing::land_free_ends_on_sides(doc, page, &placement, &at).0);
            } else {
                ops.extend(crate::wires::placing::land_free_ends(doc, page, &placement, at).0);
            }
            Ok(Placed {
                ops,
                label: "Place symbol".into(),
                component: c,
                representation,
                item,
                definition,
                tag: t.shown(),
                joined: false,
                additional: None,
                connection_points,
            })
        }
        Target::Join(c) | Target::Contact(c, _) => {
            if !doc.devices().contains_key(&c) {
                return Err(CmdError::NotFound(Noun::Device));
            }
            let labels = match picked {
                Some(labels) => labels,
                None => join_labels(doc, c, s, &BTreeSet::new())?,
            };
            let additional = joins_as_additional(doc, c, s);
            // An additional main symbol shows the device's point of a label it has.
            let have: BTreeMap<String, ConnectionPointId> = if additional {
                doc.connection_points_of(c).filter_map(|(t, p)| p.label.as_ref().map(|l| (l.to_string(), t))).collect()
            } else {
                BTreeMap::new()
            };
            // A terminal drawn with a point on each side of its circle: its points share its one label and keep their
            // sides.
            let edged = !def.connection_points.is_empty() && def.connection_points.iter().all(|td| td.key.edge().is_some());
            let pairs: Vec<(&ecad_model::ConnectionPointDef, &String)> = match (edged, labels.first()) {
                (true, Some(one)) => def.connection_points.iter().map(|td| (td, one)).collect(),
                _ => def.connection_points.iter().zip(&labels).collect(),
            };
            let declared = declared(doc, s);
            let first = crate::devices::first_symbol(doc, c, definition, &declared);
            let device_type = if first.is_some() { Some(&declared) } else { doc.devices().get(&c).map(|d| &d.device_type) };
            let mut shared = Vec::new();
            let mut cps = BTreeMap::new();
            ops.extend(first.iter().cloned());
            let timer = crate::devices::timers::set_by_symbol(doc, c, s.key, &labels, &mut ops);
            // A channel drawn past a protector's last one is one more channel.
            if s.key.protector_channels().is_some()
                && let Some(p) = symbols::rules::protector(doc, c)
                && let Some(last) = labels.iter().filter_map(|l| l.parse::<u8>().ok()).max().filter(|n| *n > p.channels)
                && let Some(before) = doc.devices().get(&c)
            {
                let mut after = before.clone();
                if let ecad_model::DeviceType::Protection(ecad_model::objects::devices::Protection::ElectronicProtector(p)) = &mut after.device_type {
                    p.channels = last;
                }
                ops.push(Op::ModifyDevice { id: c, before: before.clone(), after });
            }
            // A slot's terminal says what it is for, as the slot has it.
            let terminal = match labels.first() {
                Some(name) if s.kind == Kind::SlotTerminal => Some(crate::plc::terminals::undrawn(doc, c, name)?.role),
                _ => None,
            };
            for (td, label) in pairs {
                if let Some(tid) = have.get(label.as_str()) {
                    shared.push(label.to_string());
                    cps.insert(*tid, td.at);
                    connection_points.push((td.key.clone(), label.to_string(), *tid));
                    continue;
                }
                let tid: ConnectionPointId = ids.fresh();
                ops.push(Op::AddConnectionPoint {
                    id: tid,
                    connection_point: ConnectionPoint {
                        owner: c.into(),
                        label: Some(crate::devices::point_label(label)?),
                        key: Some(match terminal {
                            Some(role) => PointKey::Slot(role),
                            None if edged => td.key.clone(),
                            None => PointKey::Def(label.to_string()),
                        }),
                        accepts: td.accepts,
                        polarity: terminal.map_or(td.polarity, ecad_model::objects::slot_terminals::TerminalRole::polarity),
                        protective_earth: crate::symbols::seeds_pe(def, &td.key),
                        not_used: false,
                        heading: None,
                        seat: None,
                        test_pulse: None,
                        role: crate::symbols::starts_on(device_type, def, td, label),
                    },
                });
                cps.insert(tid, td.at);
                connection_points.push((td.key.clone(), label.to_string(), tid));
            }
            ops.push(Op::AddItem { id: item, item: instance });
            ops.push(Op::LinkRepresentation {
                id: representation,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(if additional { ecad_model::PartRole::Additional } else { s.part_role() }),
                    items: vec![item],
                    connection_points: cps.clone(),
                    locked: false,
                    draws: Default::default(),
                },
            });
            // A PLC slot's body is its symbol (a slot a channel cell made had the
            // cell's), so its points are its symbol's.
            if !additional
                && crate::plc::node::SlotKind::of_symbol(s).is_some()
                && let Some(d) = doc.devices().get(&c)
                && matches!(d.device_type, ecad_model::DeviceType::PlcSlot(_) | ecad_model::DeviceType::PlcNode(_))
                && d.definition != Some(definition)
            {
                ops.push(Op::SetDeviceDefinition { id: c, before: d.definition, after: Some(definition) });
            }
            // Free line ends lying on its new points land on them.
            let at: Vec<(Pt, ConnectionPointId)> = cps.iter().map(|(t, at)| (*at, *t)).collect();
            if edged {
                ops.extend(crate::wires::placing::land_free_ends_on_sides(doc, page, &placement, &at).0);
            } else {
                ops.extend(crate::wires::placing::land_free_ends(doc, page, &placement, at).0);
            }
            let t = tag_words(doc, c);
            Ok(Placed {
                ops,
                label: match timer {
                    Some(does) => format!("Add symbol to {t}, its timer {}", crate::devices::timers::words(does)),
                    None if additional => format!("Add main symbol to {t}"),
                    None => format!("Add symbol to {t}"),
                },
                component: c,
                representation,
                item,
                definition,
                tag: t,
                joined: true,
                additional: additional.then_some(shared),
                connection_points,
            })
        }
    }
}

/// The refusal of `contacts` given with a symbol joining a device that exists.
pub const OFFER_NEW_ONLY: &str = "`contacts` goes with a new device. For a device that exists, set its offer with setprop contacts.";

/// Whether a new device made by symbol `s` can be given its contacts: its kind of device has some.
pub fn takes_offer(s: &Starter) -> bool {
    use crate::devices::traits::DeviceKind;
    s.device_type().as_contacts().is_some()
}

/// The labels symbol `s` takes as the first symbol of a new device that offers the contacts `text`; `None` when the
/// symbol is no contact, or the offer has none of its kind (it keeps its own).
///
/// # Errors
/// An unreadable offer.
pub fn first_labels(s: &Starter, text: &str) -> Result<Option<Vec<String>>, CmdError> {
    use ecad_model::objects::devices::PoleKind;
    let contact = symbols::delayed::contact_of(s);
    let poles: Vec<(PoleKind, bool)> = match s.kind {
        Kind::Contact { .. } | Kind::ChangeOver => contact.iter().map(|(kind, _)| (*kind, false)).collect(),
        // A pole set (an SSR output) takes the points the offer names for its poles.
        Kind::Fixed { exclusive: false } if !s.poles.is_empty() => s.poles.to_vec(),
        _ => return Ok(None),
    };
    let offered = crate::references::devices::parse::parse_offer(text)?;
    Ok(crate::references::devices::table::pick_poles(&offered, &poles, contact.is_some_and(|(_, delayed)| delayed), |_| false))
}

/// The contacts a new device offers, given with its first symbol (`place {contacts}`), in `plan`: set on the device
/// it creates, and a first contact (NO, NC or change-over) takes its numbers from the offer's first auxiliary pole of
/// its kind (a pole set, such as an SSR output, the points of the offer's poles of its kinds), so the device's first
/// symbol follows its part as the later ones do.
///
/// # Errors
/// A plan joining a device ([`OFFER_NEW_ONLY`]), an unreadable offer, or a device whose group has no contacts.
pub fn with_offer(s: &Starter, plan: &mut Placed, text: &str) -> Result<(), CmdError> {
    if plan.joined {
        return Err(CmdError::refused(OFFER_NEW_ONLY));
    }
    for op in &mut plan.ops {
        if let Op::CreateDevice { id, device } = op
            && *id == plan.component
        {
            *device = crate::references::devices::parse::with_contacts(device, &plan.tag, Some(text))?;
        }
    }
    let Some(labels) = first_labels(s, text)?.filter(|l| l.len() == plan.connection_points.len()) else { return Ok(()) };
    for ((_, label, t), new) in plan.connection_points.iter_mut().zip(&labels) {
        let shown = crate::devices::point_label(new)?;
        for op in &mut plan.ops {
            if let Op::AddConnectionPoint { id, connection_point } = op
                && id == t
            {
                connection_point.label = Some(shown.clone());
            }
        }
        label.clone_from(new);
    }
    Ok(())
}

/// The type a new device of starter `s` has.
pub(crate) fn declared(doc: &Document, s: &Starter) -> ecad_model::DeviceType {
    crate::plc::types::new_type(doc, &s.device_type())
}

/// A new device of starter `s` (its symbol definition `definition`, embedded) tagged `t`: its ops appended to
/// `ops`, its ID and its connection points (key, label, ID). With `points` false it gets none: they come with its
/// first symbol.
fn new_device_ops(
    doc: &Document, ids: &mut IdAllocator, s: &Starter, definition: DefinitionId, t: &tag::Given, points: bool, ops: &mut Vec<Op>,
) -> Result<(DeviceId, Vec<(PointKey, String, ConnectionPointId)>), CmdError> {
    let def = s.definition()?;
    let c: DeviceId = ids.fresh();
    let device_type = declared(doc, s);
    ops.push(Op::CreateDevice {
        id: c,
        device: crate::devices::with_given(
            Device {
                definition: Some(definition),
                network_connections: crate::devices::network::starting(doc, &device_type),
                device_type: device_type.clone(),
                ..Device::default()
            },
            t,
        )?,
    });
    let mut made = Vec::new();
    for td in def.connection_points.iter().filter(|_| points) {
        let tid: ConnectionPointId = ids.fresh();
        ops.push(Op::AddConnectionPoint {
            id: tid,
            connection_point: ConnectionPoint {
                owner: c.into(),
                label: td.label.clone(),
                key: Some(td.key.clone()),
                accepts: td.accepts,
                polarity: td.polarity,
                protective_earth: crate::symbols::seeds_pe(def, &td.key),
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: crate::symbols::starts_on(
                    Some(&device_type),
                    def,
                    td,
                    &td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string),
                ),
            },
        });
        made.push((td.key.clone(), td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string), tid));
    }
    Ok((c, made))
}

/// A new device of starter `s` on no page: its definition embedded and the device with the next tag, with no
/// symbol and no connection points (they come with its first symbol) (it is listed under "Not on a page yet" until a symbol of it is drawn).
/// Its ID, tag as shown, and ops.
///
/// # Errors
/// No tag number left, or a starter with no definition.
pub fn plan_unplaced(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, s: &Starter) -> Result<(DeviceId, String, Vec<Op>), CmdError> {
    let doc = ledger.document();
    let mut ops = Vec::new();
    let definition = match symbols::catalogue::embedded(doc, s) {
        Some(d) => d,
        None => {
            let d: DefinitionId = ids.fresh();
            ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
            d
        }
    };
    let t = high.given(ledger, None, &prefix_for(doc, s))?;
    let (c, _) = new_device_ops(doc, ids, s, definition, &t, false, &mut ops)?;
    Ok((c, t.shown(), ops))
}

/// What to tell the person when a symbol joined device `tag` as an additional main symbol showing the device's
/// points `shared` again.
pub fn additional_words(tag: &str, shared: &[String]) -> String {
    match shared {
        [] => format!("Added an additional main symbol of {tag}."),
        _ => format!("Added an additional main symbol of {tag}; it shows {tag}:{} again, the same points.", shared.join(", ")),
    }
}

/// A wire cut where a symbol was put on it: each part ends on a connection point of the symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CutWire {
    /// Its line, which keeps its first end.
    pub route: RouteId,
    /// The wire as it was, by its number or its ends.
    pub wire: String,
}

/// A wire drawn straight across from a placed symbol to a point it faces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InLineWire {
    /// Its line.
    pub route: RouteId,
    /// The symbol's connection point.
    pub from: ConnectionPointId,
    /// The connection point it faces.
    pub to: ConnectionPointId,
    /// The two points in words (`-K1:1 to -Q1:2`).
    pub words: String,
}

/// Why the built-in symbol `of` begins no device in a project that does not stand on ISO.
#[must_use]
pub fn not_in_the_standard(doc: &Document, of: &Starter) -> String {
    let standard = doc.picked_standard().map_or("The standard", |(_, l)| l.name.as_str());
    format!("{standard} has no symbol `{}`. ISO has one: turn on its symbols in Library ▸ Libraries to use it here.", of.key)
}
