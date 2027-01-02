//! Objects the debugger follows: ops as before/after views, what each op touches, labels and JSON.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::checks::About;
use ecad_model::{ConnectionPointId, Document, ItemId, ItemKind, Op, PageId, RepresentationId, Subject, Transaction};
use serde_json::{Value, json};

use super::debug::*;
use crate::project::Mapped;

/// One op's target, before and after values (JSON of the model's own serialisation).
#[derive(Debug, Clone, PartialEq)]
pub struct OpView {
    pub name: &'static str,
    /// Every object the op names: its target first, then the objects it refers to.
    pub targets: Vec<ObjectId>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

fn val<T: serde::Serialize>(v: &T) -> Option<Value> {
    Some(serde_json::to_value(v).unwrap_or_else(|e| Value::String(format!("(cannot show: {e})"))))
}

/// An op's view.
pub fn op_view(op: &Op) -> OpView {
    let (before, after) = match op {
        Op::AddPage { page, index, .. } => (None, val(&json!({"page": page, "index": index}))),
        Op::RemovePage { page, index, .. } => (val(&json!({"page": page, "index": index})), None),
        Op::ModifyPage { before, after, .. } => (val(before), val(after)),
        Op::AddLayer { layer, .. } => (None, val(layer)),
        Op::RemoveLayer { layer, .. } => (val(layer), None),
        Op::AddItem { item, .. } => (None, val(item)),
        Op::ModifyItem { before, after, .. } => (val(before), val(after)),
        Op::RemoveItem { item, .. } => (val(item), None),
        Op::CreateDevice { device, .. } => (None, val(device)),
        Op::DeleteDevice { device, .. } => (val(device), None),
        Op::ModifyDevice { before, after, .. } => (val(before), val(after)),
        Op::SetDeviceDefinition { before, after, .. } => (val(before), val(after)),
        Op::AddConnectionPoint { connection_point, .. } => (None, val(connection_point)),
        Op::RemoveConnectionPoint { connection_point, .. } => (val(connection_point), None),
        Op::ModifyConnectionPoint { before, after, .. } => (val(before), val(after)),
        Op::LinkRepresentation { rep, .. } => (None, val(rep)),
        Op::ModifyRepresentation { before, after, .. } => (val(before), val(after)),
        Op::UnlinkRepresentation { rep, .. } => (val(rep), None),
        Op::CreateWire { wire, .. } => (None, val(wire)),
        Op::DeleteWire { wire, .. } => (val(wire), None),
        Op::ModifyWire { before, after, .. } => (val(before), val(after)),
        Op::AddRoute { route, .. } => (None, val(route)),
        Op::RemoveRoute { route, .. } => (val(route), None),
        Op::ModifyRoute { before, after, .. } => (val(before), val(after)),
        Op::CreateAid { aid, .. } => (None, val(aid)),
        Op::DeleteAid { aid, .. } => (val(aid), None),
        Op::ModifyAid { before, after, .. } => (val(before), val(after)),
        Op::CreateLoosePart { part, .. } => (None, val(part)),
        Op::DeleteLoosePart { part, .. } => (val(part), None),
        Op::ModifyLoosePart { before, after, .. } => (val(before), val(after)),
        Op::CreateEnclosure { enclosure, .. } => (None, val(enclosure)),
        Op::DeleteEnclosure { enclosure, .. } => (val(enclosure), None),
        Op::ModifyEnclosure { before, after, .. } => (val(before), val(after)),
        Op::CreatePanelItem { item, .. } => (None, val(item)),
        Op::DeletePanelItem { item, .. } => (val(item), None),
        Op::ModifyPanelItem { before, after, .. } => (val(before), val(after)),
        Op::CreateUnderlay { underlay, .. } => (None, val(underlay)),
        Op::DeleteUnderlay { underlay, .. } => (val(underlay), None),
        Op::ModifyUnderlay { before, after, .. } => (val(before), val(after)),
        Op::CreateImage { image, .. } => (None, val(image)),
        Op::DeleteImage { image, .. } => (val(image), None),
        Op::ModifyImage { before, after, .. } => (val(before), val(after)),
        Op::CreateAttachment { attachment, .. } => (None, val(attachment)),
        Op::DeleteAttachment { attachment, .. } => (val(attachment), None),
        Op::ModifyAttachment { before, after, .. } => (val(before), val(after)),
        Op::CreatePlacedImage { placed, .. } => (None, val(placed)),
        Op::DeletePlacedImage { placed, .. } => (val(placed), None),
        Op::ModifyPlacedImage { before, after, .. } => (val(before), val(after)),
        Op::CreateCable { cable, .. } => (None, val(cable)),
        Op::DeleteCable { cable, .. } => (val(cable), None),
        Op::ModifyCable { before, after, .. } => (val(before), val(after)),
        Op::SetProperty { key, before, after, .. } => (val(&json!({ key.as_str(): before })), val(&json!({ key.as_str(): after }))),
        Op::EmbedDefinition { definition, .. } => (None, val(definition)),
        Op::RemoveDefinition { definition, .. } => (val(definition), None),
        Op::SetProjectSettings { before, after } => (val(before), val(after)),
        Op::NameVersion { name, at, .. } => (None, val(&json!({"name": name, "at": at}))),
        Op::UnnameVersion { name, at, .. } => (val(&json!({"name": name, "at": at})), None),
        Op::AddFolder { folder, index, .. } => (None, val(&json!({"folder": folder, "index": index}))),
        Op::RemoveFolder { folder, index, .. } => (val(&json!({"folder": folder, "index": index})), None),
        Op::ModifyFolder { before, after, .. } => (val(before), val(after)),
        Op::SetStyle { layer, catalogue, id, before, after } => (
            val(&json!({"layer": layer, "catalogue": catalogue, "id": id, "record": before})),
            val(&json!({"layer": layer, "catalogue": catalogue, "id": id, "record": after})),
        ),
        Op::SetLibrary { before, after, .. } => (before.as_ref().and_then(val), after.as_ref().and_then(val)),
        Op::SetStandard { before, after } => (val(before), val(after)),
        Op::SetFieldRule { at, field, before, after } => {
            (val(&json!({"at": at, "field": field, "rule": before})), val(&json!({"at": at, "field": field, "rule": after})))
        }
        Op::SetCheckSwitch { at, check, before, after } => {
            (val(&json!({"at": at, "check": check, "on": before})), val(&json!({"at": at, "check": check, "on": after})))
        }
        Op::SetBomOrder { row, before, after } => {
            (before.as_ref().and_then(|o| val(&json!({"row": row, "order": o}))), after.as_ref().and_then(|o| val(&json!({"row": row, "order": o}))))
        }
        Op::SetBomGroup { before, after, .. } => (val(before), val(after)),
        Op::SetBomPlace { part, before, after } => {
            let of = |p: &Option<Box<ecad_model::objects::item_order::ItemPlace>>| p.as_ref().and_then(|p| val(&json!({"part": part, "place": p})));
            (of(before), of(after))
        }
        Op::CreateOutputSet { set, .. } => (None, val(set)),
        Op::DeleteOutputSet { set, .. } => (val(set), None),
        Op::ModifyOutputSet { before, after, .. } => (val(before), val(after)),
        Op::CreateReport { report, .. } => (None, val(report)),
        Op::DeleteReport { report, .. } => (val(report), None),
        Op::ModifyReport { before, after, .. } => (val(before), val(after)),
        Op::SetOutputPage { page, before, after, .. } => {
            (val(&json!({"page": page, "left_out": before})), val(&json!({"page": page, "left_out": after})))
        }
        Op::SetIgnore { finding, before, after } => (
            before.as_ref().and_then(|i| val(&json!({"finding": finding, "ignored": i}))),
            after.as_ref().and_then(|i| val(&json!({"finding": finding, "ignored": i}))),
        ),
        Op::AddDesignation(e) => (None, val(e)),
        Op::RemoveDesignation(e) => (val(e), None),
        Op::ModifyDesignation { before, after } => (val(before), val(after)),
        Op::ModifyProject { before, after } => (val(before), val(after)),
        Op::AddDeviceLink { link, .. } => (None, val(link)),
        Op::RemoveDeviceLink { link, .. } => (val(link), None),
    };
    OpView { name: op.name(), targets: op_targets(op), before, after }
}

fn item_references(item: &ecad_model::Item, out: &mut Vec<ObjectId>) {
    out.push(ObjectId::Page(item.page));
    out.push(ObjectId::Layer(item.style.layer));
    if let ItemKind::Symbol(s) = &item.kind {
        out.push(ObjectId::Definition(s.definition));
    }
}

fn rep_references(rep: &ecad_model::Representation, out: &mut Vec<ObjectId>) {
    out.push(rep.subject.into());
    out.push(ObjectId::Page(rep.page));
    out.extend(rep.items.iter().map(|i| ObjectId::Item(*i)));
    out.extend(rep.connection_points.keys().map(|t| ObjectId::ConnectionPoint(*t)));
}

/// Every object an op names: its target first.
pub(crate) fn op_targets(op: &Op) -> Vec<ObjectId> {
    let mut out = Vec::new();
    match op {
        Op::AddPage { id, page, .. } | Op::RemovePage { id, page, .. } => {
            out.push(ObjectId::Page(*id));
            out.extend(page.kind.strip().map(ObjectId::Device));
        }
        Op::ModifyPage { id, before, .. } => {
            out.push(ObjectId::Page(*id));
            out.extend(before.kind.strip().map(ObjectId::Device));
        }
        Op::AddLayer { id, .. } | Op::RemoveLayer { id, .. } => out.push(ObjectId::Layer(*id)),
        Op::AddItem { id, item } | Op::RemoveItem { id, item } => {
            out.push(ObjectId::Item(*id));
            item_references(item, &mut out);
        }
        Op::ModifyItem { id, before, after } => {
            out.push(ObjectId::Item(*id));
            item_references(before, &mut out);
            item_references(after, &mut out);
        }
        Op::CreateDevice { id, device } | Op::DeleteDevice { id, device } => {
            out.push(ObjectId::Device(*id));
            out.extend(device.definition.map(ObjectId::Definition));
        }
        Op::ModifyDevice { id, before, after } => {
            out.push(ObjectId::Device(*id));
            out.extend(before.definition.iter().chain(&after.definition).copied().map(ObjectId::Definition));
        }
        Op::SetDeviceDefinition { id, before, after } => {
            out.push(ObjectId::Device(*id));
            out.extend(before.iter().chain(after).copied().map(ObjectId::Definition));
        }
        Op::AddConnectionPoint { id, connection_point }
        | Op::RemoveConnectionPoint { id, connection_point }
        | Op::ModifyConnectionPoint { id, after: connection_point, .. } => {
            out.push(ObjectId::ConnectionPoint(*id));
            out.push(match connection_point.owner {
                ecad_model::ConnectionPointOwner::Device(c) => ObjectId::Device(c),
                ecad_model::ConnectionPointOwner::Aid(a) => ObjectId::Aid(a),
            });
        }
        Op::LinkRepresentation { id, rep } | Op::UnlinkRepresentation { id, rep } => {
            out.push(ObjectId::Representation(*id));
            rep_references(rep, &mut out);
        }
        Op::ModifyRepresentation { id, before, after } => {
            out.push(ObjectId::Representation(*id));
            rep_references(before, &mut out);
            rep_references(after, &mut out);
        }
        Op::CreateWire { id, wire } | Op::DeleteWire { id, wire } => {
            out.push(ObjectId::Wire(*id));
            out.extend(wire.ends.iter().map(|t| ObjectId::ConnectionPoint(*t)));
        }
        Op::ModifyWire { id, .. } => out.push(ObjectId::Wire(*id)),
        Op::AddRoute { id, route } | Op::RemoveRoute { id, route } => {
            out.push(ObjectId::Route(*id));
            out.push(ObjectId::Page(route.page));
            out.extend(route.points_landed().map(ObjectId::ConnectionPoint));
        }
        Op::ModifyRoute { id, before, after } => {
            out.push(ObjectId::Route(*id));
            out.extend(before.points_landed().chain(after.points_landed()).map(ObjectId::ConnectionPoint));
        }
        Op::CreateAid { id, .. } | Op::DeleteAid { id, .. } | Op::ModifyAid { id, .. } => out.push(ObjectId::Aid(*id)),
        Op::CreateLoosePart { id, .. } | Op::DeleteLoosePart { id, .. } | Op::ModifyLoosePart { id, .. } => out.push(ObjectId::LoosePart(*id)),
        Op::CreateEnclosure { id, .. } | Op::DeleteEnclosure { id, .. } | Op::ModifyEnclosure { id, .. } => out.push(ObjectId::Enclosure(*id)),
        Op::CreatePanelItem { id, item } | Op::DeletePanelItem { id, item } => {
            out.push(ObjectId::PanelItem(*id));
            out.push(ObjectId::Enclosure(item.enclosure));
        }
        Op::ModifyPanelItem { id, .. } => out.push(ObjectId::PanelItem(*id)),
        Op::CreateUnderlay { id, underlay } | Op::DeleteUnderlay { id, underlay } => {
            out.push(ObjectId::Underlay(*id));
            out.push(ObjectId::Page(underlay.page));
        }
        Op::ModifyUnderlay { id, .. } => out.push(ObjectId::Underlay(*id)),
        Op::CreateImage { id, .. } | Op::DeleteImage { id, .. } | Op::ModifyImage { id, .. } => out.push(ObjectId::Image(*id)),
        Op::CreateAttachment { id, .. } | Op::DeleteAttachment { id, .. } | Op::ModifyAttachment { id, .. } => out.push(ObjectId::Attachment(*id)),
        Op::CreatePlacedImage { id, placed } | Op::DeletePlacedImage { id, placed } => {
            out.extend([ObjectId::PlacedImage(*id), ObjectId::Image(placed.image), ObjectId::Page(placed.page)]);
        }
        Op::ModifyPlacedImage { id, .. } => out.push(ObjectId::PlacedImage(*id)),
        Op::CreateCable { id, cable } | Op::DeleteCable { id, cable } => {
            out.push(ObjectId::Cable(*id));
            out.extend(cable.cores.iter().filter_map(member_object));
        }
        Op::ModifyCable { id, before, after } => {
            out.push(ObjectId::Cable(*id));
            out.extend(before.cores.iter().chain(&after.cores).filter_map(member_object));
        }
        Op::SetProperty { object, .. } => out.push(match object {
            ecad_model::ObjectRef::Device(c) => ObjectId::Device(*c),
            ecad_model::ObjectRef::Wire(c) => ObjectId::Wire(*c),
            ecad_model::ObjectRef::Cable(c) => ObjectId::Cable(*c),
            ecad_model::ObjectRef::Page(p) => ObjectId::Page(*p),
            ecad_model::ObjectRef::Project | ecad_model::ObjectRef::Standard => ObjectId::Settings,
        }),
        Op::EmbedDefinition { id, .. } | Op::RemoveDefinition { id, .. } => out.push(ObjectId::Definition(*id)),
        Op::SetProjectSettings { .. } | Op::ModifyProject { .. } => out.push(ObjectId::Settings),
        // A location or function is the project's own data, like its defaults.
        Op::AddDesignation(_) | Op::RemoveDesignation(_) | Op::ModifyDesignation { .. } => out.push(ObjectId::Settings),
        // The reports and the output sets are shown with the settings.
        Op::CreateReport { .. } | Op::DeleteReport { .. } | Op::ModifyReport { .. } => out.push(ObjectId::Settings),
        Op::CreateOutputSet { .. } | Op::DeleteOutputSet { .. } | Op::ModifyOutputSet { .. } | Op::SetOutputPage { .. } => {
            out.push(ObjectId::Settings);
        }
        // A device link shows in the history of both devices it joins.
        Op::AddDeviceLink { link, .. } | Op::RemoveDeviceLink { link, .. } => {
            out.push(ObjectId::Device(link.a));
            out.push(ObjectId::Device(link.b));
        }
        // A typed order shows in the history of the thing its row is of, when it names one.
        Op::SetBomOrder { row, .. } => {
            use ecad_model::objects::bom::{RowOwner, RowPart};
            out.push(ObjectId::Settings);
            if let RowPart::Of { owner, .. } = &row.part {
                match owner {
                    RowOwner::Device(x) => out.push(ObjectId::Device(*x)),
                    RowOwner::Item(x) => out.push(ObjectId::LoosePart(*x)),
                    RowOwner::Enclosure(x) => out.push(ObjectId::Enclosure(*x)),
                    RowOwner::PanelItem(x) => out.push(ObjectId::PanelItem(*x)),
                    RowOwner::Cable(x) => out.push(ObjectId::Cable(*x)),
                }
            }
        }
        // The groups and places of the parts list are the project's.
        Op::SetBomGroup { .. } | Op::SetBomPlace { .. } => out.push(ObjectId::Settings),
        // An ignored finding shows in the history of what it is about.
        Op::SetIgnore { finding, .. } => {
            out.push(ObjectId::Settings);
            out.extend(finding.about.iter().filter_map(|a| about_object(*a)));
        }
        Op::NameVersion { .. } | Op::UnnameVersion { .. } => {}
        // Folders are not among the debugger's objects yet.
        Op::AddFolder { .. } | Op::RemoveFolder { .. } | Op::ModifyFolder { .. } => {}
        // The standard and style records are project-wide, like the settings.
        Op::SetStyle { .. } | Op::SetLibrary { .. } | Op::SetStandard { .. } | Op::SetFieldRule { .. } | Op::SetCheckSwitch { .. } => {
            out.push(ObjectId::Settings)
        }
    }
    let mut seen = BTreeSet::new();
    out.retain(|i| seen.insert(*i));
    out
}

/// The debugger's object of what a finding is about (folders, potentials, locations and functions have none).
fn about_object(a: About) -> Option<ObjectId> {
    match a {
        About::Wire(x) => Some(ObjectId::Wire(x)),
        About::Route(x) => Some(ObjectId::Route(x)),
        About::ConnectionPoint(x) => Some(ObjectId::ConnectionPoint(x)),
        About::Device(x) => Some(ObjectId::Device(x)),
        About::Aid(x) => Some(ObjectId::Aid(x)),
        About::Symbol(x) => Some(ObjectId::Representation(x)),
        About::Cable(x) => Some(ObjectId::Cable(x)),
        About::Enclosure(x) => Some(ObjectId::Enclosure(x)),
        About::PanelItem(x) => Some(ObjectId::PanelItem(x)),
        About::Page(x) => Some(ObjectId::Page(x)),
        About::Folder(_) | About::Potential(_) | About::Location(_) | About::Function(_) => None,
    }
}

/// The typed BOM orders, as the project's settings show them.
#[derive(serde::Serialize)]
struct OrdersView<'a>(#[serde(with = "ecad_model::objects::bom::as_list")] &'a ecad_model::objects::bom::BomOrders);

/// The places in the parts list, as the project's settings show them.
#[derive(serde::Serialize)]
struct PlacesView<'a>(#[serde(with = "ecad_model::objects::item_order::as_list")] &'a ecad_model::objects::item_order::BomPlaces);

/// The ignored findings, as the project's settings show them.
#[derive(serde::Serialize)]
struct IgnoredView<'a>(#[serde(with = "ecad_model::objects::checks::as_list")] &'a ecad_model::objects::checks::Ignored);

/// The object a cable member stands on: its wire, or its loose line while it has no wire.
fn member_object(m: &ecad_model::Core) -> Option<ObjectId> {
    m.wire().map(ObjectId::Wire).or_else(|| m.route().map(ObjectId::Route))
}

/// Whether `tx` names any of `ids`.
pub fn touches(tx: &Transaction, ids: &BTreeSet<ObjectId>) -> bool {
    tx.ops.iter().any(|op| op_targets(op).iter().any(|i| ids.contains(i)))
}

/// What a selected object stands for in the model, and the IDs the trail follows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolved {
    pub item: Option<ItemId>,
    pub representation: Option<RepresentationId>,
    pub subject: Option<Subject>,
    /// A terminal marker's terminal.
    pub connection_point: Option<ConnectionPointId>,
    /// The subject's terminals (a component) or attached terminals (a conductor).
    pub connection_points: Vec<ConnectionPointId>,
    /// The objects whose history the trail follows: item, representation, subject, terminals.
    pub ids: Vec<ObjectId>,
}

/// Follow a mapped handle into the model.
pub fn resolve(doc: &Document, mapped: Mapped) -> Resolved {
    let mut r = Resolved::default();
    match mapped {
        Mapped::Item(i) => {
            r.item = Some(i);
            r.representation = doc.representations().iter().find(|(_, rep)| rep.items.contains(&i)).map(|(id, _)| *id);
        }
        Mapped::Marker(rep, t) => {
            r.representation = Some(rep);
            r.connection_point = Some(t);
        }
        // A fan view line stands for its cable; it is no item.
        Mapped::Fan(_) => {}
        // A reference's derived text stands for its reference representation.
        Mapped::RefText(rep) => r.representation = Some(rep),
        // A device's tag text or terminal label stands for its symbol representation.
        Mapped::Tag(rep) => r.representation = Some(rep),
        // A conductor label stands for its conductor.
        Mapped::Label(_) => {}
        // A line or text of the sheet frame stands for nothing stored.
        Mapped::Frame(_) => {}
        // A device cross-reference stands for its contact or head representation.
        Mapped::DeviceReference(rep) => r.representation = Some(rep),
        // A jumper bar's line stands for its strip.
        Mapped::JumperBar(..) => {}
        // A symbol link's dash stands for its device.
        Mapped::SymbolLink(..) => {}
        // A T's dot, and the name at an open end, stand for the route that ends there.
        Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_) => {}
        // A footprint's outline or label stands for its footprint; a face or panel item for nothing with items.
        Mapped::Panel(of) => r.representation = of.footprint(),
        // An image stands for its place on the page.
        Mapped::Image(i) => r.ids.push(ObjectId::PlacedImage(i)),
    }
    r.subject = match mapped {
        Mapped::Fan(k) => Some(Subject::Cable(k)),
        Mapped::Label(c) => Some(Subject::Wire(c)),
        Mapped::JumperBar(c, _) => Some(Subject::Device(c)),
        Mapped::SymbolLink(c, _) => Some(Subject::Device(c)),
        Mapped::Tee(r) | Mapped::EndName(r) | Mapped::WireOrder(r) => Some(Subject::Route(r)),
        _ => r.representation.and_then(|id| doc.representations().get(&id)).map(|rep| rep.subject),
    };
    r.connection_points = match r.subject {
        Some(Subject::Device(c)) => doc.connection_points().iter().filter(|(_, t)| t.device() == Some(c)).map(|(id, _)| *id).collect(),
        Some(Subject::Wire(c)) => doc.wires().get(&c).map(|x| x.ends.to_vec()).unwrap_or_default(),
        Some(Subject::Route(x)) => doc.routes().get(&x).map(|r| r.points_landed().collect()).unwrap_or_default(),
        _ => Vec::new(),
    };
    r.ids.extend(r.item.map(ObjectId::Item));
    r.ids.extend(r.representation.map(ObjectId::Representation));
    r.ids.extend(r.subject.map(ObjectId::from));
    // A route's line: the wire it carries follows it (routes draw, wires connect).
    if let Some(Subject::Route(x)) = r.subject {
        r.ids.extend(ecad_electrical::wires::routes::wire_of_route(doc, x).map(ObjectId::Wire));
    }
    r.ids.extend(r.connection_point.map(ObjectId::ConnectionPoint));
    for t in &r.connection_points {
        if r.connection_point != Some(*t) {
            r.ids.push(ObjectId::ConnectionPoint(*t));
        }
    }
    r
}

/// An object as the model holds it (`None` when it does not exist in `doc`).
pub fn object_json(doc: &Document, id: ObjectId) -> Option<Value> {
    match id {
        ObjectId::Page(i) => doc.pages().get(&i).and_then(val),
        ObjectId::Layer(i) => doc.layers().get(&i).and_then(val),
        ObjectId::Item(i) => doc.items().get(&i).and_then(val),
        ObjectId::Device(i) => doc.devices().get(&i).and_then(val),
        ObjectId::ConnectionPoint(i) => doc.connection_points().get(&i).and_then(val),
        ObjectId::Representation(i) => doc.representations().get(&i).and_then(val),
        ObjectId::Wire(i) => doc.wires().get(&i).and_then(val),
        ObjectId::Cable(i) => doc.cables().get(&i).and_then(val),
        ObjectId::Route(i) => doc.routes().get(&i).and_then(val),
        ObjectId::Aid(i) => doc.aids().get(&i).and_then(val),
        ObjectId::LoosePart(i) => doc.loose_parts().get(&i).and_then(val),
        ObjectId::Enclosure(i) => doc.enclosures().get(&i).and_then(val),
        ObjectId::PanelItem(i) => doc.panel_items().get(&i).and_then(val),
        ObjectId::Underlay(i) => doc.underlays().get(&i).and_then(val),
        ObjectId::Image(i) => doc.images().get(&i).and_then(val),
        ObjectId::Attachment(i) => doc.attachments().get(&i).and_then(val),
        ObjectId::PlacedImage(i) => doc.placed_images().get(&i).and_then(val),
        ObjectId::Definition(i) => doc.definitions().get(&i).and_then(val),
        // The project's settings, its standard's field rules and check switches (the company's) when it has a standard,
        // the ignored findings, the typed BOM orders and the output sets when there are any.
        ObjectId::Settings => {
            let mut v = val(&doc.settings())?;
            if let (Some(s), Some(o)) = (doc.company(), v.as_object_mut()) {
                o.insert("standard_fields".into(), val(&s.fields)?);
                if !s.checks.is_empty() {
                    o.insert("standard_checks".into(), val(&s.checks)?);
                }
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.bom_orders().is_empty()) {
                o.insert("bom_orders".into(), val(&OrdersView(doc.bom_orders()))?);
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.bom_groups().is_empty()) {
                o.insert("bom_groups".into(), val(doc.bom_groups())?);
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.bom_places().is_empty()) {
                o.insert("bom_places".into(), val(&PlacesView(doc.bom_places()))?);
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.output_sets().is_empty()) {
                o.insert("output_sets".into(), val(doc.output_sets())?);
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.reports().is_empty()) {
                o.insert("reports".into(), val(doc.reports())?);
            }
            if let Some(o) = v.as_object_mut().filter(|_| !doc.ignored().is_empty()) {
                o.insert("ignored_checks".into(), val(&IgnoredView(doc.ignored()))?);
            }
            Some(v)
        }
    }
}

/// The objects that refer to `id`: a definition's components and symbol instances, a component's
/// terminals and representations, a terminal's attached conductors, a conductor's cables and
/// representations, a cable's members (in member order) and then its representations
/// (slash → cable → conductors). Representations of a conductor or a cable are listed by page,
/// in page order (a cable drawn on several pages, a conductor's route on each), and
/// a cable reference's are its cable and its partner reference.
pub fn used_by(doc: &Document, id: ObjectId) -> Vec<ObjectId> {
    let page_index: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let reps_of = |s: Subject| {
        let mut v: Vec<(usize, RepresentationId)> = doc
            .representations()
            .iter()
            .filter(|(_, r)| r.subject == s)
            .map(|(i, r)| (page_index.get(&r.page).copied().unwrap_or(usize::MAX), *i))
            .collect();
        v.sort();
        v.into_iter().map(|(_, i)| ObjectId::Representation(i))
    };
    match id {
        ObjectId::Definition(d) => doc
            .devices()
            .iter()
            .filter(|(_, c)| c.definition == Some(d))
            .map(|(i, _)| ObjectId::Device(*i))
            .chain(doc.items().iter().filter(|(_, it)| matches!(&it.kind, ItemKind::Symbol(s) if s.definition == d)).map(|(i, _)| ObjectId::Item(*i)))
            .collect(),
        ObjectId::Device(c) => doc
            .connection_points()
            .iter()
            .filter(|(_, t)| t.device() == Some(c))
            .map(|(i, _)| ObjectId::ConnectionPoint(*i))
            .chain(reps_of(Subject::Device(c)))
            .collect(),
        ObjectId::ConnectionPoint(t) => doc
            .wires()
            .iter()
            .filter(|(_, c)| c.ends.contains(&t))
            .map(|(i, _)| ObjectId::Wire(*i))
            .chain(doc.routes().iter().filter(|(_, r)| r.points_landed().any(|p| p == t)).map(|(i, _)| ObjectId::Route(*i)))
            .collect(),
        ObjectId::Wire(c) => doc
            .cables()
            .iter()
            .filter(|(_, k)| k.cores.iter().any(|m| m.wire() == Some(c)))
            .map(|(i, _)| ObjectId::Cable(*i))
            .chain(reps_of(Subject::Wire(c)))
            .chain(ecad_electrical::wires::routes::routes_of_wire(doc, c).into_iter().map(ObjectId::Route))
            .collect(),
        ObjectId::Cable(c) => {
            doc.cables().get(&c).into_iter().flat_map(|k| k.cores.iter().filter_map(member_object)).chain(reps_of(Subject::Cable(c))).collect()
        }
        ObjectId::Aid(a) => reps_of(Subject::Aid(a)).collect(),
        ObjectId::Route(r) => doc
            .routes()
            .iter()
            .filter(|(_, x)| x.ends.iter().any(|e| e.route() == Some(r)))
            .map(|(i, _)| ObjectId::Route(*i))
            .chain(reps_of(Subject::Route(r)))
            .chain(ecad_electrical::wires::routes::wire_of_route(doc, r).map(ObjectId::Wire))
            .collect(),
        ObjectId::Page(p) => doc
            .representations()
            .iter()
            .filter(|(_, r)| r.page == p)
            .map(|(i, _)| ObjectId::Representation(*i))
            .chain(doc.routes().iter().filter(|(_, r)| r.page == p).map(|(i, _)| ObjectId::Route(*i)))
            .collect(),
        ObjectId::Representation(r) => match doc.representations().get(&r) {
            Some(rep) if ecad_electrical::references::cables::is_reference(rep) => {
                let mut out: Vec<ObjectId> = vec![ObjectId::from(rep.subject)];
                if let Some(x) = ecad_electrical::references::cables::all(doc).into_iter().find(|x| x.reference == r) {
                    out.extend(x.partners.into_iter().map(ObjectId::Representation));
                }
                out
            }
            _ => Vec::new(),
        },
        ObjectId::Enclosure(e) => doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).map(|(k, _)| ObjectId::PanelItem(*k)).collect(),
        ObjectId::PanelItem(i) => doc.panel_items().get(&i).map(|it| vec![ObjectId::Enclosure(it.enclosure)]).unwrap_or_default(),
        ObjectId::Underlay(i) => doc.underlays().get(&i).map(|u| vec![ObjectId::Page(u.page)]).unwrap_or_default(),
        ObjectId::Image(i) => doc
            .placed_images()
            .iter()
            .filter(|(_, x)| x.image == i)
            .map(|(k, _)| ObjectId::PlacedImage(*k))
            .chain(doc.devices().iter().filter(|(_, d)| d.images.contains(&i)).map(|(k, _)| ObjectId::Device(*k)))
            .collect(),
        ObjectId::PlacedImage(i) => doc.placed_images().get(&i).map(|x| vec![ObjectId::Image(x.image), ObjectId::Page(x.page)]).unwrap_or_default(),
        ObjectId::Layer(_) | ObjectId::Item(_) | ObjectId::Attachment(_) | ObjectId::LoosePart(_) | ObjectId::Settings => Vec::new(),
    }
}

/// An enclosure as the debugger lists it: `enclosure +CP1 600 × 800 × 250`, then what 3D last said of it.
pub(crate) fn enclosure_label(doc: &Document, e: &ecad_model::Enclosure) -> String {
    let at = doc.project().location_designation(e.location).unwrap_or_else(|| e.location.short());
    let own = format!("enclosure {at} {} × {} × {}", e.size.width.0, e.size.height.0, e.size.depth.0);
    match &e.in_3d {
        Some(d) => format!("{own} · {}", d.words()),
        None => own,
    }
}

/// An image as the debugger lists it: `image Logo · 800 × 300 pixels · image/png · 21540 bytes · 9f2c11d0…`.
pub(crate) fn image_label(i: &ecad_model::Image) -> String {
    let hash = i.hash.hex();
    format!(
        "image {} · {} × {} pixels · {} · {} bytes · {}…",
        i.name,
        i.px[0],
        i.px[1],
        ecad_model::Word::word(i.media),
        i.bytes,
        hash.get(..8).unwrap_or_default()
    )
}

/// An attachment as the debugger lists it: `test Pump starts · 410 bytes · 9f2c11d0…`.
pub(crate) fn attachment_label(x: &ecad_model::Attachment) -> String {
    format!("{} {} · {} bytes · {}…", x.kind.name().to_lowercase(), x.name, x.bytes, x.hash.hex().get(..8).unwrap_or_default())
}

/// An image on a page as the debugger lists it: `Logo on page 101 · 40 × 15 mm`.
pub(crate) fn placed_image_label(doc: &Document, x: &ecad_model::PlacedImage) -> String {
    let name = doc.images().get(&x.image).map_or_else(|| x.image.short(), |i| i.name.to_string());
    format!("{name} on page {} · {} × {} mm", ecad_model::document::book::page_number(doc, x.page), x.size[0], x.size[1])
}

/// An underlay as the debugger lists it: `underlay on page 302 · C:/Drawings/plan.dxf · 1:1.41 · DXF 9f2c11d0…`.
pub(crate) fn underlay_label(doc: &Document, u: &ecad_model::Underlay) -> String {
    let page = ecad_model::document::book::page_number(doc, u.page);
    let from = u.source.as_ref().map_or_else(|| "placed from data".to_string(), ToString::to_string);
    let scale = ecad_electrical::panel::underlay::scale_words(u.scale);
    format!("underlay on page {page} · {from} · {scale} · DXF {}…", u.dxf.hex().get(..8).unwrap_or_default())
}

/// A panel item as the debugger lists it: `rail ts35x7.5 500 mm on the plate`, then what 3D last said of it.
pub(crate) fn panel_item_label(it: &ecad_model::PanelItem) -> String {
    use ecad_model::Word;
    use ecad_model::objects::panel::PanelItemKind as K;
    let what = match &it.kind {
        K::Rail { length, profile, .. } => format!("rail {} {} mm", profile.word(), length.0),
        K::Trunking { length, width, depth, .. } => format!("trunking {}x{} {} mm", width.0, depth.0, length.0),
        K::CutOut { .. } => "cut-out".to_string(),
        K::Dimension { axis, .. } => format!("dimension {}", axis.word()),
        K::FittedPlate { usage, size, .. } => format!("{} {}x{}", usage.name(), size.width.0, size.height.0),
        K::Busbar { device, ends, edge, .. } => {
            let across = match ends {
                ecad_model::objects::panel::BusbarEnds::Auto => "auto".to_string(),
                ecad_model::objects::panel::BusbarEnds::Between { from, to } => format!("{} to {}", from.short(), to.short()),
            };
            format!("busbar {} {across}, {}", device.short(), edge.word())
        }
    };
    let own = format!("{what} on the {}", it.face.word());
    match &it.in_3d {
        Some(d) => format!("{own} · in 3D {}", d.words()),
        None => own,
    }
}

fn subject_label(doc: &Document, s: Subject) -> String {
    let t = match s {
        Subject::Device(c) => ecad_electrical::devices::tags::tag_shown_of(doc, c),
        Subject::Wire(c) => doc.wires().get(&c).and_then(|x| x.number_text()).map(str::to_string),
        Subject::Cable(c) => doc.cables().get(&c).and_then(|x| x.tag_shown()),
        Subject::Route(r) => doc.routes().get(&r).map(|x| format!("line on {}", x.page.short())),
        Subject::Aid(a) => doc.aids().get(&a).map(|x| match x {
            ecad_model::Aid::Continuation { name: Some(n), .. } => format!("continuation {n}"),
            ecad_model::Aid::Continuation { name: None, .. } => "unnamed continuation".into(),
            ecad_model::Aid::Box(_) => "location box".into(),
            ecad_model::Aid::Outline(_) => "device outline".into(),
            ecad_model::Aid::Cloud(_) => "revision cloud".into(),
            ecad_model::Aid::Overview(_) => "node overview".into(),
            ecad_model::Aid::SingleLine(_) => "single-line drawing".into(),
        }),
    };
    t.unwrap_or_else(|| format!("untagged {}", ObjectId::from(s).kind()))
}

/// A representation as the debugger lists it: `symbol of -K01`; a footprint with where it stands, here and in 3D.
pub(crate) fn representation_label(doc: &Document, r: &ecad_model::Representation) -> String {
    let own = format!("{} of {}", r.role, subject_label(doc, r.subject));
    r.form.footprint().map_or(own.clone(), |p| format!("{own} {}", p.words()))
}

/// A readable label for an object.
pub fn object_label(doc: &Document, id: ObjectId) -> String {
    match id {
        ObjectId::Page(i) => doc.pages().get(&i).map_or_else(String::new, |p| format!("page {}", p.title)),
        ObjectId::Layer(i) => doc.layers().get(&i).map_or_else(String::new, |l| format!("layer {}", l.name)),
        ObjectId::Item(i) => doc.items().get(&i).map_or_else(String::new, |it| match &it.kind {
            ItemKind::Primitive(p) => format!("{p:?}").split([' ', '{', '(']).next().unwrap_or("item").to_lowercase(),
            ItemKind::Symbol(_) => "symbol".into(),
        }),
        ObjectId::Device(c) => subject_label(doc, Subject::Device(c)),
        // A member of a cable shows its core: `W3 · core 1`.
        ObjectId::Wire(c) => {
            let core = doc.cables_of(c).first().and_then(|k| doc.cables().get(k)).and_then(|k| {
                k.cores.iter().find(|m| m.wire() == Some(c)).and_then(|m| {
                    m.label_str()
                        .filter(|x| !x.trim().is_empty())
                        .map(|x| ecad_electrical::cables::words::shorten(x, ecad_electrical::cables::words::MAX_CORE_CHARS))
                })
            });
            match core {
                Some(core) => format!("{} · core {core}", subject_label(doc, Subject::Wire(c))),
                None => subject_label(doc, Subject::Wire(c)),
            }
        }
        ObjectId::Cable(c) => subject_label(doc, Subject::Cable(c)),
        ObjectId::Route(r) => subject_label(doc, Subject::Route(r)),
        ObjectId::Aid(a) => subject_label(doc, Subject::Aid(a)),
        ObjectId::LoosePart(i) => doc
            .loose_parts()
            .get(&i)
            .map_or_else(String::new, |p| format!("loose part {}", p.description().unwrap_or_default()).trim_end().to_string()),
        ObjectId::Enclosure(i) => doc.enclosures().get(&i).map_or_else(String::new, |e| enclosure_label(doc, e)),
        ObjectId::PanelItem(i) => doc.panel_items().get(&i).map_or_else(String::new, panel_item_label),
        ObjectId::Underlay(i) => doc.underlays().get(&i).map_or_else(String::new, |u| underlay_label(doc, u)),
        ObjectId::Image(i) => doc.images().get(&i).map_or_else(String::new, image_label),
        ObjectId::Attachment(i) => doc.attachments().get(&i).map_or_else(String::new, attachment_label),
        ObjectId::PlacedImage(i) => doc.placed_images().get(&i).map_or_else(String::new, |x| placed_image_label(doc, x)),
        ObjectId::ConnectionPoint(i) => doc.connection_points().get(&i).map_or_else(String::new, |t| {
            let name = t.label.as_ref().map(ToString::to_string).or_else(|| t.key.as_ref().map(ToString::to_string)).unwrap_or_else(|| i.short());
            format!("{}:{name}", subject_label(doc, t.owner.subject()))
        }),
        ObjectId::Representation(i) => doc.representations().get(&i).map_or_else(String::new, |r| {
            // A cable's reference end shows the text it draws.
            if r.role == ecad_model::Role::Reference && matches!(r.subject, Subject::Cable(_)) {
                format!("{} of {} \"{}\"", r.role, subject_label(doc, r.subject), ecad_electrical::cables::layout::reference_text(doc, i))
            } else {
                representation_label(doc, r)
            }
        }),
        ObjectId::Definition(i) => doc.definitions().get(&i).map_or_else(String::new, |d| d.name.to_string()),
        ObjectId::Settings => format!("length unit {:?}", doc.settings().length_unit),
    }
}

/// Every object of `doc`, in kind order.
pub fn objects(doc: &Document) -> Vec<ObjectId> {
    let mut out: Vec<ObjectId> = Vec::new();
    out.extend(doc.page_order().iter().map(|i| ObjectId::Page(*i)));
    out.extend(doc.layers().keys().map(|i| ObjectId::Layer(*i)));
    out.extend(doc.devices().keys().map(|i| ObjectId::Device(*i)));
    out.extend(doc.connection_points().keys().map(|i| ObjectId::ConnectionPoint(*i)));
    out.extend(doc.wires().keys().map(|i| ObjectId::Wire(*i)));
    out.extend(doc.cables().keys().map(|i| ObjectId::Cable(*i)));
    out.extend(doc.routes().keys().map(|i| ObjectId::Route(*i)));
    out.extend(doc.aids().keys().map(|i| ObjectId::Aid(*i)));
    out.extend(doc.loose_parts().keys().map(|i| ObjectId::LoosePart(*i)));
    out.extend(doc.enclosures().keys().map(|i| ObjectId::Enclosure(*i)));
    out.extend(doc.panel_items().keys().map(|i| ObjectId::PanelItem(*i)));
    out.extend(doc.underlays().keys().map(|i| ObjectId::Underlay(*i)));
    out.extend(doc.images().keys().map(|i| ObjectId::Image(*i)));
    out.extend(doc.attachments().keys().map(|i| ObjectId::Attachment(*i)));
    out.extend(doc.placed_images().keys().map(|i| ObjectId::PlacedImage(*i)));
    out.extend(doc.representations().keys().map(|i| ObjectId::Representation(*i)));
    out.extend(doc.items().keys().map(|i| ObjectId::Item(*i)));
    out.extend(doc.definitions().keys().map(|i| ObjectId::Definition(*i)));
    out.push(ObjectId::Settings);
    out
}

/// Objects of `doc` per kind, for a summary line.
pub fn counts(doc: &Document) -> BTreeMap<&'static str, usize> {
    let mut m = BTreeMap::new();
    for id in objects(doc) {
        *m.entry(id.kind()).or_insert(0) += 1;
    }
    m
}

/// Bytes for display: text as it is (records are UTF-8 JSON), with control characters
/// (the line break included) and invalid UTF-8 escaped.
pub fn printable(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            if c.is_control() {
                out.extend(c.escape_default());
            } else {
                out.push(c);
            }
        }
        out.extend(chunk.invalid().iter().map(|b| format!("\\x{b:02x}")));
    }
    out
}
