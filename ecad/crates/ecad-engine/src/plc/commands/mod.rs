//! The PLC commands that place drawing: `plcchannels` here, `plcpage` in
//! [`page`]. The other PLC commands are generic and declared in `ecad_electrical::plc::commands`.
//! The model they edit is [`crate::plc`].
//!
//! Each command is one definition ([`channels::Plcchannels`], [`page::Plcpage`]): the rules in
//! [`ecad_electrical::plc::commands`] decide, and the command commits the ops and answers with its reply.

pub mod channels;
pub mod page;

use cadcraft_engine::CommandSpec;

use crate::commands::input::{Typed, typed};

/// The PLC commands with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<channels::Plcchannels>(), Typed::of::<page::Plcpage>()];

/// The PLC commands that place drawing.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("plcchannels", "Place Channels", typed::<channels::Plcchannels>).noundo()]
}
