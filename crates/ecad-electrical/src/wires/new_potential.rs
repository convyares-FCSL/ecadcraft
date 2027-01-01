//! The potential a name stands for: its row in the project's table, or the row a new name gets.

use ecad_model::connectivity::potential_names::PotentialRow;
use ecad_model::connectivity::wiring;
use ecad_model::{Document, Op, PotentialId};

use crate::error::CmdError;

/// The potential named `name` (case does not matter): its row's id, and when the table has no such row yet the op
/// adding one in the same transaction (its numbers prefixed `<name>-`, as a potential outside the table was numbered;
/// its kind and voltage as the name says them; its id made from the name, [`wiring::WiringSettings::new_potential_id`]).
///
/// # Errors
/// A name that does not read as a potential.
pub(crate) fn potential_ref(doc: &Document, name: &str) -> Result<(PotentialId, Option<Op>), CmdError> {
    let settings = doc.settings();
    if let Some(p) = settings.wiring.potential(name) {
        return Ok((p.id, None));
    }
    let mut after = settings.clone();
    let row = new_row(doc.known_potentials(), &after.wiring, name, None)?;
    let id = row.id;
    after.wiring.potentials.push(row);
    Ok((id, Some(Op::SetProjectSettings { before: settings.clone(), after })))
}

/// The row of a new potential named `name`: of `kind`, or of the one its name says by the potentials `known` where that is left out.
///
/// # Errors
/// A name that does not read as a potential.
pub(super) fn new_row(
    known: &[PotentialRow], table: &wiring::WiringSettings, name: &str, kind: Option<wiring::PotentialKind>,
) -> Result<wiring::PotentialDef, CmdError> {
    let pname = wiring::valid_value("potential", Some(name.trim()))
        .map_err(|e| CmdError::refused(e.to_string()))?
        .ok_or(CmdError::input("a potential needs a name"))?;
    let prefix = wiring::valid_value("prefix", Some(&format!("{pname}-"))).ok().flatten();
    let said = ecad_model::connectivity::potential_names::said_by(known, pname.as_str());
    let kind = kind.or(said.kind);
    Ok(wiring::PotentialDef {
        id: table.new_potential_id(pname.as_str()),
        name: pname,
        prefix,
        numbered: true,
        // The voltage the name says goes with the kind it says.
        supply: said.supply.filter(|_| kind == said.kind),
        follows_incoming: kind == Some(wiring::PotentialKind::Pen),
        checked: true,
        name_at_ends: false,
        kind,
        fed_by: None,
        protected_at: None,
        wire_type: None,
        colours: None,
        smallest_size: None,
        look: Default::default(),
        test_pulse: None,
        description: None,
    })
}
