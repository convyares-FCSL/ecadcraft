//! Where a wire's type, colour and size come from, in words, and what gives one back: `BU (by hand)`, `BU (from 24V)`,
//! `BU (from L1, which feeds it)`. Used by the wire's Properties and by Wiring, Wires.

use ecad_electrical::styles::wire::WireFrom;
use ecad_electrical::wires::commands::nets::{Wiretype, WiretypeParams};
use ecad_model::{PotentialId, WireId};
use ecad_text_macros::tr;

use crate::error::AppError;

/// `value` with where it comes from, a potential named by `name`; the value alone when it is not said (a cable's core).
pub(crate) fn said(value: &str, from: Option<WireFrom>, name: impl Fn(PotentialId) -> String) -> String {
    let n = value.to_string();
    match from {
        Some(WireFrom::Hand) => tr!("wires.taken.value_by_hand", n = n),
        Some(WireFrom::Potential(p)) => tr!("inspector.n_from_potential_p", n = n, p = name(p)),
        Some(WireFrom::FedBy(p)) => tr!("inspector.n_from_p_which_feeds_it", n = n, p = name(p)),
        None => n,
    }
}

/// The `wiretype` line that gives wire `w` a type of its own, or with none its potential's again.
pub(crate) fn type_line(w: WireId, to: Option<String>) -> Result<String, AppError> {
    let p = WiretypeParams { wire: Some(w), value: Some(to), ..WiretypeParams::default() };
    ecad_engine::commands::line::<Wiretype>(&p).map_err(AppError::from)
}
