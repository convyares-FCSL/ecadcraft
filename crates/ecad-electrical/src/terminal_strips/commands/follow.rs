//! What moves with a strip's terminals when they are given other labels.

use ecad_model::{DeviceId, Document, Op};

use crate::CmdError;
use crate::terminal_strips::accessories::relabels;
use crate::terminal_strips::items;

/// What relabelling a strip's terminals by `ops` (a renumber plan: `RemoveConnectionPoint` + `AddConnectionPoint` of one
/// ID) takes with it: the ops that keep its part lines' `for` lists on their terminals, and the preview lines of those
/// and of what its list of items moves by itself ([`items::follow`]).
///
/// # Errors
/// A part line that does not read.
pub(crate) fn follow_ops(doc: &Document, ops: &[Op]) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    // The part-line rules read numbered keys: planned on the strips written out so, read back into accessories.
    let strips: Vec<DeviceId> = relabels(ops).into_keys().collect();
    let keyed = crate::reports::accessories::keyed(doc, Some(&strips));
    let (for_ops, for_lines) = crate::reports::bom::renumber_for_ops(&keyed, ops);
    let follow = crate::reports::accessories::fold(&keyed, for_ops)?;
    let mut lines = Vec::new();
    for (c, was, now) in items::relabelled(doc, ops) {
        lines.extend(items::change_lines(&crate::devices::tags::tag_words(doc, c), &was, &now, "now drawn by a renumbered terminal"));
    }
    lines.extend(for_lines);
    Ok((follow, lines))
}
