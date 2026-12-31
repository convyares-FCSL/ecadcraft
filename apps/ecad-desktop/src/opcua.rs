//! The way to the OPC UA server of a PLC, where the program was built with its feature `opcua`.
//!
//! # Semantics
//! - **[`way`] is the one place that says whether it is built in.** The app is handed the way or none, and all that it shows goes by that. A program without
//!   the feature has nothing of OPC UA in it.
//! - ECADCraft's own certificate and its key, and the servers that a person trusts, are kept in a folder of this person on this computer
//!   ([`keep::Folder`]), outside every project. They do not follow the person to another computer.
//! - A password is kept nowhere.

use std::sync::Arc;

use ecad_app::plc_link::way::OpcUaWay;

#[cfg(feature = "opcua")]
pub mod keep;

/// The way to OPC UA servers. `None`: this program was built without it.
#[cfg(not(feature = "opcua"))]
pub fn way() -> Option<Arc<dyn OpcUaWay>> {
    None
}

/// The way to OPC UA servers.
#[cfg(feature = "opcua")]
pub fn way() -> Option<Arc<dyn OpcUaWay>> {
    Some(Arc::new(keep::Way::in_folder(keep::Folder::of_person(|name| std::env::var_os(name)))))
}
