//! **Custom** by hand on the demo's -W01 (docs/user/cables.md): picked on the cable's type and on a gland, the values
//! typed under the list, and **Save as type**; and the same on a wire in the Draw inspector.

use ecad_app::shell::ListsView;
use ecad_app::shell::cards::Card;
use ecad_electrical::cables::Side;
use ecad_electrical::checks::Object;
use ecad_electrical::styles::custom::On;
use ecad_model::CableId;
use egui::Key;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::inspector::tabs::only;
use crate::pages::project_panel::{doc, open_right, take};
use crate::shell::on_the_demo::H;

const TYPE: &str = "ecad.project.detail.cable.cable_type";
const TO: &str = "ecad.project.detail.cable.gland.to";

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(6);
}

fn pick(h: &mut H, id: &str, item: &str) {
    click(h, id);
    // A long list scrolls: what is under its lower edge is brought into sight first, as a person does with the wheel.
    h.get_all_by_label(item).last().unwrap().scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label(item).last().unwrap().click();
    h.run_steps(6);
}

pub(super) fn type_in(h: &mut H, id: &str, text: &str) {
    click(h, id);
    h.get_by_id(id).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
}

/// The demo at Project ▸ Cables with -W01's details open.
pub(crate) fn at_w01(h: &mut H) -> CableId {
    let k = doc(h).cables_tagged("-W01")[0];
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let i = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([i]);
    r.cables.details = true;
    h.run_steps(8);
    k
}

#[test]
fn custom_is_picked_typed_and_saved_as_a_type_in_a_cables_properties() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let k = at_w01(&mut h);
    let on = On::Cable(k);
    pick(&mut h, TYPE, "Custom");
    assert!(on.values(&doc(&mut h)).is_some());
    type_in(&mut h, &format!("{TYPE}.size"), "1.5");
    type_in(&mut h, &format!("{TYPE}.outer_diameter"), "9.5");
    // A value that does not read is refused under the boxes, and nothing is written.
    let before = doc(&mut h);
    type_in(&mut h, &format!("{TYPE}.rated_current"), "lots");
    assert_eq!(doc(&mut h), before);
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.edit.custom[0].error.is_some());
    type_in(&mut h, &format!("{TYPE}.rated_current"), "18");
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.edit.custom[0].error.is_none());
    h.get_by_id(TYPE).scroll_to_me();
    h.run_steps(4);
    take(&h, &deltas, "custom-cable.png");
    click(&mut h, TYPE);
    h.run_steps(20);
    take(&h, &deltas, "custom-cable-open.png");
    h.key_press(Key::Escape);
    h.run_steps(4);

    click(&mut h, &format!("{TYPE}.save_as_type"));
    h.get_by_id(&format!("{TYPE}.name")).type_text("Site 4G1.5");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    let d = doc(&mut h);
    let id = on.type_of(&d).unwrap();
    assert_eq!(ecad_model::registry::styles::name(&d, on.catalogue(), &id), "Site 4G1.5");
    assert!(on.values(&d).is_none() && h.query_by_id(&format!("{TYPE}.size")).is_none(), "a type from the list has no boxes here");

    let gland = On::Gland(k, Side::To);
    pick(&mut h, TO, "Custom");
    type_in(&mut h, &format!("{TO}.size"), "M20");
    type_in(&mut h, &format!("{TO}.diameter_to"), "13");
    click(&mut h, &format!("{TO}.for_shielded"));
    assert!(gland.values(&doc(&mut h)).is_some());
    h.get_by_id(&format!("{TO}.save_as_type")).scroll_to_me();
    h.run_steps(4);
    take(&h, &deltas, "custom-gland.png");
    click(&mut h, TO);
    h.run_steps(20);
    take(&h, &deltas, "custom-gland-open.png");
}

#[test]
fn a_wire_is_given_values_of_its_own_in_the_draw_inspector() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let w = crate::wires::volt_drop::wire(&mut h, "Q03:2", "S01:11");
    // The first page it is drawn on: a page has its drawing once it is shown.
    let handles = doc(&mut h).page_order().to_vec().into_iter().find_map(|page| {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(4);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let on = p.read(&mut t.cad.session, |p, _| ecad_engine::checks::handles_of(p, page, Object::Wire(w))).unwrap();
        (!on.is_empty()).then_some(on)
    });
    h.state_mut().cad.session.set_selection(handles.unwrap());
    open_right(h.state_mut());
    h.run_steps(4);
    only(&mut h, Card::Device);
    let id = format!("ecad.inspector.style.{}", ecad_model::connectivity::wiring::WIRE_TYPE);
    pick(&mut h, &id, "Custom");
    type_in(&mut h, &format!("{id}.size"), "2.5");
    let d = doc(&mut h);
    let own = On::Wire(w).values(&d).unwrap();
    let size = ecad_model::registry::styles::field_of(&d, On::Wire(w).catalogue(), &own, "size", None).unwrap();
    assert_eq!(size.text(), "2.5");
    take(&h, &deltas, "custom-wire.png");
}
