//! The User fields section of the workspace's right panel: the fields of the object picked that have a name, each typed, or
//! picked where its kind is a list. A value that does not fit its field's kind is kept, and what is wrong with it stands under it.
//!
//! What writes a value is [`FieldOn`]'s; which objects have the fields is [`ecad_electrical::user_fields`]'.

use ecad_electrical::user_fields as user;
use ecad_model::objects::fields::Object;
use ecad_model::{Document, UserFieldKind, UserValues};
use ecad_text_macros::tr;
use ecad_widgets::pick::{PickItem, PickList, Picked};
use eframe::egui;

use super::detail::{DETAIL_FIELD, Detail, FIELD_LINE, FieldOn, FieldStore, Out, PartsOwner, Section};
use crate::shell::app::App;

/// One user field of the object picked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UserRow {
    label: String,
    on: FieldOn,
    key: &'static str,
    value: String,
    /// What a field of the kind list offers; any other value can be typed here as well, though not in a table's cell.
    offers: Option<PickList>,
    /// What is wrong with the value.
    problem: Option<String>,
}

/// The choices of a field of `kind`, for its entry and for a table's cell; `None` where it is typed alone.
pub(crate) fn offers(kind: &UserFieldKind) -> Option<PickList> {
    let UserFieldKind::List(all) = kind else { return None };
    let one = |text: &str, value: &str| PickItem { text: text.into(), value: value.into(), ..PickItem::default() };
    let items = std::iter::once(one(tr!("cables.editor.none"), "")).chain(all.iter().map(|v| one(v.as_str(), v.as_str()))).collect();
    Some(PickList { items, find: tr!("settings.later.search").into(), ..PickList::default() })
}

/// The list of a table's cell whose value is typed, in a column where others pick theirs: the value alone, which is `now`.
pub(crate) fn typed(now: String) -> PickList {
    let find = tr!("settings.sheets.value").to_string();
    let own = Some(ecad_widgets::pick::Own { label: tr!("plc.offers.custom").into(), ask: find.clone() });
    let none = PickItem { text: tr!("cables.editor.none").into(), ..PickItem::default() };
    PickList { items: vec![none], own, find, typed: Some(now), ..PickList::default() }
}

/// The fields of `object` that have a name, with what `values` say in them.
fn rows(doc: &Document, object: Object, values: &UserValues, on: &FieldOn) -> Vec<UserRow> {
    let row = |(n, label): (ecad_model::UserFieldNo, String)| {
        let field = n.field(object)?;
        let value = user::text(values, n);
        let problem = user::problem(doc, field, &value).filter(|_| !value.is_empty()).map(|s| crate::text::said(&s));
        Some(UserRow { label, on: on.clone(), key: user::key(n), offers: offers(user::kind(doc, field)), value, problem })
    };
    user::named(doc, object).into_iter().filter_map(row).collect()
}

/// The user fields of what `on` writes.
fn of(doc: &Document, on: &FieldOn) -> Vec<UserRow> {
    let of = |object: Object, values: Option<&UserValues>| values.map(|v| rows(doc, object, v, on)).unwrap_or_default();
    match on {
        FieldOn::Device(c) => match doc.devices().get(c) {
            Some(d) => rows(doc, ecad_model::objects::user::object_of(&d.device_type), &d.user, on),
            None => Vec::new(),
        },
        FieldOn::Cable(c) => of(Object::Cable, doc.cables().get(c).map(|x| &x.user)),
        FieldOn::Item(i) => of(Object::Item, doc.loose_parts().get(i).map(|x| &x.user)),
        FieldOn::Wire(w) => of(Object::Wire, doc.wires().get(w).map(|x| &x.user)),
        FieldOn::Enclosure(e, _) => of(Object::PanelPart, doc.enclosures().get(e).map(|x| &x.user)),
        FieldOn::Description(ecad_electrical::locations::designations::Aspect::Location, id) => {
            of(Object::Designation, doc.project().location(ecad_model::LocationId(*id)).map(|x| &x.user))
        }
        FieldOn::Terminals { row, at, .. } => {
            let strip =
                doc.devices().get(&row.0).and_then(|d| if let ecad_model::DeviceType::TerminalStrip(s) = &d.device_type { Some(s) } else { None });
            // Of several terminals, a value they do not share is blank, as the rest of what they are is.
            let mut all = at.iter().filter_map(|a| strip?.block(a)).map(|b| &b.user);
            let Some(mut shared) = all.next().cloned() else { return Vec::new() };
            all.for_each(|other| shared.retain(|n, v| other.get(n) == Some(v)));
            rows(doc, Object::TerminalBlock, &shared, on)
        }
        // A function has none, and these are parts of what is shown.
        FieldOn::Description(..) | FieldOn::PanelPage(..) | FieldOn::Door(..) | FieldOn::LocationOf(..) | FieldOn::Potential { .. } => Vec::new(),
    }
}

/// `d` with its object's user fields that have a name, after what it says of itself; the object is the one its part list
/// or its own fields belong to, else `device`.
pub(crate) fn with(t: &mut App, mut d: Detail, on: Option<FieldOn>) -> Detail {
    let owner = d.sections.iter().find_map(|s| s.parts.as_ref()).map(|p| p.owner.clone());
    let typed = || d.sections.iter().flat_map(|s| s.first.iter().chain(&s.fields)).map(|f| &f.on);
    // Terminals and a location say what they are by the fields they have.
    let itself = typed().find(|on| matches!(on, FieldOn::Terminals { .. } | FieldOn::Description(..))).cloned();
    let on = itself.or(match owner {
        Some(PartsOwner::Device(c)) => Some(FieldOn::Device(c)),
        Some(PartsOwner::Cable(c)) => Some(FieldOn::Cable(c)),
        Some(PartsOwner::Enclosure(e, tag)) => Some(FieldOn::Enclosure(e, tag)),
        Some(PartsOwner::Item(i)) => Some(FieldOn::Item(i)),
        Some(PartsOwner::Terminal(..) | PartsOwner::Read) | None => on,
    });
    let (Some(on), Some(p)) = (on, t.project.clone()) else { return d };
    let user = p.read(&mut t.cad.session, |p, _| of(p.ledger.document(), &on)).unwrap_or_default();
    if !user.is_empty() {
        // A location ends with all it holds, which may be long: its fields stand above that.
        let above = usize::from(matches!(on, FieldOn::Description(..)));
        let at = d.sections.len().saturating_sub(above);
        d.sections.insert(at, Section { title: tr!("settings.user_fields.user_fields"), user, ..Section::default() });
    }
    d
}

/// One field; what it asks for goes to `out`. Whether it asked.
pub(crate) fn show(ui: &mut egui::Ui, f: &UserRow, writable: bool, store: &mut FieldStore, out: &mut Vec<Out>) -> bool {
    let id = format!("{DETAIL_FIELD}.{}", f.key);
    let (was, text) = store.text(f.on.owner(), FIELD_LINE, f.key, &f.value);
    let (r, picked) = crate::inspector::widgets::row(ui, &f.label, |ui| {
        ui.add_enabled_ui(writable, |ui| {
            let entry = ecad_widgets::control::TextEntry::new(text, &f.label).author_id(&id).invalid(f.problem.as_ref().map(|_| ""));
            match &f.offers {
                None => (entry.show(ui), None),
                Some(list) => {
                    let (r, chevron) = entry.show_choice(ui, tr!("inspector.fields.choose"));
                    let picked = ecad_widgets::pick::drop_under(ui, &chevron, list, &f.value, &id);
                    (r, picked)
                }
            }
        })
        .inner
    });
    if let Some(words) = &f.problem {
        crate::inspector::fields::under(ui, words);
    }
    let picked = picked.map(|p| match p {
        Picked::Item(v) | Picked::Own(v) => v,
    });
    let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    let typed = (done && text.trim() != was.trim()).then(|| text.clone());
    let Some(value) = picked.filter(|v| *v != f.value).or(typed) else { return false };
    out.push(f.on.write(f.key, &value));
    true
}
