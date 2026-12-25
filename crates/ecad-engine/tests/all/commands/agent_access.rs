//! `agentaccess` called as a type: the params built as a struct, the reply read as its type, a bad port refused.

use ecad_electrical::commands::input::Said;
use ecad_engine::agent::access::{Agentaccess, AgentaccessParams, Mode};
use ecad_engine::commands::call;

use crate::common::H;

/// Reading answers with the preference; setting answers with the preference asked for; a port below 1024 is refused.
#[test]
fn agentaccess_answers_as_its_type() {
    let mut h = H::new(7);
    let read = call::<Agentaccess>(&mut h.s, AgentaccessParams::default()).unwrap();
    assert!(!read.listening && !read.this_run, "{read:?}");
    assert_eq!(read.status, "Off", "no window has reported a status");

    let asked = call::<Agentaccess>(&mut h.s, AgentaccessParams { mode: Some(Said(Mode::Read)), port: Some(50000) }).unwrap();
    assert_eq!((asked.mode, asked.port), (Said(Mode::Read), 50000), "{asked:?}");

    let refused = call::<Agentaccess>(&mut h.s, AgentaccessParams { mode: None, port: Some(80) }).unwrap_err();
    assert!(refused.to_string().contains("1024"), "{refused}");
}
