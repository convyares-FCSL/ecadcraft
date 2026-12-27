//! What of the cabinet is seen: its inside or its outside, never both, and the entry `show-inside-outside` that changes over.
//!
//! # Semantics
//! - **Outside** is the door, the enclosure, and every device, fitted plate, rail and piece of trunking located on the outside of the door or of a
//!   wall (`location`). **Inside** is the rest that is assigned, the mounting plate and what is on the inside of the door or a wall with it: seen from outside, the plate shows only where the cabinet is open,
//!   and with it away nothing is left to look past the door at.
//! - To show one of them hides the other. SolidCraft draws the tags over everything, so those of the hidden half would show through.
//! - A part that is asked for is shown whichever half it is of, and what holds something shown is never hidden, as that hides all in it.
//! - Parts that are nothing of the panel are left as they are. The view does not turn.
//! - The entry goes by what is in view: with anything of the outside shown it shows the inside, else the outside.
//!
//! Excludes: which half a click on a row asks for (`go`), and the tags (`tags`), which are put right after it.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::design::{self, Built, Design};
use crate::{Error, Host, links};

/// One half of the cabinet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Half {
    Inside,
    Outside,
}

impl Half {
    fn has(self, c: &Built) -> bool {
        c.is_outside() == (self == Half::Outside)
    }

    pub(crate) fn other(self) -> Half {
        match self {
            Half::Inside => Half::Outside,
            Half::Outside => Half::Inside,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Half::Inside => "Inside",
            Half::Outside => "Outside",
        }
    }
}

/// The bodies that are not shown now.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn unseen(host: &mut dyn Host) -> Result<BTreeSet<String>, Error> {
    let looked = host.run("document.inspect", &json!({"bodies": true, "history": false, "timeline": false, "measure": false}))?;
    let bodies = looked["bodies"].as_array().into_iter().flatten();
    Ok(bodies.filter(|b| b["visible"] == false).filter_map(|b| b["name"].as_str().map(str::to_string)).collect())
}

/// What is shown and what is hidden to see `half` and the placements `asked`.
fn sorted<'a>(design: &'a Design, half: Half, asked: &'a [Vec<Value>]) -> (Vec<&'a Vec<Value>>, Vec<&'a Built>) {
    let shown: Vec<&Vec<Value>> = design.built.iter().filter(|c| half.has(c)).map(|c| &c.path).chain(asked).collect();
    let holds = |c: &Built| shown.iter().any(|p| p.starts_with(&c.path));
    let hidden = design.built.iter().filter(|c| !half.has(c) && !holds(c)).collect();
    (shown, hidden)
}

/// Show `half` of the cabinet and the placements `asked`, and hide the other half. Whether there was something to hide.
///
/// # Errors
/// Whatever a command refuses.
pub(crate) fn show(host: &mut dyn Host, design: &Design, half: Half, asked: &[Vec<Value>]) -> Result<bool, Error> {
    let (shown, hidden) = sorted(design, half, asked);
    let hidden: Vec<&Vec<Value>> = hidden.iter().map(|c| &c.path).collect();
    for (visible, paths) in [(true, shown), (false, hidden.clone())] {
        // SolidCraft refuses to change nothing.
        if !paths.is_empty() {
            host.run("browser.visibility", &json!({"visible": visible, "paths": paths}))?;
        }
    }
    Ok(!hidden.is_empty())
}

/// `show-inside-outside`: change over between the two halves.
///
/// # Errors
/// `unsupported` when nothing assigned is in one of them; whatever a command refuses.
pub(crate) fn change_over(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links::links(host)?;
    let design = design::read(host, &l.enclosure, &l.locations)?;
    for (half, what) in [
        (Half::Outside, "the door, the enclosure, or what is located on the outside of them"),
        (Half::Inside, "the mounting plate, or what is located inside"),
    ] {
        if !design.built.iter().any(|c| half.has(c)) {
            return Err(Error::Unsupported(format!("there is nothing to change over to: assign {what} first")));
        }
    }
    let unseen = unseen(host)?;
    let is_seen = |c: &&Built| c.bodies.iter().any(|b| !unseen.contains(&b.counted.name));
    let is_outside_seen = sorted(&design, Half::Inside, &[]).1.iter().any(is_seen);
    let half = if is_outside_seen { Half::Inside } else { Half::Outside };
    show(host, &design, half, &[])?;
    let what = match half {
        Half::Inside => "The inside is shown. The door, the enclosure and what is located on the outside of them are hidden.",
        Half::Outside => "The outside is shown. The mounting plate and all that is located inside are hidden.",
    };
    Ok(json!({"shown": half.name().to_lowercase(), "message": what}))
}
