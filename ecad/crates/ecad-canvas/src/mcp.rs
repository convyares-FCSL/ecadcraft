//! CADCraft's agent server, and the token a window's control channel asks for.
//!
//! Excluded: ECAD's own agent tools and write gate (`ecad_engine::agent`).

pub use cadcraft_mcp::{Backend, Headless, Remote, Server};

/// The token of a running window's control channel.
pub mod control_token {
    pub use cadcraft_mcp::control_token::{read, revoke};
}
