//! The objects on pages: devices, PLC, wires, routes, aids, panel layout, power values, underlays, images,
//! title blocks, styles.

pub mod aid;
pub mod attachment;
pub mod behaviour;
pub mod bom;
pub mod checks;
pub mod device_front;
pub mod devices;
pub mod fields;
pub mod image;
pub mod item_order;
pub mod loose_part;
pub mod network;
pub mod output_set;
pub mod panel;
pub mod panel_labels;
pub mod panel_looks;
pub mod parts;
pub mod plc;
pub mod power;
pub mod report;
pub(crate) mod role;
pub mod route;
pub mod shipped_reports;
pub mod signal_range;
pub mod slot_terminals;
pub mod styles;
pub mod sub_part;
pub mod symbol_link;
pub mod test_pulse;
pub mod title_block;
pub mod underlay;
pub mod user;
pub mod user_table;
pub mod wire;
pub mod wire_range;
