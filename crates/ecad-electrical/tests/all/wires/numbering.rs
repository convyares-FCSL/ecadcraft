//! The wire numbering settings as the Settings screen shows them and as the numbering pass reads them.

use ecad_electrical::defaults::wires::{WIRING_NUMBER_AUTO, WIRING_NUMBER_CORES, WIRING_NUMBER_ORDER};
use ecad_model::Document;
use ecad_model::connectivity::wiring::{NumberOrder, Numbering};
use ecad_model::registry::{Scope, resolve};

/// A project that never set them reads the same three values both ways: the registry's built-ins (what Settings
/// shows) and the pass's own reading of the project.
#[test]
fn a_new_projects_numbering_settings_read_the_same_in_settings_and_in_the_pass() {
    let doc = Document::default();
    let pass = Numbering::of(&doc);
    assert_eq!(resolve(&doc, &WIRING_NUMBER_AUTO, Scope::project()).flag(), pass.auto);
    assert_eq!(resolve(&doc, &WIRING_NUMBER_CORES, Scope::project()).flag(), pass.cores);
    let order = resolve(&doc, &WIRING_NUMBER_ORDER, Scope::project()).choice::<NumberOrder>();
    assert_eq!(order, Some(pass.order));
}
