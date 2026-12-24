//! The engine half of [`ecad_model::objects::title_block`]: a block turned into frame parts ([`layout`]) and DXF
//! import ([`dxf`], `ecad_canvas::io::read_dxf`).

pub mod commands;
pub mod dxf;
pub mod layout;
