//! Project ▸ Power: Current (each source nested under the source that feeds it, with what it gives
//! and what its loads draw) and Heat (each enclosure's heat loss against its capacity, and the
//! devices that make it). The rows are the `power` and `heat` commands' rows, worked out from the
//! project's kept load tree.

pub mod detail;
pub(crate) mod heat_form;
pub mod list;
