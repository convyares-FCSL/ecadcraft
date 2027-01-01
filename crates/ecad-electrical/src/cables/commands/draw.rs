//! The rules of the drawn cable commands: `cableslash` (a new
//! cable, or onto one that exists), `cableadd` and `cablecore`. Each reads the document and returns
//! the ops to commit and what to report.
//!
//! Excludes: `cableview` and `cablefan` (presentation and fan geometry, measured with the engine's
//! fonts), the interactive forms and the JSON.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::{
    CableId, Core, CoreId, CorePosition, Document, Form, IdAllocator, Item, ItemId, ItemKind, Ledger, Op, PageId, Primitive, Pt, Representation,
    RepresentationId, RouteId, Style, Subject, WireId,
};

use crate::cables::asked::{self, Said};
use crate::cables::commands::cables::{CableInput, NewCable, plan_new};
use crate::cables::slash::{self, Crossings, MAX_CABLE_MEMBERS};
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::phrases::plural;

/// How near a slash already drawn must pass a wire to cross it, in drawing units.
const ON_LINE: f64 = 1e-6;

/// What the slash `from → to` crosses on `page`.
///
/// # Errors
/// `from` and `to` the same point; more wires than a cable holds; no wire.
pub fn crossed(doc: &Document, page: PageId, from: Pt, to: Pt, tol: f64) -> Result<Crossings, CmdError> {
    if from.near(to, tol) {
        return Err(CmdError::input("`from` and `to` must differ"));
    }
    let found = slash::crossings(doc, page, from, to, tol);
    if found.members.len() > MAX_CABLE_MEMBERS {
        return Err(CmdError::refused(slash::too_many()));
    }
    if found.members.is_empty() {
        return Err(CmdError::refused(slash::no_wires(found.ignored.len())));
    }
    Ok(found)
}

/// Which cable a slash makes or continues.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlashTarget {
    /// A new cable.
    New,
    /// A cable not drawn yet: the crossed wires are assigned to it.
    Assign(CableId),
    /// A drawn cable continued on this page.
    Continue(CableId),
}

/// The cable a slash with `existing` (an ID) or `tag` goes to: that cable, or the one with the
/// tag, else a new one.
///
/// # Errors
/// No cable with the ID given.
pub fn slash_target(doc: &Document, existing: Option<CableId>, tag: Option<&str>) -> Result<SlashTarget, CmdError> {
    let k = match existing {
        Some(k) if doc.cables().contains_key(&k) => Some(k),
        Some(_) => return Err(CmdError::NotFound(ecad_model::Noun::Cable)),
        None => tag.and_then(|t| crate::references::cables::cable_tagged(doc, t)),
    };
    Ok(match k {
        Some(k) if !crate::cables::is_drawn(doc, k) => SlashTarget::Assign(k),
        Some(k) => SlashTarget::Continue(k),
        None => SlashTarget::New,
    })
}

/// A new cable made by a slash.
#[derive(Debug, Clone, PartialEq)]
pub struct Slashed {
    pub cable: CableId,
    /// The slash's line.
    pub item: ItemId,
    /// Its representation.
    pub rep: RepresentationId,
    pub ops: Vec<Op>,
}

/// Draws the slash `from → to` of `cable` on `page`, showing the cores `shows`: its line, its representation and their
/// two ops.
pub fn draw_slash(
    ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, from: Pt, to: Pt, shows: BTreeSet<CoreId>,
) -> (ItemId, RepresentationId, [Op; 2]) {
    let (item, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let ops = [
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Line { a: from, b: to })) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(cable),
                page,
                form: Form::Slash { cores: shows },
                role: ecad_model::Role::Slash,
                items: vec![item],
                connection_points: BTreeMap::new(),
                locked: false,
                draws: Default::default(),
            },
        },
    ];
    (item, rep, ops)
}

/// Whether the wires `found` crosses can go into a new cable.
///
/// # Errors
/// One is in a cable already.
pub fn none_in_a_cable(doc: &Document, found: &Crossings) -> Result<(), CmdError> {
    let blocked: Vec<(CorePosition, CableId)> = slash::blocked(doc, &found.members).into_iter().map(|(m, k)| (m.position, k)).collect();
    if blocked.is_empty() { Ok(()) } else { Err(CmdError::refused(slash::already_in_cable(doc, &blocked, "Nothing was created."))) }
}

/// The ops of a new cable whose members are the wires `found` crosses, in crossing order, with the
/// slash `from → to` on `page` as its drawn representation. Its tag, cable type, length and cores are as `said`.
///
/// # Errors
/// A crossed wire already in a cable; a tag that does not read or is taken; a length that is no length; a cable type with
/// fewer cores than wires crossed, or cores it does not have.
#[allow(clippy::too_many_arguments)]
pub fn slash_new(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, from: Pt, to: Pt, found: &Crossings, said: &Said,
) -> Result<Slashed, CmdError> {
    let doc = ledger.document();
    none_in_a_cable(doc, found)?;
    // The tag is settled first, with the next free one named when it is taken.
    if let Some(tag) = &said.tag {
        crate::devices::tags::new_cable_tag(ledger, &mut high.clone(), Some(tag))?;
    }
    let fields = CableInput {
        tag: said.tag.clone().map(Some),
        cable_type: said.cable_type.clone().map(Some),
        length: said.length.clone().map(Some),
        ..CableInput::default()
    };
    let NewCable { id: cable, mut ops, .. } = plan_new(ledger, ids, high, &fields)?;
    let mut shows = BTreeSet::new();
    for op in &mut ops {
        if let Op::CreateCable { cable, .. } = op {
            shows = asked::place(doc, cable, found, said)?;
        }
    }
    let (item, rep, drawn) = draw_slash(ids, page, style, cable, from, to, shows);
    ops.extend(drawn);
    Ok(Slashed { cable, item, rep, ops })
}

/// The wires a slash crossed, in crossing order (the `wires` of a result).
pub fn crossing_wires(members: &[slash::Crossing]) -> Vec<WireId> {
    members.iter().filter_map(|m| m.wire()).collect()
}

/// The loose lines (no wire yet) a slash crossed, in crossing order (the `lines` of a result).
pub fn crossing_lines(members: &[slash::Crossing]) -> Vec<RouteId> {
    members.iter().filter_map(|m| m.position.route()).collect()
}

/// The slash onto a cable not drawn yet: the ops, the slash's line and representation, and
/// the core label each crossed line took.
#[derive(Debug, Clone, PartialEq)]
pub struct SlashAssign {
    /// The slash's line.
    pub item: ItemId,
    /// Its representation.
    pub rep: RepresentationId,
    /// Each crossed line's core label, in crossing order.
    pub cores: Vec<Option<String>>,
    pub ops: Vec<Op>,
}

/// `cableslash` onto cable `k` that is not drawn: the crossed wires become its members in
/// crossing order with its free cores' labels, plus the slash `from → to` on `page`.
///
/// # Errors
/// A wire already in a cable, more wires than free cores, too many members; nothing is written.
#[allow(clippy::too_many_arguments)]
pub fn plan_slash_assign(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, k: CableId, from: Pt, to: Pt, found: &Crossings,
) -> Result<SlashAssign, CmdError> {
    let blocked: Vec<(CorePosition, CableId)> = slash::blocked(doc, &found.members).into_iter().map(|(m, c)| (m.position, c)).collect();
    if !blocked.is_empty() {
        return Err(crate::cables::commands::cables::already_in_cable(slash::already_in_cable(doc, &blocked, "Nothing was changed.")));
    }
    if found.members.len() > MAX_CABLE_MEMBERS {
        return Err(crate::cables::commands::cables::too_many());
    }
    let cores = crate::cables::commands::cables::assign_cores(doc, k, found.members.len())?;
    let mut ops = Vec::new();
    let mut shows = BTreeSet::new();
    // Each crossed line takes its core, the stored unplaced one of that label.
    if let Some(before) = doc.cables().get(&k) {
        let mut after = before.clone();
        for (m, core) in found.members.iter().zip(cores.iter()) {
            let label = core.as_deref().and_then(|c| ecad_model::CoreLabel::new(c).ok());
            shows.insert(crate::styles::cable::place_core(&mut after, label, m.position, Some(m.route)));
        }
        ops.extend(Op::modify_cable(k, before, after));
    }
    let (item, rep, drawn) = draw_slash(ids, page, style, k, from, to, shows);
    ops.extend(drawn);
    Ok(SlashAssign { item, rep, cores, ops })
}

/// The ops of `cableadd`: `wires` become members of `existing`, or of a new cable tagged
/// `tag` (or the next free tag). A cable with a core offer gives each new member the next free
/// core, in the order given, or with `cores` the core named for it. A slash of the cable that crosses an added wire shows it from now on. Returns the cable
/// and the ops.
///
/// # Errors
/// A wire already in a cable or listed twice; no cable with the ID given; more members than a
/// cable holds; more wires than free cores onto a cable not drawn yet; a core named that is not spare; a tag that
/// does not read or is taken. Nothing is changed then.
pub fn add_to_cable(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, existing: Option<CableId>, conductors: &[WireId], cores: Option<&[String]>,
    tag: Option<&str>,
) -> Result<(CableId, Vec<Op>), CmdError> {
    let doc = ledger.document();
    // A conductor is in at most one cable (several are not supported).
    let blocked: Vec<(CorePosition, CableId)> =
        conductors.iter().filter_map(|w| doc.cables_of(*w).first().map(|k| (CorePosition::Wire(*w), *k))).collect();
    if !blocked.is_empty() {
        return Err(CmdError::refused(slash::already_in_cable(doc, &blocked, "Nothing was changed.")));
    }
    // Each wire once per call, and the cap holds for the whole cable, not only for one call.
    let mut seen = BTreeSet::new();
    if let Some(w) = conductors.iter().find(|w| !seen.insert(**w)) {
        return Err(CmdError::refused(format!("`wires` lists wire {} twice; nothing was changed", slash::wire_words(doc, *w))));
    }
    let had = match existing {
        Some(c) => doc
            .cables()
            .get(&c)
            .ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?
            .cores
            .iter()
            .filter(|m| m.position != CorePosition::Unplaced)
            .count(),
        None => 0,
    };
    if had.saturating_add(conductors.len()) > MAX_CABLE_MEMBERS {
        return Err(CmdError::refused(format!("a cable holds at most {MAX_CABLE_MEMBERS} wires; nothing was changed")));
    }
    let mut ops = Vec::new();
    // Onto a cable not drawn yet, never more wires than free cores.
    if let Some(k) = existing
        && !crate::cables::is_drawn(doc, k)
    {
        crate::cables::commands::cables::assign_cores(doc, k, conductors.len())?;
    }
    let mut free: VecDeque<String> =
        existing.and_then(|k| crate::cables::cores::cable_cores(doc, k)).map(|c| c.free.into_iter().collect()).unwrap_or_default();
    if let Some(named) = cores {
        free = named_cores(doc, existing, named, conductors.len())?;
    }
    let (cable, before, mut after) = match existing.and_then(|c| doc.cables().get(&c).map(|x| (c, x))) {
        Some((c, x)) => (c, Some(x), x.clone()),
        None => {
            let c: CableId = ids.fresh();
            let mut cable = ecad_model::Cable::default();
            // Every new cable gets a tag (`-W01`, or `-W?1` with provisional tags).
            let t = crate::devices::tags::new_cable_tag(ledger, high, tag)?;
            cable.tag = ecad_model::naming::tag::TagSlot::of_text(Some(&t.text), t.state);
            (c, None, cable)
        }
    };
    let mut added: BTreeMap<CorePosition, CoreId> = BTreeMap::new();
    // Each wire takes the next free core, the stored unplaced one of that label.
    for w in conductors {
        let label = free.pop_front().and_then(|l| ecad_model::CoreLabel::new(&l).ok());
        added.insert(CorePosition::Wire(*w), crate::styles::cable::place_core(&mut after, label, CorePosition::Wire(*w), None));
    }
    match before {
        Some(b) => {
            ops.extend(Op::modify_cable(cable, b, after));
            ops.extend(shown_by_slashes(doc, cable, &added));
        }
        None => ops.push(Op::CreateCable { id: cable, cable: after }),
    }
    Ok((cable, ops))
}

/// The cores `named` for `wires` wires joining cable `existing`, as the cable writes them.
///
/// # Errors
/// No cable with it, not one core for each wire, a core named twice, or one that is not free.
fn named_cores(doc: &Document, existing: Option<CableId>, named: &[String], wires: usize) -> Result<VecDeque<String>, CmdError> {
    let refused = |why: String| Err(CmdError::refused(format!("{why} Nothing was changed.")));
    let Some((k, cab)) = existing.and_then(|k| doc.cables().get(&k).map(|c| (k, c))) else {
        return refused("`cores` names the cores of a cable that exists: give its `cable` too.".into());
    };
    if named.len() != wires {
        let (cores, wires) = (plural(named.len(), "core", "cores"), plural(wires, "wire", "wires"));
        return refused(format!("`cores` names {cores} for {wires}: give one core for each wire."));
    }
    let title = crate::cables::cable_title(doc, k);
    // Each label's core; of two with one label, the one with no wire.
    let mut at: BTreeMap<String, &Core> = BTreeMap::new();
    for c in &cab.cores {
        let Some(l) = c.label_str() else { continue };
        let free = c.position == CorePosition::Unplaced;
        at.entry(l.trim().to_uppercase())
            .and_modify(|x| {
                if free {
                    *x = c
                }
            })
            .or_insert(c);
    }
    let mut taken = BTreeSet::new();
    let mut out = VecDeque::new();
    for n in named {
        let key = n.trim().to_uppercase();
        match at.get(&key) {
            None => return refused(format!("{title} has no core {}.", n.trim())),
            Some(c) if c.position != CorePosition::Unplaced => return refused(format!("Core {} of {title} has a wire already.", n.trim())),
            Some(c) if c.is_spare() => {
                return refused(format!("Core {} of {title} is marked Spare, left open on purpose: untick Spare first.", n.trim()));
            }
            Some(_) if !taken.insert(key) => return refused(format!("`cores` names core {} twice.", n.trim())),
            Some(c) => out.extend(c.label_str().map(str::to_string)),
        }
    }
    Ok(out)
}

/// Each slash of `cable` that crosses one of the cores just `added` (by where they sit) shows it too.
fn shown_by_slashes(doc: &Document, cable: CableId, added: &BTreeMap<CorePosition, CoreId>) -> Vec<Op> {
    let mut out = Vec::new();
    for (id, r) in doc.representations_of(Subject::Cable(cable)) {
        let Some(shows) = r.form.slash() else { continue };
        let lines = r.items.iter().filter_map(|i| match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(Primitive::Line { a, b })) => Some((*a, *b)),
            _ => None,
        });
        let mut cores = shows.clone();
        cores.extend(lines.flat_map(|(a, b)| slash::crossings(doc, r.page, a, b, ON_LINE).members).filter_map(|m| added.get(&m.position).copied()));
        if cores != *shows {
            let after = Representation { form: Form::Slash { cores }, ..r.clone() };
            out.push(Op::ModifyRepresentation { id, before: r.clone(), after });
        }
    }
    out
}

/// A core label as given: `None` (null), or text (empty or spaces clear it).
///
/// # Errors
/// A label with a control character, or too long.
fn core_label(text: Option<&str>) -> Result<Option<String>, CmdError> {
    crate::terminal_strips::core_label(text)
}

/// Core `index` of `cable` relabelled `new`.
///
/// # Errors
/// A label the stored form does not take.
fn relabel(cable: &mut ecad_model::Cable, index: usize, new: Option<&str>) -> Result<(), CmdError> {
    let label = new.map(ecad_model::CoreLabel::new).transpose().map_err(|e| CmdError::refused(format!("Core label: {e}")))?;
    if let Some(m) = cable.cores.get_mut(index) {
        m.label = label;
    }
    Ok(())
}

/// One member's core label set by `cablecore`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreSet {
    pub cable: CableId,
    pub conductor: WireId,
    /// The member's index in the cable.
    pub index: usize,
    /// The label as stored.
    pub core: Option<String>,
    /// The other members with the same label (duplicates allowed).
    pub duplicates: Vec<WireId>,
    /// Empty when the label is unchanged.
    pub ops: Vec<Op>,
}

/// `cablecore {wire, core}`: the ops setting or clearing wire
/// `conductor`'s core label.
///
/// # Errors
/// No such wire; the wire is not in a cable; a label that does not read.
pub fn core(doc: &Document, conductor: WireId, core: Option<&str>) -> Result<CoreSet, CmdError> {
    let core = core_label(core)?;
    if !doc.wires().contains_key(&conductor) {
        return Err(CmdError::NotFound(ecad_model::Noun::Wire));
    }
    let Some(cable) = doc.cables_of(conductor).first().copied() else {
        return Err(CmdError::refused(format!("Wire {} is not in a cable.", slash::wire_words(doc, conductor))));
    };
    let cab = doc.cables().get(&cable).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
    let members = cab.cores.as_slice();
    let index = members.iter().position(|m| m.wire() == Some(conductor)).ok_or(CmdError::NotFound(ecad_model::Noun::Wire))?;
    let old = members.get(index).and_then(|m| m.label_str().map(str::to_string));
    let duplicates = match core.as_deref() {
        Some(c) => members.iter().filter(|m| m.wire() != Some(conductor) && m.label_str() == Some(c)).filter_map(|m| m.wire()).collect(),
        None => Vec::new(),
    };
    let mut after = cab.clone();
    if old != core {
        relabel(&mut after, index, core.as_deref())?;
    }
    let ops = Op::modify_cable(cable, cab, after).into_iter().collect();
    Ok(CoreSet { cable, conductor, index, core, duplicates, ops })
}

/// `cablecore {cable, cores}`: one label (or null) per member of `cable`, in member order. The
/// labels as stored, and the ops (empty when nothing changes).
///
/// # Errors
/// No such cable; not one label per member; a label that does not read (`Core 2: …`).
pub fn cores(doc: &Document, cable: CableId, given: &[Option<String>]) -> Result<(Vec<Option<String>>, Vec<Op>), CmdError> {
    let cab = doc.cables().get(&cable).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
    let members = &cab.cores;
    if given.len() != members.len() {
        return Err(CmdError::refused(format!(
            "`cores` must list one label (or null) per member: cable {} has {} members",
            crate::cables::cable_title(doc, cable),
            members.len()
        )));
    }
    let mut cores = Vec::with_capacity(given.len());
    for (i, v) in given.iter().enumerate() {
        cores.push(core_label(v.as_deref()).map_err(|e| CmdError::refused(format!("Core {}: {e}", i + 1)))?);
    }
    let mut after = cab.clone();
    for (index, (m, new)) in members.iter().zip(&cores).enumerate() {
        if m.label_str() != new.as_deref() {
            relabel(&mut after, index, new.as_deref())?;
        }
    }
    Ok((cores, Op::modify_cable(cable, cab, after).into_iter().collect()))
}
