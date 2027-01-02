//! The ops that make, change and take away what a single-line page draws.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{
    Aid, AidId, Definition, DefinitionId, Device, DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Op, PageId, Placement, Primitive,
    Pt, Representation, RepresentationId, Role, SingleLine, SingleLineSymbol, Style, Subject, SymbolInstance,
};

use super::lines_ending_on;

/// Something new on a single-line page, and the ops that make it.
pub(crate) struct Planned {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub ops: Vec<Op>,
}

fn plan(ids: &mut IdAllocator, page: PageId, style: Style, what: SingleLine, form: Form, kind: ItemKind) -> Planned {
    let (aid, rep, item): (AidId, RepresentationId, ItemId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let drawn = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Aid(aid),
        page,
        form,
        role: Role::SingleLine,
        items: vec![item],
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    };
    let ops = vec![
        Op::CreateAid { id: aid, aid: Aid::SingleLine(what) },
        Op::AddItem { id: item, item: Item::new(page, style, kind) },
        Op::LinkRepresentation { id: rep, rep: drawn },
    ];
    Planned { aid, rep, item, ops }
}

/// Device `device`'s single-line symbol `definition` at `placement` on `page`.
pub(crate) fn plan_symbol(
    ids: &mut IdAllocator, page: PageId, style: Style, device: DeviceId, definition: DefinitionId, placement: Placement,
) -> Planned {
    let kind = ItemKind::Symbol(SymbolInstance { definition, placement });
    plan(ids, page, style, SingleLine::Symbol(SingleLineSymbol { device }), Form::Symbol, kind)
}

/// A line or a busbar along `path` on `page`.
pub(crate) fn plan_path(ids: &mut IdAllocator, page: PageId, style: Style, what: SingleLine, path: Vec<Pt>) -> Planned {
    let kind = match path.as_slice() {
        [a, b] => Primitive::Line { a: *a, b: *b },
        _ => Primitive::Polyline { vertices: path, closed: false, bulges: Default::default() },
    };
    plan(ids, page, style, what, Form::Drawn, ItemKind::Primitive(kind))
}

/// A new device of single-line symbol `def`, with no symbol in the schematic yet: of the type the symbol says, and at the
/// location and function of where it is put. Its definition is left for the symbol it gets there.
pub(crate) fn new_device(doc: &Document, def: &Definition, page: PageId, at: Pt) -> Device {
    use crate::locations::designations::Aspect;
    use crate::locations::{boxes_on, context_in};
    use ecad_model::document::book::Place;
    let boxes = boxes_on(doc, page);
    let key = |a| context_in(doc, a, page, Some(at), &boxes).key;
    let device_type = def.device_type.clone();
    Device {
        network_connections: crate::devices::network::starting(doc, &device_type),
        device_type,
        location: Place::proposed(key(Aspect::Location).and_then(|k| ecad_model::LocationId::parse(&k))),
        function: Place::proposed(key(Aspect::Function).and_then(|k| ecad_model::FunctionId::parse(&k))),
        ..Device::default()
    }
}

/// The ops that take aid `a` off its page.
fn remove_ops(doc: &Document, a: AidId) -> Vec<Op> {
    let mut ops = Vec::new();
    for (rid, r) in doc.representations_of(Subject::Aid(a)) {
        ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
        ops.extend(r.items.iter().filter_map(|i| Some(Op::RemoveItem { id: *i, item: doc.items().get(i)?.clone() })));
    }
    ops.extend(doc.aids().get(&a).map(|aid| Op::DeleteAid { id: a, aid: aid.clone() }));
    ops
}

/// What an edit's own `ops` mean for the single-line pages of `doc`, which has them already: a device deleted takes its symbols along,
/// a symbol or a busbar gone the lines that ended on it, and a cable deleted leaves its line as a feed with no cable.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut gone: BTreeSet<AidId> = BTreeSet::new();
    let mut symbols: BTreeSet<AidId> = BTreeSet::new();
    let mut feeds: BTreeMap<AidId, Aid> = BTreeMap::new();
    for op in ops {
        match op {
            Op::DeleteDevice { id, .. } if !doc.devices().contains_key(id) => symbols.extend(doc.single_line_symbols_of(*id)),
            Op::DeleteAid { id, aid: Aid::SingleLine(_) } if !doc.aids().contains_key(id) => {
                gone.insert(*id);
            }
            Op::DeleteCable { id, .. } if !doc.cables().contains_key(id) => {
                feeds.extend(doc.single_lines_of(*id).into_iter().filter_map(|a| Some((a, doc.aids().get(&a)?.clone()))));
            }
            _ => {}
        }
    }
    gone.extend(&symbols);
    let lines = lines_ending_on(doc, &gone);
    let mut out: Vec<Op> = symbols.iter().chain(&lines).flat_map(|a| remove_ops(doc, *a)).collect();
    for (id, before) in feeds.into_iter().filter(|(a, _)| !lines.contains(a)) {
        if let Aid::SingleLine(SingleLine::Line(l)) = &before {
            let after = Aid::SingleLine(SingleLine::Line(ecad_model::SingleLineLine { cable: None, ..l.clone() }));
            out.push(Op::ModifyAid { id, before, after });
        }
    }
    out
}

/// The ops that make the single-line symbols of device `from` those of `into`, which it becomes.
pub(crate) fn repoint_ops(doc: &Document, from: DeviceId, into: DeviceId) -> Vec<Op> {
    let after = Aid::SingleLine(SingleLine::Symbol(SingleLineSymbol { device: into }));
    let of = doc.single_line_symbols_of(from).into_iter();
    of.filter_map(|a| Some(Op::ModifyAid { id: a, before: doc.aids().get(&a)?.clone(), after: after.clone() })).collect()
}
