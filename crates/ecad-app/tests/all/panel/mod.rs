//! The panel layout page in the app: reaching it from a project with no locations, its tool strip set, the wheels
//! of a footprint and a panel item, and the
//! Devices panel groups of what is still to place, the right panel's sections, a background drawing, the 3D link and the Layout
//! card on Panels ▸ 3D, and a placed footprint clicked, selected and moved on the demo project.

mod background;
mod clear_texts_on_the_demo;
mod delete_enclosure;
mod device_fronts;
mod devices;
mod drag_by_hand;
mod fills_on_the_demo;
mod first_location;
mod footprint_select;
mod from_3d;
pub(crate) mod items_on_the_demo;
mod labels_on_the_demo;
mod link_card;
mod manage_on_the_demo;
mod move_by_hand;
mod no_part_numbers_on_the_demo;
mod notes_beside_items_on_the_demo;
mod overview;
mod rail_pairs_on_the_demo;
pub(crate) mod right_panel;
mod scale_fits;
mod sides;
mod strip;
mod three_d_layout_card;
mod views;

/// The demo's two rails: the upper one, with its breakers, and the one below it, with its PLC.
pub(crate) fn demo_rails(d: &ecad_model::Document) -> [ecad_model::PanelItemId; 2] {
    ["-X01", "-K11"].map(|tag| {
        let device = d.components_tagged(tag)[0];
        ecad_electrical::panel::footprint_of(d, device).and_then(|f| f.place.rail).unwrap_or_else(|| panic!("{tag} is on a rail"))
    })
}
